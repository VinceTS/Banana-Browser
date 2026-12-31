use serde_json::Value;
#[cfg(target_os = "windows")]
use url::Url;

pub const ALLOWED_TRANSLATE_HOSTS: &[&str] = &[
    "clients5.google.com",
    "translate.googleapis.com",
    "api.mymemory.translated.net",
];

const MAX_TRANSLATE_RESPONSE_BYTES: usize = 512_000;

const CHROME_TRANSLATE_UA: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

/// Detects whether a text snippet contains Vietnamese diacritical characters (`ă, â, đ, ê, ô, ơ, ư` or tone marks).
pub fn has_vietnamese_chars(text: &str) -> bool {
    const VI_CHARS: &str = "àáạảãâầấậẩẫăằắặẳẵèéẹẻẽêềếệểễìíịỉĩòóọỏõôồốộổỗơờớợởỡùúụủũưừứựửữỳýỵỷỹđ\
                            ÀÁẠẢÃÂẦẤẬẨẪĂẰẮẶẲẴÈÉẸẺẼÊỀẾỆỂỄÌÍỊỈĨÒÓỌỎÕÔỒỐỘỔỖƠỜỚỢỞỠÙÚỤỦŨƯỪỨỰỬỮỲÝỴỶỸĐ";
    text.chars().any(|c| VI_CHARS.contains(c))
}

/// Normalizes whitespace and trims control characters before sending text to translation endpoints.
fn sanitize_source_text(raw: &str, max_chars: usize) -> String {
    let collapsed = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.chars().count() <= max_chars {
        collapsed
    } else {
        collapsed.chars().take(max_chars).collect()
    }
}

fn urlencode_component(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}

pub fn build_clients5_form_body(texts: &[String]) -> Vec<u8> {
    let mut form = String::new();
    for (idx, item) in texts.iter().enumerate() {
        if idx > 0 {
            form.push('&');
        }
        form.push_str("q=");
        form.push_str(&urlencode_component(item));
    }
    form.into_bytes()
}

/// Parses `clients5.google.com/translate_a/t?client=dict-chrome-ex` JSON payloads:
/// - Batch/Single with `sl=auto`: `[["Gentle way to work", "vi"], ["Fast browser", "vi"]]`
/// - Explicit `sl`: `["Gentle way to work", "Fast browser"]`
pub fn parse_clients5_response(raw_json: &str, expected_len: usize) -> Option<Vec<String>> {
    let val: Value = serde_json::from_str(raw_json).ok()?;
    let arr = val.as_array()?;
    if arr.is_empty() {
        return None;
    }

    // Special case when `expected_len == 1` and response is `["Translated", "src_lang"]` vs `[["Translated", "src_lang"]]`
    if expected_len == 1 && arr.len() == 2 && arr[0].is_string() && arr[1].is_string() {
        let s1 = arr[1].as_str().unwrap_or("");
        if s1.len() <= 5 && s1.chars().all(|c| c.is_ascii_alphabetic() || c == '-') {
            return Some(vec![arr[0].as_str()?.to_string()]);
        }
    }

    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        if let Some(s) = item.as_str() {
            out.push(s.to_string());
        } else if let Some(inner) = item.as_array() {
            if let Some(first_str) = inner.first().and_then(|v| v.as_str()) {
                out.push(first_str.to_string());
            } else {
                // Multi-sentence nested segments `[[["seg1","src1"],["seg2","src2"]],"vi"]`
                let mut joined = String::new();
                for seg in inner {
                    if let Some(s) = seg.as_str() {
                        joined.push_str(s);
                    } else if let Some(seg_arr) = seg.as_array() {
                        if let Some(s) = seg_arr.first().and_then(|v| v.as_str()) {
                            joined.push_str(s);
                        }
                    }
                }
                if !joined.is_empty() {
                    out.push(joined);
                }
            }
        }
    }

    if out.len() == expected_len {
        Some(out)
    } else if expected_len == 1 && !out.is_empty() {
        Some(vec![out.join(" ")])
    } else {
        None
    }
}

/// Parses `translate.googleapis.com/translate_a/single?client=gtx` JSON payloads:
/// `[[["Xin chào ", "Hello ", null, null, 1], ["thế giới", "world", null, null, 1]], null, "en"]`
pub fn parse_gtx_response(raw_json: &str) -> Option<String> {
    let val: Value = serde_json::from_str(raw_json).ok()?;
    let sentences = val.as_array()?.first()?.as_array()?;
    let mut out = String::new();
    for seg in sentences {
        if let Some(part) = seg.as_array().and_then(|a| a.first()).and_then(|v| v.as_str()) {
            out.push_str(part);
        }
    }
    if out.trim().is_empty() {
        None
    } else {
        Some(out)
    }
}

/// Parses `api.mymemory.translated.net/get` JSON fallback payloads.
pub fn parse_mymemory_response(raw_json: &str) -> Option<String> {
    let val: Value = serde_json::from_str(raw_json).ok()?;
    let txt = val
        .get("responseData")?
        .get("translatedText")?
        .as_str()?
        .trim();
    if txt.is_empty() || txt.starts_with("MYMEMORY WARNING") || txt.starts_with("PLEASE SELECT") {
        None
    } else {
        Some(txt.to_string())
    }
}

/// Executes an HTTPS `GET` or `POST` directly from the native Rust host (`WinHTTP` TLS 1.3 on Windows,
/// `/usr/bin/curl` SecureTransport on macOS), completely immune to webpage `Content-Security-Policy`
/// (`connect-src`) and `CORS` restrictions!
#[cfg(target_os = "windows")]
fn native_http_request(
    method: &str,
    raw_url: &str,
    content_type: Option<&str>,
    body_bytes: Option<&[u8]>,
    relay_port: Option<u16>,
) -> Result<(u32, String), String> {
    use std::ffi::c_void;
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::Networking::WinHttp::{
        WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest,
        WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
        WinHttpSendRequest, WinHttpSetOption, WinHttpSetTimeouts,
        WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_ACCESS_TYPE_NAMED_PROXY, WINHTTP_FLAG_SECURE,
        WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_NEVER,
        WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
    };

    if !crate::updater::is_https_url_in_hosts(raw_url, ALLOWED_TRANSLATE_HOSTS) {
        return Err("Blocked untrusted or non-HTTPS translation endpoint.".to_string());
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

    let parsed = Url::parse(raw_url).map_err(|e| format!("Invalid URL: {e}"))?;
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
        let agent = HSTRING::from(CHROME_TRANSLATE_UA);
        let (access_type, proxy_hstr) = if let Some(rp) = relay_port {
            (
                WINHTTP_ACCESS_TYPE_NAMED_PROXY,
                Some(HSTRING::from(format!("http=127.0.0.1:{rp};https=127.0.0.1:{rp}"))),
            )
        } else {
            (WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None)
        };
        let proxy_pwstr = proxy_hstr
            .as_ref()
            .map(|h| PCWSTR(h.as_ptr()))
            .unwrap_or(PCWSTR::null());

        let h_session = WinHttpHandle(WinHttpOpen(
            &agent,
            access_type,
            proxy_pwstr,
            PCWSTR::null(),
            0,
        ));
        if h_session.0.is_null() {
            return Err("WinHttpOpen failed".to_string());
        }
        let _ = WinHttpSetTimeouts(h_session.0, 4000, 5000, 7000, 8000);

        let host_w = HSTRING::from(host);
        let h_connect = WinHttpHandle(WinHttpConnect(h_session.0, &host_w, port, 0));
        if h_connect.0.is_null() {
            return Err("WinHttpConnect failed".to_string());
        }

        let verb = HSTRING::from(method);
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

        let no_redir: u32 = WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
        WinHttpSetOption(
            Some(h_request.0),
            WINHTTP_OPTION_REDIRECT_POLICY,
            Some(&no_redir.to_ne_bytes()),
        )
        .map_err(|e| format!("Failed disabling automatic HTTP redirects: {e}"))?;

        let mut hdr_str = String::from("Accept: application/json, text/plain, */*\r\n");
        if let Some(ct) = content_type {
            hdr_str.push_str(&format!("Content-Type: {ct}\r\n"));
        }
        let headers_utf16: Vec<u16> = hdr_str.encode_utf16().collect();
        let payload = body_bytes.unwrap_or(&[]);
        let opt_ptr = if payload.is_empty() {
            None
        } else {
            Some(payload.as_ptr() as *const c_void)
        };
        let payload_len = payload.len() as u32;

        WinHttpSendRequest(
            h_request.0,
            Some(&headers_utf16),
            opt_ptr,
            payload_len,
            payload_len,
            0,
        )
        .map_err(|e| format!("Send failed: {e}"))?;

        WinHttpReceiveResponse(h_request.0, std::ptr::null_mut())
            .map_err(|e| format!("Receive failed: {e}"))?;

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
        .map_err(|e| format!("Status read failed: {e}"))?;

        let mut resp_bytes: Vec<u8> = Vec::new();
        loop {
            let mut avail: u32 = 0;
            WinHttpQueryDataAvailable(h_request.0, &mut avail)
                .map_err(|e| format!("QueryDataAvailable failed: {e}"))?;
            if avail == 0 {
                break;
            }
            if resp_bytes.len() + (avail as usize) > MAX_TRANSLATE_RESPONSE_BYTES {
                return Err("Translation payload too large".to_string());
            }
            let chunk_len = avail.min(32_768);
            let mut chunk = vec![0u8; chunk_len as usize];
            let mut read: u32 = 0;
            WinHttpReadData(
                h_request.0,
                chunk.as_mut_ptr() as *mut c_void,
                chunk_len,
                &mut read,
            )
            .map_err(|e| format!("ReadData failed: {e}"))?;
            if read == 0 {
                break;
            }
            resp_bytes.extend_from_slice(&chunk[..read as usize]);
        }

        let text = String::from_utf8_lossy(&resp_bytes).into_owned();
        Ok((status_code, text))
    }
}

#[cfg(not(target_os = "windows"))]
fn native_http_request(
    method: &str,
    raw_url: &str,
    content_type: Option<&str>,
    body_bytes: Option<&[u8]>,
    relay_port: Option<u16>,
) -> Result<(u32, String), String> {
    use std::io::{Read, Write};
    use std::process::{Command, Stdio};

    if !crate::updater::is_https_url_in_hosts(raw_url, ALLOWED_TRANSLATE_HOSTS) {
        return Err("Blocked untrusted or non-HTTPS translation endpoint.".to_string());
    }

    let mut cmd = Command::new("/usr/bin/curl");
    cmd.args([
        "-sS",
        "--proto",
        "=https",
        "--max-redirs",
        "0",
        "--max-time",
        "10",
        "-X",
        method,
        "-A",
        CHROME_TRANSLATE_UA,
        "-H",
        "Accept: application/json, text/plain, */*",
        "-w",
        "\n__BANANA_HTTP_STATUS:%{http_code}",
    ]);
    if let Some(rp) = relay_port {
        cmd.args(["-x", &format!("http://127.0.0.1:{rp}")]);
    }
    if let Some(ct) = content_type {
        cmd.args(["-H", &format!("Content-Type: {ct}")]);
    }
    let has_body = body_bytes.map_or(false, |b| !b.is_empty());
    if has_body {
        cmd.args(["--data-binary", "@-"]);
        cmd.stdin(Stdio::piped());
    } else {
        cmd.stdin(Stdio::null());
    }
    cmd.arg("--");
    cmd.arg(raw_url);
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::null());

    let mut child = cmd.spawn().map_err(|e| format!("curl spawn error: {e}"))?;
    if let (true, Some(bytes)) = (has_body, body_bytes) {
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(bytes);
        }
    }
    let mut raw_out = Vec::new();
    if let Some(stdout) = child.stdout.take() {
        let mut limited = stdout.take((MAX_TRANSLATE_RESPONSE_BYTES + 128) as u64);
        let _ = limited.read_to_end(&mut raw_out);
    }
    let status = child
        .wait()
        .map_err(|e| format!("curl wait error: {e}"))?;
    if !status.success() {
        return Err("Network connection unavailable".to_string());
    }
    if raw_out.len() > MAX_TRANSLATE_RESPONSE_BYTES + 64 {
        return Err("Translation payload too large".to_string());
    }

    let full = String::from_utf8_lossy(&raw_out);
    if let Some(idx) = full.rfind("\n__BANANA_HTTP_STATUS:") {
        let body = full[..idx].to_string();
        let code_str = full[idx + "\n__BANANA_HTTP_STATUS:".len()..].trim();
        let code = code_str.parse::<u32>().unwrap_or(200);
        Ok((code, body))
    } else {
        Ok((200, full.into_owned()))
    }
}

fn translate_single_fallback(
    target_lang: &str,
    clean_text: &str,
    relay_port: Option<u16>,
) -> Result<String, String> {
    let tl = if target_lang.eq_ignore_ascii_case("en") {
        "en"
    } else {
        "vi"
    };
    let q_enc = urlencode_component(clean_text);

    // Tier 2: `translate.googleapis.com` with standard Chrome User-Agent
    let gtx_url = format!(
        "https://translate.googleapis.com/translate_a/single?client=gtx&sl=auto&tl={tl}&dt=t&q={q_enc}"
    );
    if let Ok((200, body)) = native_http_request("GET", &gtx_url, None, None, relay_port) {
        if let Some(parsed) = parse_gtx_response(&body) {
            return Ok(parsed);
        }
    }

    // Tier 3: Independent `api.mymemory.translated.net` backup (requires explicit `src|tl`)
    let inferred_src = if tl == "en" {
        if has_vietnamese_chars(clean_text) {
            "vi"
        } else {
            "fr"
        }
    } else {
        "en"
    };
    if inferred_src != tl {
        let mm_text: String = clean_text.chars().take(480).collect();
        let mm_url = format!(
            "https://api.mymemory.translated.net/get?q={}&langpair={inferred_src}|{tl}",
            urlencode_component(&mm_text)
        );
        if let Ok((200, body)) = native_http_request("GET", &mm_url, None, None, relay_port) {
            if let Some(parsed) = parse_mymemory_response(&body) {
                return Ok(parsed);
            }
        }
    }

    Err("Translation server temporarily unreachable.".to_string())
}

/// Translates 1 to 24 text blocks in a single native TLS batch request (`0%` CSP/CORS issues):
/// - Tier 1: `POST https://clients5.google.com/translate_a/t?client=dict-chrome-ex` (1 request for all paragraphs!)
/// - Tier 2: `GET https://translate.googleapis.com/translate_a/single?client=gtx`
/// - Tier 3: `GET https://api.mymemory.translated.net/get`
pub fn translate_batch_native(
    target_lang: &str,
    texts: &[String],
    relay_port: Option<u16>,
) -> Result<Vec<String>, String> {
    if texts.is_empty() {
        return Ok(Vec::new());
    }
    let tl = if target_lang.eq_ignore_ascii_case("en") {
        "en"
    } else {
        "vi"
    };

    let cleaned: Vec<String> = texts
        .iter()
        .take(24)
        .map(|s| sanitize_source_text(s, 1600))
        .collect();

    // Tier 1: Batch POST to `clients5.google.com`
    let clients5_url = format!(
        "https://clients5.google.com/translate_a/t?client=dict-chrome-ex&sl=auto&tl={tl}"
    );
    let form_body = build_clients5_form_body(&cleaned);

    let try_tier1 = |rp: Option<u16>| -> Option<Vec<String>> {
        let (code, body) = native_http_request(
            "POST",
            &clients5_url,
            Some("application/x-www-form-urlencoded; charset=UTF-8"),
            Some(&form_body),
            rp,
        )
        .ok()?;
        if code == 200 {
            parse_clients5_response(&body, cleaned.len())
        } else {
            None
        }
    };

    if let Some(batch_out) = try_tier1(relay_port) {
        return Ok(batch_out);
    }
    // If container proxy blocked `clients5`, fall back to Tier 2 / Tier 3 per item
    let mut fallback_out = Vec::with_capacity(cleaned.len());
    let mut any_ok = false;
    for item in &cleaned {
        if item.is_empty() {
            fallback_out.push(String::new());
            continue;
        }
        match translate_single_fallback(tl, item, relay_port) {
            Ok(t) => {
                any_ok = true;
                fallback_out.push(t);
            }
            Err(_) => {
                fallback_out.push(item.clone());
            }
        }
    }

    if any_ok {
        Ok(fallback_out)
    } else {
        Err("Unable to reach translation service.".to_string())
    }
}

/// Deterministic Stage 21 Self-Test verifying UTF-8 Vietnamese detection,
/// `clients5` single/batch JSON parsing, `gtx` nested segment parsing, and `MyMemory` fallback parsing.
pub fn run_translator_engine_self_test() {
    assert!(has_vietnamese_chars("Cách ⚡ nhẹ nhàng để làm việc hiệu quả hơn"));
    assert!(has_vietnamese_chars("ĐỒNG Ý"));
    assert!(!has_vietnamese_chars("Ultra-lightweight Rust desktop browser"));

    let form = String::from_utf8(build_clients5_form_body(&[
        "Cách nhẹ nhàng".to_string(),
        "Hello world".to_string(),
    ]))
    .expect("UTF-8 form body");
    assert!(form.starts_with("q=C%C3%A1ch+nh%E1%BA%B9+nh%C3%A0ng&q=Hello+world"));

    // 1. `clients5` single `sl=auto` response
    assert_eq!(
        parse_clients5_response(r#"[["Gentle way to work","vi"]]"#, 1),
        Some(vec!["Gentle way to work".to_string()])
    );
    // 2. `clients5` flat single `[translated, lang]` variant
    assert_eq!(
        parse_clients5_response(r#"["Gentle way to work","vi"]"#, 1),
        Some(vec!["Gentle way to work".to_string()])
    );
    // 3. `clients5` multi-paragraph batch response
    assert_eq!(
        parse_clients5_response(
            r#"[["Xin chào thế giới","en"],["Trình duyệt siêu nhẹ viết bằng Rust","en"]]"#,
            2
        ),
        Some(vec![
            "Xin chào thế giới".to_string(),
            "Trình duyệt siêu nhẹ viết bằng Rust".to_string()
        ])
    );

    // 4. `gtx` multi-sentence response
    assert_eq!(
        parse_gtx_response(
            r#"[[["Xin chào ","Hello ",null,null,1],["thế giới!","world!",null,null,1]],null,"en"]"#
        ),
        Some("Xin chào thế giới!".to_string())
    );

    // 5. `MyMemory` fallback response
    assert_eq!(
        parse_mymemory_response(
            r#"{"responseData":{"translatedText":"An easy way to work"},"responseStatus":200}"#
        ),
        Some("An easy way to work".to_string())
    );
    assert_eq!(
        parse_mymemory_response(
            r#"{"responseData":{"translatedText":"MYMEMORY WARNING: QUOTA"},"responseStatus":429}"#
        ),
        None
    );
}
