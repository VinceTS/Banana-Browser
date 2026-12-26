/**
 * Banana Browser — 100% English Brand Assets, UI Screenshots & 1080p Promotional Video Generator
 * Uses Headless Google Chrome (CDP) + FFmpeg 8.x (Zero npm dependencies on Node.js v24+).
 */
import { spawn, execSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '..');
const MEDIA_DIR = path.join(ROOT, 'docs', 'media');
const SHOTS_DIR = path.join(ROOT, 'docs', 'screenshots');
const CHROME_PATH = [
  'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe',
  'C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe',
  'C:\\Program Files\\Microsoft\\Edge\\Application\\msedge.exe',
].find((p) => fs.existsSync(p));

if (!CHROME_PATH) {
  throw new Error('No Chrome/Edge binary found for CDP rendering.');
}

fs.mkdirSync(MEDIA_DIR, { recursive: true });
fs.mkdirSync(SHOTS_DIR, { recursive: true });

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
    await sleep(120);
  }
  async eval(expression) {
    const res = await this.send('Runtime.evaluate', {
      expression,
      returnByValue: true,
      awaitPromise: true,
    });
    return res?.result?.value;
  }
  async capturePng(outFile) {
    const { data } = await this.send('Page.captureScreenshot', { format: 'png' });
    fs.writeFileSync(outFile, Buffer.from(data, 'base64'));
  }
  async captureJpegBuffer(quality = 92) {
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

async function launchHeadlessChrome(port = 9345) {
  const userDataDir = path.join(ROOT, 'scripts', '.tmp_frames', 'chrome_profile');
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
  for (let i = 0; i < 40; i++) {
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
    throw new Error('Timed out connecting to Headless Chrome CDP.');
  }
  const cdp = new CDPClient(wsUrl);
  await cdp.connect();
  await cdp.send('Page.enable');
  await cdp.send('Runtime.enable');
  return { proc, cdp, userDataDir };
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

// 100% Evergreen Version-Free 3D Studio Brand Banner (2400x1260)
const BRAND_BANNER_HTML = `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8">
<style>
  * { box-sizing: border-box; margin: 0; padding: 0; }
  body {
    width: 2400px; height: 1260px; overflow: hidden;
    background:
      radial-gradient(circle at 24% 48%, rgba(245, 197, 24, 0.22) 0%, rgba(245, 197, 24, 0.04) 30%, transparent 58%),
      radial-gradient(circle at 82% 20%, rgba(16, 185, 129, 0.14) 0%, transparent 45%),
      linear-gradient(135deg, #07090D 0%, #0E121B 52%, #090B10 100%);
    font-family: 'Segoe UI', system-ui, -apple-system, sans-serif;
    color: #F9FAFB;
    display: flex; align-items: center; justify-content: space-between;
    padding: 0 150px;
    position: relative;
  }
  .grid-bg {
    position: absolute; inset: 0;
    background-image:
      linear-gradient(rgba(255,255,255,0.028) 1px, transparent 1px),
      linear-gradient(90deg, rgba(255,255,255,0.028) 1px, transparent 1px);
    background-size: 64px 64px;
    mask-image: radial-gradient(circle at 50% 50%, black 35%, transparent 88%);
  }
  .emblem-stage {
    position: relative; width: 640px; height: 640px;
    display: flex; align-items: center; justify-content: center;
    z-index: 2;
  }
  .pedestal {
    position: absolute; bottom: 38px; width: 520px; height: 96px;
    border-radius: 50%;
    background: radial-gradient(ellipse at center, #1F2535 0%, #0B0E15 70%);
    border: 2px solid rgba(245, 197, 24, 0.45);
    box-shadow: 0 30px 90px rgba(0,0,0,0.95), 0 0 80px rgba(245, 197, 24, 0.22);
  }
  .squircle-3d {
    position: relative; width: 430px; height: 430px;
    border-radius: 104px;
    background: linear-gradient(145deg, #23293A 0%, #11151E 55%, #090B10 100%);
    border: 3px solid rgba(245, 197, 24, 0.78);
    box-shadow:
      inset 0 4px 18px rgba(255, 232, 133, 0.35),
      inset 0 -18px 36px rgba(0,0,0,0.85),
      0 42px 95px rgba(0,0,0,0.88),
      0 0 90px rgba(245, 197, 24, 0.18);
    display: flex; align-items: center; justify-content: center;
    transform: perspective(1100px) rotateY(14deg) rotateX(6deg) translateY(-28px);
  }
  .orb-chip {
    position: absolute;
    padding: 14px 24px;
    border-radius: 18px;
    background: linear-gradient(145deg, #1B202E, #10131C);
    border: 2px solid rgba(255,255,255,0.14);
    box-shadow: 0 22px 44px rgba(0,0,0,0.75);
    font-weight: 800; font-size: 23px; letter-spacing: 0.4px;
    font-family: 'Cascadia Mono', Consolas, monospace;
  }
  .chip-1 { top: 44px; left: -16px; border-color: #3B82F6; color: #93C5FD; }
  .chip-2 { top: 96px; right: -24px; border-color: #10B981; color: #6EE7B7; }
  .chip-3 { bottom: 130px; right: -10px; border-color: #F5C518; color: #FDE047; }

  .copy-col {
    flex: 1; margin-left: 110px; z-index: 2;
  }
  .cat-pill {
    display: inline-flex; align-items: center; gap: 12px;
    padding: 12px 26px; border-radius: 999px;
    background: rgba(245, 197, 24, 0.13);
    border: 2px solid rgba(245, 197, 24, 0.55);
    color: #FDE047; font-weight: 800; font-size: 24px;
    letter-spacing: 2px; text-transform: uppercase;
    margin-bottom: 34px;
  }
  h1 {
    font-size: 136px; font-weight: 900; line-height: 0.98;
    letter-spacing: -3.5px;
    background: linear-gradient(180deg, #FFFFFF 15%, #FDE047 68%, #D99B08 100%);
    -webkit-background-clip: text; -webkit-text-fill-color: transparent;
    margin-bottom: 26px;
    white-space: nowrap;
  }
  .tagline {
    font-size: 36px; font-weight: 700; color: #D1D5DB;
    letter-spacing: 2.2px; text-transform: uppercase;
    margin-bottom: 54px; white-space: nowrap;
  }
  .pills-row {
    display: flex; gap: 22px; margin-bottom: 58px;
  }
  .stat-pill {
    padding: 20px 32px; border-radius: 20px;
    background: linear-gradient(180deg, #1B202C 0%, #121620 100%);
    border: 2px solid #2E364A;
    box-shadow: 0 18px 40px rgba(0,0,0,0.6);
    font-size: 29px; font-weight: 800; color: #F9FAFB;
    white-space: nowrap;
  }
  .stat-pill span { color: #F5C518; font-family: 'Cascadia Mono', Consolas, monospace; }
  .sig {
    font-size: 22px; font-weight: 700; letter-spacing: 3px;
    color: #9CA3AF; text-transform: uppercase;
  }
  .sig strong { color: #F5C518; }
</style>
</head>
<body>
  <div class="grid-bg"></div>
  <div class="emblem-stage">
    <div class="pedestal"></div>
    <div class="squircle-3d">
      <svg width="265" height="265" viewBox="0 0 240 240" fill="none">
        <defs>
          <linearGradient id="g1" x1="20" y1="20" x2="210" y2="220" gradientUnits="userSpaceOnUse">
            <stop offset="0%" stop-color="#FFF3A1"/>
            <stop offset="45%" stop-color="#F5C518"/>
            <stop offset="100%" stop-color="#B47800"/>
          </linearGradient>
        </defs>
        <path d="M120 18L202 54V118C202 171 167 208 120 225C73 208 38 171 38 118V54L120 18Z" fill="#151924" stroke="url(#g1)" stroke-width="10"/>
        <path d="M88 158C128 166 164 132 162 82C146 112 119 132 82 132C72 132 66 149 88 158Z" fill="url(#g1)"/>
        <circle cx="152" cy="72" r="8" fill="#FFF3A1"/>
      </svg>
    </div>
    <div class="orb-chip chip-1">5 CONTAINERS</div>
    <div class="orb-chip chip-2">0% GPU AUDIO</div>
    <div class="orb-chip chip-3">RUST NATIVE</div>
  </div>

  <div class="copy-col">
    <div class="cat-pill">🦀 OPEN-SOURCE RUST DESKTOP BROWSER</div>
    <h1>BANANA BROWSER</h1>
    <div class="tagline">ZERO TELEMETRY · NATIVE ADBLOCK · MULTI-ACCOUNT</div>
    <div class="pills-row">
      <div class="stat-pill">⚡ <span>2.86 MB</span> 1-Click Setup</div>
      <div class="stat-pill">🧠 <span>71.4 MB</span> Cold RAM</div>
      <div class="stat-pill">⬇️ <span>TikTok &amp; 4x</span> Media Grabber</div>
    </div>
    <div class="sig"><strong>MIT OPEN SOURCE</strong> &nbsp;•&nbsp; DUONG BIRKEN &nbsp;•&nbsp; DUONGBIRKEN.DETA.VN</div>
  </div>
</body>
</html>`;

// 100% Evergreen Version-Free 3D CTA Banner (2400x640)
const CTA_BANNER_HTML = `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8">
<style>
  * { box-sizing: border-box; margin: 0; padding: 0; }
  body {
    width: 2400px; height: 640px; overflow: hidden;
    background: linear-gradient(135deg, #090B10 0%, #111520 50%, #090B10 100%);
    font-family: 'Segoe UI', system-ui, sans-serif;
    display: grid; grid-template-columns: repeat(3, 1fr);
    gap: 44px; padding: 68px 96px;
    color: #F9FAFB;
  }
  .card {
    background: linear-gradient(180deg, #191E2B 0%, #11151E 100%);
    border: 2px solid #2B3347;
    border-radius: 34px;
    padding: 46px 44px;
    display: flex; flex-direction: column; align-items: center; justify-content: space-between;
    box-shadow: 0 28px 65px rgba(0,0,0,0.75);
  }
  .card.gold { border-color: rgba(245, 197, 24, 0.65); }
  .orb {
    width: 120px; height: 120px; border-radius: 32px;
    background: radial-gradient(circle at 30% 25%, #2D354B, #121621);
    border: 2px solid rgba(245, 197, 24, 0.5);
    display: flex; align-items: center; justify-content: center;
    font-size: 56px;
    box-shadow: 0 16px 36px rgba(0,0,0,0.65);
  }
  .title {
    font-size: 31px; font-weight: 900; letter-spacing: 1.6px;
    text-transform: uppercase; white-space: nowrap;
  }
  .btn {
    width: 100%; text-align: center;
    padding: 22px 28px; border-radius: 18px;
    font-size: 25px; font-weight: 800; letter-spacing: 0.6px;
    background: #232A3B; border: 2px solid #38435E; color: #F9FAFB;
    white-space: nowrap;
  }
  .card.gold .btn {
    background: linear-gradient(180deg, #FFE054 0%, #F5C518 100%);
    border: none; color: #0B0D11;
  }
</style>
</head>
<body>
  <div class="card gold">
    <div class="orb">💿</div>
    <div class="title">WINDOWS NATIVE RELEASE</div>
    <div class="btn">DOWNLOAD STANDALONE (.EXE)</div>
  </div>
  <div class="card">
    <div class="orb">⭐</div>
    <div class="title">MIT OPEN-SOURCE REPO</div>
    <div class="btn">STAR BANANA-BROWSER</div>
  </div>
  <div class="card">
    <div class="orb">🌐</div>
    <div class="title">AUTHOR DUONG BIRKEN</div>
    <div class="btn">duongbirken.deta.vn</div>
  </div>
</body>
</html>`;

const MOCK_CONTAINERS = [
  { id: 'personal', name_vi: 'Cá nhân', name_en: 'Personal', color: '#3B82F6', badge: 'P', icon: '', incognito: false, builtin_locked: true },
  { id: 'shop1', name_vi: 'Shop 1', name_en: 'Shop 1', color: '#10B981', badge: 'S1', icon: '', incognito: false, builtin_locked: false },
  { id: 'shop2', name_vi: 'Shop 2', name_en: 'Shop 2', color: '#F97316', badge: 'S2', icon: '', incognito: false, builtin_locked: false },
  { id: 'work', name_vi: 'Công việc', name_en: 'Work', color: '#A855F7', badge: 'W', icon: '', incognito: false, builtin_locked: false },
  { id: 'private', name_vi: 'Ẩn danh', name_en: 'Private', color: '#EF4444', badge: '', icon: '', incognito: true, builtin_locked: true },
];

function makeState(overrides = {}) {
  return {
    is_maximized: false,
    tabs: [
      { id: 1, title: 'New Tab — Speed Dial', url: 'banana://newtab', favicon_url: '', container_id: 'personal', hibernated: false, audio_only: false, has_video: false },
      { id: 2, title: 'Seller Center — Storefront A', url: 'https://seller.example.com/store-a', favicon_url: '', container_id: 'shop1', hibernated: false, audio_only: false, has_video: false },
      { id: 3, title: 'Seller Center — Storefront B', url: 'https://seller.example.com/store-b', favicon_url: '', container_id: 'shop2', hibernated: false, audio_only: false, has_video: false },
      { id: 4, title: 'Lo-Fi Coding Stream (4K)', url: 'https://www.youtube.com/watch?v=banana4k', favicon_url: '', container_id: 'personal', hibernated: false, audio_only: true, has_video: true },
      { id: 5, title: 'Rust Systems Documentation', url: 'https://doc.rust-lang.org/book/', favicon_url: '', container_id: 'work', hibernated: true, audio_only: false, has_video: false },
    ],
    active_tab_id: 1,
    default_container_id: 'personal',
    containers: MOCK_CONTAINERS,
    deck_open: false,
    deck_tab: 'ram',
    active_url: 'banana://newtab',
    shield: {
      enabled: true,
      blocked_ads: 42,
      blocked_trackers: 19,
      blocked_phishing: 2,
      stripped_params: 11,
      estimated_saved_mb: 6.8,
      rules_loaded: 94,
      recent_logs: [
        { kind: 'AD', host: 'pagead2.googlesyndication.com', url_preview: 'https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js' },
        { kind: 'TRACKER', host: 'analytics.tiktok.com', url_preview: 'https://analytics.tiktok.com/i18n/pixel/events.js' },
        { kind: 'AD', host: 'securepubads.g.doubleclick.net', url_preview: 'https://securepubads.g.doubleclick.net/tag/js/gpt.js' },
        { kind: 'PHISHING', host: 'vietcombank-verify-login.com', url_preview: 'https://vietcombank-verify-login.com/auth/login' },
        { kind: 'TRACKER', host: 'clarity.ms', url_preview: 'https://www.clarity.ms/tag/uet.js' },
      ],
    },
      memory: {
      rust_shell_mb: 2.4,
      total_working_set_mb: 71.4,
      process_count: 7,
      estimated_chrome_mb: 1640.0,
      saved_vs_chrome_mb: 1568.6,
      gaming_ram_cap_mb: 800,
      eco_qos_enabled: true,
    },
    language: 'en',
    auto_check_updates: true,
    update: {
      status: 'up_to_date',
      current_version: '0.6.2',
      latest_version: '0.6.2',
      release_url: 'https://github.com/duongbirken2510/Banana-Browser/releases',
      download_url: '',
      staged_exe_path: null,
      message_en: 'You are running the latest version (v0.6.2).',
      message_vi: 'Bạn đang dùng phiên bản mới nhất (v0.6.2).',
    },
    media: {
      active_tab_media: [
        { id: 1, tab_id: 1, url: 'https://v16-webapp-prime.tiktok.com/video/tos/alisg/o0123/?mime_type=video_mp4', page_permalink: 'https://www.tiktok.com/@creator/video/7451234567890123456', kind: 'video', format: 'TIKTOK MP4', title: '@rust_daily — Zero-Bloat Systems Coding Clip', resolution: '1080p', in_page_fetch: true, use_ytdlp: false },
        { id: 2, tab_id: 1, url: 'https://www.youtube.com/watch?v=banana4k', page_permalink: 'https://www.youtube.com/watch?v=banana4k', kind: 'video', format: 'YOUTUBE', title: 'Rust Systems Architecture Keynote (4K60)', resolution: '1080p', in_page_fetch: false, use_ytdlp: true },
        { id: 3, tab_id: 1, url: 'https://cdn.podcast.fm/episodes/zero-bloat-engineering.mp3', page_permalink: 'https://cdn.podcast.fm/episodes/zero-bloat-engineering.mp3', kind: 'audio', format: 'MP3', title: 'Zero-Bloat Browser Engineering Podcast', resolution: '', in_page_fetch: false, use_ytdlp: false },
      ],
      jobs: [
        { id: 101, filename: 'Rust_Systems_Architecture_Keynote_1080p.mp4', save_path: 'C:\\Users\\User\\Downloads\\Rust_Systems_Architecture_Keynote_1080p.mp4', mode_label: '4-Thread Turbo', status: 'downloading', downloaded_mb: 34.8, total_mb: 48.0, progress_pct: 73, threads: 4, error: null },
        { id: 102, filename: 'Zero_Bloat_Browser_Engineering_Podcast.mp3', save_path: 'C:\\Users\\User\\Downloads\\Zero_Bloat_Browser_Engineering_Podcast.mp3', mode_label: '4-Thread Turbo', status: 'completed', downloaded_mb: 18.4, total_mb: 18.4, progress_pct: 100, threads: 4, error: null },
      ],
      active_downloads_count: 1,
      ytdlp_available: true,
      downloads_dir: 'C:\\Users\\User\\Downloads',
    },
    ...overrides,
  };
}

// English overlay helpers injected into the browser shell for English Speed-Dial & cinematic promo frames
const PROMO_STAGE_ENHANCER_JS = `
  window.__setEnglishSpeedDial = function() {
    if (typeof currentLang !== 'undefined' && currentLang !== 'en') {
      toggleLang();
    }
    const cards = document.querySelectorAll('.speed-card');
    const enCards = [
      ['▶️', 'GPU Decode · 0 Ads', 'YouTube 4K60', 'youtube.com'],
      ['🎵', '1-Click Video Grab', 'TikTok Feed', 'tiktok.com'],
      ['💬', 'Isolated Account A', 'Workspace Chat A', 'chat.workspace.app'],
      ['🛍️', 'Isolated Storefront', 'Merchant Portal', 'seller.storefront.io'],
      ['🌐', 'Alt+A EN ↔ VI', 'Wikipedia (Translate)', 'en.wikipedia.org'],
      ['📘', 'Strips fbclid/utm', 'Social Portal', 'facebook.com'],
      ['🐙', 'Open Source', 'GitHub Repositories', 'github.com'],
      ['🛡️', 'Offline Anti-Scam', 'Phishing Guard Test', 'Zero-Latency Shield'],
    ];
    cards.forEach((c, idx) => {
      if (!enCards[idx]) return;
      c.querySelector('.speed-tag').textContent = enCards[idx][1];
      c.querySelector('.speed-name').textContent = enCards[idx][2];
      c.querySelector('.speed-url').textContent = enCards[idx][3];
    });
  };

  window.__injectPromoOverlay = function() {
    if (document.getElementById('promo-overlay-root')) return;
    const style = document.createElement('style');
    style.textContent = \`
      #promo-cursor {
        position: fixed; left: -100px; top: -100px; width: 28px; height: 28px;
        z-index: 99999; pointer-events: none;
        filter: drop-shadow(0 6px 14px rgba(0,0,0,0.85));
      }
      #promo-ripple {
        position: fixed; left: -100px; top: -100px; width: 44px; height: 44px;
        margin-left: -22px; margin-top: -22px; border-radius: 50%;
        border: 3px solid #F5C518; background: rgba(245,197,24,0.22);
        z-index: 99998; pointer-events: none; opacity: 0; transform: scale(0.3);
      }
      #promo-caption {
        position: fixed; bottom: 26px; left: 50%; transform: translateX(-50%);
        z-index: 99990;
        background: linear-gradient(180deg, rgba(18,21,28,0.97) 0%, rgba(11,13,17,0.98) 100%);
        border: 2px solid #F5C518;
        border-radius: 16px;
        padding: 14px 28px;
        box-shadow: 0 22px 55px rgba(0,0,0,0.85);
        text-align: center;
        min-width: 640px;
        display: none;
      }
      #promo-caption .kicker {
        font-size: 11px; font-weight: 800; letter-spacing: 2px;
        color: #F5C518; text-transform: uppercase; margin-bottom: 4px;
      }
      #promo-caption .headline {
        font-size: 20px; font-weight: 800; color: #FFFFFF; letter-spacing: -0.2px;
      }
      #promo-fullscreen-card {
        position: fixed; inset: 0; z-index: 100000;
        background: radial-gradient(circle at 50% 25%, #231E0E 0%, #0B0D11 65%);
        display: none; flex-direction: column; align-items: center; justify-content: center;
        text-align: center; padding: 48px;
      }
    \`;
    document.head.appendChild(style);

    const root = document.createElement('div');
    root.id = 'promo-overlay-root';
    root.innerHTML = \`
      <div id="promo-ripple"></div>
      <div id="promo-cursor">
        <svg viewBox="0 0 28 28" fill="none">
          <path d="M4 3L13 24L16.5 15.5L25 12L4 3Z" fill="#F5C518" stroke="#0B0D11" stroke-width="2.2"/>
        </svg>
      </div>
      <div id="promo-caption">
        <div class="kicker" id="cap-kicker"></div>
        <div class="headline" id="cap-headline"></div>
      </div>
      <div id="promo-fullscreen-card"></div>
    \`;
    document.body.appendChild(root);
  };

  window.__updatePromoFrame = function(opts) {
    const cur = document.getElementById('promo-cursor');
    const rip = document.getElementById('promo-ripple');
    const cap = document.getElementById('promo-caption');
    const card = document.getElementById('promo-fullscreen-card');

    if (opts.cursor) {
      cur.style.left = opts.cursor.x + 'px';
      cur.style.top = opts.cursor.y + 'px';
      cur.style.display = 'block';
    } else {
      cur.style.display = 'none';
    }

    if (opts.ripple) {
      rip.style.left = opts.ripple.x + 'px';
      rip.style.top = opts.ripple.y + 'px';
      rip.style.opacity = String(1 - opts.ripple.p);
      rip.style.transform = 'scale(' + (0.35 + opts.ripple.p * 1.15) + ')';
    } else {
      rip.style.opacity = '0';
    }

    if (opts.caption) {
      cap.style.display = 'block';
      document.getElementById('cap-kicker').textContent = opts.caption.kicker;
      document.getElementById('cap-headline').textContent = opts.caption.headline;
    } else {
      cap.style.display = 'none';
    }

    if (opts.cardHtml) {
      card.style.display = 'flex';
      card.innerHTML = opts.cardHtml;
    } else {
      card.style.display = 'none';
    }
  };
`;

function lerpCursor(a, b, t) {
  const p = Math.max(0, Math.min(1, t));
  const ease = p * p * (3 - 2 * p);
  return {
    x: Math.round(a.x + (b.x - a.x) * ease),
    y: Math.round(a.y + (b.y - a.y) * ease),
  };
}

async function main() {
  console.log('1. Launching Headless Chrome CDP Studio...');
  const { proc, cdp } = await launchHeadlessChrome(9347);

  try {
    // STEP A: Brand Hero Banner (2400x1260) & CTA Banner (2400x640)
    console.log('2. Rendering Evergreen 3D Brand Banner (2400x1260) & CTA Banner (2400x640)...');
    await cdp.setViewport(2400, 1260, 1);
    await cdp.setHtml(BRAND_BANNER_HTML);
    await cdp.capturePng(path.join(MEDIA_DIR, 'banana_brand_banner.png'));

    await cdp.setViewport(2400, 640, 1);
    await cdp.setHtml(CTA_BANNER_HTML);
    await cdp.capturePng(path.join(MEDIA_DIR, 'banana_cta_banner.png'));

    // STEP B: 4 High-Res 100% English UI Screenshots (1440x900 @ 1.5x Retina -> 2160x1350)
    console.log('3. Capturing 4 High-Resolution 100% English UI Screenshots...');
    const shellHtml = extractShellHtml();
    await cdp.setViewport(1360, 850, 1.5);
    await cdp.setHtml(shellHtml);
    await cdp.eval(PROMO_STAGE_ENHANCER_JS);
    await cdp.eval('window.__setEnglishSpeedDial();');

    // Shot 1: Speed Dial
    await cdp.eval(`window.__bananaApplyState(${JSON.stringify(makeState({ deck_open: false }))}); window.__setEnglishSpeedDial();`);
    await sleep(100);
    await cdp.capturePng(path.join(SHOTS_DIR, '01-speed-dial-en.png'));

    // Shot 2: Multi-Account Containers Deck
    await cdp.eval(`window.__bananaApplyState(${JSON.stringify(makeState({ deck_open: true, deck_tab: 'containers' }))}); window.__setEnglishSpeedDial();`);
    await sleep(100);
    await cdp.capturePng(path.join(SHOTS_DIR, '02-multi-containers-en.png'));

    // Shot 3: Win32 RAM Trimmer & Hard Gaming RAM Cap
    await cdp.eval(`window.__bananaApplyState(${JSON.stringify(makeState({ deck_open: true, deck_tab: 'ram', memory: { rust_shell_mb: 2.4, total_working_set_mb: 71.4, process_count: 7, estimated_chrome_mb: 1640.0, saved_vs_chrome_mb: 1568.6, gaming_ram_cap_mb: 500, eco_qos_enabled: true } }))}); window.__setEnglishSpeedDial();`);
    await sleep(100);
    await cdp.capturePng(path.join(SHOTS_DIR, '03-ram-gaming-cap-en.png'));

    // Shot 4: Banana Shield (adblock-rust + Anti-Phishing)
    await cdp.eval(`window.__bananaApplyState(${JSON.stringify(makeState({ deck_open: true, deck_tab: 'shield' }))}); window.__setEnglishSpeedDial();`);
    await sleep(100);
    await cdp.capturePng(path.join(SHOTS_DIR, '04-banana-shield-en.png'));

    // Shot 5: Smart HTML5 Media Sniffer & 4-Thread IDM-Style Turbo Downloader + yt-dlp Bridge
    await cdp.eval(`window.__bananaApplyState(${JSON.stringify(makeState({ deck_open: true, deck_tab: 'media' }))}); window.__setEnglishSpeedDial();`);
    await sleep(100);
    await cdp.capturePng(path.join(SHOTS_DIR, '05-media-turbo-downloader-en.png'));

    // STEP C: Deterministic 1080p30 English Promotional Video (20 seconds = 600 frames)
    console.log('4. Rendering 1080p30 English Promotional Video (600 deterministic frames)...');
    const FPS = 30;
    const TOTAL_FRAMES = 600; // 20.0 seconds crisp, fast-paced trailer
    const silentMp4 = path.join(ROOT, 'scripts', '.tmp_frames', 'video_silent.mp4');
    const finalMp4 = path.join(MEDIA_DIR, 'banana_browser_promo.mp4');
    const finalGif = path.join(MEDIA_DIR, 'banana_browser_preview.gif');

    await cdp.setViewport(1280, 720, 1.5); // 1920x1080 exact Full HD output!
    await cdp.setHtml(shellHtml);
    await cdp.eval(PROMO_STAGE_ENHANCER_JS);
    await cdp.eval('window.__injectPromoOverlay(); window.__setEnglishSpeedDial();');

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
        '-crf', '20',
        '-pix_fmt', 'yuv420p',
        silentMp4,
      ],
      { stdio: ['pipe', 'ignore', 'ignore'] }
    );

    const introCard = `
      <div style="padding:10px 22px;border-radius:999px;background:rgba(245,197,24,0.14);border:1.5px solid #F5C518;color:#FDE047;font-weight:800;font-size:14px;letter-spacing:2px;margin-bottom:22px">
        🦀 BUILT IN PURE RUST · MIT OPEN SOURCE
      </div>
      <div style="font-size:66px;font-weight:900;letter-spacing:-2px;color:#FFFFFF;margin-bottom:14px">
        🍌 BANANA BROWSER
      </div>
      <div style="font-size:22px;color:#D1D5DB;max-width:820px;line-height:1.45;margin-bottom:32px">
        Ultra-Lightweight Desktop Web Browser with <strong style="color:#F5C518">Native adblock-rust</strong>, Single-Window <strong style="color:#34D399">Multi-Account Isolation</strong> &amp; <strong style="color:#60A5FA">0% GPU Audio Mode</strong>.
      </div>
      <div style="display:flex;gap:16px">
        <div style="background:#181C25;border:1px solid #363E52;padding:14px 24px;border-radius:12px;font-weight:800;font-size:18px"><span style="color:#F5C518">2.86 MB</span> Standalone .EXE</div>
        <div style="background:#181C25;border:1px solid #363E52;padding:14px 24px;border-radius:12px;font-weight:800;font-size:18px"><span style="color:#34D399">71.4 MB</span> Cold-Start RAM</div>
        <div style="background:#181C25;border:1px solid #363E52;padding:14px 24px;border-radius:12px;font-weight:800;font-size:18px"><span style="color:#60A5FA">-75% RAM</span> vs Chrome</div>
      </div>
    `;

    const outroCard = `
      <div style="font-size:54px;font-weight:900;letter-spacing:-1.5px;color:#F5C518;margin-bottom:12px">
        🍌 BANANA BROWSER
      </div>
      <div style="font-size:24px;font-weight:700;color:#FFFFFF;margin-bottom:26px">
        Browse Faster. Block Everything. Reclaim Your RAM.
      </div>
      <div style="display:grid;grid-template-columns:repeat(3,230px);gap:14px;margin-bottom:30px">
        <div style="background:#181C25;border:1px solid #F5C518;padding:16px;border-radius:12px">
          <div style="font-size:24px;font-weight:900;color:#F5C518">2.86 MB</div>
          <div style="font-size:12px;color:#9CA3AF;margin-top:4px">50x Smaller Binary</div>
        </div>
        <div style="background:#181C25;border:1px solid #10B981;padding:16px;border-radius:12px">
          <div style="font-size:24px;font-weight:900;color:#34D399">5 Profiles</div>
          <div style="font-size:12px;color:#9CA3AF;margin-top:4px">Isolated in 1 Window</div>
        </div>
        <div style="background:#181C25;border:1px solid #3B82F6;padding:16px;border-radius:12px">
          <div style="font-size:24px;font-weight:900;color:#60A5FA">MV3-Immune</div>
          <div style="font-size:12px;color:#9CA3AF;margin-top:4px">Brave adblock-rust Core</div>
        </div>
      </div>
      <div style="font-family:'Cascadia Mono',Consolas,monospace;font-size:17px;color:#FDE047;background:#151820;border:1px solid #2E364A;padding:12px 26px;border-radius:999px">
        github.com/duongbirken2510/Banana-Browser &nbsp;•&nbsp; MIT Open Source
      </div>
    `;

    let prevPhase = -1;
    for (let f = 0; f < TOTAL_FRAMES; f++) {
      const sec = f / FPS;
      let overlay = {};

      if (sec < 3.0) {
        // ACT 1: Intro Title Card (0 - 3s)
        if (prevPhase !== 1) {
          prevPhase = 1;
          await cdp.eval(`window.__bananaApplyState(${JSON.stringify(makeState({ deck_open: false }))}); window.__setEnglishSpeedDial();`);
        }
        overlay = { cardHtml: introCard };
      } else if (sec < 7.0) {
        // ACT 2: Speed Dial -> Multi-Account Isolated Containers (3 - 7s)
        const openDeck = sec >= 4.4;
        const phaseKey = openDeck ? 21 : 20;
        if (prevPhase !== phaseKey) {
          prevPhase = phaseKey;
          await cdp.eval(`window.__bananaApplyState(${JSON.stringify(makeState({ deck_open: openDeck, deck_tab: 'containers' }))}); window.__setEnglishSpeedDial();`);
        }
        const cur = sec < 4.4
          ? lerpCursor({ x: 640, y: 380 }, { x: 145, y: 21 }, (sec - 3.0) / 1.3)
          : lerpCursor({ x: 145, y: 21 }, { x: 420, y: 185 }, (sec - 4.4) / 1.6);
        const ripple = (sec >= 4.3 && sec <= 4.8) ? { x: 145, y: 21, p: (sec - 4.3) / 0.5 } : null;
        overlay = {
          cursor: cur,
          ripple,
          caption: {
            kicker: 'ADVANTAGE 01 · SINGLE-WINDOW MULTI-ACCOUNT ISOLATION',
            headline: 'Run 5 Isolated Store & Work Logins in 1 Window — Save 65% Multi-Profile RAM',
          },
        };
      } else if (sec < 11.2) {
        // ACT 3: Native adblock-rust & Anti-Phishing Shield (7 - 11.2s)
        const openShield = sec >= 8.0;
        const phaseKey = openShield ? 31 : 30;
        if (prevPhase !== phaseKey) {
          prevPhase = phaseKey;
          await cdp.eval(`window.__bananaApplyState(${JSON.stringify(makeState({ deck_open: openShield, deck_tab: 'shield' }))}); window.__setEnglishSpeedDial();`);
        }
        const cur = sec < 8.0
          ? lerpCursor({ x: 420, y: 185 }, { x: 878, y: 64 }, (sec - 7.0) / 0.95)
          : lerpCursor({ x: 878, y: 64 }, { x: 760, y: 205 }, (sec - 8.0) / 1.8);
        const ripple = (sec >= 7.9 && sec <= 8.4) ? { x: 878, y: 64, p: (sec - 7.9) / 0.5 } : null;
        overlay = {
          cursor: cur,
          ripple,
          caption: {
            kicker: 'ADVANTAGE 02 · MANIFEST V3-IMMUNE NATIVE ADBLOCK-RUST',
            headline: 'Blocks Ads, Trackers & Phishing at the COM Network Layer Before DOM Render',
          },
        };
      } else if (sec < 15.5) {
        // ACT 4: Win32 EmptyWorkingSet RAM Trimmer & Hard Gaming RAM Cap (11.2 - 15.5s)
        const trimmed = sec >= 13.4;
        const phaseKey = trimmed ? 41 : 40;
        if (prevPhase !== phaseKey) {
          prevPhase = phaseKey;
          const mem = trimmed
            ? { rust_shell_mb: 2.1, total_working_set_mb: 64.8, process_count: 7, estimated_chrome_mb: 1640.0, saved_vs_chrome_mb: 1575.2, gaming_ram_cap_mb: 500, eco_qos_enabled: true }
            : { rust_shell_mb: 2.4, total_working_set_mb: 71.4, process_count: 7, estimated_chrome_mb: 1640.0, saved_vs_chrome_mb: 1568.6, gaming_ram_cap_mb: 800, eco_qos_enabled: true };
          await cdp.eval(`window.__bananaApplyState(${JSON.stringify(makeState({ deck_open: true, deck_tab: 'ram', memory: mem }))}); window.__setEnglishSpeedDial();`);
          if (trimmed) {
            await cdp.eval(`window.__bananaShowToast("⚡ Hard Gaming Cap Set to 500 MB · Reclaimed Cold Pages -> 64.8 MB WorkingSet");`);
          }
        }
        const cur = sec < 13.4
          ? lerpCursor({ x: 760, y: 205 }, { x: 1055, y: 200 }, (sec - 11.2) / 1.8)
          : lerpCursor({ x: 1055, y: 200 }, { x: 710, y: 200 }, (sec - 13.4) / 1.5);
        const ripple = (sec >= 13.3 && sec <= 13.8) ? { x: 1055, y: 200, p: (sec - 13.3) / 0.5 } : null;
        overlay = {
          cursor: cur,
          ripple,
          caption: {
            kicker: 'ADVANTAGE 03 · WIN32 WORKINGSET TRIMMER & HARD GAMING RAM CAP',
            headline: '71.4 MB Cold RAM · EcoQoS Efficiency Cores · True 0-MB Background Tab Sleep',
          },
        };
      } else if (sec < 17.6) {
        // ACT 5: 0% GPU Audio-Only Video Mode & Built-In Bilingual Translate (15.5 - 17.6s)
        if (prevPhase !== 50) {
          prevPhase = 50;
          await cdp.eval(`window.__bananaApplyState(${JSON.stringify(makeState({ active_tab_id: 1, deck_open: false }))}); window.__setEnglishSpeedDial();`);
          await cdp.eval(`window.__bananaShowToast("🎧 Audio-Only 0% GPU Mode Active · Alt+A Inline Bilingual Translate Ready");`);
        }
        const cur = lerpCursor({ x: 710, y: 200 }, { x: 945, y: 64 }, (sec - 15.5) / 1.2);
        const ripple = (sec >= 16.5 && sec <= 17.0) ? { x: 945, y: 64, p: (sec - 16.5) / 0.5 } : null;
        overlay = {
          cursor: cur,
          ripple,
          caption: {
            kicker: 'ADVANTAGE 04 · 0% GPU YOUTUBE AUDIO MODE & ZERO-EXTENSION SUITE',
            headline: 'Background Music with 0% GPU Paint + Built-In PiP, Digest & Alt+A Translate',
          },
        };
      } else {
        // ACT 6: Open-Source Finale Card (17.6 - 20.0s)
        prevPhase = 60;
        overlay = { cardHtml: outroCard };
      }

      await cdp.eval(`window.__updatePromoFrame(${JSON.stringify(overlay)});`);
      const jpg = await cdp.captureJpegBuffer(90);
      const ok = ff.stdin.write(jpg);
      if (!ok) await new Promise((r) => ff.stdin.once('drain', r));
    }

    ff.stdin.end();
    await new Promise((resolve, reject) => {
      ff.on('close', (code) => (code === 0 ? resolve() : reject(new Error(`FFmpeg video exited ${code}`))));
    });

    // STEP D: Synthesize warm ambient stereo tech soundtrack & mux into faststart MP4
    console.log('5. Mixing stereo ambient soundtrack into 1080p MP4 & generating GitHub autoplay GIF...');
    execSync(
      `ffmpeg -y -i "${silentMp4}" -f lavfi -i "aevalsrc='0.07*sin(2*PI*110*t)+0.05*sin(2*PI*164.81*t)+0.04*sin(2*PI*220*t)+0.03*sin(2*PI*277.18*t)*(0.6+0.4*sin(2*PI*0.25*t))':s=44100:c=stereo:d=20" -af "afade=t=in:st=0:d=1.2,afade=t=out:st=18.3:d=1.7" -c:v copy -c:a aac -b:a 128k -shortest -movflags +faststart "${finalMp4}"`,
      { stdio: 'ignore' }
    );

    execSync(
      `ffmpeg -y -i "${finalMp4}" -vf "fps=10,scale=960:-1:flags=lanczos,split[s0][s1];[s0]palettegen=max_colors=128[p];[s1][p]paletteuse=dither=bayer" -loop 0 "${finalGif}"`,
      { stdio: 'ignore' }
    );

    try { fs.unlinkSync(silentMp4); } catch {}
    console.log('ALL PROMO MEDIA GENERATED SUCCESSFULLY!');
  } finally {
    cdp.close();
    proc.kill();
  }
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
