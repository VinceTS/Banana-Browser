# Changelog

All notable changes to **Shawn** are documented in this file.

## [1.0.1] - Security Hardening & Daily-Driver Release (Windows 10/11 x64)

### Security Fixes (Critical & High)
- **IPC Nonce & Prototype-Pollution Hardening**: Added null-prototype payload serialization immune to `Object.prototype.toJSON` and property setter hijacking, exact hostname matching, and mandatory per-tab 256-bit nonce verification for `popup_blocked`, `translate_request`, `media_detected`, `shield_blocked`, and `find_result`.
- **Remote UTF-8 DoS Crash Fixes**: Replaced unsafe byte-index slicing with char-safe truncation in `ShieldEngine::push_log` and segment-based folder prefix matching in `BookmarkManager::rename_folder_in` / popup menus.
- **MCP Password Redaction Fix**: Excluded `<input>`/`<textarea>`/`<select>` values from `label` extraction in `bab_read_page` and added `autocomplete="...password..."` masking.
- **CLI Argument Injection Defense**: Updated Windows Default Browser registry handlers to `--open-url -- "%1"`, stopped control-flag parsing after `--open-url`, `--`, or the first positional URL, and gated `--verify-ytdlp` to debug builds only.
- **Subprocess & CWD Planting Hardening**: Isolated `yt-dlp` working directory to `<data_dir>/tools` with `--ignore-config` and `--proto -all,+http,+https`, hardened `where.exe` tool checks against `Downloads`/`%TEMP%`, isolated concurrent download temp files by `job_id`, expanded high-risk download extension detection (`.msc`, `.xll`, `.xlam`, `.appinstaller`, `.msixbundle`, `.rdp`, `.mht`, `.mhtml`, `.psd1`), and pinned `System32\ping.exe` in `run_uninstall()`.
- **Shell UI XSS Fix**: Replaced unescaped `downloads_dir` interpolation in `innerHTML` with DOM `.textContent` and guarded `SVG_ICONS` lookups with `hasOwnProperty`.
- **OTA Updater & Authenticode Pinning**: Enabled full certificate chain revocation checking (`WTD_REVOKE_WHOLECHAIN`), added leaf signer SHA-256 thumbprint pinning across signed updates, and scoped trusted update URLs strictly to HTTPS port 443 on the official repository.
- **Proxy, DoH, SSRF & Container Isolation**: Routed Turbo media downloads and MCP translation fail-closed through the active profile proxy, removed headless MCP bypass, blocked remote UNC/SMB `file://host/...` URLs, switched DNS-resolved SSRF and DoH checks to fail-closed, rejected DNS-rebinding origin-form proxy requests (`403 Forbidden`) and bare CR/LF header smuggling, replaced plaintext proxy test probes with HTTPS-only, validated container IDs on load, prevented `www.com` TLD popup bypass, and blocked HTTPS permission grants from applying to insecure `http://` origins.

### Daily-Driver Features & QA Fixes
- **Real OAuth & Payment Pop-ups**: Preserved live `window.opener` and `postMessage()` for genuine OAuth/SSO, payment checkout, and user-triggered `about:blank` pop-ups while removing the arbitrary-domain `/oauth` popup bypass.
- **Essential Browsing Controls**: Added non-mutating **Find in Page (`Ctrl+F`)** via `CSS.highlights`, **Print / Save as PDF (`Ctrl+P`)**, **Zoom controls (`Ctrl++`/`-`/`0`)** with Omnibox percentage pill, **Fullscreen (`F11`)**, **Reload (`F5`/`Ctrl+R`)** with live loading bar & Stop button, **20-tab Closed Tab Stack (`Ctrl+Shift+T`)**, closed-Shadow-DOM **Link Hover URL Preview**, and opt-in **Developer Tools (`F12`)** toggle.
- **Download Manager & Safety**: Added active download **Cancel** (aborting Turbo/HLS/`yt-dlp` cleanly), real-time speed (`MB/s`) & ETA, and an explicit confirmation banner before downloading high-risk executables.
- **QA & Windows Process Hardening**: Fixed Page Digest `reading_mins` display, fixed middle-click bookmark race condition with atomic `open_url_in_new_tab`, switched Test Phishing presets to safe RFC-2606 `.invalid` domains, updated repository Speed Dial links, and added Windows `GetProcessTimes` anti-PID-reuse verification + Job Object lifecycle grouping in `memory.rs`.
- **Verification**: All **14/14** automated `cargo test` security/E2E scenarios and **33/33** headless self-test stages passing; Windows `x86_64-pc-windows-gnu` cross-check passing with 0 errors.

## [1.0.0] - Initial Public Release (Windows 10/11 x64)

### Highlights
- **Shawn Brand & Hellgreen Serpent "S" Identity**: Custom hellgreen S-shaped viper app icon (`assets/shawn.ico`, `assets/shawn_icon_256.png`, `assets/icon_64.rgba`), matching inline vector logo, and hellgreen-accented Dark & Light Material You themes.
- **Evergreen WebView2 + `0-MB` Tab Hibernation**: Native Rust shell (`~16 MB` shell footprint, `~3.8 MB` release binary) with true `0-MB` sleeping tabs, Win32 `EmptyWorkingSet`, `EcoQoS`, Hard Gaming RAM Caps, and Audio-Only Mode.
- **Full Security & Privacy Hardening (P0 + P1 + P2)**:
  - Strict Shell CSP (`default-src 'none'; img-src data:; connect-src 'none'`), Shell navigation/popup lockdown, zero untrusted `innerHTML` sinks, and Privileged Omnibox.
  - Isolated in-tab raster-only favicon fetching (`credentials: 'omit'`, zero third-party favicon APIs).
  - Tamper-resistant `document_start` JS bridge freezing across all 6 privileged Rust → JS hooks with per-tab 256-bit CSPRNG nonces.
  - Per-profile fail-closed `HTTP` / `SOCKS5` proxy relays with clean listener teardown, concurrency caps, RAII ephemeral probe cleanup, Windows DPAPI fail-closed credential encryption, and memory zeroization.
  - CWE-427 protection: `SHGetKnownFolderPath` resolution for all Windows system binaries and `LoadLibraryExW(..., LOAD_LIBRARY_SEARCH_SYSTEM32)` for `bcrypt.dll` and `uxtheme.dll`.
  - Strict per-hop HTTPS host allowlists and redirect controls across OTA updater, live phishing feed, literal-IP DoH, translator, and `yt-dlp` installation.
  - DNS-resolved IP SSRF protection, `yt-dlp` output path containment & per-profile proxy routing, streaming HLS caps, Unicode BiDi/RLO filename sanitization, NTFS `Zone.Identifier` (`Mark-of-the-Web`), and 50+ high-risk download extension launch guards.
  - WebView2 `StrictOriginIsolation`, Private Network Access blocking, Tracking Prevention, W3C Global Privacy Control, Per-Site Permission Firewall (blocking high-risk unprompted permissions by default), full-profile **Panic Wipe**, and atomic `0600` local store persistence.
- **Multi-Account Profiles, Browser Import, Translator & Built-In MCP (`--mcp`)**:
  - 24 isolated Multi-Account Profiles with 60fps drag-and-drop reordering and quick filter.
  - 1-Click Microsoft Edge (Stable/Beta/Dev/Canary + `Bookmarks.bak` fallback + EN/VI folder roots), Chrome, Brave, Cốc Cốc, and HTML bookmark import.
  - Native Rust TLS Translator (`EN ↔ VI`) and 4-Thread Turbo Media Downloader.
  - Built-in zero-Node.js Rust MCP Server (`--mcp`) with Profile AI Firewall, 256-bit CSPRNG token, HTTP 403 Anti-CSRF/DNS-Rebinding guard, and strict web URL allowlist.
- **Verification**: All **12/12** automated `cargo test` security/E2E scenarios and **33/33** deterministic headless self-test stages passing.
