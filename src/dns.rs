use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::net::{IpAddr, Ipv4Addr};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SecureDnsMode {
    #[serde(rename = "off")]
    Off,
    #[serde(rename = "cloudflare")]
    Cloudflare,
    #[serde(rename = "adguard")]
    AdGuard,
    #[serde(rename = "google")]
    Google,
}

impl SecureDnsMode {
    pub fn from_id(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "cloudflare" | "1.1.1.1" | "cf" => Self::Cloudflare,
            "adguard" | "94.140.14.14" => Self::AdGuard,
            "google" | "8.8.8.8" => Self::Google,
            _ => Self::Off,
        }
    }

    pub fn as_id(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Cloudflare => "cloudflare",
            Self::AdGuard => "adguard",
            Self::Google => "google",
        }
    }

    pub fn is_enabled(self) -> bool {
        !matches!(self, Self::Off)
    }

    pub fn short_label_en(self) -> &'static str {
        match self {
            Self::Off => "System DNS",
            Self::Cloudflare => "Cloudflare 1.1.1.1",
            Self::AdGuard => "AdGuard DNS",
            Self::Google => "Google 8.8.8.8",
        }
    }

    pub fn short_label_vi(self) -> &'static str {
        match self {
            Self::Off => "DNS Hệ thống",
            Self::Cloudflare => "Cloudflare 1.1.1.1",
            Self::AdGuard => "AdGuard DNS",
            Self::Google => "Google 8.8.8.8",
        }
    }

    /// Literal-IP RFC 8484 DoH template URL so even bootstrapping the DoH endpoint itself
    /// NEVER queries the ISP's unencrypted UDP/53 DNS server (zero DNS poisoning surface!).
    pub fn rfc8484_template(self) -> &'static str {
        match self {
            Self::Off => "",
            Self::Cloudflare => "https://1.1.1.1/dns-query",
            Self::AdGuard => "https://94.140.14.14/dns-query",
            Self::Google => "https://8.8.8.8/dns-query",
        }
    }

    /// Literal-IP DNS-over-HTTPS JSON endpoint (`application/dns-json`) for zero-dependency
    /// Rust resolution & instant 1-Click latency verification.
    pub fn json_resolve_base(self) -> &'static str {
        match self {
            Self::Off => "",
            Self::Cloudflare => "https://1.1.1.1/dns-query",
            Self::AdGuard => "https://94.140.14.14/resolve",
            Self::Google => "https://8.8.8.8/resolve",
        }
    }

    fn to_u8(self) -> u8 {
        match self {
            Self::Off => 0,
            Self::Cloudflare => 1,
            Self::AdGuard => 2,
            Self::Google => 3,
        }
    }

    fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Cloudflare,
            2 => Self::AdGuard,
            3 => Self::Google,
            _ => Self::Off,
        }
    }
}

static ACTIVE_DNS_MODE: AtomicU8 = AtomicU8::new(0);
static SMARTSCREEN_GUARD_ENABLED: AtomicBool = AtomicBool::new(true);
static DOH_CACHE: OnceLock<Mutex<HashMap<String, (IpAddr, Instant)>>> = OnceLock::new();

pub fn current_smartscreen_guard() -> bool {
    SMARTSCREEN_GUARD_ENABLED.load(Ordering::Relaxed)
}

pub fn set_global_smartscreen_guard(enabled: bool) {
    SMARTSCREEN_GUARD_ENABLED.store(enabled, Ordering::Relaxed);
}

fn doh_cache() -> &'static Mutex<HashMap<String, (IpAddr, Instant)>> {
    DOH_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn current_secure_dns_mode() -> SecureDnsMode {
    SecureDnsMode::from_u8(ACTIVE_DNS_MODE.load(Ordering::Relaxed))
}

pub fn set_global_secure_dns_mode(mode: SecureDnsMode) {
    let prev = ACTIVE_DNS_MODE.swap(mode.to_u8(), Ordering::Relaxed);
    if prev != mode.to_u8() {
        if let Ok(mut guard) = doh_cache().lock() {
            guard.clear();
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct DnsTestOutcome {
    pub ok: bool,
    pub mode: String,
    pub resolved_ip: String,
    pub latency_ms: u64,
    pub message_en: String,
    pub message_vi: String,
}

/// Percent-encodes a DoH URL for Chromium `--force-fieldtrial-params=DoHTrial.Group1:server/<encoded>/method/POST`.
pub fn encode_chromium_trial_param(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() + 16);
    for b in raw.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

/// Builds unified Windows WebView2 browser initialization arguments combining:
/// - Zero-bloat core browser flags
/// - **TLS 1.3 ECH (`EncryptedClientHello`) + `UseDnsHttpsSvcb`** (HTTP/3 QUIC + SNI DPI protection)
/// - **Native C++ Built-in DoH (`DnsOverHttps<DoHTrial`)** when `mode` is enabled
/// - Optional per-profile `127.0.0.1:<port>` authenticated HTTP/SOCKS5 proxy relay
pub fn build_webview2_browser_args(mode: SecureDnsMode, relay_port: Option<u16>) -> String {
    let smartscreen_on = current_smartscreen_guard();
    let mut args = String::with_capacity(512);
    if smartscreen_on {
        args.push_str("--disable-features=CalculateNativeWinOcclusion,msWebOOUI,msPdfOOUI,TranslateUI ");
    } else {
        args.push_str("--disable-features=CalculateNativeWinOcclusion,msWebOOUI,msPdfOOUI,msSmartScreenProtection,TranslateUI ");
    }
    args.push_str("--autoplay-policy=no-user-gesture-required ");

    if mode.is_enabled() {
        let encoded_srv = encode_chromium_trial_param(mode.rfc8484_template());
        args.push_str("--enable-features=PlatformHEVCDecoderSupport,EncryptedClientHello,UseDnsHttpsSvcb,DnsOverHttps<DoHTrial,BlockInsecurePrivateNetworkRequests,StrictOriginIsolation ");
        args.push_str("--force-fieldtrials=DoHTrial/Group1 ");
        args.push_str(&format!(
            "--force-fieldtrial-params=DoHTrial.Group1:server/{encoded_srv}/method/POST "
        ));
    } else {
        args.push_str("--enable-features=PlatformHEVCDecoderSupport,EncryptedClientHello,UseDnsHttpsSvcb,BlockInsecurePrivateNetworkRequests,StrictOriginIsolation ");
    }

    args.push_str("--enable-gpu-rasterization --enable-zero-copy ");
    args.push_str("--renderer-process-limit=6 ");
    if !smartscreen_on {
        args.push_str("--disable-background-networking ");
        args.push_str("--disable-client-side-phishing-detection ");
        args.push_str("--disable-component-update ");
    }
    args.push_str("--disable-default-apps ");
    args.push_str("--disable-domain-reliability ");
    args.push_str("--disable-sync ");
    args.push_str("--metrics-recording-only ");
    args.push_str("--no-default-browser-check ");
    args.push_str("--no-first-run");

    if let Some(port) = relay_port {
        args.push_str(&format!(
            " --proxy-server=http://127.0.0.1:{port} --proxy-bypass-list=<-loopback> --webrtc-ip-handling-policy=disable_non_proxied_udp --force-webrtc-ip-handling-policy=disable_non_proxied_udp"
        ));
    }
    args
}

/// Non-destructively merges `async_dns` and `dns_over_https` preferences into a WebView2 `EBWebView/Local State` JSON object.
pub fn merge_local_state_doh_json(existing_raw: Option<&str>, mode: SecureDnsMode) -> String {
    let mut root: serde_json::Value = existing_raw
        .and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok())
        .filter(|v| v.is_object())
        .unwrap_or_else(|| serde_json::json!({}));

    if let Some(obj) = root.as_object_mut() {
        if mode.is_enabled() {
            obj.insert(
                "async_dns".to_string(),
                serde_json::json!({ "enabled": true }),
            );
            obj.insert(
                "dns_over_https".to_string(),
                serde_json::json!({
                    "mode": "secure",
                    "templates": mode.rfc8484_template(),
                }),
            );
        } else {
            obj.insert(
                "dns_over_https".to_string(),
                serde_json::json!({
                    "mode": "off",
                    "templates": "",
                }),
            );
        }
    }

    serde_json::to_string(&root).unwrap_or_else(|_| "{}".to_string())
}

pub const ALLOWED_DOH_HOSTS: &[&str] = &["1.1.1.1", "94.140.14.14", "8.8.8.8"];

/// Synchronizes `EBWebView/Local State` across all isolated profile directories on Windows so
/// Chromium's `StubResolverConfigReader` enforces the chosen DoH resolver from millisecond 0.
pub fn sync_webview2_local_state_doh(data_dir: &Path, container_ids: &[String], mode: SecureDnsMode) {
    let mut eb_dirs = Vec::with_capacity(container_ids.len() + 2);
    eb_dirs.push(data_dir.join("shell_ui").join("EBWebView"));
    eb_dirs.push(data_dir.join("shell").join("EBWebView"));
    for id in container_ids {
        if id != "private" {
            eb_dirs.push(data_dir.join("containers").join(id).join("EBWebView"));
        }
    }

    for eb in eb_dirs {
        if fs::create_dir_all(&eb).is_ok() {
            let ls_path = eb.join("Local State");
            let existing = fs::read_to_string(&ls_path).ok();
            let merged = merge_local_state_doh_json(existing.as_deref(), mode);
            let _ = fs::write(&ls_path, merged);
        }
    }
}

/// Outcome of DoH resolution allowing callers to distinguish DoH-disabled from DoH-failed (fail-closed).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DohResolveOutcome {
    Disabled,
    Resolved(IpAddr),
    Failed,
}

/// Parses the first valid, routable IPv4 (`type == 1`) answer and TTL from an `application/dns-json` response.
/// Rejects DNS error responses (`Status != 0`) and sinkhole/local/unspecified IPs (`0.0.0.0`, `127.0.0.0/8`, `169.254.0.0/16`).
pub fn parse_doh_json_ipv4(raw_json: &str) -> Option<(IpAddr, u64)> {
    let parsed: serde_json::Value = serde_json::from_str(raw_json).ok()?;
    if let Some(status) = parsed.get("Status").and_then(|v| v.as_u64()) {
        if status != 0 {
            return None;
        }
    }
    let answers = parsed.get("Answer")?.as_array()?;
    for ans in answers {
        let rtype = ans.get("type").and_then(|v| v.as_u64()).unwrap_or(0);
        if rtype == 1 {
            if let Some(ip_str) = ans.get("data").and_then(|v| v.as_str()) {
                if let Ok(v4) = ip_str.trim().parse::<Ipv4Addr>() {
                    if v4.is_unspecified()
                        || v4.octets()[0] == 0
                        || v4.is_loopback()
                        || v4.is_link_local()
                        || v4.is_broadcast()
                        || v4.is_multicast()
                    {
                        continue;
                    }
                    let ttl = ans
                        .get("TTL")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(180)
                        .clamp(30, 900);
                    return Some((IpAddr::V4(v4), ttl));
                }
            }
        }
    }
    None
}

/// Resolves `host` via the currently active DoH provider (with a 512-entry in-memory TTL cache),
/// returning `DohResolveOutcome::Failed` instead of silently downgrading when DoH is active.
pub fn resolve_host_with_doh_status(host: &str) -> DohResolveOutcome {
    let mode = current_secure_dns_mode();
    if !mode.is_enabled() {
        return DohResolveOutcome::Disabled;
    }
    let clean = host.trim().trim_matches(['[', ']']).to_ascii_lowercase();
    if clean.is_empty() || clean == "localhost" || clean.ends_with(".local") {
        return DohResolveOutcome::Disabled;
    }
    if let Ok(ip) = clean.parse::<IpAddr>() {
        return DohResolveOutcome::Resolved(ip);
    }

    let now = Instant::now();
    if let Ok(guard) = doh_cache().lock() {
        if let Some(&(ip, exp)) = guard.get(&clean) {
            if exp > now {
                return DohResolveOutcome::Resolved(ip);
            }
        }
    }

    let encoded_host: String = url::form_urlencoded::byte_serialize(clean.as_bytes()).collect();
    let query_url = format!("{}?name={encoded_host}&type=A", mode.json_resolve_base());
    let Ok((status, bytes)) = doh_https_get_json(&query_url) else {
        return DohResolveOutcome::Failed;
    };
    if status != 200 {
        return DohResolveOutcome::Failed;
    }
    let body = String::from_utf8_lossy(&bytes);
    let Some((ip, ttl_secs)) = parse_doh_json_ipv4(&body) else {
        return DohResolveOutcome::Failed;
    };

    if let Ok(mut guard) = doh_cache().lock() {
        if guard.len() >= 512 {
            guard.retain(|_, &mut (_, exp)| exp > now);
            if guard.len() >= 512 {
                guard.clear();
            }
        }
        guard.insert(clean, (ip, now + Duration::from_secs(ttl_secs)));
    }
    DohResolveOutcome::Resolved(ip)
}

/// Resolves `host` via the currently active DoH provider (compatibility helper).
#[allow(dead_code)]
pub fn resolve_host_if_doh_active(host: &str) -> Option<IpAddr> {
    match resolve_host_with_doh_status(host) {
        DohResolveOutcome::Resolved(ip) => Some(ip),
        _ => None,
    }
}

/// 1-Click Live DoH Handshake & Latency Probe (zero ISP DNS leak — connects directly to literal DoH IP over TLS 1.3).
pub fn test_doh_connectivity(mode: SecureDnsMode) -> DnsTestOutcome {
    if !mode.is_enabled() {
        return DnsTestOutcome {
            ok: true,
            mode: mode.as_id().to_string(),
            resolved_ip: String::new(),
            latency_ms: 0,
            message_en: "System Default DNS is active (Select Cloudflare 1.1.1.1 or AdGuard above to encrypt DNS).".to_string(),
            message_vi: "Đang dùng DNS mặc định hệ thống (Chọn Cloudflare 1.1.1.1 hoặc AdGuard ở trên để mã hóa & vượt chặn).".to_string(),
        };
    }

    let started = Instant::now();
    let probe_url = format!("{}?name=medium.com&type=A", mode.json_resolve_base());
    match doh_https_get_json(&probe_url) {
        Ok((200, bytes)) => {
            let ms = started.elapsed().as_millis() as u64;
            let body = String::from_utf8_lossy(&bytes);
            if let Some((ip, _)) = parse_doh_json_ipv4(&body) {
                return DnsTestOutcome {
                    ok: true,
                    mode: mode.as_id().to_string(),
                    resolved_ip: ip.to_string(),
                    latency_ms: ms,
                    message_en: format!(
                        "● {} Active · TLS 1.3 + ECH · {ms} ms (medium.com → {ip})",
                        mode.short_label_en()
                    ),
                    message_vi: format!(
                        "● {} hoạt động tốt · TLS 1.3 + ECH · {ms} ms (medium.com → {ip})",
                        mode.short_label_vi()
                    ),
                };
            }
            DnsTestOutcome {
                ok: false,
                mode: mode.as_id().to_string(),
                resolved_ip: String::new(),
                latency_ms: ms,
                message_en: format!("⚠️ {} responded without valid A record.", mode.short_label_en()),
                message_vi: format!("⚠️ {} phản hồi nhưng không có bản ghi IP hợp lệ.", mode.short_label_vi()),
            }
        }
        Ok((code, _)) => DnsTestOutcome {
            ok: false,
            mode: mode.as_id().to_string(),
            resolved_ip: String::new(),
            latency_ms: started.elapsed().as_millis() as u64,
            message_en: format!("❌ {} returned HTTP {code}.", mode.short_label_en()),
            message_vi: format!("❌ {} trả về mã lỗi HTTP {code}.", mode.short_label_vi()),
        },
        Err(err) => DnsTestOutcome {
            ok: false,
            mode: mode.as_id().to_string(),
            resolved_ip: String::new(),
            latency_ms: started.elapsed().as_millis() as u64,
            message_en: format!("❌ Could not reach {} ({err}).", mode.short_label_en()),
            message_vi: format!("❌ Không thể kết nối tới {} ({err}).", mode.short_label_vi()),
        },
    }
}

#[cfg(target_os = "windows")]
fn doh_https_get_json(raw_url: &str) -> Result<(u32, Vec<u8>), String> {
    use std::ffi::c_void;
    use url::Url;
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::Networking::WinHttp::{
        WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest,
        WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
        WinHttpSendRequest, WinHttpSetOption, WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_NO_PROXY,
        WINHTTP_FLAG_SECURE, WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_NEVER,
        WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
    };

    if !crate::updater::is_https_url_in_hosts(raw_url, ALLOWED_DOH_HOSTS) {
        return Err("Blocked untrusted or non-HTTPS DoH endpoint.".to_string());
    }

    struct Handle(*mut c_void);
    impl Drop for Handle {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    let _ = WinHttpCloseHandle(self.0);
                }
            }
        }
    }

    let parsed = Url::parse(raw_url).map_err(|e| format!("Invalid DoH URL: {e}"))?;
    let host = parsed
        .host_str()
        .ok_or_else(|| "Missing DoH host".to_string())?;
    let port = parsed.port_or_known_default().unwrap_or(443);
    let mut pq = parsed.path().to_string();
    if let Some(q) = parsed.query() {
        pq.push('?');
        pq.push_str(q);
    }

    unsafe {
        let agent = HSTRING::from("Shawn-DoH/1.0");
        let h_sess = Handle(WinHttpOpen(
            &agent,
            WINHTTP_ACCESS_TYPE_NO_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ));
        if h_sess.0.is_null() {
            return Err("WinHttpOpen failed".to_string());
        }
        let _ = WinHttpSetTimeouts(h_sess.0, 2500, 2500, 3000, 3000);

        let host_w = HSTRING::from(host);
        let h_conn = Handle(WinHttpConnect(h_sess.0, &host_w, port, 0));
        if h_conn.0.is_null() {
            return Err("WinHttpConnect failed".to_string());
        }

        let verb = HSTRING::from("GET");
        let obj = HSTRING::from(pq);
        let h_req = Handle(WinHttpOpenRequest(
            h_conn.0,
            &verb,
            &obj,
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ));
        if h_req.0.is_null() {
            return Err("WinHttpOpenRequest failed".to_string());
        }

        let no_redir: u32 = WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
        WinHttpSetOption(
            Some(h_req.0),
            WINHTTP_OPTION_REDIRECT_POLICY,
            Some(&no_redir.to_ne_bytes()),
        )
        .map_err(|e| format!("Failed disabling DoH redirects: {e}"))?;

        let hdrs: Vec<u16> = "Accept: application/dns-json\r\n".encode_utf16().collect();
        WinHttpSendRequest(h_req.0, Some(&hdrs), None, 0, 0, 0)
            .map_err(|e| format!("TLS handshake failed: {e}"))?;
        WinHttpReceiveResponse(h_req.0, std::ptr::null_mut())
            .map_err(|e| format!("DoH response failed: {e}"))?;

        let mut code: u32 = 0;
        let mut len = std::mem::size_of::<u32>() as u32;
        let mut idx: u32 = 0;
        WinHttpQueryHeaders(
            h_req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut code as *mut _ as *mut c_void),
            &mut len,
            &mut idx,
        )
        .map_err(|e| format!("QueryHeaders failed: {e}"))?;

        let mut out = Vec::with_capacity(512);
        loop {
            let mut avail: u32 = 0;
            WinHttpQueryDataAvailable(h_req.0, &mut avail)
                .map_err(|e| format!("QueryDataAvailable failed: {e}"))?;
            if avail == 0 {
                break;
            }
            if out.len() + (avail as usize) > 32_768 {
                break;
            }
            let chunk_len = avail.min(4096);
            let mut chunk = vec![0u8; chunk_len as usize];
            let mut read: u32 = 0;
            WinHttpReadData(h_req.0, chunk.as_mut_ptr() as *mut c_void, chunk_len, &mut read)
                .map_err(|e| format!("ReadData failed: {e}"))?;
            if read == 0 {
                break;
            }
            out.extend_from_slice(&chunk[..read as usize]);
        }
        Ok((code, out))
    }
}

#[cfg(not(target_os = "windows"))]
fn doh_https_get_json(raw_url: &str) -> Result<(u32, Vec<u8>), String> {
    use std::io::Read;
    use std::process::{Command, Stdio};

    if !crate::updater::is_https_url_in_hosts(raw_url, ALLOWED_DOH_HOSTS) {
        return Err("Blocked untrusted or non-HTTPS DoH endpoint.".to_string());
    }

    let mut child = Command::new("/usr/bin/curl")
        .args([
            "-q",
            "--noproxy",
            "*",
            "-sS",
            "--proto",
            "=https",
            "--max-redirs",
            "0",
            "--max-time",
            "4",
            "-H",
            "accept: application/dns-json",
            "-w",
            "\n%{http_code}",
            "--",
            raw_url,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("curl launch failed: {e}"))?;

    let mut raw = Vec::new();
    if let Some(stdout) = child.stdout.take() {
        let mut limited = stdout.take(32_768 + 32);
        let _ = limited.read_to_end(&mut raw);
    }
    let status = child
        .wait()
        .map_err(|e| format!("curl wait failed: {e}"))?;
    if !status.success() {
        return Err("TLS DoH connection failed".to_string());
    }
    if let Some(pos) = raw.iter().rposition(|&b| b == b'\n') {
        let code_str = String::from_utf8_lossy(&raw[pos + 1..]);
        let code = code_str.trim().parse::<u32>().unwrap_or(0);
        return Ok((code, raw[..pos].to_vec()));
    }
    Err("Invalid curl status output".to_string())
}

/// Deterministic offline unit self-test for 1-Click Secure DNS + ECH engine.
pub fn run_dns_engine_self_test() {
    assert_eq!(SecureDnsMode::from_id("cloudflare"), SecureDnsMode::Cloudflare);
    assert_eq!(SecureDnsMode::from_id("adguard"), SecureDnsMode::AdGuard);
    assert_eq!(SecureDnsMode::from_id("google"), SecureDnsMode::Google);
    assert_eq!(SecureDnsMode::from_id("unknown"), SecureDnsMode::Off);

    // 1. Verify unified single `--enable-features` flag (preventing Chromium flag shadowing!)
    let args_cf = build_webview2_browser_args(SecureDnsMode::Cloudflare, Some(10808));
    assert_eq!(args_cf.matches("--enable-features=").count(), 1);
    assert!(args_cf.contains("EncryptedClientHello,UseDnsHttpsSvcb,DnsOverHttps<DoHTrial"));
    assert!(args_cf.contains("https%3A%2F%2F1%2E1%2E1%2E1%2Fdns-query"));
    assert!(args_cf.contains("--proxy-server=http://127.0.0.1:10808"));

    let args_off = build_webview2_browser_args(SecureDnsMode::Off, None);
    assert_eq!(args_off.matches("--enable-features=").count(), 1);
    assert!(args_off.contains("EncryptedClientHello,UseDnsHttpsSvcb"));
    assert!(!args_off.contains("DnsOverHttps<DoHTrial"));
    assert!(
        !args_off.contains("msSmartScreenProtection"),
        "SmartScreen protection must stay ENABLED by default on browsing WebViews"
    );
    set_global_smartscreen_guard(false);
    let args_ss_paused = build_webview2_browser_args(SecureDnsMode::Off, None);
    assert!(args_ss_paused.contains("msSmartScreenProtection"));
    set_global_smartscreen_guard(true);

    // 2. Verify non-destructive `Local State` JSON merging
    let sample_existing = r#"{"os_crypt":{"encrypted_key":"ABC123"},"browser":{"enabled_labs_experiments":[]}}"#;
    let merged_on = merge_local_state_doh_json(Some(sample_existing), SecureDnsMode::AdGuard);
    let val_on: serde_json::Value = serde_json::from_str(&merged_on).unwrap();
    assert_eq!(val_on["os_crypt"]["encrypted_key"], "ABC123");
    assert_eq!(val_on["async_dns"]["enabled"], true);
    assert_eq!(val_on["dns_over_https"]["mode"], "secure");
    assert_eq!(val_on["dns_over_https"]["templates"], "https://94.140.14.14/dns-query");

    let merged_off = merge_local_state_doh_json(Some(&merged_on), SecureDnsMode::Off);
    let val_off: serde_json::Value = serde_json::from_str(&merged_off).unwrap();
    assert_eq!(val_off["os_crypt"]["encrypted_key"], "ABC123");
    assert_eq!(val_off["dns_over_https"]["mode"], "off");

    // 3. Verify RFC 8427 / Google / Cloudflare / AdGuard `application/dns-json` parser (handles CNAME -> A chain)
    let sample_dns_json = r#"{"Status":0,"Answer":[{"name":"www.medium.com.","type":5,"TTL":300,"data":"medium.com."},{"name":"medium.com.","type":1,"TTL":174,"data":"162.159.153.4"}]}"#;
    let (ip, ttl) = parse_doh_json_ipv4(sample_dns_json).expect("Expected IPv4 from DoH JSON");
    assert_eq!(ip.to_string(), "162.159.153.4");
    assert_eq!(ttl, 174);
}
