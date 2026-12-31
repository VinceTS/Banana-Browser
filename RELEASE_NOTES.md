# Shawn `v1.0.0` — Initial Windows x64 Release

<p align="center">
  <img src="assets/shawn_icon_256.png" alt="Shawn Logo" width="104" height="104" />
</p>

**Shawn `v1.0.0`** is the initial public release of **Shawn** — an ultra-lightweight, security-hardened Rust desktop browser built exclusively for **Windows 10/11 (x64)** with a hellgreen S-serpent identity, Evergreen WebView2 rendering, `0-MB` tab hibernation, 24 isolated multi-account profiles, and a built-in profile-sandboxed AI MCP server.

---

## Windows Release Artifacts
- **`Shawn-Setup-x64.exe`** *(Recommended)* — 1-Click Zero-UAC Windows installer (`%LOCALAPPDATA%\Programs\Shawn\Shawn.exe`), creating Desktop & Start Menu shortcuts and registering Shawn as a Windows Default Browser.
- **`Shawn-Portable-x64.exe`** — Standalone portable executable (`Shawn.exe --mcp` ready out of the box).
- **`Shawn-Windows-x64.exe`** — Standard standalone Windows x64 binary for OTA updates.
- **`SHA256SUMS.txt`** — Cryptographic SHA-256 checksums for all release binaries.

---

## Highlights in `v1.0.0`

- **Ultra-Lightweight Native Rust Core + `0-MB` Sleeping Tabs**: `~16 MB` shell footprint, Win32 `EmptyWorkingSet`, `EcoQoS`, Gaming RAM Caps (`500 MB / 800 MB / 1.2 GB`), and Audio-Only Mode.
- **End-to-End Security & Privacy Hardening (P0 + P1 + P2)**:
  - Strict Shell CSP (`img-src data:; connect-src 'none'`), isolated in-tab raster-only favicons, tamper-resistant frozen JS bridges, and 256-bit per-tab nonces.
  - Fail-closed per-profile `HTTP`/`SOCKS5` proxy relays with DPAPI fail-closed encryption, memory zeroization, and full proxy routing across tabs, translator, and `yt-dlp`.
  - System32-pinned binary & DLL loading (CWE-427 safe), per-hop HTTPS host allowlists, DNS-resolved SSRF guards, RLO filename sanitization, NTFS `Mark-of-the-Web`, and SHA-256 + Authenticode OTA verification.
  - `StrictOriginIsolation`, native WebView2 Tracking Prevention, W3C GPC, Per-Site Permission Firewall, HTTPS-First, IDN Homograph Guard, Live Phishing Feed, and Full-Profile Panic Wipe.
- **Productivity & AI**:
  - 24 isolated profiles with drag-and-drop reordering, 1-click Microsoft Edge / Chrome / Brave / Cốc Cốc bookmark import, CSP-immune native Rust Translator (`EN ↔ VI`), 4-thread Turbo Media Downloader, and zero-Node.js Rust MCP Server (`--mcp`).

---

## Verification
- Windows target typecheck (`x86_64-pc-windows-gnu`): **PASS (0 errors)**
- Automated Security & E2E Scenarios (`cargo test`): **12/12 scenarios PASS**
- Headless Engine & Security Self-Test (`shawn --self-test`): **33/33 stages PASS**
