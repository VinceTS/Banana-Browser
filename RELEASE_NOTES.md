# Banana Browser — Release Notes (`v0.3.0`)

![Banana Browser Open-Source Rust Engine](docs/media/banana_brand_banner.png)

**Banana Browser `v0.3.0`** ships our **1-Click Zero-UAC Windows Setup Installer (`BananaBrowser-Setup-x64.exe`)** with **automatic Desktop & Start Menu icon creation**, a **6-layer Retina Obsidian & 24K Banana Gold `.ICO` executable emblem (`16px → 256px`)**, and clean **Windows Installed Apps** uninstaller integration—while keeping the entire installer under **`~2.75 MB`**.

[![Watch Full 1080p HD Promotional Video](docs/media/banana_browser_preview.gif)](docs/media/banana_browser_promo.mp4)

---

## Choose Your Edition (`v0.3.0`)

- **`BananaBrowser-Setup-x64.exe` *(Recommended for Desktop Users)***: 1-Click user-space installer (`< 0.25s`, zero UAC prompts). Automatically installs to `%LOCALAPPDATA%\Programs\BananaBrowser\`, creates **Desktop (`Banana Browser.lnk`)** and **Start Menu** shortcuts (fully compatible with OneDrive-redirected Windows Desktops), registers in *Windows Settings → Installed Apps*, and launches Banana Browser immediately.
- **`BananaBrowser-Portable-x64.exe` *(Zero-Install Portable Edition)***: Run directly from any USB drive or folder without touching the Registry or Start Menu (includes an optional `📌 Create Desktop Icon` button inside the `🔄 Software Update` deck).

---

## What's New in `v0.3.0`

1. **1-Click Native Win32 Installer & Desktop Shortcut Engine (`src/installer.rs`)**:
   - Uses native COM `IShellLinkW` + `IPersistFile` and `SHGetKnownFolderPath(FOLDERID_Desktop / FOLDERID_Programs)` to create crisp Desktop & Start Menu shortcuts in milliseconds without spawning PowerShell or third-party NSIS bloat.
   - Registers `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\BananaBrowser` with `BananaBrowser.exe --uninstall` for clean 1-click removal.
2. **6-Resolution Retina PE Executable & Taskbar Icon (`assets/banana.ico` + `build.rs`)**:
   - Embeds `16×16`, `32×32`, `48×48`, `64×64`, `128×128`, and `256×256` RGBA PNG-in-ICO resources directly into the Windows PE binary via Windows SDK `rc.exe`, paired with a live `64×64` RGBA window/taskbar icon.
3. **In-App `📌 Create Desktop Icon` Action**:
   - Portable users can pin Banana Browser to their Windows Desktop at any time from the `🔄 Software Update` Command Deck.

---

## Core Engine Highlights

- **~2.73 MB Standalone Binary & ~71 MB Cold-Start Working Set**
- **Silent `WinHTTP` TLS 1.3 GitHub OTA Self-Updater** with PE64 magic-byte integrity verification & 1-second atomic hot-swap
- **100% English-Default International UI** (`🇬🇧 EN` / `🇻🇳 VI`) with persistent `settings.json`
- **Manifest V3-Immune Native `adblock-rust` (`v0.14` Zero-Copy FlatBuffers)** at COM `ICoreWebView2::WebResourceRequested`
- **5 Hardware-Isolated Multi-Account Containers in One Window** (`Personal`, `Shop 1`, `Shop 2`, `Work`, `Private`)
- **True `0-MB` Background Tab Hibernation, Win32 `EmptyWorkingSet`, `EcoQoS` & Hard Gaming RAM Caps**
- **Audio-Only `0% GPU` Video Mode, 1-Click `PiP`, `Alt + A` Inline Bilingual Translation & Instant Page Digest**

---

## Author & Open-Source License

- **Author**: **Duong Birken** — [https://duongbirken.deta.vn](https://duongbirken.deta.vn)
- **License**: [MIT License](LICENSE)
