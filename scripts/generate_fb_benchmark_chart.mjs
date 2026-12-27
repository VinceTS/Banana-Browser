/**
 * Generates a high-resolution (1600x1880 @ 2x Retina crisp) Vietnamese Facebook Infographic
 * comparing Banana Browser v0.8.1 vs Google Chrome across all 4 live kernel benchmark stages.
 */
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '..');
const OUT_PNG = path.join(ROOT, 'docs', 'benchmarks', 'banana_vs_chrome_facebook_chart.png');
const OUT_PNG_EN = path.join(ROOT, 'docs', 'benchmarks', 'banana_vs_chrome_benchmark_chart_en.png');
const CHROME_PATH = 'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

const HTML = `<!DOCTYPE html>
<html lang="vi">
<head>
<meta charset="UTF-8">
<style>
  * { box-sizing: border-box; margin: 0; padding: 0; }
  body {
    width: 1200px;
    height: 1460px;
    font-family: 'Segoe UI', system-ui, -apple-system, sans-serif;
    background:
      radial-gradient(900px 480px at 15% 6%, rgba(245, 197, 24, 0.13), transparent 65%),
      radial-gradient(850px 500px at 88% 10%, rgba(16, 185, 129, 0.11), transparent 65%),
      radial-gradient(900px 560px at 80% 86%, rgba(239, 68, 68, 0.09), transparent 70%),
      #0A0D14;
    color: #F3F5F9;
    padding: 42px 46px 36px;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    overflow: hidden;
    -webkit-font-smoothing: antialiased;
  }

  .top-header {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .pill-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .eyebrow-pill {
    display: inline-flex;
    align-items: center;
    gap: 9px;
    padding: 7px 16px;
    border-radius: 999px;
    background: rgba(245, 197, 24, 0.12);
    border: 1px solid rgba(245, 197, 24, 0.38);
    color: #F5C518;
    font-size: 13px;
    font-weight: 700;
    letter-spacing: 0.6px;
    text-transform: uppercase;
  }

  .rec-dot {
    width: 9px;
    height: 9px;
    border-radius: 50%;
    background: #10B981;
    box-shadow: 0 0 10px #10B981;
  }

  .hw-tag {
    font-family: 'Cascadia Mono', Consolas, monospace;
    font-size: 12.5px;
    color: #9CA3AF;
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid rgba(255, 255, 255, 0.09);
    padding: 6px 14px;
    border-radius: 999px;
  }

  h1 {
    font-size: 40px;
    line-height: 1.16;
    font-weight: 800;
    letter-spacing: -0.6px;
    color: #FFFFFF;
  }
  h1 .gold { color: #F5C518; }
  h1 .vs {
    font-size: 26px;
    font-weight: 700;
    color: #6B7280;
    margin: 0 8px;
  }
  h1 .coral { color: #F87171; }

  .subtitle {
    font-size: 16px;
    color: #B4BCD0;
    line-height: 1.45;
  }
  .subtitle strong { color: #E5E7EB; }

  /* 3 Hero KPI Cards */
  .kpi-grid {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 18px;
    margin-top: 6px;
  }
  .kpi-card {
    background: linear-gradient(180deg, rgba(26, 31, 44, 0.94), rgba(18, 22, 32, 0.94));
    border: 1px solid rgba(255, 255, 255, 0.09);
    border-radius: 18px;
    padding: 20px 22px;
    position: relative;
    overflow: hidden;
  }
  .kpi-card.emerald { border-color: rgba(52, 211, 153, 0.38); }
  .kpi-card.gold { border-color: rgba(245, 197, 24, 0.38); }
  .kpi-card.blue { border-color: rgba(96, 165, 250, 0.35); }

  .kpi-label {
    font-size: 12.5px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.5px;
    color: #9CA3AF;
    margin-bottom: 6px;
  }
  .kpi-value {
    font-size: 38px;
    font-weight: 800;
    line-height: 1.08;
    letter-spacing: -0.8px;
    margin-bottom: 7px;
  }
  .kpi-card.emerald .kpi-value { color: #34D399; }
  .kpi-card.gold .kpi-value { color: #F5C518; }
  .kpi-card.blue .kpi-value { color: #60A5FA; }

  .kpi-desc {
    font-size: 13.5px;
    color: #CBD5E1;
    line-height: 1.38;
  }

  /* Main Chart Card */
  .chart-panel {
    background: rgba(18, 22, 32, 0.92);
    border: 1px solid rgba(255, 255, 255, 0.10);
    border-radius: 22px;
    padding: 24px 28px 26px;
    display: flex;
    flex-direction: column;
    gap: 20px;
  }

  .chart-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding-bottom: 14px;
    border-bottom: 1px solid rgba(255, 255, 255, 0.08);
  }
  .chart-title {
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: 19px;
    font-weight: 700;
    color: #F8FAFC;
  }
  .chart-title span {
    font-size: 13px;
    font-weight: 500;
    color: #94A3B8;
  }

  .legend {
    display: flex;
    align-items: center;
    gap: 22px;
    font-size: 13.5px;
    font-weight: 600;
    white-space: nowrap;
    flex-shrink: 0;
  }
  .leg-item { display: inline-flex; align-items: center; gap: 8px; white-space: nowrap; }
  .leg-swatch { width: 14px; height: 14px; border-radius: 4px; }
  .sw-banana { background: linear-gradient(90deg, #10B981, #F5C518); }
  .sw-chrome { background: linear-gradient(90deg, #EF4444, #F87171); }

  .stages-list {
    display: flex;
    flex-direction: column;
    gap: 20px;
  }

  .stage-block {
    background: rgba(12, 15, 23, 0.72);
    border: 1px solid rgba(255, 255, 255, 0.06);
    border-radius: 16px;
    padding: 16px 20px;
    display: flex;
    flex-direction: column;
    gap: 11px;
  }

  .stage-hdr {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
  }
  .stage-title-group {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .stage-name {
    font-size: 16.5px;
    font-weight: 700;
    color: #F1F5F9;
  }
  .stage-sub {
    font-size: 12.8px;
    font-weight: 500;
    color: #94A3B8;
  }
  .save-badge {
    padding: 6px 15px;
    border-radius: 999px;
    font-size: 13px;
    font-weight: 800;
    background: rgba(16, 185, 129, 0.16);
    border: 1px solid rgba(52, 211, 153, 0.42);
    color: #34D399;
    letter-spacing: 0.2px;
    white-space: nowrap;
    flex-shrink: 0;
  }
  .save-badge.mega {
    background: rgba(245, 197, 24, 0.17);
    border-color: rgba(245, 197, 24, 0.55);
    color: #FDE047;
  }

  .bars-stack {
    display: flex;
    flex-direction: column;
    gap: 9px;
  }

  .bar-row {
    display: grid;
    grid-template-columns: 152px 1fr;
    align-items: center;
    gap: 14px;
  }

  .b-label {
    font-size: 13.5px;
    font-weight: 700;
    display: flex;
    align-items: center;
    gap: 8px;
    white-space: nowrap;
  }
  .b-dot { width: 9px; height: 9px; border-radius: 50%; flex-shrink: 0; }
  .b-dot.banana { background: #F5C518; box-shadow: 0 0 8px rgba(245, 197, 24, 0.6); }
  .b-dot.chrome { background: #F87171; box-shadow: 0 0 8px rgba(248, 113, 113, 0.5); }
  .b-label.banana { color: #F5C518; }
  .b-label.chrome { color: #F87171; }

  .track {
    width: 100%;
    height: 32px;
    background: rgba(255, 255, 255, 0.035);
    border-radius: 9px;
    display: flex;
    align-items: center;
    position: relative;
    padding-right: 12px;
  }

  .fill {
    height: 100%;
    border-radius: 9px;
    display: flex;
    align-items: center;
    justify-content: flex-end;
    padding-right: 10px;
    min-width: 10px;
  }
  .fill.banana {
    background: linear-gradient(90deg, #10B981 0%, #34D399 55%, #F5C518 100%);
    box-shadow: 0 0 18px rgba(52, 211, 153, 0.22);
  }
  .fill.chrome {
    background: linear-gradient(90deg, #DC2626 0%, #EF4444 65%, #F87171 100%);
  }

  .val-outside {
    margin-left: 12px;
    font-family: 'Cascadia Mono', Consolas, monospace;
    font-size: 14px;
    font-weight: 700;
    color: #F8FAFC;
    white-space: nowrap;
  }
  .val-outside .meta {
    font-weight: 500;
    font-size: 12.2px;
    color: #94A3B8;
    margin-left: 6px;
  }

  /* Methodology & Footer Strip */
  .footer-box {
    display: flex;
    align-items: center;
    justify-content: space-between;
    background: rgba(20, 24, 35, 0.9);
    border: 1px solid rgba(255, 255, 255, 0.09);
    border-radius: 16px;
    padding: 16px 22px;
    gap: 20px;
  }

  .proof-points {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 12.8px;
    color: #B4BCD0;
    line-height: 1.4;
  }
  .proof-points strong { color: #34D399; }

  .brand-cta {
    text-align: right;
    display: flex;
    flex-direction: column;
    gap: 4px;
    flex-shrink: 0;
  }
  .cta-url {
    font-family: 'Cascadia Mono', Consolas, monospace;
    font-size: 14px;
    font-weight: 700;
    color: #F5C518;
  }
  .cta-sub {
    font-size: 12.5px;
    color: #9CA3AF;
  }
</style>
</head>
<body>
  <div class="top-header">
    <div class="pill-row">
      <div class="eyebrow-pill">
        <span class="rec-dot"></span>
        <span>Thực nghiệm One-Take Windows 11 Kernel · 156 Mẫu Đo Thực Tế</span>
      </div>
      <div class="hw-tag">Intel Core i5-11400 · 16 GB RAM · Win11 Pro x64</div>
    </div>

    <h1>
      <span class="gold">BANANA BROWSER v0.8.1</span>
      <span class="vs">vs</span>
      <span class="coral">GOOGLE CHROME</span>
    </h1>
    <div class="subtitle">
      Đo trực tiếp từ nhân Windows (<strong>NtQueryInformationProcess</strong>), cộng đủ <strong>100% cây tiến trình con</strong> (<code>banana-browser.exe + msedgewebview2.exe</code> đối chiếu với toàn bộ cây <code>chrome.exe</code> sạch).
    </div>
  </div>

  <div class="kpi-grid">
    <div class="kpi-card emerald">
      <div class="kpi-label">Ngủ Đông 13 Tab Nền (0-MB)</div>
      <div class="kpi-value">-97.0% RAM</div>
      <div class="kpi-desc">Chỉ <strong>89.4 MB</strong> vs <strong>2,968.9 MB</strong> của Chrome (nhẹ hơn <strong>33.2 lần</strong>, giữ nguyên 5 phiên đăng nhập).</div>
    </div>
    <div class="kpi-card gold">
      <div class="kpi-label">5 Hồ Sơ Cô Lập · 14 Tab Thức</div>
      <div class="kpi-value">Dư >2.0 GB</div>
      <div class="kpi-desc">Gom 5 tài khoản độc lập Cookie trong <strong>1 cửa sổ</strong> (<strong>1.89 GB</strong> vs <strong>3.91 GB</strong> trên 5 cửa sổ Chrome).</div>
    </div>
    <div class="kpi-card blue">
      <div class="kpi-label">Bộ Cài & Mã Nguồn Mở MIT</div>
      <div class="kpi-value">3.13 MB</div>
      <div class="kpi-desc">Nhân <strong>Rust Zero-GC</strong> tích hợp sẵn <code>adblock-rust</code>, Secure DNS 1.1.1.1 & Proxy riêng từng Hồ sơ.</div>
    </div>
  </div>

  <div class="chart-panel">
    <div class="chart-top">
      <div class="chart-title">
        <div>Biểu Đồ RAM Vật Lý Thực Tế (Task Manager Private Working Set)</div>
        <span>Đơn vị: Megabytes (MB) — Thanh càng ngắn càng nhẹ máy và ít ngốn tài nguyên</span>
      </div>
      <div class="legend">
        <div class="leg-item"><span class="leg-swatch sw-banana"></span><span>Banana Browser v0.8.1</span></div>
        <div class="leg-item"><span class="leg-swatch sw-chrome"></span><span>Google Chrome</span></div>
      </div>
    </div>

    <div class="stages-list">
      <!-- STAGE 1 -->
      <div class="stage-block">
        <div class="stage-hdr">
          <div class="stage-title-group">
            <span class="stage-name">1. Khởi động lạnh (Cold Start — New Tab)</span>
            <span class="stage-sub">Mở mới hoàn toàn trên Profile sạch, không tiện ích chạy ngầm</span>
          </div>
          <span class="save-badge">-86.8% RAM · Nhẹ hơn 7.6 lần</span>
        </div>
        <div class="bars-stack">
          <div class="bar-row">
            <div class="b-label banana"><span class="b-dot banana"></span>Banana Browser</div>
            <div class="track">
              <div class="fill banana" style="width: 1.4%;"></div>
              <div class="val-outside">36.5 MB <span class="meta">(7 tiến trình · Commit 160.9 MB)</span></div>
            </div>
          </div>
          <div class="bar-row">
            <div class="b-label chrome"><span class="b-dot chrome"></span>Google Chrome</div>
            <div class="track">
              <div class="fill chrome" style="width: 7.1%;"></div>
              <div class="val-outside">277.4 MB <span class="meta">(14 tiến trình · Commit 413.7 MB)</span></div>
            </div>
          </div>
        </div>
      </div>

      <!-- STAGE 2 -->
      <div class="stage-block">
        <div class="stage-hdr">
          <div class="stage-title-group">
            <span class="stage-name">2. Mở 5 Website nặng trên 1 Hồ sơ (100% Tab thức)</span>
            <span class="stage-sub">Cùng mở VnExpress, Wikipedia, GitHub, Hacker News &amp; StackOverflow</span>
          </div>
          <span class="save-badge">-29.3% RAM · Tiết kiệm 443 MB</span>
        </div>
        <div class="bars-stack">
          <div class="bar-row">
            <div class="b-label banana"><span class="b-dot banana"></span>Banana Browser</div>
            <div class="track">
              <div class="fill banana" style="width: 27.4%;"></div>
              <div class="val-outside">1,069.4 MB <span class="meta">(32 tiến trình · Chặn sạch iframe quảng cáo ở tầng COM)</span></div>
            </div>
          </div>
          <div class="bar-row">
            <div class="b-label chrome"><span class="b-dot chrome"></span>Google Chrome</div>
            <div class="track">
              <div class="fill chrome" style="width: 38.7%;"></div>
              <div class="val-outside">1,512.2 MB <span class="meta">(56 tiến trình · Phình tiến trình do banner quảng cáo)</span></div>
            </div>
          </div>
        </div>
      </div>

      <!-- STAGE 3 -->
      <div class="stage-block">
        <div class="stage-hdr">
          <div class="stage-title-group">
            <span class="stage-name">3. Đa tài khoản: 5 Hồ sơ độc lập Cookie × 14 Tab thức 100%</span>
            <span class="stage-sub">Tắt giới hạn RAM (Hard RAM Cap = Off) để giữ toàn bộ 14 tab hoạt động công bằng</span>
          </div>
          <span class="save-badge">-51.5% RAM · Tiết kiệm 2,013 MB</span>
        </div>
        <div class="bars-stack">
          <div class="bar-row">
            <div class="b-label banana"><span class="b-dot banana"></span>Banana Browser</div>
            <div class="track">
              <div class="fill banana" style="width: 48.5%;"></div>
              <div class="val-outside">1,893.8 MB <span class="meta">(81 tiến trình · Gom trong 1 cửa sổ duy nhất)</span></div>
            </div>
          </div>
          <div class="bar-row">
            <div class="b-label chrome"><span class="b-dot chrome"></span>Google Chrome</div>
            <div class="track" style="padding-right:0;">
              <div class="fill chrome" style="width: 100%; padding-right: 16px;">
                <div class="val-outside" style="margin-left:0; text-shadow:0 1px 4px rgba(0,0,0,0.65);">3,906.5 MB <span class="meta" style="color:#FFE4E6;">(202 tiến trình · 5 cửa sổ rời)</span></div>
              </div>
            </div>
          </div>
        </div>
      </div>

      <!-- STAGE 4 -->
      <div class="stage-block">
        <div class="stage-hdr">
          <div class="stage-title-group">
            <span class="stage-name">4. Bật Ngủ đông 13 Tab nền về 0-MB (Sleep BG Tabs + Trim)</span>
            <span class="stage-sub">Giữ sống tab đang đọc + bảo toàn nguyên vẹn cả 14 tab và 5 phiên đăng nhập</span>
          </div>
          <span class="save-badge mega">-97.0% RAM · Nhẹ hơn 33.2 lần</span>
        </div>
        <div class="bars-stack">
          <div class="bar-row">
            <div class="b-label banana"><span class="b-dot banana"></span>Banana Browser</div>
            <div class="track">
              <div class="fill banana" style="width: 2.3%;"></div>
              <div class="val-outside">89.4 MB <span class="meta">(13 tiến trình · Giải phóng thật 2.21 GB Private Commit!)</span></div>
            </div>
          </div>
          <div class="bar-row">
            <div class="b-label chrome"><span class="b-dot chrome"></span>Google Chrome</div>
            <div class="track">
              <div class="fill chrome" style="width: 76.0%;"></div>
              <div class="val-outside">2,968.9 MB <span class="meta">(75 tiến trình · Commit 3,783.6 MB)</span></div>
            </div>
          </div>
        </div>
      </div>
    </div>
  </div>

  <div class="footer-box">
    <div class="proof-points">
      <div><strong>✔ Cam kết minh bạch kỹ thuật:</strong> Đã cộng 100% tiến trình con WebView2 · Có kèm Video One-Take 1080p không cắt ghép & file CSV log gốc.</div>
      <div><strong>✔ Hỗ trợ đa nền tảng:</strong> Windows 10/11 (x64) & macOS Universal (Apple Silicon M1–M4 & Intel) · 100% Open-Source (MIT License).</div>
    </div>
    <div class="brand-cta">
      <div class="cta-url">duongbirken.deta.vn/banana-browser</div>
      <div class="cta-sub">github.com/duongbirken2510/Banana-Browser</div>
    </div>
  </div>
</body>
</html>`;

async function run() {
  const tmpProfile = path.join(ROOT, 'scripts', '.tmp_fb_chart_profile');
  fs.mkdirSync(tmpProfile, { recursive: true });
  const port = 9467;
  const proc = spawn(
    CHROME_PATH,
    [
      '--headless=new',
      `--remote-debugging-port=${port}`,
      `--user-data-dir=${tmpProfile}`,
      '--no-first-run',
      '--hide-scrollbars',
      'about:blank',
    ],
    { stdio: 'ignore' }
  );

  try {
    let wsUrl = null;
    for (let i = 0; i < 40; i++) {
      await sleep(200);
      try {
        const res = await fetch(`http://127.0.0.1:${port}/json/list`);
        const list = await res.json();
        const page = list.find((x) => x.type === 'page');
        if (page?.webSocketDebuggerUrl) {
          wsUrl = page.webSocketDebuggerUrl;
          break;
        }
      } catch {}
    }
    if (!wsUrl) throw new Error('CDP connection timed out');

    const ws = new WebSocket(wsUrl);
    await new Promise((res, rej) => {
      ws.onopen = res;
      ws.onerror = rej;
    });

    let msgId = 0;
    const pending = new Map();
    ws.onmessage = (ev) => {
      const m = JSON.parse(ev.data);
      if (m.id && pending.has(m.id)) {
        const p = pending.get(m.id);
        pending.delete(m.id);
        if (m.error) p.rej(new Error(m.error.message));
        else p.res(m.result);
      }
    };
    const send = (method, params = {}) =>
      new Promise((res, rej) => {
        const id = ++msgId;
        pending.set(id, { res, rej });
        ws.send(JSON.stringify({ id, method, params }));
      });

    // 1200x1460 @ 2x Retina -> 2400x2920 crisp PNG!
    await send('Emulation.setDeviceMetricsOverride', {
      width: 1200,
      height: 1460,
      deviceScaleFactor: 2,
      mobile: false,
    });
    const { frameTree } = await send('Page.getFrameTree');
    await send('Page.setDocumentContent', {
      frameId: frameTree.frame.id,
      html: HTML,
    });
    await sleep(350);
    const { data } = await send('Page.captureScreenshot', { format: 'png' });
    fs.writeFileSync(OUT_PNG, Buffer.from(data, 'base64'));
    console.log('Saved VI Retina infographic:', OUT_PNG);

    const HTML_EN = HTML
      .replace('lang="vi"', 'lang="en"')
      .replace('Thực nghiệm One-Take Windows 11 Kernel · 156 Mẫu Đo Thực Tế', 'Uncut One-Take Windows 11 Kernel Benchmark · 156 Live Samples')
      .replace(
        'Đo trực tiếp từ nhân Windows (<strong>NtQueryInformationProcess</strong>), cộng đủ <strong>100% cây tiến trình con</strong> (<code>banana-browser.exe + msedgewebview2.exe</code> đối chiếu với toàn bộ cây <code>chrome.exe</code> sạch).',
        'Sampled every 350ms directly from the Windows Kernel (<strong>NtQueryInformationProcess</strong>) across <strong>100% full parent-child process trees</strong> (<code>banana-browser.exe + msedgewebview2.exe</code> vs clean <code>chrome.exe</code> trees).'
      )
      .replace('Ngủ Đông 13 Tab Nền (0-MB)', '13 BG Tabs Hibernated (0-MB)')
      .replace(
        'Chỉ <strong>89.4 MB</strong> vs <strong>2,968.9 MB</strong> của Chrome (nhẹ hơn <strong>33.2 lần</strong>, giữ nguyên 5 phiên đăng nhập).',
        "Just <strong>89.4 MB</strong> vs Chrome's <strong>2,968.9 MB</strong> (<strong>33.2x lighter</strong> while preserving all 14 tabs &amp; 5 logins)."
      )
      .replace('5 Hồ Sơ Cô Lập · 14 Tab Thức', '5 Isolated Profiles · 14 Live Tabs')
      .replace('Dư >2.0 GB', '>2.0 GB Saved')
      .replace(
        'Gom 5 tài khoản độc lập Cookie trong <strong>1 cửa sổ</strong> (<strong>1.89 GB</strong> vs <strong>3.91 GB</strong> trên 5 cửa sổ Chrome).',
        'Isolates 5 separate cookie jars inside <strong>1 single window</strong> (<strong>1.89 GB</strong> vs <strong>3.91 GB</strong> across 5 Chrome windows).'
      )
      .replace('Bộ Cài & Mã Nguồn Mở MIT', 'Native Binary & MIT Open-Source')
      .replace(
        'Nhân <strong>Rust Zero-GC</strong> tích hợp sẵn <code>adblock-rust</code>, Secure DNS 1.1.1.1 & Proxy riêng từng Hồ sơ.',
        '<strong>Zero-GC Rust</strong> host with built-in <code>adblock-rust</code>, 1-Click DoH/ECH Secure DNS &amp; per-profile SOCKS5/HTTP Proxy.'
      )
      .replace('Biểu Đồ RAM Vật Lý Thực Tế (Task Manager Private Working Set)', 'Real-World Physical RAM (Windows 11 Task Manager Private Working Set)')
      .replace('Đơn vị: Megabytes (MB) — Thanh càng ngắn càng nhẹ máy và ít ngốn tài nguyên', 'Unit: Megabytes (MB) — Shorter bars mean lower physical memory consumption')
      .replace('1. Khởi động lạnh (Cold Start — New Tab)', '1. Cold Start (New Tab Baseline)')
      .replace('Mở mới hoàn toàn trên Profile sạch, không tiện ích chạy ngầm', 'Fresh clean profile launch with zero background extensions')
      .replace('-86.8% RAM · Nhẹ hơn 7.6 lần', '-86.8% RAM · 7.6x Lighter')
      .replace('(7 tiến trình · Commit 160.9 MB)', '(7 processes · 160.9 MB Commit)')
      .replace('(14 tiến trình · Commit 413.7 MB)', '(14 processes · 413.7 MB Commit)')
      .replace('2. Mở 5 Website nặng trên 1 Hồ sơ (100% Tab thức)', '2. Five Heavy Real Websites in 1 Profile (100% Active Tabs)')
      .replace('Cùng mở VnExpress, Wikipedia, GitHub, Hacker News &amp; StackOverflow', 'Identical tabs: VnExpress, Wikipedia, GitHub, Hacker News &amp; StackOverflow (Hard RAM Cap = Off)')
      .replace('-29.3% RAM · Tiết kiệm 443 MB', '-29.3% RAM · Saves 443 MB')
      .replace('(32 tiến trình · Chặn sạch iframe quảng cáo ở tầng COM)', '(32 processes · Native adblock-rust drops ad iframes at COM boundary)')
      .replace('(56 tiến trình · Phình tiến trình do banner quảng cáo)', '(56 processes · Cross-origin ad iframes multiply Site Isolation renderers)')
      .replace('3. Đa tài khoản: 5 Hồ sơ độc lập Cookie × 14 Tab thức 100%', '3. Multi-Account Stress Test: 5 Isolated Cookie Profiles × 14 Live Tabs')
      .replace('Tắt giới hạn RAM (Hard RAM Cap = Off) để giữ toàn bộ 14 tab hoạt động công bằng', 'Hard Gaming RAM Cap disabled (Off) so all 14 tabs across 5 isolated accounts remain 100% awake')
      .replace('-51.5% RAM · Tiết kiệm 2,013 MB', '-51.5% RAM · Saves 2,013 MB')
      .replace('(81 tiến trình · Gom trong 1 cửa sổ duy nhất)', '(81 processes · All 5 isolated profiles inside 1 single window)')
      .replace('(202 tiến trình · 5 cửa sổ rời)', '(202 processes · 5 separate windows)')
      .replace('4. Bật Ngủ đông 13 Tab nền về 0-MB (Sleep BG Tabs + Trim)', '4. 1-Click 0-MB Background Tab Hibernation (Sleep BG Tabs + Trim)')
      .replace('Giữ sống tab đang đọc + bảo toàn nguyên vẹn cả 14 tab và 5 phiên đăng nhập', 'Tears down 13 background renderers to 0 MB while keeping active tab &amp; all 5 isolated logins intact')
      .replace('-97.0% RAM · Nhẹ hơn 33.2 lần', '-97.0% RAM · 33.2x Lighter')
      .replace('(13 tiến trình · Giải phóng thật 2.21 GB Private Commit!)', '(13 processes · Truly frees 2.21 GB of Private Commit!)')
      .replace('(75 tiến trình · Commit 3,783.6 MB)', '(75 processes · 3,783.6 MB Commit)')
      .replace(
        '<strong>✔ Cam kết minh bạch kỹ thuật:</strong> Đã cộng 100% tiến trình con WebView2 · Có kèm Video One-Take 1080p không cắt ghép & file CSV log gốc.',
        '<strong>✔ Reproducible &amp; Transparent:</strong> Sums 100% of WebView2 child processes · Includes uncut 1080p live recording, raw CSV &amp; PowerShell script.'
      )
      .replace(
        '<strong>✔ Hỗ trợ đa nền tảng:</strong> Windows 10/11 (x64) & macOS Universal (Apple Silicon M1–M4 & Intel) · 100% Open-Source (MIT License).',
        '<strong>✔ Cross-Platform Native:</strong> Windows 10/11 (x64 .EXE) &amp; macOS Universal (Apple Silicon M1–M4 &amp; Intel .DMG) · 100% MIT Open-Source.'
      );

    await send('Page.setDocumentContent', {
      frameId: frameTree.frame.id,
      html: HTML_EN,
    });
    await sleep(350);
    const { data: dataEn } = await send('Page.captureScreenshot', { format: 'png' });
    fs.writeFileSync(OUT_PNG_EN, Buffer.from(dataEn, 'base64'));
    console.log('Saved EN Retina infographic:', OUT_PNG_EN);
    ws.close();
  } finally {
    try { proc.kill(); } catch {}
    await sleep(400);
    try { fs.rmSync(tmpProfile, { recursive: true, force: true }); } catch {}
  }
}

run();
