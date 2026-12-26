/// Embedded zero-blur (0% GPU idle) HTML/CSS/JS shell for Banana Browser.
/// Defaults to 100% English (`en`) out of the box with instant persistent `EN <-> VI` switching,
/// plus a non-intrusive Silent GitHub Release Update Badge & 1-Click Self-Updater pane.
pub const SHELL_HTML: &str = r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<title>Banana Browser Shell</title>
<style>
  :root {
    --bg-void: #0B0D11;
    --bg-bar: #12151C;
    --bg-card: #181C25;
    --bg-elev: #1F2430;
    --bg-hover: #262C3A;
    --border: #262C3A;
    --border-strong: #363E52;
    --text-main: #F3F4F6;
    --text-muted: #9CA3AF;
    --text-dim: #6B7280;
    --banana: #F5C518;
    --banana-hover: #FFD43B;
    --banana-surface: #282312;
    --emerald: #10B981;
    --emerald-surface: #0F2922;
    --crimson: #EF4444;
    --purple: #A855F7;
    --mono: 'Cascadia Mono', 'JetBrains Mono', Consolas, monospace;
    --sans: 'Segoe UI Variable Text', 'Segoe UI', system-ui, -apple-system, sans-serif;
  }

  * { box-sizing: border-box; user-select: none; }
  html, body {
    margin: 0;
    padding: 0;
    width: 100%;
    height: 100%;
    overflow: hidden;
    background: var(--bg-void);
    color: var(--text-main);
    font-family: var(--sans);
    font-size: 13px;
  }

  /* Row 1: Clean Zen Tab Strip (38px) */
  .tab-row {
    height: 38px;
    display: flex;
    align-items: center;
    gap: 5px;
    padding: 0 10px;
    background: var(--bg-void);
    border-bottom: 1px solid #1B202B;
  }

  .container-Cycle-btn {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 26px;
    padding: 0 9px;
    border-radius: 6px;
    background: var(--bg-card);
    border: 1px solid var(--border);
    color: var(--text-main);
    font-size: 11.5px;
    font-weight: 600;
    cursor: pointer;
    white-space: nowrap;
    flex-shrink: 0;
  }
  .container-Cycle-btn:hover { background: var(--bg-hover); border-color: var(--border-strong); }
  .c-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    display: inline-block;
    flex-shrink: 0;
  }

  .tabs-strip {
    flex: 0 1 auto;
    max-width: calc(100vw - 230px);
    display: flex;
    align-items: center;
    gap: 4px;
    overflow-x: auto;
    scrollbar-width: none;
    padding: 2px 0;
  }
  .tabs-strip::-webkit-scrollbar { display: none; }

  .new-tab-btn {
    width: 26px;
    height: 26px;
    border-radius: 6px;
    border: 1px solid transparent;
    background: transparent;
    color: var(--text-muted);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    font-size: 16px;
    font-weight: 500;
    line-height: 1;
    flex-shrink: 0;
    transition: background 0.12s ease, color 0.12s ease;
  }
  .new-tab-btn:hover {
    background: var(--bg-card);
    border-color: var(--border);
    color: var(--text-main);
  }

  .tab-spacer { flex: 1; min-width: 8px; }

  .tab-item {
    position: relative;
    display: flex;
    align-items: center;
    gap: 6px;
    height: 28px;
    min-width: 124px;
    max-width: 210px;
    padding: 0 7px 0 9px;
    border-radius: 6px;
    background: transparent;
    border: 1px solid transparent;
    color: var(--text-muted);
    cursor: pointer;
    transition: background 0.12s ease, border-color 0.12s ease;
    flex-shrink: 0;
  }
  .tab-item:hover {
    background: #141821;
    color: var(--text-main);
  }
  .tab-item.active {
    background: var(--bg-card);
    border-color: var(--border-strong);
    color: var(--text-main);
    font-weight: 600;
  }
  .tab-item.hibernated {
    opacity: 0.72;
    border-style: dashed;
    border-color: #262D3D;
  }
  .tab-cbar {
    position: absolute;
    left: 8px;
    right: 8px;
    bottom: 0;
    height: 2px;
    border-radius: 2px;
  }
  .tab-title {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 12px;
  }
  .tab-badge {
    font-size: 10px;
    padding: 1px 4px;
    border-radius: 4px;
    background: var(--bg-elev);
    color: var(--banana);
    font-family: var(--mono);
  }
  .tab-close {
    width: 18px;
    height: 18px;
    border-radius: 4px;
    border: none;
    background: transparent;
    color: var(--text-dim);
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    font-size: 13px;
    line-height: 1;
    padding: 0;
  }
  .tab-close:hover {
    background: rgba(239, 68, 68, 0.2);
    color: #FCA5A5;
  }

  .icon-btn, .pill-btn {
    height: 28px;
    border-radius: 7px;
    border: 1px solid var(--border);
    background: var(--bg-card);
    color: var(--text-main);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 5px;
    padding: 0 9px;
    cursor: pointer;
    font-family: var(--sans);
    font-size: 12px;
    font-weight: 600;
    white-space: nowrap;
    transition: background 0.12s ease, border-color 0.12s ease;
  }
  .icon-btn { width: 28px; padding: 0; font-size: 14px; }
  .icon-btn:hover, .pill-btn:hover {
    background: var(--bg-hover);
    border-color: var(--border-strong);
  }
  .pill-btn.active-gold {
    background: var(--banana-surface);
    border-color: var(--banana);
    color: var(--banana);
  }
  .pill-btn.active-green {
    background: var(--emerald-surface);
    border-color: rgba(16, 185, 129, 0.5);
    color: #34D399;
  }
  .update-ready-pill {
    background: linear-gradient(180deg, #FFE054 0%, #F5C518 100%);
    border-color: #F5C518;
    color: #0B0D11 !important;
    font-weight: 800;
  }
  .update-ready-pill:hover {
    background: #FFD43B;
  }
  .undo-pill {
    background: #2A1F0D;
    border-color: var(--banana);
    color: var(--banana);
    font-family: var(--mono);
    font-size: 11px;
  }

  /* Row 2: Clean Zen Navigation & Unified Smart Omnibox (42px -> Total Top Chrome = 80px) */
  .nav-row {
    height: 42px;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 0 10px;
    background: var(--bg-bar);
    border-bottom: 1px solid var(--border);
  }

  .nav-ghost-btn {
    width: 28px;
    height: 28px;
    border-radius: 7px;
    border: 1px solid transparent;
    background: transparent;
    color: var(--text-muted);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    font-size: 14px;
    padding: 0;
    flex-shrink: 0;
    transition: background 0.12s ease, color 0.12s ease;
  }
  .nav-ghost-btn:hover {
    background: var(--bg-hover);
    color: var(--text-main);
  }

  .url-wrap {
    flex: 1;
    height: 31px;
    display: flex;
    align-items: center;
    gap: 6px;
    background: var(--bg-void);
    border: 1px solid #2A3142;
    border-radius: 8px;
    padding: 0 5px 0 7px;
    min-width: 180px;
    transition: border-color 0.12s ease;
  }
  .url-wrap:focus-within {
    border-color: var(--banana);
  }
  .omni-chip {
    height: 21px;
    padding: 0 7px;
    border-radius: 5px;
    border: 1px solid transparent;
    background: #171B24;
    color: var(--text-muted);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 4px;
    font-family: var(--sans);
    font-size: 11px;
    font-weight: 600;
    cursor: pointer;
    white-space: nowrap;
    flex-shrink: 0;
    transition: background 0.12s ease, border-color 0.12s ease, color 0.12s ease;
  }
  .omni-chip:hover {
    background: var(--bg-hover);
    color: var(--text-main);
  }
  .omni-chip.active-green {
    background: rgba(16, 185, 129, 0.13);
    border-color: rgba(16, 185, 129, 0.35);
    color: #34D399;
  }
  .omni-chip.active-gold {
    background: var(--banana-surface);
    border-color: rgba(245, 197, 24, 0.65);
    color: var(--banana);
  }
  .omni-chip.icon-only {
    padding: 0 5px;
    background: transparent;
  }
  .omni-chip.icon-only:hover {
    background: #1B202C;
  }
  #url-input {
    flex: 1;
    height: 100%;
    background: transparent;
    border: none;
    outline: none;
    color: var(--text-main);
    font-family: var(--sans);
    font-size: 12.5px;
    user-select: text;
    min-width: 80px;
  }
  #url-input::placeholder { color: var(--text-dim); }

  .mono-num {
    font-family: var(--mono);
    font-variant-numeric: tabular-nums;
  }

  /* Expandable Top Command Deck (224px height -> total 304px, zero HWND overlap) */
  .command-deck {
    display: none;
    height: 224px;
    background: #0F1219;
    border-bottom: 2px solid var(--banana);
    padding: 11px 15px;
    overflow-y: auto;
  }
  .command-deck.open { display: block; }

  .deck-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 10px;
    gap: 10px;
  }
  .deck-tabs { display: flex; gap: 6px; flex-wrap: wrap; }

  .deck-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(210px, 1fr));
    gap: 10px;
  }
  .deck-card {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: 9px;
    padding: 11px 13px;
  }
  .deck-card h4 {
    margin: 0 0 6px;
    font-size: 12px;
    color: var(--text-muted);
    font-weight: 600;
  }
  .big-metric {
    font-family: var(--mono);
    font-size: 20px;
    font-weight: 700;
    color: var(--text-main);
  }
  .sub-metric {
    font-size: 11px;
    color: var(--text-muted);
    margin-top: 3px;
  }

  .container-cards {
    display: grid;
    grid-template-columns: repeat(5, minmax(140px, 1fr));
    gap: 8px;
  }
  .c-card {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: 9px;
    padding: 10px 12px;
    cursor: pointer;
    transition: border-color 0.12s ease, background 0.12s ease;
  }
  .c-card:hover { background: var(--bg-hover); border-color: var(--banana); }
  .c-card-title { font-weight: 700; font-size: 13px; display: flex; align-items: center; gap: 6px; margin-bottom: 4px; }
  .c-card-desc { font-size: 11px; color: var(--text-muted); line-height: 1.35; }

  .log-list {
    max-height: 135px;
    overflow-y: auto;
    font-family: var(--mono);
    font-size: 11px;
    background: var(--bg-void);
    border: 1px solid var(--border);
    border-radius: 7px;
    padding: 6px 10px;
  }
  .log-row {
    display: flex;
    gap: 8px;
    padding: 3px 0;
    border-bottom: 1px solid #171B24;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  /* Full Canvas Area for banana://newtab and Hibernated 0MB Tab View */
  .canvas-stage {
    display: none;
    height: calc(100vh - 80px);
    overflow-y: auto;
    padding: 32px 24px;
    background: radial-gradient(circle at 50% 0%, #1C1A11 0%, #0B0D11 58%);
  }
  body.deck-open .canvas-stage {
    height: calc(100vh - 304px);
  }
  .canvas-stage.visible { display: flex; flex-direction: column; align-items: center; }

  .hero-box {
    width: 100%;
    max-width: 880px;
    margin-top: 8px;
  }
  .hero-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 18px;
    flex-wrap: wrap;
    gap: 12px;
  }
  .hero-title {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .hero-logo {
    width: 44px;
    height: 44px;
    border-radius: 12px;
    background: var(--banana-surface);
    border: 1px solid var(--banana);
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 24px;
  }
  .hero-title h1 { margin: 0; font-size: 22px; letter-spacing: -0.3px; }
  .hero-title p { margin: 3px 0 0; color: var(--text-muted); font-size: 13px; }

  .hero-search {
    display: flex;
    gap: 8px;
    margin-bottom: 22px;
  }
  .hero-search input {
    flex: 1;
    height: 44px;
    border-radius: 10px;
    border: 1px solid var(--border-strong);
    background: var(--bg-card);
    color: var(--text-main);
    padding: 0 16px;
    font-size: 14px;
    outline: none;
    user-select: text;
  }
  .hero-search input:focus { border-color: var(--banana); }
  .hero-go {
    height: 44px;
    padding: 0 20px;
    border-radius: 10px;
    border: none;
    background: var(--banana);
    color: #0B0D11;
    font-weight: 700;
    font-size: 13px;
    cursor: pointer;
    white-space: nowrap;
  }
  .hero-go:hover { background: var(--banana-hover); }

  .metrics-strip {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 10px;
    margin-bottom: 22px;
  }
  .m-tile {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: 10px;
    padding: 13px 14px;
  }
  .m-label { font-size: 11px; color: var(--text-muted); margin-bottom: 5px; }
  .m-val { font-family: var(--mono); font-size: 19px; font-weight: 700; }

  .speed-grid {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 10px;
  }
  .speed-card {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: 10px;
    padding: 13px 14px;
    cursor: pointer;
    transition: border-color 0.12s ease, transform 0.12s ease;
  }
  .speed-card:hover {
    border-color: var(--banana);
    background: var(--bg-elev);
  }
  .speed-top { display: flex; align-items: center; justify-content: space-between; margin-bottom: 6px; }
  .speed-icon { font-size: 20px; }
  .speed-tag { font-size: 10px; padding: 2px 6px; border-radius: 4px; background: var(--bg-void); color: var(--text-muted); font-family: var(--mono); }
  .speed-name { font-weight: 700; font-size: 13px; margin-bottom: 2px; }
  .speed-url { font-size: 11px; color: var(--text-dim); font-family: var(--mono); }

  .sleep-card {
    margin-top: 48px;
    max-width: 520px;
    width: 100%;
    background: var(--bg-card);
    border: 1px dashed var(--banana);
    border-radius: 14px;
    padding: 28px;
    text-align: center;
  }

  .toast-bar {
    position: fixed;
    top: 6px;
    right: 10px;
    z-index: 9999;
    background: #1B202D;
    border: 1px solid var(--banana);
    color: var(--text-main);
    padding: 4px 12px;
    border-radius: 6px;
    font-size: 11.5px;
    font-weight: 600;
    max-width: 440px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    pointer-events: none;
    display: none;
  }
</style>
</head>
<body>
  <!-- ROW 1: CLEAN ZEN TAB BAR (CONTAINER PICKER + TABS + ADJACENT '+' + CONDITIONAL UPDATE/UNDO) -->
  <div class="tab-row">
    <button class="container-Cycle-btn" id="container-picker-btn" onclick="sendCmd({type:'toggle_deck', tab:'containers'})" title="Switch or open isolated Multi-Account Container">
      <span class="c-dot" id="default-c-dot" style="background:#3B82F6"></span>
      <span id="default-c-name">Personal</span>
      <span style="color:var(--text-dim);font-size:9px">▾</span>
    </button>

    <div class="tabs-strip" id="tabs-strip"></div>

    <button class="new-tab-btn" onclick="sendCmd({type:'new_tab'})" id="btn-new-tab" title="New Tab (Ctrl+T)">+</button>

    <div class="tab-spacer"></div>

    <button class="pill-btn undo-pill" id="undo-btn" style="display:none;height:24px" onclick="sendCmd({type:'undo_close_tab'})"></button>

    <button class="pill-btn update-ready-pill" id="update-pill" style="display:none;height:24px;font-size:11px" onclick="sendCmd({type:'toggle_deck', tab:'updates'})" title="New Banana Browser release ready!">
      ⬆️ Update
    </button>
  </div>

  <!-- ROW 2: MINIMALIST NAVIGATION + UNIFIED SMART OMNIBOX + [RAM] + [MENU] -->
  <div class="nav-row">
    <button class="nav-ghost-btn" onclick="sendCmd({type:'nav_back'})" title="Back">←</button>
    <button class="nav-ghost-btn" onclick="sendCmd({type:'nav_forward'})" title="Forward">→</button>
    <button class="nav-ghost-btn" onclick="sendCmd({type:'nav_reload'})" title="Reload (F5)">↻</button>

    <div class="url-wrap">
      <button class="omni-chip active-green" id="shield-pill" onclick="sendCmd({type:'toggle_deck', tab:'shield'})" title="Banana Shield (Native adblock-rust + Anti-Phishing)">
        <span>🛡️</span>
        <span class="mono-num" id="shield-count">0</span>
      </button>

      <span class="c-dot" id="active-c-dot" style="background:#3B82F6" title="Active Tab Isolated Container"></span>
      <span id="active-c-label" style="display:none">Personal</span>

      <input id="url-input" type="text" spellcheck="false" autocomplete="off"
        placeholder="Search or enter web address..." />

      <!-- Contextual Smart Omnibox Chips: appear automatically ONLY when media/video is detected! -->
      <button class="omni-chip active-gold" id="media-pill" style="display:none" onclick="sendCmd({type:'toggle_deck', tab:'media'})" title="Detected Video / Audio — Click to Download">
        <span>⬇️</span>
        <span id="lbl-media" style="display:none">Media</span>
        <span class="mono-num" id="media-count">0</span>
      </button>

      <button class="omni-chip" id="audio-pill" style="display:none" onclick="sendCmd({type:'toggle_audio_only'})" title="Audio-Only Mode (0% GPU Video Paint)">
        <span>🎧</span>
        <span id="lbl-audio" style="display:none">0% GPU</span>
      </button>

      <button class="omni-chip icon-only" id="pip-pill" style="display:none" onclick="sendCmd({type:'trigger_pip'})" title="Picture-in-Picture Floating Video">
        <span>📺</span>
      </button>

      <button class="omni-chip icon-only" id="trans-omni-btn" onclick="sendCmd({type:'trigger_translate'})" title="Smart Bidirectional Bilingual Translate EN ↔ VI (Alt+A)">
        <span>🌐</span>
      </button>
    </div>

    <button class="pill-btn" id="ram-pill" style="height:28px;padding:0 9px;border-color:#2C3344" onclick="sendCmd({type:'toggle_deck', tab:'ram'})" title="Actual Physical RAM & Hard Gaming RAM Cap">
      <span style="color:var(--banana)">⚡</span>
      <span class="mono-num" id="ram-mb">-- MB</span>
    </button>

    <button class="icon-btn" id="menu-btn" style="height:28px;width:28px" onclick="sendCmd({type:'toggle_deck'})" title="Tools, Downloads, Shield & Settings">☰</button>
  </div>

  <!-- EXPANDABLE TOP COMMAND DECK (ZERO HWND OVERLAP) -->
  <div class="command-deck" id="command-deck">
    <div class="deck-header">
      <div class="deck-tabs">
        <button class="pill-btn" id="dtab-containers" onclick="switchDeckTab('containers')">🗂️ <span data-i18n="deck_containers">Containers</span></button>
        <button class="pill-btn" id="dtab-media" onclick="switchDeckTab('media')">⬇️ <span data-i18n="deck_media">Media Grabber</span></button>
        <button class="pill-btn" id="dtab-ram" onclick="switchDeckTab('ram')">⚡ <span data-i18n="deck_ram">RAM & Gaming</span></button>
        <button class="pill-btn" id="dtab-shield" onclick="switchDeckTab('shield')">🛡️ <span data-i18n="deck_shield">Shield</span></button>
        <button class="pill-btn" id="dtab-digest" onclick="switchDeckTab('digest')">✨ <span data-i18n="deck_digest">Digest</span></button>
        <button class="pill-btn" id="dtab-updates" onclick="switchDeckTab('updates')">🔄 <span data-i18n="deck_updates">Update</span></button>
      </div>
      <div style="display:flex;align-items:center;gap:5px;flex-shrink:0">
        <button class="pill-btn" style="height:26px;padding:0 8px" onclick="sendCmd({type:'navigate', url:'banana://newtab'})" title="Speed Dial Home">🏠</button>
        <button class="pill-btn" style="height:26px;padding:0 8px" onclick="sendCmd({type:'trigger_translate'})" title="Inline Bilingual Translate EN ↔ VI (Alt+A)">🌐 <span id="lbl-trans">Alt+A</span></button>
        <button class="pill-btn" style="height:26px;padding:0 8px" onclick="sendCmd({type:'extract_digest'})" title="Extract Instant Page Digest">✨ <span id="lbl-digest">Digest</span></button>
        <button class="pill-btn" style="height:26px;padding:0 8px" onclick="sendCmd({type:'hibernate_background_tabs'})" title="Hibernate background tabs to 0 MB">💤 <span id="lbl-sleep">0MB BG</span></button>
        <button class="pill-btn" style="height:26px;padding:0 8px" onclick="toggleLang()" id="lang-btn" title="Switch UI Language EN / VI">🇬🇧 EN</button>
        <button class="icon-btn" style="height:26px;width:26px" onclick="sendCmd({type:'close_deck'})" title="Close">✕</button>
      </div>
    </div>

    <!-- DECK PANE 1: MULTI-ACCOUNT CONTAINERS -->
    <div id="pane-containers" style="display:none">
      <div class="container-cards" id="container-cards-grid"></div>
    </div>

    <!-- DECK PANE 1B: MEDIA SNIFFER & 4-THREAD TURBO DOWNLOADER -->
    <div id="pane-media" style="display:none">
      <div style="display:grid;grid-template-columns: 1.05fr 1fr;gap:12px">
        <div class="deck-card">
          <div style="display:flex;align-items:center;justify-content:space-between;margin-bottom:7px;gap:6px">
            <span style="font-weight:700" data-i18n="media_detected_hdr">Detected Video / Audio on Tab</span>
            <div style="display:flex;gap:5px" id="ytdlp-controls"></div>
          </div>
          <div class="log-list" id="detected-media-list" style="max-height:92px;margin-bottom:7px"></div>
          <div style="display:flex;gap:6px">
            <input id="direct-dl-input" type="text" style="flex:1;height:28px;border-radius:6px;border:1px solid var(--border-strong);background:var(--bg-void);color:var(--text-main);padding:0 9px;font-size:12px;outline:none;user-select:text" placeholder="Paste direct MP4 / MP3 / ZIP / EXE URL for 4-Thread Turbo..." />
            <button class="pill-btn active-gold" onclick="submitDirectTurboDownload()">⚡ 4x Turbo</button>
          </div>
        </div>

        <div class="deck-card">
          <div style="display:flex;align-items:center;justify-content:space-between;margin-bottom:7px">
            <span style="font-weight:700" data-i18n="dl_queue_hdr">4-Thread Turbo Download Queue</span>
            <button class="pill-btn" onclick="sendCmd({type:'open_downloads_folder'})">📂 <span data-i18n="btn_open_dl">Downloads Folder</span></button>
          </div>
          <div class="log-list" id="download-jobs-list" style="max-height:126px"></div>
        </div>
      </div>
    </div>

    <!-- DECK PANE 2: RAM & GAMING OPTIMIZER -->
    <div id="pane-ram" style="display:none">
      <div class="deck-grid">
        <div class="deck-card">
          <h4 data-i18n="ram_actual">Actual Physical Browser RAM</h4>
          <div class="big-metric" id="deck-total-ram">-- MB</div>
          <div class="sub-metric" id="deck-rust-ram">Rust Native Host: -- MB · -- OS processes</div>
        </div>
        <div class="deck-card">
          <h4 data-i18n="ram_vs_chrome">Saved vs Chrome Multi-Profile</h4>
          <div class="big-metric" style="color:var(--emerald)" id="deck-saved-ram">-0 MB</div>
          <div class="sub-metric" id="deck-chrome-est">Equivalent Chrome Multi-Profile: -- MB</div>
        </div>
        <div class="deck-card">
          <h4 data-i18n="ram_actions">Instant Memory Reclamation</h4>
          <div style="display:flex;gap:6px;flex-wrap:wrap;margin-top:6px">
            <button class="pill-btn active-gold" onclick="sendCmd({type:'trim_memory'})">⚡ <span data-i18n="btn_trim">Trim WorkingSet Now</span></button>
            <button class="pill-btn" onclick="sendCmd({type:'hibernate_background_tabs'})">💤 <span data-i18n="btn_hib_bg">Sleep BG Tabs</span></button>
          </div>
          <div class="sub-metric" style="margin-top:8px">Win32 EmptyWorkingSet + EcoQoS E-Core</div>
        </div>
        <div class="deck-card">
          <h4 data-i18n="gaming_cap">Hard Gaming RAM Cap</h4>
          <div style="display:flex;gap:5px;flex-wrap:wrap;margin-top:6px" id="cap-buttons">
            <button class="pill-btn" id="cap-off-btn" data-cap="0" onclick="sendCmd({type:'set_ram_cap', mb:0})">Off</button>
            <button class="pill-btn" data-cap="500" onclick="sendCmd({type:'set_ram_cap', mb:500})">500 MB</button>
            <button class="pill-btn" data-cap="800" onclick="sendCmd({type:'set_ram_cap', mb:800})">800 MB</button>
            <button class="pill-btn" data-cap="1200" onclick="sendCmd({type:'set_ram_cap', mb:1200})">1.2 GB</button>
          </div>
          <div class="sub-metric" style="margin-top:8px" data-i18n="cap_hint">Auto-hibernates background tabs above limit</div>
        </div>
      </div>
    </div>

    <!-- DECK PANE 3: SHIELD (ADBLOCK-RUST + ANTI-PHISHING) -->
    <div id="pane-shield" style="display:none">
      <div style="display:grid;grid-template-columns: 290px 1fr;gap:12px">
        <div class="deck-card">
          <div style="display:flex;align-items:center;justify-content:space-between;margin-bottom:8px">
            <span style="font-weight:700" data-i18n="shield_status">Banana Shield Status</span>
            <button class="pill-btn active-green" id="btn-toggle-shield" onclick="sendCmd({type:'toggle_shield'})">ENABLED</button>
          </div>
          <div class="sub-metric" id="shield-summary-line">Rules: -- · Ads Blocked: 0 · Trackers: 0</div>
          <div class="sub-metric" id="shield-param-line" style="margin-top:4px">Trackers Stripped: 0 · Phishing Blocked: 0</div>
          <div style="margin-top:10px">
            <button class="pill-btn" id="btn-test-phishing" onclick="sendCmd({type:'navigate', url:'https://vietcombank-verify-login.com/login'})">🧪 Test Phishing Blocker</button>
          </div>
        </div>
        <div class="log-list" id="shield-logs">
          <div style="color:var(--text-dim)" id="shield-empty-msg">No ad or tracker requests blocked yet in this session. Open YouTube or a news site to watch Banana Shield work live!</div>
        </div>
      </div>
    </div>

    <!-- DECK PANE 4: QUICK PAGE DIGEST -->
    <div id="pane-digest" style="display:none">
      <div class="deck-card" id="digest-box">
        <h4 id="digest-title">Click "✨ Digest" on the toolbar while reading any article or webpage to extract key bullet points instantly (0 MB AI Extension).</h4>
        <div id="digest-bullets" style="font-size:12px;color:var(--text-main);line-height:1.55"></div>
      </div>
    </div>

    <!-- DECK PANE 5: SILENT GITHUB OTA SOFTWARE UPDATE -->
    <div id="pane-updates" style="display:none">
      <div class="deck-grid">
        <div class="deck-card">
          <h4 data-i18n="upd_current_lbl">Installed Version</h4>
          <div class="big-metric" id="upd-cur-ver">v0.2.0</div>
          <div class="sub-metric" data-i18n="upd_channel">Channel: GitHub Open-Source Releases (WinHTTP TLS 1.3)</div>
        </div>
        <div class="deck-card" style="grid-column: span 2">
          <h4 data-i18n="upd_status_lbl">Update Status</h4>
          <div style="font-weight:700;font-size:14px;color:var(--banana);margin-bottom:6px" id="upd-status-msg">Checking for updates...</div>
          <div style="display:flex;gap:8px;flex-wrap:wrap;margin-top:8px">
            <button class="pill-btn active-gold" id="btn-check-upd" onclick="sendCmd({type:'check_updates_now'})">🔄 <span data-i18n="btn_check_now">Check for Updates Now</span></button>
            <button class="pill-btn update-ready-pill" id="btn-apply-upd" style="display:none" onclick="sendCmd({type:'apply_update'})">⚡ <span data-i18n="btn_install_restart">Install & Restart (1s)</span></button>
            <button class="pill-btn" onclick="sendCmd({type:'open_releases_page'})">🌐 <span data-i18n="btn_view_gh">View GitHub Releases</span></button>
            <button class="pill-btn" onclick="sendCmd({type:'create_desktop_shortcut'})">📌 <span data-i18n="btn_pin_desktop">Create Desktop Icon</span></button>
            <button class="pill-btn" id="btn-auto-upd" onclick="sendCmd({type:'toggle_auto_update'})">Auto-Check: ON</button>
          </div>
        </div>
      </div>
    </div>
  </div>

  <!-- BUILT-IN ZERO-RENDERER CANVAS: NEWTAB & HIBERNATED TAB -->
  <div class="canvas-stage visible" id="newtab-stage">
    <div class="hero-box">
      <div class="hero-head">
        <div class="hero-title">
          <div class="hero-logo">🍌</div>
          <div>
            <h1>Banana Browser <span style="font-size:12px;color:var(--banana);font-family:var(--mono);font-weight:600">RUST NATIVE</span></h1>
            <p id="hero-sub">OS WebView2 Engine · Native Brave adblock-rust · Multi-Account Zero-Bloat Isolation</p>
          </div>
        </div>
        <div class="pill-btn" onclick="sendCmd({type:'toggle_deck', tab:'containers'})">
          <span data-i18n="isolated_space">Isolated Container:</span>
          <span class="c-dot" id="hero-c-dot" style="background:#3B82F6"></span>
          <strong id="hero-c-name">Personal</strong>
        </div>
      </div>

      <div class="hero-search">
        <input id="hero-search-input" type="text" placeholder="Search DuckDuckGo / Google or paste any YouTube, news, GitHub, or store URL..." />
        <button class="hero-go" onclick="submitHeroSearch()" id="hero-go-btn">Launch →</button>
      </div>

      <div class="metrics-strip">
        <div class="m-tile">
          <div class="m-label" data-i18n="tile_ram">Actual Browser RAM</div>
          <div class="m-val" style="color:var(--banana)" id="tile-ram">-- MB</div>
        </div>
        <div class="m-tile">
          <div class="m-label" data-i18n="tile_saved">RAM Saved vs Chrome</div>
          <div class="m-val" style="color:var(--emerald)" id="tile-saved">-- MB</div>
        </div>
        <div class="m-tile">
          <div class="m-label" data-i18n="tile_blocked">Ads & Trackers Blocked</div>
          <div class="m-val" id="tile-blocked">0</div>
        </div>
        <div class="m-tile">
          <div class="m-label" data-i18n="tile_containers">Isolated Containers Ready</div>
          <div class="m-val" id="tile-containers">5 Profiles</div>
        </div>
      </div>

      <div class="speed-grid" id="speed-grid"></div>
    </div>
  </div>

  <!-- HIBERNATED TAB STAGE (0 MB RENDERER) -->
  <div class="canvas-stage" id="hibernated-stage">
    <div class="sleep-card">
      <div style="font-size:38px;margin-bottom:10px">💤</div>
      <h2 style="margin:0 0 8px;color:var(--banana)" id="sleep-title">Tab Hibernated (0 MB Renderer RAM)</h2>
      <p style="color:var(--text-muted);font-size:13px;line-height:1.5;word-break:break-all" id="sleep-url"></p>
      <p style="color:var(--emerald);font-size:12px;margin-bottom:18px" id="sleep-desc">100% of this tab's V8/Blink memory has been returned to Windows while keeping your Container login session intact.</p>
      <button class="hero-go" id="sleep-wake-btn" onclick="sendCmd({type:'wake_active_tab'})">⚡ Wake This Tab Now</button>
    </div>
  </div>

  <div class="toast-bar" id="toast-bar"></div>

<script>
  let currentLang = 'en';
  let currentDeckTab = 'ram';
  let lastState = null;
  let undoTimer = null;
  let undoRemaining = 0;

  const SPEED_CARDS = {
    en: [
      { url: 'https://www.youtube.com', icon: '▶️', tag: 'GPU Decode · 0 Ads', name: 'YouTube 4K60', host: 'youtube.com' },
      { url: 'https://www.tiktok.com', icon: '🎵', tag: '1-Click Video Grab', name: 'TikTok Feed', host: 'tiktok.com' },
      { url: 'https://github.com/duongbirken2510/Banana-Browser', icon: '🐙', tag: 'MIT Open Source', name: 'Banana GitHub Repo', host: 'github.com' },
      { url: 'https://en.wikipedia.org/wiki/Rust_(programming_language)', icon: '🌐', tag: 'Try Alt+A EN↔VI', name: 'Wikipedia (Rust)', host: 'en.wikipedia.org' },
      { url: 'https://news.ycombinator.com', icon: '📰', tag: 'Tech & Startup', name: 'Hacker News', host: 'news.ycombinator.com' },
      { url: 'https://vnexpress.net', icon: '🛡️', tag: 'Live Adblock Test', name: 'News Portal Test', host: 'vnexpress.net' },
      { url: 'https://duckduckgo.com', icon: '🔍', tag: 'Private Search', name: 'DuckDuckGo', host: 'duckduckgo.com' },
      { url: 'https://vietcombank-verify-login.com/auth', icon: '🚨', tag: 'Offline Anti-Scam', name: 'Phishing Shield Demo', host: 'Zero-Latency Guard' }
    ],
    vi: [
      { url: 'https://www.youtube.com', icon: '▶️', tag: 'GPU Decode · 0 Ads', name: 'YouTube 4K60', host: 'youtube.com' },
      { url: 'https://www.tiktok.com', icon: '🎵', tag: 'Tự bắt Video MP4', name: 'TikTok Web', host: 'tiktok.com' },
      { url: 'https://vnexpress.net', icon: '📰', tag: 'Test ABPVN Shield', name: 'VnExpress', host: 'vnexpress.net' },
      { url: 'https://chat.zalo.me', icon: '💬', tag: 'Đa Nick Cô Lập', name: 'Zalo Web', host: 'chat.zalo.me' },
      { url: 'https://banhang.shopee.vn', icon: '🛍️', tag: 'Multi-Shop', name: 'Shopee Kênh Người Bán', host: 'banhang.shopee.vn' },
      { url: 'https://en.wikipedia.org/wiki/Rust_(programming_language)', icon: '🌐', tag: 'Thử Alt+A Song Ngữ', name: 'Wikipedia (Test Dịch)', host: 'en.wikipedia.org' },
      { url: 'https://www.facebook.com', icon: '📘', tag: 'Xóa mã fbclid', name: 'Facebook', host: 'facebook.com' },
      { url: 'https://vietcombank-verify-login.com/xac-minh', icon: '🚨', tag: 'ChongLuaDao Guard', name: 'Thử Cảnh Báo Phishing', host: 'Chặn < 0.01ms' }
    ]
  };

  const I18N = {
    en: {
      url_ph: 'Search or enter web address...',
      trans: 'Alt+A',
      digest: 'Digest',
      sleep: '0MB BG',
      deck_containers: 'Containers',
      deck_media: 'Media Grabber',
      deck_ram: 'RAM & Gaming',
      deck_shield: 'Shield',
      deck_digest: 'Digest',
      deck_updates: 'Update',
      close: 'Close',
      ram_actual: 'Actual Physical Browser RAM',
      ram_vs_chrome: 'Saved vs Chrome Multi-Profile',
      ram_actions: 'Instant Memory Reclamation',
      btn_trim: 'Trim WorkingSet Now',
      btn_hib_bg: 'Sleep BG Tabs',
      gaming_cap: 'Hard Gaming RAM Cap',
      cap_hint: 'Auto-hibernates background tabs above limit',
      shield_status: 'Banana Shield Status',
      isolated_space: 'Isolated Container:',
      hero_sub: 'OS WebView2 Engine · Native Brave adblock-rust · Multi-Account Zero-Bloat Isolation',
      hero_go: 'Launch →',
      tile_ram: 'Actual Browser RAM',
      tile_saved: 'RAM Saved vs Chrome',
      tile_blocked: 'Ads & Trackers Blocked',
      tile_containers: 'Isolated Containers Ready',
      undo_prefix: '↺ Undo close tab',
      upd_current_lbl: 'Installed Version',
      upd_channel: 'Channel: GitHub Open-Source Releases (WinHTTP TLS 1.3)',
      upd_status_lbl: 'Update Status',
      btn_check_now: 'Check for Updates Now',
      btn_install_restart: 'Install & Restart (1s)',
      btn_view_gh: 'View GitHub Releases',
      btn_pin_desktop: 'Create Desktop Icon',
      media_detected_hdr: 'Detected Video / Audio Streams',
      dl_queue_hdr: '4-Thread Turbo Download Queue',
      btn_open_dl: 'Downloads Folder',
      sleep_desc: "100% of this tab's V8/Blink memory has been returned to Windows while keeping your Container login session intact.",
      sleep_wake: '⚡ Wake This Tab Now',
      shield_empty: 'No ad or tracker requests blocked yet in this session. Open YouTube or a news site to watch Banana Shield work live!',
      digest_hint: 'Click "✨ Digest" on the toolbar while reading any article or webpage to extract key bullet points instantly (0 MB AI Extension).'
    },
    vi: {
      url_ph: 'Tìm kiếm hoặc nhập địa chỉ web...',
      trans: 'Alt+A',
      digest: 'Tóm tắt',
      sleep: 'Ngủ đông',
      deck_containers: 'Đa Tài Khoản',
      deck_media: 'Tải Video / Nhạc',
      deck_ram: 'Tối Ưu RAM',
      deck_shield: 'Shield',
      deck_digest: 'Tóm Tắt',
      deck_updates: 'Cập Nhật',
      close: 'Đóng',
      ram_actual: 'RAM Thực Tế Toàn Trình Duyệt',
      ram_vs_chrome: 'So Với Chrome (Cùng Số Tab & Profile)',
      ram_actions: 'Giải Phóng Bộ Nhớ Tức Thì',
      btn_trim: 'Dọn WorkingSet Ngay',
      btn_hib_bg: 'Ngủ Đông Tab Nền',
      gaming_cap: 'Khóa Trần RAM Khi Chơi Game / Stream',
      cap_hint: 'Tự động ngủ đông tab nền cũ khi vượt ngưỡng',
      shield_status: 'Trạng thái Banana Shield',
      isolated_space: 'Không gian Tab này:',
      hero_sub: 'Nhân WebView2 Hệ Thống · Chặn Quảng Cáo Brave adblock-rust · Đa Tài Khoản Cô Lập Siêu Nhẹ',
      hero_go: 'Truy cập ngay →',
      tile_ram: 'RAM Thực Tế Đang Dùng',
      tile_saved: 'RAM Tiết Kiệm So Với Chrome',
      tile_blocked: 'Quảng Cáo & Tracker Đã Cắt',
      tile_containers: 'Container Cô Lập Sẵn Sàng',
      undo_prefix: '↺ Hoàn tác đóng tab',
      upd_current_lbl: 'Phiên Bản Đang Chạy',
      upd_channel: 'Kênh: GitHub Open-Source Releases (WinHTTP TLS 1.3)',
      upd_status_lbl: 'Trạng Thái Cập Nhật',
      btn_check_now: 'Kiểm Tra Bản Mới Ngay',
      btn_install_restart: 'Cập Nhật & Khởi Động Lại (1s)',
      btn_view_gh: 'Xem Trang GitHub Releases',
      btn_pin_desktop: 'Tạo Icon Màn Hình Desktop',
      media_detected_hdr: 'Luồng Video / Nhạc Phát Hiện Trên Tab',
      dl_queue_hdr: 'Tiến Trình Tải Đa Luồng (4x IDM)',
      btn_open_dl: 'Mở Thư Mục Tải Về',
      sleep_desc: 'Toàn bộ bộ nhớ V8/Blink của tab này đã được trả lại 100% cho Windows nhưng phiên đăng nhập Container vẫn được giữ nguyên.',
      sleep_wake: '⚡ Đánh thức Tab này ngay',
      shield_empty: 'Chưa có request quảng cáo/tracker nào bị chặn trong phiên này. Hãy thử mở VnExpress hoặc YouTube!',
      digest_hint: 'Nhấn nút "✨ Tóm tắt" trên thanh công cụ khi đang mở bài báo hoặc trang web để rút trích ý chính tức thì (0 MB AI Extension).'
    }
  };

  function renderSpeedCards() {
    const grid = document.getElementById('speed-grid');
    const list = SPEED_CARDS[currentLang] || SPEED_CARDS.en;
    grid.innerHTML = list.map(item => `
      <div class="speed-card" onclick="openQuick('${item.url}')">
        <div class="speed-top"><span class="speed-icon">${item.icon}</span><span class="speed-tag">${item.tag}</span></div>
        <div class="speed-name">${item.name}</div>
        <div class="speed-url">${item.host}</div>
      </div>
    `).join('');
  }

  function sendCmd(payload) {
    if (window.ipc) {
      window.ipc.postMessage(JSON.stringify(payload));
    }
  }

  function openQuick(url) {
    sendCmd({ type: 'navigate', url });
  }

  function submitHeroSearch() {
    const val = document.getElementById('hero-search-input').value.trim();
    if (val) {
      sendCmd({ type: 'navigate', url: val });
      document.getElementById('hero-search-input').value = '';
    }
  }

  document.getElementById('url-input').addEventListener('keydown', (e) => {
    if (e.key === 'Enter') {
      const val = e.target.value.trim();
      if (val) {
        sendCmd({ type: 'navigate', url: val });
        e.target.blur();
      }
    } else if (e.key === 'Escape') {
      if (lastState) e.target.value = lastState.active_url || '';
      e.target.blur();
    }
  });

  document.getElementById('hero-search-input').addEventListener('keydown', (e) => {
    if (e.key === 'Enter') submitHeroSearch();
  });

  window.addEventListener('keydown', (e) => {
    if (e.ctrlKey && (e.key === 't' || e.key === 'T')) {
      e.preventDefault();
      sendCmd({ type: 'new_tab' });
    } else if (e.ctrlKey && (e.key === 'w' || e.key === 'W')) {
      e.preventDefault();
      if (lastState) sendCmd({ type: 'close_tab', id: lastState.active_tab_id });
    } else if (e.ctrlKey && (e.key === 'l' || e.key === 'L')) {
      e.preventDefault();
      const inp = document.getElementById('url-input');
      inp.focus();
      inp.select();
    }
  });

  function toggleLang() {
    const next = currentLang === 'en' ? 'vi' : 'en';
    currentLang = next;
    applyI18n();
    sendCmd({ type: 'set_language', lang: next });
  }

  function applyI18n() {
    const isEn = currentLang === 'en';
    const dict = I18N[currentLang] || I18N.en;
    document.documentElement.lang = currentLang;
    document.getElementById('lang-btn').textContent = isEn ? '🇬🇧 EN' : '🇻🇳 VI';
    document.getElementById('url-input').placeholder = dict.url_ph;
    document.getElementById('lbl-trans').textContent = dict.trans;
    document.getElementById('lbl-digest').textContent = dict.digest;
    document.getElementById('lbl-sleep').textContent = dict.sleep;
    document.getElementById('hero-sub').textContent = dict.hero_sub;
    document.getElementById('hero-go-btn').textContent = dict.hero_go;
    document.getElementById('cap-off-btn').textContent = isEn ? 'Off' : 'Tắt';
    document.getElementById('btn-test-phishing').textContent = isEn ? '🧪 Test Phishing Blocker' : '🧪 Thử chặn Web Lừa Đảo';
    document.getElementById('sleep-desc').textContent = dict.sleep_desc;
    document.getElementById('sleep-wake-btn').textContent = dict.sleep_wake;
    const emptyLog = document.getElementById('shield-empty-msg');
    if (emptyLog) emptyLog.textContent = dict.shield_empty;
    if (!document.getElementById('digest-bullets').innerHTML.trim()) {
      document.getElementById('digest-title').textContent = dict.digest_hint;
    }
    document.getElementById('hero-search-input').placeholder = isEn
      ? 'Search DuckDuckGo / Google or paste any YouTube, news, GitHub, or store URL...'
      : 'Tìm kiếm DuckDuckGo / Google hoặc dán link YouTube, báo chí, Shopee, Zalo...';
    document.querySelectorAll('[data-i18n]').forEach(el => {
      const k = el.getAttribute('data-i18n');
      if (dict[k]) el.textContent = dict[k];
    });
    renderSpeedCards();
  }

  function submitDirectTurboDownload() {
    const inp = document.getElementById('direct-dl-input');
    const url = (inp.value || '').trim();
    if (url) {
      sendCmd({ type: 'start_media_download', url, title: null });
      inp.value = '';
    }
  }

  document.getElementById('direct-dl-input').addEventListener('keydown', (e) => {
    if (e.key === 'Enter') submitDirectTurboDownload();
  });

  function switchDeckTab(tab) {
    currentDeckTab = tab;
    ['containers', 'media', 'ram', 'shield', 'digest', 'updates'].forEach(t => {
      document.getElementById('pane-' + t).style.display = (t === tab) ? 'block' : 'none';
      document.getElementById('dtab-' + t).classList.toggle('active-gold', t === tab);
    });
  }

  window.__bananaFocusUrl = function() {
    const inp = document.getElementById('url-input');
    inp.focus();
    inp.select();
  };

  window.__bananaShowToast = function(msg) {
    const bar = document.getElementById('toast-bar');
    bar.textContent = msg;
    bar.style.display = 'block';
    clearTimeout(window.__toastTimer);
    window.__toastTimer = setTimeout(() => { bar.style.display = 'none'; }, 3600);
  };

  window.__bananaTriggerUndoCountdown = function() {
    clearInterval(undoTimer);
    undoRemaining = 5;
    const btn = document.getElementById('undo-btn');
    const render = () => {
      btn.textContent = `${I18N[currentLang].undo_prefix} (${undoRemaining}s)`;
      btn.style.display = 'inline-flex';
    };
    render();
    undoTimer = setInterval(() => {
      undoRemaining -= 1;
      if (undoRemaining <= 0) {
        clearInterval(undoTimer);
        btn.style.display = 'none';
      } else {
        render();
      }
    }, 1000);
  };

  window.__bananaShowDigest = function(digest) {
    const isEn = currentLang === 'en';
    switchDeckTab('digest');
    document.getElementById('digest-title').textContent = isEn
      ? `📄 ${digest.title} (~${digest.read_minutes} min read · ${digest.word_count} words)`
      : `📄 ${digest.title} (~${digest.read_minutes} phút đọc · ${digest.word_count} từ)`;
    const box = document.getElementById('digest-bullets');
    box.innerHTML = '';
    if (!digest.bullets || digest.bullets.length === 0) {
      box.textContent = isEn
        ? 'This page contains minimal article text or is an interactive web application.'
        : 'Trang này ít văn bản hoặc là ứng dụng tương tác.';
      return;
    }
    const ul = document.createElement('ul');
    ul.style.margin = '4px 0 0';
    ul.style.paddingLeft = '18px';
    digest.bullets.forEach(b => {
      const li = document.createElement('li');
      li.style.marginBottom = '4px';
      li.textContent = b;
      ul.appendChild(li);
    });
    box.appendChild(ul);
  };

  window.__bananaApplyState = function(state) {
    lastState = state;
    if (state.language && state.language !== currentLang) {
      currentLang = state.language;
      applyI18n();
    }
    const isEn = currentLang === 'en';

    // Deck visibility
    const deck = document.getElementById('command-deck');
    deck.classList.toggle('open', state.deck_open);
    document.body.classList.toggle('deck-open', state.deck_open);
    const menuBtn = document.getElementById('menu-btn');
    if (menuBtn) menuBtn.classList.toggle('active-gold', state.deck_open);
    if (state.deck_tab) switchDeckTab(state.deck_tab);

    // Default container button (Clean Zen compact label)
    const defC = state.containers.find(c => c.id === state.default_container_id) || state.containers[0];
    document.getElementById('default-c-dot').style.background = defC.color;
    document.getElementById('default-c-name').textContent = isEn ? defC.name_en : defC.name_vi;

    // Render Tab Strip
    const strip = document.getElementById('tabs-strip');
    strip.innerHTML = '';
    state.tabs.forEach(t => {
      const c = state.containers.find(x => x.id === t.container_id) || defC;
      const div = document.createElement('div');
      div.className = 'tab-item' + (t.id === state.active_tab_id ? ' active' : '') + (t.hibernated ? ' hibernated' : '');
      div.onclick = () => sendCmd({ type: 'switch_tab', id: t.id });

      const dot = document.createElement('span');
      dot.className = 'c-dot';
      dot.style.background = c.color;
      div.appendChild(dot);

      const title = document.createElement('span');
      title.className = 'tab-title';
      const fallbackTitle = isEn ? 'New Tab' : 'Tab mới';
      title.textContent = (t.hibernated ? '💤 ' : (t.audio_only ? '🎧 ' : '')) + (t.title || fallbackTitle);
      div.appendChild(title);

      if (t.hibernated) {
        const b = document.createElement('span');
        b.className = 'tab-badge';
        b.textContent = '0MB';
        div.appendChild(b);
      }

      const closeBtn = document.createElement('button');
      closeBtn.className = 'tab-close';
      closeBtn.textContent = '×';
      closeBtn.onclick = (ev) => {
        ev.stopPropagation();
        sendCmd({ type: 'close_tab', id: t.id });
      };
      div.appendChild(closeBtn);

      const bar = document.createElement('div');
      bar.className = 'tab-cbar';
      bar.style.background = c.color;
      div.appendChild(bar);

      strip.appendChild(div);
    });

    // Active tab URL & Contextual Omnibox Icons (Dirty-state protected!)
    const activeTab = state.tabs.find(t => t.id === state.active_tab_id);
    if (activeTab) {
      const actC = state.containers.find(x => x.id === activeTab.container_id) || defC;
      const actDot = document.getElementById('active-c-dot');
      actDot.style.background = actC.color;
      actDot.title = `${actC.icon} ${isEn ? actC.name_en : actC.name_vi}`;
      document.getElementById('active-c-label').textContent = isEn ? actC.name_en : actC.name_vi;
      document.getElementById('hero-c-dot').style.background = actC.color;
      document.getElementById('hero-c-name').textContent = `${actC.icon} ${isEn ? actC.name_en : actC.name_vi}`;

      const urlInput = document.getElementById('url-input');
      if (document.activeElement !== urlInput) {
        urlInput.value = activeTab.url === 'banana://newtab' ? '' : activeTab.url;
      }

      const showVideoControls = !!activeTab.has_video || !!activeTab.audio_only;
      const audioPill = document.getElementById('audio-pill');
      const lblAudio = document.getElementById('lbl-audio');
      const pipPill = document.getElementById('pip-pill');
      audioPill.style.display = showVideoControls ? 'inline-flex' : 'none';
      audioPill.classList.toggle('active-gold', !!activeTab.audio_only);
      if (lblAudio) lblAudio.style.display = activeTab.audio_only ? 'inline' : 'none';
      if (pipPill) pipPill.style.display = activeTab.has_video ? 'inline-flex' : 'none';

      const isNewTab = activeTab.url === 'banana://newtab' && !activeTab.hibernated;
      const isHib = !!activeTab.hibernated;
      document.getElementById('newtab-stage').classList.toggle('visible', isNewTab);
      document.getElementById('hibernated-stage').classList.toggle('visible', isHib);
      if (isHib) {
        document.getElementById('sleep-title').textContent = isEn
          ? `💤 ${activeTab.title} (0 MB RAM)`
          : `💤 ${activeTab.title} (0 MB RAM)`;
        document.getElementById('sleep-url').textContent = activeTab.url;
      }
    }

    // Shield metrics
    const totalBlocked = state.shield.blocked_ads + state.shield.blocked_trackers + state.shield.blocked_phishing;
    document.getElementById('shield-count').textContent = totalBlocked;
    document.getElementById('shield-pill').classList.toggle('active-green', state.shield.enabled);
    document.getElementById('tile-blocked').textContent = totalBlocked;
    const shieldToggle = document.getElementById('btn-toggle-shield');
    shieldToggle.textContent = state.shield.enabled ? (isEn ? 'ENABLED' : 'BẬT') : (isEn ? 'PAUSED' : 'TẮT');
    shieldToggle.classList.toggle('active-green', state.shield.enabled);
    document.getElementById('shield-summary-line').textContent = isEn
      ? `Rules: ${state.shield.rules_loaded} · Ads Blocked: ${state.shield.blocked_ads} · Trackers: ${state.shield.blocked_trackers}`
      : `Luật lọc: ${state.shield.rules_loaded} · Quảng cáo: ${state.shield.blocked_ads} · Tracker: ${state.shield.blocked_trackers}`;
    document.getElementById('shield-param-line').textContent = isEn
      ? `Trackers Stripped: ${state.shield.stripped_params} · Phishing Blocked: ${state.shield.blocked_phishing} · Data Saved ~${state.shield.estimated_saved_mb} MB`
      : `Mã utm/fbclid đã xóa: ${state.shield.stripped_params} · Web lừa đảo chặn: ${state.shield.blocked_phishing} · Tiết kiệm ~${state.shield.estimated_saved_mb} MB`;

    const logBox = document.getElementById('shield-logs');
    if (state.shield.recent_logs && state.shield.recent_logs.length > 0) {
      logBox.innerHTML = state.shield.recent_logs.map(item => {
        const col = item.kind === 'PHISHING' ? '#F87171' : (item.kind === 'AD' ? '#F5C518' : '#34D399');
        return `<div class="log-row"><span style="color:${col};font-weight:700">[${item.kind}]</span><span style="color:#E5E7EB">${item.host}</span><span style="color:#6B7280">${item.url_preview}</span></div>`;
      }).join('');
    }

    // Memory telemetry
    const mem = state.memory;
    document.getElementById('ram-mb').textContent = `${mem.total_working_set_mb} MB`;
    document.getElementById('tile-ram').textContent = `${mem.total_working_set_mb} MB`;
    document.getElementById('tile-saved').textContent = `-${mem.saved_vs_chrome_mb} MB`;
    document.getElementById('deck-total-ram').textContent = `${mem.total_working_set_mb} MB`;
    document.getElementById('deck-rust-ram').textContent = isEn
      ? `Rust Native Host: ${mem.rust_shell_mb} MB · ${mem.process_count} OS processes`
      : `Vỏ Rust: ${mem.rust_shell_mb} MB · ${mem.process_count} tiến trình`;
    document.getElementById('deck-saved-ram').textContent = `-${mem.saved_vs_chrome_mb} MB`;
    document.getElementById('deck-chrome-est').textContent = isEn
      ? `Equivalent Chrome Multi-Profile: ~${mem.estimated_chrome_mb} MB`
      : `Chrome tương đương: ~${mem.estimated_chrome_mb} MB`;

    document.querySelectorAll('#cap-buttons button').forEach(btn => {
      const val = Number(btn.getAttribute('data-cap'));
      btn.classList.toggle('active-gold', val === mem.gaming_ram_cap_mb);
    });

    // Media Sniffer & 4-Thread Turbo Downloader
    if (state.media) {
      const m = state.media;
      const detectedCount = (m.active_tab_media || []).length;
      const activeDl = m.active_downloads_count || 0;
      const mediaPill = document.getElementById('media-pill');
      const showMediaChip = detectedCount > 0 || activeDl > 0;
      mediaPill.style.display = showMediaChip ? 'inline-flex' : 'none';
      document.getElementById('media-count').textContent = activeDl > 0 ? `${activeDl}↓` : String(detectedCount);
      mediaPill.classList.toggle('active-gold', showMediaChip);
      document.getElementById('lbl-media').textContent = isEn ? 'Media' : 'Tải về';
      document.getElementById('direct-dl-input').placeholder = isEn
        ? 'Paste direct MP4 / MP3 / ZIP / EXE URL for 4-Thread Turbo...'
        : 'Dán link trực tiếp MP4 / MP3 / ZIP / EXE để tải nhanh 4 luồng...';

      // External yt-dlp 1-click page extractors (auto-installs yt-dlp.exe if missing!)
      const ytBox = document.getElementById('ytdlp-controls');
      ytBox.innerHTML = `
        <button class="pill-btn active-gold" style="height:24px;font-size:11px" onclick="sendCmd({type:'ytdlp_extract', audio_only:false})">🎬 ${isEn ? 'Page Video (MP4)' : 'Tải Video Trang'}</button>
        <button class="pill-btn active-green" style="height:24px;font-size:11px" onclick="sendCmd({type:'ytdlp_extract', audio_only:true})">🎵 ${isEn ? 'Audio (MP3/M4A)' : 'Tách Nhạc'}</button>
      `;

      // Detected HTML5 & SPA (TikTok / YouTube / Reels) streams list
      const detBox = document.getElementById('detected-media-list');
      if (!m.active_tab_media || m.active_tab_media.length === 0) {
        detBox.innerHTML = `<div style="color:var(--text-dim);padding:4px 0">${
          isEn
            ? 'Open any TikTok, YouTube, or HTML5 video/audio page to auto-capture streams, or paste a URL below.'
            : 'Mở video TikTok, YouTube hoặc web video/nhạc HTML5 để tự bắt link ngay trên thanh địa chỉ!'
        }</div>`;
      } else {
        detBox.innerHTML = '';
        m.active_tab_media.forEach(item => {
          const row = document.createElement('div');
          row.className = 'log-row';
          row.style.alignItems = 'center';
          row.style.justifyContent = 'space-between';

          const left = document.createElement('div');
          left.style.overflow = 'hidden';
          left.style.textOverflow = 'ellipsis';
          const badgeCol = item.kind === 'audio' ? '#34D399' : '#F5C518';
          const resTxt = item.resolution ? ` ${item.resolution}` : '';
          left.innerHTML = `<span style="color:${badgeCol};font-weight:700">[${item.format}${resTxt}]</span> <span style="color:#E5E7EB">${item.title}</span>`;
          row.appendChild(left);

          const actions = document.createElement('div');
          actions.style.display = 'flex';
          actions.style.gap = '5px';
          actions.style.flexShrink = '0';

          if (item.in_page_fetch) {
            const btn = document.createElement('button');
            btn.className = 'pill-btn active-gold';
            btn.style.height = '22px';
            btn.style.fontSize = '11px';
            btn.style.padding = '0 8px';
            btn.textContent = isEn ? '⬇️ Save MP4' : '⬇️ Tải MP4';
            btn.onclick = () => sendCmd({
              type: 'in_page_media_download',
              url: item.url,
              title: item.title,
              fallback_url: item.page_permalink || item.url
            });
            actions.appendChild(btn);
          } else if (item.use_ytdlp) {
            const targetUrl = item.page_permalink || item.url;
            const vBtn = document.createElement('button');
            vBtn.className = 'pill-btn active-gold';
            vBtn.style.height = '22px';
            vBtn.style.fontSize = '11px';
            vBtn.style.padding = '0 7px';
            vBtn.textContent = '🎬 MP4';
            vBtn.onclick = () => sendCmd({ type: 'ytdlp_extract_url', url: targetUrl, audio_only: false });

            const aBtn = document.createElement('button');
            aBtn.className = 'pill-btn active-green';
            aBtn.style.height = '22px';
            aBtn.style.fontSize = '11px';
            aBtn.style.padding = '0 7px';
            aBtn.textContent = isEn ? '🎵 Audio' : '🎵 Nhạc';
            aBtn.onclick = () => sendCmd({ type: 'ytdlp_extract_url', url: targetUrl, audio_only: true });

            actions.appendChild(vBtn);
            actions.appendChild(aBtn);
          } else {
            const btn = document.createElement('button');
            btn.className = 'pill-btn active-gold';
            btn.style.height = '22px';
            btn.style.fontSize = '11px';
            btn.style.padding = '0 8px';
            btn.textContent = isEn ? '⬇️ 4x Turbo' : '⬇️ Tải 4x';
            btn.onclick = () => sendCmd({ type: 'start_media_download', url: item.url, title: item.title });
            actions.appendChild(btn);
          }

          row.appendChild(actions);
          detBox.appendChild(row);
        });
      }

      // Download jobs queue
      const jobsBox = document.getElementById('download-jobs-list');
      if (!m.jobs || m.jobs.length === 0) {
        jobsBox.innerHTML = `<div style="color:var(--text-dim);padding:4px 0">${
          isEn
            ? 'No downloads in this session yet. Files save directly to your Windows Downloads folder.'
            : 'Chưa có tiến trình tải nào. File sẽ lưu thẳng vào thư mục Downloads của Windows.'
        }</div>`;
      } else {
        jobsBox.innerHTML = '';
        m.jobs.forEach(j => {
          const wrap = document.createElement('div');
          wrap.style.padding = '5px 0';
          wrap.style.borderBottom = '1px solid #171B24';

          const top = document.createElement('div');
          top.style.display = 'flex';
          top.style.justifyContent = 'space-between';
          top.style.alignItems = 'center';
          top.style.gap = '8px';

          const nameSpan = document.createElement('span');
          nameSpan.style.color = '#F3F4F6';
          nameSpan.style.fontWeight = '600';
          nameSpan.style.overflow = 'hidden';
          nameSpan.style.textOverflow = 'ellipsis';
          nameSpan.style.whiteSpace = 'nowrap';
          nameSpan.textContent = j.filename;
          top.appendChild(nameSpan);

          const right = document.createElement('div');
          right.style.display = 'flex';
          right.style.alignItems = 'center';
          right.style.gap = '6px';
          right.style.flexShrink = '0';

          const statusCol = j.status === 'completed' ? '#34D399' : (j.status === 'error' ? '#F87171' : '#F5C518');
          const sizeTxt = j.total_mb > 0 ? `${j.downloaded_mb}/${j.total_mb} MB` : `${j.downloaded_mb} MB`;
          const meta = document.createElement('span');
          meta.style.color = statusCol;
          meta.textContent = j.status === 'completed'
            ? `✓ ${j.downloaded_mb} MB (${j.mode_label})`
            : (j.status === 'error' ? `✕ Error` : `${j.progress_pct}% · ${sizeTxt} · ${j.mode_label}`);
          right.appendChild(meta);

          if (j.status === 'completed') {
            const openBtn = document.createElement('button');
            openBtn.className = 'pill-btn';
            openBtn.style.height = '20px';
            openBtn.style.fontSize = '10px';
            openBtn.style.padding = '0 6px';
            openBtn.textContent = isEn ? 'Show' : 'Mở';
            openBtn.onclick = () => sendCmd({ type: 'reveal_downloaded_file', path: j.save_path });
            right.appendChild(openBtn);
          }

          top.appendChild(right);
          wrap.appendChild(top);

          if (j.status === 'downloading') {
            const barBg = document.createElement('div');
            barBg.style.height = '4px';
            barBg.style.background = '#1F2430';
            barBg.style.borderRadius = '2px';
            barBg.style.marginTop = '4px';
            const barFill = document.createElement('div');
            barFill.style.height = '100%';
            barFill.style.width = `${j.progress_pct}%`;
            barFill.style.background = '#F5C518';
            barFill.style.borderRadius = '2px';
            barBg.appendChild(barFill);
            wrap.appendChild(barBg);
          } else if (j.error) {
            const errDiv = document.createElement('div');
            errDiv.style.color = '#FCA5A5';
            errDiv.style.fontSize = '10px';
            errDiv.textContent = j.error;
            wrap.appendChild(errDiv);
          }

          jobsBox.appendChild(wrap);
        });
      }
    }

    // Software Update Badge & Deck Pane
    if (state.update) {
      const upd = state.update;
      const updPill = document.getElementById('update-pill');
      const applyBtn = document.getElementById('btn-apply-upd');
      const isAvail = upd.status === 'update_available';
      updPill.style.display = isAvail ? 'inline-flex' : 'none';
      if (isAvail) {
        updPill.textContent = isEn
          ? `⬆️ Update v${upd.latest_version}`
          : `⬆️ Bản mới v${upd.latest_version}`;
      }
      document.getElementById('upd-cur-ver').textContent = `v${upd.current_version}`;
      document.getElementById('upd-status-msg').textContent = isEn ? upd.message_en : upd.message_vi;
      document.getElementById('upd-status-msg').style.color =
        isAvail ? '#F5C518' : (upd.status === 'up_to_date' ? '#34D399' : '#D1D5DB');
      applyBtn.style.display = (isAvail && upd.staged_exe_path) ? 'inline-flex' : 'none';
    }

    const autoBtn = document.getElementById('btn-auto-upd');
    if (autoBtn) {
      const on = state.auto_check_updates !== false;
      autoBtn.textContent = isEn
        ? `Auto-Check: ${on ? 'ON' : 'OFF'}`
        : `Tự kiểm tra: ${on ? 'BẬT' : 'TẮT'}`;
      autoBtn.classList.toggle('active-green', on);
    }

    // Container Cards inside Deck
    const cGrid = document.getElementById('container-cards-grid');
    cGrid.innerHTML = '';
    state.containers.forEach(c => {
      const card = document.createElement('div');
      card.className = 'c-card';
      if (c.id === state.default_container_id) card.style.borderColor = c.color;
      card.onclick = () => sendCmd({ type: 'new_tab_in_container', container_id: c.id });
      const label = isEn ? c.name_en : c.name_vi;
      const desc = c.incognito
        ? (isEn ? 'Ephemeral session wiped on exit' : 'Không lưu lịch sử & cookie sau khi đóng')
        : (isEn ? '100% isolated cookies & login session' : 'Cookie & phiên đăng nhập tách biệt 100%');
      const ctaLine = isEn ? '+ Open Isolated Tab →' : '+ Mở Tab mới tại đây →';
      card.innerHTML = `
        <div class="c-card-title"><span class="c-dot" style="background:${c.color}"></span><span>${c.icon} ${label}</span></div>
        <div class="c-card-desc">${desc}</div>
        <div style="margin-top:8px;font-size:11px;color:var(--banana);font-weight:600">${ctaLine}</div>
      `;
      cGrid.appendChild(card);
    });
  };

  renderSpeedCards();
</script>
</body>
</html>
"#;
