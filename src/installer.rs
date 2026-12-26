use std::env;
use std::ffi::c_void;
use std::fs;
use std::mem::size_of;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use windows::core::{Interface, GUID, HSTRING, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE, MAX_PATH};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, IPersistFile, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Registry::{
    RegDeleteTreeW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_DWORD, REG_SZ,
};
use windows::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, TerminateProcess, PROCESS_TERMINATE,
};
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_Programs, IShellLinkW, SHChangeNotify, SHGetKnownFolderPath,
    ShellLink, KNOWN_FOLDER_FLAG, SHCNE_ASSOCCHANGED, SHCNF_IDLIST,
};
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONINFORMATION, MB_OK};

const UNINSTALL_REG_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\BananaBrowser";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Canonical per-user installation directory: `%LOCALAPPDATA%\Programs\BananaBrowser`.
pub fn default_install_dir() -> PathBuf {
    env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(env::temp_dir)
        .join("Programs")
        .join("BananaBrowser")
}

pub fn installed_exe_path() -> PathBuf {
    default_install_dir().join("BananaBrowser.exe")
}

/// Resolves a Windows Known Folder (`FOLDERID_Desktop` or `FOLDERID_Programs`),
/// accurately handling OneDrive-redirected Desktop folders on Windows 10/11.
pub fn resolve_known_folder(folder_id: &GUID) -> Option<PathBuf> {
    unsafe {
        let pw: PWSTR = SHGetKnownFolderPath(folder_id, KNOWN_FOLDER_FLAG(0), HANDLE::default()).ok()?;
        if pw.is_null() {
            return None;
        }
        let len = (0..MAX_PATH as usize)
            .take_while(|&i| *pw.0.add(i) != 0)
            .count();
        let slice = std::slice::from_raw_parts(pw.0, len);
        let path_str = String::from_utf16_lossy(slice);
        CoTaskMemFree(Some(pw.0 as *const c_void));
        if path_str.is_empty() {
            None
        } else {
            Some(PathBuf::from(path_str))
        }
    }
}

pub fn desktop_shortcut_path() -> Option<PathBuf> {
    resolve_known_folder(&FOLDERID_Desktop).map(|d| d.join("Banana Browser.lnk"))
}

pub fn start_menu_shortcut_path() -> Option<PathBuf> {
    resolve_known_folder(&FOLDERID_Programs).map(|d| d.join("Banana Browser.lnk"))
}

/// Creates a native Windows `.lnk` Shell Shortcut via COM `IShellLinkW` + `IPersistFile`.
pub fn create_windows_shortcut(
    lnk_path: &Path,
    target_exe: &Path,
    working_dir: &Path,
    description: &str,
) -> Result<(), String> {
    if let Some(parent) = lnk_path.parent() {
        let _ = fs::create_dir_all(parent);
    }

    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);

        let shell_link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
            .map_err(|e| format!("CoCreateInstance(ShellLink) failed: {e}"))?;

        let target_w = HSTRING::from(target_exe.as_os_str());
        let work_w = HSTRING::from(working_dir.as_os_str());
        let desc_w = HSTRING::from(description);

        shell_link
            .SetPath(&target_w)
            .map_err(|e| format!("IShellLinkW::SetPath failed: {e}"))?;
        shell_link
            .SetWorkingDirectory(&work_w)
            .map_err(|e| format!("IShellLinkW::SetWorkingDirectory failed: {e}"))?;
        shell_link
            .SetDescription(&desc_w)
            .map_err(|e| format!("IShellLinkW::SetDescription failed: {e}"))?;
        shell_link
            .SetIconLocation(&target_w, 0)
            .map_err(|e| format!("IShellLinkW::SetIconLocation failed: {e}"))?;

        let persist: IPersistFile = shell_link
            .cast()
            .map_err(|e| format!("QueryInterface(IPersistFile) failed: {e}"))?;

        let lnk_w = HSTRING::from(lnk_path.as_os_str());
        persist
            .Save(&lnk_w, true)
            .map_err(|e| format!("IPersistFile::Save failed: {e}"))?;
    }

    Ok(())
}

/// Creates a Desktop shortcut (`Banana Browser.lnk`) pointing to the currently running executable.
pub fn create_desktop_shortcut_for_current_exe() -> Result<PathBuf, String> {
    let cur_exe = env::current_exe().map_err(|e| format!("current_exe failed: {e}"))?;
    let work_dir = cur_exe
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(default_install_dir);
    let lnk = desktop_shortcut_path()
        .ok_or_else(|| "Could not locate Windows Desktop folder.".to_string())?;

    create_windows_shortcut(
        &lnk,
        &cur_exe,
        &work_dir,
        "Banana Browser — Ultra-Lightweight Rust Web Browser",
    )?;
    refresh_shell_icons();
    Ok(lnk)
}

pub fn refresh_shell_icons() {
    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
    }
}

/// Registers Banana Browser in `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\BananaBrowser`
/// so it appears cleanly in Windows Settings -> Installed Apps with its golden icon & 1-click Uninstall.
pub fn register_uninstall_entry(target_exe: &Path, version: &str) {
    let install_dir = target_exe
        .parent()
        .unwrap_or_else(|| Path::new(""))
        .to_string_lossy()
        .into_owned();
    let exe_str = target_exe.to_string_lossy().into_owned();
    let display_icon = format!("{exe_str},0");
    let uninstall_cmd = format!("\"{exe_str}\" --uninstall");
    let quiet_uninstall_cmd = format!("\"{exe_str}\" --uninstall --silent");

    set_hkcu_sz(UNINSTALL_REG_SUBKEY, "DisplayName", "Banana Browser");
    set_hkcu_sz(UNINSTALL_REG_SUBKEY, "DisplayIcon", &display_icon);
    set_hkcu_sz(UNINSTALL_REG_SUBKEY, "DisplayVersion", version);
    set_hkcu_sz(UNINSTALL_REG_SUBKEY, "Publisher", "Duong Birken");
    set_hkcu_sz(
        UNINSTALL_REG_SUBKEY,
        "URLInfoAbout",
        "https://github.com/duongbirken2510/Banana-Browser",
    );
    set_hkcu_sz(UNINSTALL_REG_SUBKEY, "InstallLocation", &install_dir);
    set_hkcu_sz(UNINSTALL_REG_SUBKEY, "UninstallString", &uninstall_cmd);
    set_hkcu_sz(
        UNINSTALL_REG_SUBKEY,
        "QuietUninstallString",
        &quiet_uninstall_cmd,
    );
    set_hkcu_dword(UNINSTALL_REG_SUBKEY, "NoModify", 1);
    set_hkcu_dword(UNINSTALL_REG_SUBKEY, "NoRepair", 1);
    set_hkcu_dword(UNINSTALL_REG_SUBKEY, "EstimatedSize", 2750);
}

fn set_hkcu_sz(subkey: &str, name: &str, value: &str) {
    let subkey_w = HSTRING::from(subkey);
    let name_w = HSTRING::from(name);
    let mut utf16: Vec<u16> = value.encode_utf16().collect();
    utf16.push(0);
    unsafe {
        let _ = RegSetKeyValueW(
            HKEY_CURRENT_USER,
            &subkey_w,
            &name_w,
            REG_SZ.0,
            Some(utf16.as_ptr() as *const c_void),
            (utf16.len() * 2) as u32,
        );
    }
}

fn set_hkcu_dword(subkey: &str, name: &str, value: u32) {
    let subkey_w = HSTRING::from(subkey);
    let name_w = HSTRING::from(name);
    unsafe {
        let _ = RegSetKeyValueW(
            HKEY_CURRENT_USER,
            &subkey_w,
            &name_w,
            REG_DWORD.0,
            Some(&value as *const u32 as *const c_void),
            size_of::<u32>() as u32,
        );
    }
}

/// Terminates any running `BananaBrowser.exe` / `banana-browser.exe` instances other than our own PID
/// so 1-Click Setup or Uninstall can overwrite/remove the binary cleanly without file-lock errors.
fn stop_other_banana_instances() {
    let self_pid = unsafe { GetCurrentProcessId() };
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snapshot, &mut entry).is_ok() {
            loop {
                let pid = entry.th32ProcessID;
                if pid != self_pid {
                    let len = entry
                        .szExeFile
                        .iter()
                        .take_while(|&&c| c != 0)
                        .count();
                    let exe_name =
                        String::from_utf16_lossy(&entry.szExeFile[..len]).to_ascii_lowercase();
                    if exe_name == "bananabrowser.exe" || exe_name == "banana-browser.exe" {
                        if let Ok(h) = OpenProcess(PROCESS_TERMINATE, false, pid) {
                            let _ = TerminateProcess(h, 0);
                            let _ = CloseHandle(h);
                        }
                    }
                }
                if Process32NextW(snapshot, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snapshot);
    }
}

/// Determines whether the current launch should run 1-Click Setup Installation:
/// - Explicitly via `--install` CLI flag, OR
/// - Automatically whenever the user runs `BananaBrowser-Setup-*.exe` (filename contains `"setup"` or `"install"`).
pub fn should_run_installer_mode(args: &[String]) -> bool {
    if args.iter().any(|a| a == "--install") {
        return true;
    }
    let Ok(cur_exe) = env::current_exe() else {
        return false;
    };
    let target_exe = installed_exe_path();
    if cur_exe
        .to_string_lossy()
        .eq_ignore_ascii_case(&target_exe.to_string_lossy())
    {
        return false;
    }
    let stem = cur_exe
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    stem.contains("setup") || stem.contains("installer")
}

/// Performs 1-Click User-Space Installation (`< 0.25s`, zero UAC prompt):
/// 1. Copies binary to `%LOCALAPPDATA%\Programs\BananaBrowser\BananaBrowser.exe`
/// 2. Automatically creates **Desktop Shortcut (`Banana Browser.lnk`)** & **Start Menu Shortcut**
/// 3. Registers Windows Installed Apps uninstaller entry
/// 4. Launches the installed Banana Browser immediately (unless `--silent` is passed)
pub fn run_one_click_install(version: &str, silent: bool, no_launch: bool) -> i32 {
    stop_other_banana_instances();
    std::thread::sleep(std::time::Duration::from_millis(120));

    let Ok(src_exe) = env::current_exe() else {
        return 1;
    };
    let install_dir = default_install_dir();
    if fs::create_dir_all(&install_dir).is_err() {
        return 1;
    }

    let target_exe = installed_exe_path();
    if !src_exe
        .to_string_lossy()
        .eq_ignore_ascii_case(&target_exe.to_string_lossy())
    {
        let old_tmp = target_exe.with_extension("old.exe");
        let _ = fs::remove_file(&old_tmp);
        if target_exe.exists() {
            let _ = fs::rename(&target_exe, &old_tmp);
        }
        if fs::copy(&src_exe, &target_exe).is_err() {
            let _ = fs::rename(&old_tmp, &target_exe);
            return 1;
        }
        let _ = fs::remove_file(&old_tmp);
    }

    // Create Desktop & Start Menu shortcuts automatically
    if let Some(desktop_lnk) = desktop_shortcut_path() {
        let _ = create_windows_shortcut(
            &desktop_lnk,
            &target_exe,
            &install_dir,
            "Banana Browser — Ultra-Lightweight Rust Web Browser",
        );
    }
    if let Some(start_lnk) = start_menu_shortcut_path() {
        let _ = create_windows_shortcut(
            &start_lnk,
            &target_exe,
            &install_dir,
            "Banana Browser — Ultra-Lightweight Rust Web Browser",
        );
    }

    register_uninstall_entry(&target_exe, version);
    refresh_shell_icons();

    if !silent && !no_launch {
        let _ = Command::new(&target_exe)
            .arg("--welcome-installed")
            .spawn();
    }

    0
}

/// Cleanly removes Desktop & Start Menu shortcuts, Windows Uninstall registry entry,
/// and schedules removal of `%LOCALAPPDATA%\Programs\BananaBrowser`.
pub fn run_uninstall(silent: bool) -> i32 {
    stop_other_banana_instances();

    if let Some(desktop_lnk) = desktop_shortcut_path() {
        let _ = fs::remove_file(desktop_lnk);
    }
    if let Some(start_lnk) = start_menu_shortcut_path() {
        let _ = fs::remove_file(start_lnk);
    }

    unsafe {
        let subkey_w = HSTRING::from(UNINSTALL_REG_SUBKEY);
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, &subkey_w);
    }
    refresh_shell_icons();

    let install_dir = default_install_dir();
    if install_dir.exists() {
        let dir_str = install_dir.to_string_lossy().into_owned();
        let cleanup_cmd = format!(
            "ping 127.0.0.1 -n 2 > nul & rmdir /s /q \"{dir_str}\""
        );
        let _ = Command::new("cmd.exe")
            .args(["/C", &cleanup_cmd])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }

    if !silent {
        unsafe {
            let text = HSTRING::from(
                "Banana Browser and its Desktop / Start Menu shortcuts have been cleanly removed.",
            );
            let caption = HSTRING::from("Banana Browser Uninstalled");
            MessageBoxW(None, &text, &caption, MB_OK | MB_ICONINFORMATION);
        }
    }

    0
}
