# Changelog

All notable changes to **Shawn** are documented in this file.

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
