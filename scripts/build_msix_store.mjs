/**
 * Banana Browser — Official Microsoft Store MSIX Packager & Store Listing Media Kit Generator
 *
 * Partner Center Identity:
 *   Package/Identity/Name                  = LETHAIBINHDUONG.BananaBrowser
 *   Package/Identity/Publisher             = CN=B311E479-B204-48F3-AA72-05664E15872E
 *   Package/Properties/PublisherDisplayName= LE THAI BINH DUONG
 *   Store ID                               = 9NZ64GDP0GJP
 */
import { spawn, execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '..');
const OUT_ROOT = path.join(ROOT, 'dist', 'microsoft-store');
const STAGE_DIR = path.join(OUT_ROOT, 'msix-stage');
const ASSETS_DIR = path.join(STAGE_DIR, 'Assets');
const LISTING_DIR = path.join(OUT_ROOT, 'store-listing-images');

const IDENTITY_NAME = 'LETHAIBINHDUONG.BananaBrowser';
const IDENTITY_PUBLISHER = 'CN=B311E479-B204-48F3-AA72-05664E15872E';
const PUBLISHER_DISPLAY = 'LE THAI BINH DUONG';
const STORE_ID = '9NZ64GDP0GJP';

const cargoToml = fs.readFileSync(path.join(ROOT, 'Cargo.toml'), 'utf8');
const cargoVerMatch = cargoToml.match(/^version\s*=\s*"(\d+\.\d+\.\d+)"/m);
const SEMVER = cargoVerMatch ? cargoVerMatch[1] : '0.6.2';
const MSIX_VERSION = `${SEMVER}.0`;
const MSIX_FILENAME = `BananaBrowser-${MSIX_VERSION}-x64.msix`;
const MSIX_OUT_PATH = path.join(OUT_ROOT, MSIX_FILENAME);

const MAKEAPPX_PATH = (() => {
  const kitsRoot = 'C:\\Program Files (x86)\\Windows Kits\\10\\bin';
  if (!fs.existsSync(kitsRoot)) throw new Error('Windows Kits 10 bin folder not found.');
  const versions = fs.readdirSync(kitsRoot).filter((d) => /^10\.0\./.test(d)).sort().reverse();
  for (const v of versions) {
    const candidate = path.join(kitsRoot, v, 'x64', 'makeappx.exe');
    if (fs.existsSync(candidate)) return candidate;
  }
  throw new Error('makeappx.exe (x64) not found in Windows Kits.');
})();

const CHROME_PATH = [
  'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe',
  'C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe',
  'C:\\Program Files\\Microsoft\\Edge\\Application\\msedge.exe',
].find((p) => fs.existsSync(p));

if (!CHROME_PATH) throw new Error('Chrome/Edge not found for CDP tile rendering.');

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

class CDPClient {
  constructor(wsUrl) {
    this.wsUrl = wsUrl;
    this.id = 0;
    this.pending = new Map();
  }
  async connect() {
    this.ws = new WebSocket(this.wsUrl);
    await new Promise((res, rej) => { this.ws.onopen = res; this.ws.onerror = rej; });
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
  async setViewport(width, height, deviceScaleFactor = 1, transparent = false) {
    await this.send('Emulation.setDeviceMetricsOverride', {
      width,
      height,
      deviceScaleFactor,
      mobile: false,
    });
    await this.send('Emulation.setDefaultBackgroundColorOverride', {
      color: transparent ? { r: 0, g: 0, b: 0, a: 0 } : { r: 23, g: 24, b: 28, a: 1 },
    });
  }
  async setHtml(html) {
    const { frameTree } = await this.send('Page.getFrameTree');
    await this.send('Page.setDocumentContent', { frameId: frameTree.frame.id, html });
    await sleep(90);
  }
  async eval(expression) {
    return this.send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true });
  }
  async capturePng(outFile, omitBackground = false) {
    const { data } = await this.send('Page.captureScreenshot', {
      format: 'png',
      omitBackground,
    });
    fs.writeFileSync(outFile, Buffer.from(data, 'base64'));
  }
  close() {
    try { this.ws.close(); } catch {}
  }
}

async function launchChrome(port = 9358) {
  const userDataDir = path.join(ROOT, 'scripts', '.tmp_frames', 'msix_chrome_profile');
  fs.mkdirSync(userDataDir, { recursive: true });
  const proc = spawn(
    CHROME_PATH,
    [
      '--headless=new',
      `--remote-debugging-port=${port}`,
      `--user-data-dir=${userDataDir}`,
      '--no-first-run',
      '--no-default-browser-check',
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
      const page = list.find((p) => p.type === 'page');
      if (page?.webSocketDebuggerUrl) { wsUrl = page.webSocketDebuggerUrl; break; }
    } catch {}
  }
  if (!wsUrl) { proc.kill(); throw new Error('Timed out waiting for Headless Chrome.'); }
  const cdp = new CDPClient(wsUrl);
  await cdp.connect();
  await cdp.send('Page.enable');
  await cdp.send('Runtime.enable');
  return { proc, cdp };
}

function buildSquareTileHtml(size, padRatio = 0.14) {
  const pad = Math.round(size * padRatio);
  const box = size - pad * 2;
  const radius = Math.round(box * 0.24);
  const svgSize = Math.round(box * 0.66);
  return `<!DOCTYPE html><html><head><style>
    * { box-sizing: border-box; margin: 0; padding: 0; }
    html, body {
      width: ${size}px; height: ${size}px; overflow: hidden;
      background: transparent;
      display: flex; align-items: center; justify-content: center;
    }
    .tile {
      width: ${box}px; height: ${box}px;
      border-radius: ${radius}px;
      background: linear-gradient(145deg, #252836 0%, #141720 60%, #0C0E14 100%);
      border: ${Math.max(1.5, size * 0.022)}px solid #F5C518;
      box-shadow: inset 0 2px ${Math.max(4, size * 0.06)}px rgba(255,243,161,0.28);
      display: flex; align-items: center; justify-content: center;
    }
  </style></head><body>
    <div class="tile">
      <svg width="${svgSize}" height="${svgSize}" viewBox="0 0 240 240" fill="none">
        <defs>
          <linearGradient id="g" x1="20" y1="20" x2="210" y2="220" gradientUnits="userSpaceOnUse">
            <stop offset="0%" stop-color="#FFF3A1"/>
            <stop offset="48%" stop-color="#F5C518"/>
            <stop offset="100%" stop-color="#C58605"/>
          </linearGradient>
        </defs>
        <path d="M120 18L202 54V118C202 171 167 208 120 225C73 208 38 171 38 118V54L120 18Z" fill="#171A24" stroke="url(#g)" stroke-width="12"/>
        <path d="M88 158C128 166 164 132 162 82C146 112 119 132 82 132C72 132 66 149 88 158Z" fill="url(#g)"/>
        <circle cx="152" cy="72" r="8" fill="#FFF3A1"/>
      </svg>
    </div>
  </body></html>`;
}

const WIDE_TILE_HTML = `<!DOCTYPE html><html><head><style>
  * { box-sizing: border-box; margin: 0; padding: 0; }
  body {
    width: 310px; height: 150px; overflow: hidden;
    background: linear-gradient(135deg, #161820 0%, #232634 100%);
    font-family: 'Segoe UI', system-ui, sans-serif;
    color: #F9FAFB;
    display: flex; align-items: center; justify-content: center; gap: 16px;
    padding: 0 22px;
  }
  .icon {
    width: 68px; height: 68px; border-radius: 17px;
    background: #141720; border: 2px solid #F5C518;
    display: flex; align-items: center; justify-content: center; flex-shrink: 0;
  }
  .title { font-size: 19px; font-weight: 800; letter-spacing: -0.3px; }
  .sub { font-size: 11px; color: #FDE047; font-weight: 600; margin-top: 3px; }
</style></head><body>
  <div class="icon">
    <svg width="44" height="44" viewBox="0 0 240 240" fill="none">
      <path d="M120 18L202 54V118C202 171 167 208 120 225C73 208 38 171 38 118V54L120 18Z" stroke="#F5C518" stroke-width="14"/>
      <path d="M88 158C128 166 164 132 162 82C146 112 119 132 82 132C72 132 66 149 88 158Z" fill="#F5C518"/>
    </svg>
  </div>
  <div>
    <div class="title">Banana Browser</div>
    <div class="sub">Fast Rust Web Browser</div>
  </div>
</body></html>`;

const POSTER_720x1080_HTML = `<!DOCTYPE html><html><head><style>
  * { box-sizing: border-box; margin: 0; padding: 0; }
  body {
    width: 720px; height: 1080px; overflow: hidden;
    background:
      radial-gradient(circle at 50% 28%, rgba(245,197,24,0.22) 0%, transparent 55%),
      linear-gradient(165deg, #0D1017 0%, #191D28 55%, #0B0D12 100%);
    font-family: 'Segoe UI', system-ui, sans-serif;
    color: #F9FAFB;
    display: flex; flex-direction: column; align-items: center; justify-content: center;
    text-align: center; padding: 64px 48px;
  }
  .badge {
    padding: 8px 18px; border-radius: 999px;
    background: rgba(245,197,24,0.14); border: 1.5px solid rgba(245,197,24,0.55);
    color: #FDE047; font-size: 14px; font-weight: 800; letter-spacing: 1.5px;
    text-transform: uppercase; margin-bottom: 42px;
  }
  .emblem {
    width: 240px; height: 240px; border-radius: 58px;
    background: linear-gradient(145deg, #252A3A, #11141D);
    border: 3px solid #F5C518;
    box-shadow: 0 32px 70px rgba(0,0,0,0.75), 0 0 60px rgba(245,197,24,0.18);
    display: flex; align-items: center; justify-content: center;
    margin-bottom: 44px;
  }
  h1 { font-size: 62px; font-weight: 900; letter-spacing: -1.8px; line-height: 1.05; margin-bottom: 16px; }
  .sub { font-size: 22px; color: #D1D5DB; line-height: 1.45; margin-bottom: 44px; max-width: 560px; }
  .pills { display: flex; flex-direction: column; gap: 14px; width: 100%; max-width: 480px; }
  .pill {
    padding: 16px 22px; border-radius: 16px;
    background: rgba(255,255,255,0.05); border: 1px solid rgba(255,255,255,0.12);
    font-size: 19px; font-weight: 700; color: #F3F4F6;
  }
  .pill span { color: #F5C518; }
</style></head><body>
  <div class="badge">RUST NATIVE DESKTOP BROWSER</div>
  <div class="emblem">
    <svg width="150" height="150" viewBox="0 0 240 240" fill="none">
      <path d="M120 18L202 54V118C202 171 167 208 120 225C73 208 38 171 38 118V54L120 18Z" fill="#151924" stroke="#F5C518" stroke-width="11"/>
      <path d="M88 158C128 166 164 132 162 82C146 112 119 132 82 132C72 132 66 149 88 158Z" fill="#F5C518"/>
      <circle cx="152" cy="72" r="8" fill="#FFF3A1"/>
    </svg>
  </div>
  <h1>Banana Browser</h1>
  <div class="sub">Fast, Ultra-Light Web Browser with Multi-Account Profiles &amp; Native Ad Protection</div>
  <div class="pills">
    <div class="pill"><span>71.4 MB</span> Cold-Start RAM</div>
    <div class="pill"><span>Multi-Account</span> Isolated Profiles</div>
    <div class="pill"><span>Native Shield</span> Ad &amp; Phishing Guard</div>
  </div>
</body></html>`;

const HERO_1920x1080_HTML = `<!DOCTYPE html><html><head><style>
  * { box-sizing: border-box; margin: 0; padding: 0; }
  body {
    width: 1920px; height: 1080px; overflow: hidden;
    background:
      radial-gradient(circle at 24% 48%, rgba(245,197,24,0.2) 0%, transparent 54%),
      linear-gradient(135deg, #0A0C11 0%, #151924 55%, #0B0D12 100%);
    font-family: 'Segoe UI', system-ui, sans-serif;
    color: #F9FAFB;
    display: flex; align-items: center; justify-content: space-between;
    padding: 0 130px;
  }
  .emblem {
    width: 380px; height: 380px; border-radius: 90px;
    background: linear-gradient(145deg, #252A3B, #11141E);
    border: 3px solid #F5C518;
    box-shadow: 0 38px 90px rgba(0,0,0,0.8), 0 0 80px rgba(245,197,24,0.18);
    display: flex; align-items: center; justify-content: center;
    flex-shrink: 0;
  }
  .col { flex: 1; margin-left: 96px; }
  .tag {
    display: inline-block; padding: 10px 22px; border-radius: 999px;
    background: rgba(245,197,24,0.14); border: 1.5px solid rgba(245,197,24,0.55);
    color: #FDE047; font-weight: 800; font-size: 20px; letter-spacing: 1.8px;
    margin-bottom: 26px;
  }
  h1 { font-size: 104px; font-weight: 900; letter-spacing: -2.8px; line-height: 1.0; margin-bottom: 20px; }
  .lead { font-size: 30px; color: #D1D5DB; margin-bottom: 44px; max-width: 1040px; line-height: 1.4; }
  .stats { display: flex; gap: 20px; }
  .stat {
    padding: 18px 28px; border-radius: 18px;
    background: #1B1F2B; border: 1.5px solid #2F364A;
    font-size: 24px; font-weight: 800;
  }
  .stat span { color: #F5C518; }
</style></head><body>
  <div class="emblem">
    <svg width="235" height="235" viewBox="0 0 240 240" fill="none">
      <path d="M120 18L202 54V118C202 171 167 208 120 225C73 208 38 171 38 118V54L120 18Z" fill="#151924" stroke="#F5C518" stroke-width="11"/>
      <path d="M88 158C128 166 164 132 162 82C146 112 119 132 82 132C72 132 66 149 88 158Z" fill="#F5C518"/>
      <circle cx="152" cy="72" r="8" fill="#FFF3A1"/>
    </svg>
  </div>
  <div class="col">
    <div class="tag">BUILT IN PURE RUST · WINDOWS 10 &amp; 11</div>
    <h1>Banana Browser</h1>
    <div class="lead">Ultra-lightweight frameless desktop browser with Multi-Account Isolated Profiles, Native Ad &amp; Phishing Shield, and 0% GPU Audio Mode.</div>
    <div class="stats">
      <div class="stat"><span>71.4 MB</span> Cold RAM</div>
      <div class="stat"><span>Multi-Account</span> 1 Window</div>
      <div class="stat"><span>0% Telemetry</span> Local-First</div>
    </div>
  </div>
</body></html>`;

function extractShellHtml() {
  const rs = fs.readFileSync(path.join(ROOT, 'src', 'ui_html.rs'), 'utf8');
  const startMarker = 'pub const SHELL_HTML: &str = r##"';
  const endMarker = '"##;';
  const s = rs.indexOf(startMarker);
  const e = rs.lastIndexOf(endMarker);
  if (s === -1 || e === -1) throw new Error('Could not extract SHELL_HTML from src/ui_html.rs');
  return rs.slice(s + startMarker.length, e);
}

function makeStoreSafeState(overrides = {}) {
  return {
    language: 'en',
    auto_check_updates: true,
    is_maximized: false,
    is_msix_store: true,
    tabs: [
      { id: 1, title: 'New Tab — Speed Dial', url: 'banana://newtab', favicon_url: '', container_id: 'personal', hibernated: false, audio_only: false, has_video: false },
      { id: 2, title: 'Merchant Portal — Store A', url: 'https://seller.example.com/store-a', favicon_url: '', container_id: 'shop1', hibernated: false, audio_only: false, has_video: false },
      { id: 3, title: 'Merchant Portal — Store B', url: 'https://seller.example.com/store-b', favicon_url: '', container_id: 'shop2', hibernated: false, audio_only: false, has_video: false },
      { id: 4, title: 'Rust Systems Documentation', url: 'https://doc.rust-lang.org/book/', favicon_url: '', container_id: 'work', hibernated: true, audio_only: false, has_video: false },
    ],
    active_tab_id: 1,
    default_container_id: 'personal',
    containers: [
      { id: 'personal', name_vi: 'Cá nhân', name_en: 'Personal', color: '#3B82F6', badge: 'P', icon: '', incognito: false, builtin_locked: true },
      { id: 'shop1', name_vi: 'Shop 1', name_en: 'Store A', color: '#10B981', badge: 'SA', icon: '', incognito: false, builtin_locked: false },
      { id: 'shop2', name_vi: 'Shop 2', name_en: 'Store B', color: '#F97316', badge: 'SB', icon: '', incognito: false, builtin_locked: false },
      { id: 'work', name_vi: 'Công việc', name_en: 'Work', color: '#A855F7', badge: 'W', icon: '', incognito: false, builtin_locked: false },
      { id: 'private', name_vi: 'Ẩn danh', name_en: 'Private', color: '#EF4444', badge: '', icon: '', incognito: true, builtin_locked: true },
    ],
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
        { kind: 'TRACKER', host: 'clarity.ms', url_preview: 'https://www.clarity.ms/tag/uet.js' },
        { kind: 'AD', host: 'securepubads.g.doubleclick.net', url_preview: 'https://securepubads.g.doubleclick.net/tag/js/gpt.js' },
        { kind: 'PHISHING', host: 'fake-banking-verify-login.example', url_preview: 'https://fake-banking-verify-login.example/auth' },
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
    update: {
      status: 'up_to_date',
      current_version: SEMVER,
      latest_version: SEMVER,
      release_url: 'https://github.com/duongbirken2510/Banana-Browser/releases',
      download_url: '',
      staged_exe_path: null,
      message_en: 'Managed by Microsoft Store.',
      message_vi: 'Cập nhật tự động qua Microsoft Store.',
    },
    media: {
      active_tab_media: [],
      jobs: [],
      active_downloads_count: 0,
      ytdlp_available: false,
      downloads_dir: 'C:\\Users\\User\\Downloads',
    },
    ...overrides,
  };
}

function buildAppxManifestXml() {
  return `<?xml version="1.0" encoding="utf-8"?>
<Package
  xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10"
  xmlns:uap="http://schemas.microsoft.com/appx/manifest/uap/windows10"
  xmlns:rescap="http://schemas.microsoft.com/appx/manifest/foundation/windows10/restrictedcapabilities"
  IgnorableNamespaces="uap rescap">

  <Identity
    Name="${IDENTITY_NAME}"
    Publisher="${IDENTITY_PUBLISHER}"
    Version="${MSIX_VERSION}"
    ProcessorArchitecture="x64" />

  <Properties>
    <DisplayName>Banana Browser</DisplayName>
    <PublisherDisplayName>${PUBLISHER_DISPLAY}</PublisherDisplayName>
    <Logo>Assets\\StoreLogo.png</Logo>
  </Properties>

  <Dependencies>
    <TargetDeviceFamily Name="Windows.Desktop" MinVersion="10.0.17763.0" MaxVersionTested="10.0.26100.0" />
  </Dependencies>

  <Resources>
    <Resource Language="en-us" />
  </Resources>

  <Applications>
    <Application
      Id="BananaBrowser"
      Executable="BananaBrowser.exe"
      EntryPoint="Windows.FullTrustApplication">
      <uap:VisualElements
        DisplayName="Banana Browser"
        Description="Ultra-lightweight Rust desktop web browser with Multi-Account Isolated Profiles, Native Ad &amp; Phishing Protection, and Memory Saver."
        BackgroundColor="#17181C"
        Square150x150Logo="Assets\\Square150x150Logo.png"
        Square44x44Logo="Assets\\Square44x44Logo.png">
        <uap:DefaultTile
          Wide310x150Logo="Assets\\Wide310x150Logo.png"
          Square71x71Logo="Assets\\SmallTile.png"
          Square310x310Logo="Assets\\LargeTile.png">
          <uap:ShowNameOnTiles>
            <uap:ShowOn Tile="square150x150Logo" />
            <uap:ShowOn Tile="wide310x150Logo" />
            <uap:ShowOn Tile="square310x310Logo" />
          </uap:ShowNameOnTiles>
        </uap:DefaultTile>
      </uap:VisualElements>
    </Application>
  </Applications>

  <Capabilities>
    <Capability Name="internetClient" />
    <rescap:Capability Name="runFullTrust" />
  </Capabilities>
</Package>
`;
}

async function main() {
  const releaseExe = path.join(ROOT, 'target', 'release', 'banana-browser.exe');
  if (!fs.existsSync(releaseExe)) {
    throw new Error('target/release/banana-browser.exe not found. Run cargo build --release first.');
  }

  fs.rmSync(STAGE_DIR, { recursive: true, force: true });
  fs.mkdirSync(ASSETS_DIR, { recursive: true });
  fs.mkdirSync(LISTING_DIR, { recursive: true });

  console.log('1. Copying release BananaBrowser.exe & writing AppxManifest.xml...');
  fs.copyFileSync(releaseExe, path.join(STAGE_DIR, 'BananaBrowser.exe'));
  fs.writeFileSync(path.join(STAGE_DIR, 'AppxManifest.xml'), buildAppxManifestXml(), 'utf8');

  console.log('2. Rendering pixel-exact MSIX visual tiles & Store Listing artwork via Headless Chrome...');
  const { proc, cdp } = await launchChrome(9359);
  try {
    const squareSpecs = [
      { file: path.join(ASSETS_DIR, 'StoreLogo.png'), size: 50, pad: 0.08 },
      { file: path.join(ASSETS_DIR, 'Square44x44Logo.png'), size: 44, pad: 0.08 },
      { file: path.join(ASSETS_DIR, 'SmallTile.png'), size: 71, pad: 0.12 },
      { file: path.join(ASSETS_DIR, 'Square150x150Logo.png'), size: 150, pad: 0.16 },
      { file: path.join(ASSETS_DIR, 'LargeTile.png'), size: 310, pad: 0.16 },
      { file: path.join(LISTING_DIR, '00-AppTileIcon-300x300.png'), size: 300, pad: 0.08 },
    ];
    for (const s of squareSpecs) {
      await cdp.setViewport(s.size, s.size, 1, true);
      await cdp.setHtml(buildSquareTileHtml(s.size, s.pad));
      await cdp.capturePng(s.file, true);
    }

    // Wide 310x150 tile
    await cdp.setViewport(310, 150, 1, false);
    await cdp.setHtml(WIDE_TILE_HTML);
    await cdp.capturePng(path.join(ASSETS_DIR, 'Wide310x150Logo.png'), false);

    // Partner Center Box Art Poster 720x1080 (2:3) & Hero 1920x1080 (16:9)
    await cdp.setViewport(720, 1080, 1, false);
    await cdp.setHtml(POSTER_720x1080_HTML);
    await cdp.capturePng(path.join(LISTING_DIR, '00-BoxArtPoster-720x1080.png'), false);

    await cdp.setViewport(1920, 1080, 1, false);
    await cdp.setHtml(HERO_1920x1080_HTML);
    await cdp.capturePng(path.join(LISTING_DIR, '00-PromoHero-1920x1080.png'), false);

    // 4 Store-Safe 1920x1080 Desktop Screenshots (100% policy-clean, MSIX mode enabled)
    const shellHtml = extractShellHtml();
    await cdp.setViewport(1280, 720, 1.5, false); // 1920x1080 crisp Retina output
    await cdp.setHtml(shellHtml);

    await cdp.eval(`window.__bananaApplyState(${JSON.stringify(makeStoreSafeState({ deck_open: false }))});`);
    await sleep(100);
    await cdp.capturePng(path.join(LISTING_DIR, '01-Desktop-SpeedDial-1920x1080.png'), false);

    await cdp.eval(`window.__bananaApplyState(${JSON.stringify(makeStoreSafeState({ deck_open: true, deck_tab: 'containers' }))});`);
    await sleep(100);
    await cdp.capturePng(path.join(LISTING_DIR, '02-Desktop-IsolatedProfiles-1920x1080.png'), false);

    await cdp.eval(`window.__bananaApplyState(${JSON.stringify(makeStoreSafeState({ deck_open: true, deck_tab: 'ram' }))});`);
    await sleep(100);
    await cdp.capturePng(path.join(LISTING_DIR, '03-Desktop-MemorySaver-1920x1080.png'), false);

    await cdp.eval(`window.__bananaApplyState(${JSON.stringify(makeStoreSafeState({ deck_open: true, deck_tab: 'shield' }))});`);
    await sleep(100);
    await cdp.capturePng(path.join(LISTING_DIR, '04-Desktop-PrivacyShield-1920x1080.png'), false);
  } finally {
    cdp.close();
    proc.kill();
  }

  console.log(`3. Packing MSIX with Windows SDK makeappx.exe -> ${MSIX_OUT_PATH}`);
  if (fs.existsSync(MSIX_OUT_PATH)) fs.unlinkSync(MSIX_OUT_PATH);
  execFileSync(MAKEAPPX_PATH, ['pack', '/d', STAGE_DIR, '/p', MSIX_OUT_PATH, '/o'], {
    stdio: 'inherit',
  });

  const stat = fs.statSync(MSIX_OUT_PATH);
  console.log(`SUCCESS! Packed ${MSIX_FILENAME} (${(stat.size / (1024 * 1024)).toFixed(2)} MB)`);
  console.log(`Store ID: ${STORE_ID} -> https://apps.microsoft.com/detail/${STORE_ID}`);
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
