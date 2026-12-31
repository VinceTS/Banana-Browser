# Shawn `v2.0.0` — Windows x64 Release

<p align="center">
  <img src="assets/shawn_icon_256.png" alt="Shawn Logo" width="96" height="96" />
</p>

**Shawn `v2.0.0`** is a major milestone release focused 100% on **Windows 10/11 (x64)** — introducing the new **Shawn** brand & sculpted blue **"S"** identity, complete **P0 + P1 + P2 daily-driver security & privacy hardening** (at `0 MB` extra RAM), and **1-Click Microsoft Edge Bookmark Import**.

---

## Windows Downloads
- **`Shawn-Setup-x64.exe`** *(Recommended)* — 1-Click Zero-UAC Windows installer (`%LOCALAPPDATA%\Programs\Shawn\Shawn.exe`), creates Desktop & Start Menu shortcuts and registers Shawn as a Windows Default Browser.
- **`Shawn-Portable-x64.exe`** — Zero-install standalone executable (`Shawn.exe --mcp` ready out of the box).
- **`Shawn-Windows-x64.exe`** — Standard standalone Windows x64 binary for OTA updates.
- **`SHA256SUMS.txt`** — Cryptographic SHA-256 checksums for all release binaries.

---

## What's New in `v2.0.0`

### 1. Rebranded to **Shawn** with New Blue "S" Logo & Icons
- Complete rebrand across window chrome, installer, Windows Registry (`ShawnURL` / `ShawnHTML`), Desktop/Start Menu shortcuts (`Shawn.lnk`), OTA updater, MCP server (`shawn-browser`), and **Shawn Shield** warning pages.
- Custom sculpted blue **"S"** app icon (`assets/shawn.ico`, `assets/shawn_icon_256.png`, `assets/icon_64.rgba`) and matching vector SVG logo + cobalt/sky-blue accent palette in both Dark & Light themes.
- Streamlined to **Windows 10/11 x64 only** (removed legacy macOS build scripts and `.icns` assets).

### 2. 1-Click Microsoft Edge Bookmark Import
- Prioritizes **Microsoft Edge** auto-detection across **Stable, Beta, Dev, and Canary (`Edge SxS`)** channels, alongside Chrome, Brave, Cốc Cốc, and exported HTML files (`favorites_*.html`).
- Full English & Vietnamese Edge folder root support (`Favorites bar` / `Thanh mục yêu thích`, `Other favorites` / `Mục yêu thích khác`, `Mobile favorites`).
- Automatic **`Bookmarks.bak` fallback** when Edge is open and holding a lock on `Bookmarks`.
- Enforces a **16 MB** read cap and strictly strips dangerous `javascript:` / `data:` / `vbscript:` bookmarklets during import.

### 3. Complete P0 + P1 + P2 Security & Privacy Hardening (`0 MB` Extra RAM)
- **P0 Core Security**:
  - Strict Shell CSP (`default-src 'none'`) and zero dynamic `innerHTML` sinks.
  - **Option A Privileged Omnibox** (renders suggestions natively in the Shell UI with zero webpage DOM exposure).
  - Per-tab 256-bit CSPRNG IPC nonces, same-origin SPA anti-URL-spoofing, and URI scheme firewall.
  - Windows **DPAPI** encryption for per-profile proxy credentials and mandatory **SHA-256** verification for OTA updates & `yt-dlp`.
- **P1 Daily-Driver Defense**:
  - **HTTPS-First Mode** with per-host legacy HTTP exemption + Omnibox Connection Security badge (`HTTPS` / `HTTP` / `Local File`).
  - **IDN Homograph Guard** + 24h-cached **Live Community Phishing Feed** over TLS 1.3.
  - **Per-Site Permission Firewall** (`Camera`, `Mic`, `Location`, `Notifications`, `Clipboard` via WebView2 COM).
  - Private Network Access (`PNA`), `CRLSets`, WebRTC IP-leak flags, and native Windows **Authenticode (`WinVerifyTrust`)** anti-downgrade policy.
- **P2 Privacy & Hardening**:
  - **`StrictOriginIsolation`** process isolation in WebView2.
  - Native WebView2 **Tracking Prevention** (`Balanced` / `Strict` / `Off` via `ICoreWebView2Profile3`).
  - **W3C Global Privacy Control (`navigator.globalPrivacyControl = true`)**.
  - **1-Click Panic Wipe** (2-step confirmation to immediately clear cookies, cache, history, downloads & sessions and reclaim RAM).
  - Atomic `.tmp` + `rename` persistence for `settings.json`, `bookmarks.json`, and `history.json`.

---

## Verification
- `cargo check --target x86_64-pc-windows-msvc` (Debug & Release): **PASS (0 errors)**
- `shawn --self-test`: **29/29 stages PASS**
