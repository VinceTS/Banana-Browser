use serde::Serialize;
use std::collections::HashSet;
use std::mem::size_of;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::ProcessStatus::{
    EmptyWorkingSet, GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
};
use windows::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, SetPriorityClass, SetProcessInformation,
    BELOW_NORMAL_PRIORITY_CLASS, PROCESS_INFORMATION_CLASS, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
    PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_STATE,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION, PROCESS_SET_QUOTA,
    PROCESS_VM_READ,
};

#[derive(Clone, Debug, Serialize)]
pub struct MemoryTelemetry {
    /// Physical Working Set of the Rust native shell itself (typically 4 - 12 MB).
    pub rust_shell_mb: f64,
    /// Total physical Working Set across Banana + all child WebView2 processes.
    pub total_working_set_mb: f64,
    /// Number of active OS processes in Banana's tree.
    pub process_count: usize,
    /// Estimated Chrome equivalent RAM for the same open tabs & multi-account containers.
    pub estimated_chrome_mb: f64,
    /// Net RAM saved compared to Chrome multi-profile + extensions.
    pub saved_vs_chrome_mb: f64,
    /// Configured Hard Gaming RAM Cap in MB (0 = unlimited).
    pub gaming_ram_cap_mb: u64,
    /// EcoQoS efficiency mode status.
    pub eco_qos_enabled: bool,
}

/// Collects Banana Browser's own PID plus every descendant process (`msedgewebview2.exe`)
/// spawned in Banana's process tree.
fn collect_banana_process_tree() -> (u32, Vec<u32>) {
    let root_pid = unsafe { GetCurrentProcessId() };
    let mut pairs: Vec<(u32, u32)> = Vec::new();

    unsafe {
        if let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) {
            let mut entry = PROCESSENTRY32W {
                dwSize: size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };
            if Process32FirstW(snapshot, &mut entry).is_ok() {
                loop {
                    pairs.push((entry.th32ProcessID, entry.th32ParentProcessID));
                    if Process32NextW(snapshot, &mut entry).is_err() {
                        break;
                    }
                }
            }
            let _ = CloseHandle(snapshot);
        }
    }

    let mut tree: HashSet<u32> = HashSet::new();
    tree.insert(root_pid);
    loop {
        let mut added = false;
        for &(pid, ppid) in &pairs {
            if tree.contains(&ppid) && !tree.contains(&pid) {
                tree.insert(pid);
                added = true;
            }
        }
        if !added {
            break;
        }
    }

    let all_pids: Vec<u32> = tree.into_iter().collect();
    (root_pid, all_pids)
}

fn query_pid_working_set_bytes(pid: u32) -> u64 {
    unsafe {
        let Ok(handle) = OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ,
            false,
            pid,
        ) else {
            return 0;
        };
        let mut counters = PROCESS_MEMORY_COUNTERS {
            cb: size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
            ..Default::default()
        };
        let bytes = if GetProcessMemoryInfo(handle, &mut counters, counters.cb).is_ok() {
            counters.WorkingSetSize as u64
        } else {
            0
        };
        let _ = CloseHandle(handle);
        bytes
    }
}

/// Samples real-time physical RAM consumption of Banana Browser and compares it against
/// Chrome's multi-profile + extension baseline for the same workload.
pub fn sample_memory_telemetry(
    live_tabs: usize,
    hibernated_tabs: usize,
    distinct_containers_used: usize,
    gaming_ram_cap_mb: u64,
    eco_qos_enabled: bool,
) -> MemoryTelemetry {
    let (root_pid, pids) = collect_banana_process_tree();
    let rust_bytes = query_pid_working_set_bytes(root_pid);
    let total_bytes: u64 = pids.iter().map(|&p| query_pid_working_set_bytes(p)).sum();

    let rust_shell_mb = round1(rust_bytes as f64 / (1024.0 * 1024.0));
    let total_working_set_mb = round1(total_bytes as f64 / (1024.0 * 1024.0));

    // Realistic Chrome multi-profile + 3 extensions baseline model:
    // ~290 MB base + ~175 MB per extra profile window + ~135 MB per open tab
    let total_tabs = (live_tabs + hibernated_tabs).max(1);
    let extra_profiles = distinct_containers_used.saturating_sub(1);
    let chrome_est = 290.0 + (extra_profiles as f64 * 175.0) + (total_tabs as f64 * 135.0);
    let saved = (chrome_est - total_working_set_mb).max(0.0);

    MemoryTelemetry {
        rust_shell_mb,
        total_working_set_mb,
        process_count: pids.len(),
        estimated_chrome_mb: round1(chrome_est),
        saved_vs_chrome_mb: round1(saved),
        gaming_ram_cap_mb,
        eco_qos_enabled,
    }
}

/// Aggressively trims physical Working Set RAM across Banana Browser and all child WebView2
/// processes via Win32 `EmptyWorkingSet`, and optionally applies Windows 11 Efficiency Mode (`EcoQoS`).
/// Returns `(before_mb, after_mb, freed_mb)`.
pub fn trim_all_browser_memory(enable_eco_qos: bool) -> (f64, f64, f64) {
    let (root_pid, pids) = collect_banana_process_tree();
    let before_bytes: u64 = pids.iter().map(|&p| query_pid_working_set_bytes(p)).sum();

    unsafe {
        for &pid in &pids {
            if let Ok(handle) = OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_QUOTA | PROCESS_SET_INFORMATION,
                false,
                pid,
            ) {
                let _ = EmptyWorkingSet(handle);

                // Put child renderer processes into EcoQoS (E-core efficiency mode) when enabled
                if enable_eco_qos && pid != root_pid {
                    let throttling = PROCESS_POWER_THROTTLING_STATE {
                        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
                        ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
                        StateMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
                    };
                    let _ = SetProcessInformation(
                        handle,
                        PROCESS_INFORMATION_CLASS(4), // ProcessPowerThrottling
                        &throttling as *const _ as *const _,
                        size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
                    );
                    let _ = SetPriorityClass(handle, BELOW_NORMAL_PRIORITY_CLASS);
                }
                let _ = CloseHandle(handle);
            }
        }
    }

    let after_bytes: u64 = pids.iter().map(|&p| query_pid_working_set_bytes(p)).sum();
    let before_mb = round1(before_bytes as f64 / (1024.0 * 1024.0));
    let after_mb = round1(after_bytes as f64 / (1024.0 * 1024.0));
    let freed_mb = round1((before_mb - after_mb).max(0.0));
    (before_mb, after_mb, freed_mb)
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}
