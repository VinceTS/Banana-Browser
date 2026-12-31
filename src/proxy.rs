use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::net::{IpAddr, Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use url::Url;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProxyScheme {
    Http,
    Socks5,
}

impl ProxyScheme {
    pub fn label(self) -> &'static str {
        match self {
            ProxyScheme::Http => "HTTP",
            ProxyScheme::Socks5 => "SOCKS5",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedProxySpec {
    pub scheme: ProxyScheme,
    pub host: String,
    pub port: u16,
    pub auth: Option<(String, String)>,
}

impl ParsedProxySpec {
    /// Masked UI badge (e.g. `"SOCKS5 · 103.14.22.9:1080 🔒"`) that never exposes passwords on screen.
    pub fn display_badge(&self) -> String {
        let lock = if self.auth.is_some() { " (Auth)" } else { "" };
        format!("{} · {}:{}{}", self.scheme.label(), self.host, self.port, lock)
    }

    /// Canonical string persisted in `profiles.json` so round-trip editing preserves all fields cleanly.
    pub fn to_canonical_string(&self) -> String {
        let proto = match self.scheme {
            ProxyScheme::Http => "http",
            ProxyScheme::Socks5 => "socks5",
        };
        if let Some((ref u, ref p)) = self.auth {
            let u_enc: String = url::form_urlencoded::byte_serialize(u.as_bytes()).collect();
            let p_enc: String = url::form_urlencoded::byte_serialize(p.as_bytes()).collect();
            format!("{proto}://{u_enc}:{p_enc}@{}:{}", self.host, self.port)
        } else {
            format!("{proto}://{}:{}", self.host, self.port)
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct ProxyTestOutcome {
    pub ok: bool,
    pub ip: String,
    pub country: String,
    pub latency_ms: u64,
    pub scheme: String,
    pub message_en: String,
    pub message_vi: String,
}

/// Parses all common commercial & developer proxy strings:
/// - `""` -> `Ok(None)` (Direct connection)
/// - `http://user:pass@host:port` / `https://user:pass@host:port`
/// - `socks5://user:pass@host:port` / `socks5h://host:port`
/// - `host:port:user:pass` (Vietnamese & global proxy provider shorthand, defaults to HTTP)
/// - `socks5:host:port:user:pass` / `http:host:port:user:pass`
/// - `user:pass@host:port`
/// - `host:port`
pub fn parse_proxy_spec(raw: &str) -> Result<Option<ParsedProxySpec>, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }

    // Case A: Standard URL scheme (`http://`, `https://`, `socks5://`, `socks5h://`, `socks://`)
    if trimmed.contains("://") {
        let parsed = Url::parse(trimmed)
            .map_err(|_| "Invalid proxy URL format (expected http://host:port or socks5://host:port)".to_string())?;
        let scheme = match parsed.scheme().to_ascii_lowercase().as_str() {
            "http" => ProxyScheme::Http,
            "https" => {
                return Err(
                    "TLS-encrypted HTTPS proxies (https://) are not supported yet; refusing to downgrade credentials to plaintext HTTP. Use http:// or socks5://."
                        .to_string(),
                )
            }
            "socks5" | "socks5h" | "socks" => ProxyScheme::Socks5,
            other => {
                return Err(format!(
                    "Unsupported proxy protocol '{other}' (use http:// or socks5://)"
                ))
            }
        };
        let host = parsed
            .host_str()
            .filter(|h| !h.is_empty())
            .ok_or_else(|| "Proxy host is missing.".to_string())?
            .to_string();
        let port = parsed
            .port()
            .ok_or_else(|| "Proxy port is missing (e.g. :8080 or :1080).".to_string())?;
        if port == 0 {
            return Err("Proxy port must be between 1 and 65535.".to_string());
        }
        let user = percent_decode(parsed.username());
        let pass = parsed.password().map(percent_decode).unwrap_or_default();
        let auth = if !user.is_empty() || !pass.is_empty() {
            Some((user, pass))
        } else {
            None
        };
        return Ok(Some(ParsedProxySpec {
            scheme,
            host,
            port,
            auth,
        }));
    }

    // Case B: `user:pass@host:port` without `://`
    if trimmed.contains('@') {
        return parse_proxy_spec(&format!("http://{trimmed}"));
    }

    // Case C: Colon-separated shorthand (`host:port`, `host:port:user:pass`, or `socks5:host:port:user:pass`)
    let parts: Vec<&str> = trimmed.split(':').collect();
    match parts.as_slice() {
        [host, port_s] => {
            let port = parse_port(port_s)?;
            validate_host(host)?;
            Ok(Some(ParsedProxySpec {
                scheme: ProxyScheme::Http,
                host: (*host).to_string(),
                port,
                auth: None,
            }))
        }
        [proto_s, host, port_s]
            if proto_s.eq_ignore_ascii_case("socks5")
                || proto_s.eq_ignore_ascii_case("socks")
                || proto_s.eq_ignore_ascii_case("http") =>
        {
            let scheme = if proto_s.to_ascii_lowercase().starts_with("socks") {
                ProxyScheme::Socks5
            } else {
                ProxyScheme::Http
            };
            let port = parse_port(port_s)?;
            validate_host(host)?;
            Ok(Some(ParsedProxySpec {
                scheme,
                host: (*host).to_string(),
                port,
                auth: None,
            }))
        }
        [host, port_s, user, pass @ ..]
            if !host.eq_ignore_ascii_case("socks5")
                && !host.eq_ignore_ascii_case("socks")
                && !host.eq_ignore_ascii_case("http")
                && !pass.is_empty() =>
        {
            let port = parse_port(port_s)?;
            validate_host(host)?;
            let password = pass.join(":");
            Ok(Some(ParsedProxySpec {
                scheme: ProxyScheme::Http,
                host: (*host).to_string(),
                port,
                auth: Some(((*user).to_string(), password)),
            }))
        }
        [proto_s, host, port_s, user, pass @ ..]
            if (proto_s.eq_ignore_ascii_case("socks5")
                || proto_s.eq_ignore_ascii_case("socks")
                || proto_s.eq_ignore_ascii_case("http"))
                && !pass.is_empty() =>
        {
            let scheme = if proto_s.to_ascii_lowercase().starts_with("socks") {
                ProxyScheme::Socks5
            } else {
                ProxyScheme::Http
            };
            let port = parse_port(port_s)?;
            validate_host(host)?;
            let password = pass.join(":");
            Ok(Some(ParsedProxySpec {
                scheme,
                host: (*host).to_string(),
                port,
                auth: Some(((*user).to_string(), password)),
            }))
        }
        _ => Err(
            "Invalid proxy format. Use host:port, host:port:user:pass, http://user:pass@host:port, or socks5://user:pass@host:port"
                .to_string(),
        ),
    }
}

fn parse_port(s: &str) -> Result<u16, String> {
    let p = s
        .trim()
        .parse::<u16>()
        .map_err(|_| format!("Invalid proxy port '{s}'"))?;
    if p == 0 {
        return Err("Proxy port cannot be 0.".to_string());
    }
    Ok(p)
}

fn validate_host(h: &str) -> Result<(), String> {
    let t = h.trim();
    if t.is_empty() || t.contains(char::is_whitespace) || t.contains('/') {
        return Err(format!("Invalid proxy hostname '{h}'"));
    }
    Ok(())
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Pure-Rust Base64 encoder (RFC 4648) for `Proxy-Authorization: Basic` (`0 KB` crate dependency).
pub fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;

        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

const MAX_PROXY_CONCURRENT_CONNS: usize = 128;

struct ActiveConnGuard(Arc<AtomicUsize>);
impl Drop for ActiveConnGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

struct RelaySlot {
    local_port: u16,
    upstream: Arc<RwLock<Option<ParsedProxySpec>>>,
    stop_flag: Arc<AtomicBool>,
}

fn shutdown_relay_slot(slot: &RelaySlot) {
    slot.stop_flag.store(true, Ordering::SeqCst);
    if let Ok(mut g) = slot.upstream.write() {
        *g = None;
    }
    if slot.local_port > 0 {
        let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), slot.local_port);
        let _ = TcpStream::connect_timeout(&addr, Duration::from_millis(80));
    }
}

/// Manages zero-popup `127.0.0.1:<port>` loopback HTTP proxy relays per Container ID.
///
/// Key advantages:
/// 1. Transparently handles both **HTTP Basic Auth** and **SOCKS5 RFC 1929 Username/Password Auth**
///    (which Chromium / WebView2 and WKWebView do NOT support natively without blocking auth popups!).
/// 2. Live atomic proxy hot-swapping: because the profile's `WebView` connects to `127.0.0.1:<local_port>`,
///    updating `upstream` inside `RwLock` switches the profile's exit IP **instantly on the next request**
///    without wiping cookies or restarting the browser!
/// 3. Fail-closed & clean socket teardown: removing a profile or clearing its proxy shuts down the
///    loopback listener immediately and NEVER falls back to an unproxied open relay.
#[derive(Default)]
pub struct ProxyRelayManager {
    relays: Mutex<HashMap<String, RelaySlot>>,
}

impl Drop for ProxyRelayManager {
    fn drop(&mut self) {
        if let Ok(mut map) = self.relays.lock() {
            for (_, slot) in map.drain() {
                shutdown_relay_slot(&slot);
            }
        }
    }
}

impl ProxyRelayManager {
    pub fn new() -> Self {
        Self {
            relays: Mutex::new(HashMap::new()),
        }
    }

    /// Ensures a local loopback proxy port is bound on `127.0.0.1` for `profile_id` when `proxy_raw`
    /// is non-empty, updates an existing relay slot atomically in memory when swapping proxies,
    /// or tears down and closes the listener cleanly when `proxy_raw` is cleared (`""`).
    pub fn sync_profile_proxy(&self, profile_id: &str, proxy_raw: &str) -> Result<Option<u16>, String> {
        let parsed = parse_proxy_spec(proxy_raw)?;
        let mut map = self
            .relays
            .lock()
            .map_err(|_| "Proxy relay mutex poisoned".to_string())?;

        let Some(spec) = parsed else {
            // Fail-closed teardown: when proxy is cleared, shut down and remove any existing listener!
            if let Some(slot) = map.remove(profile_id) {
                shutdown_relay_slot(&slot);
            }
            return Ok(None);
        };

        if let Some(slot) = map.get(profile_id) {
            if let Ok(mut guard) = slot.upstream.write() {
                *guard = Some(spec);
            }
            return Ok(Some(slot.local_port));
        }

        let listener = TcpListener::bind("127.0.0.1:0")
            .map_err(|e| format!("Could not bind local proxy relay on 127.0.0.1: {e}"))?;
        let local_port = listener
            .local_addr()
            .map_err(|e| format!("Could not query local relay port: {e}"))?
            .port();

        let upstream = Arc::new(RwLock::new(Some(spec)));
        let upstream_loop = upstream.clone();
        let stop_flag = Arc::new(AtomicBool::new(false));
        let stop_loop = stop_flag.clone();
        let active_conns = Arc::new(AtomicUsize::new(0));

        std::thread::spawn(move || {
            for incoming in listener.incoming() {
                if stop_loop.load(Ordering::SeqCst) {
                    break;
                }
                let Ok(mut stream) = incoming else {
                    continue;
                };
                if stop_loop.load(Ordering::SeqCst) {
                    break;
                }
                let prev = active_conns.fetch_add(1, Ordering::AcqRel);
                if prev >= MAX_PROXY_CONCURRENT_CONNS {
                    active_conns.fetch_sub(1, Ordering::AcqRel);
                    let _ = stream.write_all(
                        b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    );
                    continue;
                }
                let guard = ActiveConnGuard(active_conns.clone());
                let up_ref = upstream_loop.clone();
                std::thread::spawn(move || {
                    let _conn_guard = guard;
                    let current_spec = up_ref.read().ok().and_then(|g| g.clone());
                    let _ = handle_local_proxy_client(stream, current_spec);
                });
            }
        });

        map.insert(
            profile_id.to_string(),
            RelaySlot {
                local_port,
                upstream,
                stop_flag,
            },
        );
        Ok(Some(local_port))
    }

    pub fn remove_profile(&self, profile_id: &str) {
        if let Ok(mut map) = self.relays.lock() {
            if let Some(slot) = map.remove(profile_id) {
                shutdown_relay_slot(&slot);
            }
        }
    }
}

/// RAII guard for a one-off ephemeral local proxy relay used during 1-Click Proxy Testing.
/// Automatically shuts down the loopback `TcpListener` and accept thread when dropped.
pub struct EphemeralRelayGuard {
    port: u16,
    stop_flag: Arc<AtomicBool>,
}

impl EphemeralRelayGuard {
    pub fn port(&self) -> u16 {
        self.port
    }
}

impl Drop for EphemeralRelayGuard {
    fn drop(&mut self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), self.port);
        let _ = TcpStream::connect_timeout(&addr, Duration::from_millis(80));
    }
}

/// Spawns a temporary one-off local relay for `spec` used during 1-Click Proxy Testing.
pub fn spawn_ephemeral_relay(spec: ParsedProxySpec) -> Result<EphemeralRelayGuard, String> {
    let listener = TcpListener::bind("127.0.0.1:0")
        .map_err(|e| format!("Failed binding test relay: {e}"))?;
    let port = listener
        .local_addr()
        .map_err(|e| format!("Failed reading test relay port: {e}"))?
        .port();
    let stop_flag = Arc::new(AtomicBool::new(false));
    let stop_loop = stop_flag.clone();

    std::thread::spawn(move || {
        for incoming in listener.incoming().take(6) {
            if stop_loop.load(Ordering::SeqCst) {
                break;
            }
            let Ok(stream) = incoming else {
                continue;
            };
            if stop_loop.load(Ordering::SeqCst) {
                break;
            }
            let s = spec.clone();
            std::thread::spawn(move || {
                let _ = handle_local_proxy_client(stream, Some(s));
            });
        }
    });
    Ok(EphemeralRelayGuard { port, stop_flag })
}

fn connect_tcp_timeout(host: &str, port: u16, timeout: Duration) -> io::Result<TcpStream> {
    match crate::dns::resolve_host_with_doh_status(host) {
        crate::dns::DohResolveOutcome::Resolved(doh_ip) => {
            let addr = std::net::SocketAddr::new(doh_ip, port);
            let s = TcpStream::connect_timeout(&addr, timeout)?;
            let _ = s.set_nodelay(true);
            return Ok(s);
        }
        crate::dns::DohResolveOutcome::Failed => {
            // P0 Security: Fail-closed when Secure DNS (DoH) is active — never silently downgrade
            // to plaintext UDP/53 DNS where an on-path attacker could spoof the proxy host and steal credentials!
            return Err(io::Error::new(
                io::ErrorKind::AddrNotAvailable,
                "Secure DNS (DoH) resolution failed (fail-closed; refusing plaintext DNS fallback)",
            ));
        }
        crate::dns::DohResolveOutcome::Disabled => {}
    }
    let mut addrs = (host, port).to_socket_addrs()?;
    let mut last_err = None;
    for addr in &mut addrs {
        match TcpStream::connect_timeout(&addr, timeout) {
            Ok(s) => {
                let _ = s.set_nodelay(true);
                return Ok(s);
            }
            Err(e) => last_err = Some(e),
        }
    }
    Err(last_err.unwrap_or_else(|| {
        io::Error::new(io::ErrorKind::AddrNotAvailable, "Could not resolve host")
    }))
}

/// Establishes a raw TCP tunnel to `(target_host, target_port)` through `SOCKS5` (`RFC 1928` + `RFC 1929` Auth),
/// resolving `target_host` remotely on the SOCKS5 server (`ATYP = 0x03`, zero local DNS leak!).
fn connect_via_socks5(
    spec: &ParsedProxySpec,
    target_host: &str,
    target_port: u16,
    timeout: Duration,
) -> io::Result<TcpStream> {
    let mut sock = connect_tcp_timeout(&spec.host, spec.port, timeout)?;
    sock.set_read_timeout(Some(timeout))?;
    sock.set_write_timeout(Some(timeout))?;

    // 1. Greeting
    if spec.auth.is_some() {
        sock.write_all(&[0x05, 0x02, 0x00, 0x02])?;
    } else {
        sock.write_all(&[0x05, 0x01, 0x00])?;
    }
    let mut method_resp = [0u8; 2];
    sock.read_exact(&mut method_resp)?;
    if method_resp[0] != 0x05 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Upstream server is not a valid SOCKS5 proxy",
        ));
    }

    match method_resp[1] {
        0x00 => {} // No auth required
        0x02 => {
            // RFC 1929 Username/Password sub-negotiation
            let Some((ref user, ref pass)) = spec.auth else {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "SOCKS5 proxy requires username & password",
                ));
            };
            let u_bytes = user.as_bytes();
            let p_bytes = pass.as_bytes();
            if u_bytes.len() > 255 || p_bytes.len() > 255 {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "SOCKS5 credentials exceed 255 bytes",
                ));
            }
            let mut auth_pkt = Vec::with_capacity(3 + u_bytes.len() + p_bytes.len());
            auth_pkt.push(0x01);
            auth_pkt.push(u_bytes.len() as u8);
            auth_pkt.extend_from_slice(u_bytes);
            auth_pkt.push(p_bytes.len() as u8);
            auth_pkt.extend_from_slice(p_bytes);
            sock.write_all(&auth_pkt)?;

            let mut auth_resp = [0u8; 2];
            sock.read_exact(&mut auth_resp)?;
            if auth_resp[1] != 0x00 {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "SOCKS5 username or password rejected",
                ));
            }
        }
        _ => {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "SOCKS5 proxy rejected authentication method",
            ));
        }
    }

    // 2. CONNECT command with Domain Name (`ATYP = 0x03` -> remote DNS resolution)
    let clean_host = target_host.trim_matches(['[', ']']);
    let h_bytes = clean_host.as_bytes();
    if h_bytes.is_empty() || h_bytes.len() > 255 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Invalid target hostname length",
        ));
    }
    let mut req = Vec::with_capacity(7 + h_bytes.len());
    req.extend_from_slice(&[0x05, 0x01, 0x00, 0x03, h_bytes.len() as u8]);
    req.extend_from_slice(h_bytes);
    req.extend_from_slice(&target_port.to_be_bytes());
    sock.write_all(&req)?;

    let mut hdr = [0u8; 4];
    sock.read_exact(&mut hdr)?;
    if hdr[0] != 0x05 || hdr[1] != 0x00 {
        return Err(io::Error::new(
            io::ErrorKind::ConnectionRefused,
            format!("SOCKS5 connect failed (code 0x{:02X})", hdr[1]),
        ));
    }
    // Drain bound address bytes
    match hdr[3] {
        0x01 => {
            let mut rest = [0u8; 4 + 2];
            sock.read_exact(&mut rest)?;
        }
        0x04 => {
            let mut rest = [0u8; 16 + 2];
            sock.read_exact(&mut rest)?;
        }
        0x03 => {
            let mut dlen = [0u8; 1];
            sock.read_exact(&mut dlen)?;
            let mut rest = vec![0u8; (dlen[0] as usize) + 2];
            sock.read_exact(&mut rest)?;
        }
        _ => {}
    }

    let _ = sock.set_read_timeout(None);
    let _ = sock.set_write_timeout(None);
    Ok(sock)
}

/// Establishes an HTTP `CONNECT` tunnel through an upstream HTTP Proxy (injecting `Proxy-Authorization: Basic` if configured).
fn connect_via_http_proxy(
    spec: &ParsedProxySpec,
    target_host: &str,
    target_port: u16,
    timeout: Duration,
) -> io::Result<TcpStream> {
    let mut upstream = connect_tcp_timeout(&spec.host, spec.port, timeout)?;
    upstream.set_read_timeout(Some(timeout))?;
    upstream.set_write_timeout(Some(timeout))?;

    let mut req = format!(
        "CONNECT {target_host}:{target_port} HTTP/1.1\r\nHost: {target_host}:{target_port}\r\nProxy-Connection: keep-alive\r\n"
    );
    if let Some((ref u, ref p)) = spec.auth {
        let b64 = base64_encode(format!("{u}:{p}").as_bytes());
        req.push_str(&format!("Proxy-Authorization: Basic {b64}\r\n"));
    }
    req.push_str("\r\n");
    upstream.write_all(req.as_bytes())?;

    let (hdr_bytes, leftover) = read_until_double_crlf(&mut upstream, 16_384)?;
    let hdr_str = String::from_utf8_lossy(&hdr_bytes);
    let first_line = hdr_str.lines().next().unwrap_or("");
    let status_code = first_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse::<u16>().ok())
        .unwrap_or(0);

    if status_code != 200 {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("Upstream HTTP proxy returned status {status_code}"),
        ));
    }

    let _ = leftover; // HTTP 200 CONNECT responses carry zero body before TLS handshake
    let _ = upstream.set_read_timeout(None);
    let _ = upstream.set_write_timeout(None);
    Ok(upstream)
}

fn read_until_double_crlf(stream: &mut TcpStream, max_len: usize) -> io::Result<(Vec<u8>, Vec<u8>)> {
    let mut buf = Vec::with_capacity(1024);
    let mut tmp = [0u8; 1024];
    loop {
        let n = stream.read(&mut tmp)?;
        if n == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "Connection closed before HTTP header end",
            ));
        }
        buf.extend_from_slice(&tmp[..n]);
        if let Some(pos) = find_double_crlf(&buf) {
            let split_at = pos + 4;
            let leftover = buf.split_off(split_at);
            return Ok((buf, leftover));
        }
        if buf.len() > max_len {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "HTTP header exceeded max size",
            ));
        }
    }
}

fn find_double_crlf(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n")
}

fn handle_local_proxy_client(
    mut client: TcpStream,
    upstream_spec: Option<ParsedProxySpec>,
) -> io::Result<()> {
    let _ = client.set_nodelay(true);
    client.set_read_timeout(Some(Duration::from_secs(12)))?;
    let (hdr_bytes, body_prefix) = read_until_double_crlf(&mut client, 32_768)?;
    let _ = client.set_read_timeout(None);

    let Some(spec) = upstream_spec else {
        let _ = client.write_all(
            b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nX-Shawn-Proxy-Error: Relay closed (fail-closed)\r\nConnection: close\r\n\r\n",
        );
        return Ok(());
    };

    let hdr_text = String::from_utf8_lossy(&hdr_bytes);
    let mut lines = hdr_text.split("\r\n");
    let req_line = lines.next().unwrap_or("");
    let mut req_parts = req_line.split_whitespace();
    let method = req_parts.next().unwrap_or("");
    let target_uri = req_parts.next().unwrap_or("");
    let http_ver = req_parts.next().unwrap_or("HTTP/1.1");

    if method.is_empty() || target_uri.is_empty() {
        return Ok(());
    }

    // Collect & validate header lines (reject bare CR/LF smuggling).
    let raw_headers: Vec<&str> = lines.filter(|l| !l.is_empty()).collect();
    if req_line.contains('\r')
        || req_line.contains('\n')
        || raw_headers
            .iter()
            .any(|l| l.contains('\r') || l.contains('\n'))
    {
        let _ = client.write_all(
            b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        );
        return Ok(());
    }

    let timeout = Duration::from_secs(10);

    // Branch 1: HTTPS / WebSocket `CONNECT host:port HTTP/1.1`
    if method.eq_ignore_ascii_case("CONNECT") {
        let (host, port) = split_host_port(target_uri, 443)?;
        let upstream = match spec.scheme {
            ProxyScheme::Socks5 => connect_via_socks5(&spec, &host, port, timeout),
            ProxyScheme::Http => connect_via_http_proxy(&spec, &host, port, timeout),
        };

        match upstream {
            Ok(mut remote) => {
                client.write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")?;
                if !body_prefix.is_empty() {
                    remote.write_all(&body_prefix)?;
                }
                pipe_bidirectional(client, remote);
            }
            Err(err) => {
                let msg = format!(
                    "HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nX-Shawn-Proxy-Error: {}\r\n\r\n",
                    sanitize_hdr(&err.to_string())
                );
                let _ = client.write_all(msg.as_bytes());
            }
        }
        return Ok(());
    }

    // Anti-DNS-Rebinding Guard (SEC-09):
    // Real proxy clients always send absolute-form `http://...` URIs on non-CONNECT requests.
    // Browsers performing DNS-rebinding `fetch()` send origin-form (`/path`), so reject anything
    // that is not an explicit absolute `http://` proxy request with 403 Forbidden!
    if !target_uri.to_ascii_lowercase().starts_with("http://") {
        let _ = client.write_all(
            b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nX-Shawn-Proxy-Error: Direct origin-form requests rejected\r\nConnection: close\r\n\r\n",
        );
        return Ok(());
    }

    // Branch 2: Plain HTTP forward request (`GET http://example.com/path HTTP/1.1`)
    if spec.scheme == ProxyScheme::Http {
        // Forward straight to upstream HTTP proxy with `Proxy-Authorization` injected
        let mut remote = connect_tcp_timeout(&spec.host, spec.port, timeout)?;
        let mut rebuilt = format!("{method} {target_uri} {http_ver}\r\n");
        for line in &raw_headers {
            let hdr_name = line
                .split_once(':')
                .map(|(n, _)| n.trim().to_ascii_lowercase())
                .unwrap_or_default();
            if matches!(
                hdr_name.as_str(),
                "proxy-authorization" | "proxy-connection" | "connection"
            ) {
                continue;
            }
            rebuilt.push_str(line);
            rebuilt.push_str("\r\n");
        }
        if let Some((ref u, ref p)) = spec.auth {
            let b64 = base64_encode(format!("{u}:{p}").as_bytes());
            rebuilt.push_str(&format!("Proxy-Authorization: Basic {b64}\r\n"));
        }
        rebuilt.push_str("Connection: close\r\n\r\n");
        remote.write_all(rebuilt.as_bytes())?;
        if !body_prefix.is_empty() {
            remote.write_all(&body_prefix)?;
        }
        pipe_bidirectional(client, remote);
        return Ok(());
    }

    // Plain HTTP request over SOCKS5: parse absolute URL -> origin-form path
    let (host, port, origin_path) = parse_plain_http_target(target_uri, &hdr_text)?;
    let mut remote = connect_via_socks5(&spec, &host, port, timeout)?;

    let mut rebuilt = format!("{method} {origin_path} {http_ver}\r\n");
    for line in &raw_headers {
        let hdr_name = line
            .split_once(':')
            .map(|(n, _)| n.trim().to_ascii_lowercase())
            .unwrap_or_default();
        if matches!(
            hdr_name.as_str(),
            "proxy-authorization" | "proxy-connection" | "connection"
        ) {
            continue;
        }
        rebuilt.push_str(line);
        rebuilt.push_str("\r\n");
    }
    rebuilt.push_str("Connection: close\r\n\r\n");
    remote.write_all(rebuilt.as_bytes())?;
    if !body_prefix.is_empty() {
        remote.write_all(&body_prefix)?;
    }
    pipe_bidirectional(client, remote);
    Ok(())
}

fn split_host_port(authority: &str, default_port: u16) -> io::Result<(String, u16)> {
    if let Some(rest) = authority.strip_prefix('[') {
        if let Some((ipv6, after)) = rest.split_once(']') {
            let port = after
                .strip_prefix(':')
                .and_then(|p| p.parse::<u16>().ok())
                .unwrap_or(default_port);
            return Ok((ipv6.to_string(), port));
        }
    }
    if let Some((h, p_str)) = authority.rsplit_once(':') {
        if let Ok(p) = p_str.parse::<u16>() {
            return Ok((h.to_string(), p));
        }
    }
    Ok((authority.to_string(), default_port))
}

fn parse_plain_http_target(uri: &str, headers: &str) -> io::Result<(String, u16, String)> {
    if uri.starts_with("http://") || uri.starts_with("https://") {
        let parsed = Url::parse(uri)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e.to_string()))?;
        let host = parsed
            .host_str()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Missing host"))?
            .to_string();
        let port = parsed.port_or_known_default().unwrap_or(80);
        let mut path = parsed.path().to_string();
        if path.is_empty() {
            path.push('/');
        }
        if let Some(q) = parsed.query() {
            path.push('?');
            path.push_str(q);
        }
        return Ok((host, port, path));
    }

    let host_hdr = headers
        .lines()
        .find_map(|l| {
            let lower = l.to_ascii_lowercase();
            lower
                .strip_prefix("host:")
                .map(|_| l[5..].trim().to_string())
        })
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Missing Host header"))?;
    let (host, port) = split_host_port(&host_hdr, 80)?;
    Ok((host, port, uri.to_string()))
}

fn sanitize_hdr(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_graphic() || *c == ' ')
        .take(80)
        .collect()
}

fn pipe_bidirectional(mut client: TcpStream, mut remote: TcpStream) {
    let idle_timeout = Some(Duration::from_secs(180));
    let _ = client.set_read_timeout(idle_timeout);
    let _ = client.set_write_timeout(idle_timeout);
    let _ = remote.set_read_timeout(idle_timeout);
    let _ = remote.set_write_timeout(idle_timeout);

    let Ok(mut client_reader) = client.try_clone() else {
        return;
    };
    let Ok(mut remote_writer) = remote.try_clone() else {
        return;
    };

    let t = std::thread::spawn(move || {
        let _ = io::copy(&mut client_reader, &mut remote_writer);
        let _ = remote_writer.shutdown(Shutdown::Write);
    });

    let _ = io::copy(&mut remote, &mut client);
    let _ = client.shutdown(Shutdown::Write);
    let _ = t.join();
}

#[derive(Deserialize)]
struct IpInfoJson {
    #[serde(default)]
    ip: String,
    #[serde(default)]
    query: String,
    #[serde(default)]
    country: String,
    #[serde(default, rename = "countryCode")]
    country_code: String,
}

/// Executes a live 1-Click End-to-End Proxy Verification (`Client -> Local Relay -> HTTP/SOCKS5 Auth -> Exit IP`)
/// and returns the detected Public Exit IP, Country Code, and Round-Trip Latency (`ms`).
pub fn test_proxy_connectivity(raw_proxy: &str) -> ProxyTestOutcome {
    let parsed = match parse_proxy_spec(raw_proxy) {
        Ok(Some(spec)) => spec,
        Ok(None) => {
            return ProxyTestOutcome {
                ok: false,
                ip: String::new(),
                country: String::new(),
                latency_ms: 0,
                scheme: String::new(),
                message_en: "Enter a proxy first (e.g. host:port:user:pass or socks5://host:port)."
                    .to_string(),
                message_vi:
                    "Hãy nhập chuỗi Proxy trước khi kiểm tra (VD: ip:port:user:pass hoặc socks5://ip:port)."
                        .to_string(),
            }
        }
        Err(err) => {
            return ProxyTestOutcome {
                ok: false,
                ip: String::new(),
                country: String::new(),
                latency_ms: 0,
                scheme: String::new(),
                message_en: err.clone(),
                message_vi: err,
            }
        }
    };

    let scheme_lbl = parsed.scheme.label().to_string();
    let _relay_guard = match spawn_ephemeral_relay(parsed.clone()) {
        Ok(g) => g,
        Err(err) => {
            return ProxyTestOutcome {
                ok: false,
                ip: String::new(),
                country: String::new(),
                latency_ms: 0,
                scheme: scheme_lbl,
                message_en: err.clone(),
                message_vi: err,
            }
        }
    };
    let relay_port = _relay_guard.port();

    let started = Instant::now();
    let proxy_arg = format!("http://127.0.0.1:{relay_port}");

    // Try system `curl.exe` (resolved via System32 to prevent CWD binary planting) strictly over HTTPS
    // (`ipinfo.io/json`, falling back to `api.ipify.org?format=json`). Redirects disabled (`--max-redirs 0`),
    // `~/.curlrc` disabled (`-q`), and stdout strictly bounded to 64 KB.
    let curl_bin = if cfg!(target_os = "windows") {
        crate::installer::windows_system32_exe("curl.exe")
    } else {
        std::path::PathBuf::from("/usr/bin/curl")
    };

    for probe_url in [
        "https://ipinfo.io/json",
        "https://api.ipify.org?format=json",
    ] {
        let mut cmd = Command::new(&curl_bin);
        cmd.args([
            "-q",
            "-fsS",
            "--proto",
            "=https",
            "--max-redirs",
            "0",
            "--max-filesize",
            "65536",
            "--max-time",
            "7",
            "-x",
            &proxy_arg,
            "--",
            probe_url,
        ]);
        cmd.stdin(Stdio::null());
        cmd.stdout(Stdio::piped());
        cmd.stderr(Stdio::null());
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }

        if let Ok(mut child) = cmd.spawn() {
            let mut raw_stdout = Vec::new();
            if let Some(stdout) = child.stdout.take() {
                let mut limited = stdout.take(65_536);
                let _ = limited.read_to_end(&mut raw_stdout);
            }
            if child.wait().map_or(false, |st| st.success()) {
                if let Ok(info) = serde_json::from_slice::<IpInfoJson>(&raw_stdout) {
                    let ip = if !info.ip.is_empty() {
                        info.ip
                    } else {
                        info.query
                    };
                    let cc = if !info.country.is_empty() {
                        info.country
                    } else {
                        info.country_code
                    };
                    if !ip.is_empty() {
                        let ms = started.elapsed().as_millis() as u64;
                        let cc_suffix = if cc.is_empty() {
                            String::new()
                        } else {
                            format!(" ({cc})")
                        };
                        return ProxyTestOutcome {
                            ok: true,
                            ip: ip.clone(),
                            country: cc,
                            latency_ms: ms,
                            scheme: scheme_lbl.clone(),
                            message_en: format!(
                                "✅ {scheme_lbl} Proxy OK · Exit IP: {ip}{cc_suffix} · {ms} ms"
                            ),
                            message_vi: format!(
                                "✅ {scheme_lbl} Proxy hoạt động tốt · IP ra: {ip}{cc_suffix} · {ms} ms"
                            ),
                        };
                    }
                }
            }
        }
    }

    ProxyTestOutcome {
        ok: false,
        ip: String::new(),
        country: String::new(),
        latency_ms: started.elapsed().as_millis() as u64,
        scheme: scheme_lbl.clone(),
        message_en: format!(
            "❌ {scheme_lbl} Proxy connection or authentication failed ({}:{}).",
            parsed.host, parsed.port
        ),
        message_vi: format!(
            "❌ Không thể kết nối hoặc sai mật khẩu {scheme_lbl} Proxy ({}:{}).",
            parsed.host, parsed.port
        ),
    }
}

/// Deterministic offline loopback self-test verifying:
/// 1. Parsing of all proxy formats + rejection of insecure `https://` downgrade
/// 2. Full end-to-end **SOCKS5 RFC 1929 Username/Password Auth + HTTP CONNECT Tunneling** over `ProxyRelayManager`!
pub fn run_proxy_engine_self_test() {
    // 0. Refuse silent https:// proxy downgrade to plaintext HTTP
    assert!(
        parse_proxy_spec("https://user:secret@proxy.example.com:443").is_err(),
        "https:// proxy must not be silently downgraded to plaintext HTTP"
    );
    // 1. Parser checks
    let p1 = parse_proxy_spec("103.14.22.9:8080:shop_vn:matkhau123")
        .unwrap()
        .unwrap();
    assert_eq!(p1.scheme, ProxyScheme::Http);
    assert_eq!(p1.host, "103.14.22.9");
    assert_eq!(p1.port, 8080);
    assert_eq!(p1.auth, Some(("shop_vn".into(), "matkhau123".into())));
    assert!(!p1.display_badge().contains("matkhau123"));

    let p2 = parse_proxy_spec("socks5:45.77.10.2:1080:u1:p:with:colons")
        .unwrap()
        .unwrap();
    assert_eq!(p2.scheme, ProxyScheme::Socks5);
    assert_eq!(p2.port, 1080);
    assert_eq!(p2.auth, Some(("u1".into(), "p:with:colons".into())));

    let p3 = parse_proxy_spec(&p2.to_canonical_string()).unwrap().unwrap();
    assert_eq!(p2, p3);

    // 2. Spawn mock target server
    let target_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let target_port = target_listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        if let Ok((mut conn, _)) = target_listener.accept() {
            let mut buf = [0u8; 256];
            let _ = conn.read(&mut buf);
            let _ = conn.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 15\r\n\r\nPROXY_TUNNEL_OK");
        }
    });

    // 3. Spawn mock RFC 1929 Authenticated SOCKS5 upstream server (`user="banana"`, `pass="vip88"`)
    let socks_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let socks_port = socks_listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        if let Ok((mut s, _)) = socks_listener.accept() {
            let mut greet = [0u8; 4];
            s.read_exact(&mut greet).unwrap();
            assert_eq!(greet[0], 0x05);
            // Require RFC 1929 username/password (`0x02`)
            s.write_all(&[0x05, 0x02]).unwrap();

            let mut ver_ulen = [0u8; 2];
            s.read_exact(&mut ver_ulen).unwrap();
            assert_eq!(ver_ulen[0], 0x01);
            let mut u = vec![0u8; ver_ulen[1] as usize];
            s.read_exact(&mut u).unwrap();
            let mut plen = [0u8; 1];
            s.read_exact(&mut plen).unwrap();
            let mut p = vec![0u8; plen[0] as usize];
            s.read_exact(&mut p).unwrap();
            assert_eq!(u, b"banana");
            assert_eq!(p, b"vip88");
            s.write_all(&[0x01, 0x00]).unwrap(); // Auth OK

            let mut cmd_hdr = [0u8; 5];
            s.read_exact(&mut cmd_hdr).unwrap();
            assert_eq!(&cmd_hdr[..4], &[0x05, 0x01, 0x00, 0x03]); // Domain ATYP=0x03
            let dlen = cmd_hdr[4] as usize;
            let mut dom_and_port = vec![0u8; dlen + 2];
            s.read_exact(&mut dom_and_port).unwrap();
            let host = String::from_utf8_lossy(&dom_and_port[..dlen]).into_owned();
            let port = u16::from_be_bytes([dom_and_port[dlen], dom_and_port[dlen + 1]]);

            let target = TcpStream::connect((host.as_str(), port)).unwrap();
            s.write_all(&[0x05, 0x00, 0x00, 0x01, 127, 0, 0, 1, 0, 0])
                .unwrap();
            pipe_bidirectional(s, target);
        }
    });

    // 4. Route an HTTP CONNECT tunnel through `ProxyRelayManager` -> Mock Auth SOCKS5 -> Mock Target!
    let mgr = ProxyRelayManager::new();
    let spec_str = format!("socks5:127.0.0.1:{socks_port}:banana:vip88");
    let relay_port = mgr
        .sync_profile_proxy("shop1", &spec_str)
        .unwrap()
        .expect("Relay port expected");

    let mut client = TcpStream::connect(("127.0.0.1", relay_port)).unwrap();
    client
        .write_all(
            format!("CONNECT 127.0.0.1:{target_port} HTTP/1.1\r\nHost: 127.0.0.1:{target_port}\r\n\r\n")
                .as_bytes(),
        )
        .unwrap();
    let (connect_hdr, _) = read_until_double_crlf(&mut client, 4096).unwrap();
    assert!(String::from_utf8_lossy(&connect_hdr).contains("200 Connection Established"));

    client
        .write_all(b"GET / HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
        .unwrap();
    let mut payload = String::new();
    client.read_to_string(&mut payload).unwrap();
    assert!(payload.contains("PROXY_TUNNEL_OK"));
    drop(client);

    // 5. P0 Fail-Closed & Teardown check: clearing proxy shuts down relay listener (no dangling open local proxy or direct fallback)
    assert_eq!(
        mgr.sync_profile_proxy("shop1", "").unwrap(),
        None,
        "Clearing proxy must return None and tear down local relay"
    );
    assert!(
        !mgr.relays.lock().unwrap().contains_key("shop1"),
        "Cleared profile must be removed from active relay map"
    );
    let mut relay_closed = false;
    for _ in 0..20 {
        if TcpStream::connect(("127.0.0.1", relay_port)).is_err() {
            relay_closed = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    assert!(
        relay_closed,
        "Cleared profile relay listener on 127.0.0.1:{relay_port} must shut down cleanly"
    );

    // 6. P0 Profile deletion teardown check: `remove_profile` must shut down listener
    let relay_port_2 = mgr
        .sync_profile_proxy("shop2", &spec_str)
        .unwrap()
        .expect("Second relay port expected");
    mgr.remove_profile("shop2");
    assert!(!mgr.relays.lock().unwrap().contains_key("shop2"));
    let mut relay2_closed = false;
    for _ in 0..20 {
        if TcpStream::connect(("127.0.0.1", relay_port_2)).is_err() {
            relay2_closed = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    assert!(
        relay2_closed,
        "Removed profile relay listener on 127.0.0.1:{relay_port_2} must shut down cleanly"
    );

    // 7. P0 Fail-closed check: handle_local_proxy_client with None upstream must return 502 Bad Gateway (never direct connect)
    let fc_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let fc_port = fc_listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        if let Ok((s, _)) = fc_listener.accept() {
            let _ = handle_local_proxy_client(s, None);
        }
    });
    let mut fc_client = TcpStream::connect(("127.0.0.1", fc_port)).unwrap();
    fc_client
        .write_all(b"CONNECT example.com:443 HTTP/1.1\r\nHost: example.com:443\r\n\r\n")
        .unwrap();
    let mut fc_resp = String::new();
    let _ = fc_client.read_to_string(&mut fc_resp);
    assert!(
        fc_resp.contains("502 Bad Gateway"),
        "Relay with missing upstream spec must fail closed with 502 Bad Gateway, got: {fc_resp}"
    );

    // 8. P2 EphemeralRelayGuard RAII teardown check: dropping guard closes listener immediately
    let eph_guard = spawn_ephemeral_relay(p1).expect("Ephemeral relay guard expected");
    let eph_port = eph_guard.port();
    drop(eph_guard);
    let mut eph_closed = false;
    for _ in 0..20 {
        if TcpStream::connect(("127.0.0.1", eph_port)).is_err() {
            eph_closed = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    assert!(
        eph_closed,
        "EphemeralRelayGuard on 127.0.0.1:{eph_port} must shut down cleanly on Drop"
    );
}
