# Banana Browser — Release Notes (`v0.2.0`)

![Banana Browser Open-Source Rust Engine](docs/media/banana_brand_banner.png)

**Banana Browser `v0.2.0`** introduces a **Zero-Bloat Silent GitHub OTA Self-Updater** powered directly by Windows native `WinHTTP` (TLS 1.3) and upgrades the browser to a **100% English-Default International Interface** with persistent disk configuration (`settings.json`).

[![Watch Full 1080p HD Promotional Video](docs/media/banana_browser_preview.gif)](docs/media/banana_browser_promo.mp4)

---

## What's New in `v0.2.0`

### 1. Silent Background GitHub OTA Updater & 1-Click Atomic Hot-Swap (`src/updater.rs`)
- **Zero-Crate-Bloat Native TLS 1.3 (`WinHTTP`)**: Queries `duongbirken2510/Banana-Browser/releases/latest` in a background OS thread 5 seconds after startup (`0 ms` UI stall, zero background Windows services when closed).
- **Subtle Golden `⬆️ Update vX.Y.Z` Toolbar Badge**: Never interrupts your workflow with startup popup modals. When a newer semantic version is published on GitHub Releases, Banana Browser silently pre-downloads the standalone `.exe` into `%TEMP%\BananaBrowser_Updates\`, verifies **PE64 magic bytes (`MZ` + `PE\0\0`)** and minimum binary size (`>= 500 KB`), and illuminates a compact golden **`⬆️ Update`** pill on the tab bar.
- **1-Click Install & Restart (`1 Second`)**: Atomically renames the running executable, hot-swaps the verified new binary into place, relaunches Banana Browser, and cleans up old `.old.exe` / temp installers automatically on next boot (**Two-Phase Update Garbage Collection**).
- **Dedicated `🔄 Software Update` Command Deck Tab**: Check for updates manually anytime, view installed version status, open GitHub Release Notes, or toggle automatic startup update checks.

### 2. 100% English-Default International UI & Persistent Settings (`src/settings.rs`)
- **100% English Out of the Box (`🇬🇧 EN`)**: Every toolbar control, Speed-Dial card, Hibernated Tab view, Command Deck pane, Rust host toast notification, and offline Anti-Phishing warning screen now defaults to crisp **100% English**.
- **Persistent User Configuration (`%LOCALAPPDATA%\BananaBrowser\settings.json`)**: Automatically remembers your chosen UI language (`EN` or `VI`), Hard Gaming RAM Cap (`Off` / `500 MB` / `800 MB` / `1.2 GB`), default Multi-Account Container, and auto-update preference across restarts.

---

## Core Engine Highlights (Carried Forward from `v0.1.0`)

- **~2.56 MB Standalone Native Executable & ~71 MB Cold-Start Working Set**
- **Manifest V3-Immune Native `adblock-rust` (`v0.14` Zero-Copy FlatBuffers)** at the COM `ICoreWebView2::WebResourceRequested` network layer
- **5 Hardware-Isolated Multi-Account Containers in One Window** (`Personal`, `Shop 1`, `Shop 2`, `Work`, `Private`)
- **True `0-MB` Background Tab Hibernation, Win32 `EmptyWorkingSet` & `EcoQoS` Efficiency-Core Scheduling**
- **Audio-Only `0% GPU` Video Mode, 1-Click `PiP`, `Alt + A` Inline Bilingual Translation & Instant Page Digest**

---

## Verification & 7-Stage Self-Test Suite

```powershell
cargo run -- --self-test
```

---

## Author & Open-Source License

- **Author**: **Duong Birken** — [https://duongbirken.deta.vn](https://duongbirken.deta.vn)
- **License**: [MIT License](LICENSE)
