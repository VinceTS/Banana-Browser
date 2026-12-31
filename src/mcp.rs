use crate::updater::CURRENT_VERSION;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::SyncSender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const MCP_BRIDGE_LOCK_FILE: &str = "mcp_bridge.json";
const BRIDGE_MAGIC: &str = "BAB_MCP_V1";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct McpBridgeEndpoint {
    pub port: u16,
    pub token: String,
    pub pid: u32,
    pub version: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct McpStatusSnapshot {
    pub enabled: bool,
    pub running: bool,
    pub port: u16,
    pub requests_served: u64,
    pub blocked_unauthorized: u64,
    pub exe_path: String,
    pub config_json_snippet: String,
    pub claude_cli_command: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct BridgeWireRequest {
    magic: String,
    token: String,
    tool: String,
    #[serde(default)]
    args: Value,
}

#[derive(Debug, Serialize, Deserialize)]
struct BridgeWireResponse {
    ok: bool,
    #[serde(default)]
    result: Value,
    #[serde(default)]
    error: String,
}

pub struct McpToolDispatch {
    pub tool: String,
    pub args: Value,
    pub reply_tx: SyncSender<Result<Value, String>>,
}

/// Fills `buf` with OS cryptographic random bytes (`BCryptGenRandom` on Windows, `/dev/urandom` on macOS/Unix),
/// adding 0 KB of third-party crate dependencies.
fn fill_os_csprng(buf: &mut [u8]) -> bool {
    #[cfg(target_os = "windows")]
    {
        use std::sync::OnceLock;
        use windows::core::{PCSTR, PCWSTR};
        use windows::Win32::System::LibraryLoader::{
            GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32,
        };

        type BcryptGenRandomFn =
            unsafe extern "system" fn(*mut std::ffi::c_void, *mut u8, u32, u32) -> i32;

        static BCRYPT_FN: OnceLock<Option<BcryptGenRandomFn>> = OnceLock::new();
        let maybe_fn = BCRYPT_FN.get_or_init(|| unsafe {
            let dll_name: Vec<u16> = "bcrypt.dll\0".encode_utf16().collect();
            let hmod =
                LoadLibraryExW(PCWSTR(dll_name.as_ptr()), None, LOAD_LIBRARY_SEARCH_SYSTEM32)
                    .ok()?;
            let sym = GetProcAddress(hmod, PCSTR(b"BCryptGenRandom\0".as_ptr()))?;
            Some(std::mem::transmute::<_, BcryptGenRandomFn>(sym))
        });

        if let Some(func) = maybe_fn {
            unsafe {
                // BCRYPT_USE_SYSTEM_PREFERRED_RNG = 0x00000002
                if func(std::ptr::null_mut(), buf.as_mut_ptr(), buf.len() as u32, 2) == 0 {
                    return true;
                }
            }
        }
    }

    #[cfg(unix)]
    {
        if let Ok(mut f) = fs::File::open("/dev/urandom") {
            if f.read_exact(buf).is_ok() {
                return true;
            }
        }
    }

    // High-entropy SplitMix64 fallback mixed with pointer ASLR + nanosecond clock + PID
    let mut seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9E37_79B9_7F4A_7C15)
        ^ ((std::process::id() as u64).rotate_left(19))
        ^ ((buf.as_ptr() as usize as u64).rotate_left(31));
    for chunk in buf.chunks_mut(8) {
        seed = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = seed;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        let bytes = z.to_le_bytes();
        for (dst, &src) in chunk.iter_mut().zip(bytes.iter()) {
            *dst = src;
        }
    }
    false
}

/// Generates a 256-bit (64-hex-character) secret bearer token from OS CSPRNG (fail-closed).
pub fn try_generate_256bit_hex_token() -> Result<String, String> {
    let mut raw = [0u8; 32];
    if !fill_os_csprng(&mut raw) {
        return Err("OS cryptographic RNG unavailable; refusing to generate weak token.".to_string());
    }
    let mut out = String::with_capacity(64);
    for b in raw {
        out.push_str(&format!("{b:02x}"));
    }
    Ok(out)
}

/// Generates a 256-bit (64-hex-character) secret bearer token for local loopback authentication.
pub fn generate_256bit_hex_token() -> String {
    try_generate_256bit_hex_token().expect("OS CSPRNG must be available for security tokens")
}

/// Constant-time byte comparison to prevent timing side-channel token probing.
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn looks_like_http_browser_request(first_line: &str) -> bool {
    let upper = first_line.trim_start().to_ascii_uppercase();
    upper.starts_with("GET ")
        || upper.starts_with("POST ")
        || upper.starts_with("PUT ")
        || upper.starts_with("DELETE ")
        || upper.starts_with("OPTIONS ")
        || upper.starts_with("HEAD ")
        || upper.starts_with("CONNECT ")
        || upper.starts_with("PATCH ")
}

/// Manages the authenticated `127.0.0.1:<port>` loopback listener inside the Bab GUI process.
/// Consumes `0%` CPU/RAM when disabled (no socket bound, no background thread).
pub struct McpLoopbackBridge {
    data_dir: PathBuf,
    stop_flag: Arc<Mutex<Option<Arc<AtomicBool>>>>,
    active_port: Arc<AtomicU64>,
    requests_served: Arc<AtomicU64>,
    blocked_unauthorized: Arc<AtomicU64>,
}

impl McpLoopbackBridge {
    pub fn new(data_dir: PathBuf) -> Self {
        Self {
            data_dir,
            stop_flag: Arc::new(Mutex::new(None)),
            active_port: Arc::new(AtomicU64::new(0)),
            requests_served: Arc::new(AtomicU64::new(0)),
            blocked_unauthorized: Arc::new(AtomicU64::new(0)),
        }
    }

    pub fn start<F>(&self, on_dispatch: F) -> Result<u16, String>
    where
        F: Fn(McpToolDispatch) + Send + Sync + 'static,
    {
        self.stop();

        let listener = TcpListener::bind("127.0.0.1:0")
            .map_err(|e| format!("Failed to bind 127.0.0.1 MCP loopback socket: {e}"))?;
        let port = listener
            .local_addr()
            .map_err(|e| format!("Failed to query local MCP port: {e}"))?
            .port();
        let token = try_generate_256bit_hex_token()?;
        let endpoint = McpBridgeEndpoint {
            port,
            token: token.clone(),
            pid: std::process::id(),
            version: CURRENT_VERSION.to_string(),
        };

        let _ = fs::create_dir_all(&self.data_dir);
        let lock_path = self.data_dir.join(MCP_BRIDGE_LOCK_FILE);
        let tmp_lock_path = self.data_dir.join(format!("{MCP_BRIDGE_LOCK_FILE}.tmp"));
        let json_bytes = serde_json::to_vec_pretty(&endpoint)
            .map_err(|e| format!("Failed serializing MCP bridge lock: {e}"))?;
        fs::write(&tmp_lock_path, &json_bytes)
            .map_err(|e| format!("Failed writing MCP bridge lock: {e}"))?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&tmp_lock_path, fs::Permissions::from_mode(0o600));
        }
        if fs::rename(&tmp_lock_path, &lock_path).is_err() {
            let _ = fs::remove_file(&lock_path);
            fs::rename(&tmp_lock_path, &lock_path)
                .map_err(|e| format!("Failed finalizing MCP bridge lock: {e}"))?;
        }

        let stop = Arc::new(AtomicBool::new(false));
        if let Ok(mut guard) = self.stop_flag.lock() {
            *guard = Some(stop.clone());
        }
        self.active_port.store(port as u64, Ordering::Relaxed);

        let served_ctr = self.requests_served.clone();
        let blocked_ctr = self.blocked_unauthorized.clone();
        let active_port_ref = self.active_port.clone();
        let cb = Arc::new(on_dispatch);

        const MAX_MCP_CONCURRENT_CONNS: usize = 32;
        struct McpConnGuard(Arc<std::sync::atomic::AtomicUsize>);
        impl Drop for McpConnGuard {
            fn drop(&mut self) {
                self.0.fetch_sub(1, Ordering::AcqRel);
            }
        }
        let active_conns = Arc::new(std::sync::atomic::AtomicUsize::new(0));

        std::thread::spawn(move || {
            for incoming in listener.incoming() {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                let Ok(stream) = incoming else {
                    continue;
                };
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                let prev = active_conns.fetch_add(1, Ordering::AcqRel);
                if prev >= MAX_MCP_CONCURRENT_CONNS {
                    active_conns.fetch_sub(1, Ordering::AcqRel);
                    blocked_ctr.fetch_add(1, Ordering::Relaxed);
                    continue;
                }
                let conn_guard = McpConnGuard(active_conns.clone());
                let token_expected = token.clone();
                let cb_clone = cb.clone();
                let served = served_ctr.clone();
                let blocked = blocked_ctr.clone();

                std::thread::spawn(move || {
                    let _guard = conn_guard;
                    handle_single_bridge_connection(
                        stream,
                        &token_expected,
                        cb_clone.as_ref(),
                        &served,
                        &blocked,
                    );
                });
            }
            active_port_ref.store(0, Ordering::Relaxed);
        });

        Ok(port)
    }

    pub fn stop(&self) {
        let prev_port = self.active_port.swap(0, Ordering::Relaxed) as u16;
        if let Ok(mut guard) = self.stop_flag.lock() {
            if let Some(flag) = guard.take() {
                flag.store(true, Ordering::Relaxed);
                if prev_port > 0 {
                    let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), prev_port);
                    let _ = TcpStream::connect_timeout(&addr, Duration::from_millis(80));
                }
            }
        }
        let _ = fs::remove_file(self.data_dir.join(MCP_BRIDGE_LOCK_FILE));
    }

    pub fn snapshot(&self, enabled: bool) -> McpStatusSnapshot {
        let port = self.active_port.load(Ordering::Relaxed) as u16;
        let exe_path = resolve_preferred_mcp_exe_path();
        McpStatusSnapshot {
            enabled,
            running: enabled && port > 0,
            port,
            requests_served: self.requests_served.load(Ordering::Relaxed),
            blocked_unauthorized: self.blocked_unauthorized.load(Ordering::Relaxed),
            config_json_snippet: build_mcp_client_json_snippet(&exe_path),
            claude_cli_command: build_claude_cli_command(&exe_path),
            exe_path,
        }
    }
}

fn handle_single_bridge_connection<F>(
    mut stream: TcpStream,
    expected_token: &str,
    on_dispatch: &F,
    served: &AtomicU64,
    blocked: &AtomicU64,
) where
    F: Fn(McpToolDispatch) + Send + Sync,
{
    const MAX_WIRE_LINE_BYTES: usize = 512 * 1024;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(4)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(20)));

    let Ok(reader_stream) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(reader_stream.take((MAX_WIRE_LINE_BYTES + 1) as u64));
    let mut line = String::new();
    if reader.read_line(&mut line).unwrap_or(0) == 0 {
        return;
    }

    // Hard Anti-DNS-Rebinding / Anti-CSRF Guard: immediately reject any HTTP browser request!
    if looks_like_http_browser_request(&line) {
        blocked.fetch_add(1, Ordering::Relaxed);
        let _ = stream.write_all(
            b"HTTP/1.1 403 Forbidden\r\nContent-Type: text/plain\r\nConnection: close\r\n\r\nShawn MCP rejects browser HTTP requests.\n",
        );
        return;
    }

    if line.len() > MAX_WIRE_LINE_BYTES {
        blocked.fetch_add(1, Ordering::Relaxed);
        return;
    }

    let Ok(req) = serde_json::from_str::<BridgeWireRequest>(line.trim()) else {
        blocked.fetch_add(1, Ordering::Relaxed);
        let resp = BridgeWireResponse {
            ok: false,
            result: Value::Null,
            error: "Malformed Shawn MCP wire frame.".to_string(),
        };
        if let Ok(raw) = serde_json::to_string(&resp) {
            let _ = writeln!(stream, "{raw}");
        }
        return;
    };

    if req.magic != BRIDGE_MAGIC
        || !constant_time_eq(req.token.as_bytes(), expected_token.as_bytes())
    {
        blocked.fetch_add(1, Ordering::Relaxed);
        let resp = BridgeWireResponse {
            ok: false,
            result: Value::Null,
            error: "Unauthorized: invalid or expired 256-bit Shawn MCP token.".to_string(),
        };
        if let Ok(raw) = serde_json::to_string(&resp) {
            let _ = writeln!(stream, "{raw}");
        }
        return;
    }

    let (reply_tx, reply_rx) = std::sync::mpsc::sync_channel::<Result<Value, String>>(1);
    on_dispatch(McpToolDispatch {
        tool: req.tool,
        args: req.args,
        reply_tx,
    });

    let resp = match reply_rx.recv_timeout(Duration::from_secs(20)) {
        Ok(Ok(val)) => {
            served.fetch_add(1, Ordering::Relaxed);
            BridgeWireResponse {
                ok: true,
                result: val,
                error: String::new(),
            }
        }
        Ok(Err(err)) => BridgeWireResponse {
            ok: false,
            result: Value::Null,
            error: err,
        },
        Err(_) => BridgeWireResponse {
            ok: false,
            result: Value::Null,
            error: "Timed out waiting for Bab browser tab response (20s).".to_string(),
        },
    };

    if let Ok(raw) = serde_json::to_string(&resp) {
        let _ = writeln!(stream, "{raw}");
        let _ = stream.flush();
    }
}

pub fn resolve_preferred_mcp_exe_path() -> String {
    if let Ok(cur) = std::env::current_exe() {
        return cur.to_string_lossy().into_owned();
    }
    "Shawn.exe".to_string()
}

pub fn build_mcp_client_json_snippet(exe_path: &str) -> String {
    let payload = json!({
        "mcpServers": {
            "shawn-browser": {
                "command": exe_path,
                "args": ["--mcp"]
            }
        }
    });
    serde_json::to_string_pretty(&payload).unwrap_or_default()
}

pub fn build_claude_cli_command(exe_path: &str) -> String {
    format!("claude mcp add shawn-browser -- \"{exe_path}\" --mcp")
}

/// Invokes the running Shawn GUI instance over `127.0.0.1` using the 256-bit bearer token in `mcp_bridge.json`.
pub fn call_bridge_endpoint(
    endpoint: &McpBridgeEndpoint,
    tool: &str,
    args: Value,
) -> Result<Value, String> {
    let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), endpoint.port);
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(600))
        .map_err(|e| format!("Could not connect to Shawn loopback bridge on 127.0.0.1:{}: {e}", endpoint.port))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(22)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(4)));

    let wire = BridgeWireRequest {
        magic: BRIDGE_MAGIC.to_string(),
        token: endpoint.token.clone(),
        tool: tool.to_string(),
        args,
    };
    let encoded = serde_json::to_string(&wire).map_err(|e| e.to_string())?;
    writeln!(stream, "{encoded}").map_err(|e| format!("Bridge send failed: {e}"))?;
    stream.flush().ok();

    let mut reader = BufReader::new(stream);
    let mut resp_line = String::new();
    reader
        .read_line(&mut resp_line)
        .map_err(|e| format!("Bridge receive failed: {e}"))?;
    if resp_line.trim().is_empty() {
        return Err("Empty response from Shawn MCP bridge.".to_string());
    }
    let parsed: BridgeWireResponse = serde_json::from_str(resp_line.trim())
        .map_err(|e| format!("Invalid bridge JSON response: {e}"))?;
    if parsed.ok {
        Ok(parsed.result)
    } else {
        Err(parsed.error)
    }
}

fn load_live_bridge_endpoint(data_dir: &Path) -> Option<McpBridgeEndpoint> {
    let raw = fs::read_to_string(data_dir.join(MCP_BRIDGE_LOCK_FILE)).ok()?;
    let ep: McpBridgeEndpoint = serde_json::from_str(&raw).ok()?;
    if ep.port == 0 || ep.token.len() < 32 {
        return None;
    }
    let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), ep.port);
    if TcpStream::connect_timeout(&addr, Duration::from_millis(150)).is_ok() {
        Some(ep)
    } else {
        None
    }
}

fn ensure_running_bab_bridge(data_dir: &Path) -> Result<McpBridgeEndpoint, String> {
    let settings = crate::settings::AppSettings::load(&data_dir.to_path_buf());
    if !settings.mcp_enabled {
        return Err(
            "Shawn AI MCP Bridge is currently OFF for your security. Open Shawn → Menu (⋮) → '🤖 Shawn AI Agent (MCP)' and switch it ON, then grant AI access to your work profile."
                .to_string(),
        );
    }

    if let Some(ep) = load_live_bridge_endpoint(data_dir) {
        return Ok(ep);
    }

    // Auto-launch Shawn GUI window if MCP is enabled in settings but the browser isn't open yet!
    if let Ok(cur_exe) = std::env::current_exe() {
        let _ = Command::new(cur_exe)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        for _ in 0..36 {
            std::thread::sleep(Duration::from_millis(150));
            if let Some(ep) = load_live_bridge_endpoint(data_dir) {
                return Ok(ep);
            }
        }
    }

    Err("Shawn is not running or its MCP loopback port has not initialized yet. Please open Shawn and verify '🤖 Shawn AI Agent (MCP)' is ON.".to_string())
}

/// Returns the JSON Schema catalog of Shawn's 8 token-optimized, Profile-Sandboxed MCP tools.
pub fn mcp_tools_catalog() -> Value {
    json!([
        {
            "name": "bab_list_profiles",
            "description": "Lists Shawn isolated profiles, showing which profiles have AI access unlocked (`ai_allowed: true`) vs locked by the Rust Profile Firewall, plus dedicated proxy badges.",
            "inputSchema": {
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }
        },
        {
            "name": "bab_list_tabs",
            "description": "Lists open browser tabs strictly inside AI-authorized profiles (`ai_allowed: true`). Tabs in locked personal or private profiles are hidden by the Rust firewall.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "profile_id": {
                        "type": "string",
                        "description": "Optional profile_id filter (e.g. 'work', 'shop1'). Omit to list all AI-authorized tabs."
                    }
                },
                "additionalProperties": false
            }
        },
        {
            "name": "bab_open_url",
            "description": "Opens or navigates to a URL inside an AI-authorized Shawn profile (inheriting that profile's isolated login cookies, adblock-rust shield, and dedicated HTTP/SOCKS5 proxy).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "url": {
                        "type": "string",
                        "description": "Target URL or search query to open."
                    },
                    "profile_id": {
                        "type": "string",
                        "description": "Optional AI-authorized profile ID (defaults to the first unlocked AI profile such as 'work')."
                    },
                    "tab_id": {
                        "type": "integer",
                        "description": "Optional existing AI-authorized tab_id to navigate instead of opening a new tab."
                    },
                    "background": {
                        "type": "boolean",
                        "description": "If true, opens/loads without stealing active tab focus. Default: false."
                    },
                    "wait_ms": {
                        "type": "integer",
                        "description": "Milliseconds to wait for initial DOM/SPA settle (200 to 8000). Default: 1400."
                    }
                },
                "required": ["url"],
                "additionalProperties": false
            }
        },
        {
            "name": "bab_read_page",
            "description": "Extracts clean, ad-free Markdown + numbered interactive element references (`[ref=1]`, `[ref=2]`, ...) from an AI-authorized tab, saving ~85% tokens vs raw HTML/DOM dumps.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "tab_id": {
                        "type": "integer",
                        "description": "Target AI-authorized tab_id (from bab_open_url or bab_list_tabs)."
                    },
                    "max_chars": {
                        "type": "integer",
                        "description": "Maximum Markdown character budget (1000 to 32000). Default: 12000."
                    },
                    "include_links": {
                        "type": "boolean",
                        "description": "Include interactive element & link reference table (`ref_id` for bab_click / bab_fill). Default: true."
                    }
                },
                "required": ["tab_id"],
                "additionalProperties": false
            }
        },
        {
            "name": "bab_click",
            "description": "Clicks an interactive element on an AI-authorized tab using its `ref_id` from `bab_read_page` (or a CSS `selector`), scrolling it into view first.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "tab_id": {
                        "type": "integer",
                        "description": "Target AI-authorized tab_id."
                    },
                    "ref_id": {
                        "type": "integer",
                        "description": "Numeric interactive element reference (`ref`) returned by `bab_read_page`."
                    },
                    "selector": {
                        "type": "string",
                        "description": "Optional CSS selector fallback if `ref_id` is not used."
                    }
                },
                "required": ["tab_id"],
                "additionalProperties": false
            }
        },
        {
            "name": "bab_fill",
            "description": "Types or fills text into an input, textarea, select, or contenteditable element on an AI-authorized tab by `ref_id` (from `bab_read_page`) or CSS `selector`.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "tab_id": {
                        "type": "integer",
                        "description": "Target AI-authorized tab_id."
                    },
                    "value": {
                        "type": "string",
                        "description": "Text value to fill."
                    },
                    "ref_id": {
                        "type": "integer",
                        "description": "Numeric interactive element reference (`ref`) returned by `bab_read_page`."
                    },
                    "selector": {
                        "type": "string",
                        "description": "Optional CSS selector fallback if `ref_id` is not used."
                    },
                    "press_enter": {
                        "type": "boolean",
                        "description": "If true, dispatches Enter / form submit after filling. Default: false."
                    }
                },
                "required": ["tab_id", "value"],
                "additionalProperties": false
            }
        },
        {
            "name": "bab_translate_text",
            "description": "Translates text or paragraphs (English <-> Vietnamese or target language code) via Shawn's native Rust 3-Tier TLS engine at 0 LLM token cost.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "text": {
                        "type": "string",
                        "description": "Source text to translate."
                    },
                    "target_lang": {
                        "type": "string",
                        "description": "Target language code (e.g. 'vi' or 'en'). Default: 'vi'."
                    }
                },
                "required": ["text"],
                "additionalProperties": false
            }
        },
        {
            "name": "bab_hibernate_tabs",
            "description": "Hibernates finished AI research tabs to 0 MB physical RAM (preserving cookies & URLs) or closes them so long AI workflows never bloat system memory.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "tab_ids": {
                        "type": "array",
                        "items": { "type": "integer" },
                        "description": "Optional list of AI-authorized tab_ids. Omit to hibernate all background AI tabs."
                    },
                    "close": {
                        "type": "boolean",
                        "description": "If true, closes the specified AI tabs instead of hibernating them to 0 MB. Default: false."
                    }
                },
                "additionalProperties": false
            }
        }
    ])
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FramingMode {
    LineDelimited,
    ContentLength,
}

fn read_next_mcp_message<R: BufRead>(reader: &mut R) -> io::Result<Option<(Value, FramingMode)>> {
    loop {
        let mut first_line = String::new();
        let n = reader.read_line(&mut first_line)?;
        if n == 0 {
            return Ok(None);
        }
        let trimmed = first_line.trim();
        if trimmed.is_empty() {
            continue;
        }

        if trimmed.to_ascii_lowercase().starts_with("content-length:") {
            let len_str = trimmed["content-length:".len()..].trim();
            let content_len: usize = len_str
                .parse()
                .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "Bad Content-Length"))?;
            if content_len > 8 * 1024 * 1024 {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Frame too large",
                ));
            }
            // Consume remaining HTTP-style headers up to blank line
            loop {
                let mut hdr = String::new();
                if reader.read_line(&mut hdr)? == 0 || hdr.trim().is_empty() {
                    break;
                }
            }
            let mut body = vec![0u8; content_len];
            reader.read_exact(&mut body)?;
            let val: Value = serde_json::from_slice(&body)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
            return Ok(Some((val, FramingMode::ContentLength)));
        }

        let val: Value = serde_json::from_str(trimmed)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        return Ok(Some((val, FramingMode::LineDelimited)));
    }
}

fn write_mcp_response<W: Write>(
    writer: &mut W,
    mode: FramingMode,
    payload: &Value,
) -> io::Result<()> {
    let raw = serde_json::to_string(payload)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    match mode {
        FramingMode::LineDelimited => {
            writeln!(writer, "{raw}")?;
        }
        FramingMode::ContentLength => {
            write!(writer, "Content-Length: {}\r\n\r\n{}", raw.len(), raw)?;
        }
    }
    writer.flush()
}

/// Processes a single JSON-RPC 2.0 MCP message and returns `Some(response)` for requests
/// (or `None` for notifications that carry no `id`).
pub fn process_mcp_jsonrpc_message<F>(msg: &Value, mut invoke_tool: F) -> Option<Value>
where
    F: FnMut(&str, Value) -> Result<Value, String>,
{
    let id = msg.get("id").cloned();
    let method = msg.get("method").and_then(|m| m.as_str()).unwrap_or("");

    // JSON-RPC 2.0 Notifications have no `id` and MUST NOT receive a response.
    let req_id = id?;

    match method {
        "initialize" => {
            let client_ver = msg
                .get("params")
                .and_then(|p| p.get("protocolVersion"))
                .and_then(|v| v.as_str())
                .unwrap_or("2024-11-05");
            let negotiated = match client_ver {
                "2025-03-26" | "2024-11-05" => client_ver,
                _ => "2024-11-05",
            };
            Some(json!({
                "jsonrpc": "2.0",
                "id": req_id,
                "result": {
                    "protocolVersion": negotiated,
                    "capabilities": {
                        "tools": {
                            "listChanged": false
                        }
                    },
                    "serverInfo": {
                        "name": "shawn-browser",
                        "version": CURRENT_VERSION
                    },
                    "instructions": "Shawn Profile-Scoped MCP Bridge. Call `bab_list_profiles` or `bab_list_tabs` first; use `bab_read_page` for token-saving clean Markdown + interactive element `ref_id`s, and `bab_hibernate_tabs` when finished to reclaim RAM to 0 MB."
                }
            }))
        }
        "ping" => Some(json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "result": {}
        })),
        "tools/list" => Some(json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "result": {
                "tools": mcp_tools_catalog()
            }
        })),
        "resources/list" => Some(json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "result": {
                "resources": []
            }
        })),
        "prompts/list" => Some(json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "result": {
                "prompts": []
            }
        })),
        "tools/call" => {
            let params = msg.get("params").cloned().unwrap_or_else(|| json!({}));
            let Some(tool_name) = params.get("name").and_then(|v| v.as_str()) else {
                return Some(json!({
                    "jsonrpc": "2.0",
                    "id": req_id,
                    "error": {
                        "code": -32602,
                        "message": "Missing tool `name` in tools/call params."
                    }
                }));
            };
            let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));

            match invoke_tool(tool_name, args) {
                Ok(val) => {
                    let pretty = if let Some(s) = val.as_str() {
                        s.to_string()
                    } else {
                        serde_json::to_string_pretty(&val).unwrap_or_else(|_| val.to_string())
                    };
                    Some(json!({
                        "jsonrpc": "2.0",
                        "id": req_id,
                        "result": {
                            "content": [
                                {
                                    "type": "text",
                                    "text": pretty
                                }
                            ],
                            "isError": false
                        }
                    }))
                }
                Err(err_msg) => Some(json!({
                    "jsonrpc": "2.0",
                    "id": req_id,
                    "result": {
                        "content": [
                            {
                                "type": "text",
                                "text": format!("Shawn MCP Error: {err_msg}")
                            }
                        ],
                        "isError": true
                    }
                })),
            }
        }
        _ => Some(json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "error": {
                "code": -32601,
                "message": format!("Method not found: {method}")
            }
        })),
    }
}

/// Entrypoint for `Shawn.exe --mcp` (JSON-RPC 2.0 over `stdio`, zero GUI window spawned
/// unless auto-starting an enabled Shawn session on the first tool call).
pub fn run_mcp_stdio_server(data_dir: &Path) -> i32 {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut reader = BufReader::new(stdin.lock());
    let mut writer = io::BufWriter::new(stdout.lock());

    while let Ok(Some((msg, mode))) = read_next_mcp_message(&mut reader) {
        let maybe_resp = process_mcp_jsonrpc_message(&msg, |tool_name, args| {
            // `bab_translate_text` can even run headlessly via Rust TLS without needing a live window!
            if tool_name == "bab_translate_text" {
                let text = args
                    .get("text")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim();
                if text.is_empty() {
                    return Err("Parameter `text` cannot be empty.".to_string());
                }
                let target_lang = args
                    .get("target_lang")
                    .and_then(|v| v.as_str())
                    .unwrap_or("vi");
                let out = crate::translator::translate_batch_native(
                    target_lang,
                    &[text.to_string()],
                    None,
                )?;
                return Ok(json!({
                    "target_lang": target_lang,
                    "translated": out.into_iter().next().unwrap_or_default()
                }));
            }

            let ep = ensure_running_bab_bridge(data_dir)?;
            call_bridge_endpoint(&ep, tool_name, args)
        });

        if let Some(resp) = maybe_resp {
            if write_mcp_response(&mut writer, mode, &resp).is_err() {
                break;
            }
        }
    }
    0
}

/// Deterministic self-test for Shawn MCP (`256-bit Token Auth`, `Anti-DNS-Rebinding HTTP Rejection`,
/// `Profile-Scoped AI Firewall`, and both `LineDelimited` + `Content-Length` JSON-RPC 2.0 MCP framing).
pub fn run_mcp_engine_self_test() {
    // 1. 256-bit CSPRNG token uniqueness & constant-time comparison
    let tok1 = generate_256bit_hex_token();
    let tok2 = generate_256bit_hex_token();
    assert_eq!(tok1.len(), 64);
    assert_eq!(tok2.len(), 64);
    assert_ne!(tok1, tok2);
    assert!(constant_time_eq(tok1.as_bytes(), tok1.as_bytes()));
    assert!(!constant_time_eq(tok1.as_bytes(), tok2.as_bytes()));

    // 2. Spin up live authenticated 127.0.0.1 bridge with simulated Profile Firewall
    let tmp_dir = std::env::temp_dir().join("Shawn_McpEngine_SelfTest");
    let _ = fs::remove_dir_all(&tmp_dir);
    let bridge = McpLoopbackBridge::new(tmp_dir.clone());
    let port = bridge
        .start(|dispatch| {
            let res = match dispatch.tool.as_str() {
                "bab_list_profiles" => Ok(json!([
                    { "id": "personal", "ai_allowed": false, "firewall": "LOCKED" },
                    { "id": "work", "ai_allowed": true, "firewall": "ALLOWED" }
                ])),
                "bab_open_url" => {
                    let pid = dispatch
                        .args
                        .get("profile_id")
                        .and_then(|v| v.as_str())
                        .unwrap_or("work");
                    if pid == "personal" || pid == "private" {
                        Err("ERR_PROFILE_LOCKED: Profile 'personal' is protected by Shawn AI Firewall.".to_string())
                    } else {
                        Ok(json!({ "tab_id": 7, "profile_id": pid, "status": "loaded" }))
                    }
                }
                _ => Err("Unknown test tool".to_string()),
            };
            let _ = dispatch.reply_tx.send(res);
        })
        .expect("Loopback MCP bridge should bind 127.0.0.1:0");
    assert!(port > 0);

    let ep = load_live_bridge_endpoint(&tmp_dir).expect("Bridge lockfile must be readable");
    assert_eq!(ep.port, port);

    // 3. Verify browser HTTP Cross-Origin / DNS-Rebinding requests are immediately rejected with 403!
    {
        let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port);
        let mut rogue_http = TcpStream::connect(addr).expect("Connect loopback");
        rogue_http
            .write_all(b"POST / HTTP/1.1\r\nHost: localhost\r\n\r\n{\"tool\":\"bab_list_tabs\"}\n")
            .unwrap();
        let mut http_reply = String::new();
        let _ = rogue_http.read_to_string(&mut http_reply);
        assert!(
            http_reply.starts_with("HTTP/1.1 403 Forbidden"),
            "HTTP browser requests must be blocked at byte 0"
        );
    }

    // 4. Verify forged 256-bit token is rejected
    let forged_ep = McpBridgeEndpoint {
        port,
        token: "0".repeat(64),
        pid: ep.pid,
        version: ep.version.clone(),
    };
    let forged_err = call_bridge_endpoint(&forged_ep, "bab_list_profiles", json!({}))
        .expect_err("Forged token must fail");
    assert!(forged_err.contains("Unauthorized"));

    // 5. Verify full JSON-RPC 2.0 MCP lifecycle (`initialize` -> `tools/list` -> `tools/call` allowed & locked)
    let mut mock_stream = Vec::<u8>::new();
    let init_req = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": { "protocolVersion": "2024-11-05" }
    });
    let notif = json!({
        "jsonrpc": "2.0",
        "method": "notifications/initialized"
    });
    let list_req = json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/list"
    });
    let locked_call = json!({
        "jsonrpc": "2.0",
        "id": 3,
        "method": "tools/call",
        "params": {
            "name": "bab_open_url",
            "arguments": { "url": "https://vcbdigibank.vietcombank.com.vn", "profile_id": "personal" }
        }
    });
    let allowed_call = json!({
        "jsonrpc": "2.0",
        "id": 4,
        "method": "tools/call",
        "params": {
            "name": "bab_open_url",
            "arguments": { "url": "https://vnexpress.net", "profile_id": "work" }
        }
    });

    // Mix LineDelimited and Content-Length framing in the same stream!
    writeln!(mock_stream, "{init_req}").unwrap();
    writeln!(mock_stream, "{notif}").unwrap();
    let list_raw = serde_json::to_string(&list_req).unwrap();
    write!(
        mock_stream,
        "Content-Length: {}\r\n\r\n{}",
        list_raw.len(),
        list_raw
    )
    .unwrap();
    writeln!(mock_stream, "{locked_call}").unwrap();
    writeln!(mock_stream, "{allowed_call}").unwrap();

    let mut cursor = io::Cursor::new(mock_stream);
    let mut responses = Vec::new();
    while let Some((msg, _mode)) = read_next_mcp_message(&mut cursor).unwrap() {
        if let Some(r) = process_mcp_jsonrpc_message(&msg, |t, a| call_bridge_endpoint(&ep, t, a)) {
            responses.push(r);
        }
    }
    // 4 requests -> 4 responses (notification produced 0 responses!)
    assert_eq!(responses.len(), 4);
    assert_eq!(responses[0]["result"]["serverInfo"]["name"], "shawn-browser");
    assert_eq!(
        responses[1]["result"]["tools"]
            .as_array()
            .map(|a| a.len())
            .unwrap_or(0),
        8
    );
    assert_eq!(responses[2]["result"]["isError"], true);
    assert!(responses[2]["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or("")
        .contains("ERR_PROFILE_LOCKED"));
    assert_eq!(responses[3]["result"]["isError"], false);
    assert!(responses[3]["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or("")
        .contains("\"tab_id\": 7"));

    let snap = bridge.snapshot(true);
    assert!(snap.running);
    assert_eq!(snap.requests_served, 1);
    assert!(snap.blocked_unauthorized >= 2);
    assert!(snap.config_json_snippet.contains("--mcp"));

    bridge.stop();
    assert!(!tmp_dir.join(MCP_BRIDGE_LOCK_FILE).exists());
    let _ = fs::remove_dir_all(&tmp_dir);
}
