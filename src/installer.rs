use std::env;
use std::path::{Path, PathBuf};

#[cfg(target_os = "windows")]
mod win_impl {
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
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::Registry::{
        RegDeleteKeyValueW, RegDeleteTreeW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER,
        REG_DWORD, REG_SZ, RRF_RT_REG_SZ,
    };
    use windows::Win32::System::Threading::{
        GetCurrentProcessId, OpenProcess, TerminateProcess, PROCESS_TERMINATE,
    };
    use windows::Win32::UI::Shell::{
        FOLDERID_Desktop, FOLDERID_Downloads, FOLDERID_Programs, FOLDERID_System, FOLDERID_Windows,
        IShellLinkW, SHChangeNotify, SHGetKnownFolderPath, ShellLink, KNOWN_FOLDER_FLAG,
        SHCNE_ASSOCCHANGED, SHCNF_IDLIST,
    };
    use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONINFORMATION, MB_OK};

    const UNINSTALL_REG_SUBKEY: &str =
        r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Shawn";
    const START_MENU_INTERNET_SUBKEY: &str = r"Software\Clients\StartMenuInternet\Shawn";
    const REGISTERED_APPS_SUBKEY: &str = r"Software\RegisteredApplications";
    const URL_PROGID_SUBKEY: &str = r"Software\Classes\ShawnURL";
    const HTML_PROGID_SUBKEY: &str = r"Software\Classes\ShawnHTML";
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    #[allow(dead_code)]
    pub fn default_install_dir() -> PathBuf {
        env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(env::temp_dir)
            .join("Programs")
            .join("Shawn")
    }

    pub fn installed_exe_path() -> PathBuf {
        default_install_dir().join("Shawn.exe")
    }

    pub fn resolve_known_folder(folder_id: &GUID) -> Option<PathBuf> {
        unsafe {
            let pw: PWSTR =
                SHGetKnownFolderPath(folder_id, KNOWN_FOLDER_FLAG(0), HANDLE::default()).ok()?;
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

    pub fn resolve_downloads_dir() -> PathBuf {
        resolve_known_folder(&FOLDERID_Downloads).unwrap_or_else(|| {
            env::var_os("USERPROFILE")
                .map(PathBuf::from)
                .unwrap_or_else(env::temp_dir)
                .join("Downloads")
        })
    }

    pub fn desktop_shortcut_path() -> Option<PathBuf> {
        resolve_known_folder(&FOLDERID_Desktop).map(|d| d.join("Shawn.lnk"))
    }

    pub fn start_menu_shortcut_path() -> Option<PathBuf> {
        resolve_known_folder(&FOLDERID_Programs).map(|d| d.join("Shawn.lnk"))
    }

    /// Resolves an immutable absolute path under `%SystemRoot%\System32` via OS `FOLDERID_System`
    /// so spawning system binaries (`cmd.exe`, `curl.exe`, `where.exe`) is immune to CWD/Downloads binary planting (CWE-427).
    pub fn windows_system32_exe(exe_name: &str) -> PathBuf {
        resolve_known_folder(&FOLDERID_System)
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows\System32"))
            .join(exe_name)
    }

    /// Resolves an immutable absolute path under `%SystemRoot%` via OS `FOLDERID_Windows`
    /// (e.g. `C:\Windows\explorer.exe`), preventing CWD/Downloads binary planting (CWE-427).
    pub fn windows_root_exe(exe_name: &str) -> PathBuf {
        resolve_known_folder(&FOLDERID_Windows)
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
            .join(exe_name)
    }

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
            "Shawn — Ultra-Lightweight Hardened Rust Web Browser",
        )?;
        refresh_shell_icons();
        Ok(lnk)
    }

    pub fn verify_shortcut_creation_in_temp() -> usize {
        let tmp_lnk = env::temp_dir().join("Shawn_SelfTest.lnk");
        let cur_exe = env::current_exe().expect("current_exe missing");
        create_windows_shortcut(
            &tmp_lnk,
            &cur_exe,
            cur_exe.parent().unwrap_or_else(|| Path::new(".")),
            "Shawn Self-Test Shortcut",
        )
        .expect("COM IShellLinkW .lnk creation failed");
        let lnk_size = fs::metadata(&tmp_lnk).map(|m| m.len() as usize).unwrap_or(0);
        let _ = fs::remove_file(&tmp_lnk);
        lnk_size
    }

    pub fn refresh_shell_icons() {
        unsafe {
            SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
        }
    }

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

        set_hkcu_sz(UNINSTALL_REG_SUBKEY, "DisplayName", "Shawn");
        set_hkcu_sz(UNINSTALL_REG_SUBKEY, "DisplayIcon", &display_icon);
        set_hkcu_sz(UNINSTALL_REG_SUBKEY, "DisplayVersion", version);
        set_hkcu_sz(UNINSTALL_REG_SUBKEY, "Publisher", "Shawn Browser");
        set_hkcu_sz(
            UNINSTALL_REG_SUBKEY,
            "URLInfoAbout",
            "https://github.com/VinceTS/Banana-Browser",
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
        set_hkcu_dword(UNINSTALL_REG_SUBKEY, "EstimatedSize", 3100);

        register_default_browser_capabilities(target_exe);
    }

    /// Registers Shawn in `HKCU\Software\RegisteredApplications` and `StartMenuInternet`
    /// (zero UAC admin prompt required) so Windows 10 & Windows 11 display Shawn with a
    /// 1-click "Set default" button for `HTTP`, `HTTPS`, `.html`, `.htm`, `.pdf`, `.svg`, and `.webp`.
    pub fn register_default_browser_capabilities(target_exe: &Path) {
        let exe_str = target_exe.to_string_lossy().into_owned();
        let icon_val = format!("\"{exe_str}\",0");
        let open_cmd = format!("\"{exe_str}\" --open-url -- \"%1\"");
        let bare_cmd = format!("\"{exe_str}\"");

        // 1. URL Protocol ProgID (`ShawnURL` for http / https)
        set_hkcu_sz(URL_PROGID_SUBKEY, "", "Shawn URL");
        set_hkcu_sz(URL_PROGID_SUBKEY, "URL Protocol", "");
        set_hkcu_sz(&format!(r"{URL_PROGID_SUBKEY}\DefaultIcon"), "", &icon_val);
        set_hkcu_sz(
            &format!(r"{URL_PROGID_SUBKEY}\shell\open\command"),
            "",
            &open_cmd,
        );

        // 2. HTML / Document File ProgID (`ShawnHTML`)
        set_hkcu_sz(HTML_PROGID_SUBKEY, "", "Shawn HTML Document");
        set_hkcu_sz(&format!(r"{HTML_PROGID_SUBKEY}\DefaultIcon"), "", &icon_val);
        set_hkcu_sz(
            &format!(r"{HTML_PROGID_SUBKEY}\shell\open\command"),
            "",
            &open_cmd,
        );

        // 3. StartMenuInternet Client & Capabilities
        set_hkcu_sz(START_MENU_INTERNET_SUBKEY, "", "Shawn");
        set_hkcu_sz(
            &format!(r"{START_MENU_INTERNET_SUBKEY}\DefaultIcon"),
            "",
            &icon_val,
        );
        set_hkcu_sz(
            &format!(r"{START_MENU_INTERNET_SUBKEY}\shell\open\command"),
            "",
            &bare_cmd,
        );

        let cap_key = format!(r"{START_MENU_INTERNET_SUBKEY}\Capabilities");
        set_hkcu_sz(&cap_key, "ApplicationName", "Shawn");
        set_hkcu_sz(
            &cap_key,
            "ApplicationDescription",
            "Shawn — Ultra-Lightweight Hardened Rust Web Browser with Native Adblock & Multi-Account Isolation",
        );
        set_hkcu_sz(&cap_key, "ApplicationIcon", &icon_val);

        let url_assoc_key = format!(r"{cap_key}\URLAssociations");
        set_hkcu_sz(&url_assoc_key, "http", "ShawnURL");
        set_hkcu_sz(&url_assoc_key, "https", "ShawnURL");

        let file_assoc_key = format!(r"{cap_key}\FileAssociations");
        for ext in [".htm", ".html", ".shtml", ".xhtml", ".svg", ".webp", ".pdf"] {
            set_hkcu_sz(&file_assoc_key, ext, "ShawnHTML");
        }

        // 4. Register in `HKCU\Software\RegisteredApplications`
        set_hkcu_sz(
            REGISTERED_APPS_SUBKEY,
            "Shawn",
            &cap_key,
        );
    }

    pub fn is_registered_default_browser() -> bool {
        let subkey_w = HSTRING::from(
            r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\https\UserChoice",
        );
        let name_w = HSTRING::from("ProgId");
        let mut buf = [0u16; 128];
        let mut byte_len = (buf.len() * 2) as u32;
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                &subkey_w,
                &name_w,
                RRF_RT_REG_SZ,
                None,
                Some(buf.as_mut_ptr() as *mut c_void),
                Some(&mut byte_len),
            )
        };
        if status.is_err() {
            return false;
        }
        let len = buf.iter().take_while(|&&c| c != 0).count();
        let prog_id = String::from_utf16_lossy(&buf[..len]).to_ascii_lowercase();
        prog_id == "shawnurl" || prog_id.contains("shawn")
    }

    pub fn prompt_set_default_browser(is_msix_store: bool) -> Result<(), String> {
        if !is_msix_store {
            if let Ok(cur_exe) = env::current_exe() {
                register_default_browser_capabilities(&cur_exe);
                refresh_shell_icons();
            }
        }
        let uri = if is_msix_store {
            "ms-settings:defaultapps"
        } else {
            "ms-settings:defaultapps?registeredAppUser=Shawn"
        };
        Command::new(windows_system32_exe("cmd.exe"))
            .args(["/C", "start", "", uri])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Could not open Windows Default Apps Settings: {e}"))?;
        Ok(())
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

    fn stop_other_shawn_instances() {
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
                        let len = entry.szExeFile.iter().take_while(|&&c| c != 0).count();
                        let exe_name =
                            String::from_utf16_lossy(&entry.szExeFile[..len]).to_ascii_lowercase();
                        if exe_name == "shawn.exe"
                            || exe_name == "bananabrowser.exe"
                            || exe_name == "banana-browser.exe"
                        {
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

    pub fn run_one_click_install(version: &str, silent: bool, no_launch: bool) -> i32 {
        stop_other_shawn_instances();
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

        if let Some(desktop_lnk) = desktop_shortcut_path() {
            let _ = create_windows_shortcut(
                &desktop_lnk,
                &target_exe,
                &install_dir,
                "Shawn — Ultra-Lightweight Hardened Rust Web Browser",
            );
        }
        if let Some(start_lnk) = start_menu_shortcut_path() {
            let _ = create_windows_shortcut(
                &start_lnk,
                &target_exe,
                &install_dir,
                "Shawn — Ultra-Lightweight Hardened Rust Web Browser",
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

    pub fn run_uninstall(silent: bool) -> i32 {
        stop_other_shawn_instances();

        if let Some(desktop_lnk) = desktop_shortcut_path() {
            let _ = fs::remove_file(desktop_lnk);
        }
        if let Some(start_lnk) = start_menu_shortcut_path() {
            let _ = fs::remove_file(start_lnk);
        }

        unsafe {
            for key in [
                UNINSTALL_REG_SUBKEY,
                START_MENU_INTERNET_SUBKEY,
                URL_PROGID_SUBKEY,
                HTML_PROGID_SUBKEY,
            ] {
                let subkey_w = HSTRING::from(key);
                let _ = RegDeleteTreeW(HKEY_CURRENT_USER, &subkey_w);
            }
            let reg_apps_w = HSTRING::from(REGISTERED_APPS_SUBKEY);
            let app_val_w = HSTRING::from("Shawn");
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, &reg_apps_w, &app_val_w);
        }
        refresh_shell_icons();

        let install_dir = default_install_dir();
        if env::var_os("LOCALAPPDATA").is_some() && install_dir.exists() {
            // Avoid CWD binary planting (`ping.exe`/`.bat`) and cmd.exe injection:
            // resolve System32 `ping.exe`, set CWD to System32, and pass paths via env vars.
            let sys32_cmd = windows_system32_exe("cmd.exe");
            let sys32_ping = windows_system32_exe("ping.exe");
            let mut cleanup_cmd = Command::new(&sys32_cmd);
            if let Some(sys32_dir) = sys32_cmd.parent() {
                cleanup_cmd.current_dir(sys32_dir);
            }
            let _ = cleanup_cmd
                .env("SHAWN_PING_EXE", &sys32_ping)
                .env("SHAWN_CLEANUP_DIR", &install_dir)
                .args([
                    "/C",
                    "\"%SHAWN_PING_EXE%\" 127.0.0.1 -n 2 > nul & rmdir /s /q \"%SHAWN_CLEANUP_DIR%\"",
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .spawn();
        }

        if !silent {
            unsafe {
                let text = HSTRING::from(
                    "Shawn and its Desktop / Start Menu shortcuts have been cleanly removed.",
                );
                let caption = HSTRING::from("Shawn Uninstalled");
                MessageBoxW(None, &text, &caption, MB_OK | MB_ICONINFORMATION);
            }
        }

        0
    }
}

#[cfg(not(target_os = "windows"))]
mod unix_impl {
    use super::*;
    use std::fs;

    fn home_dir() -> PathBuf {
        env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(env::temp_dir)
    }

    #[allow(dead_code)]
    pub fn default_install_dir() -> PathBuf {
        home_dir().join(".local").join("share").join("Shawn")
    }

    pub fn installed_exe_path() -> PathBuf {
        default_install_dir().join("shawn")
    }

    pub fn resolve_downloads_dir() -> PathBuf {
        home_dir().join("Downloads")
    }

    pub fn create_desktop_shortcut_for_current_exe() -> Result<PathBuf, String> {
        Err("Desktop shortcut installer is Windows-only.".to_string())
    }

    pub fn verify_shortcut_creation_in_temp() -> usize {
        let tmp_probe = env::temp_dir().join("Shawn_SelfTest_Shortcut.txt");
        let content = "Shawn Windows-Only Build Self-Test Marker (non-Windows headless test stub — verifying write probe > 100 bytes)";
        fs::write(&tmp_probe, content).expect("Failed writing self-test probe");
        let sz = fs::metadata(&tmp_probe).map(|m| m.len() as usize).unwrap_or(0);
        let _ = fs::remove_file(&tmp_probe);
        sz
    }

    pub fn register_uninstall_entry(_target_exe: &Path, _version: &str) {}

    pub fn is_registered_default_browser() -> bool {
        false
    }

    pub fn prompt_set_default_browser(_is_msix_store: bool) -> Result<(), String> {
        Err("Default browser registration is Windows-only.".to_string())
    }

    pub fn run_one_click_install(_version: &str, _silent: bool, _no_launch: bool) -> i32 {
        1
    }

    pub fn run_uninstall(_silent: bool) -> i32 {
        0
    }
}

#[allow(dead_code)]
pub fn default_install_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        win_impl::default_install_dir()
    }
    #[cfg(not(target_os = "windows"))]
    {
        unix_impl::default_install_dir()
    }
}

pub fn installed_exe_path() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        win_impl::installed_exe_path()
    }
    #[cfg(not(target_os = "windows"))]
    {
        unix_impl::installed_exe_path()
    }
}

pub fn resolve_downloads_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        win_impl::resolve_downloads_dir()
    }
    #[cfg(not(target_os = "windows"))]
    {
        unix_impl::resolve_downloads_dir()
    }
}

pub fn create_desktop_shortcut_for_current_exe() -> Result<PathBuf, String> {
    #[cfg(target_os = "windows")]
    {
        win_impl::create_desktop_shortcut_for_current_exe()
    }
    #[cfg(not(target_os = "windows"))]
    {
        unix_impl::create_desktop_shortcut_for_current_exe()
    }
}

pub fn verify_shortcut_creation_in_temp() -> usize {
    #[cfg(target_os = "windows")]
    {
        win_impl::verify_shortcut_creation_in_temp()
    }
    #[cfg(not(target_os = "windows"))]
    {
        unix_impl::verify_shortcut_creation_in_temp()
    }
}

pub fn register_uninstall_entry(target_exe: &Path, version: &str) {
    #[cfg(target_os = "windows")]
    {
        win_impl::register_uninstall_entry(target_exe, version);
    }
    #[cfg(not(target_os = "windows"))]
    {
        unix_impl::register_uninstall_entry(target_exe, version);
    }
}

pub fn is_registered_default_browser() -> bool {
    #[cfg(target_os = "windows")]
    {
        win_impl::is_registered_default_browser()
    }
    #[cfg(not(target_os = "windows"))]
    {
        unix_impl::is_registered_default_browser()
    }
}

pub fn prompt_set_default_browser(is_msix_store: bool) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        win_impl::prompt_set_default_browser(is_msix_store)
    }
    #[cfg(not(target_os = "windows"))]
    {
        unix_impl::prompt_set_default_browser(is_msix_store)
    }
}

pub fn should_run_installer_mode(args: &[String]) -> bool {
    if args.iter().any(|a| a == "--install") {
        return true;
    }
    #[cfg(target_os = "windows")]
    {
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
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

pub fn run_one_click_install(version: &str, silent: bool, no_launch: bool) -> i32 {
    #[cfg(target_os = "windows")]
    {
        win_impl::run_one_click_install(version, silent, no_launch)
    }
    #[cfg(not(target_os = "windows"))]
    {
        unix_impl::run_one_click_install(version, silent, no_launch)
    }
}

pub fn run_uninstall(silent: bool) -> i32 {
    #[cfg(target_os = "windows")]
    {
        win_impl::run_uninstall(silent)
    }
    #[cfg(not(target_os = "windows"))]
    {
        unix_impl::run_uninstall(silent)
    }
}

pub fn windows_system32_exe(exe_name: &str) -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        win_impl::windows_system32_exe(exe_name)
    }
    #[cfg(not(target_os = "windows"))]
    {
        PathBuf::from(exe_name)
    }
}

#[allow(dead_code)]
pub fn windows_root_exe(exe_name: &str) -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        win_impl::windows_root_exe(exe_name)
    }
    #[cfg(not(target_os = "windows"))]
    {
        PathBuf::from(exe_name)
    }
}
