/**
 * Programmatic Multi-Resolution Windows .ICO (16, 32, 48, 64, 128, 256px PNG-in-ICO)
 * + 64x64 Raw RGBA Window Icon Generator via Headless Chrome CDP (Zero npm packages).
 */
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '..');
const ASSETS_DIR = path.join(ROOT, 'assets');
fs.mkdirSync(ASSETS_DIR, { recursive: true });

const CHROME_PATH = [
  'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe',
  'C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe',
  'C:\\Program Files\\Microsoft\\Edge\\Application\\msedge.exe',
].find((p) => fs.existsSync(p));

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

const ICON_SVG_HTML = (size) => `<!DOCTYPE html>
<html>
<head>
<meta charset="UTF-8">
<style>
  * { margin: 0; padding: 0; box-sizing: border-box; }
  html, body {
    width: ${size}px; height: ${size}px;
    background: transparent !important;
    overflow: hidden;
  }
  svg { width: 100%; height: 100%; display: block; }
</style>
</head>
<body>
<svg viewBox="0 0 256 256" fill="none" xmlns="http://www.w3.org/2000/svg">
  <defs>
    <linearGradient id="bg" x1="24" y1="16" x2="232" y2="240" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#252C3F"/>
      <stop offset="52%" stop-color="#121621"/>
      <stop offset="100%" stop-color="#090B10"/>
    </linearGradient>
    <linearGradient id="gold" x1="44" y1="32" x2="212" y2="224" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#FFF5AD"/>
      <stop offset="42%" stop-color="#F5C518"/>
      <stop offset="100%" stop-color="#C28200"/>
    </linearGradient>
    <radialGradient id="glow" cx="50%" cy="38%" r="55%">
      <stop offset="0%" stop-color="#F5C518" stop-opacity="0.28"/>
      <stop offset="100%" stop-color="#F5C518" stop-opacity="0"/>
    </radialGradient>
  </defs>
  <!-- Rounded Squircle Chassis -->
  <rect x="14" y="14" width="228" height="228" rx="56" fill="url(#bg)" stroke="url(#gold)" stroke-width="10"/>
  <rect x="22" y="22" width="212" height="212" rx="48" fill="url(#glow)"/>
  <!-- Shield Frame -->
  <path d="M128 42L196 72V126C196 171 166 202 128 216C90 202 60 171 60 126V72L128 42Z" fill="#0E121B" stroke="url(#gold)" stroke-width="10" stroke-linejoin="round"/>
  <!-- Aerodynamic Golden Banana Crescent -->
  <path d="M98 159C135 167 168 136 166 89C151 117 126 135 92 135C82 135 77 150 98 159Z" fill="url(#gold)"/>
  <circle cx="157" cy="79" r="8.5" fill="#FFF6B3"/>
</svg>
</body>
</html>`;

function packPngsIntoIco(entries) {
  // ICONDIR header (6 bytes): Reserved=0 (2B), Type=1 (2B), Count=N (2B)
  const count = entries.length;
  const headerSize = 6 + count * 16;
  const totalDataSize = entries.reduce((acc, e) => acc + e.png.length, 0);
  const out = Buffer.alloc(headerSize + totalDataSize);

  out.writeUInt16LE(0, 0);
  out.writeUInt16LE(1, 2);
  out.writeUInt16LE(count, 4);

  let dataOffset = headerSize;
  entries.forEach((e, idx) => {
    const entryOffset = 6 + idx * 16;
    out.writeUInt8(e.size >= 256 ? 0 : e.size, entryOffset + 0); // width (0 means 256)
    out.writeUInt8(e.size >= 256 ? 0 : e.size, entryOffset + 1); // height
    out.writeUInt8(0, entryOffset + 2); // palette colors
    out.writeUInt8(0, entryOffset + 3); // reserved
    out.writeUInt16LE(1, entryOffset + 4); // color planes
    out.writeUInt16LE(32, entryOffset + 6); // bits per pixel (RGBA 32)
    out.writeUInt32LE(e.png.length, entryOffset + 8); // size of PNG bytes
    out.writeUInt32LE(dataOffset, entryOffset + 12); // offset
    e.png.copy(out, dataOffset);
    dataOffset += e.png.length;
  });

  return out;
}

/**
 * Packs PNG buffers into a standard Apple Retina `.icns` container (Big-Endian FourCC chunks):
 * icp4 (16px), icp5 (32px), icp6 (64px), ic07 (128px), ic08 (256px), ic09 (512px), ic10 (1024px).
 */
function packPngsIntoIcns(entries) {
  const typeMap = {
    16: 'icp4',
    32: 'icp5',
    64: 'icp6',
    128: 'ic07',
    256: 'ic08',
    512: 'ic09',
    1024: 'ic10',
  };
  const valid = entries.filter((e) => typeMap[e.size]);
  const totalLen = 8 + valid.reduce((acc, e) => acc + 8 + e.png.length, 0);
  const out = Buffer.alloc(totalLen);
  out.write('icns', 0, 4, 'ascii');
  out.writeUInt32BE(totalLen, 4);

  let offset = 8;
  for (const e of valid) {
    const fourCC = typeMap[e.size];
    const chunkLen = 8 + e.png.length;
    out.write(fourCC, offset, 4, 'ascii');
    out.writeUInt32BE(chunkLen, offset + 4);
    e.png.copy(out, offset + 8);
    offset += chunkLen;
  }
  return out;
}

async function main() {
  const userDataDir = path.join(ROOT, 'scripts', '.tmp_frames', 'icon_profile');
  fs.mkdirSync(userDataDir, { recursive: true });
  const port = 9352;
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

  try {
    let wsUrl = null;
    for (let i = 0; i < 40; i++) {
      await sleep(180);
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
    if (!wsUrl) throw new Error('Could not connect to Chrome CDP for icon generation');

    const ws = new WebSocket(wsUrl);
    await new Promise((res, rej) => { ws.onopen = res; ws.onerror = rej; });
    let msgId = 0;
    const pending = new Map();
    ws.onmessage = (ev) => {
      const m = JSON.parse(ev.data);
      if (m.id && pending.has(m.id)) {
        const { res, rej } = pending.get(m.id);
        pending.delete(m.id);
        if (m.error) rej(new Error(m.error.message));
        else res(m.result);
      }
    };
    const send = (method, params = {}) =>
      new Promise((res, rej) => {
        const id = ++msgId;
        pending.set(id, { res, rej });
        ws.send(JSON.stringify({ id, method, params }));
      });

    await send('Page.enable');
    await send('Runtime.enable');
    await send('Emulation.setDefaultBackgroundColorOverride', {
      color: { r: 0, g: 0, b: 0, a: 0 },
    });

    const icoSizes = [16, 32, 48, 64, 128, 256];
    const allSizes = [16, 32, 48, 64, 128, 256, 512, 1024];
    const entries = [];
    let png64Base64 = null;

    for (const size of allSizes) {
      await send('Emulation.setDeviceMetricsOverride', {
        width: size,
        height: size,
        deviceScaleFactor: 1,
        mobile: false,
      });
      const { frameTree } = await send('Page.getFrameTree');
      await send('Page.setDocumentContent', {
        frameId: frameTree.frame.id,
        html: ICON_SVG_HTML(size),
      });
      await sleep(90);
      const { data } = await send('Page.captureScreenshot', {
        format: 'png',
        omitBackground: true,
      });
      if (size === 64) png64Base64 = data;
      if (size === 256) {
        fs.writeFileSync(path.join(ASSETS_DIR, 'banana_icon_256.png'), Buffer.from(data, 'base64'));
      }
      entries.push({ size, png: Buffer.from(data, 'base64') });
    }

    // Write multi-size Windows .ICO (16..256px)
    const icoEntries = entries.filter((e) => icoSizes.includes(e.size));
    const icoBuf = packPngsIntoIco(icoEntries);
    fs.writeFileSync(path.join(ASSETS_DIR, 'banana.ico'), icoBuf);

    // Write multi-size Apple Retina macOS .ICNS (16..1024px)
    const icnsBuf = packPngsIntoIcns(entries);
    fs.writeFileSync(path.join(ASSETS_DIR, 'BananaBrowser.icns'), icnsBuf);

    // Decode 64x64 PNG into raw RGBA bytes inside Chrome Canvas for tao::window::Icon::from_rgba
    const rgbaRes = await send('Runtime.evaluate', {
      expression: `(async () => {
        const img = new Image();
        img.src = "data:image/png;base64,${png64Base64}";
        await img.decode();
        const c = document.createElement('canvas');
        c.width = 64; c.height = 64;
        const ctx = c.getContext('2d');
        ctx.drawImage(img, 0, 0, 64, 64);
        const bytes = ctx.getImageData(0, 0, 64, 64).data;
        let bin = '';
        for (let i = 0; i < bytes.length; i++) bin += String.fromCharCode(bytes[i]);
        return btoa(bin);
      })()`,
      awaitPromise: true,
      returnByValue: true,
    });
    const rawRgba = Buffer.from(rgbaRes.result.value, 'base64');
    if (rawRgba.length !== 64 * 64 * 4) {
      throw new Error(`Expected 16384 RGBA bytes, got ${rawRgba.length}`);
    }
    fs.writeFileSync(path.join(ASSETS_DIR, 'icon_64.rgba'), rawRgba);

    ws.close();
    console.log(
      `Generated assets/banana.ico (${icoBuf.length} B), assets/BananaBrowser.icns (${icnsBuf.length} B), & assets/icon_64.rgba (${rawRgba.length} B)`
    );
  } finally {
    proc.kill();
    try { fs.rmSync(userDataDir, { recursive: true, force: true }); } catch {}
  }
}

main().catch((e) => {
  console.error(e);
  process.exit(1);
});
