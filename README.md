<div align="center">

<img src="docs/media/banana_brand_banner.png" alt="Banana Browser — Ultra-Lightweight Rust Web Browser" width="100%" />

# Banana Browser

**The Open-Source Cross-Platform Rust Desktop Browser (`Windows` & `macOS Universal`) Featuring a Frameless Chrome Material UI + `28px` Bookmarks Bar (`Ctrl+D`), 1-Click Brave / Chrome / Edge Bookmarks & Settings Importer, 1-Click Windows & macOS Default Browser Engine with Single-Instance Tab Forwarding, Minimal RAM (`~71 MB`), Native `adblock-rust` + Secure DNS (`DoH + TLS 1.3 ECH`), Single-Window Multi-Account Isolation with Per-Profile HTTP/SOCKS5 Proxy (`ip:port:user:pass`), and TikTok / YouTube / 4-Thread Media Downloading.**

[![License: MIT](https://img.shields.io/badge/License-MIT-F5C518.svg?style=flat-square)](LICENSE)
[![Built with Rust](https://img.shields.io/badge/Engine-Rust%20%2B%20WebView2%20%2F%20WKWebView-0B0D11?style=flat-square&logo=rust)](Cargo.toml)
[![Adblock Core](https://img.shields.io/badge/Shield-Brave%20adblock--rust%20v0.14-10B981?style=flat-square)](src/shield.rs)
[![Windows & macOS](https://img.shields.io/badge/Platforms-Windows%20x64%20%C2%B7%20macOS%20Universal-F5C518?style=flat-square)](https://github.com/duongbirken2510/Banana-Browser/releases/latest)
[![Cold-Start RAM](https://img.shields.io/badge/Cold--Start%20RAM-71.4%20MB-3B82F6?style=flat-square)](src/memory.rs)

[**Download Windows 1-Click Setup (`.EXE`)**](https://github.com/duongbirken2510/Banana-Browser/releases/latest/download/BananaBrowser-Setup-x64.exe) · [**Download macOS Universal (`.DMG` — Apple Silicon & Intel)**](https://github.com/duongbirken2510/Banana-Browser/releases/latest/download/BananaBrowser-macOS-Universal.dmg) · [**Windows Portable `.EXE`**](https://github.com/duongbirken2510/Banana-Browser/releases/latest/download/BananaBrowser-Portable-x64.exe) · [**Watch 1080p Promo (English)**](docs/media/banana_browser_promo.mp4) · [**Video Giới Thiệu (Tiếng Việt)**](docs/media/banana_browser_promo_vi.mp4) · [**Technical Whitepaper**](info/Introduce_BananaBrowser.md) · [**Privacy Policy**](PRIVACY.md) · [**Product Page**](https://duongbirken.deta.vn/banana-browser)

</div>

---

## Promotional Video Showcase (`v0.8.1` — English & Vietnamese)

<div align="center">
  <a href="docs/media/banana_browser_promo.mp4">
    <img src="docs/media/banana_browser_preview.gif" alt="Banana Browser v0.8.1 1080p Promotional Showcase" width="100%" />
  </a>
  <p>
    <strong>🎬 Full 1080p HD Narrated Promo Videos (with Voiceover &amp; Audio):</strong><br/>
    <a href="docs/media/banana_browser_promo.mp4"><strong>🇺🇸 Watch / Download English Edition (MP4)</strong></a> &nbsp;·&nbsp;
    <a href="docs/media/banana_browser_promo_vi.mp4"><strong>🇻🇳 Xem / Tải Bản Tiếng Việt (MP4)</strong></a>
  </p>
</div>

---

## Why Banana Browser?

Modern web browsers have turned into memory-hungry operating systems—bundling 150+ MB Chromium copies, running persistent background telemetry daemons, displaying sponsored newsfeeds on every New Tab, and crippling extension-based ad blockers through **Manifest V3**. Meanwhile, opening 5 separate work or store accounts in Chrome forces you to launch **5 separate profile windows**, burning **2.5 – 3.8 GB of RAM**.

**Banana Browser** rethinks desktop browsing from first principles in **Rust**:

1. **2.88 MB 1-Click Setup & 71.4 MB Cold-Start RAM**: Uses a `2.40 MB` zero-GC Rust native host paired with the OS-shared WebView2 runtime—delivering full hardware-accelerated 4K60fps video (`AV1`/`VP9`/`HEVC`) at **~75% lower baseline memory** than Chrome.
2. **Manifest V3-Immune Native Adblocking (`adblock-rust` v0.14) & 1-Click Secure DNS (`DoH + TLS 1.3 ECH`)**: Executes Brave's Zero-Copy FlatBuffers adblock engine directly at the COM network boundary (`ICoreWebView2::WebResourceRequested`) and pairs it with **1-Click Encrypted DNS-over-HTTPS** (`Cloudflare 1.1.1.1`, `AdGuard DNS`, `Google 8.8.8.8`) + **TLS 1.3 Encrypted Client Hello (`ECH`)** using literal-IP bootstrap (`0 MB` extra RAM, zero background WARP daemons, zero ISP UDP/53 DNS poisoning).
3. **Custom Multi-Account Profile Manager + Per-Profile HTTP & SOCKS5 Proxy in One Window (`Create · Edit · Proxy · Test IP · Clear · Delete`)**: Create up to 24 completely isolated cookie jars, `localStorage`, and `IndexedDB` profiles with custom names, 8 Chrome Avatar Ring colors, and **dedicated per-profile HTTP or SOCKS5 Authenticated Proxies** (`ip:port:user:pass`, `socks5://user:pass@ip:port`, `socks5:ip:port:user:pass`, or `ip:port`)—powered by a zero-popup local Rust relay (`127.0.0.1`), WebRTC IP-leak protection (`disable_non_proxied_udp`), remote SOCKS5 DNS (`ATYP = 0x03`), and a **1-Click Live Exit IP & Latency Tester** right inside the profile drawer.
4. **True `0-MB` Tab Hibernation & Hard Gaming RAM Cap**: Automatically tears down idle background tab renderers (`0 MB` RAM) while preserving authenticated Container sessions, trims physical memory via Win32 `EmptyWorkingSet`, schedules background processes onto CPU efficiency cores (`EcoQoS`), and enforces hard RAM ceilings (`500 MB` / `800 MB` / `1.2 GB`) while you game or stream.
5. **Audio-Only `0% GPU` Video Mode & Instant `PiP`**: Listen to YouTube music, podcasts, or lectures in the background with video frame painting suspended (`~0% GPU` load, zero FPS drops in games), or pop any video into an Always-on-Top Picture-in-Picture frame in 1 click.
6. **Chrome-Grade Frameless Material UI & Smart Bidirectional `Alt + A` Translation**: Merges the Windows titlebar directly into a **frameless connected Material You tab strip** (`— ▢ ✕`, liquid inverted bottom tab fillets, real website favicons, 100% crisp `1.65px` monochrome SVG vector icons with zero emoji clutter, a `999px` full-pill Omnibox without distracting counters, and a right-side Chrome Profile Avatar Ring), paired with **auto-detecting `EN ↔ VI` inline paragraph translation**, **1-Click Offline Article Digest**, **Automatic URL Tracker Stripping** (`fbclid`, `gclid`, `ttclid`, `utm_*`), and an **Offline Sub-Millisecond Anti-Phishing Shield**.
7. **Zero-Bloat Silent OTA Self-Updater (`WinHTTP` TLS 1.3)**: Checks GitHub Releases silently 5 seconds after boot using native Windows TLS (`0 KB` third-party HTTP crate bloat), pre-stages & verifies PE64 (`MZ`/`PE\0\0`) integrity in `%TEMP%`, illuminates a non-intrusive `⬆️ Update` badge, and applies updates with **1-Click Atomic Hot-Swap & Auto-Restart**.
8. **1-Click Zero-UAC Windows Setup & Retina Desktop Icon (`BananaBrowser-Setup-x64.exe`)**: Installs cleanly to `%LOCALAPPDATA%\Programs\BananaBrowser\`, automatically creates **Windows Desktop & Start Menu shortcuts** (OneDrive-redirect safe via `SHGetKnownFolderPath`), embeds a 6-layer Retina `.ICO` (`16px → 256px`), and registers a 1-click uninstaller in Windows *Installed Apps*—alongside a zero-install `BananaBrowser-Portable-x64.exe` edition.
9. **TikTok, YouTube & HTML5 Smart Media Grabber + 4-Thread Turbo Downloader (`src/downloader.rs`)**: Real-time SPA URL synchronization (`pushState`/`replaceState`) + authenticated browser-session TikTok CDN `.mp4` capture (`v16-webapp-prime` / `tiktokcdn`), 1-click YouTube Watch/Shorts & Reels `MP4` / `Audio` extraction (auto-enabling official `yt-dlp.exe` with Node.js EJS runtime support), and **4 parallel `WinHTTP` TLS 1.3 byte-range connections** for open HTML5 `.mp4`, `.mp3`, and `.m3u8` streams—keeping the core MIT repo 100% DMCA-clean and under `3 MB`.
10. **Chrome-Style `28px` Bookmarks Bar (`Ctrl+D`), 1-Click Brave / Chrome / Edge Importer & Default Browser Engine (`src/bookmarks.rs` · `src/installer.rs`)**: Auto-detects installed **Brave**, **Google Chrome**, **Microsoft Edge**, **Cốc Cốc**, or Netscape `.HTML` exports and migrates **Bookmarks, Folders, Multi-Account Profiles, Brave Shields Custom Adblock Rules, Default Search Engine (`Google` / `Brave` / `DuckDuckGo` / `Bing`), and Secure DNS (`DoH`)** in 1 click—paired with zero-UAC Windows 10/11 & macOS Default Browser registration (`http`, `https`, `.html`, `.pdf`, `.svg`, `.webp`) and `< 5 ms` **Single-Instance Tab Forwarding** from Zalo, Telegram, Messenger, and Office into your already-open window.

---

## Head-to-Head Comparison

| Benchmark / Capability | **Banana Browser** | **Google Chrome** | **Microsoft Edge** | **Opera GX** | **Brave** |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **1-Click Installer / Binary Size** | **`2.88 MB`** *(Auto Desktop Icon)* | ~130 MB | ~150 MB (OS) | ~145 MB | ~135 MB |
| **Cold-Start Physical RAM** | **`71.42 MB`** | ~290 – 380 MB | ~260 – 340 MB | ~380 – 490 MB | ~270 – 350 MB |
| **5 Accounts + 10 Tabs RAM** | **`~680 – 980 MB`** *(1 Window)* | ~2.6 – 3.6 GB *(5 Windows)* | ~2.4 – 3.3 GB *(5 Windows)* | ~2.9+ GB | ~2.3 – 3.1 GB |
| **Sleeping Tab Renderer RAM** | **`0 MB`** *(Full Teardown)* | ~45 – 110 MB | ~40 – 95 MB | ~60 – 120 MB | ~45 – 100 MB |
| **YouTube Music Background GPU** | **`~0% GPU`** *(Audio-Only)* | 3% – 8% GPU | 3% – 7% GPU | 4% – 9% GPU | 3% – 7% GPU |
| **Manifest V3-Immune Adblock** | **Yes (`adblock-rust` COM)** | No (Restricted by MV3) | No | No | Yes (`adblock-rust`) |
| **Multi-Account Tabs in 1 Window** | **Built-In (Up to 24 Profiles + Per-Profile Proxy)** | No (Separate Windows) | No (Separate Windows) | Workspaces (Shared Cookies) | No (Separate Windows) |
| **Media Sniffer & 4x Turbo Download** | **Built-In (`4-Thread WinHTTP` + `yt-dlp`)** | None (Single-Stream) | None (Single-Stream) | None | None |
| **Inline Bilingual Translate (`Alt+A`)** | **Built-In (`0 MB` Ext)** | Requires Extension | Full-Page Only | Requires Extension | Full-Page Only |
| **Silent Update Architecture** | **Zero-Daemon `WinHTTP` 1-Click OTA** | Persistent `GoogleUpdate` Daemon | Persistent `EdgeUpdate` Daemon | Background Updater | Background Updater |
| **Telemetry & Sponsored New Tab** | **Zero (100% Clean)** | Heavy Google Telemetry | Heavy MSN News/Ads | Sponsored Tiles/Telemetry | Optional Sponsored Ads |

---

## Real-World Windows 11 Kernel Benchmark (`Banana Browser v0.8.1` vs `Google Chrome`)

> **100% Transparent Process-Tree Methodology**: Recorded in a single **uncut `1920x1080 @ 30fps` One-Take** on `Intel Core i5-11400 · 16 GB RAM · Windows 11 Pro` using [`scripts/run_live_benchmark.ps1`](scripts/run_live_benchmark.ps1). Every `350 ms`, direct Win32 `NtQueryInformationProcess(ProcessVmCounters)` kernel calls sum **100% of `banana-browser.exe` + all descendant `msedgewebview2.exe` processes** against clean `chrome.exe` benchmark process trees (`Hard Gaming RAM Cap = Off` during Stages 1–3 so all 14 tabs run 100% awake and un-hibernated).

<div align="center">
  <a href="docs/benchmarks/banana_vs_chrome_benchmark_en.mp4">
    <img src="docs/benchmarks/banana_vs_chrome_benchmark_chart_en.png" alt="Banana Browser v0.8.1 vs Google Chrome — Real-World Windows 11 Kernel Benchmark Chart" width="100%" />
  </a>
  <p>
    <strong>🎬 Watch the Uncut 1080p Live Screen-Recorded Benchmark (with Timestamped Commentary &amp; Subtitles):</strong><br/>
    <a href="docs/benchmarks/banana_vs_chrome_benchmark_en.mp4"><strong>🇺🇸 English Narrated Benchmark (MP4)</strong></a> &nbsp;·&nbsp;
    <a href="docs/benchmarks/banana_vs_chrome_benchmark_vi.mp4"><strong>🇻🇳 Video Thuyết Minh Tiếng Việt (MP4)</strong></a> &nbsp;·&nbsp;
    <a href="docs/benchmarks/banana_vs_chrome_live.mp4"><strong>🎥 Raw Uncut Capture (MP4)</strong></a><br/>
    <a href="docs/benchmarks/BENCHMARK_REPORT_EN.md">📄 Full English Report</a> &nbsp;·&nbsp;
    <a href="docs/benchmarks/BENCHMARK_REPORT_VI.md">📄 Báo Cáo Tiếng Việt</a> &nbsp;·&nbsp;
    <a href="docs/benchmarks/banana_vs_chrome_facebook_chart.png">📊 Biểu Đồ Tiếng Việt (PNG)</a> &nbsp;·&nbsp;
    <a href="docs/benchmarks/benchmark_raw_samples.csv">📈 Raw 156-Sample Kernel CSV</a>
  </p>
</div>

| Live Benchmark Stage | **Banana (`Private WS`)** | **Chrome (`Private WS`)** | **Physical RAM Saved** | **Banana `Private Commit`** | **Chrome `Private Commit`** | **OS Processes** |
| :--- | ---: | ---: | :--- | ---: | ---: | :---: |
| **1. Cold Start (`New Tab`)** | **`36.5 MB`** | `277.4 MB` | **`-86.8%` (`7.60x` lighter · Frees `241 MB`)** | **`160.9 MB`** | `413.7 MB` | **`7`** vs `14` |
| **2. 5 Heavy Websites (`1 Profile · Cap Off`)** | **`1,069.4 MB`** | `1,512.2 MB` | **`-29.3%` (`1.41x` lighter · Frees `443 MB`)** | **`1,454.5 MB`** | `2,048.1 MB` | **`32`** vs `56` |
| **3. 5 Isolated Profiles (`14 Active Tabs`)** | **`1,893.8 MB`** | `3,906.5 MB` | **`-51.5%` (`2.06x` lighter · Frees `2,013 MB`)** | **`2,699.2 MB`** | `5,619.4 MB` | **`81`** vs `202` |
| **4. 13 BG Tabs Hibernated (`0-MB Sleep`)** | **`89.4 MB`** | `2,968.9 MB` | **`-97.0%` (`33.22x` lighter · Frees `2,880 MB`)** | **`484.6 MB`** | `3,783.6 MB` | **`13`** vs `75` |

| Stage 1 — Cold Start (`36.5 MB` vs `277.4 MB` · `-86.8%`) | Stage 2 — 5 Heavy Websites (`1,069 MB` vs `1,512 MB` · `-29.3%`) |
| :---: | :---: |
| ![Stage 1 Cold Start](docs/benchmarks/stage1_cold_start.png) | ![Stage 2 5 Real Websites](docs/benchmarks/stage2_5_websites.png) |

| Stage 3 — 5 Isolated Profiles · 14 Awake Tabs (`1,894 MB` vs `3,906 MB` · `-51.5%`) | Stage 4 — 1-Click `0-MB` Hibernation (`89.4 MB` vs `2,969 MB` · `-97.0%`) |
| :---: | :---: |
| ![Stage 3 5 Isolated Profiles](docs/benchmarks/stage3_5_profiles_14_tabs.png) | ![Stage 4 0-MB Hibernation](docs/benchmarks/stage4_tab_hibernation.png) |

---

## English Interface Tour

| Zero-Renderer Speed Dial (`71.4 MB` Cold Start) | Single-Window Multi-Account Containers |
| :---: | :---: |
| ![Speed Dial](docs/screenshots/01-speed-dial-en.png) | ![Multi-Account Containers](docs/screenshots/02-multi-containers-en.png) |

| Win32 RAM Trimmer & Hard Gaming RAM Cap | Native `adblock-rust` & Anti-Phishing Shield |
| :---: | :---: |
| ![RAM & Gaming Optimizer](docs/screenshots/03-ram-gaming-cap-en.png) | ![Banana Shield](docs/screenshots/04-banana-shield-en.png) |

<div align="center">
  <p><strong>Smart HTML5 Video/Audio Sniffer, 4-Thread IDM-Style Turbo Downloader &amp; Optional <code>yt-dlp</code> Bridge</strong></p>
  <img src="docs/screenshots/05-media-turbo-downloader-en.png" alt="Banana Browser 4-Thread Media Turbo Downloader" width="100%" />
</div>

---

## Systems Architecture

```mermaid
flowchart LR
    UI["Zero-Blur 0% GPU Shell\n(src/ui_html.rs)"] <-->|"JSON IPC"| Core["Rust Orchestrator\n(src/main.rs)"]
    Core --> Containers["Isolated WebContexts + Proxy\n(src/containers.rs · src/proxy.rs)"]
    Core --> Shield["adblock-rust v0.14 + Anti-Phishing\n(src/shield.rs)"]
    Core --> Memory["Win32 EmptyWorkingSet + EcoQoS\n(src/memory.rs)"]
    Core --> Media["Media Sniffer + 4x Range DL\n(src/downloader.rs)"]
    Core --> OTA["Silent WinHTTP OTA + 1-Click Setup\n(src/updater.rs · src/installer.rs)"]
    Shield -->|"COM WebResourceRequested\n(HTTP 204 Drop + Media Hook)"| Tabs["Disjoint Child WebViews\n(Hardware GPU Decode)"]
```

- **[`src/main.rs`](src/main.rs)** — Non-overlapping Win32 child `HWND` layout engine, Chromium zero-telemetry boot flags, hardware `HEVC`/`VP9`/`AV1` GPU video flags, and `0-MB` tab hibernation state machine.
- **[`src/shield.rs`](src/shield.rs)** — Native COM `ICoreWebView2::WebResourceRequested` interceptor powered by Brave's `adblock-rust` (`v0.14` FlatBuffers), automatic `fbclid`/`utm_*` URL cleaner, offline anti-phishing guard, and `0% GPU` Audio-Only / `PiP` / `Alt+A` bilingual translation scripts.
- **[`src/memory.rs`](src/memory.rs)** — Real-time Windows process-tree Working Set inspector (`CreateToolhelp32Snapshot`), instant `EmptyWorkingSet` memory trimmer, Windows 11 `EcoQoS` efficiency-core throttling, and Hard Gaming RAM Cap watchdog.
- **[`src/containers.rs`](src/containers.rs)** — Persistent multi-account profile CRUD manager (`profiles.json` — Create, Rename/Recolor, Per-Profile Proxy assignment, Clear Session, Delete with two-phase directory GC) backed by per-profile `wry::WebContext` / `WKWebsiteDataStore` storage isolation.
- **[`src/dns.rs`](src/dns.rs)** — Zero-dependency **1-Click Secure DNS (`DoH + TLS 1.3 ECH`)** engine supporting `Cloudflare 1.1.1.1`, `AdGuard DNS`, and `Google 8.8.8.8` via literal-IP RFC 8484 templates (preventing ISP DNS bootstrap poisoning), non-destructive WebView2 `Local State` & unified `--enable-features` configurator, macOS `WKWebsiteDataStore` Direct-DoH TTL cache resolver, and 1-click live DoH latency verifier.
- **[`src/proxy.rs`](src/proxy.rs)** — Zero-dependency authenticated HTTP Basic & SOCKS5 (RFC 1929 + `ATYP = 0x03` remote DNS) local loopback relay (`127.0.0.1`), live atomic proxy hot-swapping without cookie loss, WebRTC IP-leak protection, dynamic macOS 14+ `Network.framework` `nw_proxy_config_create_http_connect` attachment, and 1-click live exit IP / country / latency tester.
- **[`src/downloader.rs`](src/downloader.rs)** — Open HTML5 video/audio/HLS stream sniffer (100% DRM-respecting), 4-thread parallel `WinHTTP` byte-range chunked downloader, HLS `.ts` segment merger, and optional external `yt-dlp.exe` bridge.
- **[`src/updater.rs`](src/updater.rs)** — Zero-dependency `WinHTTP` TLS 1.3 GitHub Releases OTA updater, PE64 magic-byte integrity verifier, 1-click atomic binary hot-swap, and boot-time two-phase update garbage collector.
- **[`src/homepage.rs`](src/homepage.rs)** — Per-profile customizable Speed Dial store (`speed_dial.json` — Add, Edit, Reorder `‹/›`, Remove, Quick-Pick from Profile Bookmarks, and Reset Defaults at `0 MB` extra RAM), Custom Home & Startup URL configurator, persistent `0-MB` startup Pinned Tabs (`pinned_tabs.json`), and zero-clipping native dark OS Right-Click Tab Context Menu model (`Pin`, `Mute`, `Duplicate`, `Sleep 0 MB`, `Reload`, `Close Others`, `Close to Right`).
- **[`src/bookmarks.rs`](src/bookmarks.rs)** — Persistent JSON bookmark & folder store (`bookmarks.json`), Omnibox `★` star & `28px` Chrome Material Bookmarks Bar (`Ctrl+D` / `⌘+D`), and 1-click **Brave / Chrome / Edge / Cốc Cốc / Netscape `.HTML`** importer migrating Bookmarks, Profiles, Brave Shields custom adblock filters, Search Engine, and Secure DNS (`DoH`).
- **[`src/installer.rs`](src/installer.rs)** — Native Win32 1-Click Setup & Uninstaller (`IShellLinkW` COM Desktop/Start Menu `.lnk` creation, `SHGetKnownFolderPath` OneDrive-safe Desktop lookup, `HKCU` Installed Apps, and Windows 10/11 Default Browser `RegisteredApplications` / `BananaURL` / `BananaHTML` registration).
- **[`src/settings.rs`](src/settings.rs)** — Persistent JSON user configuration (`%LOCALAPPDATA%\BananaBrowser\settings.json`) defaulting to 100% English (`en`) with instant `EN / VI` switching.
- **[`src/ui_html.rs`](src/ui_html.rs)** — Frameless Chrome Material You Dark UI (`#1F2024` / `#2B2D31`) with connected liquid folder tabs, real website favicons, 100% monochrome SVG vector icons, `999px` Pill Omnibox, zero GPU-draining CSS blur filters, instant `EN / VI` localization, and 5-second auto-hiding tab-close undo.

---

## Quick Start & Building from Source

### Prerequisites
- **Windows 10 / 11 (x64)** with Microsoft Edge WebView2 Runtime *(pre-installed)*, **OR**
- **macOS 12 Monterey → macOS 15 Sequoia (`Apple Silicon M1–M4` & `Intel x86_64`)** using native Apple `WKWebView`
- **Rust Toolchain** (`rustc >= 1.85`)

### Build & Run (Windows & macOS)

```bash
# 1. Clone the repository
git clone https://github.com/duongbirken2510/Banana-Browser.git
cd Banana-Browser

# 2. Run the deterministic 25-stage engine self-test
cargo run -- --self-test

# 3. Compile the LTO-optimized release binary
cargo build --release

# 4. (macOS Optional) Package Retina .app bundle & compressed .DMG installer
bash scripts/package_macos_dmg.sh target/release/banana-browser dist/BananaBrowser-macOS.dmg
```

### Custom Adblock Filter Lists
Add any standard EasyList / uBlock Origin / Adblock Plus filter rules to:
```text
%LOCALAPPDATA%\BananaBrowser\custom_filters.txt
```
Banana Shield automatically compiles your custom rules into its FlatBuffers network filter engine on startup.

---

## Release History & What's New by Version

| Version | Binary Size | Key Engineering Milestones & New Capabilities |
| :--- | :---: | :--- |
| **[`v1.0.0`](https://github.com/duongbirken2510/Banana-Browser/releases/tag/v1.0.0)** *(Latest)* | **`~3.83 MB` (Win) / `~4.35 MB` (Mac)** | **Native Rust `Bab MCP` Server (`--mcp`), Profile-Scoped AI Firewall, 256-bit Loopback Auth & SmartScreen / Mark-of-the-Web Security Hardening (`src/mcp.rs` · `src/containers.rs` · `src/downloader.rs` · `src/dns.rs` · `src/shield.rs` · `src/ui_html.rs`)**: Embedded a zero-Node.js native Rust **Model Context Protocol (`MCP`)** server (`BananaBrowser.exe --mcp`, supporting both newline-delimited and `Content-Length` JSON-RPC 2.0 stdio framing for **Claude Desktop, Cursor, Antigravity & Windsurf**) with 8 token-optimized tools (`bab_list_profiles`, `bab_list_tabs`, `bab_open_url`, `bab_read_page` Clean Markdown + interactive `[ref=1..N]` cutting ~85% tokens, `bab_click`, `bab_fill`, `bab_translate_text`, and `bab_hibernate_tabs` `0-MB` reclamation); enforced a **Rust Profile AI Firewall** (`Personal` & `Private` profiles locked by default, 256-bit `BCryptGenRandom`/`/dev/urandom` bearer token, `HTTP 403` Anti-DNS-Rebinding/CSRF rejection, and `file://` block); and enabled **WebView2 SmartScreen Reputation + NTFS `Mark-of-the-Web` (`Zone.Identifier`)** malware scanning on downloaded files (`25/25` deterministic CI self-tests). |
| **[`v0.9.8`](https://github.com/duongbirken2510/Banana-Browser/releases/tag/v0.9.8)** | **`~3.55 MB` (Win) / `~4.15 MB` (Mac)** | **Frecency Omnibox Autocomplete (`vnex → vnexpress.net`, `face → facebook.com`), Zero-Bloat Browsing History (`Ctrl+H` / `⌘+Y`) & Full Bookmark Folder CRUD (`src/history.rs` · `src/bookmarks.rs` · `src/shield.rs` · `src/ui_html.rs`)**: Added a `~150 KB`-RAM Frecency Browsing History store (`history.json`, capped at 1,500 deduplicated entries, strict 0-trace Private/Incognito guard, `1h / 24h / Profile / All` clearing, and `Ctrl+H` / `⌘+Y` History Panel); instant **Chrome-style Inline Ghost Domain Completion** + **6-row Omnibox Suggestion Dropdown** (ranking Open Tabs, Bookmarks, Frecency History, Speed Dial & Curated Popular Sites—rendered via a zero-RAM Closed-Shadow-DOM mirror over live webpages with `0px` page shift); and full **Bookmark Folder Creation, Nested Subfolders (`/`), Rename, Safe Delete & Chrome `★` Star Folder Picker** (`23/23` deterministic CI self-tests). |
| **[`v0.9.7`](https://github.com/duongbirken2510/Banana-Browser/releases/tag/v0.9.7)** | **`~3.5 MB` (Win) / `~4.1 MB` (Mac)** | **CSP-Immune Native Rust Multi-Tier Translation Engine (`src/translator.rs` · `src/shield.rs` · `src/main.rs`)**: Replaced webpage-side cross-origin `fetch()` calls (which were blocked by strict `Content-Security-Policy: connect-src 'self'` headers and `gtx` HTTP 429 limits) with a zero-dependency **3-Tier Native Rust TLS Translation Engine** (`WinHTTP` TLS 1.3 on Windows + `/usr/bin/curl` SecureTransport on macOS: Tier 1 single-request batch `POST` via `clients5.google.com`, Tier 2 `gtx`, Tier 3 `MyMemory`, with automatic per-container proxy routing), plus smart source-language ordering (`VI → EN` prioritized first when highlighting Vietnamese text) and **21-stage** deterministic CI self-tests. |
| **[`v0.9.6`](https://github.com/duongbirken2510/Banana-Browser/releases/tag/v0.9.6)** | **`~3.45 MB` (Win) / `~4.05 MB` (Mac)** | **Right-Click Context Translate (`Selection & Page → VI / EN`), Contextual Omnibox Translate Pill, Chrome SVG Circular Download Ring & `Light / Dark / System` Theme (`src/shield.rs` · `src/ui_html.rs` · `src/bookmarks.rs` · `src/main.rs`)**: Added native WebView2 Right-Click Context Menu actions (`Translate Selection → Vietnamese / English` & `Translate Page → Vietnamese / English`) + cross-platform floating selection pill (`🍌 → VI | → EN`) and interactive floating translation card (`[🇻🇳 Tiếng Việt | 🇺🇸 English]` toggle & `📋 Copy`); hid the Omnibox translate button unless page translation is active (1-click restore original); upgraded the toolbar Download button with a **Chrome-style animated SVG circular progress ring** (orbital indeterminate spinner, determinate `0%–100%` radial stroke, and `3.6s` emerald `✓` completion flash at `0%` idle GPU); added persistent **Chrome Material You Light / Dark / System (`Auto`) themes** synced across browser UI, native Win32/macOS popup menus, and WebView2 `SetPreferredColorScheme`; and expanded deterministic CI to **20 self-tests**. |
| **[`v0.9.5`](https://github.com/duongbirken2510/Banana-Browser/releases/tag/v0.9.5)** | **`~3.4 MB` (Win) / `~4.0 MB` (Mac)** | **3-Layer Smart Popup & Anti-Click-Hijack Shield (`src/shield.rs` · `src/settings.rs` · `src/main.rs` · `src/ui_html.rs`)**: Neutralizes transparent full-viewport click-trap overlays (`pointerdown` capture), blocks synthetic `!e.isTrusted` `<a target="_blank">.click()` popunders, and filters cross-domain `window.open` click-hijacks + 110+ ad/popunder networks (`Monetag`, `OnClickAds`, `AdMaven`, `Adsterra`, `PopAds`...) at `0 MB` extra RAM—while automatically allowing real user-clicked links and trusted **OAuth / SSO / Payment Checkout** flows (`Google`, `Apple`, `Microsoft`, `GitHub`, `Zalo`, `PayPal`, `Stripe`, `VNPAY`, `MoMo`); adds `Smart` / `Strict` / `Off` modes, per-site **Allow Site** whitelist, **Recently Blocked Popups (`↗ Open Once`)**, and **19-stage** deterministic CI self-tests. |
| **[`v0.9.4`](https://github.com/duongbirken2510/Banana-Browser/releases/tag/v0.9.4)** | **`~3.3 MB` (Win) / `~3.9 MB` (Mac)** | **Per-Profile Customizable Homepage (`Speed Dial`), Custom Home URL, Persistent Pinned Tabs, Native Tab Audio Mute (`Ctrl+M`) & Right-Click Dark Tab Menu (`src/homepage.rs` · `src/shield.rs` · `src/ui_html.rs`)**: Customize up to 16 Homepage shortcuts independently per Multi-Account Profile (`speed_dial.json` — live favicons, hover `✎` Edit / `‹` `›` Reorder / `✕` Remove, 1-click pick from Profile Bookmarks, `↺ Reset Defaults`, and optional **Custom Home & Startup URL** via toolbar `🏠` / `Alt+Home` at `0 MB` extra RAM); **Chrome-style `42px` Pinned Tabs** persisted across restarts (`pinned_tabs.json`) at `0 MB` hibernated startup RAM and protected from accidental close; **1-Click Speaker `🔊/🔇` Tab Audio Mute (`Ctrl+M`)** powered by native WebView2 `ICoreWebView2_8::SetIsMuted` + `IsDocumentPlayingAudioChanged` on Windows and HTML5 media/audio hooks on macOS `WKWebView`; zero-clipping **Right-Click Native Dark Tab Context Menu** (**Win32 `TrackPopupMenuEx`** & **macOS `NSMenu`**); and **18-stage** deterministic CI self-tests. |
| **[`v0.9.3`](https://github.com/duongbirken2510/Banana-Browser/releases/tag/v0.9.3)** | **`~3.2 MB` (Win) / `~3.8 MB` (Mac)** | **Chrome Elastic Tab Strip, Mouse-Wheel Scroll, All-Tabs Search (`Ctrl+Shift+A`), Persistent Download History & Custom Download Folder (`src/ui_html.rs` · `src/downloader.rs` · `src/settings.rs`)**: Elastic Chrome tab sizing (`210px → 76px`, active `120px`, misclick-proof `✕` hiding on compact inactive tabs) + smooth **mouse-wheel horizontal scrolling** with persistent `scrollLeft`, `‹` `›` overflow arrows, and auto-reveal on new tabs; top-left `⌄` **All Open Tabs Search** (`Ctrl+Shift+A` / `⌘+Shift+A`), Middle-Click tab close, and `Ctrl+Tab` / `Ctrl+1..9` (`⌘+1..9`) hotkeys; persistent **`downloads_history.json`** (`Ctrl+J` / `⌘+Shift+J`) with `Open` / `Folder` / search / clear + **Custom Default Download Folder** via zero-bloat native OS Folder Picker (**Win32 `IFileOpenDialog`** & **macOS Finder**); and **17-stage** deterministic CI self-tests. |
| **[`v0.9.2`](https://github.com/duongbirken2510/Banana-Browser/releases/tag/v0.9.2)** | **`~3.2 MB` (Win) / `~3.8 MB` (Mac)** | **Per-Profile Isolated Bookmarks Bar, `1:1` Brave/Chrome Multi-Profile Mapping & Cross-Profile Search (`src/bookmarks.rs` · `src/main.rs` · `src/ui_html.rs`)**: Scoped bookmarks to each isolated Multi-Account Container (`container_id`), dynamically switching the `28px` Bookmarks Bar in `0 ms` per active tab (and auto-collapsing on empty profiles); mapped `Default` + secondary Brave/Chrome profiles (`Profile 1`, `Profile 2`, ...) `1:1` into their own isolated Banana Containers with automatic boot-time splitting of legacy merged folders; added `[This Profile] / [All Profiles]` search routing cross-profile bookmarks directly into their owning container & proxy; and expanded deterministic CI to **16 self-tests**. |
| **[`v0.9.1`](https://github.com/duongbirken2510/Banana-Browser/releases/tag/v0.9.1)** | **`~3.2 MB` (Win) / `~3.8 MB` (Mac)** | **Grouped Bookmark Folders, Native Multi-Level Dropdown Menus, Auto `»` Overflow & Compact Icon-Only Bar (`src/bookmarks.rs` · `src/ui_html.rs`)**: Grouped imported folders into clean `📁 Folder ▾` pills while preserving multi-level `Parent/Subfolder` hierarchies; partitioned `Other Bookmarks` (`Dấu trang khác`) into a right-pinned folder button; added `ResizeObserver` exact-fit measurement with a dynamic **`»` overflow button** (zero clipped pills); built `0.1 ms` zero-clipping native OS multi-level popup menus (**Win32 Dark `TrackPopupMenuEx`** & **macOS `NSMenu`**) with nested `Subfolder ▶` flyouts & `★ Bookmark Current Tab Here`; added **Compact Icon-Only Mode** fitting 25–35+ sites per row; and expanded deterministic CI to **15 self-tests**. |
| **[`v0.9.0`](https://github.com/duongbirken2510/Banana-Browser/releases/tag/v0.9.0)** | **`~3.2 MB` (Win) / `~3.7 MB` (Mac)** | **1-Click Brave / Chrome / Edge Bookmarks & Settings Importer, `28px` Bookmarks Bar (`Ctrl+D`) & Default Browser Engine (`src/bookmarks.rs` · `src/installer.rs` · `src/main.rs`)**: Added persistent `bookmarks.json`, Omnibox `★` star (`Ctrl+D` / `⌘+D`), non-overlapping `28px` Chrome Bookmarks Bar, and searchable Bookmarks Manager; 1-click auto-detection & migration from **Brave, Google Chrome, Microsoft Edge, Cốc Cốc & `.HTML`** (importing Bookmarks, Folders, Multi-Account Profiles, Brave Shields Custom Adblock Rules, Default Search Engine `Google`/`Brave`/`DuckDuckGo`/`Bing`, and `DoH`); zero-UAC Windows 10/11 & macOS Default Browser registration (`http`, `https`, `.html`, `.pdf`, `.svg`, `.webp`) + 1-click `ms-settings:defaultapps` shortcut; `< 5 ms` **Single-Instance Tab Forwarding** (`instance.lock` loopback IPC) so external app links open as tabs in your existing window; and **14-stage** deterministic CI self-tests. |
| **[`v0.8.2`](https://github.com/duongbirken2510/Banana-Browser/releases/tag/v0.8.2)** | **`~3.1 MB` (Win) / `~3.6 MB` (Mac)** | **macOS `WKWebView` Iframe Phantom-Tab Fix & Google Default Search (`src/main.rs` · `src/shield.rs`)**: Fixed upstream `wry 0.48` macOS `WKNavigationDelegate` subframe routing so embedded `<iframe>`s (`accounts.google.com`, `about:blank`, embeds) load undisturbed inside the page without spawning unwanted tabs, while genuine user `<a target="_blank">`, `⌘ + Click`, Middle-Click, and user-gesture `window.open` open cleanly with burst deduplication; switched default Omnibox & `New Tab` search engine to **Google (`https://www.google.com`)**; and expanded deterministic CI verification to **13 self-tests**. |
| **[`v0.8.1`](https://github.com/duongbirken2510/Banana-Browser/releases/tag/v0.8.1)** | **`~3.1 MB` (Win) / `~3.6 MB` (Mac)** | **1-Click Secure DNS (`DoH + TLS 1.3 ECH`) & Chrome Right-Popover UI Overhaul (`src/dns.rs` · `src/ui_html.rs`)**: Added zero-RAM 1-Click Encrypted DNS (`Cloudflare 1.1.1.1`, `AdGuard DNS`, `Google 8.8.8.8`) + TLS 1.3 `EncryptedClientHello` (`ECH`) & `UseDnsHttpsSvcb` with literal-IP RFC 8484 bootstrap and live millisecond DoH verifier; replaced the full-width horizontal drawer with a **right-aligned `368px` Chrome Popover / Side Panel** + authentic `⋮` Chrome vertical menu (zero dead horizontal space, zero vertical page jump); added global `color-scheme: dark` `5px` slim scrollbars; redesigned `banana://newtab` into a clean minimalist Chrome layout with interactive micro-pills; and expanded the deterministic test suite to **12 self-tests**. |
| **[`v0.8.0`](https://github.com/duongbirken2510/Banana-Browser/releases/tag/v0.8.0)** | **`~3.0 MB` (Win) / `~3.6 MB` (Mac)** | **Per-Profile HTTP & SOCKS5 Authenticated Proxy Isolation (`src/proxy.rs`)**: Assign each isolated container profile its own `HTTP` or `SOCKS5` proxy (`ip:port:user:pass`, `socks5:ip:port:user:pass`, `http://user:pass@ip:port`, `socks5://user:pass@ip:port`, or `ip:port`); zero-popup local loopback Rust relay (`0 KB` crate bloat) handling HTTP Basic Auth & RFC 1929 SOCKS5 Auth + remote DNS (`ATYP = 0x03`); live atomic proxy hot-swapping without wiping profile cookies; WebRTC UDP IP-leak guard (`disable_non_proxied_udp`); macOS 14+ dynamic `Network.framework` `WKWebsiteDataStore` proxy binding; masked UI proxy pills (`IP`) + **1-Click Live Exit IP Tester**; and **11-stage** deterministic engine self-tests. |
| **[`v0.7.0`](https://github.com/duongbirken2510/Banana-Browser/releases/tag/v0.7.0)** | **`~2.9 MB` (Win) / `~3.2 MB` (Mac)** | **Native macOS Universal (`Apple Silicon arm64` + `Intel x86_64`) & Cross-Platform Engine**: Full macOS `.DMG` & Retina `.app` bundle powered by Apple `WKWebView`; Brave `adblock-rust` `content-blocking` compiler generating native WebKit C++ bytecode `WKContentRuleList` blockers; per-tab 128-bit `WKWebsiteDataStore` Multi-Account Cookie Isolation (`macOS 14+`); XNU `proc_pid_rusage` `phys_footprint` RAM inspector + `0-MB` `WebContent` tab teardown; native AppKit Traffic Lights inset (`🔴 🟡 🟢`) & Menu Bar (`⌘C`/`⌘V`/`⌘T`/`⌘W`/`⌘L`/`⌥A`); 4-thread HTTP Range Turbo Downloader + `yt-dlp_macos` + Homebrew `ffmpeg`/`node` bridge; and 1-second Mach-O atomic OTA self-updater. |
| **[`v0.6.2`](https://github.com/duongbirken2510/Banana-Browser/releases/tag/v0.6.2)** | **`2.96 MB`** | **Full Multi-Account Profile CRUD Manager & Frameless Chrome Material UI**: Create up to 24 custom isolated profiles (`profiles.json`), rename/recolor live, 2-step cookie wipe & profile deletion, connected Material You folder tabs with real favicons, and 100% monochrome SVG vector UI. |
| **[`v0.4.0`](https://github.com/duongbirken2510/Banana-Browser/releases/tag/v0.4.0)** | **`2.83 MB`** | **2-Tier Smart Media Sniffer & 4-Thread Turbo Downloader (`src/downloader.rs`)**: Zero-overhead (`< 0.001 ms`) COM + HTML5 `<video>`/`<audio>` detection for open `.mp4`, `.webm`, `.mp3`, `.m4a`, `.wav`, and non-DRM `.m3u8` HLS streams (`100%` DRM/EME-respecting); IDM-style **4-thread parallel `WinHTTP` `HTTP 206` byte-range acceleration**; automatic open HLS `.ts` segment merger; direct URL turbo input; and an optional 1-click external **`yt-dlp.exe`** plugin bridge (`100%` DMCA-clean core repo). Expanded deterministic engine suite to **9 self-tests**. |
| **[`v0.3.0`](https://github.com/duongbirken2510/Banana-Browser/releases/tag/v0.3.0)** | **`2.75 MB`** | **1-Click Zero-UAC Windows Setup & Retina `.ICO` (`src/installer.rs` + `build.rs`)**: Dual-edition distribution (`BananaBrowser-Setup-x64.exe` & `BananaBrowser-Portable-x64.exe`); sub-second (`0.25s`) user-space installation to `%LOCALAPPDATA%\Programs\BananaBrowser\`; automatic **Desktop & Start Menu `.lnk` shortcut creation** via COM `IShellLinkW` + `SHGetKnownFolderPath` (compatible with OneDrive-redirected Desktops); 6-layer Retina `.ICO` (`16px → 256px`) compiled into PE resources + live taskbar icon; Windows *Installed Apps* 1-click uninstaller; and in-app `📌 Create Desktop Icon` action. |
| **[`v0.2.0`](https://github.com/duongbirken2510/Banana-Browser/releases/tag/v0.2.0)** | **`2.66 MB`** | **Silent `WinHTTP` TLS 1.3 GitHub OTA Self-Updater & English-Default Persistent UI (`src/updater.rs` + `src/settings.rs`)**: Zero-dependency background GitHub Releases checker (`0 KB` HTTP crate bloat, zero 24/7 background Windows services); pre-staged `%TEMP%` download with **PE64 `MZ` + `PE\0\0` magic-byte integrity verification**; non-intrusive golden `⬆️ Update` toolbar pill; **1-second atomic binary hot-swap & auto-restart** with two-phase boot garbage collection; **100% English-default international UI** out of the box; and persistent disk preferences (`settings.json` for `EN / VI` language, Gaming RAM Cap, default Container, and auto-update). |
| **[`v0.1.0`](https://github.com/duongbirken2510/Banana-Browser/releases/tag/v0.1.0)** | **`2.55 MB`** | **Initial Open-Source Rust Browser Core**: Zero-GC Rust native host + shared OS WebView2 hardware `AV1`/`VP9`/`HEVC` 4K60 engine (`71.42 MB` cold-start Working Set); Manifest V3-immune **Brave `adblock-rust` (`v0.14` FlatBuffers)** hooked at COM `ICoreWebView2::WebResourceRequested`; **5 hardware-isolated Multi-Account Containers** in one window (`Personal`, `Shop 1`, `Shop 2`, `Work`, `Private`); true **`0-MB` background tab hibernation**, Win32 `EmptyWorkingSet` trimmer, `EcoQoS` E-core scheduling & Hard Gaming RAM Caps (`500 MB / 800 MB / 1.2 GB`); **`~0% GPU` Audio-Only Video Mode** & 1-click `PiP`; `Alt + A` inline bilingual translator, instant offline article digest, `fbclid`/`utm_*` URL tracker stripper, and `< 0.01 ms` offline anti-phishing shield. |

---

## Documentation

- [**Live Windows 11 Kernel Benchmark Report (`EN` / `VI` + Raw CSV)**](docs/benchmarks/BENCHMARK_REPORT_EN.md)
- [**10-Chapter Product & Technical Whitepaper**](info/Introduce_BananaBrowser.md)
- [**Full Release Notes & Version History (`v0.1.0` – `v0.9.8`)**](RELEASE_NOTES.md)
- [**Changelog (`CHANGELOG.md`)**](CHANGELOG.md)

---

## Open-Source License & Author

<div align="center">
  <img src="docs/media/banana_cta_banner.png" alt="Banana Browser Open-Source Project by Duong Birken" width="100%" />
</div>

Released under the [**MIT License**](LICENSE).  
Created and maintained by **Duong Birken** ([https://duongbirken.deta.vn](https://duongbirken.deta.vn)). Contributions, issues, and filter-list improvements are warmly welcome!
