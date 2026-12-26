/// Embedded zero-blur (0% GPU idle) HTML/CSS/JS shell for Banana Browser.
/// Renders:
/// - Row 1 (42px): Brand + Container selector + Isolated Multi-Container Tab Strip + 5s Undo + VI/EN
/// - Row 2 (44px): Back/Fwd/Reload/Home + Smart URL/Search Bar + Shield/Audio-0%GPU/PiP/Translate/RAM Pills
/// - Optional Command Deck (224px -> total 310px height, zero HWND overlap): Containers, RAM/Gaming Cap, Shield Logs, Page Digest
/// - Full-Viewport Canvas when active tab is `banana://newtab` or hibernated (`0 MB` renderer state)
pub const SHELL_HTML: &str = r#"<!DOCTYPE html>
<html lang="vi">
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

  /* Row 1: Tab Strip & Multi-Container Selector (42px) */
  .tab-row {
    height: 42px;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 0 10px;
    background: var(--bg-void);
    border-bottom: 1px solid var(--border);
  }

  .brand-pill {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 5px 10px;
    border-radius: 7px;
    background: var(--banana-surface);
    border: 1px solid rgba(245, 197, 24, 0.35);
    color: var(--banana);
    font-weight: 700;
    font-size: 12px;
    letter-spacing: 0.3px;
    white-space: nowrap;
    cursor: pointer;
  }

  .container-Cycle-btn {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 28px;
    padding: 0 10px;
    border-radius: 7px;
    background: var(--bg-card);
    border: 1px solid var(--border-strong);
    color: var(--text-main);
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
    white-space: nowrap;
  }
  .container-Cycle-btn:hover { background: var(--bg-hover); }
  .c-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    display: inline-block;
    flex-shrink: 0;
  }

  .tabs-strip {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 5px;
    overflow-x: auto;
    scrollbar-width: none;
    padding: 2px 0;
  }
  .tabs-strip::-webkit-scrollbar { display: none; }

  .tab-item {
    position: relative;
    display: flex;
    align-items: center;
    gap: 7px;
    height: 31px;
    min-width: 135px;
    max-width: 220px;
    padding: 0 8px 0 10px;
    border-radius: 7px;
    background: #10131A;
    border: 1px solid transparent;
    color: var(--text-muted);
    cursor: pointer;
    transition: background 0.12s ease, border-color 0.12s ease;
    flex-shrink: 0;
  }
  .tab-item:hover {
    background: var(--bg-card);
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
    border-color: #2A3142;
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
  .undo-pill {
    background: #2A1F0D;
    border-color: var(--banana);
    color: var(--banana);
    font-family: var(--mono);
    font-size: 11px;
  }

  /* Row 2: Navigation & Power Controls (44px) */
  .nav-row {
    height: 44px;
    display: flex;
    align-items: center;
    gap: 7px;
    padding: 0 10px;
    background: var(--bg-bar);
    border-bottom: 1px solid var(--border);
  }

  .url-wrap {
    flex: 1;
    height: 32px;
    display: flex;
    align-items: center;
    gap: 8px;
    background: var(--bg-void);
    border: 1px solid var(--border-strong);
    border-radius: 8px;
    padding: 0 10px;
    min-width: 180px;
  }
  .url-wrap:focus-within {
    border-color: var(--banana);
  }
  .url-container-tag {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 11px;
    font-weight: 700;
    padding: 2px 7px;
    border-radius: 5px;
    background: var(--bg-card);
    white-space: nowrap;
  }
  #url-input {
    flex: 1;
    height: 100%;
    background: transparent;
    border: none;
    outline: none;
    color: var(--text-main);
    font-family: var(--sans);
    font-size: 13px;
    user-select: text;
  }
  #url-input::placeholder { color: var(--text-dim); }

  .mono-num {
    font-family: var(--mono);
    font-variant-numeric: tabular-nums;
  }

  /* Expandable Top Command Deck (224px height -> total 310px, zero HWND overlap) */
  .command-deck {
    display: none;
    height: 224px;
    background: #0F1219;
    border-bottom: 2px solid var(--banana);
    padding: 12px 16px;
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
  .deck-tabs { display: flex; gap: 6px; }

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
    height: calc(100vh - 86px);
    overflow-y: auto;
    padding: 32px 24px;
    background: radial-gradient(circle at 50% 0%, #1C1A11 0%, #0B0D11 58%);
  }
  body.deck-open .canvas-stage {
    height: calc(100vh - 310px);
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
    top: 48px;
    right: 16px;
    z-index: 9999;
    background: #1D2230;
    border: 1px solid var(--banana);
    color: var(--text-main);
    padding: 7px 14px;
    border-radius: 8px;
    font-size: 12px;
    font-weight: 600;
    display: none;
  }
</style>
</head>
<body>
  <!-- ROW 1: BRAND + CONTAINER SELECTOR + TABS + UNDO + LANG -->
  <div class="tab-row">
    <div class="brand-pill" onclick="sendCmd({type:'toggle_deck', tab:'ram'})" title="Banana Browser Engine">
      <span>🍌</span>
      <span>BANANA</span>
    </div>

    <button class="container-Cycle-btn" id="container-picker-btn" onclick="sendCmd({type:'toggle_deck', tab:'containers'})" title="Chọn Container cô lập Cookie/Tài khoản cho Tab mới">
      <span class="c-dot" id="default-c-dot" style="background:#3B82F6"></span>
      <span id="default-c-name">👤 Cá nhân</span>
      <span style="color:var(--text-dim);font-size:10px">▾</span>
    </button>

    <div class="tabs-strip" id="tabs-strip"></div>

    <button class="pill-btn" onclick="sendCmd({type:'new_tab'})" id="btn-new-tab" title="Mở Tab mới trong Container đang chọn (Ctrl+T)">+ Tab</button>

    <button class="pill-btn undo-pill" id="undo-btn" style="display:none" onclick="sendCmd({type:'undo_close_tab'})"></button>

    <button class="pill-btn" onclick="toggleLang()" id="lang-btn" title="Switch Language VI / EN">🇻🇳 VI</button>
  </div>

  <!-- ROW 2: NAVIGATION + SMART URL BAR + POWER PILLS -->
  <div class="nav-row">
    <button class="icon-btn" onclick="sendCmd({type:'nav_back'})" title="Quay lại">←</button>
    <button class="icon-btn" onclick="sendCmd({type:'nav_forward'})" title="Tiến tới">→</button>
    <button class="icon-btn" onclick="sendCmd({type:'nav_reload'})" title="Tải lại (F5)">↻</button>
    <button class="icon-btn" onclick="sendCmd({type:'navigate', url:'banana://newtab'})" title="Trang chủ Tốc độ (0 MB)">🏠</button>

    <div class="url-wrap">
      <span class="url-container-tag" id="active-c-tag">
        <span class="c-dot" id="active-c-dot" style="background:#3B82F6"></span>
        <span id="active-c-label">Cá nhân</span>
      </span>
      <input id="url-input" type="text" spellcheck="false" autocomplete="off"
        placeholder="Nhập địa chỉ web hoặc từ khóa tìm kiếm (tự động xóa mã theo dõi fbclid/utm)..." />
    </div>

    <button class="pill-btn active-green" id="shield-pill" onclick="sendCmd({type:'toggle_deck', tab:'shield'})" title="Lá chắn Quảng cáo adblock-rust + Chống lừa đảo VN">
      <span>🛡️</span>
      <span class="mono-num" id="shield-count">0</span>
    </button>

    <button class="pill-btn" id="audio-pill" onclick="sendCmd({type:'toggle_audio_only'})" title="Chế độ Nghe YouTube Tắt Hình (0% GPU Render cho Gamer)">
      <span>🎧</span>
      <span id="lbl-audio">0% GPU</span>
    </button>

    <button class="pill-btn" onclick="sendCmd({type:'trigger_pip'})" title="Ghim cửa sổ Video nổi (Picture-in-Picture)">
      <span>📺</span>
      <span>PiP</span>
    </button>

    <button class="pill-btn" onclick="sendCmd({type:'trigger_translate'})" title="Dịch Song Ngữ trực tiếp trên trang (Alt+A)">
      <span>🌐</span>
      <span id="lbl-trans">Dịch</span>
    </button>

    <button class="pill-btn" onclick="sendCmd({type:'extract_digest'})" title="Tóm tắt nhanh nội dung bài viết / video">
      <span>✨</span>
      <span id="lbl-digest">Tóm tắt</span>
    </button>

    <button class="pill-btn" onclick="sendCmd({type:'hibernate_background_tabs'})" title="Đóng băng toàn bộ Tab chạy nền về 0 MB RAM">
      <span>💤</span>
      <span id="lbl-sleep">Ngủ đông</span>
    </button>

    <button class="pill-btn active-gold" id="ram-pill" onclick="sendCmd({type:'toggle_deck', tab:'ram'})" title="Bộ nhớ vật lý thực tế & Bảng điều khiển Khóa trần RAM">
      <span>⚡</span>
      <span class="mono-num" id="ram-mb">-- MB</span>
    </button>
  </div>

  <!-- EXPANDABLE TOP COMMAND DECK (ZERO HWND OVERLAP) -->
  <div class="command-deck" id="command-deck">
    <div class="deck-header">
      <div class="deck-tabs">
        <button class="pill-btn" id="dtab-containers" onclick="switchDeckTab('containers')">🗂️ <span data-i18n="deck_containers">Đa Tài Khoản Cô Lập</span></button>
        <button class="pill-btn" id="dtab-ram" onclick="switchDeckTab('ram')">⚡ <span data-i18n="deck_ram">Tối Ưu RAM & Gaming Cap</span></button>
        <button class="pill-btn" id="dtab-shield" onclick="switchDeckTab('shield')">🛡️ <span data-i18n="deck_shield">Banana Shield (Adblock + Anti-Scam)</span></button>
        <button class="pill-btn" id="dtab-digest" onclick="switchDeckTab('digest')">✨ <span data-i18n="deck_digest">Tóm Tắt Trang Nhanh</span></button>
      </div>
      <button class="pill-btn" onclick="sendCmd({type:'close_deck'})">✕ <span data-i18n="close">Đóng</span></button>
    </div>

    <!-- DECK PANE 1: MULTI-ACCOUNT CONTAINERS -->
    <div id="pane-containers" style="display:none">
      <div class="container-cards" id="container-cards-grid"></div>
    </div>

    <!-- DECK PANE 2: RAM & GAMING OPTIMIZER -->
    <div id="pane-ram" style="display:none">
      <div class="deck-grid">
        <div class="deck-card">
          <h4 data-i18n="ram_actual">RAM Thực Tế Toàn Trình Duyệt</h4>
          <div class="big-metric" id="deck-total-ram">-- MB</div>
          <div class="sub-metric" id="deck-rust-ram">Lõi Rust Shell: -- MB · -- tiến trình</div>
        </div>
        <div class="deck-card">
          <h4 data-i18n="ram_vs_chrome">So Với Chrome (Cùng Số Tab & Profile)</h4>
          <div class="big-metric" style="color:var(--emerald)" id="deck-saved-ram">-0 MB</div>
          <div class="sub-metric" id="deck-chrome-est">Ước tính Chrome: -- MB</div>
        </div>
        <div class="deck-card">
          <h4 data-i18n="ram_actions">Giải Phóng Bộ Nhớ Tức Thì</h4>
          <div style="display:flex;gap:6px;flex-wrap:wrap;margin-top:6px">
            <button class="pill-btn active-gold" onclick="sendCmd({type:'trim_memory'})">⚡ <span data-i18n="btn_trim">Dọn WorkingSet Ngay</span></button>
            <button class="pill-btn" onclick="sendCmd({type:'hibernate_background_tabs'})">💤 <span data-i18n="btn_hib_bg">Ngủ Đông Tab Nền</span></button>
          </div>
          <div class="sub-metric" style="margin-top:8px">Win32 EmptyWorkingSet + EcoQoS E-Core</div>
        </div>
        <div class="deck-card">
          <h4 data-i18n="gaming_cap">Khóa Trần RAM Khi Chơi Game / Stream</h4>
          <div style="display:flex;gap:5px;flex-wrap:wrap;margin-top:6px" id="cap-buttons">
            <button class="pill-btn" id="cap-off-btn" data-cap="0" onclick="sendCmd({type:'set_ram_cap', mb:0})">Tắt</button>
            <button class="pill-btn" data-cap="500" onclick="sendCmd({type:'set_ram_cap', mb:500})">500 MB</button>
            <button class="pill-btn" data-cap="800" onclick="sendCmd({type:'set_ram_cap', mb:800})">800 MB</button>
            <button class="pill-btn" data-cap="1200" onclick="sendCmd({type:'set_ram_cap', mb:1200})">1.2 GB</button>
          </div>
          <div class="sub-metric" style="margin-top:8px" data-i18n="cap_hint">Tự động ngủ đông tab nền cũ khi vượt ngưỡng</div>
        </div>
      </div>
    </div>

    <!-- DECK PANE 3: SHIELD (ADBLOCK-RUST + ANTI-PHISHING) -->
    <div id="pane-shield" style="display:none">
      <div style="display:grid;grid-template-columns: 290px 1fr;gap:12px">
        <div class="deck-card">
          <div style="display:flex;align-items:center;justify-content:space-between;margin-bottom:8px">
            <span style="font-weight:700" data-i18n="shield_status">Trạng thái Banana Shield</span>
            <button class="pill-btn active-green" id="btn-toggle-shield" onclick="sendCmd({type:'toggle_shield'})">BẬT</button>
          </div>
          <div class="sub-metric" id="shield-summary-line">Luật lọc: -- · Quảng cáo: 0 · Tracker: 0</div>
          <div class="sub-metric" id="shield-param-line" style="margin-top:4px">Mã theo dõi đã cắt: 0 · Lừa đảo đã chặn: 0</div>
          <div style="margin-top:10px">
            <button class="pill-btn" id="btn-test-phishing" onclick="sendCmd({type:'navigate', url:'https://vietcombank-verify-login.com/login'})">🧪 Thử chặn Web Lừa Đảo</button>
          </div>
        </div>
        <div class="log-list" id="shield-logs">
          <div style="color:var(--text-dim)">Chưa có request quảng cáo/tracker nào bị chặn trong phiên này. Hãy thử mở VnExpress hoặc YouTube!</div>
        </div>
      </div>
    </div>

    <!-- DECK PANE 4: QUICK PAGE DIGEST -->
    <div id="pane-digest" style="display:none">
      <div class="deck-card" id="digest-box">
        <h4 id="digest-title">Nhấn nút "✨ Tóm tắt" trên thanh công cụ khi đang mở bài báo hoặc trang web để rút trích ý chính tức thì (0 MB AI Extension).</h4>
        <div id="digest-bullets" style="font-size:12px;color:var(--text-main);line-height:1.55"></div>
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
            <p id="hero-sub">Nhân WebView2 Hệ Thống · Chặn Quảng Cáo Brave adblock-rust · Đa Tài Khoản Cô Lập Siêu Nhẹ</p>
          </div>
        </div>
        <div class="pill-btn" onclick="sendCmd({type:'toggle_deck', tab:'containers'})">
          <span data-i18n="isolated_space">Không gian Tab này:</span>
          <span class="c-dot" id="hero-c-dot" style="background:#3B82F6"></span>
          <strong id="hero-c-name">Cá nhân</strong>
        </div>
      </div>

      <div class="hero-search">
        <input id="hero-search-input" type="text" placeholder="Tìm kiếm DuckDuckGo / Google hoặc dán link YouTube, báo chí, Shopee, Zalo..." />
        <button class="hero-go" onclick="submitHeroSearch()" id="hero-go-btn">Truy cập ngay →</button>
      </div>

      <div class="metrics-strip">
        <div class="m-tile">
          <div class="m-label" data-i18n="tile_ram">RAM Thực Tế Đang Dùng</div>
          <div class="m-val" style="color:var(--banana)" id="tile-ram">-- MB</div>
        </div>
        <div class="m-tile">
          <div class="m-label" data-i18n="tile_saved">RAM Tiết Kiệm So Với Chrome</div>
          <div class="m-val" style="color:var(--emerald)" id="tile-saved">-- MB</div>
        </div>
        <div class="m-tile">
          <div class="m-label" data-i18n="tile_blocked">Quảng Cáo & Tracker Đã Cắt</div>
          <div class="m-val" id="tile-blocked">0</div>
        </div>
        <div class="m-tile">
          <div class="m-label" data-i18n="tile_containers">Container Cô Lập Sẵn Sàng</div>
          <div class="m-val" id="tile-containers">5 Profiles</div>
        </div>
      </div>

      <div class="speed-grid">
        <div class="speed-card" onclick="openQuick('https://www.youtube.com')">
          <div class="speed-top"><span class="speed-icon">▶️</span><span class="speed-tag">GPU Decode · 0 Ads</span></div>
          <div class="speed-name">YouTube</div>
          <div class="speed-url">youtube.com</div>
        </div>
        <div class="speed-card" onclick="openQuick('https://vnexpress.net')">
          <div class="speed-top"><span class="speed-icon">📰</span><span class="speed-tag">Test ABPVN Shield</span></div>
          <div class="speed-name">VnExpress</div>
          <div class="speed-url">vnexpress.net</div>
        </div>
        <div class="speed-card" onclick="openQuick('https://chat.zalo.me')">
          <div class="speed-top"><span class="speed-icon">💬</span><span class="speed-tag">Đa Nick Cô Lập</span></div>
          <div class="speed-name">Zalo Web</div>
          <div class="speed-url">chat.zalo.me</div>
        </div>
        <div class="speed-card" onclick="openQuick('https://banhang.shopee.vn')">
          <div class="speed-top"><span class="speed-icon">🛍️</span><span class="speed-tag">Multi-Shop</span></div>
          <div class="speed-name">Shopee Kênh Người Bán</div>
          <div class="speed-url">banhang.shopee.vn</div>
        </div>
        <div class="speed-card" onclick="openQuick('https://en.wikipedia.org/wiki/Rust_(programming_language)')">
          <div class="speed-top"><span class="speed-icon">🌐</span><span class="speed-tag">Thử Alt+A Dịch</span></div>
          <div class="speed-name">Wikipedia (Test Dịch)</div>
          <div class="speed-url">en.wikipedia.org</div>
        </div>
        <div class="speed-card" onclick="openQuick('https://www.facebook.com')">
          <div class="speed-top"><span class="speed-icon">📘</span><span class="speed-tag">Xoá mã fbclid</span></div>
          <div class="speed-name">Facebook</div>
          <div class="speed-url">facebook.com</div>
        </div>
        <div class="speed-card" onclick="openQuick('https://github.com')">
          <div class="speed-top"><span class="speed-icon">🐙</span><span class="speed-tag">Developer</span></div>
          <div class="speed-name">GitHub</div>
          <div class="speed-url">github.com</div>
        </div>
        <div class="speed-card" onclick="openQuick('https://vietcombank-verify-login.com/xac-minh')">
          <div class="speed-top"><span class="speed-icon">🛡️</span><span class="speed-tag" style="color:#FCA5A5">Demo Chống Lừa Đảo</span></div>
          <div class="speed-name">Thử Cảnh Báo Phishing</div>
          <div class="speed-url">ChongLuaDao Guard</div>
        </div>
      </div>
    </div>
  </div>

  <!-- HIBERNATED TAB STAGE (0 MB RENDERER) -->
  <div class="canvas-stage" id="hibernated-stage">
    <div class="sleep-card">
      <div style="font-size:38px;margin-bottom:10px">💤</div>
      <h2 style="margin:0 0 8px;color:var(--banana)" id="sleep-title">Tab đang ngủ đông (0 MB Renderer RAM)</h2>
      <p style="color:var(--text-muted);font-size:13px;line-height:1.5;word-break:break-all" id="sleep-url"></p>
      <p style="color:var(--emerald);font-size:12px;margin-bottom:18px">Toàn bộ bộ nhớ V8/Blink của tab này đã được trả lại 100% cho Windows nhưng phiên đăng nhập Container vẫn được giữ nguyên.</p>
      <button class="hero-go" onclick="sendCmd({type:'wake_active_tab'})">⚡ Đánh thức Tab này ngay</button>
    </div>
  </div>

  <div class="toast-bar" id="toast-bar"></div>

<script>
  let currentLang = 'vi';
  let currentDeckTab = 'ram';
  let lastState = null;
  let undoTimer = null;
  let undoRemaining = 0;

  const I18N = {
    vi: {
      url_ph: 'Nhập địa chỉ web hoặc từ khóa tìm kiếm (tự động xóa mã theo dõi fbclid/utm)...',
      trans: 'Dịch',
      digest: 'Tóm tắt',
      sleep: 'Ngủ đông',
      deck_containers: 'Đa Tài Khoản Cô Lập',
      deck_ram: 'Tối Ưu RAM & Gaming Cap',
      deck_shield: 'Banana Shield (Adblock + Anti-Scam)',
      deck_digest: 'Tóm Tắt Trang Nhanh',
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
      undo_prefix: '↺ Hoàn tác đóng tab'
    },
    en: {
      url_ph: 'Enter URL or search query (auto-strips fbclid/utm tracking params)...',
      trans: 'Translate',
      digest: 'Digest',
      sleep: 'Sleep BG',
      deck_containers: 'Isolated Containers',
      deck_ram: 'RAM & Gaming Limiter',
      deck_shield: 'Banana Shield (Adblock + Anti-Scam)',
      deck_digest: 'Instant Page Digest',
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
      undo_prefix: '↺ Undo close tab'
    }
  };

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
    currentLang = currentLang === 'vi' ? 'en' : 'vi';
    document.getElementById('lang-btn').textContent = currentLang === 'vi' ? '🇻🇳 VI' : '🇬🇧 EN';
    applyI18n();
    if (lastState) window.__bananaApplyState(lastState);
  }

  function applyI18n() {
    const dict = I18N[currentLang];
    document.getElementById('url-input').placeholder = dict.url_ph;
    document.getElementById('lbl-trans').textContent = dict.trans;
    document.getElementById('lbl-digest').textContent = dict.digest;
    document.getElementById('lbl-sleep').textContent = dict.sleep;
    document.getElementById('hero-sub').textContent = dict.hero_sub;
    const isEn = currentLang === 'en';
    document.getElementById('hero-go-btn').textContent = dict.hero_go;
    document.getElementById('cap-off-btn').textContent = isEn ? 'Off' : 'Tắt';
    document.getElementById('btn-test-phishing').textContent = isEn ? '🧪 Test Phishing Blocker' : '🧪 Thử chặn Web Lừa Đảo';
    document.getElementById('hero-search-input').placeholder = isEn
      ? 'Search DuckDuckGo / Google or paste any YouTube, news, GitHub, or store URL...'
      : 'Tìm kiếm DuckDuckGo / Google hoặc dán link YouTube, báo chí, Shopee, Zalo...';
    document.querySelectorAll('[data-i18n]').forEach(el => {
      const k = el.getAttribute('data-i18n');
      if (dict[k]) el.textContent = dict[k];
    });
  }

  function switchDeckTab(tab) {
    currentDeckTab = tab;
    ['containers', 'ram', 'shield', 'digest'].forEach(t => {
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
    window.__toastTimer = setTimeout(() => { bar.style.display = 'none'; }, 3400);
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
    switchDeckTab('digest');
    document.getElementById('digest-title').textContent =
      `📄 ${digest.title} (~${digest.read_minutes} phút đọc · ${digest.word_count} từ)`;
    const box = document.getElementById('digest-bullets');
    box.innerHTML = '';
    if (!digest.bullets || digest.bullets.length === 0) {
      box.textContent = 'Trang này ít văn bản hoặc là ứng dụng tương tác.';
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

    // Deck visibility
    const deck = document.getElementById('command-deck');
    deck.classList.toggle('open', state.deck_open);
    document.body.classList.toggle('deck-open', state.deck_open);
    if (state.deck_tab) switchDeckTab(state.deck_tab);

    // Default container button
    const defC = state.containers.find(c => c.id === state.default_container_id) || state.containers[0];
    document.getElementById('default-c-dot').style.background = defC.color;
    document.getElementById('default-c-name').textContent =
      `${defC.icon} ${currentLang === 'vi' ? defC.name_vi : defC.name_en}`;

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
      title.textContent = (t.hibernated ? '💤 ' : (t.audio_only ? '🎧 ' : '')) + (t.title || 'Tab mới');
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

    // Active tab URL & Container tag (Dirty-state protected!)
    const activeTab = state.tabs.find(t => t.id === state.active_tab_id);
    if (activeTab) {
      const actC = state.containers.find(x => x.id === activeTab.container_id) || defC;
      document.getElementById('active-c-dot').style.background = actC.color;
      document.getElementById('active-c-label').textContent =
        currentLang === 'vi' ? actC.name_vi : actC.name_en;
      document.getElementById('hero-c-dot').style.background = actC.color;
      document.getElementById('hero-c-name').textContent =
        `${actC.icon} ${currentLang === 'vi' ? actC.name_vi : actC.name_en}`;

      const urlInput = document.getElementById('url-input');
      if (document.activeElement !== urlInput) {
        urlInput.value = activeTab.url === 'banana://newtab' ? '' : activeTab.url;
      }

      document.getElementById('audio-pill').classList.toggle('active-gold', !!activeTab.audio_only);

      // Stage visibility
      const isNewTab = activeTab.url === 'banana://newtab' && !activeTab.hibernated;
      const isHib = !!activeTab.hibernated;
      document.getElementById('newtab-stage').classList.toggle('visible', isNewTab);
      document.getElementById('hibernated-stage').classList.toggle('visible', isHib);
      if (isHib) {
        document.getElementById('sleep-title').textContent = `💤 ${activeTab.title} (0 MB RAM)`;
        document.getElementById('sleep-url').textContent = activeTab.url;
      }
    }

    // Shield metrics
    const totalBlocked = state.shield.blocked_ads + state.shield.blocked_trackers + state.shield.blocked_phishing;
    document.getElementById('shield-count').textContent = totalBlocked;
    document.getElementById('shield-pill').classList.toggle('active-green', state.shield.enabled);
    document.getElementById('tile-blocked').textContent = totalBlocked;
    const isEn = currentLang === 'en';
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

    // Container Cards inside Deck
    const cGrid = document.getElementById('container-cards-grid');
    cGrid.innerHTML = '';
    state.containers.forEach(c => {
      const card = document.createElement('div');
      card.className = 'c-card';
      if (c.id === state.default_container_id) card.style.borderColor = c.color;
      card.onclick = () => sendCmd({ type: 'new_tab_in_container', container_id: c.id });
      const label = currentLang === 'vi' ? c.name_vi : c.name_en;
      const desc = c.incognito
        ? (currentLang === 'vi' ? 'Không lưu lịch sử & cookie sau khi đóng' : 'Ephemeral session wiped on exit')
        : (currentLang === 'vi' ? 'Cookie & phiên đăng nhập Zalo/Shopee tách biệt 100%' : '100% isolated cookies & login session');
      const ctaLine = isEn ? '+ Open Isolated Tab →' : '+ Mở Tab mới tại đây →';
      card.innerHTML = `
        <div class="c-card-title"><span class="c-dot" style="background:${c.color}"></span><span>${c.icon} ${label}</span></div>
        <div class="c-card-desc">${desc}</div>
        <div style="margin-top:8px;font-size:11px;color:var(--banana);font-weight:600">${ctaLine}</div>
      `;
      cGrid.appendChild(card);
    });
  };
</script>
</body>
</html>
"#;
