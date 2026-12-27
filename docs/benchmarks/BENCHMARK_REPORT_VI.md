# Báo Cáo Thực Nghiệm Hiệu Năng: Banana Browser v0.8.1 vs Google Chrome

- **Thời điểm ghi hình thực tế**: `2026-12-27 12:25 – 12:27 (GMT+7)` (Video One-Take `1m28s` không cắt ghép, `1920x1080 @ 30fps`)
- **Cấu hình phần cứng thực nghiệm**:
  - **CPU**: `11th Gen Intel(R) Core(TM) i5-11400 @ 2.60GHz`
  - **RAM**: `16.0 GB` (`15.8 GB usable`)
  - **Hệ điều hành**: `Microsoft Windows 11 Pro (x64)`
- **Phiên bản đối chiếu**:
  - **Banana Browser**: `v0.8.1` (`target/release/banana-browser.exe` — **`3.13 MB`**, Rust + OS Shared WebView2 + `adblock-rust` v0.14, tắt `Hard Gaming RAM Cap = Off` trong Chặng 1–3 để 100% tab chạy thật không bị ngủ đông sớm)
  - **Google Chrome**: Bản chính thức Windows x64 (`chrome.exe` — **`~135 MB` installer**, chạy trên 5 thư mục `--user-data-dir` sạch hoàn toàn, tách biệt 100% khỏi Chrome cá nhân trên máy)

---

## 1. Phương pháp đo minh bạch (Chuẩn Kernel & Không thể bắt bẻ)

1. **Đo toàn bộ Cây Tiến Trình Cha–Con (`Full Process Tree`)**:
   - Sử dụng trực tiếp Win32 `CreateToolhelp32Snapshot` kết hợp syscall `NtQueryInformationProcess(ProcessVmCounters)` lấy mẫu mỗi `350 ms` (tổng cộng **156 mẫu đo liên tục** lưu tại [`benchmark_raw_samples.csv`](benchmark_raw_samples.csv)).
   - **Phía Banana Browser**: Cộng **100% tiến trình gốc `banana-browser.exe` VÀ toàn bộ tiến trình con cháu `msedgewebview2.exe`** (Browser, GPU, Network, Utility, Renderers) thuộc cây PID của Banana Browser.
   - **Phía Google Chrome**: Chỉ cộng cây tiến trình con xuất phát từ các PID gốc Chrome mới mở cho bài benchmark (loại trừ hoàn toàn phiên Chrome cá nhân đang chạy sẵn trên máy).
2. **Đo đồng thời cả 3 chỉ số bộ nhớ của Windows Kernel**:
   - **Task Manager RAM (`PrivateWorkingSetSize`)**: Khớp từng MB với cột *Memory* trong Windows 11 Task Manager.
   - **Total Working Set (`WorkingSetSize`)**: Tổng bộ nhớ vật lý gồm cả các trang DLL dùng chung.
   - **Private Commit (`PrivateUsage`)**: Lượng bộ nhớ ảo đã cấp phát riêng — chứng minh việc giảm RAM là **hủy tiến trình và giải phóng bộ nhớ thực sự**, không phải thủ thuật đẩy tạm sang Pagefile.

---

## 2. Bảng Tổng Hợp Số Liệu Thực Tế Qua 4 Chặng

| Chặng đo thực tế | Banana: Task Manager RAM (`Private WS`) | Chrome: Task Manager RAM (`Private WS`) | RAM Vật Lý Tiết Kiệm (`Private WS`) | Banana: `Private Commit` | Chrome: `Private Commit` | Số tiến trình (`Banana` vs `Chrome`) |
| :--- | ---: | ---: | ---: | ---: | ---: | :---: |
| **Chặng 1: Khởi động lạnh (`New Tab`)** | **`36.5 MB`** | `277.4 MB` | **`-86.8%`** *(Nhẹ hơn `7.60x` · Dư `241 MB`)* | **`160.9 MB`** | `413.7 MB` (`-61.1%`) | **`7`** vs `14` |
| **Chặng 2: Mở 5 Website thật (`1 Profile · Cap Off`)** | **`1,069.4 MB`** | `1,512.2 MB` | **`-29.3%`** *(Nhẹ hơn `1.41x` · Dư `443 MB`)* | **`1,454.5 MB`** | `2,048.1 MB` (`-29.0%`) | **`32`** vs `56` |
| **Chặng 3: Đa tài khoản (`5 Profiles · 14 Active Tabs`)** | **`1,893.8 MB`** | `3,906.5 MB` | **`-51.5%`** *(Nhẹ hơn `2.06x` · Dư `2,013 MB`)* | **`2,699.2 MB`** | `5,619.4 MB` (`-52.0%`) | **`81`** vs `202` |
| **Chặng 4: Ngủ đông 13 Tab nền (`0-MB Hibernation`)** | **`89.4 MB`** | `2,968.9 MB` | **`-97.0%`** *(Nhẹ hơn `33.22x` · Dư `2,880 MB`)* | **`484.6 MB`** | `3,783.6 MB` (`-87.2%`) | **`13`** vs `75` |

### Giải mã nguyên nhân chênh lệch ở từng chặng

1. **Chặng 1 — Khởi động lạnh (`36.5 MB` vs `277.4 MB` · `-86.8%`)**:
   - Giao diện vỏ và trang `New Tab` của Banana Browser chạy trên nhân Rust Zero-GC (`3.13 MB`) không gắn renderer phụ hay dịch vụ đồng bộ/telemetry ngầm (`7` tiến trình so với `14` tiến trình của Chrome).
2. **Chặng 2 — Cùng mở 5 Website nặng với 100% Tab thức (`1,069.4 MB` vs `1,512.2 MB` · `-29.3%`)**:
   - Danh sách 5 trang mở giống hệt nhau: `vnexpress.net`, `en.wikipedia.org/wiki/Rust_(programming_language)`, `github.com/duongbirken2510/Banana-Browser`, `news.ycombinator.com`, `stackoverflow.com/questions`.
   - Dù tắt hoàn toàn chế độ ngủ đông (`Hard Gaming RAM Cap = Off`) để cả 2 bên giữ 100% renderer thức, trên Chrome các banner quảng cáo khổng lồ (như banner *Heineken Countdown* trên VnExpress) sinh thêm hàng chục tiến trình Site Isolation (`56` tiến trình vs `32` tiến trình của Banana nhờ `adblock-rust` chặn ngay từ tầng COM), giúp Banana tiết kiệm ngay **`443 MB` RAM (`-29.3%`)**.
3. **Chặng 3 — Mở 5 Hồ sơ Tài khoản Cô lập Cookie × 14 Tab Thức 100% (`1,893.8 MB` vs `3,906.5 MB` · `-51.5%`)**:
   - Để tách biệt 5 tài khoản độc lập cookie, Chrome bắt buộc mở **5 cửa sổ trình duyệt riêng biệt** (nhân bản toàn bộ khung UI/Browser/Network/Utility lên `202` tiến trình, ngốn **`3.91 GB` RAM** và **`5.62 GB` Commit**).
   - Banana Browser cô lập cả 5 Hồ sơ (`Personal`, `Shop 1`, `Shop 2`, `Work`, `Private`) bằng `WebContext` riêng ngay trong **1 cửa sổ duy nhất**, chỉ tốn **`1.89 GB` RAM** khi cả 14 tab đều đang mở sống 100% — tiết kiệm hơn **`2.01 GB` RAM vật lý** và gần **`3 GB` Private Commit**.
4. **Chặng 4 — Bật `Sleep BG Tabs` + `Trim WorkingSet` (`89.4 MB` vs `2,968.9 MB` · `-97.0%`)**:
   - Chỉ với 1 cú nhấp chuột, Banana Browser **đóng thật sự 68 tiến trình renderer nền** (`81 -> 13` tiến trình), giải phóng thực **`2.21 GB` Private Commit** (`2,699.2 MB -> 484.6 MB`) và hạ **Task Manager RAM xuống chỉ còn `89.4 MB`**, trong khi cả 14 tab và 5 phiên đăng nhập vẫn hiển thị nguyên vẹn trên thanh tab với nhãn `0MB`.
   - Ở phía đối diện, ngay cả sau khi các tiến trình khởi tạo phụ của Chrome tự thu dọn (`202 -> 75` tiến trình), 5 cửa sổ Chrome vẫn giữ **`2,968.9 MB` (`~2.97 GB`) RAM** — nặng gấp **`33.2 lần`** Banana Browser.

---

## 3. Bộ Minh Chứng Gốc (3 Phiên Bản Video 1080p, Ảnh Chụp & Dữ Liệu Thô)

- **🇻🇳 Video thuyết minh + phụ đề Tiếng Việt (`1080p` · `87.8s` · `6.74 MB` H.264 + AAC)**: [`banana_vs_chrome_benchmark_vi.mp4`](banana_vs_chrome_benchmark_vi.mp4)
- **🇺🇸 Video thuyết minh + phụ đề Tiếng Anh (`1080p` · `87.8s` · `6.72 MB` H.264 + AAC)**: [`banana_vs_chrome_benchmark_en.mp4`](banana_vs_chrome_benchmark_en.mp4)
- **🎥 Video Raw One-Take gốc chưa lồng tiếng (`1080p` · `87.8s` · `4.56 MB`)**: [`banana_vs_chrome_live.mp4`](banana_vs_chrome_live.mp4)
- **Dữ liệu Kernel thô (156 mẫu đo × 350ms)**: [`benchmark_raw_samples.csv`](benchmark_raw_samples.csv)
- **Tệp tổng hợp JSON**: [`benchmark_summary.json`](benchmark_summary.json)
- **Script tự động tái lập bài đo & xuất lồng tiếng**: [`../../scripts/run_live_benchmark.ps1`](../../scripts/run_live_benchmark.ps1) · [`../../scripts/build_benchmark_narrated_videos.py`](../../scripts/build_benchmark_narrated_videos.py)

### Ảnh chụp màn hình thực tế từng chặng (`1920x1080` Uncropped)

1. **Chặng 1 — Khởi động lạnh (`36.5 MB` vs `277.4 MB` · `-86.8%`)**:
   ![Stage 1 Cold Start](stage1_cold_start.png)

2. **Chặng 2 — Mở 5 Website thực tế (`1,069.4 MB` vs `1,512.2 MB` · `-29.3%`)**:
   ![Stage 2 5 Real Websites](stage2_5_websites.png)

3. **Chặng 3 — 5 Hồ sơ tài khoản cô lập · 14 Tabs thức 100% (`1,893.8 MB` vs `3,906.5 MB` · `-51.5%`)**:
   ![Stage 3 5 Isolated Profiles](stage3_5_profiles_14_tabs.png)

4. **Chặng 4 — Ngủ đông 13 Tab nền `0-MB` (`89.4 MB` vs `2,968.9 MB` · `-97.0%`)**:
   ![Stage 4 0-MB Tab Hibernation](stage4_tab_hibernation.png)
