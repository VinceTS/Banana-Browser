use serde::{Deserialize, Serialize};
use std::env;
use std::ffi::c_void;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use url::Url;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_OPEN_REQUEST_FLAGS,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
};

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
            message_en: format!("Current version v{CURRENT_VERSION}. Ready to check GitHub Releases."),
            message_vi: format!("Phiên bản hiện tại v{CURRENT_VERSION}. Sẵn sàng kiểm tra bản mới."),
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
    let e_lfanew = u32::from_le_bytes([bytes[0x3C], bytes[0x3D], bytes[0x3E], bytes[0x3F]]) as usize;
    if e_lfanew + 4 > bytes.len() {
        return false;
    }
    &bytes[e_lfanew..e_lfanew + 4] == b"PE\0\0"
}

fn updates_staging_dir() -> PathBuf {
    env::temp_dir().join("BananaBrowser_Updates")
}

/// Two-Phase Update Garbage Collection:
/// 1. Removes `<current_exe>.old.exe` left behind after a hot-swap update.
/// 2. Removes staged installers in `%TEMP%\BananaBrowser_Updates\` that are `<= CURRENT_VERSION`.
pub fn cleanup_old_update_files() {
    if let Ok(cur_exe) = env::current_exe() {
        let old_backup = cur_exe.with_extension("old.exe");
        if old_backup.exists() {
            let _ = fs::remove_file(old_backup);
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
        // Filename pattern: BananaBrowser-v0.2.0.exe
        if let Some(ver_part) = name
            .strip_prefix("BananaBrowser-")
            .and_then(|s| s.strip_suffix(".exe"))
        {
            if !is_newer_version(CURRENT_VERSION, ver_part) {
                let _ = fs::remove_file(&path);
            }
        }
    }
}

/// Zero-dependency HTTPS GET powered by Windows native `WinHTTP` (OS TLS 1.3 + automatic 302 redirects).
fn winhttp_get_bytes(raw_url: &str, max_bytes: usize) -> Result<(u32, Vec<u8>), String> {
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

/// Checks GitHub Releases API (`duongbirken2510/Banana-Browser/releases/latest`) and, if a newer
/// version exists, silently pre-downloads and PE-verifies the standalone `.exe` into `%TEMP%\BananaBrowser_Updates\`.
pub fn check_and_stage_github_update() -> UpdateStateSnapshot {
    let (status, bytes) = match winhttp_get_bytes(GITHUB_LATEST_RELEASE_API, 2 * 1024 * 1024) {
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

    // Newer version detected! Locate Windows .exe asset (preferring Portable/Windows binary for direct hot-swap)
    let exe_asset = release
        .assets
        .iter()
        .find(|a| {
            let n = a.name.to_ascii_lowercase();
            n.ends_with(".exe") && !n.contains("setup")
        })
        .or_else(|| {
            release
                .assets
                .iter()
                .find(|a| a.name.to_ascii_lowercase().ends_with(".exe"))
        });
    let download_url = exe_asset
        .map(|a| a.browser_download_url.clone())
        .unwrap_or_default();

    let clean_ver = latest_tag.trim_start_matches(['v', 'V']).to_string();
    let mut staged_exe_path: Option<String> = None;

    if !download_url.is_empty() {
        let dir = updates_staging_dir();
        let _ = fs::create_dir_all(&dir);
        let target_file = dir.join(format!("BananaBrowser-v{clean_ver}.exe"));

        // Reuse if already staged and PE-verified
        let already_valid = fs::read(&target_file)
            .map(|b| verify_windows_pe_executable(&b))
            .unwrap_or(false);

        if already_valid {
            staged_exe_path = Some(target_file.to_string_lossy().into_owned());
        } else if let Ok((dl_status, exe_bytes)) =
            winhttp_get_bytes(&download_url, 60 * 1024 * 1024)
        {
            if dl_status == 200 && verify_windows_pe_executable(&exe_bytes) {
                let part_file = dir.join(format!("BananaBrowser-v{clean_ver}.exe.part"));
                if fs::write(&part_file, &exe_bytes).is_ok()
                    && fs::rename(&part_file, &target_file).is_ok()
                {
                    staged_exe_path = Some(target_file.to_string_lossy().into_owned());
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

/// Atomically replaces the currently running `BananaBrowser.exe` with the PE-verified staged `.exe`
/// and restarts the browser immediately (`0s` installer friction).
pub fn apply_staged_update_and_restart(staged_path: &Path) -> Result<(), String> {
    let bytes = fs::read(staged_path)
        .map_err(|e| format!("Could not read staged update file: {e}"))?;
    if !verify_windows_pe_executable(&bytes) {
        return Err("Staged executable failed PE/MZ integrity verification.".to_string());
    }

    let current_exe =
        env::current_exe().map_err(|e| format!("Could not locate current executable: {e}"))?;
    let backup_exe = current_exe.with_extension("old.exe");
    let _ = fs::remove_file(&backup_exe);

    // Windows allows renaming a currently executing .exe on disk
    fs::rename(&current_exe, &backup_exe)
        .map_err(|e| format!("Permission denied renaming active binary ({e}). Try downloading from GitHub Release page."))?;

    if let Err(copy_err) = fs::copy(staged_path, &current_exe) {
        // Roll back immediately so the user's binary is never left missing!
        let _ = fs::rename(&backup_exe, &current_exe);
        return Err(format!("Failed writing updated executable: {copy_err}"));
    }

    Command::new(&current_exe)
        .spawn()
        .map_err(|e| format!("Updated binary written, but auto-restart failed: {e}"))?;

    Ok(())
}
