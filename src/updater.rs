use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const GITHUB_LATEST_RELEASE_API: &str =
    "https://api.github.com/repos/duongbirken2510/Banana-Browser/releases/latest";
pub const GITHUB_RELEASES_PAGE: &str =
    "https://github.com/duongbirken2510/Banana-Browser/releases";

#[derive(Clone, Debug, Serialize)]
pub struct UpdateStateSnapshot {
    /// `"idle"` | `"checking"` | `"up_to_date"` | `"update_available"` | `"error"`
    pub status: String,
    pub current_version: String,
    pub latest_version: String,
    pub release_url: String,
    pub download_url: String,
    pub staged_exe_path: Option<String>,
    pub message_en: String,
    pub message_vi: String,
}

impl Default for UpdateStateSnapshot {
    fn default() -> Self {
        Self {
            status: "idle".to_string(),
            current_version: CURRENT_VERSION.to_string(),
            latest_version: CURRENT_VERSION.to_string(),
            release_url: GITHUB_RELEASES_PAGE.to_string(),
            download_url: String::new(),
            staged_exe_path: None,
            message_en: format!(
                "Current version v{CURRENT_VERSION}. Ready to check GitHub Releases."
            ),
            message_vi: format!(
                "Phiên bản hiện tại v{CURRENT_VERSION}. Sẵn sàng kiểm tra bản mới."
            ),
        }
    }
}

#[derive(Deserialize)]
struct GitHubReleaseResp {
    tag_name: String,
    html_url: Option<String>,
    #[serde(default)]
    assets: Vec<GitHubAsset>,
}

#[derive(Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
}

/// Parses `"v0.2.1"` or `"0.2.1-beta"` into `(0, 2, 1)`.
pub fn parse_semver(raw: &str) -> Option<(u32, u32, u32)> {
    let clean = raw.trim().trim_start_matches(['v', 'V']);
    let core = clean.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u32>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u32>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u32>().ok()?;
    Some((major, minor, patch))
}

/// Returns `true` strictly when `candidate` is newer than `current`.
pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    match (parse_semver(current), parse_semver(candidate)) {
        (Some(cur), Some(cand)) => cand > cur,
        _ => false,
    }
}

/// Validates that a downloaded buffer is a genuine Windows PE64/PE32 executable (`MZ` + `PE\0\0`)
/// and at least 500 KB (preventing truncated files or HTML error pages from ever being staged).
pub fn verify_windows_pe_executable(bytes: &[u8]) -> bool {
    if bytes.len() < 500_000 {
        return false;
    }
    if &bytes[0..2] != b"MZ" {
        return false;
    }
    let e_lfanew =
        u32::from_le_bytes([bytes[0x3C], bytes[0x3D], bytes[0x3E], bytes[0x3F]]) as usize;
    if e_lfanew + 4 > bytes.len() {
        return false;
    }
    &bytes[e_lfanew..e_lfanew + 4] == b"PE\0\0"
}

/// Validates that a downloaded buffer is a genuine macOS Mach-O 64-bit (`arm64` / `x86_64`)
/// or Universal Fat Mach-O binary (`>= 400 KB`, never an HTML error page or truncated blob).
pub fn verify_macos_macho_executable(bytes: &[u8]) -> bool {
    if bytes.len() < 400_000 {
        return false;
    }
    let magic = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    matches!(
        magic,
        0xFEED_FACF | 0xCFFA_EDFE | 0xCAFE_BABE | 0xBEBA_FECA | 0xCAFE_BABF
    )
}

/// Verifies executable binary magic bytes for the currently compiled target OS.
pub fn verify_native_platform_executable(bytes: &[u8]) -> bool {
    #[cfg(target_os = "windows")]
    {
        verify_windows_pe_executable(bytes)
    }
    #[cfg(target_os = "macos")]
    {
        verify_macos_macho_executable(bytes)
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        bytes.len() >= 400_000 && bytes.starts_with(b"\x7FELF")
    }
}

fn updates_staging_dir() -> PathBuf {
    env::temp_dir().join("BananaBrowser_Updates")
}

fn staged_binary_filename(clean_ver: &str) -> String {
    #[cfg(target_os = "windows")]
    {
        format!("BananaBrowser-v{clean_ver}.exe")
    }
    #[cfg(not(target_os = "windows"))]
    {
        format!("BananaBrowser-v{clean_ver}-macOS-bin")
    }
}

/// Two-Phase Update Garbage Collection:
/// 1. Removes `<current_exe>.old.exe` / `<current_exe>.old` left behind after a hot-swap update.
/// 2. Removes staged binaries in `%TEMP%/BananaBrowser_Updates/` that are `<= CURRENT_VERSION`.
pub fn cleanup_old_update_files() {
    if let Ok(cur_exe) = env::current_exe() {
        for ext in ["old.exe", "old"] {
            let old_backup = cur_exe.with_extension(ext);
            if old_backup.exists() {
                let _ = fs::remove_file(old_backup);
            }
        }
    }

    let dir = updates_staging_dir();
    let Ok(entries) = fs::read_dir(&dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name.ends_with(".part") {
            let _ = fs::remove_file(&path);
            continue;
        }
        let ver_opt = name
            .strip_prefix("BananaBrowser-")
            .and_then(|s| s.strip_suffix(".exe").or_else(|| s.strip_suffix("-macOS-bin")));
        if let Some(ver_part) = ver_opt {
            if !is_newer_version(CURRENT_VERSION, ver_part) {
                let _ = fs::remove_file(&path);
            }
        }
    }
}

// ============================================================================
// NATIVE HTTPS FETCHER (WinHTTP on Windows · /usr/bin/curl SecureTransport on macOS)
// ============================================================================
#[cfg(target_os = "windows")]
pub fn http_get_bytes(raw_url: &str, max_bytes: usize) -> Result<(u32, Vec<u8>), String> {
    use std::ffi::c_void;
    use url::Url;
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::Networking::WinHttp::{
        WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest,
        WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
        WinHttpSendRequest, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
        WINHTTP_OPEN_REQUEST_FLAGS, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
    };

    struct WinHttpHandle(*mut c_void);
    impl Drop for WinHttpHandle {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    let _ = WinHttpCloseHandle(self.0);
                }
            }
        }
    }

    let parsed = Url::parse(raw_url).map_err(|e| format!("Invalid URL: {e}"))?;
    let host = parsed
        .host_str()
        .ok_or_else(|| "Missing host in URL".to_string())?;
    let is_https = parsed.scheme() == "https";
    let port = parsed
        .port_or_known_default()
        .unwrap_or(if is_https { 443 } else { 80 });

    let mut path_and_query = parsed.path().to_string();
    if let Some(q) = parsed.query() {
        path_and_query.push('?');
        path_and_query.push_str(q);
    }

    unsafe {
        let agent = HSTRING::from(format!("BananaBrowser/{CURRENT_VERSION} (Windows x64; Rust)"));
        let h_session = WinHttpHandle(WinHttpOpen(
            &agent,
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ));
        if h_session.0.is_null() {
            return Err("WinHttpOpen failed".to_string());
        }

        let host_w = HSTRING::from(host);
        let h_connect = WinHttpHandle(WinHttpConnect(h_session.0, &host_w, port, 0));
        if h_connect.0.is_null() {
            return Err("WinHttpConnect failed".to_string());
        }

        let verb = HSTRING::from("GET");
        let object = HSTRING::from(path_and_query);
        let flags = if is_https {
            WINHTTP_FLAG_SECURE
        } else {
            WINHTTP_OPEN_REQUEST_FLAGS(0)
        };
        let h_request = WinHttpHandle(WinHttpOpenRequest(
            h_connect.0,
            &verb,
            &object,
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            flags,
        ));
        if h_request.0.is_null() {
            return Err("WinHttpOpenRequest failed".to_string());
        }

        let headers_utf16: Vec<u16> =
            "Accept: application/vnd.github+json, application/octet-stream, */*\r\n"
                .encode_utf16()
                .collect();
        WinHttpSendRequest(h_request.0, Some(&headers_utf16), None, 0, 0, 0)
            .map_err(|e| format!("Network request failed: {e}"))?;

        WinHttpReceiveResponse(h_request.0, std::ptr::null_mut())
            .map_err(|e| format!("Failed receiving HTTP response: {e}"))?;

        let mut status_code: u32 = 0;
        let mut status_len = std::mem::size_of::<u32>() as u32;
        let mut header_idx: u32 = 0;
        WinHttpQueryHeaders(
            h_request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut status_code as *mut _ as *mut c_void),
            &mut status_len,
            &mut header_idx,
        )
        .map_err(|e| format!("Failed reading HTTP status: {e}"))?;

        let mut body: Vec<u8> = Vec::new();
        loop {
            let mut avail: u32 = 0;
            WinHttpQueryDataAvailable(h_request.0, &mut avail)
                .map_err(|e| format!("WinHttpQueryDataAvailable error: {e}"))?;
            if avail == 0 {
                break;
            }
            if body.len() + (avail as usize) > max_bytes {
                return Err("Response exceeded safety size limit".to_string());
            }
            let chunk_len = avail.min(65_536);
            let mut chunk = vec![0u8; chunk_len as usize];
            let mut read: u32 = 0;
            WinHttpReadData(
                h_request.0,
                chunk.as_mut_ptr() as *mut c_void,
                chunk_len,
                &mut read,
            )
            .map_err(|e| format!("WinHttpReadData error: {e}"))?;
            if read == 0 {
                break;
            }
            body.extend_from_slice(&chunk[..read as usize]);
        }

        Ok((status_code, body))
    }
}

#[cfg(not(target_os = "windows"))]
pub fn http_get_bytes(raw_url: &str, max_bytes: usize) -> Result<(u32, Vec<u8>), String> {
    let dir = updates_staging_dir();
    let _ = fs::create_dir_all(&dir);
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp_out = dir.join(format!("curl_fetch_{}_{}.tmp", std::process::id(), nonce));

    let ua = format!("BananaBrowser/{CURRENT_VERSION} (macOS; Apple WebKit; Rust)");
    let max_str = max_bytes.to_string();
    let output = Command::new("/usr/bin/curl")
        .args([
            "-sSL",
            "--max-time",
            "60",
            "--max-filesize",
            &max_str,
            "-A",
            &ua,
            "-H",
            "Accept: application/vnd.github+json, application/octet-stream, */*",
            "-o",
            &tmp_out.to_string_lossy(),
            "-w",
            "%{http_code}",
            raw_url,
        ])
        .output()
        .map_err(|e| format!("Failed invoking macOS /usr/bin/curl: {e}"))?;

    let status_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let status_code = status_str.parse::<u32>().unwrap_or(0);
    let body = fs::read(&tmp_out).unwrap_or_default();
    let _ = fs::remove_file(&tmp_out);

    if !output.status.success() && status_code == 0 {
        let err_msg = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if err_msg.is_empty() {
            "TLS connection failed".to_string()
        } else {
            err_msg
        });
    }
    if body.len() > max_bytes {
        return Err("Response exceeded safety size limit".to_string());
    }
    Ok((status_code, body))
}

fn select_platform_ota_asset(assets: &[GitHubAsset]) -> Option<&GitHubAsset> {
    #[cfg(target_os = "windows")]
    {
        assets
            .iter()
            .find(|a| {
                let n = a.name.to_ascii_lowercase();
                n.ends_with(".exe") && !n.contains("setup")
            })
            .or_else(|| {
                assets
                    .iter()
                    .find(|a| a.name.to_ascii_lowercase().ends_with(".exe"))
            })
    }
    #[cfg(target_os = "macos")]
    {
        // Prefer the raw Universal Mach-O binary asset (`BananaBrowser-macOS-Universal-bin`)
        // so Banana Browser on macOS can hot-swap `Contents/MacOS/banana-browser` in 1 second!
        assets
            .iter()
            .find(|a| {
                let n = a.name.to_ascii_lowercase();
                n.contains("macos") && n.ends_with("-bin")
            })
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = assets;
        None
    }
}

/// Checks GitHub Releases API (`duongbirken2510/Banana-Browser/releases/latest`) and, if a newer
/// version exists, silently pre-downloads and verifies the native platform binary for 1-click hot-swap.
pub fn check_and_stage_github_update() -> UpdateStateSnapshot {
    let (status, bytes) = match http_get_bytes(GITHUB_LATEST_RELEASE_API, 2 * 1024 * 1024) {
        Ok(res) => res,
        Err(err) => {
            return UpdateStateSnapshot {
                status: "error".to_string(),
                message_en: format!("Could not reach GitHub Releases: {err}"),
                message_vi: format!("Không thể kết nối GitHub Releases: {err}"),
                ..Default::default()
            };
        }
    };

    if status != 200 {
        return UpdateStateSnapshot {
            status: "error".to_string(),
            message_en: format!("GitHub API returned HTTP {status}"),
            message_vi: format!("GitHub API phản hồi mã HTTP {status}"),
            ..Default::default()
        };
    }

    let Ok(release) = serde_json::from_slice::<GitHubReleaseResp>(&bytes) else {
        return UpdateStateSnapshot {
            status: "error".to_string(),
            message_en: "Invalid release metadata returned from GitHub.".to_string(),
            message_vi: "Dữ liệu phiên bản từ GitHub không hợp lệ.".to_string(),
            ..Default::default()
        };
    };

    let latest_tag = release.tag_name.trim().to_string();
    let release_url = release
        .html_url
        .unwrap_or_else(|| GITHUB_RELEASES_PAGE.to_string());

    if !is_newer_version(CURRENT_VERSION, &latest_tag) {
        return UpdateStateSnapshot {
            status: "up_to_date".to_string(),
            current_version: CURRENT_VERSION.to_string(),
            latest_version: latest_tag.trim_start_matches(['v', 'V']).to_string(),
            release_url,
            download_url: String::new(),
            staged_exe_path: None,
            message_en: format!("You are running the latest version (v{CURRENT_VERSION})."),
            message_vi: format!("Bạn đang dùng phiên bản mới nhất (v{CURRENT_VERSION})."),
        };
    }

    let bin_asset = select_platform_ota_asset(&release.assets);
    let download_url = bin_asset
        .map(|a| a.browser_download_url.clone())
        .unwrap_or_default();

    let clean_ver = latest_tag.trim_start_matches(['v', 'V']).to_string();
    let mut staged_exe_path: Option<String> = None;

    if !download_url.is_empty() {
        let dir = updates_staging_dir();
        let _ = fs::create_dir_all(&dir);
        let fname = staged_binary_filename(&clean_ver);
        let target_file = dir.join(&fname);

        let already_valid = fs::read(&target_file)
            .map(|b| verify_native_platform_executable(&b))
            .unwrap_or(false);

        if already_valid {
            staged_exe_path = Some(target_file.to_string_lossy().into_owned());
        } else if let Ok((dl_status, bin_bytes)) =
            http_get_bytes(&download_url, 60 * 1024 * 1024)
        {
            if dl_status == 200 && verify_native_platform_executable(&bin_bytes) {
                let part_file = dir.join(format!("{fname}.part"));
                if fs::write(&part_file, &bin_bytes).is_ok() {
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        let _ = fs::set_permissions(&part_file, fs::Permissions::from_mode(0o755));
                    }
                    if fs::rename(&part_file, &target_file).is_ok() {
                        staged_exe_path = Some(target_file.to_string_lossy().into_owned());
                    }
                }
            }
        }
    }

    let (msg_en, msg_vi) = if staged_exe_path.is_some() {
        (
            format!("Banana Browser v{clean_ver} is downloaded & verified. Click 'Install & Restart' to update in 1 second!"),
            format!("Đã tải sẵn & xác thực Banana Browser v{clean_ver}. Nhấn 'Cập nhật & Khởi động lại' (chỉ 1 giây)!"),
        )
    } else {
        (
            format!("New version v{clean_ver} is available on GitHub Releases!"),
            format!("Đã có phiên bản mới v{clean_ver} trên GitHub Releases!"),
        )
    };

    UpdateStateSnapshot {
        status: "update_available".to_string(),
        current_version: CURRENT_VERSION.to_string(),
        latest_version: clean_ver,
        release_url,
        download_url,
        staged_exe_path,
        message_en: msg_en,
        message_vi: msg_vi,
    }
}

/// Atomically replaces the currently running binary (`BananaBrowser.exe` on Windows or
/// `Banana Browser.app/Contents/MacOS/banana-browser` on macOS) with the verified staged executable
/// and restarts immediately (`0s` installer friction).
pub fn apply_staged_update_and_restart(staged_path: &Path) -> Result<(), String> {
    let bytes = fs::read(staged_path)
        .map_err(|e| format!("Could not read staged update file: {e}"))?;
    if !verify_native_platform_executable(&bytes) {
        return Err("Staged executable failed binary integrity verification.".to_string());
    }

    let current_exe =
        env::current_exe().map_err(|e| format!("Could not locate current executable: {e}"))?;
    let backup_ext = if cfg!(target_os = "windows") {
        "old.exe"
    } else {
        "old"
    };
    let backup_exe = current_exe.with_extension(backup_ext);
    let _ = fs::remove_file(&backup_exe);

    fs::rename(&current_exe, &backup_exe).map_err(|e| {
        format!(
            "Permission denied renaming active binary ({e}). Try downloading from GitHub Release page."
        )
    })?;

    if let Err(copy_err) = fs::copy(staged_path, &current_exe) {
        let _ = fs::rename(&backup_exe, &current_exe);
        return Err(format!("Failed writing updated executable: {copy_err}"));
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&current_exe, fs::Permissions::from_mode(0o755));
        #[cfg(target_os = "macos")]
        {
            let _ = Command::new("codesign")
                .args(["--force", "--sign", "-", &current_exe.to_string_lossy()])
                .status();
        }
    }

    Command::new(&current_exe)
        .spawn()
        .map_err(|e| format!("Updated binary written, but auto-restart failed: {e}"))?;

    Ok(())
}
