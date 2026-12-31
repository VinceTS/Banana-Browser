# Shawn `v1.0.1` — Security Hardening & Daily-Driver Release

<p align="center">
  <img src="assets/shawn_icon_256.png" alt="Shawn Logo" width="104" height="104" />
</p>

**Shawn `v1.0.1`** delivers a comprehensive Critical/High security audit remediation alongside core daily-driver browsing features for **Windows 10/11 (x64)** — including real OAuth/payment pop-up support, Find in Page (`Ctrl+F`), Print/PDF (`Ctrl+P`), Zoom UI, Download Cancellation with live speed/ETA, executable download confirmation, and anti-PID-reuse process tracking.

---

## Windows Release Artifacts
- **`Shawn-Setup-x64.exe`** *(Recommended)* — 1-Click Zero-UAC Windows installer (`%LOCALAPPDATA%\Programs\Shawn\Shawn.exe`), creating Desktop & Start Menu shortcuts and registering Shawn as a Windows Default Browser (`--open-url -- "%1"`).
- **`Shawn-Portable-x64.exe`** — Standalone portable executable (`Shawn.exe --mcp` ready out of the box).
- **`Shawn-Windows-x64.exe`** — Standard standalone Windows x64 binary for OTA updates.
- **`SHA256SUMS.txt`** — Cryptographic SHA-256 checksums for all release binaries.

---

## What's New in `v1.0.1`

### Security Hardening (Critical & High Remediation)
- **IPC & Bridge Defense**: Null-prototype JSON serialization immune to `Object.prototype` hijacking, exact host matching, and mandatory 256-bit per-tab nonce verification across all privileged tab IPC messages.
- **Crash & Injection Fixes**: Char-safe UTF-8 handling in shield logs & Unicode bookmark folder renames, MCP password redaction fix (`bab_read_page`), hardened CLI parser blocking protocol argument injection, CWD-isolated `yt-dlp` (`--ignore-config`, `--proto -all,+http,+https`) and `System32`-pinned uninstaller, and Shell UI `.textContent` XSS fix.
- **Network, Proxy & OTA Security**: Fail-closed profile proxy routing for Turbo downloads and MCP translation, fail-closed DNS-resolved SSRF and DoH checks, local proxy DNS-rebinding (`403 Forbidden`) and header-smuggling rejection, remote UNC `file://` blocking, container ID traversal validation, full-chain Authenticode revocation checking (`WTD_REVOKE_WHOLECHAIN`) + leaf signer SHA-256 thumbprint pinning, and repository-scoped HTTPS-443 update URL enforcement.

### Daily-Driver Features & QA Fixes
- **Real OAuth & Payment Pop-ups**: Preserves live `window.opener` and `postMessage()` for trusted SSO/payment pop-ups while closing the arbitrary-domain `/oauth` popup bypass.
- **Core Browser Ergonomics**: Non-mutating **Find in Page (`Ctrl+F`)**, **Print / Save as PDF (`Ctrl+P`)**, **Zoom controls (`Ctrl++`/`-`/`0`)** with Omnibox badge, **Fullscreen (`F11`)**, **Reload (`F5`/`Ctrl+R`)** with animated loading bar & Stop toggle, **20-tab Closed Tab Stack (`Ctrl+Shift+T`)**, closed-Shadow-DOM **Link Hover URL Preview**, and opt-in **Developer Tools (`F12`)**.
- **Downloads & Reliability**: Live download **Cancel**, real-time speed (`MB/s`) & ETA, confirmation banner for drive-by high-risk executables, Page Digest `reading_mins` fix, atomic middle-click bookmark opening, safe `.invalid` phishing test URLs, and Windows `GetProcessTimes` + Job Object process protection.

---

## Verification
- Windows target typecheck (`x86_64-pc-windows-gnu`): **PASS (0 errors, 0 warnings)**
- Automated Security & E2E Scenarios (`cargo test`): **14/14 scenarios PASS**
- Headless Engine & Security Self-Test (`shawn --self-test`): **33/33 stages PASS**
