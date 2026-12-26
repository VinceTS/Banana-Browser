# Banana Browser — Release Notes (`v0.1.0`)

![Banana Browser Open-Source Rust Engine](docs/media/banana_brand_banner.png)

**Banana Browser `v0.1.0`** is the inaugural open-source release of our ultra-lightweight, zero-telemetry desktop web browser written in **Rust** on top of the OS-native **Windows WebView2** rendering engine and **Brave's `adblock-rust` (`v0.14` Zero-Copy FlatBuffers)**.

[![Watch Full 1080p HD Promotional Video](docs/media/banana_browser_preview.gif)](docs/media/banana_browser_promo.mp4)

---

## Highlights & Measured Benchmarks

- **2.55 MB Standalone Native Executable**: Compiled with Link-Time Optimization (`lto = true`, `opt-level = "z"`, `strip = true`) — **~50x smaller** than standard Chromium/Electron browser installers (`130–170 MB`).
- **2.40 MB Rust Shell Core & 71.42 MB Cold-Start Working Set**: Reclaims physical OS memory immediately after startup via Win32 `EmptyWorkingSet` and runs background renderer processes on efficiency cores (`EcoQoS`).
- **Manifest V3-Immune Native Ad & Tracker Blocking**: Integrates `adblock-rust` directly at the COM network layer (`ICoreWebView2::WebResourceRequested`) — terminating ads, popups, and analytics beacons (`HTTP 204`) before a single byte hits the DOM.
- **5 Hardware-Isolated Multi-Account Containers in One Window**: Run separate cookie jars, `localStorage`, and `IndexedDB` sessions (`Personal`, `Shop 1`, `Shop 2`, `Work`, `Private`) side-by-side in a single window without spawning 5 separate Chrome profile windows.
- **Gamer & Streamer Resource Controls**:
  - **Hard Gaming RAM Cap (`500 MB` / `800 MB` / `1.2 GB`)**: Automatically hibernates idle background tabs down to **`0 MB` renderer RAM** while preserving container login state.
  - **Audio-Only `0% GPU` Video Mode**: Suspends video frame compositing on background music/podcast streams while keeping audio crystal-clear.
  - **1-Click Picture-in-Picture (`PiP`)**: Float any web video on top of your workspace.
- **Zero-Extension Built-In Productivity Suite**:
  - **Inline Bilingual Paragraph Translator (`Alt + A`)**
  - **1-Click Offline Article & Video Key-Point Digest**
  - **Automatic URL Tracking Parameter Stripper (`fbclid`, `gclid`, `ttclid`, `utm_*`)**
  - **Sub-Millisecond Offline Anti-Phishing Shield**

---

## English UI Showcase

| Zero-Renderer Speed Dial (`71.4 MB` RAM) | Isolated Multi-Account Containers |
| :---: | :---: |
| ![Speed Dial](docs/screenshots/01-speed-dial-en.png) | ![Containers](docs/screenshots/02-multi-containers-en.png) |

| Win32 RAM Trimmer & Hard Gaming RAM Cap | Native `adblock-rust` & Anti-Phishing Shield |
| :---: | :---: |
| ![RAM Optimizer](docs/screenshots/03-ram-gaming-cap-en.png) | ![Banana Shield](docs/screenshots/04-banana-shield-en.png) |

---

## Verification & Self-Test Suite

Run the deterministic 5-stage engine self-test from source:

```powershell
cargo run -- --self-test
```

---

## Author & Open-Source License

- **Author**: **Duong Birken** — [https://duongbirken.deta.vn](https://duongbirken.deta.vn)
- **License**: [MIT License](LICENSE)
