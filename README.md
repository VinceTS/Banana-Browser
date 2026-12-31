<div align="center">

<img src="assets/shawn_icon_256.png" alt="Shawn Browser Logo" width="120" height="120" />

# Shawn (`v1.0.0`)

**Ultra-Lightweight, Security-Hardened Rust Desktop Browser for Windows 10/11**

*Evergreen WebView2 · `0-MB` Tab Hibernation · End-to-End Security Hardening · 24 Isolated Multi-Account Profiles with Per-Profile DPAPI Proxy · Manifest V3-Immune `adblock-rust` · 1-Click Encrypted DNS (`DoH + ECH`) · Native Rust Translator (`EN ↔ VI`) · 4-Thread Media Downloader · Profile-Sandboxed AI MCP Server (`--mcp`)*

[![Version: v1.0.0](https://img.shields.io/badge/Version-v1.0.0-39FF14?style=flat-square&labelColor=0D1510)](Cargo.toml)
[![Platform: Windows 10/11 x64](https://img.shields.io/badge/Platform-Windows%2010%2F11%20x64-16A34A?style=flat-square&labelColor=0D1510)](Cargo.toml)
[![Engine: Rust + WebView2](https://img.shields.io/badge/Engine-Rust%20%2B%20Evergreen%20WebView2-22C55E?style=flat-square&labelColor=0D1510&logo=rust)](Cargo.toml)
[![Security: Audited & Hardened](https://img.shields.io/badge/Security-P0%20%2B%20P1%20%2B%20P2%20Hardened-10B981?style=flat-square&labelColor=0D1510)](src/shield.rs)
[![Self-Tests: 33/33 Pass](https://img.shields.io/badge/Self--Tests-33%2F33%20Passing-4ADE80?style=flat-square&labelColor=0D1510)](.github/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-22C55E?style=flat-square&labelColor=0D1510)](LICENSE)

</div>

---

## Overview

**Shawn** is a fast, privacy-first, single-binary Rust desktop browser designed exclusively for **Windows 10 and Windows 11 (x64)**. Instead of shipping a bloated 200+ MB browser engine with background updater daemons and telemetry, Shawn pairs a compact native Rust orchestrator (`~16 MB` shell footprint, `~3.8 MB` standalone executable) with the OS-shared **Evergreen Microsoft Edge WebView2** runtime—delivering hardware-accelerated 4K60 rendering (`AV1` / `VP9` / `HEVC`), strict security boundaries, and instant `0-MB` sleeping tabs.

---

## Key Features

### 1. Security-First Architecture (Defense-in-Depth)
- **Strict Shell Isolation**: Zero-network Shell CSP (`default-src 'none'; img-src data:; connect-src 'none'`), navigation/popup lockdown on the Shell WebView, zero untrusted `innerHTML` sinks, and **Privileged Omnibox** suggestions rendered outside webpage DOMs.
- **Anti-IP & Anti-Incognito Leak Favicon Isolation**: Zero third-party favicon API calls; tab favicons are fetched strictly inside each tab's isolated/proxied/incognito context (`credentials: 'omit'`) and passed to the shell solely as size-bounded raster `data:image/*` URIs (SVG and remote URLs rejected).
- **Tamper-Resistant Content Bridge**: Native `JSON.stringify`, `Object.assign`, and `Object.defineProperty` captured at `document_start`; all privileged bridge entrypoints frozen (`writable: false, configurable: false`) with per-tab 256-bit CSPRNG nonces.
- **Fail-Closed Proxy Isolation & DPAPI Vault**: Per-profile HTTP/SOCKS5 proxy relays automatically tear down listeners on proxy clear or profile deletion, fail closed (`502 Bad Gateway` — never falling back to direct TCP), route both in-page translation and `yt-dlp` through the active profile proxy, encrypt stored proxy credentials with **Windows DPAPI (`CryptProtectData`)** fail-closed, and zeroize sensitive memory buffers after use.
- **Binary & Supply-Chain Hardening (CWE-427 Safe)**: All Windows system binaries (`cmd.exe`, `curl.exe`, `where.exe`, `explorer.exe`) resolved via OS `SHGetKnownFolderPath` (`FOLDERID_System` / `FOLDERID_Windows`); system DLLs (`bcrypt.dll`, `uxtheme.dll`) loaded strictly via `LoadLibraryExW(..., LOAD_LIBRARY_SEARCH_SYSTEM32)`.
- **Cryptographic OTA & Downloader Integrity**: Mandatory `SHA-256` verification + Windows **Authenticode (`WinVerifyTrust`)** anti-downgrade checks for updates, DNS-resolved IP SSRF guards across every redirect hop, strict per-hop HTTPS host allowlists for OTA, threat feeds, DoH, and translation, Unicode BiDi/RLO filename sanitization, NTFS `Zone.Identifier` (`Mark-of-the-Web`) quarantine tagging, and 1-click shell execution blocking for 50+ high-risk executable/macro/script extensions.

### 2. Daily-Driver Privacy & Shield Engine
- **Manifest V3-Immune Adblocking (`src/shield.rs`)**: Built-in `adblock-rust` (`v0.14`) operating at the native WebView2 COM network layer with curated EasyList + EasyPrivacy + ABPVN rules and custom filter support (`%LOCALAPPDATA%\Shawn\custom_filters.txt`).
- **HTTPS-First Mode, IDN Homograph Guard & Live Phishing Feed**: Automatically upgrades plaintext HTTP (with per-host exemptions), detects Punycode brand spoofing, and syncs a 24h-cached community phishing blocklist over TLS 1.3.
- **Per-Site Permission Firewall**: Native WebView2 COM control over `Camera`, `Microphone`, `Geolocation`, `Notifications`, and `Clipboard`, while denying high-risk unprompted permissions (`File Read/Write`, `Local Fonts`, `MIDI SysEx`, `Multiple Automatic Downloads`, `Sensors`, `Window Management`) by default.
- **WebView2 Privacy Controls & Full-Profile Panic Wipe**: Enables `StrictOriginIsolation`, `BlockInsecurePrivateNetworkRequests`, WebRTC non-proxied UDP leak blocking, native Tracking Prevention (`Balanced` / `Strict` / `Off`), W3C Global Privacy Control (`navigator.globalPrivacyControl = true`), and 1-click **Panic Wipe** across every profile (including hibernated tabs), logs, and sessions.
- **1-Click Encrypted DNS (`src/dns.rs`)**: Literal-IP DNS-over-HTTPS (`Cloudflare 1.1.1.1`, `AdGuard`, `Google 8.8.8.8`) + TLS 1.3 `ECH` with zero ISP UDP/53 bootstrap leak.

### 3. Ultra-Lightweight Memory & Tab Management (`src/memory.rs`)
- **True `0-MB` Tab Hibernation**: Inactive tabs tear down their renderer completely to reclaim `100%` of tab RAM while preserving URL, title, profile, and scroll context.
- **Win32 Memory Optimization**: Native `EmptyWorkingSet`, `EcoQoS` background throttling, configurable **Hard Gaming RAM Caps** (`500 MB / 800 MB / 1.2 GB`), and **Audio-Only Mode** (`0%` GPU video paint).

### 4. Multi-Account Workspace, Edge Import & Productivity
- **24 Isolated Profiles in One Window (`src/containers.rs` · `src/proxy.rs`)**: Hardware-isolated cookie/storage containers with 60fps drag-and-drop reordering, Pin-to-Top, instant quick filter, and per-profile authenticated `HTTP` / `SOCKS5` proxy with 1-click Exit IP verification.
- **1-Click Browser Import (`src/bookmarks.rs`)**: Auto-detects **Microsoft Edge** (Stable, Beta, Dev, Canary / `Edge SxS`), Chrome, Brave, Cốc Cốc, and HTML exports—supporting English & Vietnamese folder roots, automatic `Bookmarks.bak` fallback, `1:1` multi-profile mapping, 16 MB read cap, and XSS bookmarklet stripping.
- **CSP-Immune Native Rust Translator (`src/translator.rs`)**: Highlight text or press `Alt+A` for instant selection or batch full-page translation (`EN ↔ VI`) over native `WinHTTP` TLS 1.3.
- **4-Thread Turbo Media Downloader (`src/downloader.rs`)**: Captures open HTML5 `.mp4`/`.mp3`/`.m3u8` streams (DRM-respecting) with 4-thread range acceleration, bounded streaming HLS assembly, persistent download history (`Ctrl+J`), and optional SHA-256-verified `yt-dlp` integration.

### 5. Built-In Profile-Sandboxed AI MCP Server (`--mcp`) (`src/mcp.rs`)
- Zero-Node.js native Rust `JSON-RPC 2.0` `stdio` Model Context Protocol server for **Claude Desktop, Cursor, Antigravity, and Windsurf**.
- **Off by default**; when enabled, enforces a **Rust Profile AI Firewall** (`Personal` and `Private` locked by default), 256-bit `BCryptGenRandom` bearer token, `HTTP 403` Anti-DNS-Rebinding/Anti-CSRF guard, concurrency cap, and strict web URL allowlist (`file://`, `javascript:`, `data:`, and cloud metadata IPs blocked).

---

## AI MCP Quick Setup

1. Open **Shawn** → click **`⋮` Menu** → **`🤖 Shawn AI Agent (MCP)`** and toggle **ON**.
2. Under **🛡️ Profile AI Firewall**, choose which workspace profiles AI may access (`Personal` and `Private` stay locked by default).
3. Copy the MCP config snippet and add it to your AI client:

```json
{
  "mcpServers": {
    "shawn-browser": {
      "command": "C:\\Users\\<YOUR_USER>\\AppData\\Local\\Programs\\Shawn\\Shawn.exe",
      "args": ["--mcp"]
    }
  }
}
```

Or via Claude CLI:
```bash
claude mcp add shawn-browser -- "C:\Users\<YOUR_USER>\AppData\Local\Programs\Shawn\Shawn.exe" --mcp
```

---

## Systems Architecture

```mermaid
flowchart LR
    UI["Shawn Material You Shell\n(src/ui_html.rs · Strict CSP · img-src data:)"] <-->|"JSON IPC"| Core["Rust Orchestrator\n(src/main.rs)"]
    MCP["AI Agent MCP Client\n(--mcp stdio JSON-RPC)"] <-->|"127.0.0.1 + 256-bit Token\nProfile AI Firewall"| Core
    Core --> Containers["24 Isolated Profiles + DPAPI Fail-Closed Proxy\n(src/containers.rs · src/proxy.rs)"]
    Core --> Shield["adblock-rust + Tracking Prevention\nPermission Firewall + HTTPS-First + Live Feed\n(src/shield.rs · src/dns.rs)"]
    Core --> NavData["Frecency History + Edge/Chrome/Brave Importer\n(src/history.rs · src/bookmarks.rs)"]
    Core --> Trans["Native Rust TLS Translator\n(src/translator.rs · Host Allowlist)"]
    Core --> Memory["Win32 EmptyWorkingSet + 0-MB Hibernation\n(src/memory.rs)"]
    Core --> Media["4x Turbo DL + DNS-SSRF Guard + MotW\n(src/downloader.rs)"]
    Core --> OTA["SHA-256 + Authenticode OTA\n(src/updater.rs · src/installer.rs)"]
    Shield -->|"WebView2 COM"| Tabs["Evergreen WebView2\n(StrictOriginIsolation · 4K60 GPU)"]
```

---

## Building from Source

### Prerequisites
- **Windows 10 / 11 (x64)** with Microsoft Edge WebView2 Runtime *(pre-installed on Windows 10/11)*
- **Rust Toolchain** (`rustc >= 1.85`)

### Build & Run Self-Tests

```bash
# 1. Run all 12 automated security & E2E attack-simulation scenarios
cargo test

# 2. Run the 33-stage deterministic engine & security self-test suite
cargo run -- --self-test

# 3. Build the LTO-optimized Windows release binary
cargo build --release
```

### Custom Adblock Rules
Place EasyList / uBlock Origin / Adblock Plus rules in:
```text
%LOCALAPPDATA%\Shawn\custom_filters.txt
```

---

## Privacy & Data Storage

Shawn operates with **zero telemetry, zero crash reporting, and zero background daemons**. All local profile state, bookmarks, history, and DPAPI-encrypted proxy configurations reside exclusively under `%LOCALAPPDATA%\Shawn\`. See [PRIVACY.md](PRIVACY.md) for full details.

---

## License

MIT License — see [LICENSE](LICENSE) for details.
