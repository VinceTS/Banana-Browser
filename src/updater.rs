use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const GITHUB_LATEST_RELEASE_API: &str =
    "https://api.github.com/repos/VinceTS/Banana-Browser/releases/latest";
pub const GITHUB_RELEASES_PAGE: &str =
    "https://github.com/VinceTS/Banana-Browser/releases";

const ALLOWED_UPDATE_HOSTS: &[&str] = &[
    "api.github.com",
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum AuthenticodeStatus {
    ValidSigned,
    Unsigned,
    InvalidOrUntrusted,
}

impl AuthenticodeStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ValidSigned => "valid_signed",
            Self::Unsigned => "unsigned",
            Self::InvalidOrUntrusted => "invalid_or_untrusted",
        }
    }
}

/// Pure policy guard enforcing Authenticode anti-downgrade, tamper rejection, AND publisher
/// certificate SHA-256 thumbprint pinning when both binaries are Authenticode-signed.
pub fn enforce_authenticode_signer_policy(
    current_exe_status: AuthenticodeStatus,
    current_signer_sha256: Option<&str>,
    staged_exe_status: AuthenticodeStatus,
    staged_signer_sha256: Option<&str>,
) -> Result<(), String> {
    if staged_exe_status == AuthenticodeStatus::InvalidOrUntrusted {
        return Err(
            "Staged update has a tampered, revoked, or untrusted Authenticode signature! Update aborted."
                .to_string(),
        );
    }
    if current_exe_status == AuthenticodeStatus::ValidSigned {
        if staged_exe_status != AuthenticodeStatus::ValidSigned {
            return Err(
                "Security downgrade blocked: current build is Authenticode-signed, refusing unsigned update."
                    .to_string(),
            );
        }
        match (current_signer_sha256, staged_signer_sha256) {
            (Some(cur_fp), Some(staged_fp))
                if !cur_fp.is_empty()
                    && crate::mcp::constant_time_eq(cur_fp.as_bytes(), staged_fp.as_bytes()) => {}
            _ => {
                return Err(
                    "Authenticode publisher mismatch: staged update was signed by a different certificate! Update aborted."
                        .to_string(),
                );
            }
        }
    }
    Ok(())
}

/// Pure policy guard enforcing Authenticode anti-downgrade & tamper rejection:
/// - Always rejects tampered/corrupted/revoked signatures (`InvalidOrUntrusted`).
/// - If the currently running binary is validly Authenticode-signed, requires the staged
///   update to ALSO be validly Authenticode-signed (blocking signed -> unsigned downgrade!).
pub fn enforce_authenticode_policy(
    current_exe_status: AuthenticodeStatus,
    staged_exe_status: AuthenticodeStatus,
) -> Result<(), String> {
    if staged_exe_status == AuthenticodeStatus::InvalidOrUntrusted {
        return Err(
            "Staged update has a tampered, revoked, or untrusted Authenticode signature! Update aborted."
                .to_string(),
        );
    }
    if current_exe_status == AuthenticodeStatus::ValidSigned
        && staged_exe_status != AuthenticodeStatus::ValidSigned
    {
        return Err(
            "Security downgrade blocked: current build is Authenticode-signed, refusing unsigned update."
                .to_string(),
        );
    }
    Ok(())
}

/// Verifies a Windows PE binary's Authenticode digital signature using native `WinVerifyTrust`
/// with full certificate-chain revocation checking (`WTD_REVOKE_WHOLECHAIN`) and extracts
/// the leaf signer certificate's SHA-256 thumbprint for publisher pinning.
#[cfg(target_os = "windows")]
pub fn verify_authenticode_signature_with_thumbprint(
    path: &Path,
) -> (AuthenticodeStatus, Option<String>) {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{HWND, TRUST_E_NOSIGNATURE};
    use windows::Win32::Security::WinTrust::{
        WTHelperGetProvCertFromChain, WTHelperGetProvSignerFromChain,
        WTHelperProvDataFromStateData, WinVerifyTrust, WINTRUST_ACTION_GENERIC_VERIFY_V2,
        WINTRUST_DATA, WINTRUST_DATA_0, WINTRUST_FILE_INFO, WTD_CHOICE_FILE,
        WTD_REVOCATION_CHECK_CHAIN, WTD_REVOKE_WHOLECHAIN, WTD_STATEACTION_CLOSE,
        WTD_STATEACTION_VERIFY, WTD_UI_NONE,
    };

    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    let mut file_info = WINTRUST_FILE_INFO {
        cbStruct: std::mem::size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: PCWSTR(wide.as_ptr()),
        hFile: Default::default(),
        pgKnownSubject: std::ptr::null_mut(),
    };

    let mut trust_data = WINTRUST_DATA {
        cbStruct: std::mem::size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_WHOLECHAIN,
        dwUnionChoice: WTD_CHOICE_FILE,
        Anonymous: WINTRUST_DATA_0 {
            pFile: &mut file_info,
        },
        dwStateAction: WTD_STATEACTION_VERIFY,
        dwProvFlags: WTD_REVOCATION_CHECK_CHAIN,
        ..Default::default()
    };

    let mut action_guid = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    let status = unsafe {
        WinVerifyTrust(
            HWND::default(),
            &mut action_guid,
            &mut trust_data as *mut _ as *mut _,
        )
    };

    let mut signer_sha256: Option<String> = None;
    if status == 0 && !trust_data.hWVTStateData.is_invalid() {
        unsafe {
            let prov_data = WTHelperProvDataFromStateData(trust_data.hWVTStateData);
            if !prov_data.is_null() {
                let signer = WTHelperGetProvSignerFromChain(prov_data, 0, false, 0);
                if !signer.is_null() {
                    let prov_cert = WTHelperGetProvCertFromChain(signer, 0);
                    if !prov_cert.is_null() {
                        let cert_ctx = (*prov_cert).pCert;
                        if !cert_ctx.is_null()
                            && !(*cert_ctx).pbCertEncoded.is_null()
                            && (*cert_ctx).cbCertEncoded > 0
                        {
                            let der = std::slice::from_raw_parts(
                                (*cert_ctx).pbCertEncoded,
                                (*cert_ctx).cbCertEncoded as usize,
                            );
                            signer_sha256 = Some(sha256_hex(der));
                        }
                    }
                }
            }
        }
    }

    trust_data.dwStateAction = WTD_STATEACTION_CLOSE;
    unsafe {
        let _ = WinVerifyTrust(
            HWND::default(),
            &mut action_guid,
            &mut trust_data as *mut _ as *mut _,
        );
    }

    let auth_status = if status == 0 {
        AuthenticodeStatus::ValidSigned
    } else if status == TRUST_E_NOSIGNATURE.0 {
        AuthenticodeStatus::Unsigned
    } else {
        AuthenticodeStatus::InvalidOrUntrusted
    };
    (auth_status, signer_sha256)
}

#[cfg(not(target_os = "windows"))]
pub fn verify_authenticode_signature_with_thumbprint(
    _path: &Path,
) -> (AuthenticodeStatus, Option<String>) {
    (AuthenticodeStatus::Unsigned, None)
}

/// Verifies a Windows PE binary's Authenticode digital signature using native `WinVerifyTrust`.
pub fn verify_authenticode_signature(path: &Path) -> AuthenticodeStatus {
    verify_authenticode_signature_with_thumbprint(path).0
}

#[derive(Clone, Debug, Serialize)]
pub struct UpdateStateSnapshot {
    /// `"idle"` | `"checking"` | `"up_to_date"` | `"update_available"` | `"error"`
    pub status: String,
    pub current_version: String,
    pub latest_version: String,
    pub release_url: String,
    pub download_url: String,
    pub staged_exe_path: Option<String>,
    pub expected_sha256: Option<String>,
    /// `"valid_signed"` | `"unsigned"` | `"invalid_or_untrusted"` | `"unknown"`
    pub authenticode_status: String,
    pub message_en: String,
    pub message_vi: String,
}

impl Default for UpdateStateSnapshot {
    fn default() -> Self {
        let cur_sig = env::current_exe()
            .map(|p| verify_authenticode_signature(&p).as_str().to_string())
            .unwrap_or_else(|_| "unknown".to_string());
        Self {
            status: "idle".to_string(),
            current_version: CURRENT_VERSION.to_string(),
            latest_version: CURRENT_VERSION.to_string(),
            release_url: GITHUB_RELEASES_PAGE.to_string(),
            download_url: String::new(),
            staged_exe_path: None,
            expected_sha256: None,
            authenticode_status: cur_sig,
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

/// Pure-Rust FIPS 180-4 SHA-256 (0 KB third-party crate bloat) for cryptographic integrity verification
/// of OTA browser updates and downloaded `yt-dlp.exe` binaries.
pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];

    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(((data.len() + 9 + 63) / 64) * 64);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for block in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut hex = String::with_capacity(64);
    for word in h {
        hex.push_str(&format!("{word:08x}"));
    }
    hex
}

/// Parses a standard `SHA256SUMS.txt` (`<64-hex>  <filename>`) manifest and extracts the expected
/// lowercase SHA-256 hex digest for `target_filename`.
pub fn parse_sha256_manifest_for(manifest_text: &str, target_filename: &str) -> Option<String> {
    let want = target_filename.trim();
    for line in manifest_text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let Some(hash) = parts.next() else {
            continue;
        };
        let Some(raw_name) = parts.next() else {
            continue;
        };
        let clean_name = raw_name.trim_start_matches('*');
        if hash.len() == 64
            && hash.chars().all(|c| c.is_ascii_hexdigit())
            && clean_name.eq_ignore_ascii_case(want)
        {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

/// Strictly validates that a URL uses HTTPS and belongs to one of `allowed_hosts` (case-insensitive exact match).
pub fn is_https_url_in_hosts(raw_url: &str, allowed_hosts: &[&str]) -> bool {
    let Ok(parsed) = url::Url::parse(raw_url.trim()) else {
        return false;
    };
    if parsed.scheme() != "https" {
        return false;
    }
    let Some(host) = parsed.host_str() else {
        return false;
    };
    let lower = host.to_ascii_lowercase();
    allowed_hosts.iter().any(|allowed| lower == *allowed)
}

/// Strictly validates that an OTA download URL uses HTTPS (port 443) on an allowlisted GitHub host,
/// and restricts `github.com` / `api.github.com` URLs strictly to the `VinceTS/Banana-Browser` repo.
pub fn is_trusted_update_url(raw_url: &str) -> bool {
    if !is_https_url_in_hosts(raw_url, ALLOWED_UPDATE_HOSTS) {
        return false;
    }
    let Ok(parsed) = url::Url::parse(raw_url.trim()) else {
        return false;
    };
    if parsed.port_or_known_default() != Some(443) {
        return false;
    }
    let host = parsed.host_str().unwrap_or("").to_ascii_lowercase();
    let path_lower = parsed.path().to_ascii_lowercase();
    match host.as_str() {
        "github.com" => path_lower.starts_with("/vincets/banana-browser/"),
        "api.github.com" => path_lower.starts_with("/repos/vincets/banana-browser/"),
        "objects.githubusercontent.com" | "release-assets.githubusercontent.com" => true,
        _ => false,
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

/// Produces a strictly path-safe canonical SemVer string (`"1.2.3"`), preventing `../` traversal
/// via malicious prerelease tags (e.g. `v9.9.9-../../evil`).
pub fn canonical_safe_version(raw: &str) -> Option<String> {
    let (maj, min, pat) = parse_semver(raw)?;
    Some(format!("{maj}.{min}.{pat}"))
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

/// Verifies executable binary magic bytes for the currently compiled target OS.
pub fn verify_native_platform_executable(bytes: &[u8]) -> bool {
    #[cfg(target_os = "windows")]
    {
        verify_windows_pe_executable(bytes)
    }
    #[cfg(not(target_os = "windows"))]
    {
        bytes.len() >= 400_000 && bytes.starts_with(b"\x7FELF")
    }
}

/// Private per-user staging directory inside app data (never world-writable shared `/tmp` or `%TEMP%`).
pub fn updates_staging_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("updates")
}

fn staged_binary_filename(safe_semver: &str) -> String {
    format!("Shawn-v{safe_semver}.exe")
}

/// Two-Phase Update Garbage Collection:
/// 1. Removes `<current_exe>.old.exe` left behind after a hot-swap update.
/// 2. Removes stale staged binaries in `<data_dir>/updates/` that are `<= CURRENT_VERSION`.
pub fn cleanup_old_update_files(data_dir: &Path) {
    if let Ok(cur_exe) = env::current_exe() {
        for ext in ["old.exe", "old"] {
            let old_backup = cur_exe.with_extension(ext);
            if old_backup.exists() {
                let _ = fs::remove_file(old_backup);
            }
        }
    }

    let dir = updates_staging_dir(data_dir);
    let Ok(entries) = fs::read_dir(&dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name.ends_with(".part") || name.ends_with(".tmp") {
            let _ = fs::remove_file(&path);
            continue;
        }
        let ver_opt = name
            .strip_prefix("Shawn-v")
            .or_else(|| name.strip_prefix("BananaBrowser-v"))
            .and_then(|s| s.strip_suffix(".exe"));
        if let Some(ver_part) = ver_opt {
            if !is_newer_version(CURRENT_VERSION, ver_part) {
                let _ = fs::remove_file(&path);
            }
        }
    }
}

// ============================================================================
// NATIVE HTTPS-ONLY FETCHER (WinHTTP TLS on Windows, per-hop redirect allowlist)
// ============================================================================
const MAX_HTTPS_REDIRECTS: usize = 5;

pub fn http_get_bytes(raw_url: &str, max_bytes: usize) -> Result<(u32, Vec<u8>), String> {
    http_get_bytes_with_allowlist(raw_url, ALLOWED_UPDATE_HOSTS, max_bytes)
}

#[cfg(target_os = "windows")]
unsafe fn query_winhttp_location_header(h_request: *mut std::ffi::c_void) -> Option<String> {
    use std::ffi::c_void;
    use windows::core::PCWSTR;
    use windows::Win32::Networking::WinHttp::{WinHttpQueryHeaders, WINHTTP_QUERY_LOCATION};

    let mut byte_len: u32 = 0;
    let mut idx: u32 = 0;
    let _ = WinHttpQueryHeaders(
        h_request,
        WINHTTP_QUERY_LOCATION,
        PCWSTR::null(),
        None,
        &mut byte_len,
        &mut idx,
    );
    if byte_len == 0 || byte_len > 16_384 {
        return None;
    }
    let mut buf = vec![0u16; (byte_len as usize / 2) + 2];
    idx = 0;
    WinHttpQueryHeaders(
        h_request,
        WINHTTP_QUERY_LOCATION,
        PCWSTR::null(),
        Some(buf.as_mut_ptr() as *mut c_void),
        &mut byte_len,
        &mut idx,
    )
    .ok()?;
    let char_len = buf.iter().take_while(|&&c| c != 0).count();
    let loc = String::from_utf16_lossy(&buf[..char_len]).trim().to_string();
    if loc.is_empty() { None } else { Some(loc) }
}

#[cfg(target_os = "windows")]
pub fn http_get_bytes_with_allowlist(
    raw_url: &str,
    allowed_hosts: &[&str],
    max_bytes: usize,
) -> Result<(u32, Vec<u8>), String> {
    use std::ffi::c_void;
    use url::Url;
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::Networking::WinHttp::{
        WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest,
        WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
        WinHttpSendRequest, WinHttpSetOption, WinHttpSetTimeouts,
        WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_OPTION_REDIRECT_POLICY,
        WINHTTP_OPTION_REDIRECT_POLICY_NEVER, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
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

    let mut current_url = raw_url.trim().to_string();
    for _hop in 0..=MAX_HTTPS_REDIRECTS {
        if !is_https_url_in_hosts(&current_url, allowed_hosts) {
            return Err("Blocked untrusted or non-HTTPS URL.".to_string());
        }

        let parsed = Url::parse(&current_url).map_err(|e| format!("Invalid URL: {e}"))?;
        let host = parsed
            .host_str()
            .ok_or_else(|| "Missing host in URL".to_string())?;
        let port = parsed.port_or_known_default().unwrap_or(443);

        let mut path_and_query = parsed.path().to_string();
        if let Some(q) = parsed.query() {
            path_and_query.push('?');
            path_and_query.push_str(q);
        }

        unsafe {
            let agent = HSTRING::from(format!("Shawn/{CURRENT_VERSION} (Windows x64; Rust)"));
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
            let _ = WinHttpSetTimeouts(h_session.0, 5000, 8000, 15000, 30000);

            let host_w = HSTRING::from(host);
            let h_connect = WinHttpHandle(WinHttpConnect(h_session.0, &host_w, port, 0));
            if h_connect.0.is_null() {
                return Err("WinHttpConnect failed".to_string());
            }

            let verb = HSTRING::from("GET");
            let object = HSTRING::from(path_and_query);
            let h_request = WinHttpHandle(WinHttpOpenRequest(
                h_connect.0,
                &verb,
                &object,
                PCWSTR::null(),
                PCWSTR::null(),
                std::ptr::null(),
                WINHTTP_FLAG_SECURE,
            ));
            if h_request.0.is_null() {
                return Err("WinHttpOpenRequest failed".to_string());
            }

            // Disable automatic redirects so every redirect hop is explicitly re-validated against `allowed_hosts`!
            let no_redir: u32 = WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
            WinHttpSetOption(
                Some(h_request.0),
                WINHTTP_OPTION_REDIRECT_POLICY,
                Some(&no_redir.to_ne_bytes()),
            )
            .map_err(|e| format!("Failed to disable automatic HTTP redirects: {e}"))?;

            let headers_utf16: Vec<u16> =
                "Accept: application/vnd.github+json, application/octet-stream, text/plain, */*\r\n"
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

            if matches!(status_code, 301 | 302 | 303 | 307 | 308) {
                let Some(loc) = query_winhttp_location_header(h_request.0) else {
                    return Err(format!("Redirect HTTP {status_code} missing Location header."));
                };
                let next = parsed
                    .join(&loc)
                    .map_err(|e| format!("Invalid redirect URL: {e}"))?;
                current_url = next.into();
                continue;
            }

            let mut body: Vec<u8> = Vec::new();
            loop {
                let mut avail: u32 = 0;
                WinHttpQueryDataAvailable(h_request.0, &mut avail)
                    .map_err(|e| format!("WinHttpQueryDataAvailable error: {e}"))?;
                if avail == 0 {
                    break;
                }
                if body.len().saturating_add(avail as usize) > max_bytes {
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

            return Ok((status_code, body));
        }
    }
    Err("Too many HTTPS redirects.".to_string())
}

#[cfg(not(target_os = "windows"))]
pub fn http_get_bytes_with_allowlist(
    raw_url: &str,
    allowed_hosts: &[&str],
    max_bytes: usize,
) -> Result<(u32, Vec<u8>), String> {
    let ua = format!("Shawn/{CURRENT_VERSION} (Windows x64; Rust)");
    let max_str = max_bytes.to_string();
    let mut current_url = raw_url.trim().to_string();

    for _hop in 0..=MAX_HTTPS_REDIRECTS {
        if !is_https_url_in_hosts(&current_url, allowed_hosts) {
            return Err("Blocked untrusted or non-HTTPS URL.".to_string());
        }
        // Do NOT pass `-L`: validate every redirect hop explicitly against `allowed_hosts`.
        let output = Command::new("/usr/bin/curl")
            .args([
                "-q",
                "-g",
                "-sS",
                "--proto",
                "=https",
                "--max-time",
                "60",
                "--max-filesize",
                &max_str,
                "-A",
                &ua,
                "-H",
                "Accept: application/vnd.github+json, application/octet-stream, text/plain, */*",
                "-w",
                "\n__BAB_STATUS:%{http_code}\n__BAB_REDIR:%{redirect_url}",
                "--",
                &current_url,
            ])
            .output()
            .map_err(|e| format!("Failed invoking curl: {e}"))?;

        if !output.status.success() {
            return Err("HTTPS fetch failed".to_string());
        }
        let raw = output.stdout;
        let status_marker = b"\n__BAB_STATUS:";
        let redir_marker = b"\n__BAB_REDIR:";
        let Some(pos) = raw
            .windows(status_marker.len())
            .rposition(|w| w == status_marker)
        else {
            return Err("Malformed HTTPS response status".to_string());
        };
        let tail = &raw[pos + status_marker.len()..];
        let (code_bytes, redir_bytes) = if let Some(rpos) = tail
            .windows(redir_marker.len())
            .position(|w| w == redir_marker)
        {
            (&tail[..rpos], &tail[rpos + redir_marker.len()..])
        } else {
            (tail, &[][..])
        };
        let status_code = String::from_utf8_lossy(code_bytes)
            .trim()
            .parse::<u32>()
            .unwrap_or(0);

        if matches!(status_code, 301 | 302 | 303 | 307 | 308) {
            let redir_url = String::from_utf8_lossy(redir_bytes).trim().to_string();
            if redir_url.is_empty() {
                return Err(format!("Redirect HTTP {status_code} missing Location target."));
            }
            let base = url::Url::parse(&current_url).map_err(|e| e.to_string())?;
            let next = base
                .join(&redir_url)
                .map_err(|e| format!("Invalid redirect URL: {e}"))?;
            current_url = next.into();
            continue;
        }

        let body = raw[..pos].to_vec();
        if body.len() > max_bytes {
            return Err("Response exceeded safety size limit".to_string());
        }
        return Ok((status_code, body));
    }
    Err("Too many HTTPS redirects.".to_string())
}

fn select_windows_ota_asset(assets: &[GitHubAsset]) -> Option<&GitHubAsset> {
    assets
        .iter()
        .find(|a| {
            let n = a.name.to_ascii_lowercase();
            n.ends_with(".exe") && n.contains("shawn") && !n.contains("setup")
        })
        .or_else(|| {
            assets.iter().find(|a| {
                let n = a.name.to_ascii_lowercase();
                n.ends_with(".exe") && !n.contains("setup")
            })
        })
        .or_else(|| {
            assets
                .iter()
                .find(|a| a.name.to_ascii_lowercase().ends_with(".exe"))
        })
}

fn select_checksums_asset(assets: &[GitHubAsset]) -> Option<&GitHubAsset> {
    assets.iter().find(|a| {
        let n = a.name.to_ascii_lowercase();
        n == "sha256sums.txt" || n == "sha256sums"
    })
}

/// Checks GitHub Releases API (`VinceTS/Banana-Browser/releases/latest`) and, if a newer
/// version exists WITH a valid `SHA256SUMS.txt` checksum manifest, downloads and verifies
/// the SHA-256 + Windows PE64 binary into `<data_dir>/updates/`.
pub fn check_and_stage_github_update(data_dir: &Path) -> UpdateStateSnapshot {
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
    let Some(clean_ver) = canonical_safe_version(&latest_tag) else {
        return UpdateStateSnapshot {
            status: "error".to_string(),
            message_en: "Invalid version tag returned from GitHub.".to_string(),
            message_vi: "Thẻ phiên bản từ GitHub không hợp lệ.".to_string(),
            ..Default::default()
        };
    };
    let release_url = release
        .html_url
        .filter(|u| is_trusted_update_url(u))
        .unwrap_or_else(|| GITHUB_RELEASES_PAGE.to_string());

    let (current_exe_sig, current_exe_fp) = env::current_exe()
        .map(|p| verify_authenticode_signature_with_thumbprint(&p))
        .unwrap_or((AuthenticodeStatus::Unsigned, None));

    if !is_newer_version(CURRENT_VERSION, &clean_ver) {
        return UpdateStateSnapshot {
            status: "up_to_date".to_string(),
            current_version: CURRENT_VERSION.to_string(),
            latest_version: clean_ver,
            release_url,
            download_url: String::new(),
            staged_exe_path: None,
            expected_sha256: None,
            authenticode_status: current_exe_sig.as_str().to_string(),
            message_en: format!("You are running the latest version (v{CURRENT_VERSION})."),
            message_vi: format!("Bạn đang dùng phiên bản mới nhất (v{CURRENT_VERSION})."),
        };
    }

    let bin_asset = select_windows_ota_asset(&release.assets);
    let download_url = bin_asset
        .map(|a| a.browser_download_url.clone())
        .filter(|u| is_trusted_update_url(u))
        .unwrap_or_default();

    let mut staged_exe_path: Option<String> = None;
    let mut expected_sha256: Option<String> = None;
    let mut staged_sig_status = current_exe_sig;

    // Require SHA256SUMS.txt manifest before ever staging an executable automatically!
    if let (Some(asset), Some(sum_asset)) = (bin_asset, select_checksums_asset(&release.assets)) {
        if is_trusted_update_url(&asset.browser_download_url)
            && is_trusted_update_url(&sum_asset.browser_download_url)
        {
            if let Ok((sum_status, sum_bytes)) =
                http_get_bytes(&sum_asset.browser_download_url, 256 * 1024)
            {
                if sum_status == 200 {
                    let manifest_txt = String::from_utf8_lossy(&sum_bytes);
                    if let Some(expected_hash) =
                        parse_sha256_manifest_for(&manifest_txt, &asset.name)
                    {
                        if let Ok((dl_status, bin_bytes)) =
                            http_get_bytes(&asset.browser_download_url, 60 * 1024 * 1024)
                        {
                            let actual_hash = sha256_hex(&bin_bytes);
                            if dl_status == 200
                                && verify_windows_pe_executable(&bin_bytes)
                                && crate::mcp::constant_time_eq(
                                    actual_hash.as_bytes(),
                                    expected_hash.as_bytes(),
                                )
                            {
                                let dir = updates_staging_dir(data_dir);
                                let _ = fs::create_dir_all(&dir);
                                #[cfg(unix)]
                                {
                                    use std::os::unix::fs::PermissionsExt;
                                    let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o700));
                                }
                                let fname = staged_binary_filename(&clean_ver);
                                let target_file = dir.join(&fname);
                                let part_file = dir.join(format!("{fname}.part"));
                                let _ = fs::remove_file(&part_file);
                                let _ = fs::remove_file(&target_file);
                                if fs::write(&part_file, &bin_bytes).is_ok()
                                    && fs::rename(&part_file, &target_file).is_ok()
                                {
                                    let (sig, staged_fp) =
                                        verify_authenticode_signature_with_thumbprint(&target_file);
                                    staged_sig_status = sig;
                                    if enforce_authenticode_signer_policy(
                                        current_exe_sig,
                                        current_exe_fp.as_deref(),
                                        sig,
                                        staged_fp.as_deref(),
                                    )
                                    .is_ok()
                                    {
                                        staged_exe_path =
                                            Some(target_file.to_string_lossy().into_owned());
                                        expected_sha256 = Some(expected_hash);
                                    } else {
                                        let _ = fs::remove_file(&target_file);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    let (msg_en, msg_vi) = if staged_exe_path.is_some() {
        if staged_sig_status == AuthenticodeStatus::ValidSigned {
            (
                format!("Shawn v{clean_ver} is downloaded, Authenticode-signed & SHA-256 verified. Click 'Install & Restart'!"),
                format!("Đã tải, xác thực chữ ký Authenticode & SHA-256 cho Shawn v{clean_ver}. Nhấn 'Cập nhật & Khởi động lại'!"),
            )
        } else {
            (
                format!("Shawn v{clean_ver} is downloaded & SHA-256 verified. Click 'Install & Restart' to update!"),
                format!("Đã tải & xác thực SHA-256 cho Shawn v{clean_ver}. Nhấn 'Cập nhật & Khởi động lại'!"),
            )
        }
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
        expected_sha256,
        authenticode_status: staged_sig_status.as_str().to_string(),
        message_en: msg_en,
        message_vi: msg_vi,
    }
}

/// Atomically replaces the currently running `Shawn.exe` with the verified staged executable
/// directly from the SHA-256 + Authenticode-verified in-memory buffer (zero TOCTOU race!) and restarts cleanly.
pub fn apply_staged_update_and_restart(
    data_dir: &Path,
    staged_path: &Path,
    expected_sha256: &str,
) -> Result<(), String> {
    if expected_sha256.len() != 64 || !expected_sha256.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("Missing SHA-256 digest for staged update; refusing unverified binary.".to_string());
    }

    // Ensure staged_path resides strictly inside `<data_dir>/updates/`
    let staging_root = updates_staging_dir(data_dir)
        .canonicalize()
        .map_err(|e| format!("Invalid update staging directory: {e}"))?;
    let canonical_staged = staged_path
        .canonicalize()
        .map_err(|e| format!("Staged update file not found: {e}"))?;
    if !canonical_staged.starts_with(&staging_root) {
        return Err("Refusing update file outside private staging directory.".to_string());
    }

    let current_exe =
        env::current_exe().map_err(|e| format!("Could not locate current executable: {e}"))?;

    // Verify Authenticode signature, revocation, AND publisher certificate thumbprint pin!
    let (cur_sig, cur_fp) = verify_authenticode_signature_with_thumbprint(&current_exe);
    let (staged_sig, staged_fp) = verify_authenticode_signature_with_thumbprint(&canonical_staged);
    if let Err(err) =
        enforce_authenticode_signer_policy(cur_sig, cur_fp.as_deref(), staged_sig, staged_fp.as_deref())
    {
        let _ = fs::remove_file(&canonical_staged);
        return Err(err);
    }

    let bytes = fs::read(&canonical_staged)
        .map_err(|e| format!("Could not read staged update file: {e}"))?;
    if !verify_native_platform_executable(&bytes) {
        return Err("Staged executable failed binary structure verification.".to_string());
    }
    let actual_hash = sha256_hex(&bytes);
    if !crate::mcp::constant_time_eq(
        actual_hash.as_bytes(),
        expected_sha256.to_ascii_lowercase().as_bytes(),
    ) {
        let _ = fs::remove_file(&canonical_staged);
        return Err("SHA-256 integrity mismatch! Update aborted for your safety.".to_string());
    }

    let backup_exe = current_exe.with_extension("old.exe");
    let _ = fs::remove_file(&backup_exe);

    fs::rename(&current_exe, &backup_exe).map_err(|e| {
        format!(
            "Permission denied renaming active binary ({e}). Try downloading from GitHub Release page."
        )
    })?;

    // Write directly from the verified in-memory buffer (`bytes`) to eliminate TOCTOU!
    if let Err(write_err) = fs::write(&current_exe, &bytes) {
        let _ = fs::rename(&backup_exe, &current_exe);
        return Err(format!("Failed writing updated executable: {write_err}"));
    }

    Command::new(&current_exe)
        .spawn()
        .map_err(|e| format!("Updated binary written, but auto-restart failed: {e}"))?;

    Ok(())
}
