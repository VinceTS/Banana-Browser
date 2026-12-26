use serde::Serialize;
use std::collections::HashSet;
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Debug, Serialize)]
pub struct MemoryTelemetry {
    /// Physical Working Set / Footprint of the Rust native shell itself (typically 4 - 24 MB).
    pub rust_shell_mb: f64,
    /// Total physical Working Set / Footprint across Banana + all child WebView2 / WKWebView processes.
    pub total_working_set_mb: f64,
    /// Number of active OS processes in Banana's tree.
    pub process_count: usize,
    /// Estimated Chrome equivalent RAM for the same open tabs & multi-account containers.
    pub estimated_chrome_mb: f64,
    /// Net RAM saved compared to Chrome multi-profile + extensions.
    pub saved_vs_chrome_mb: f64,
    /// Configured Hard Gaming RAM Cap in MB (0 = unlimited).
    pub gaming_ram_cap_mb: u64,
    /// EcoQoS / background efficiency mode status.
    pub eco_qos_enabled: bool,
}

static EXTRA_TRACKED_PIDS: OnceLock<Mutex<Vec<u32>>> = OnceLock::new();

/// Registers active XPC helper PIDs (e.g. macOS `WKWebView` `WebContent` processes) so
/// `sample_memory_telemetry` and `trim_all_browser_memory` track Banana's exact WebKit footprint
/// without counting unrelated system apps like Safari.
pub fn register_extra_tracked_pids(pids: &[u32]) {
    let lock = EXTRA_TRACKED_PIDS.get_or_init(|| Mutex::new(Vec::new()));
    if let Ok(mut guard) = lock.lock() {
        guard.clear();
        for &p in pids {
            if p > 1 && !guard.contains(&p) {
                guard.push(p);
            }
        }
    }
}

fn snapshot_extra_pids() -> Vec<u32> {
    EXTRA_TRACKED_PIDS
        .get()
        .and_then(|m| m.lock().ok().map(|g| g.clone()))
        .unwrap_or_default()
}

// ============================================================================
// WINDOWS IMPLEMENTATION (Win32 ToolHelp32 + EmptyWorkingSet + EcoQoS)
// ============================================================================
#[cfg(target_os = "windows")]
mod os_impl {
    use super::snapshot_extra_pids;
    use std::collections::HashSet;
    use std::mem::size_of;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::ProcessStatus::{
        EmptyWorkingSet, GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    use windows::Win32::System::Threading::{
        GetCurrentProcessId, OpenProcess, SetPriorityClass, SetProcessInformation,
        BELOW_NORMAL_PRIORITY_CLASS, PROCESS_INFORMATION_CLASS,
        PROCESS_POWER_THROTTLING_CURRENT_VERSION, PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        PROCESS_POWER_THROTTLING_STATE, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION,
        PROCESS_SET_QUOTA, PROCESS_VM_READ,
    };

    pub fn collect_banana_process_tree() -> (u32, Vec<u32>) {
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
        for extra in snapshot_extra_pids() {
            tree.insert(extra);
        }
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

    pub fn query_pid_working_set_bytes(pid: u32) -> u64 {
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

    pub fn trim_os_processes(root_pid: u32, pids: &[u32], enable_eco_qos: bool) {
        unsafe {
            for &pid in pids {
                if let Ok(handle) = OpenProcess(
                    PROCESS_QUERY_LIMITED_INFORMATION
                        | PROCESS_SET_QUOTA
                        | PROCESS_SET_INFORMATION,
                    false,
                    pid,
                ) {
                    let _ = EmptyWorkingSet(handle);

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
    }
}

// ============================================================================
// MACOS IMPLEMENTATION (XNU proc_pid_rusage phys_footprint + Libsystem Relief)
// ============================================================================
#[cfg(target_os = "macos")]
mod os_impl {
    use super::snapshot_extra_pids;
    use std::collections::HashSet;
    use std::ffi::c_void;
    use std::mem::size_of;

    extern "C" {
        fn proc_listchildpids(
            ppid: libc::pid_t,
            buffer: *mut c_void,
            buffersize: libc::c_int,
        ) -> libc::c_int;
        fn malloc_zone_pressure_relief(zone: *mut c_void, goal: libc::size_t) -> libc::size_t;
    }

    pub fn collect_banana_process_tree() -> (u32, Vec<u32>) {
        let root_pid = unsafe { libc::getpid() as u32 };
        let mut tree: HashSet<u32> = HashSet::new();
        tree.insert(root_pid);
        for extra in snapshot_extra_pids() {
            tree.insert(extra);
        }

        // Recursively collect direct BSD child processes via XNU `proc_listchildpids`
        let mut frontier: Vec<u32> = tree.iter().copied().collect();
        while let Some(parent) = frontier.pop() {
            let mut child_buf = [0i32; 64];
            let count = unsafe {
                proc_listchildpids(
                    parent as libc::pid_t,
                    child_buf.as_mut_ptr() as *mut c_void,
                    (child_buf.len() * size_of::<i32>()) as libc::c_int,
                )
            };
            if count > 0 {
                let n = (count as usize).min(child_buf.len());
                for &cpid in &child_buf[..n] {
                    if cpid > 1 {
                        let u = cpid as u32;
                        if tree.insert(u) {
                            frontier.push(u);
                        }
                    }
                }
            }
        }

        let all_pids: Vec<u32> = tree.into_iter().collect();
        (root_pid, all_pids)
    }

    pub fn query_pid_working_set_bytes(pid: u32) -> u64 {
        unsafe {
            let mut info: libc::rusage_info_v2 = std::mem::zeroed();
            let rc = libc::proc_pid_rusage(
                pid as libc::c_int,
                libc::RUSAGE_INFO_V2,
                (&mut info as *mut libc::rusage_info_v2).cast::<libc::rusage_info_t>(),
            );
            if rc == 0 {
                if info.ri_phys_footprint > 0 {
                    info.ri_phys_footprint
                } else {
                    info.ri_resident_size
                }
            } else {
                0
            }
        }
    }

    pub fn trim_os_processes(root_pid: u32, pids: &[u32], enable_eco_qos: bool) {
        unsafe {
            // Release freeable allocator pages in Banana's native host back to XNU immediately
            let _ = malloc_zone_pressure_relief(std::ptr::null_mut(), 0);

            if enable_eco_qos {
                for &pid in pids {
                    if pid != root_pid {
                        let _ = libc::setpriority(libc::PRIO_PROCESS, pid as libc::id_t, 5);
                    }
                }
            }
        }
    }
}

// ============================================================================
// FALLBACK POSIX STUB (For future targets)
// ============================================================================
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
mod os_impl {
    pub fn collect_banana_process_tree() -> (u32, Vec<u32>) {
        let pid = std::process::id();
        (pid, vec![pid])
    }
    pub fn query_pid_working_set_bytes(_pid: u32) -> u64 {
        16 * 1024 * 1024
    }
    pub fn trim_os_processes(_root_pid: u32, _pids: &[u32], _enable_eco_qos: bool) {}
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
    let (root_pid, pids) = os_impl::collect_banana_process_tree();
    let rust_bytes = os_impl::query_pid_working_set_bytes(root_pid);
    let unique_pids: HashSet<u32> = pids.into_iter().collect();
    let total_bytes: u64 = unique_pids
        .iter()
        .map(|&p| os_impl::query_pid_working_set_bytes(p))
        .sum();

    let rust_shell_mb = round1(rust_bytes as f64 / (1024.0 * 1024.0));
    let total_working_set_mb = round1(total_bytes.max(rust_bytes) as f64 / (1024.0 * 1024.0));

    // Realistic Chrome multi-profile + 3 extensions baseline model:
    // ~290 MB base + ~175 MB per extra profile window + ~135 MB per open tab
    let total_tabs = (live_tabs + hibernated_tabs).max(1);
    let extra_profiles = distinct_containers_used.saturating_sub(1);
    let chrome_est = 290.0 + (extra_profiles as f64 * 175.0) + (total_tabs as f64 * 135.0);
    let saved = (chrome_est - total_working_set_mb).max(0.0);

    MemoryTelemetry {
        rust_shell_mb,
        total_working_set_mb,
        process_count: unique_pids.len(),
        estimated_chrome_mb: round1(chrome_est),
        saved_vs_chrome_mb: round1(saved),
        gaming_ram_cap_mb,
        eco_qos_enabled,
    }
}

/// Aggressively trims physical Working Set / allocator memory across Banana Browser and child
/// renderer processes, and applies OS efficiency scheduling (`EcoQoS` on Windows, `PRIO_PROCESS` on macOS).
pub fn trim_all_browser_memory(enable_eco_qos: bool) -> (f64, f64, f64) {
    let (root_pid, pids) = os_impl::collect_banana_process_tree();
    let before_bytes: u64 = pids
        .iter()
        .map(|&p| os_impl::query_pid_working_set_bytes(p))
        .sum();

    os_impl::trim_os_processes(root_pid, &pids, enable_eco_qos);

    let after_bytes: u64 = pids
        .iter()
        .map(|&p| os_impl::query_pid_working_set_bytes(p))
        .sum();
    let before_mb = round1(before_bytes as f64 / (1024.0 * 1024.0));
    let after_mb = round1(after_bytes as f64 / (1024.0 * 1024.0));
    let freed_mb = round1((before_mb - after_mb).max(0.0));
    (before_mb, after_mb, freed_mb)
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}
