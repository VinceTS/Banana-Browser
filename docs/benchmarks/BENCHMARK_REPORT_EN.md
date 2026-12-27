# Live Windows 11 Kernel Benchmark: Banana Browser v0.8.1 vs Google Chrome

- **Recorded Live (Uncut One-Take)**: `2026-12-27` (`1920x1080 @ 30fps`, `87.8s` continuous capture)
- **Test Hardware**:
  - **CPU**: `11th Gen Intel(R) Core(TM) i5-11400 @ 2.60GHz`
  - **RAM**: `16.0 GB` (`15.8 GB usable`)
  - **OS**: `Microsoft Windows 11 Pro (x64)`
- **Tested Binaries**:
  - **Banana Browser `v0.8.1`**: `3.13 MB` LTO-stripped Rust native host + OS-shared WebView2 + `adblock-rust` v0.14 (`Hard Gaming RAM Cap = Off` during Stages 1–3 so 100% of tabs remain fully awake and un-hibernated)
  - **Google Chrome**: Official Windows x64 release (`~135 MB` installer, isolated clean `--user-data-dir` profiles completely separated from any personal Chrome session)

---

## 1. Transparent Kernel Methodology (Zero Process-Tree Omissions)

1. **100% Full Parent-Child Process Tree Summation**:
   - Sampled every `350 ms` (**156 continuous samples** in [`benchmark_raw_samples.csv`](benchmark_raw_samples.csv)) via Win32 `CreateToolhelp32Snapshot` + `NtQueryInformationProcess(ProcessVmCounters)`.
   - **Banana Browser Tree**: Sums `banana-browser.exe` **plus 100% of its descendant `msedgewebview2.exe` processes** (Browser, GPU, Network, Audio/Storage Utilities, and all Blink/V8 Renderers).
   - **Google Chrome Tree**: Sums only the freshly spawned benchmark `chrome.exe` root PIDs and their descendant `chrome.exe` child processes.
2. **Three Simultaneous Kernel Memory Metrics**:
   - **Task Manager RAM (`PrivateWorkingSetSize`)**: Matches Windows 11 Task Manager's *Memory* column byte-for-byte.
   - **Total Working Set (`WorkingSetSize`)**: Total resident physical pages including shared OS DLLs.
   - **Private Commit (`PrivateUsage`)**: Committed private virtual memory—proving Stage 4 tab hibernation **truly terminates background renderers and frees `2.21 GB` of committed memory**, rather than merely paging memory out via `EmptyWorkingSet`.

---

## 2. Four-Stage Live Results Summary

| Live Benchmark Stage | Banana: Task Manager RAM (`Private WS`) | Chrome: Task Manager RAM (`Private WS`) | Physical RAM Saved (`Private WS`) | Banana: `Private Commit` | Chrome: `Private Commit` | OS Processes (`Banana` vs `Chrome`) |
| :--- | ---: | ---: | ---: | ---: | ---: | :---: |
| **Stage 1: Cold Start (`New Tab`)** | **`36.5 MB`** | `277.4 MB` | **`-86.8%`** *(`7.60x` lighter · Frees `241 MB`)* | **`160.9 MB`** | `413.7 MB` (`-61.1%`) | **`7`** vs `14` |
| **Stage 2: 5 Heavy Websites (`1 Profile · Cap Off`)** | **`1,069.4 MB`** | `1,512.2 MB` | **`-29.3%`** *(`1.41x` lighter · Frees `443 MB`)* | **`1,454.5 MB`** | `2,048.1 MB` (`-29.0%`) | **`32`** vs `56` |
| **Stage 3: 5 Isolated Profiles (`14 Active Tabs`)** | **`1,893.8 MB`** | `3,906.5 MB` | **`-51.5%`** *(`2.06x` lighter · Frees `2,013 MB`)* | **`2,699.2 MB`** | `5,619.4 MB` (`-52.0%`) | **`81`** vs `202` |
| **Stage 4: 13 BG Tabs Hibernated (`0-MB Sleep`)** | **`89.4 MB`** | `2,968.9 MB` | **`-97.0%`** *(`33.22x` lighter · Frees `2,880 MB`)* | **`484.6 MB`** | `3,783.6 MB` (`-87.2%`) | **`13`** vs `75` |

---

## 3. Video Evidence, Infographics & Raw Data

- **🇺🇸 English Narrated + Subtitled 1080p Video (`87.8s` · `6.72 MB`)**: [`banana_vs_chrome_benchmark_en.mp4`](banana_vs_chrome_benchmark_en.mp4)
- **🇻🇳 Vietnamese Narrated + Subtitled 1080p Video (`87.8s` · `6.74 MB`)**: [`banana_vs_chrome_benchmark_vi.mp4`](banana_vs_chrome_benchmark_vi.mp4)
- **🎥 Raw Uncut Silent One-Take Recording (`87.8s` · `4.56 MB`)**: [`banana_vs_chrome_live.mp4`](banana_vs_chrome_live.mp4)
- **📊 Retina Comparison Infographics**: [English Chart (`banana_vs_chrome_benchmark_chart_en.png`)](banana_vs_chrome_benchmark_chart_en.png) · [Vietnamese Chart (`banana_vs_chrome_facebook_chart.png`)](banana_vs_chrome_facebook_chart.png)
- **📈 Raw 156-Sample Kernel Telemetry CSV & JSON**: [`benchmark_raw_samples.csv`](benchmark_raw_samples.csv) · [`benchmark_summary.json`](benchmark_summary.json)
- **⚙️ 1-Click Reproducible Benchmark Harness**: [`../../scripts/run_live_benchmark.ps1`](../../scripts/run_live_benchmark.ps1)
