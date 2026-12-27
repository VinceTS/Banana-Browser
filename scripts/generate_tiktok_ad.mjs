/**
 * Banana Browser v0.8.1 — Bilingual (Vietnamese & 100% English) Viral Motion-Graphics Explainer Video Studio
 * Produces all 4 studio-grade 30fps H.264 + 192kbps AAC MP4 videos:
 *  - Vietnamese (VI):
 *      1) docs/media/banana_tiktok_ad_9x16_vi.mp4 (+ syncs docs/media/banana_tiktok_ad_9x16.mp4) — 1080x1920 Vertical
 *      2) docs/media/banana_tiktok_ad_16x9_vi.mp4 (+ syncs docs/media/banana_tiktok_ad_16x9.mp4) — 1920x1080 Widescreen
 *  - 100% English (EN):
 *      3) docs/media/banana_tiktok_ad_9x16_en.mp4 — 1080x1920 Vertical (TikTok Global / Shorts / Reels)
 *      4) docs/media/banana_tiktok_ad_16x9_en.mp4 — 1920x1080 Widescreen (GitHub / Product Page / YouTube)
 *
 * Showcases v0.8.1 Chrome Right-Popover UI (368px), 24 Isolated Profiles + HTTP/SOCKS5 Proxy,
 * 1-Click Secure DNS (Cloudflare 1.1.1.1 + TLS 1.3 ECH), 4-Thread Media Grabber, and Clean New Tab.
 */
import { spawn, execSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '..');
const MEDIA_DIR = path.join(ROOT, 'docs', 'media');
const TMP_DIR = path.join(ROOT, 'scripts', '.tmp_tiktok');
const TTS_DIR = path.join(TMP_DIR, 'tts');

const CHROME_PATH = [
  'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe',
  'C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe',
  'C:\\Program Files\\Microsoft\\Edge\\Application\\msedge.exe',
].find((p) => fs.existsSync(p));

if (!CHROME_PATH) {
  throw new Error('No Chrome/Edge binary found for CDP rendering.');
}

fs.mkdirSync(MEDIA_DIR, { recursive: true });
fs.mkdirSync(TMP_DIR, { recursive: true });

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

class CDPClient {
  constructor(wsUrl) {
    this.wsUrl = wsUrl;
    this.id = 0;
    this.pending = new Map();
  }
  async connect() {
    this.ws = new WebSocket(this.wsUrl);
    await new Promise((resolve, reject) => {
      this.ws.onopen = resolve;
      this.ws.onerror = reject;
    });
    this.ws.onmessage = (ev) => {
      const msg = JSON.parse(ev.data);
      if (msg.id && this.pending.has(msg.id)) {
        const { resolve, reject } = this.pending.get(msg.id);
        this.pending.delete(msg.id);
        if (msg.error) reject(new Error(msg.error.message));
        else resolve(msg.result);
      }
    };
  }
  send(method, params = {}) {
    const id = ++this.id;
    return new Promise((resolve, reject) => {
      this.pending.set(id, { resolve, reject });
      this.ws.send(JSON.stringify({ id, method, params }));
    });
  }
  async setViewport(width, height, deviceScaleFactor = 1) {
    await this.send('Emulation.setDeviceMetricsOverride', {
      width,
      height,
      deviceScaleFactor,
      mobile: false,
    });
  }
  async setHtml(html) {
    const { frameTree } = await this.send('Page.getFrameTree');
    await this.send('Page.setDocumentContent', {
      frameId: frameTree.frame.id,
      html,
    });
    await sleep(140);
  }
  async eval(expression) {
    const res = await this.send('Runtime.evaluate', {
      expression,
      returnByValue: true,
      awaitPromise: true,
    });
    return res?.result?.value;
  }
  async capturePngBase64() {
    const { data } = await this.send('Page.captureScreenshot', { format: 'png' });
    return `data:image/png;base64,${data}`;
  }
  async captureJpegBuffer(quality = 91) {
    const { data } = await this.send('Page.captureScreenshot', {
      format: 'jpeg',
      quality,
    });
    return Buffer.from(data, 'base64');
  }
  close() {
    try { this.ws.close(); } catch {}
  }
}

async function launchHeadlessChrome(port) {
  const userDataDir = path.join(TMP_DIR, `chrome_cdp_${port}`);
  fs.mkdirSync(userDataDir, { recursive: true });
  const proc = spawn(
    CHROME_PATH,
    [
      '--headless=new',
      `--remote-debugging-port=${port}`,
      `--user-data-dir=${userDataDir}`,
      '--no-first-run',
      '--no-default-browser-check',
      '--disable-gpu-vsync',
      '--hide-scrollbars',
      'about:blank',
    ],
    { stdio: 'ignore' }
  );

  let wsUrl = null;
  for (let i = 0; i < 45; i++) {
    await sleep(200);
    try {
      const res = await fetch(`http://127.0.0.1:${port}/json/list`);
      const list = await res.json();
      const page = list.find((item) => item.type === 'page');
      if (page?.webSocketDebuggerUrl) {
        wsUrl = page.webSocketDebuggerUrl;
        break;
      }
    } catch {}
  }
  if (!wsUrl) {
    proc.kill();
    throw new Error(`Timed out connecting to Headless Chrome CDP on port ${port}.`);
  }
  const cdp = new CDPClient(wsUrl);
  await cdp.connect();
  await cdp.send('Page.enable');
  await cdp.send('Runtime.enable');
  return { proc, cdp };
}

function extractShellHtml() {
  const rs = fs.readFileSync(path.join(ROOT, 'src', 'ui_html.rs'), 'utf8');
  const startMarker = 'pub const SHELL_HTML: &str = r##"';
  const endMarker = '"##;';
  const s = rs.indexOf(startMarker);
  const e = rs.lastIndexOf(endMarker);
  if (s === -1 || e === -1) throw new Error('Could not extract SHELL_HTML from src/ui_html.rs');
  return rs.slice(s + startMarker.length, e);
}

function makeRealBrowserState(lang, overrides = {}) {
  const isEn = lang === 'en';
  const containers = [
    { id: 'personal', name_vi: 'Cá nhân (VN)', name_en: 'Personal', color: '#3B82F6', badge: 'P', icon: '', incognito: false, builtin_locked: true, proxy_url: '', proxy_badge: '' },
    { id: 'shop_us', name_vi: 'Shop TikTok US', name_en: 'TikTok Shop US', color: '#10B981', badge: 'US', icon: '', incognito: false, builtin_locked: false, proxy_url: 'socks5://shop_us:pass@104.28.19.42:1080', proxy_badge: 'SOCKS5 · 104.28.19.42:1080 (Auth)' },
    { id: 'shop_sg', name_vi: 'Gian hàng SG', name_en: 'Storefront SG', color: '#F97316', badge: 'SG', icon: '', incognito: false, builtin_locked: false, proxy_url: 'http://sg_seller:pass@103.252.88.14:8080', proxy_badge: 'HTTP · 103.252.88.14:8080 (Auth)' },
    { id: 'work', name_vi: 'Công việc', name_en: 'Work', color: '#A855F7', badge: 'W', icon: '', incognito: false, builtin_locked: false, proxy_url: '', proxy_badge: '' },
    { id: 'private', name_vi: 'Ẩn danh', name_en: 'Private', color: '#EF4444', badge: '', icon: '', incognito: true, builtin_locked: true, proxy_url: '', proxy_badge: '' },
  ];
  return {
    platform: 'windows',
    is_maximized: false,
    is_msix_store: false,
    tabs: [
      { id: 1, title: isEn ? 'New Tab' : 'Tab mới', url: 'banana://newtab', favicon_url: '', container_id: 'personal', hibernated: false, audio_only: false, has_video: false },
      { id: 2, title: 'TikTok Shop Seller — US', url: 'https://seller-us.tiktok.com', favicon_url: '', container_id: 'shop_us', hibernated: false, audio_only: false, has_video: false },
      { id: 3, title: isEn ? 'Storefront — Singapore' : 'Shopee Global — Singapore', url: 'https://seller.shopee.sg', favicon_url: '', container_id: 'shop_sg', hibernated: false, audio_only: false, has_video: false },
      { id: 4, title: isEn ? 'Medium — Engineering (0MB)' : 'Báo cáo Q4 (Ngủ đông)', url: 'https://medium.com', favicon_url: '', container_id: 'work', hibernated: true, audio_only: false, has_video: false },
    ],
    active_tab_id: 1,
    default_container_id: 'shop_us',
    containers,
    deck_open: true,
    deck_tab: 'containers',
    active_url: 'banana://newtab',
    secure_dns_mode: 'cloudflare',
    shield: {
      enabled: true,
      blocked_ads: 142,
      blocked_trackers: 64,
      blocked_phishing: 3,
      stripped_params: 29,
      estimated_saved_mb: 18.4,
      rules_loaded: 94,
      recent_logs: [
        { kind: 'AD', host: 'pagead2.googlesyndication.com', url_preview: '' },
        { kind: 'TRACKER', host: 'analytics.tiktok.com', url_preview: '' },
        { kind: 'PHISHING', host: 'fake-bank-verify-login.com', url_preview: '' },
      ],
    },
    memory: {
      rust_shell_mb: 2.4,
      total_working_set_mb: 71.4,
      process_count: 6,
      estimated_chrome_mb: 1840.0,
      saved_vs_chrome_mb: 1768.6,
      gaming_ram_cap_mb: 800,
      eco_qos_enabled: true,
    },
    language: lang,
    auto_check_updates: true,
    update: {
      status: 'up_to_date',
      current_version: '0.8.1',
      latest_version: '0.8.1',
      release_url: 'https://github.com/duongbirken2510/Banana-Browser/releases',
      download_url: '',
      staged_exe_path: null,
      message_en: 'Up to date (v0.8.1)',
      message_vi: 'Đang dùng bản mới nhất (v0.8.1)',
    },
    media: {
      active_tab_media: [
        { id: 1, tab_id: 1, url: 'https://v16.tiktokcdn.com/video.mp4', page_permalink: 'https://www.tiktok.com/@creator/video/1', kind: 'video', format: 'TIKTOK MP4', title: isEn ? 'AI Tech Review Reel (Clean HD)' : 'Review Công Nghệ AI Mới Nhất', resolution: '1080p', in_page_fetch: true, use_ytdlp: false },
        { id: 2, tab_id: 1, url: 'https://www.youtube.com/watch?v=1', page_permalink: 'https://www.youtube.com/watch?v=1', kind: 'video', format: 'YOUTUBE MP4', title: isEn ? 'High-Performance Rust Keynote' : 'Lập Trình Rust Hiệu Năng Cao', resolution: '1080p', in_page_fetch: false, use_ytdlp: true },
      ],
      jobs: [
        { id: 101, filename: isEn ? 'Rust_Keynote_1080p.mp4' : 'Review_Cong_Nghe_1080p.mp4', save_path: 'C:\\Downloads\\Video.mp4', mode_label: '4-Thread', status: 'downloading', downloaded_mb: 41.2, total_mb: 46.0, progress_pct: 89, threads: 4, error: null },
        { id: 102, filename: isEn ? 'Startup_Podcast_Ep12.mp3' : 'Podcast_Khoi_Nghiep.mp3', save_path: 'C:\\Downloads\\Audio.mp3', mode_label: '4-Thread', status: 'completed', downloaded_mb: 16.5, total_mb: 16.5, progress_pct: 100, threads: 4, error: null },
      ],
      active_downloads_count: 1,
      ytdlp_available: true,
      downloads_dir: 'C:\\Users\\Downloads',
    },
    ...overrides,
  };
}

const COPY = {
  vi: {
    s1_h1: 'Ngốn <span class="k-accent">4 GB RAM</span>',
    s1_h2: '&amp; Trình duyệt',
    s1_h3: 'thuê phí tháng',
    s1_sub: 'Mở 5 cửa sổ nặng máy · Thu phí $29/tháng',
    s1_card_sub: 'TRÌNH DUYỆT ĐA TÀI KHOẢN CŨ',
    s1_card_tag: '3.6 GB RAM · $29/tháng',
    s1_stamp: 'CHO NGHỈ VIỆC!',
    s1_b_tag: '🦀 RUST NATIVE v0.8.1 · WINDOWS &amp; MACOS',
    s1_b_h2: 'Menu Dọc Chuẩn Chrome',
    s1_b_sub: 'Đa Hồ Sơ · Proxy Riêng · 1-Click Secure DNS 1.1.1.1',
    s2_h1: 'Mã nguồn mở',
    s2_h2: '100% Chuẩn MIT',
    s2_pill: '✓ Miễn phí trọn đời · Không thu thuê bao',
    s2_sub: 'Công khai toàn bộ mã nguồn Rust — không bọc mã đóng, không đòi License Key.',
    s2_rel_top: '🚀 BẢN MỚI NHẤT · v0.8.1',
    s2_rel_big: 'Chỉ 3.07 MB!',
    s2_rel_sub: 'Nhẹ hơn 50 lần Chrome (~150 MB)',
    s3_c1_top: 'HỒ SƠ 01 · MẠNG GỐC',
    s3_c1_name: 'Cá nhân (Direct)',
    s3_c1_sub: 'Cookie Độc Lập · 0ms',
    s3_c2_top: 'HỒ SƠ 02 · SOCKS5 AUTH',
    s3_c2_name: 'Shop TikTok US',
    s3_c2_sub: '● IP: 104.28.19.42 (21ms)',
    s3_c3_top: 'HỒ SƠ 03 · HTTP PROXY',
    s3_c3_name: 'Gian Hàng SG',
    s3_c3_sub: '● IP: 103.252.88.14 (14ms)',
    s3_tri_hdr: 'Cách Ly Hoàn Toàn <span style="color:#34D399">Cookie · Storage · IP Proxy · WebRTC</span>',
    s3_t1_name: 'Shop VN',
    s3_t1_sub: 'Direct · IP Gốc',
    s4_kicker: 'KHIÊN TẦNG MẠNG + 1-CLICK SECURE DNS',
    s4_h1: 'Adblock-Rust &amp;',
    s4_h2: 'DNS 1.1.1.1 + ECH',
    s4_sub: 'Chặn sạch quảng cáo &amp; vượt chặn web nhà mạng trong 1 chạm — tốn 0 MB RAM phụ, không cần VPN!',
    s4_b1_t: '⚡ Tải 4 Luồng IDM',
    s4_b1_s: 'Tăng tốc HTTP 206 ×4',
    s4_b2_t: '🎬 TikTok &amp; YouTube',
    s4_b2_s: 'Bắt link MP4 1080p &amp; MP3',
    s4_b3_t: '🌐 Dịch Alt + A',
    s4_b3_s: 'Song ngữ dưới từng đoạn',
    s4_b4_t: '🎧 YouTube 0% GPU',
    s4_b4_s: 'Nghe nhạc nền mát máy',
    s5_h1: 'Khởi động <span class="k-accent">71.4 MB</span>',
    s5_h2: 'Tab ngủ đông <span style="color:#059669">0 MB</span>',
    s5_bar1: '🍌 Banana Browser (5 Hồ sơ)',
    s5_bar2: 'Trình duyệt cũ (5 Cửa sổ)',
    s5_sw_top: 'TIẾT KIỆM TỚI',
    s5_sw_big: '-75% RAM',
    s5_chk1: 'Khóa trần RAM Game',
    s5_chk2: 'Tự dọn WorkingSet',
    s5_chk3: 'Đẩy nền sang E-Core',
    s6_hdr: 'Đa Nền Tảng <span class="k-accent">Mượt Mà</span>',
    s6_win_sub: 'Bộ cài 1-Click 3.07 MB (.EXE)',
    s6_mac_sub: 'Apple Silicon M1–M4 &amp; Intel (.DMG)',
    s7_badge: '🍌 BANANA BROWSER v0.8.1 · MIỄN PHÍ 100%',
    s7_title: 'Tải về trong 1 giây · Mở ra dùng ngay!',
    s7_dl_ing: 'Đang tải & cài đặt Banana Browser...',
    s7_dl_ing_sub: 'Bộ cài siêu gọn 3.07 MB · Không chạy ngầm tốn RAM',
    s7_dl_done: 'Cài đặt hoàn tất (0.25 giây)!',
    s7_dl_done_sub: '✓ Đã tạo Icon ngoài Desktop · Mở dùng miễn phí ngay!',
    hl: [
      '4 GB RAM', 'Banana Browser', 'Rust', 'Menu dọc chuẩn Chrome',
      '100% mã nguồn chuẩn MIT', 'GitHub', '3 MB', '50 lần', '24 Hồ sơ',
      'Cookie', 'Proxy riêng', 'HTTP & SOCKS5', 'user:pass', 'WebRTC',
      'Brave adblock-rust', '1-Click Secure DNS 1.1.1.1', 'ECH', 'VPN',
      '4 luồng kiểu IDM', 'Alt + A', '71.4 MB RAM', '0 MB',
      'Windows 10/11', 'macOS', 'duongbirken.deta.vn/banana-browser',
      '1 giây', 'miễn phí'
    ],
  },
  en: {
    s1_h1: 'Burning <span class="k-accent">4 GB RAM</span>',
    s1_h2: '&amp; Paid Monthly',
    s1_h3: 'Anti-Detect Fees?',
    s1_sub: '5 heavy browser windows · $29/month subscriptions',
    s1_card_sub: 'LEGACY MULTI-ACCOUNT BROWSER',
    s1_card_tag: '3.6 GB RAM · $29/mo',
    s1_stamp: 'RETIRED!',
    s1_b_tag: '🦀 NATIVE RUST v0.8.1 · WINDOWS &amp; MACOS',
    s1_b_h2: 'Sleek Chrome Popover UI',
    s1_b_sub: '24 Isolated Profiles · Per-Profile Proxy · 1-Click DoH 1.1.1.1',
    s2_h1: '100% Open Source',
    s2_h2: 'MIT Licensed',
    s2_pill: '✓ Free Forever · Zero Subscriptions',
    s2_sub: '100% auditable pure Rust source code on GitHub — zero telemetry, zero license walls.',
    s2_rel_top: '🚀 LATEST RELEASE · v0.8.1',
    s2_rel_big: 'Only 3.07 MB!',
    s2_rel_sub: '50× Smaller than Chrome (~150 MB)',
    s3_c1_top: 'PROFILE 01 · DIRECT',
    s3_c1_name: 'Personal Workspace',
    s3_c1_sub: 'Isolated Cookies · 0ms',
    s3_c2_top: 'PROFILE 02 · SOCKS5 AUTH',
    s3_c2_name: 'TikTok Shop US',
    s3_c2_sub: '● IP: 104.28.19.42 (21ms)',
    s3_c3_top: 'PROFILE 03 · HTTP PROXY',
    s3_c3_name: 'Storefront SG',
    s3_c3_sub: '● IP: 103.252.88.14 (14ms)',
    s3_tri_hdr: 'Full Hardware Isolation: <span style="color:#34D399">Cookies · Storage · Proxy IP · WebRTC</span>',
    s3_t1_name: 'Personal',
    s3_t1_sub: 'Direct · Native IP',
    s4_kicker: 'NETWORK SHIELD + 1-CLICK SECURE DNS',
    s4_h1: 'Adblock-Rust &amp;',
    s4_h2: '1.1.1.1 DoH + ECH',
    s4_sub: 'Block 100% of ads pre-DOM &amp; bypass ISP DNS blocks in 1 click — with 0 MB extra RAM!',
    s4_b1_t: '⚡ 4-Thread Turbo DL',
    s4_b1_s: '4× Parallel HTTP 206',
    s4_b2_t: '🎬 TikTok &amp; YouTube',
    s4_b2_s: '1-Click 1080p MP4 &amp; Audio',
    s4_b3_t: '🌐 Alt + A Translate',
    s4_b3_s: 'Inline Bilingual Paragraphs',
    s4_b4_t: '🎧 0% GPU Audio Mode',
    s4_b4_s: 'Background Music Saver',
    s5_h1: 'Cold Start <span class="k-accent">71.4 MB</span>',
    s5_h2: 'Sleeping Tabs <span style="color:#059669">0 MB</span>',
    s5_bar1: '🍌 Banana Browser (5 Profiles)',
    s5_bar2: 'Legacy Browser (5 Windows)',
    s5_sw_top: 'MEMORY SAVED',
    s5_sw_big: '-75% RAM',
    s5_chk1: 'Hard Gaming RAM Cap',
    s5_chk2: 'Win32 WorkingSet Trim',
    s5_chk3: 'EcoQoS E-Core Throttle',
    s6_hdr: 'Cross-Platform <span class="k-accent">Native</span>',
    s6_win_sub: '1-Click 3.07 MB Setup (.EXE)',
    s6_mac_sub: 'Apple Silicon M1–M4 &amp; Intel (.DMG)',
    s7_badge: '🍌 BANANA BROWSER v0.8.1 · 100% FREE &amp; MIT',
    s7_title: 'Install in Under 1 Second · Browse Faster!',
    s7_dl_ing: 'Downloading & installing Banana Browser...',
    s7_dl_ing_sub: 'Ultra-light 3.07 MB binary · Zero background daemons',
    s7_dl_done: 'Installed in 0.25 Seconds!',
    s7_dl_done_sub: '✓ Auto Desktop Icon Created · Ready to Browse Free!',
    hl: [
      '4 GB RAM', '5 Chrome windows', '$29/mo', 'Banana Browser', 'Rust',
      'Chrome right-popover UI', '100% MIT Open Source', 'GitHub', '3 MB', '50×',
      '24 isolated profiles', 'Proxy', 'HTTP & SOCKS5', 'user:pass', 'WebRTC',
      'Brave adblock-rust', '1-Click Secure DNS 1.1.1.1', 'ECH', '0 MB RAM',
      '4-thread', 'TikTok & YouTube', 'Alt + A', '71.4 MB RAM', '0 MB',
      'Hard Gaming RAM Cap', 'Windows 10/11', 'macOS Universal',
      'duongbirken.deta.vn/banana-browser', '1 second', 'free'
    ],
  },
};

function buildMotionStageHtml({ lang, timeline, uiShots, mode }) {
  const isVert = mode === '9x16';
  const C = COPY[lang];
  return `<!DOCTYPE html>
<html lang="${lang}">
<head>
<meta charset="UTF-8" />
<style>
  * { box-sizing: border-box; margin: 0; padding: 0; }
  :root {
    --cream-bg: radial-gradient(circle at 50% 44%, #FDFCF8 0%, #F3EFE6 68%, #E7E1D3 100%);
    --dark-bg: radial-gradient(circle at 52% 38%, #161B2E 0%, #0B0E18 62%, #06080F 100%);
    --ink: #171923;
    --muted: #5A6072;
    --crimson: #E03131;
    --orange: #EA580C;
    --gold: #F5C518;
    --emerald: #10B981;
    --blue: #2563EB;
  }
  body {
    width: ${isVert ? '1080px' : '1920px'};
    height: ${isVert ? '1920px' : '1080px'};
    overflow: hidden;
    font-family: 'Segoe UI', -apple-system, BlinkMacSystemFont, sans-serif;
    position: relative;
    background: #F5F2EA;
    user-select: none;
  }
  .stage-bg { position: absolute; inset: 0; }
  .stage-bg.cream { background: var(--cream-bg); }
  .stage-bg.dark { background: var(--dark-bg); }

  .grid-overlay {
    position: absolute; inset: 0; pointer-events: none;
    background-image:
      linear-gradient(rgba(120,120,140,0.055) 1px, transparent 1px),
      linear-gradient(90deg, rgba(120,120,140,0.055) 1px, transparent 1px);
    background-size: 64px 64px;
  }

  .brand-watermark {
    position: absolute;
    top: ${isVert ? '96px' : '42px'};
    right: ${isVert ? '48px' : '64px'};
    z-index: 60;
    display: inline-flex; align-items: center; gap: 10px;
    padding: 9px 20px; border-radius: 999px;
    font-weight: 800; font-size: ${isVert ? '23px' : '22px'};
    letter-spacing: -0.2px;
  }
  .brand-watermark.on-cream {
    background: rgba(255,255,255,0.82);
    border: 1.5px solid rgba(23,25,35,0.1);
    color: #1E293B;
    box-shadow: 0 8px 24px rgba(0,0,0,0.06);
  }
  .brand-watermark.on-dark {
    background: rgba(22,27,42,0.88);
    border: 1.5px solid rgba(245,197,24,0.38);
    color: #F8FAFC;
    box-shadow: 0 10px 28px rgba(0,0,0,0.45);
  }

  .scene {
    position: absolute; inset: 0;
    display: none;
    align-items: center;
    justify-content: center;
    padding: ${isVert ? '180px 56px 330px' : '70px 110px 135px'};
  }
  .scene.active { display: flex; }

  .two-col {
    width: 100%; height: 100%;
    display: flex;
    flex-direction: ${isVert ? 'column' : 'row'};
    align-items: center;
    justify-content: ${isVert ? 'center' : 'space-between'};
    gap: ${isVert ? '50px' : '64px'};
  }

  .k-title {
    font-size: ${isVert ? '62px' : '66px'};
    font-weight: 900;
    line-height: 1.14;
    letter-spacing: -1.8px;
    color: var(--ink);
  }
  .k-title.on-dark { color: #FFFFFF; }
  .k-accent { color: var(--orange); }
  .k-sub {
    margin-top: 18px;
    font-size: ${isVert ? '27px' : '26px'};
    font-weight: 600;
    color: var(--muted);
    line-height: 1.42;
  }
  .k-sub.on-dark { color: #94A3B8; }

  .brush-line {
    height: 11px;
    border-radius: 999px;
    background: linear-gradient(90deg, #EA580C 0%, #F59E0B 100%);
    margin-top: 12px;
    transform-origin: left center;
  }

  .vip-card-wrap { perspective: 1500px; position: relative; }
  .vip-card {
    width: ${isVert ? '860px' : '820px'};
    height: ${isVert ? '490px' : '475px'};
    border-radius: 34px;
    background: linear-gradient(135deg, #1E222D 0%, #10131A 55%, #090B10 100%);
    border: 2.5px solid rgba(245, 197, 24, 0.42);
    box-shadow: 0 42px 90px rgba(15, 18, 28, 0.34), inset 0 2px 16px rgba(255,255,255,0.12);
    padding: 48px 54px;
    color: #F8FAFC;
    position: relative;
    overflow: hidden;
    display: flex; flex-direction: column; justify-content: space-between;
  }
  .vip-chip {
    width: 84px; height: 62px; border-radius: 14px;
    background: linear-gradient(135deg, #FCE38A 0%, #D99B08 100%);
    box-shadow: inset 0 0 0 2px rgba(0,0,0,0.22);
  }
  .stamp-box {
    position: absolute;
    top: 50%; left: 54%;
    padding: 20px 52px;
    border-radius: 22px;
    background: rgba(255, 252, 248, 0.97);
    border: 7px solid #DC2626;
    box-shadow: 0 28px 60px rgba(0,0,0,0.55), inset 0 0 0 3px #DC2626;
    color: #DC2626;
    font-size: ${isVert ? '68px' : '72px'};
    font-weight: 900;
    letter-spacing: 3px;
    white-space: nowrap;
    pointer-events: none;
  }

  .win-3d {
    background: #FFFFFF;
    border-radius: 26px;
    border: 1.5px solid rgba(15, 23, 42, 0.12);
    box-shadow: 0 40px 95px rgba(15, 23, 42, 0.18), 0 12px 28px rgba(15, 23, 42, 0.08);
    overflow: hidden;
  }
  .win-bar {
    height: 46px;
    background: #F8FAFC;
    border-bottom: 1px solid #E2E8F0;
    display: flex; align-items: center; padding: 0 20px; gap: 9px;
  }
  .dot-r { width: 13px; height: 13px; border-radius: 50%; background: #EF4444; }
  .dot-y { width: 13px; height: 13px; border-radius: 50%; background: #F59E0B; }
  .dot-g { width: 13px; height: 13px; border-radius: 50%; background: #10B981; }

  .iso-card {
    width: ${isVert ? '305px' : '380px'};
    height: ${isVert ? '450px' : '470px'};
    border-radius: 28px;
    background: linear-gradient(165deg, rgba(28,34,52,0.96) 0%, rgba(15,18,29,0.98) 100%);
    border: 2px solid rgba(255,255,255,0.12);
    box-shadow: 0 34px 80px rgba(0,0,0,0.65);
    padding: ${isVert ? '22px' : '28px'};
    display: flex; flex-direction: column; justify-content: space-between;
    position: relative; overflow: hidden;
    color: #F8FAFC;
  }
  .scan-beam {
    position: absolute; left: 10%; right: 10%; height: 3px;
    border-radius: 99px;
    box-shadow: 0 0 18px currentColor;
  }

  #ad-cursor {
    position: absolute; width: 42px; height: 42px;
    z-index: 90; pointer-events: none; display: none;
    filter: drop-shadow(0 8px 16px rgba(0,0,0,0.38));
  }
  #ad-ripple {
    position: absolute; width: 64px; height: 64px;
    margin-left: -32px; margin-top: -32px;
    border-radius: 50%;
    border: 4px solid #F5C518;
    background: rgba(245,197,24,0.24);
    z-index: 89; pointer-events: none; opacity: 0;
  }

  #subtitle-wrap {
    position: absolute;
    left: 50%;
    bottom: ${isVert ? '195px' : '34px'};
    transform: translateX(-50%);
    z-index: 100;
    width: ${isVert ? '960px' : '1540px'};
    display: flex; justify-content: center;
    pointer-events: none;
  }
  #subtitle-pill {
    background: rgba(18, 20, 26, 0.9);
    backdrop-filter: blur(10px);
    border: 1.5px solid rgba(255, 255, 255, 0.16);
    color: #FFFFFF;
    font-size: ${isVert ? '32px' : '30px'};
    font-weight: 700;
    line-height: 1.36;
    padding: ${isVert ? '16px 28px' : '13px 32px'};
    border-radius: 16px;
    text-align: center;
    box-shadow: 0 14px 36px rgba(0, 0, 0, 0.34);
    max-width: 100%;
  }
  #subtitle-pill .hl { color: #FDE047; font-weight: 800; }
</style>
</head>
<body class="${isVert ? 'vertical' : 'landscape'}">
  <div id="bg-layer" class="stage-bg cream"></div>
  <div class="grid-overlay"></div>

  <div id="watermark" class="brand-watermark on-cream">
    <svg width="22" height="22" viewBox="0 0 240 240" fill="none">
      <path d="M120 18L202 54V118C202 171 167 208 120 225C73 208 38 171 38 118V54L120 18Z" fill="#151924" stroke="#F5C518" stroke-width="16"/>
      <path d="M88 158C128 166 164 132 162 82C146 112 119 132 82 132C72 132 66 149 88 158Z" fill="#F5C518"/>
    </svg>
    <span>duongbirken.deta.vn/banana-browser</span>
  </div>

  <!-- SCENE 1: HOOK STAMP & RUST ENGINE v0.8.1 REVEAL -->
  <div id="scene-1" class="scene">
    <div id="s1-part-a" class="two-col">
      <div id="s1-copy" style="${isVert ? 'text-align:center' : 'max-width:560px'}">
        <div class="k-title">
          <div>${C.s1_h1}</div>
          <div>${C.s1_h2}</div>
          <div>${C.s1_h3}</div>
        </div>
        <div id="s1-brush" class="brush-line" style="${isVert ? 'margin:14px auto 0;width:360px' : 'width:420px'}"></div>
        <div class="k-sub">${C.s1_sub}</div>
      </div>

      <div class="vip-card-wrap">
        <div id="s1-card" class="vip-card">
          <div style="display:flex;justify-content:space-between;align-items:flex-start">
            <div>
              <div style="font-size:44px;font-weight:900;color:#FDE047;letter-spacing:1.5px">PREMIUM</div>
              <div style="font-size:23px;color:#94A3B8;font-weight:700;margin-top:4px">${C.s1_card_sub}</div>
            </div>
            <div style="padding:10px 20px;border-radius:999px;background:rgba(239,68,68,0.18);border:1.5px solid #EF4444;color:#FCA5A5;font-weight:800;font-size:21px">
              ${C.s1_card_tag}
            </div>
          </div>

          <div style="display:flex;align-items:center;justify-content:space-between;margin:18px 0">
            <div class="vip-chip"></div>
            <svg width="190" height="190" viewBox="0 0 200 200" fill="none" style="opacity:0.88">
              <circle cx="100" cy="100" r="82" stroke="#F5C518" stroke-width="4" stroke-dasharray="14 10"/>
              <circle cx="100" cy="100" r="62" stroke="#F5C518" stroke-width="4" stroke-dasharray="22 8"/>
              <circle cx="100" cy="100" r="42" stroke="#FDE047" stroke-width="4"/>
              <circle cx="100" cy="100" r="20" fill="rgba(245,197,24,0.28)" stroke="#FDE047" stroke-width="4"/>
            </svg>
          </div>

          <div style="font-family:Consolas,monospace;font-size:24px;letter-spacing:4px;color:#94A3B8">
            ••••  ••••  ••••  2026
          </div>

          <div id="s1-stamp" class="stamp-box">${C.s1_stamp}</div>
        </div>
      </div>
    </div>

    <div id="s1-part-b" class="two-col" style="display:none">
      <div id="s1-emblem" style="width:${isVert ? '380px' : '420px'};height:${isVert ? '380px' : '420px'};border-radius:96px;background:linear-gradient(145deg,#23293A,#0F131D);border:4px solid #F5C518;box-shadow:0 40px 90px rgba(15,23,42,0.28),0 0 70px rgba(245,197,24,0.28);display:flex;align-items:center;justify-content:center;flex-shrink:0">
        <svg width="248" height="248" viewBox="0 0 240 240" fill="none">
          <path d="M120 18L202 54V118C202 171 167 208 120 225C73 208 38 171 38 118V54L120 18Z" fill="#151924" stroke="#F5C518" stroke-width="11"/>
          <path d="M88 158C128 166 164 132 162 82C146 112 119 132 82 132C72 132 66 149 88 158Z" fill="#F5C518"/>
          <circle cx="152" cy="72" r="9" fill="#FFF3A1"/>
        </svg>
      </div>

      <div style="${isVert ? 'text-align:center' : 'flex:1'}">
        <div style="display:inline-flex;align-items:center;gap:10px;padding:10px 24px;border-radius:999px;background:#FEF3C7;border:2px solid #F59E0B;color:#B45309;font-weight:800;font-size:22px;margin-bottom:20px">
          ${C.s1_b_tag}
        </div>
        <div class="k-title" style="font-size:${isVert ? '68px' : '76px'}">
          <div>Banana Browser</div>
          <div class="k-accent">${C.s1_b_h2}</div>
        </div>
        <div class="brush-line" style="${isVert ? 'margin:16px auto 0;width:440px' : 'width:520px'}"></div>
        <div class="k-sub">${C.s1_b_sub}</div>
      </div>
    </div>
  </div>

  <!-- SCENE 2: 100% REAL MIT OPEN SOURCE ON GITHUB -->
  <div id="scene-2" class="scene">
    <div class="two-col">
      <div id="s2-left" style="${isVert ? 'text-align:center' : 'max-width:470px'}">
        <div class="k-title">
          <div class="k-accent">${C.s2_h1}</div>
          <div>${C.s2_h2}</div>
        </div>
        <div style="margin-top:22px;display:inline-block;padding:10px 24px;border-radius:14px;background:#ECFDF5;border:2px solid #10B981;color:#047857;font-size:25px;font-weight:800">
          ${C.s2_pill}
        </div>
        <div class="k-sub">${C.s2_sub}</div>
      </div>

      <div id="s2-gh-wrap" style="perspective:1500px">
        <div id="s2-gh" class="win-3d" style="width:${isVert ? '950px' : '1100px'};padding-bottom:24px">
          <div class="win-bar">
            <span class="dot-r"></span><span class="dot-y"></span><span class="dot-g"></span>
            <span style="margin-left:14px;font-family:Consolas,monospace;font-size:19px;color:#475569;font-weight:700">
              github.com/duongbirken2510/Banana-Browser
            </span>
            <span style="margin-left:auto;padding:4px 14px;border-radius:999px;border:1.5px solid #CBD5E1;font-size:16px;font-weight:700;color:#334155">Public · MIT</span>
          </div>

          <div style="padding:26px 32px;display:grid;grid-template-columns:1.35fr 0.95fr;gap:28px">
            <div>
              <div style="display:flex;align-items:center;gap:12px;margin-bottom:16px">
                <span style="font-size:25px;font-weight:800;color:#2563EB">duongbirken2510 / Banana-Browser</span>
              </div>
              <div style="border:1.5px solid #E2E8F0;border-radius:16px;overflow:hidden;font-size:18.5px">
                <div style="padding:10px 18px;background:#F8FAFC;border-bottom:1px solid #E2E8F0;font-weight:700;color:#334155">src/ — Pure Rust Core (12/12 Self-Tests Passed)</div>
                <div style="padding:9px 18px;border-bottom:1px solid #F1F5F9;display:flex;justify-content:space-between"><span><strong>src/dns.rs</strong></span><span style="color:#10B981;font-weight:700">1-Click DoH 1.1.1.1 + ECH</span></div>
                <div style="padding:9px 18px;border-bottom:1px solid #F1F5F9;display:flex;justify-content:space-between"><span><strong>src/proxy.rs</strong></span><span style="color:#0284C7;font-weight:700">HTTP &amp; SOCKS5 Relay</span></div>
                <div style="padding:9px 18px;border-bottom:1px solid #F1F5F9;display:flex;justify-content:space-between"><span><strong>src/shield.rs</strong></span><span style="color:#64748B">Brave adblock-rust v0.14</span></div>
                <div style="padding:9px 18px;border-bottom:1px solid #F1F5F9;display:flex;justify-content:space-between"><span><strong>src/containers.rs</strong></span><span style="color:#64748B">24 Isolated Profiles</span></div>
                <div style="padding:9px 18px;display:flex;justify-content:space-between"><span><strong>LICENSE</strong></span><span style="color:#059669;font-weight:800">100% MIT Open Source</span></div>
              </div>
            </div>

            <div style="display:flex;flex-direction:column;justify-content:space-between;background:#F8FAFC;border:1.5px solid #E2E8F0;border-radius:18px;padding:22px">
              <div>
                <div style="font-size:17px;font-weight:800;color:#64748B;text-transform:uppercase">About Project</div>
                <div style="font-size:19.5px;font-weight:700;color:#0F172A;margin-top:8px;line-height:1.4">
                  Ultra-Light Rust Desktop Browser with Chrome Right-Popover UI, 1-Click Secure DNS &amp; Per-Profile Proxy.
                </div>
              </div>

              <div id="s2-release-pill" style="margin-top:16px;padding:18px 20px;border-radius:16px;background:#FFFBEB;border:2.5px solid #F59E0B;box-shadow:0 12px 28px rgba(245,158,11,0.18)">
                <div style="font-size:16px;font-weight:800;color:#B45309">${C.s2_rel_top}</div>
                <div style="font-size:34px;font-weight:900;color:#111827;margin-top:4px">${C.s2_rel_big}</div>
                <div style="font-size:17px;font-weight:700;color:#059669;margin-top:4px">${C.s2_rel_sub}</div>
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>
  </div>

  <!-- SCENE 3: DARK STUDIO — v0.8.1 CHROME RIGHT-POPOVER PROFILES & PROXY + 3 ISOLATED CARDS -->
  <div id="scene-3" class="scene">
    <div id="s3-browser-stage" style="width:100%;height:100%;display:flex;flex-direction:${isVert ? 'column' : 'row'};align-items:center;justify-content:center;gap:34px;perspective:1600px">
      <div id="s3-side-stack" style="display:flex;flex-direction:${isVert ? 'row' : 'column'};gap:18px;z-index:20">
        <div class="s3-mini-card" style="padding:18px 22px;border-radius:20px;background:linear-gradient(135deg,#1E293B,#0F172A);border:2px solid #3B82F6;box-shadow:0 20px 44px rgba(0,0,0,0.6);color:#FFF;min-width:${isVert ? '285px' : '335px'}">
          <div style="font-size:14.5px;color:#93C5FD;font-weight:800">${C.s3_c1_top}</div>
          <div style="font-size:22px;font-weight:900;margin-top:4px">${C.s3_c1_name}</div>
          <div style="font-family:Consolas,monospace;font-size:15.5px;color:#94A3B8;margin-top:6px">${C.s3_c1_sub}</div>
        </div>
        <div class="s3-mini-card" style="padding:18px 22px;border-radius:20px;background:linear-gradient(135deg,#064E3B,#091914);border:2.5px solid #10B981;box-shadow:0 20px 50px rgba(16,185,129,0.28);color:#FFF;min-width:${isVert ? '285px' : '335px'}">
          <div style="font-size:14.5px;color:#6EE7B7;font-weight:800">${C.s3_c2_top}</div>
          <div style="font-size:22px;font-weight:900;margin-top:4px">${C.s3_c2_name}</div>
          <div style="font-family:Consolas,monospace;font-size:15.5px;color:#34D399;margin-top:6px">${C.s3_c2_sub}</div>
        </div>
        <div class="s3-mini-card" style="padding:18px 22px;border-radius:20px;background:linear-gradient(135deg,#431407,#180B06);border:2px solid #F97316;box-shadow:0 20px 44px rgba(0,0,0,0.6);color:#FFF;min-width:${isVert ? '285px' : '335px'}">
          <div style="font-size:14.5px;color:#FDBA74;font-weight:800">${C.s3_c3_top}</div>
          <div style="font-size:22px;font-weight:900;margin-top:4px">${C.s3_c3_name}</div>
          <div style="font-family:Consolas,monospace;font-size:15.5px;color:#FBBF24;margin-top:6px">${C.s3_c3_sub}</div>
        </div>
      </div>

      <div id="s3-ui-frame" style="border-radius:24px;overflow:hidden;border:2.5px solid rgba(245,197,24,0.5);box-shadow:0 44px 110px rgba(0,0,0,0.82);width:${isVert ? '960px' : '1240px'};flex-shrink:0">
        <img src="${uiShots.proxyShot}" style="width:100%;display:block" />
      </div>
    </div>

    <div id="s3-tri-cards" style="display:none;width:100%;flex-direction:column;align-items:center;gap:34px">
      <div style="text-align:center">
        <div style="font-size:${isVert ? '44px' : '50px'};font-weight:900;color:#FFFFFF;letter-spacing:-1px">
          ${C.s3_tri_hdr}
        </div>
      </div>
      <div style="display:flex;gap:${isVert ? '20px' : '42px'};justify-content:center;align-items:center">
        <div class="iso-card" style="border-color:rgba(249,115,22,0.55)">
          <div style="display:flex;align-items:center;gap:8px"><span class="dot-r"></span><span class="dot-y"></span><span class="dot-g"></span><span style="margin-left:auto;font-family:Consolas,monospace;color:#FDBA74;font-weight:800">TAB 01</span></div>
          <div style="position:relative;height:220px;display:flex;align-items:center;justify-content:center">
            <svg width="175" height="175" viewBox="0 0 200 200" fill="none">
              <circle cx="100" cy="100" r="78" stroke="#F97316" stroke-width="4" stroke-dasharray="16 10"/>
              <circle cx="100" cy="100" r="56" stroke="#FB923C" stroke-width="4" stroke-dasharray="24 8"/>
              <circle cx="100" cy="100" r="34" stroke="#FDBA74" stroke-width="4"/>
            </svg>
            <div class="scan-beam" id="beam-1" style="background:#F97316;color:#F97316"></div>
          </div>
          <div style="background:rgba(249,115,22,0.14);border:1px solid rgba(249,115,22,0.4);border-radius:16px;padding:14px 16px;display:flex;justify-content:space-between;align-items:center">
            <div>
              <div style="font-weight:800;font-size:21px">${C.s3_t1_name}</div>
              <div style="font-size:14px;color:#FDBA74;font-family:Consolas,monospace">${C.s3_t1_sub}</div>
            </div>
            <span style="font-family:Consolas,monospace;font-weight:900;color:#FDBA74">ISO</span>
          </div>
        </div>

        <div class="iso-card" style="border-color:rgba(16,185,129,0.65);transform:scale(1.05)">
          <div style="display:flex;align-items:center;gap:8px"><span class="dot-r"></span><span class="dot-y"></span><span class="dot-g"></span><span style="margin-left:auto;font-family:Consolas,monospace;color:#6EE7B7;font-weight:800">TAB 02</span></div>
          <div style="position:relative;height:220px;display:flex;align-items:center;justify-content:center">
            <svg width="175" height="175" viewBox="0 0 200 200" fill="none">
              <circle cx="100" cy="100" r="78" stroke="#10B981" stroke-width="4" stroke-dasharray="18 8"/>
              <circle cx="100" cy="100" r="56" stroke="#34D399" stroke-width="4" stroke-dasharray="12 10"/>
              <circle cx="100" cy="100" r="34" stroke="#6EE7B7" stroke-width="4"/>
            </svg>
            <div class="scan-beam" id="beam-2" style="background:#10B981;color:#10B981"></div>
          </div>
          <div style="background:rgba(16,185,129,0.16);border:1px solid rgba(16,185,129,0.45);border-radius:16px;padding:14px 16px;display:flex;justify-content:space-between;align-items:center">
            <div>
              <div style="font-weight:800;font-size:21px">TikTok US</div>
              <div style="font-size:14px;color:#6EE7B7;font-family:Consolas,monospace">SOCKS5 · 104.28.x</div>
            </div>
            <span style="font-family:Consolas,monospace;font-weight:900;color:#6EE7B7">ISO</span>
          </div>
        </div>

        <div class="iso-card" style="border-color:rgba(99,102,241,0.55)">
          <div style="display:flex;align-items:center;gap:8px"><span class="dot-r"></span><span class="dot-y"></span><span class="dot-g"></span><span style="margin-left:auto;font-family:Consolas,monospace;color:#A5B4FC;font-weight:800">TAB 03</span></div>
          <div style="position:relative;height:220px;display:flex;align-items:center;justify-content:center">
            <svg width="175" height="175" viewBox="0 0 200 200" fill="none">
              <circle cx="100" cy="100" r="78" stroke="#6366F1" stroke-width="4" stroke-dasharray="14 12"/>
              <circle cx="100" cy="100" r="56" stroke="#818CF8" stroke-width="4" stroke-dasharray="20 8"/>
              <circle cx="100" cy="100" r="34" stroke="#C7D2FE" stroke-width="4"/>
            </svg>
            <div class="scan-beam" id="beam-3" style="background:#818CF8;color:#818CF8"></div>
          </div>
          <div style="background:rgba(99,102,241,0.16);border:1px solid rgba(99,102,241,0.45);border-radius:16px;padding:14px 16px;display:flex;justify-content:space-between;align-items:center">
            <div>
              <div style="font-weight:800;font-size:21px">Store SG</div>
              <div style="font-size:14px;color:#C7D2FE;font-family:Consolas,monospace">HTTP · 103.252.x</div>
            </div>
            <span style="font-family:Consolas,monospace;font-weight:900;color:#C7D2FE">ISO</span>
          </div>
        </div>
      </div>
    </div>
  </div>

  <!-- SCENE 4: ADBLOCK-RUST + 1-CLICK SECURE DNS 1.1.1.1 (ECH) & 4X MEDIA GRABBER -->
  <div id="scene-4" class="scene">
    <div id="s4-part-a" class="two-col">
      <div style="${isVert ? 'text-align:center' : 'max-width:470px'}">
        <div style="font-size:22px;font-weight:900;color:#EA580C;letter-spacing:1.4px;margin-bottom:10px">${C.s4_kicker}</div>
        <div class="k-title">
          <div>${C.s4_h1}</div>
          <div class="k-accent">${C.s4_h2}</div>
        </div>
        <div class="k-sub">${C.s4_sub}</div>
      </div>

      <div id="s4-success-pop" style="border-radius:24px;overflow:hidden;border:2.5px solid #10B981;box-shadow:0 36px 90px rgba(15,23,42,0.28);width:${isVert ? '950px' : '1140px'};flex-shrink:0">
        <img src="${uiShots.shieldDnsShot}" style="width:100%;display:block" />
      </div>
    </div>

    <div id="s4-part-b" style="display:none;width:100%;flex-direction:column;align-items:center;gap:28px">
      <div style="border-radius:24px;overflow:hidden;border:2.5px solid rgba(245,197,24,0.45);box-shadow:0 36px 90px rgba(0,0,0,0.75);width:${isVert ? '960px' : '1220px'}">
        <img src="${uiShots.mediaShot}" style="width:100%;display:block" />
      </div>
      <div style="display:grid;grid-template-columns:repeat(${isVert ? 2 : 4},1fr);gap:18px;width:${isVert ? '960px' : '1220px'}">
        <div style="background:#151926;border:1.5px solid #334155;border-radius:18px;padding:18px 22px;color:#FFF">
          <div style="color:#F5C518;font-weight:900;font-size:21px">${C.s4_b1_t}</div>
          <div style="color:#94A3B8;font-size:16.5px;margin-top:4px">${C.s4_b1_s}</div>
        </div>
        <div style="background:#151926;border:1.5px solid #334155;border-radius:18px;padding:18px 22px;color:#FFF">
          <div style="color:#34D399;font-weight:900;font-size:21px">${C.s4_b2_t}</div>
          <div style="color:#94A3B8;font-size:16.5px;margin-top:4px">${C.s4_b2_s}</div>
        </div>
        <div style="background:#151926;border:1.5px solid #334155;border-radius:18px;padding:18px 22px;color:#FFF">
          <div style="color:#60A5FA;font-weight:900;font-size:21px">${C.s4_b3_t}</div>
          <div style="color:#94A3B8;font-size:16.5px;margin-top:4px">${C.s4_b3_s}</div>
        </div>
        <div style="background:#151926;border:1.5px solid #334155;border-radius:18px;padding:18px 22px;color:#FFF">
          <div style="color:#C084FC;font-weight:900;font-size:21px">${C.s4_b4_t}</div>
          <div style="color:#94A3B8;font-size:16.5px;margin-top:4px">${C.s4_b4_s}</div>
        </div>
      </div>
    </div>
  </div>

  <!-- SCENE 5: 3D STOPWATCH & 71.4 MB RAM BENCHMARK -->
  <div id="scene-5" class="scene">
    <div class="two-col">
      <div id="s5-left" style="${isVert ? 'text-align:center' : 'max-width:560px'}">
        <div class="k-title">
          <div>${C.s5_h1}</div>
          <div>${C.s5_h2}</div>
        </div>
        <div class="brush-line" style="${isVert ? 'margin:16px auto 0;width:420px' : 'width:480px'}"></div>
        <div style="margin-top:26px;display:flex;flex-direction:column;gap:14px">
          <div style="background:#FFFFFF;border:1.5px solid #E2E8F0;border-radius:16px;padding:14px 20px;box-shadow:0 10px 24px rgba(0,0,0,0.05)">
            <div style="display:flex;justify-content:space-between;font-weight:800;font-size:20px;color:#059669"><span>${C.s5_bar1}</span><span>~680 MB RAM</span></div>
            <div style="height:12px;border-radius:99px;background:#ECFDF5;margin-top:8px;overflow:hidden"><div style="width:24%;height:100%;background:#10B981;border-radius:99px"></div></div>
          </div>
          <div style="background:#FFFFFF;border:1.5px solid #E2E8F0;border-radius:16px;padding:14px 20px;box-shadow:0 10px 24px rgba(0,0,0,0.05)">
            <div style="display:flex;justify-content:space-between;font-weight:800;font-size:20px;color:#DC2626"><span>${C.s5_bar2}</span><span>~3,400 MB RAM</span></div>
            <div style="height:12px;border-radius:99px;background:#FEF2F2;margin-top:8px;overflow:hidden"><div style="width:94%;height:100%;background:#EF4444;border-radius:99px"></div></div>
          </div>
        </div>
      </div>

      <div style="position:relative;width:${isVert ? '640px' : '680px'};height:${isVert ? '520px' : '540px'};display:flex;align-items:center;justify-content:center">
        <div style="width:400px;height:400px;border-radius:50%;background:linear-gradient(145deg,#FFFFFF,#D8DCE6);border:16px solid #CBD5E1;box-shadow:0 36px 80px rgba(15,23,42,0.22),inset 0 6px 18px rgba(0,0,0,0.12);position:relative;display:flex;align-items:center;justify-content:center">
          <div style="position:absolute;top:-44px;width:54px;height:28px;border-radius:8px;background:#94A3B8"></div>
          <div style="position:absolute;top:-22px;right:34px;width:32px;height:22px;border-radius:6px;background:#EA580C;transform:rotate(38deg)"></div>
          <div style="text-align:center;margin-top:78px">
            <div style="font-size:20px;font-weight:800;color:#64748B">${C.s5_sw_top}</div>
            <div style="font-size:52px;font-weight:900;color:#0F172A">${C.s5_sw_big}</div>
          </div>
          <div id="s5-needle" style="position:absolute;width:6px;height:142px;background:#EA580C;border-radius:99px;bottom:50%;left:calc(50% - 3px);transform-origin:bottom center"></div>
          <div style="position:absolute;width:22px;height:22px;border-radius:50%;background:#1E293B;border:4px solid #EA580C"></div>
        </div>

        <div id="s5-chk-1" style="position:absolute;top:34px;left:0;background:#FFFFFF;padding:14px 22px;border-radius:16px;box-shadow:0 16px 36px rgba(0,0,0,0.12);font-weight:800;font-size:20px;color:#0F172A;display:flex;align-items:center;gap:10px">
          <span style="color:#10B981;font-size:24px">✓</span> ${C.s5_chk1}
        </div>
        <div id="s5-chk-2" style="position:absolute;bottom:48px;left:-10px;background:#FFFFFF;padding:14px 22px;border-radius:16px;box-shadow:0 16px 36px rgba(0,0,0,0.12);font-weight:800;font-size:20px;color:#0F172A;display:flex;align-items:center;gap:10px">
          <span style="color:#10B981;font-size:24px">✓</span> ${C.s5_chk2}
        </div>
        <div id="s5-chk-3" style="position:absolute;top:110px;right:-10px;background:#FFFFFF;padding:14px 22px;border-radius:16px;box-shadow:0 16px 36px rgba(0,0,0,0.12);font-weight:800;font-size:20px;color:#0F172A;display:flex;align-items:center;gap:10px">
          <span style="color:#10B981;font-size:24px">✓</span> ${C.s5_chk3}
        </div>
      </div>
    </div>
  </div>

  <!-- SCENE 6: CROSS-PLATFORM WINDOWS & MACOS + 3D LAPTOP WITH CLEAN v0.8.1 NEW TAB -->
  <div id="scene-6" class="scene">
    <div class="two-col">
      <div style="display:flex;flex-direction:column;gap:22px;${isVert ? 'width:880px' : 'width:470px'}">
        <div class="k-title" style="font-size:${isVert ? '56px' : '54px'};margin-bottom:6px;${isVert ? 'text-align:center' : ''}">
          ${C.s6_hdr}
        </div>

        <div id="s6-os-win" style="background:#FFFFFF;border-radius:24px;padding:22px 28px;box-shadow:0 20px 45px rgba(15,23,42,0.09);display:flex;align-items:center;justify-content:space-between;border:2px solid #DBEAFE">
          <div style="display:flex;align-items:center;gap:20px">
            <svg width="54" height="54" viewBox="0 0 88 88"><path fill="#00ADEF" d="M0 12.4l35.7-4.9v34.5H0V12.4zm40 29.6V6.9L88 0v42H40zM0 46h35.7v34.6L0 75.7V46zm40 0H88v42l-48-6.8V46z"/></svg>
            <div>
              <div style="font-size:27px;font-weight:900;color:#0F172A">Windows 10 / 11</div>
              <div style="font-size:18px;color:#64748B;font-weight:700">${C.s6_win_sub}</div>
            </div>
          </div>
          <div style="width:42px;height:42px;border-radius:50%;background:#10B981;color:#FFF;display:flex;align-items:center;justify-content:center;font-size:24px;font-weight:900">✓</div>
        </div>

        <div id="s6-os-mac" style="background:#FFFFFF;border-radius:24px;padding:22px 28px;box-shadow:0 20px 45px rgba(15,23,42,0.09);display:flex;align-items:center;justify-content:space-between;border:2px solid #E2E8F0">
          <div style="display:flex;align-items:center;gap:20px">
            <svg width="54" height="54" viewBox="0 0 170 170" fill="#111827"><path d="M150.4 130.3c-3.6 8.3-7.9 15.9-13.1 22.9-6.9 9.3-12.5 15.8-16.9 19.3-6.8 6.2-14.1 9.4-22 9.6-5.6 0-12.4-1.6-20.3-4.9-7.9-3.3-15.2-4.9-21.8-4.9-6.9 0-14.4 1.6-22.4 4.9-8 3.3-14.5 5-19.4 5.2-7.6.3-15.1-2.8-22.5-9.4-4.8-4.1-10.7-10.9-17.7-20.3C6.8 142.3 1.4 129.8 0 115.3c0-15.4 3.8-28.2 11.4-38.4 7.6-10.2 17.3-15.5 29.2-15.8 6.2 0 13.7 1.9 22.6 5.6 8.9 3.7 14.6 5.6 17.2 5.6 2.1 0 8.5-2.2 19.2-6.5 10.3-4.1 19-5.8 26.2-5.2 19.4 1.6 34 9.2 43.7 22.9-17.4 10.5-25.9 25.3-25.6 44.3.3 14.8 5.8 27.1 16.5 36.5zM113.6 34.4c0 11.5-4.2 22.2-12.6 32.1-10.1 11.8-22.3 18.6-35.6 17.5-.3-1.4-.4-2.9-.4-4.5 0-11 4.8-22.8 13.3-32.4 4.2-4.9 9.6-9 16.1-12.3 6.5-3.2 12.7-5 18.5-5.3.5 1.7.7 3.3.7 4.9z"/></svg>
            <div>
              <div style="font-size:27px;font-weight:900;color:#0F172A">macOS Universal</div>
              <div style="font-size:18px;color:#64748B;font-weight:700">${C.s6_mac_sub}</div>
            </div>
          </div>
          <div style="width:42px;height:42px;border-radius:50%;background:#10B981;color:#FFF;display:flex;align-items:center;justify-content:center;font-size:24px;font-weight:900">✓</div>
        </div>
      </div>

      <div id="s6-laptop" style="perspective:1600px">
        <div style="width:${isVert ? '920px' : '1060px'};background:#0F172A;border-radius:26px 26px 10px 10px;padding:16px 16px 12px;border:3px solid #475569;box-shadow:0 40px 95px rgba(15,23,42,0.32)">
          <img src="${uiShots.speedShot}" style="width:100%;border-radius:14px;display:block" />
        </div>
        <div style="width:${isVert ? '1000px' : '1160px'};height:22px;margin-left:${isVert ? '-40px' : '-50px'};background:linear-gradient(180deg,#CBD5E1,#94A3B8);border-radius:0 0 24px 24px;box-shadow:0 22px 45px rgba(15,23,42,0.22)"></div>
      </div>
    </div>
  </div>

  <!-- SCENE 7: 1-CLICK DOWNLOAD & 0.25s INSTANT DESKTOP LAUNCH -->
  <div id="scene-7" class="scene">
    <div style="width:100%;display:flex;flex-direction:column;align-items:center;gap:28px">
      <div id="s7-card" class="win-3d" style="width:${isVert ? '950px' : '1260px'};padding:0">
        <div class="win-bar">
          <span class="dot-r"></span><span class="dot-y"></span><span class="dot-g"></span>
          <span style="margin-left:14px;font-family:Consolas,monospace;font-size:20px;font-weight:800;color:#2563EB">
            https://duongbirken.deta.vn/banana-browser
          </span>
        </div>

        <div style="padding:${isVert ? '44px 36px' : '48px 64px'};text-align:center;background:linear-gradient(180deg,#FFFFFF 0%,#F8FAFC 100%)">
          <div style="display:inline-flex;align-items:center;gap:10px;padding:8px 22px;border-radius:999px;background:#FEF3C7;color:#B45309;font-weight:800;font-size:20px;margin-bottom:16px">
            ${C.s7_badge}
          </div>
          <div style="font-size:${isVert ? '45px' : '52px'};font-weight:900;color:#0F172A;letter-spacing:-1.2px">
            ${C.s7_title}
          </div>

          <div style="margin:26px auto;max-width:820px;padding:18px 28px;border-radius:20px;background:#EFF6FF;border:2px solid #93C5FD;font-family:Consolas,monospace;font-size:${isVert ? '26px' : '31px'};font-weight:900;color:#1D4ED8">
            duongbirken.deta.vn/banana-browser
          </div>

          <div id="s7-install-box" style="margin:24px auto 0;max-width:740px;padding:24px 34px;border-radius:24px;background:#FFFFFF;border:2.5px solid #10B981;box-shadow:0 24px 55px rgba(16,185,129,0.2);display:flex;align-items:center;justify-content:space-between">
            <div style="display:flex;align-items:center;gap:18px;text-align:left">
              <div style="width:58px;height:58px;border-radius:16px;background:#151924;border:2px solid #F5C518;display:flex;align-items:center;justify-content:center">
                <svg width="32" height="32" viewBox="0 0 240 240" fill="none">
                  <path d="M120 18L202 54V118C202 171 167 208 120 225C73 208 38 171 38 118V54L120 18Z" stroke="#F5C518" stroke-width="15"/>
                  <path d="M88 158C128 166 164 132 162 82C146 112 119 132 82 132C72 132 66 149 88 158Z" fill="#F5C518"/>
                </svg>
              </div>
              <div>
                <div id="s7-status-title" style="font-size:26px;font-weight:900;color:#0F172A">${C.s7_dl_done}</div>
                <div id="s7-status-sub" style="font-size:18.5px;font-weight:700;color:#059669;margin-top:3px">${C.s7_dl_done_sub}</div>
              </div>
            </div>
            <div id="s7-check-circle" style="width:56px;height:56px;border-radius:50%;background:#10B981;color:#FFF;display:flex;align-items:center;justify-content:center;font-size:32px;font-weight:900;flex-shrink:0">✓</div>
          </div>
        </div>
      </div>
    </div>
  </div>

  <div id="ad-ripple"></div>
  <div id="ad-cursor">
    <svg viewBox="0 0 32 32" fill="none">
      <path d="M5 3L14.5 27.5L18.8 18.2L28 14L5 3Z" fill="#111827" stroke="#FFFFFF" stroke-width="2.6" stroke-linejoin="round"/>
    </svg>
  </div>

  <div id="subtitle-wrap">
    <div id="subtitle-pill"></div>
  </div>

<script>
  const TIMELINE = ${JSON.stringify(timeline)};
  const IS_VERT = ${isVert ? 'true' : 'false'};
  const HL_TERMS = ${JSON.stringify(C.hl)};
  const DL_ING = ${JSON.stringify(C.s7_dl_ing)};
  const DL_ING_SUB = ${JSON.stringify(C.s7_dl_ing_sub)};
  const DL_DONE = ${JSON.stringify(C.s7_dl_done)};
  const DL_DONE_SUB = ${JSON.stringify(C.s7_dl_done_sub)};

  function clamp(v, a = 0, b = 1) { return Math.max(a, Math.min(b, v)); }
  function easeOutCubic(x) { const t = clamp(x); return 1 - Math.pow(1 - t, 3); }
  function easeOutBack(x) {
    const t = clamp(x);
    const c1 = 1.70158, c3 = c1 + 1;
    return 1 + c3 * Math.pow(t - 1, 3) + c1 * Math.pow(t - 1, 2);
  }
  function lerp(a, b, t) { return a + (b - a) * easeOutCubic(t); }

  function highlightSubtitle(text) {
    let out = text;
    for (const term of HL_TERMS) {
      out = out.split(term).join('<span class="hl">' + term + '</span>');
    }
    return out;
  }

  window.__renderFrame = function(t) {
    const subWrap = document.getElementById('subtitle-wrap');
    const subPill = document.getElementById('subtitle-pill');
    const activeSeg = TIMELINE.segments.find(s => t >= s.start - 0.05 && t <= s.end + 0.09);
    if (activeSeg) {
      subWrap.style.display = 'flex';
      subPill.innerHTML = highlightSubtitle(activeSeg.subtitle);
    } else {
      subWrap.style.display = 'none';
    }

    const sc = TIMELINE.scenes.find(s => t >= s.start && t < s.end) || TIMELINE.scenes[TIMELINE.scenes.length - 1];
    for (let i = 1; i <= 7; i++) {
      document.getElementById('scene-' + i).classList.toggle('active', i === sc.scene);
    }

    const bg = document.getElementById('bg-layer');
    const wm = document.getElementById('watermark');
    const isDark = (sc.scene === 3) || (sc.scene === 4 && t >= TIMELINE.segments[8].start - 0.05);
    bg.className = 'stage-bg ' + (isDark ? 'dark' : 'cream');
    wm.className = 'brand-watermark ' + (isDark ? 'on-dark' : 'on-cream');

    const cur = document.getElementById('ad-cursor');
    const rip = document.getElementById('ad-ripple');
    cur.style.display = 'none';
    rip.style.opacity = '0';

    if (sc.scene === 1) {
      const seg2Start = TIMELINE.segments[1].start - 0.05;
      const partA = document.getElementById('s1-part-a');
      const partB = document.getElementById('s1-part-b');
      if (t < seg2Start) {
        partA.style.display = 'flex';
        partB.style.display = 'none';
        const enter = easeOutBack(clamp((t - sc.start) / 0.55));
        const card = document.getElementById('s1-card');
        const stamp = document.getElementById('s1-stamp');
        const tStamp = TIMELINE.t_stamp;
        const shake = (t >= tStamp && t < tStamp + 0.18) ? Math.sin((t - tStamp) * 140) * 9 : 0;
        card.style.transform = \`rotateY(-14deg) rotateX(7deg) scale(\${0.86 + 0.14 * enter}) translate(\${shake}px, \${Math.sin(t * 2.5) * 6}px)\`;
        document.getElementById('s1-brush').style.transform = \`scaleX(\${easeOutCubic((t - sc.start) / 0.7)})\`;
        if (t < tStamp) {
          stamp.style.opacity = '0';
        } else {
          const sp = easeOutBack(clamp((t - tStamp) / 0.22));
          stamp.style.opacity = '1';
          stamp.style.transform = \`translate(-50%, -50%) rotate(-13deg) scale(\${2.2 - 1.2 * sp})\`;
        }
      } else {
        partA.style.display = 'none';
        partB.style.display = 'flex';
        const bp = easeOutBack(clamp((t - seg2Start) / 0.55));
        document.getElementById('s1-emblem').style.transform = \`perspective(1100px) rotateY(\${16 - 4 * bp}deg) rotateX(6deg) scale(\${0.75 + 0.25 * bp})\`;
      }
    }

    if (sc.scene === 2) {
      const gh = document.getElementById('s2-gh');
      const enter = easeOutCubic((t - sc.start) / 0.6);
      const seg4Start = TIMELINE.segments[3].start;
      const zoomP = t >= seg4Start ? easeOutCubic((t - seg4Start) / 0.65) : 0;
      const scale = (0.92 + 0.08 * enter) * (1 + 0.16 * zoomP);
      const tx = lerp(0, IS_VERT ? -110 : -130, zoomP);
      const ty = lerp(0, -35, zoomP);
      gh.style.transform = \`rotateY(\${lerp(-11, -3, zoomP)}deg) rotateX(\${lerp(5, 1, zoomP)}deg) translate(\${tx}px, \${ty}px) scale(\${scale})\`;

      cur.style.display = 'block';
      const cx = lerp(IS_VERT ? 340 : 960, IS_VERT ? 760 : 1560, clamp((t - sc.start - 0.6) / 1.8));
      const cy = lerp(IS_VERT ? 980 : 420, IS_VERT ? 1230 : 650, clamp((t - sc.start - 0.6) / 1.8));
      cur.style.left = cx + 'px';
      cur.style.top = cy + 'px';
      if (t >= seg4Start + 0.2 && t <= seg4Start + 0.75) {
        const rp = (t - (seg4Start + 0.2)) / 0.55;
        rip.style.left = cx + 'px';
        rip.style.top = cy + 'px';
        rip.style.opacity = String(1 - rp);
        rip.style.transform = \`scale(\${0.4 + rp * 1.3})\`;
      }
    }

    if (sc.scene === 3) {
      const seg7Start = TIMELINE.segments[6].start - 0.05;
      const bStage = document.getElementById('s3-browser-stage');
      const triStage = document.getElementById('s3-tri-cards');
      if (t < seg7Start) {
        bStage.style.display = 'flex';
        triStage.style.display = 'none';
        const ep = easeOutCubic((t - sc.start) / 0.65);
        const ui = document.getElementById('s3-ui-frame');
        ui.style.transform = \`rotateY(\${lerp(-13, -5, ep)}deg) rotateX(4deg) scale(\${0.9 + 0.1 * ep})\`;
        const cards = document.querySelectorAll('.s3-mini-card');
        cards.forEach((c, idx) => {
          const cp = easeOutBack(clamp((t - sc.start - 0.35 - idx * 0.22) / 0.5));
          c.style.opacity = String(clamp((t - sc.start - 0.25 - idx * 0.22) / 0.3));
          c.style.transform = \`translateX(\${(1 - cp) * -60}px) scale(\${0.85 + 0.15 * cp})\`;
        });
      } else {
        bStage.style.display = 'none';
        triStage.style.display = 'flex';
        ['beam-1', 'beam-2', 'beam-3'].forEach((id, idx) => {
          const el = document.getElementById(id);
          if (el) el.style.top = (25 + (((t * 145) + idx * 52) % 170)) + 'px';
        });
      }
    }

    if (sc.scene === 4) {
      const seg9Start = TIMELINE.segments[8].start - 0.05;
      const pA = document.getElementById('s4-part-a');
      const pB = document.getElementById('s4-part-b');
      if (t < seg9Start) {
        pA.style.display = 'flex';
        pB.style.display = 'none';
        const pop = easeOutBack(clamp((t - sc.start - 0.25) / 0.55));
        document.getElementById('s4-success-pop').style.transform = \`scale(\${0.88 + 0.12 * pop})\`;
      } else {
        pA.style.display = 'none';
        pB.style.display = 'flex';
      }
    }

    if (sc.scene === 5) {
      const deg = (t - sc.start) * 210;
      document.getElementById('s5-needle').style.transform = \`rotate(\${deg}deg)\`;
      ['s5-chk-1', 's5-chk-2', 's5-chk-3'].forEach((id, idx) => {
        const el = document.getElementById(id);
        const cp = easeOutBack(clamp((t - sc.start - 0.3 - idx * 0.35) / 0.45));
        el.style.opacity = String(clamp((t - sc.start - 0.25 - idx * 0.35) / 0.25));
        el.style.transform = \`scale(\${0.7 + 0.3 * cp})\`;
      });
    }

    if (sc.scene === 6) {
      const p1 = easeOutBack(clamp((t - sc.start - 0.1) / 0.45));
      const p2 = easeOutBack(clamp((t - sc.start - 0.35) / 0.45));
      const p3 = easeOutCubic(clamp((t - sc.start - 0.5) / 0.7));
      document.getElementById('s6-os-win').style.transform = \`scale(\${0.8 + 0.2 * p1})\`;
      document.getElementById('s6-os-mac').style.transform = \`scale(\${0.8 + 0.2 * p2})\`;
      document.getElementById('s6-laptop').style.transform = \`rotateY(\${lerp(-18, -8, p3)}deg) rotateX(4deg) scale(\${0.88 + 0.12 * p3})\`;
    }

    if (sc.scene === 7) {
      const seg14Start = TIMELINE.segments[13].start;
      const box = document.getElementById('s7-install-box');
      const stTitle = document.getElementById('s7-status-title');
      const stSub = document.getElementById('s7-status-sub');
      const chk = document.getElementById('s7-check-circle');
      if (t < seg14Start + 0.9) {
        box.style.borderColor = '#3B82F6';
        stTitle.textContent = DL_ING;
        stSub.textContent = DL_ING_SUB;
        stSub.style.color = '#2563EB';
        chk.style.background = '#3B82F6';
        chk.textContent = '↓';
      } else {
        const pop = easeOutBack(clamp((t - (seg14Start + 0.9)) / 0.4));
        box.style.borderColor = '#10B981';
        box.style.transform = \`scale(\${0.94 + 0.08 * pop})\`;
        stTitle.textContent = DL_DONE;
        stSub.textContent = DL_DONE_SUB;
        stSub.style.color = '#059669';
        chk.style.background = '#10B981';
        chk.textContent = '✓';
      }
    }
  };
</script>
</body>
</html>`;
}

async function renderEdition({ cdp, lang, timeline, uiShots, mode, width, height, outMp4 }) {
  const FPS = 30;
  const totalFrames = Math.ceil(timeline.total_duration * FPS);
  const silentMp4 = path.join(TMP_DIR, `silent_${lang}_${mode}.mp4`);

  console.log(`[${lang.toUpperCase()}] Rendering ${mode} (${width}x${height} @ ${FPS}fps, ${totalFrames} frames)...`);
  await cdp.setViewport(width, height, 1);
  const stageFile = path.join(TMP_DIR, `stage_${lang}_${mode}.html`);
  fs.writeFileSync(stageFile, buildMotionStageHtml({ lang, timeline, uiShots, mode }), 'utf8');
  const fileUrl = 'file:///' + stageFile.replace(/\\/g, '/');
  await cdp.send('Page.navigate', { url: fileUrl });
  await sleep(400);
  const fnType = await cdp.eval('typeof window.__renderFrame');
  if (fnType !== 'function') {
    throw new Error(`Stage JS failed to initialize (__renderFrame is ${fnType}) in ${stageFile}`);
  }

  const ff = spawn(
    'ffmpeg',
    [
      '-y',
      '-f', 'image2pipe',
      '-vcodec', 'mjpeg',
      '-framerate', String(FPS),
      '-i', '-',
      '-c:v', 'libx264',
      '-preset', 'medium',
      '-crf', '19',
      '-pix_fmt', 'yuv420p',
      silentMp4,
    ],
    { stdio: ['pipe', 'ignore', 'ignore'] }
  );

  for (let f = 0; f < totalFrames; f++) {
    const t = f / FPS;
    await cdp.eval(`window.__renderFrame(${t.toFixed(4)});`);
    const jpg = await cdp.captureJpegBuffer(91);
    const ok = ff.stdin.write(jpg);
    if (!ok) await new Promise((r) => ff.stdin.once('drain', r));
    if (f > 0 && f % 450 === 0) {
      console.log(`  [${lang.toUpperCase()} ${mode}] ${f}/${totalFrames} frames (${Math.round((f / totalFrames) * 100)}%)...`);
    }
  }

  ff.stdin.end();
  await new Promise((resolve, reject) => {
    ff.on('close', (code) => (code === 0 ? resolve() : reject(new Error(`FFmpeg exited ${code}`))));
  });

  execSync(
    `ffmpeg -y -i "${silentMp4}" -i "${timeline.master_audio}" -c:v copy -c:a aac -b:a 192k -shortest -movflags +faststart "${outMp4}"`,
    { stdio: 'ignore' }
  );
  try { fs.unlinkSync(silentMp4); } catch {}
  console.log(`Saved -> ${outMp4}`);
}

async function renderLanguageSuite(lang, port, targetMode) {
  const timelinePath = path.join(TTS_DIR, `timeline_${lang}.json`);
  if (!fs.existsSync(timelinePath)) {
    throw new Error(`Missing ${timelinePath}. Run build_bilingual_ad_audio.py first.`);
  }
  const timeline = JSON.parse(fs.readFileSync(timelinePath, 'utf8'));
  const isEn = lang === 'en';

  const { proc, cdp } = await launchHeadlessChrome(port);
  try {
    console.log(`[${lang.toUpperCase()}] Capturing live Banana Browser v0.8.1 Chrome Right-Popover UI textures...`);
    const shellHtml = extractShellHtml();
    await cdp.setViewport(1340, 800, 1.35);
    await cdp.setHtml(shellHtml);

    // 1. Profiles & Proxy Right Popover with live SOCKS5 Test IP
    await cdp.eval(`
      window.__bananaApplyState(${JSON.stringify(makeRealBrowserState(lang, { deck_open: true, deck_tab: 'containers' }))});
      openProfileEditor(lastState.containers[1]);
      window.__bananaOnProxyTestResult({
        ok: true,
        message_vi: '● SOCKS5 OK · IP ra: 104.28.19.42 (US) · 21 ms',
        message_en: '● SOCKS5 OK · Exit IP: 104.28.19.42 (US) · 21 ms'
      });
    `);
    await sleep(140);
    const proxyShot = await cdp.capturePngBase64();

    // 2. Privacy Shield + 1-Click Secure DNS (1.1.1.1 + ECH) Right Popover
    await cdp.eval(`
      closeProfileEditor();
      window.__bananaApplyState(${JSON.stringify(makeRealBrowserState(lang, { deck_open: true, deck_tab: 'shield' }))});
      window.__bananaOnDnsTestResult({
        ok: true,
        message_vi: '● Cloudflare 1.1.1.1 hoạt động tốt · TLS 1.3 + ECH · 6 ms (medium.com → 162.159.153.4)',
        message_en: '● Cloudflare 1.1.1.1 Active · TLS 1.3 + ECH · 6 ms (medium.com → 162.159.153.4)'
      });
    `);
    await sleep(120);
    const shieldDnsShot = await cdp.capturePngBase64();

    // 3. 4-Thread Media Grabber Right Popover
    await cdp.eval(`
      window.__bananaApplyState(${JSON.stringify(makeRealBrowserState(lang, { deck_open: true, deck_tab: 'media' }))});
    `);
    await sleep(120);
    const mediaShot = await cdp.capturePngBase64();

    // 4. Clean Minimalist Chrome New Tab
    await cdp.eval(`
      window.__bananaApplyState(${JSON.stringify(makeRealBrowserState(lang, { active_tab_id: 1, deck_open: false }))});
    `);
    await sleep(120);
    const speedShot = await cdp.capturePngBase64();

    const uiShots = { proxyShot, shieldDnsShot, mediaShot, speedShot };

    if (targetMode === '9x16' || targetMode === 'both') {
      const out9x16 = path.join(MEDIA_DIR, `banana_tiktok_ad_9x16_${lang}.mp4`);
      await renderEdition({
        cdp,
        lang,
        timeline,
        uiShots,
        mode: '9x16',
        width: 1080,
        height: 1920,
        outMp4: out9x16,
      });
      if (!isEn) {
        fs.copyFileSync(out9x16, path.join(MEDIA_DIR, 'banana_tiktok_ad_9x16.mp4'));
      }
    }

    if (targetMode === '16x9' || targetMode === 'both') {
      const out16x9 = path.join(MEDIA_DIR, `banana_tiktok_ad_16x9_${lang}.mp4`);
      await renderEdition({
        cdp,
        lang,
        timeline,
        uiShots,
        mode: '16x9',
        width: 1920,
        height: 1080,
        outMp4: out16x9,
      });
      if (!isEn) {
        fs.copyFileSync(out16x9, path.join(MEDIA_DIR, 'banana_tiktok_ad_16x9.mp4'));
      }
    }
  } finally {
    cdp.close();
    proc.kill();
  }
}

async function main() {
  const targetLang = process.argv[2] || 'both'; // 'vi' | 'en' | 'both'
  const targetMode = process.argv[3] || 'both'; // '9x16' | '16x9' | 'both'

  const jobs = [];
  if (targetLang === 'vi' || targetLang === 'both') {
    jobs.push(renderLanguageSuite('vi', 9361, targetMode));
  }
  if (targetLang === 'en' || targetLang === 'both') {
    jobs.push(renderLanguageSuite('en', 9362, targetMode));
  }
  await Promise.all(jobs);
  console.log('ALL BILINGUAL PROMO VIDEOS RENDERED SUCCESSFULLY!');
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
