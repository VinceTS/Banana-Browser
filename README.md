<div align="center">

<img src="assets/shawn_icon_256.png" alt="Shawn Browser Logo" width="112" height="112" />

# Shawn (`v2.0.0`)

**Ultra-Lightweight, Hardened Rust Desktop Browser for Windows 10/11 — Native Evergreen WebView2, `0-MB` Tab Hibernation, Full P0+P1+P2 Security & Privacy Hardening, 1-Click Microsoft Edge / Chrome / Brave Import, 24 Isolated Multi-Account Profiles with Per-Profile Proxy, Manifest V3-Immune `adblock-rust`, 1-Click Secure DNS (`DoH + ECH`), Native Rust Translator (`EN ↔ VI`), 4-Thread Media Downloader, and Built-In Profile-Sandboxed AI MCP Server (`--mcp`).**

[![Release: v2.0.0](https://img.shields.io/badge/Release-v2.0.0-2563EB.svg?style=flat-square)](https://github.com/VinceTS/Banana-Browser/releases/tag/v2.0.0)
[![Platform: Windows 10/11 x64](https://img.shields.io/badge/Platform-Windows%2010%2F11%20x64-0EA5E9.svg?style=flat-square)](https://github.com/VinceTS/Banana-Browser/releases/latest)
[![Engine: Rust + WebView2](https://img.shields.io/badge/Engine-Rust%20%2B%20Evergreen%20WebView2-0F172A?style=flat-square&logo=rust)](Cargo.toml)
[![Security: P0+P1+P2 Hardened](https://img.shields.io/badge/Security-P0%20%2B%20P1%20%2B%20P2%20Hardened-10B981?style=flat-square)](src/shield.rs)
[![Self-Tests: 29/29 Pass](https://img.shields.io/badge/Self--Tests-29%2F29%20Passing-38BDF8?style=flat-square)](.github/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-3B82F6.svg?style=flat-square)](LICENSE)

[**Download Windows 1-Click Setup (`Shawn-Setup-x64.exe`)**](https://github.com/VinceTS/Banana-Browser/releases/latest/download/Shawn-Setup-x64.exe) · [**Download Portable (`Shawn-Portable-x64.exe`)**](https://github.com/VinceTS/Banana-Browser/releases/latest/download/Shawn-Portable-x64.exe) · [**SHA-256 Checksums**](https://github.com/VinceTS/Banana-Browser/releases/latest/download/SHA256SUMS.txt) · [**All Releases**](https://github.com/VinceTS/Banana-Browser/releases)

</div>

---

## Why Shawn?

Modern desktop browsers bundle 150–300+ MB Chromium copies, run persistent telemetry and updater daemons, eat gigabytes of RAM across background tabs, and expose all personal cookies when running multiple accounts or AI tools.

**Shawn (`v2.0.0`)** is a **Windows-first, zero-bloat Rust browser** built around the OS-shared **Evergreen Microsoft Edge WebView2** runtime—combining **ultra-low RAM usage**, **daily-driver security hardening (P0 + P1 + P2)**, and **1-click migration from Microsoft Edge**:

1. **Ultra-Lightweight & `0-MB` Tab Hibernation (`src/memory.rs`)**: Pairs a tiny native Rust shell (`~16 MB` shell process, `~3.8 MB` single-file `.exe`) with OS-shared Evergreen WebView2 for hardware-accelerated 4K60 video (`AV1`/`VP9`/`HEVC`). Background tabs tear down cleanly to **`0 MB` renderer RAM**, backed by Win32 `EmptyWorkingSet`, `EcoQoS`, Hard Gaming RAM Caps (`500 MB / 800 MB / 1.2 GB`), and Audio-Only video mode (`~0% GPU`).
2. **Daily-Driver Security & Privacy Hardening — P0 + P1 + P2 (`src/shield.rs` · `src/dns.rs` · `src/updater.rs` · `src/settings.rs`)**:
   - **P0 Core Security**: Strict Shell CSP (`default-src 'none'`), zero dynamic `innerHTML` sinks, **Option A Privileged Omnibox** (no webpage DOM exposure), per-tab 256-bit CSPRNG IPC nonces, strict same-origin SPA anti-URL-spoofing, URI scheme firewall, Windows **DPAPI** encryption for proxy credentials, and mandatory **SHA-256** verification on OTA updates & `yt-dlp`.
   - **P1 Daily-Driver Defense**: **HTTPS-First Mode** with per-host legacy HTTP exemption, **IDN Homograph Guard**, 24h-cached **Live Community Phishing Feed** over TLS 1.3, **Per-Site Permission Firewall** (`Camera`, `Mic`, `Location`, `Notifications`, `Clipboard` via WebView2 COM), Private Network Access (`PNA`), `CRLSets`, WebRTC leak guard, Omnibox Connection Security badge (`HTTPS` / `HTTP` / `Local File`), and native Windows **Authenticode (`WinVerifyTrust`)** anti-downgrade verification.
   - **P2 Privacy & Hardening**: **`StrictOriginIsolation`** process isolation, native WebView2 **Tracking Prevention** (`Balanced` / `Strict` / `Off` via `ICoreWebView2Profile3`), **W3C Global Privacy Control (`navigator.globalPrivacyControl = true`)**, **1-Click Panic Wipe** (2-step emergency wipe of cookies, cache, history, downloads & sessions), atomic `.tmp` + `rename` config persistence, and 16 MB / `http(s)`-only bookmark import guard.
3. **1-Click Microsoft Edge Bookmark Import (`src/bookmarks.rs`)**:
   - Auto-detects **Microsoft Edge** first (supporting **Edge Stable, Beta, Dev, and Canary / `Edge SxS`**), plus Chrome, Brave, Cốc Cốc, and exported `.html` files.
   - Recognizes both **English & Vietnamese** Edge folder roots (`Favorites bar` / `Thanh mục yêu thích`, `Other favorites` / `Mục yêu thích khác`, `Mobile favorites`).
   - Automatic **`Bookmarks.bak` fallback** when Microsoft Edge is open and holding a lock on `Bookmarks`.
   - Maps Edge multi-profiles `1:1` into isolated Shawn Containers and strips unsafe `javascript:` / `data:` bookmarklets during import.
4. **24 Isolated Multi-Account Profiles & Per-Profile Proxy (`src/containers.rs` · `src/proxy.rs`)**: Run up to 24 hardware-isolated cookie jars in one window with 60fps drag-and-drop reordering (`⠿`), quick filter, and per-profile authenticated `HTTP` / `SOCKS5` proxy (credentials protected with Windows DPAPI + 1-click Exit IP tester).
5. **Manifest V3-Immune `adblock-rust`, 3-Layer Smart Popup Shield & 1-Click Secure DNS (`src/shield.rs` · `src/dns.rs`)**: Brave's zero-copy `adblock-rust` (`v0.14`) at the WebView2 COM network boundary + 3-Layer Smart Popup & Click-Hijack Blocker (`Smart` / `Strict` / `Off` with OAuth & payment pass-through) + 1-Click Encrypted DNS (`Cloudflare 1.1.1.1`, `AdGuard`, `Google 8.8.8.8`) with TLS 1.3 `ECH`.
6. **CSP-Immune Native Rust Translator (`EN ↔ VI`) (`src/translator.rs`)**: Highlight text & right-click or press `Alt+A` for instant selection or batch full-page translation routed via native `WinHTTP` TLS 1.3 (bypasses strict webpage CSP 100% of the time).
7. **4-Thread Turbo Media Downloader & SmartScreen `Mark-of-the-Web` (`src/downloader.rs`)**: Auto-detects open HTML5 `.mp4`/`.mp3`/`.m3u8`, TikTok, and YouTube streams (`100%` DRM-respecting) with 4-thread parallel `WinHTTP` acceleration, circular SVG download progress ring, persistent `downloads_history.json` (`Ctrl+J`), and NTFS `Zone.Identifier` (`Mark-of-the-Web`) tagging for Windows Defender SmartScreen.
8. **Built-In Zero-Node.js Shawn MCP Server (`--mcp`) (`src/mcp.rs`)**: Native Rust `JSON-RPC 2.0` `stdio` Model Context Protocol server for **Claude Desktop, Cursor, Antigravity, and Windsurf**. Defaults to **OFF**; when enabled, enforces a **Rust Profile AI Firewall** (`Personal` & `Private` locked by default), 256-bit `BCryptGenRandom` loopback token, `HTTP 403` Anti-CSRF/DNS-Rebinding guard, and `~85%` lower LLM token cost via Clean Markdown + `[ref=1..N]` targets.

---

## 🤖 Shawn AI MCP Quick Setup

1. Open **Shawn** → click **`⋮` Menu** → **`🤖 Shawn AI Agent (MCP)`** and toggle **ON**.
2. Under **🛡️ Profile AI Firewall**, verify which workspace profiles AI may access (`Work` / `+ 🤖 AI Worker`). **`Personal` and `Private` remain locked by default.**
3. Click **`📋 Copy MCP JSON`** (or **`📋 Claude CLI`**) and add to your AI client:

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

## Head-to-Head Comparison (Windows 10/11)

| Capability | **Shawn (`v2.0.0`)** | **Google Chrome** | **Microsoft Edge** | **Brave** |
| :--- | :--- | :--- | :--- | :--- |
| **Installer Size** | **`~3.8 MB`** *(1-Click Zero-UAC)* | ~130 MB | ~150 MB (OS) | ~135 MB |
| **Cold-Start / Shell Footprint** | **`~16 MB` Rust shell / `~36 MB` cold** | ~277 MB | ~260–340 MB | ~270–350 MB |
| **Sleeping Tab RAM** | **True `0-MB` Renderer Teardown** | High (kept in process) | Medium | High |
| **Security Hardening** | **Evergreen WebView2 + P0/P1/P2 + SmartScreen + Authenticode** | Auto-Update + SafeBrowsing | Edge Update + SmartScreen | Chromium Fork Lag |
| **Privacy Controls** | **`adblock-rust` + Tracking Prevention + GPC + Strict Origin + Panic Wipe** | Restricted by MV3 | Tracking Prevention (Telemetry ON) | Shields (`adblock-rust`) |
| **Microsoft Edge Migration** | **1-Click Edge Stable/Beta/Dev/Canary + `Bookmarks.bak` + VI/EN** | Manual | Native | Partial |
| **Multi-Account + Proxy** | **24 Isolated Profiles in 1 Window + DPAPI Per-Profile Proxy** | Separate Windows | Separate Windows | Separate Windows |
| **Built-In AI Agent MCP** | **Native Rust `--mcp` + Profile Firewall** | External CDP | None | None |
| **Telemetry & Daemons** | **Zero (`0` Background Daemons)** | Heavy | Heavy | Optional |

---

## Systems Architecture

```mermaid
flowchart LR
    UI["Shawn Blue Material You Shell\n(src/ui_html.rs · Strict CSP)"] <-->|"JSON IPC"| Core["Rust Orchestrator\n(src/main.rs)"]
    MCP["AI Agent MCP Client\n(--mcp stdio JSON-RPC)"] <-->|"127.0.0.1 + 256-bit Token\nProfile AI Firewall"| Core
    Core --> Containers["24 Isolated Profiles + DPAPI Proxy\n(src/containers.rs · src/proxy.rs)"]
    Core --> Shield["adblock-rust + Tracking Prevention\nPermission Firewall + HTTPS-First\n(src/shield.rs · src/dns.rs)"]
    Core --> NavData["Frecency History + Edge Importer\n(src/history.rs · src/bookmarks.rs)"]
    Core --> Trans["3-Tier Native Rust TLS Translator\n(src/translator.rs)"]
    Core --> Memory["Win32 EmptyWorkingSet + 0-MB Sleep\n(src/memory.rs)"]
    Core --> Media["4x Turbo DL + SmartScreen MotW\n(src/downloader.rs)"]
    Core --> OTA["SHA-256 + Authenticode OTA\n(src/updater.rs · src/installer.rs)"]
    Shield -->|"WebView2 COM"| Tabs["Evergreen WebView2\n(StrictOriginIsolation · 4K60 GPU)"]
```

---

## Quick Start & Building from Source

### Prerequisites
- **Windows 10 / 11 (x64)** with Microsoft Edge WebView2 Runtime *(pre-installed on Windows 10/11)*
- **Rust Toolchain** (`rustc >= 1.85`)

### Build & Verify

```bash
# 1. Clone the repository
git clone https://github.com/VinceTS/Banana-Browser.git
cd Banana-Browser

# 2. Run the deterministic 29-stage security & engine self-test
cargo run -- --self-test

# 3. Build the LTO-optimized Windows release binary
cargo build --release
```

### Custom Adblock Filter Lists
Add standard EasyList / uBlock Origin / Adblock Plus rules to:
```text
%LOCALAPPDATA%\Shawn\custom_filters.txt
```
Shawn Shield automatically compiles your custom rules into its FlatBuffers network filter engine on startup.

---

## Release History

| Version | Highlights |
| :--- | :--- |
| **[`v2.0.0`](https://github.com/VinceTS/Banana-Browser/releases/tag/v2.0.0)** *(Latest)* | **Shawn Rebrand + New Blue "S" Logo & Icons + P0/P1/P2 Daily-Driver Security Hardening + 1-Click Microsoft Edge Bookmark Import + Windows-Only Focus**: Rebranded to **Shawn** with custom blue "S" icon (`shawn.ico`, `shawn_icon_256.png`, `icon_64.rgba`) and blue UI accent; removed macOS builds to focus 100% on Windows 10/11; added full P0/P1/P2 hardening (Strict CSP, Option A Omnibox, DPAPI proxy secrets, SHA-256 + Authenticode OTA, HTTPS-First, IDN Homograph Guard, Live Phishing Feed, Per-Site Permission Firewall, `StrictOriginIsolation`, WebView2 Tracking Prevention, W3C GPC, Panic Wipe, atomic JSON saves); upgraded 1-click Microsoft Edge bookmark import (Stable/Beta/Dev/Canary, EN/VI folders, `Bookmarks.bak` fallback, XSS bookmarklet filter). Verified with **29/29 self-tests**. |
| `v1.0.1` | 60fps Drag-and-Drop Profile Reordering (`⠿`), Pin-to-Top (`⤒`), and Instant Profile Quick-Filter. |
| `v1.0.0` | Built-in zero-Node.js Rust MCP server (`--mcp`), Profile-Scoped AI Firewall, and Windows SmartScreen `Mark-of-the-Web`. |
| `v0.9.x` | Frecency Omnibox autocomplete, `Ctrl+H` History, Folder CRUD (`📁+`), CSP-immune Rust Translator, 3-Layer Smart Popup Shield, Light/Dark/System themes, and Customizable Speed Dial. |

---

## License

MIT License — see [LICENSE](LICENSE) for details.
