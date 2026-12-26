# Banana Browser — Release Notes (`v0.4.0`)

![Banana Browser Open-Source Rust Engine](docs/media/banana_brand_banner.png)

**Banana Browser `v0.4.0`** introduces our **2-Tier Smart Media Sniffer & 4-Thread Parallel `WinHTTP` Turbo Downloader**—bringing automatic open HTML5 Video/Audio stream detection, 4-connection IDM-style byte-range acceleration, open HLS `.m3u8` merging, and an optional 1-click external **`yt-dlp`** bridge while keeping the entire standalone installer under **`~2.85 MB`**.

[![Watch Full 1080p HD Promotional Video](docs/media/banana_browser_preview.gif)](docs/media/banana_browser_promo.mp4)

---

## Choose Your Edition (`v0.4.0`)

- **`BananaBrowser-Setup-x64.exe` *(Recommended for Desktop Users)***: 1-Click user-space installer (`< 0.25s`, zero UAC prompts). Automatically installs to `%LOCALAPPDATA%\Programs\BananaBrowser\`, creates **Desktop (`Banana Browser.lnk`)** and **Start Menu** shortcuts, registers in *Windows Settings → Installed Apps*, and launches Banana Browser immediately.
- **`BananaBrowser-Portable-x64.exe` *(Zero-Install Portable Edition)***: Run directly from any folder or USB drive without touching the Windows Registry.

---

## What's New in `v0.4.0`

### 1. Zero-Overhead Open HTML5 Video/Audio/HLS Sniffer (`100% DRM-Respecting`)
- **Dual Network + DOM Detection (`< 0.001 ms` CPU, `< 30 KB` RAM)**: Automatically detects open, non-DRM `.mp4`, `.webm`, `.mkv`, `.mp3`, `.m4a`, `.aac`, `.wav`, `.ogg`, and `.m3u8` streams directly inside our existing COM `WebResourceRequested` interceptor and HTML5 `<video>`/`<audio>` metadata hooks—without injecting intrusive floating bars that break webpage layouts.
- **Strict Copyright & DRM Respect**: Automatically skips EME (`mediaKeys`) and DRM-encrypted streams (`Widevine`, `PlayReady`, `FairPlay`, `#EXT-X-KEY`).
- **Glowing `⬇️ Media` Toolbar Badge**: Illuminates in Banana Gold whenever downloadable video or audio streams are detected on the active tab.

### 2. 4-Thread Parallel `WinHTTP` Turbo Downloader (`src/downloader.rs`)
- **IDM-Style 4-Connection `Range` Acceleration**: Probes remote servers for `HTTP 206 Partial Content` support and splits files (`>= 512 KB`) across **4 concurrent Rust worker threads** over native Windows TLS 1.3 (`WinHTTP`), merging parts seamlessly into your Windows `Downloads` folder (`SHGetKnownFolderPath(FOLDERID_Downloads)`).
- **Open HLS `.m3u8` Segment Merger**: Automatically resolves master/variant `.m3u8` playlists and merges unencrypted `.ts` video segments into a single playable local file.
- **Direct URL Turbo Input**: Paste any `.mp4`, `.mp3`, `.zip`, `.iso`, or `.exe` URL directly into the `⬇️ Media & Turbo Downloads` deck for 4x parallel downloading.

### 3. Optional External `yt-dlp` Extraction Bridge (`100% DMCA-Clean Open-Source Architecture`)
- Banana Browser ships **zero** hardcoded site-decryption scripts inside its repository or binary.
- Power users can click **`⚙️ Enable yt-dlp Plugin`** inside the `⬇️ Media` deck to link or auto-download the official open-source `yt-dlp.exe` binary into `%LOCALAPPDATA%\BananaBrowser\tools\`, unlocking 1-click **`🎬 Page Video (MP4)`** and **`🎵 Audio (MP3/M4A)`** extraction with live progress bars right inside Banana Browser.

---

## Author & Open-Source License

- **Author**: **Duong Birken** — [https://duongbirken.deta.vn](https://duongbirken.deta.vn)
- **License**: [MIT License](LICENSE)
