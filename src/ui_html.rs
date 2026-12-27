/// Embedded zero-blur (0% GPU idle) Chrome Material You HTML/CSS/JS shell for Banana Browser v0.6.0.
/// Features a frameless Win32 tab-titlebar, connected Material folder tabs with real favicons,
/// 100% crisp 1.65px monochrome SVG vector icons (zero emoji clutter), a 999px Pill Omnibox,
/// and right-side circular Chrome profile/download/memory/menu controls.
pub const SHELL_HTML: &str = r##"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<title>Banana Browser Shell</title>
<style>
  :root {
    --chrome-frame: #1F2024;
    --chrome-toolbar: #2B2D31;
    --chrome-omnibox: #1E1F23;
    --chrome-omnibox-hover: #23252A;
    --chrome-surface: #23252A;
    --chrome-card: #2B2D33;
    --chrome-elev: #33363E;
    --chrome-hover: rgba(255, 255, 255, 0.08);
    --chrome-hover-strong: rgba(255, 255, 255, 0.13);
    --chrome-divider: #3C4043;
    --chrome-border: #383B42;
    --text-main: #E3E3E3;
    --text-muted: #A8AAAC;
    --text-dim: #76797D;
    --icon-fg: #C4C7C5;
    --banana: #F5C518;
    --banana-hover: #FFD43B;
    --banana-soft: rgba(245, 197, 24, 0.14);
    --emerald: #34D399;
    --emerald-soft: rgba(52, 211, 153, 0.14);
    --blue-focus: #8AB4F8;
    --crimson: #E81123;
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
    background: #17181C;
    color: var(--text-main);
    font-family: var(--sans);
    font-size: 13px;
    -webkit-font-smoothing: antialiased;
  }

  svg { display: block; flex-shrink: 0; }

  /* Frameless Win32 Edge Resize Hit Strips (active when not maximized) */
  .resize-n { position: fixed; top: 0; left: 10px; right: 140px; height: 4px; cursor: ns-resize; z-index: 9000; }
  .resize-nw { position: fixed; top: 0; left: 0; width: 10px; height: 10px; cursor: nwse-resize; z-index: 9001; }
  .resize-ne { position: fixed; top: 0; right: 0; width: 6px; height: 6px; cursor: nesw-resize; z-index: 9001; }
  .resize-w { position: fixed; top: 10px; left: 0; width: 4px; height: 72px; cursor: ew-resize; z-index: 9000; }
  .resize-e { position: fixed; top: 40px; right: 0; width: 4px; height: 42px; cursor: ew-resize; z-index: 9000; }
  body.is-maximized .resize-n,
  body.is-maximized .resize-nw,
  body.is-maximized .resize-ne,
  body.is-maximized .resize-w,
  body.is-maximized .resize-e,
  body.is-macos .resize-n,
  body.is-macos .resize-nw,
  body.is-macos .resize-ne,
  body.is-macos .resize-w,
  body.is-macos .resize-e,
  body.is-macos .win-controls { display: none !important; }

  /* macOS Native Traffic Lights (🔴 🟡 🟢) Left Inset inside 38px Tab Strip */
  body.is-macos .tab-row {
    padding-left: 78px;
  }
  body.is-macos .tabs-strip {
    max-width: calc(100vw - 165px);
  }

  /* ================= ROW 1: FRAMELESS CHROME TAB STRIP (38px) ================= */
  .tab-row {
    height: 38px;
    display: flex;
    align-items: flex-end;
    padding: 0 0 0 6px;
    background: var(--chrome-frame);
    position: relative;
  }

  .tab-search-btn {
    width: 28px;
    height: 28px;
    margin: 0 4px 5px 2px;
    border-radius: 8px;
    border: none;
    background: rgba(255, 255, 255, 0.05);
    color: var(--icon-fg);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    flex-shrink: 0;
    transition: background 0.12s ease, color 0.12s ease;
  }
  .tab-search-btn:hover {
    background: var(--chrome-hover-strong);
    color: #FFFFFF;
  }

  .tabs-strip {
    flex: 0 1 auto;
    max-width: calc(100vw - 230px);
    height: 34px;
    display: flex;
    align-items: flex-end;
    overflow-x: auto;
    overflow-y: hidden;
    scrollbar-width: none;
    padding: 0 6px;
  }
  .tabs-strip::-webkit-scrollbar { display: none; }

  /* Chrome Material You Connected Folder Tab */
  .tab-item {
    position: relative;
    display: flex;
    align-items: center;
    gap: 8px;
    height: 32px;
    min-width: 138px;
    max-width: 224px;
    padding: 0 8px 0 11px;
    border-radius: 10px 10px 0 0;
    background: transparent;
    color: var(--text-muted);
    cursor: pointer;
    flex-shrink: 0;
    transition: color 0.12s ease;
  }
  /* Subtle 16px vertical divider between inactive tabs (Chrome style) */
  .tab-item::after {
    content: '';
    position: absolute;
    right: 0;
    top: 8px;
    width: 1px;
    height: 16px;
    background: var(--chrome-divider);
    opacity: 0.7;
    pointer-events: none;
  }
  .tab-item:hover:not(.active) {
    color: var(--text-main);
  }
  .tab-item:hover:not(.active) .tab-hover-bg {
    opacity: 1;
  }
  .tab-hover-bg {
    position: absolute;
    inset: 2px 3px 4px 3px;
    border-radius: 8px;
    background: rgba(255, 255, 255, 0.065);
    opacity: 0;
    transition: opacity 0.12s ease;
    pointer-events: none;
  }
  .tab-item.active {
    background: var(--chrome-toolbar);
    color: var(--text-main);
    z-index: 3;
  }
  /* Hide vertical dividers adjacent to active tab */
  .tab-item.active::after,
  .tab-item.before-active::after,
  .tab-item:last-child::after {
    opacity: 0 !important;
  }
  /* Chrome Liquid Inverted Bottom Corner Fillets on Active Tab */
  .tab-item.active .tab-curve-l,
  .tab-item.active .tab-curve-r {
    display: block;
  }
  .tab-curve-l, .tab-curve-r {
    display: none;
    position: absolute;
    bottom: 0;
    width: 8px;
    height: 8px;
    pointer-events: none;
  }
  .tab-curve-l {
    left: -8px;
    background: radial-gradient(circle at 0 0, transparent 8px, var(--chrome-toolbar) 8.4px);
  }
  .tab-curve-r {
    right: -8px;
    background: radial-gradient(circle at 100% 0, transparent 8px, var(--chrome-toolbar) 8.4px);
  }

  .tab-item.hibernated {
    opacity: 0.68;
  }

  .tab-fav-wrap {
    position: relative;
    width: 16px;
    height: 16px;
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    z-index: 1;
  }
  .tab-fav-img {
    width: 16px;
    height: 16px;
    border-radius: 3px;
    object-fit: contain;
  }
  .tab-c-dot {
    position: absolute;
    right: -3px;
    bottom: -2px;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    border: 1.2px solid var(--chrome-frame);
  }
  .tab-item.active .tab-c-dot {
    border-color: var(--chrome-toolbar);
  }

  .tab-title {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 12px;
    font-weight: 450;
    z-index: 1;
  }
  .tab-item.active .tab-title {
    font-weight: 500;
  }

  .tab-sleep-pill {
    font-family: var(--mono);
    font-size: 9.5px;
    color: var(--text-muted);
    background: rgba(255, 255, 255, 0.07);
    padding: 1px 4px;
    border-radius: 4px;
    z-index: 1;
  }
  .tab-proxy-pill {
    font-family: var(--mono);
    font-size: 9px;
    font-weight: 700;
    color: var(--emerald);
    background: rgba(52, 211, 153, 0.14);
    border: 1px solid rgba(52, 211, 153, 0.32);
    padding: 0 4px;
    border-radius: 4px;
    z-index: 1;
    flex-shrink: 0;
  }

  .tab-close {
    width: 18px;
    height: 18px;
    border-radius: 50%;
    border: none;
    background: transparent;
    color: var(--text-muted);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    padding: 0;
    z-index: 1;
    transition: background 0.12s ease, color 0.12s ease;
  }
  .tab-close:hover {
    background: rgba(255, 255, 255, 0.14);
    color: #FFFFFF;
  }

  .new-tab-btn {
    width: 28px;
    height: 28px;
    margin: 0 4px 5px 2px;
    border-radius: 50%;
    border: none;
    background: transparent;
    color: var(--icon-fg);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    flex-shrink: 0;
    transition: background 0.12s ease, color 0.12s ease;
  }
  .new-tab-btn:hover {
    background: var(--chrome-hover);
    color: #FFFFFF;
  }

  /* Native Frameless Titlebar Drag Area */
  .titlebar-drag {
    flex: 1;
    height: 100%;
    min-width: 24px;
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 6px;
    padding-right: 8px;
  }

  .status-chip {
    height: 22px;
    padding: 0 9px;
    border-radius: 999px;
    border: 1px solid var(--chrome-border);
    background: var(--chrome-surface);
    color: var(--text-main);
    font-size: 11px;
    font-weight: 600;
    display: inline-flex;
    align-items: center;
    gap: 5px;
    cursor: pointer;
    white-space: nowrap;
  }
  .status-chip.gold {
    background: var(--banana-soft);
    border-color: rgba(245, 197, 24, 0.45);
    color: var(--banana);
  }

  /* Windows 11 Native Caption Controls (Minimize / Maximize / Close) */
  .win-controls {
    display: flex;
    align-items: stretch;
    height: 38px;
    flex-shrink: 0;
  }
  .win-btn {
    width: 45px;
    height: 38px;
    border: none;
    background: transparent;
    color: var(--icon-fg);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    padding: 0;
    transition: background 0.1s ease, color 0.1s ease;
  }
  .win-btn:hover {
    background: rgba(255, 255, 255, 0.08);
    color: #FFFFFF;
  }
  .win-btn.win-close:hover {
    background: var(--crimson);
    color: #FFFFFF;
  }

  /* ================= ROW 2: CHROME MATERIAL TOOLBAR & PILL OMNIBOX (44px) ================= */
  .nav-row {
    height: 44px;
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 0 10px 0 8px;
    background: var(--chrome-toolbar);
    border-bottom: 1px solid #1B1C20;
  }

  .chrome-icon-btn {
    position: relative;
    width: 30px;
    height: 30px;
    border-radius: 50%;
    border: none;
    background: transparent;
    color: var(--icon-fg);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    padding: 0;
    flex-shrink: 0;
    transition: background 0.12s ease, color 0.12s ease;
  }
  .chrome-icon-btn:hover {
    background: var(--chrome-hover);
    color: #FFFFFF;
  }
  .chrome-icon-btn.active {
    background: rgba(255, 255, 255, 0.12);
    color: #FFFFFF;
  }
  .chrome-icon-btn .dot-badge {
    display: none;
    position: absolute;
    top: 5px;
    right: 5px;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--banana);
    box-shadow: 0 0 0 2px var(--chrome-toolbar);
  }
  .chrome-icon-btn.has-alert .dot-badge {
    display: block;
  }

  /* 999px Full-Pill Chrome Omnibox */
  .url-wrap {
    flex: 1;
    height: 32px;
    display: flex;
    align-items: center;
    gap: 4px;
    background: var(--chrome-omnibox);
    border: 1.5px solid transparent;
    border-radius: 999px;
    padding: 0 6px 0 5px;
    margin: 0 6px;
    min-width: 180px;
    transition: background 0.12s ease, border-color 0.12s ease;
  }
  .url-wrap:hover:not(:focus-within) {
    background: var(--chrome-omnibox-hover);
  }
  .url-wrap:focus-within {
    background: #18191D;
    border-color: var(--blue-focus);
  }

  .omni-icon-btn {
    width: 24px;
    height: 24px;
    border-radius: 50%;
    border: none;
    background: transparent;
    color: var(--icon-fg);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    padding: 0;
    flex-shrink: 0;
    transition: background 0.12s ease, color 0.12s ease;
  }
  .omni-icon-btn:hover {
    background: rgba(255, 255, 255, 0.1);
    color: #FFFFFF;
  }
  .omni-icon-btn.omni-site-btn {
    background: rgba(255, 255, 255, 0.05);
  }
  .omni-icon-btn.omni-site-btn:hover {
    background: rgba(255, 255, 255, 0.12);
  }
  .omni-icon-btn.gold-active {
    color: var(--banana);
    background: var(--banana-soft);
  }
  .omni-icon-btn.gold-active:hover {
    background: rgba(245, 197, 24, 0.24);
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
    padding: 0 4px;
    user-select: text;
    min-width: 80px;
  }
  #url-input::placeholder { color: var(--text-dim); }

  /* Right-Side Chrome Profile Avatar Ring */
  .profile-avatar-btn {
    width: 28px;
    height: 28px;
    border-radius: 50%;
    border: none;
    background: transparent;
    padding: 0;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    flex-shrink: 0;
    margin: 0 1px;
  }
  .profile-ring {
    width: 24px;
    height: 24px;
    border-radius: 50%;
    border: 2px solid #3B82F6;
    background: #1E1F23;
    color: var(--text-main);
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 10.5px;
    font-weight: 700;
    transition: transform 0.12s ease;
  }
  .profile-avatar-btn:hover .profile-ring {
    transform: scale(1.06);
  }

  /* ================= CLEAN MATERIAL DRAWER (226px -> Total 308px, Zero HWND Overlap) ================= */
  .command-deck {
    display: none;
    height: 226px;
    background: var(--chrome-surface);
    border-bottom: 1px solid var(--chrome-divider);
    padding: 12px 16px;
    overflow-y: auto;
  }
  .command-deck.open { display: block; }

  .pill-btn {
    height: 28px;
    border-radius: 999px;
    border: 1px solid var(--chrome-border);
    background: var(--chrome-card);
    color: var(--text-main);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    padding: 0 12px;
    cursor: pointer;
    font-family: var(--sans);
    font-size: 12px;
    font-weight: 500;
    white-space: nowrap;
    transition: background 0.12s ease, border-color 0.12s ease;
  }
  .pill-btn:hover {
    background: var(--chrome-elev);
    border-color: #4A4E57;
  }
  .pill-btn.active-gold {
    background: rgba(138, 180, 248, 0.16);
    border-color: rgba(138, 180, 248, 0.45);
    color: #D2E3FC;
  }
  .pill-btn.cta-gold {
    background: var(--banana-soft);
    border-color: rgba(245, 197, 24, 0.5);
    color: var(--banana);
  }
  .pill-btn.active-green {
    background: var(--emerald-soft);
    border-color: rgba(52, 211, 153, 0.4);
    color: var(--emerald);
  }
  .update-ready-pill {
    background: var(--banana);
    border-color: var(--banana);
    color: #111318 !important;
    font-weight: 700;
  }

  .deck-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 11px;
    gap: 10px;
  }
  .deck-tabs { display: flex; gap: 6px; flex-wrap: wrap; }

  .deck-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(210px, 1fr));
    gap: 10px;
  }
  .deck-card {
    background: var(--chrome-card);
    border: 1px solid var(--chrome-border);
    border-radius: 12px;
    padding: 12px 14px;
  }
  .deck-card h4 {
    margin: 0 0 6px;
    font-size: 11.5px;
    color: var(--text-muted);
    font-weight: 500;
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
    grid-template-columns: repeat(auto-fill, minmax(190px, 1fr));
    gap: 8px;
    max-height: 132px;
    overflow-y: auto;
    padding-right: 2px;
  }
  .c-card {
    position: relative;
    background: var(--chrome-card);
    border: 1px solid var(--chrome-border);
    border-radius: 12px;
    padding: 10px 12px;
    cursor: pointer;
    transition: border-color 0.12s ease, background 0.12s ease;
  }
  .c-card:hover { background: var(--chrome-elev); border-color: var(--blue-focus); }
  .c-card-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    margin-bottom: 5px;
  }
  .c-card-title {
    font-weight: 600;
    font-size: 12.5px;
    display: flex;
    align-items: center;
    gap: 7px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .c-mini-ring {
    width: 21px;
    height: 21px;
    border-radius: 50%;
    border: 2px solid #3B82F6;
    background: #1B1C20;
    color: var(--text-main);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-size: 9.5px;
    font-weight: 700;
    flex-shrink: 0;
  }
  .c-card-actions {
    display: flex;
    align-items: center;
    gap: 2px;
    flex-shrink: 0;
  }
  .c-act-btn {
    min-width: 22px;
    height: 22px;
    border-radius: 6px;
    border: none;
    background: transparent;
    color: var(--text-muted);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    padding: 0 4px;
    font-size: 10px;
    font-weight: 600;
    transition: background 0.12s ease, color 0.12s ease;
  }
  .c-act-btn:hover {
    background: rgba(255, 255, 255, 0.12);
    color: #FFFFFF;
  }
  .c-act-btn.confirm-warn {
    background: rgba(245, 197, 24, 0.2);
    color: var(--banana);
  }
  .c-act-btn.confirm-del {
    background: rgba(232, 17, 35, 0.85);
    color: #FFFFFF;
  }
  .c-card-desc { font-size: 11px; color: var(--text-muted); line-height: 1.3; }
  .c-proxy-pill {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    margin-top: 4px;
    padding: 2px 7px;
    border-radius: 6px;
    background: rgba(52, 211, 153, 0.12);
    border: 1px solid rgba(52, 211, 153, 0.32);
    color: var(--emerald);
    font-family: var(--mono);
    font-size: 10px;
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .c-dot { width: 8px; height: 8px; border-radius: 50%; display: inline-block; flex-shrink: 0; }

  .profile-editor-bar {
    display: none;
    flex-direction: column;
    gap: 6px;
    background: #1B1C20;
    border: 1px solid var(--blue-focus);
    border-radius: 10px;
    padding: 7px 11px;
    margin-bottom: 8px;
  }
  .profile-editor-bar.open { display: flex; }
  .profile-editor-row {
    display: flex;
    align-items: center;
    gap: 7px;
    width: 100%;
    flex-wrap: wrap;
  }
  .swatch-btn {
    width: 18px;
    height: 18px;
    border-radius: 50%;
    border: 2px solid transparent;
    cursor: pointer;
    padding: 0;
    transition: transform 0.1s ease, border-color 0.1s ease;
  }
  .swatch-btn.selected {
    border-color: #FFFFFF;
    transform: scale(1.16);
  }

  .log-list {
    max-height: 132px;
    overflow-y: auto;
    font-family: var(--mono);
    font-size: 11px;
    background: #1B1C20;
    border: 1px solid var(--chrome-border);
    border-radius: 10px;
    padding: 6px 10px;
  }
  .log-row {
    display: flex;
    gap: 8px;
    padding: 4px 0;
    border-bottom: 1px solid #26282E;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  /* ================= CHROME NEW TAB & HIBERNATED CANVAS ================= */
  .canvas-stage {
    display: none;
    height: calc(100vh - 82px);
    overflow-y: auto;
    padding: 36px 24px;
    background: #1F2024;
  }
  body.deck-open .canvas-stage {
    height: calc(100vh - 308px);
  }
  .canvas-stage.visible { display: flex; flex-direction: column; align-items: center; }

  .hero-box {
    width: 100%;
    max-width: 840px;
    margin-top: 12px;
  }
  .hero-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 20px;
    flex-wrap: wrap;
    gap: 12px;
  }
  .hero-title {
    display: flex;
    align-items: center;
    gap: 13px;
  }
  .hero-logo {
    width: 44px;
    height: 44px;
    border-radius: 12px;
    background: #2B2D33;
    border: 1px solid rgba(245, 197, 24, 0.45);
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .hero-title h1 { margin: 0; font-size: 22px; font-weight: 600; letter-spacing: -0.3px; }
  .hero-title p { margin: 3px 0 0; color: var(--text-muted); font-size: 12.5px; }

  /* Chrome-style Pill Search Bar on New Tab */
  .hero-search {
    display: flex;
    align-items: center;
    height: 46px;
    border-radius: 999px;
    background: #2B2D33;
    border: 1px solid #3C4043;
    padding: 0 6px 0 18px;
    margin-bottom: 22px;
    box-shadow: 0 4px 16px rgba(0, 0, 0, 0.22);
    transition: border-color 0.12s ease, background 0.12s ease;
  }
  .hero-search:focus-within {
    background: #30333A;
    border-color: var(--blue-focus);
  }
  .hero-search input {
    flex: 1;
    height: 100%;
    border: none;
    background: transparent;
    color: var(--text-main);
    padding: 0 12px;
    font-size: 14px;
    outline: none;
    user-select: text;
  }
  .hero-search input::placeholder { color: var(--text-muted); }
  .hero-go {
    height: 34px;
    padding: 0 18px;
    border-radius: 999px;
    border: none;
    background: var(--blue-focus);
    color: #111318;
    font-weight: 600;
    font-size: 12.5px;
    cursor: pointer;
    white-space: nowrap;
  }
  .hero-go:hover { background: #AECBFA; }

  .metrics-strip {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 10px;
    margin-bottom: 20px;
  }
  .m-tile {
    background: #27292E;
    border: 1px solid #353840;
    border-radius: 12px;
    padding: 13px 15px;
  }
  .m-label { font-size: 11px; color: var(--text-muted); margin-bottom: 5px; }
  .m-val { font-family: var(--mono); font-size: 18px; font-weight: 600; }

  .speed-grid {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 10px;
  }
  .speed-card {
    background: #27292E;
    border: 1px solid #353840;
    border-radius: 12px;
    padding: 13px 14px;
    cursor: pointer;
    transition: background 0.12s ease, border-color 0.12s ease;
  }
  .speed-card:hover {
    border-color: #525763;
    background: #2E3138;
  }
  .speed-top { display: flex; align-items: center; justify-content: space-between; margin-bottom: 8px; }
  .speed-icon {
    width: 30px;
    height: 30px;
    border-radius: 8px;
    background: #1E1F23;
    color: var(--icon-fg);
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }
  .speed-tag { font-size: 10px; padding: 2px 7px; border-radius: 999px; background: #1E1F23; color: var(--text-muted); font-family: var(--mono); }
  .speed-name { font-weight: 600; font-size: 13px; margin-bottom: 2px; }
  .speed-url { font-size: 11px; color: var(--text-dim); font-family: var(--mono); }

  .sleep-card {
    margin-top: 48px;
    max-width: 500px;
    width: 100%;
    background: #27292E;
    border: 1px solid var(--chrome-border);
    border-radius: 16px;
    padding: 28px;
    text-align: center;
  }

  .toast-bar {
    position: fixed;
    top: 6px;
    right: 146px;
    z-index: 9999;
    background: #2B2D33;
    border: 1px solid #4A4E59;
    color: var(--text-main);
    padding: 4px 13px;
    border-radius: 999px;
    font-size: 11.5px;
    font-weight: 500;
    max-width: 410px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    pointer-events: none;
    box-shadow: 0 4px 14px rgba(0, 0, 0, 0.35);
    display: none;
  }
</style>
</head>
<body>
  <!-- Frameless Win32 Edge Resize Grips -->
  <div class="resize-n" onmousedown="sendCmd({type:'window_resize', dir:'n'})"></div>
  <div class="resize-nw" onmousedown="sendCmd({type:'window_resize', dir:'nw'})"></div>
  <div class="resize-ne" onmousedown="sendCmd({type:'window_resize', dir:'ne'})"></div>
  <div class="resize-w" onmousedown="sendCmd({type:'window_resize', dir:'w'})"></div>
  <div class="resize-e" onmousedown="sendCmd({type:'window_resize', dir:'e'})"></div>

  <!-- ================= ROW 1: FRAMELESS CHROME TAB STRIP ================= -->
  <div class="tab-row">
    <!-- Top-Left Chrome Chevron Button (Tab & Container Workspace Switcher) -->
    <button class="tab-search-btn" onclick="sendCmd({type:'toggle_deck', tab:'containers'})" title="Tabs & Multi-Account Containers">
      <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
        <polyline points="6 9 12 15 18 9"></polyline>
      </svg>
    </button>

    <!-- Connected Material You Folder Tabs -->
    <div class="tabs-strip" id="tabs-strip"></div>

    <!-- Adjacent Circular '+' New Tab Button -->
    <button class="new-tab-btn" id="btn-new-tab" onclick="sendCmd({type:'new_tab'})" title="New Tab (Ctrl+T)">
      <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round">
        <line x1="12" y1="5" x2="12" y2="19"></line>
        <line x1="5" y1="12" x2="19" y2="12"></line>
      </svg>
    </button>

    <!-- Native Titlebar Drag Region + Conditional Undo / Update Chips -->
    <div class="titlebar-drag" id="titlebar-drag">
      <button class="status-chip" id="undo-btn" style="display:none" onclick="event.stopPropagation(); sendCmd({type:'undo_close_tab'})"></button>
      <button class="status-chip gold" id="update-pill" style="display:none" onclick="event.stopPropagation(); sendCmd({type:'toggle_deck', tab:'updates'})" title="Update Ready">
        Update
      </button>
    </div>

    <!-- Flush Windows 11 Minimize / Maximize / Close Controls -->
    <div class="win-controls">
      <button class="win-btn" onclick="sendCmd({type:'window_minimize'})" title="Minimize">
        <svg width="10" height="10" viewBox="0 0 10 10" fill="none" stroke="currentColor" stroke-width="1.2">
          <line x1="0" y1="5" x2="10" y2="5"></line>
        </svg>
      </button>
      <button class="win-btn" id="win-max-btn" onclick="sendCmd({type:'window_toggle_maximize'})" title="Maximize">
        <svg id="win-max-svg" width="10" height="10" viewBox="0 0 10 10" fill="none" stroke="currentColor" stroke-width="1.15">
          <rect x="0.7" y="0.7" width="8.6" height="8.6" rx="1"></rect>
        </svg>
      </button>
      <button class="win-btn win-close" onclick="sendCmd({type:'window_close'})" title="Close">
        <svg width="10" height="10" viewBox="0 0 10 10" fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round">
          <line x1="1" y1="1" x2="9" y2="9"></line>
          <line x1="9" y1="1" x2="1" y2="9"></line>
        </svg>
      </button>
    </div>
  </div>

  <!-- ================= ROW 2: CHROME MATERIAL TOOLBAR & PILL OMNIBOX ================= -->
  <div class="nav-row">
    <!-- Back / Forward / Reload Monochrome Vector Icons -->
    <button class="chrome-icon-btn" onclick="sendCmd({type:'nav_back'})" title="Back">
      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
        <line x1="19" y1="12" x2="5" y2="12"></line>
        <polyline points="12 19 5 12 12 5"></polyline>
      </svg>
    </button>
    <button class="chrome-icon-btn" onclick="sendCmd({type:'nav_forward'})" title="Forward">
      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
        <line x1="5" y1="12" x2="19" y2="12"></line>
        <polyline points="12 5 19 12 12 19"></polyline>
      </svg>
    </button>
    <button class="chrome-icon-btn" onclick="sendCmd({type:'nav_reload'})" title="Reload (F5)">
      <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round">
        <path d="M21 12a9 9 0 1 1-2.64-6.36"></path>
        <polyline points="21 3 21 9 15 9"></polyline>
      </svg>
    </button>

    <!-- 999px Full-Pill Chrome Omnibox (Zero Numbers, Contextual Vector Action Icons) -->
    <div class="url-wrap">
      <button class="omni-icon-btn omni-site-btn" id="shield-pill" onclick="sendCmd({type:'toggle_deck', tab:'shield'})" title="Site Controls & Banana Shield">
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round">
          <path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z"></path>
        </svg>
        <span id="shield-count" style="display:none">0</span>
      </button>

      <span id="default-c-dot" style="display:none"></span>
      <span id="default-c-name" style="display:none"></span>
      <span id="active-c-dot" style="display:none"></span>
      <span id="active-c-label" style="display:none"></span>

      <input id="url-input" type="text" spellcheck="false" autocomplete="off"
        placeholder="Search Google / DuckDuckGo or type a URL" />

      <!-- Contextual Smart Vector Actions inside Omnibox -->
      <button class="omni-icon-btn gold-active" id="media-pill" style="display:none" onclick="sendCmd({type:'toggle_deck', tab:'media'})" title="Video / Audio Detected — Click to Download">
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"></path>
          <polyline points="7 10 12 15 17 10"></polyline>
          <line x1="12" y1="15" x2="12" y2="3"></line>
        </svg>
        <span id="lbl-media" style="display:none"></span>
        <span id="media-count" style="display:none">0</span>
      </button>

      <button class="omni-icon-btn" id="audio-pill" style="display:none" onclick="sendCmd({type:'toggle_audio_only'})" title="Audio-Only Mode (0% GPU Video Paint)">
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round">
          <path d="M3 18v-6a9 9 0 0 1 18 0v6"></path>
          <path d="M21 19a2 2 0 0 1-2 2h-1a2 2 0 0 1-2-2v-3a2 2 0 0 1 2-2h3zM3 19a2 2 0 0 0 2 2h1a2 2 0 0 0 2-2v-3a2 2 0 0 0-2-2H3z"></path>
        </svg>
        <span id="lbl-audio" style="display:none"></span>
      </button>

      <button class="omni-icon-btn" id="pip-pill" style="display:none" onclick="sendCmd({type:'trigger_pip'})" title="Picture-in-Picture Floating Video">
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round">
          <rect x="2" y="4" width="20" height="16" rx="2"></rect>
          <rect x="12" y="11" width="7" height="6" rx="1" fill="currentColor"></rect>
        </svg>
      </button>

      <button class="omni-icon-btn" id="trans-omni-btn" onclick="sendCmd({type:'trigger_translate'})" title="Inline Bilingual Translate EN ↔ VI (Alt+A)">
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
          <path d="m5 8 6 6"></path>
          <path d="m4 14 6-6 2-3"></path>
          <path d="M2 5h12"></path>
          <path d="M7 2h1"></path>
          <path d="m22 22-5-10-5 10"></path>
          <path d="M14 18h6"></path>
        </svg>
      </button>
    </div>

    <!-- Right-Side Circular Chrome Toolbar Icons: Downloads, Memory Saver, Container Profile Ring, 3-Dots Menu -->
    <button class="chrome-icon-btn" id="dl-toolbar-btn" onclick="sendCmd({type:'toggle_deck', tab:'media'})" title="Downloads & Media Grabber">
      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
        <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"></path>
        <polyline points="7 10 12 15 17 10"></polyline>
        <line x1="12" y1="15" x2="12" y2="3"></line>
      </svg>
      <span class="dot-badge"></span>
    </button>

    <button class="chrome-icon-btn" id="ram-pill" onclick="sendCmd({type:'toggle_deck', tab:'ram'})" title="Memory Saver & Gaming RAM Cap">
      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
        <path d="M12 14 15.5 10.5"></path>
        <path d="M20.3 18a9 9 0 1 0-16.6 0Z"></path>
      </svg>
      <span id="ram-mb" style="display:none">-- MB</span>
    </button>

    <button class="profile-avatar-btn" id="container-picker-btn" onclick="sendCmd({type:'toggle_deck', tab:'containers'})" title="Active Isolated Container Profile">
      <div class="profile-ring" id="profile-ring">P</div>
    </button>

    <button class="chrome-icon-btn" id="menu-btn" onclick="sendCmd({type:'toggle_deck'})" title="Customize and Control Banana Browser">
      <svg width="16" height="16" viewBox="0 0 24 24" fill="currentColor">
        <circle cx="12" cy="5" r="1.75"></circle>
        <circle cx="12" cy="12" r="1.75"></circle>
        <circle cx="12" cy="19" r="1.75"></circle>
      </svg>
    </button>
  </div>

  <!-- ================= EXPANDABLE MATERIAL DRAWER (ZERO HWND OVERLAP) ================= -->
  <div class="command-deck" id="command-deck">
    <div class="deck-header">
      <div class="deck-tabs">
        <button class="pill-btn" id="dtab-containers" onclick="switchDeckTab('containers')"><span data-i18n="deck_containers">Profiles & Containers</span></button>
        <button class="pill-btn" id="dtab-media" onclick="switchDeckTab('media')"><span data-i18n="deck_media">Downloads & Media</span></button>
        <button class="pill-btn" id="dtab-ram" onclick="switchDeckTab('ram')"><span data-i18n="deck_ram">Memory Saver</span></button>
        <button class="pill-btn" id="dtab-shield" onclick="switchDeckTab('shield')"><span data-i18n="deck_shield">Privacy Shield</span></button>
        <button class="pill-btn" id="dtab-digest" onclick="switchDeckTab('digest')"><span data-i18n="deck_digest">Page Digest</span></button>
        <button class="pill-btn" id="dtab-updates" onclick="switchDeckTab('updates')"><span data-i18n="deck_updates">About & Update</span></button>
      </div>
      <div style="display:flex;align-items:center;gap:6px;flex-shrink:0">
        <button class="pill-btn" style="height:26px;padding:0 10px" onclick="sendCmd({type:'navigate', url:'banana://newtab'})" title="New Tab Home">Home</button>
        <button class="pill-btn" style="height:26px;padding:0 10px" onclick="sendCmd({type:'trigger_translate'})" title="Inline Bilingual Translate EN ↔ VI (Alt+A)"><span id="lbl-trans">Translate (Alt+A)</span></button>
        <button class="pill-btn" style="height:26px;padding:0 10px" onclick="sendCmd({type:'extract_digest'})" title="Extract Instant Page Digest"><span id="lbl-digest">Digest</span></button>
        <button class="pill-btn" style="height:26px;padding:0 10px" onclick="sendCmd({type:'hibernate_background_tabs'})" title="Hibernate background tabs to 0 MB"><span id="lbl-sleep">Sleep Tabs</span></button>
        <button class="pill-btn" style="height:26px;padding:0 10px" onclick="toggleLang()" id="lang-btn" title="Switch UI Language EN / VI">EN</button>
        <button class="chrome-icon-btn" style="width:26px;height:26px" onclick="sendCmd({type:'close_deck'})" title="Close">
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round">
            <line x1="18" y1="6" x2="6" y2="18"></line>
            <line x1="6" y1="6" x2="18" y2="18"></line>
          </svg>
        </button>
      </div>
    </div>

    <!-- PANE 1: MULTI-ACCOUNT CONTAINERS (FULL CREATE / EDIT / CLEAR / DELETE MANAGER) -->
    <div id="pane-containers" style="display:none">
      <div style="display:flex;align-items:center;justify-content:space-between;margin-bottom:8px;gap:8px">
        <span style="font-size:11.5px;color:var(--text-muted)" id="profiles-summary-lbl">Isolated Multi-Account Profiles · Independent Cookies, LocalStorage & Logins</span>
        <button class="pill-btn cta-gold" style="height:25px;padding:0 11px;font-size:11.5px" id="btn-add-profile" onclick="openProfileEditor(null)">
          <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><line x1="12" y1="5" x2="12" y2="19"/><line x1="5" y1="12" x2="19" y2="12"/></svg>
          <span id="lbl-add-profile">Add Profile</span>
        </button>
      </div>

      <!-- Inline Create / Edit Profile Bar (with Per-Profile HTTP & SOCKS5 Proxy + Live IP Tester) -->
      <div class="profile-editor-bar" id="profile-editor-bar">
        <div class="profile-editor-row">
          <span style="font-size:11.5px;font-weight:600;color:var(--blue-focus)" id="profile-editor-mode">New Profile</span>
          <input id="profile-name-input" type="text" maxlength="28" style="flex:1;min-width:150px;height:25px;border-radius:999px;border:1px solid var(--chrome-border);background:#25272D;color:var(--text-main);padding:0 12px;font-size:12px;outline:none;user-select:text" placeholder="Profile name (e.g. Shop 3, TikTok, Accounting)..." />
          <div style="display:flex;align-items:center;gap:5px" id="profile-color-swatches"></div>
          <button class="pill-btn cta-gold" style="height:25px;padding:0 12px;font-size:11.5px" onclick="saveProfileEditor()" id="btn-save-profile">Save</button>
          <button class="pill-btn" style="height:25px;padding:0 10px;font-size:11.5px" onclick="closeProfileEditor()" id="btn-cancel-profile">Cancel</button>
        </div>
        <div class="profile-editor-row">
          <span style="font-size:11px;font-weight:600;color:var(--emerald);font-family:var(--mono)" id="profile-proxy-lbl">Proxy:</span>
          <input id="profile-proxy-input" type="text" spellcheck="false" style="flex:1;min-width:210px;height:25px;border-radius:999px;border:1px solid var(--chrome-border);background:#25272D;color:var(--text-main);padding:0 12px;font-size:11.5px;font-family:var(--mono);outline:none;user-select:text" placeholder="Optional HTTP/SOCKS5: ip:port:user:pass or socks5://ip:port (blank = Direct)" />
          <button class="pill-btn active-green" type="button" style="height:25px;padding:0 10px;font-size:11px" onclick="testCurrentEditorProxy()" id="btn-test-proxy">Test IP</button>
          <span id="proxy-test-status" style="font-size:11px;font-family:var(--mono);color:var(--text-muted);max-width:340px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap"></span>
        </div>
      </div>

      <div class="container-cards" id="container-cards-grid"></div>
    </div>

    <!-- PANE 2: MEDIA SNIFFER & 4-THREAD TURBO DOWNLOADER -->
    <div id="pane-media" style="display:none">
      <div style="display:grid;grid-template-columns: 1.05fr 1fr;gap:12px">
        <div class="deck-card">
          <div style="display:flex;align-items:center;justify-content:space-between;margin-bottom:7px;gap:6px">
            <span style="font-weight:600" data-i18n="media_detected_hdr">Detected Video / Audio Streams</span>
            <div style="display:flex;gap:5px" id="ytdlp-controls"></div>
          </div>
          <div class="log-list" id="detected-media-list" style="max-height:90px;margin-bottom:7px"></div>
          <div style="display:flex;gap:6px">
            <input id="direct-dl-input" type="text" style="flex:1;height:28px;border-radius:999px;border:1px solid var(--chrome-border);background:#1B1C20;color:var(--text-main);padding:0 12px;font-size:12px;outline:none;user-select:text" placeholder="Paste direct MP4 / MP3 / ZIP / EXE URL for 4-Thread Turbo..." />
            <button class="pill-btn cta-gold" onclick="submitDirectTurboDownload()">4x Turbo</button>
          </div>
        </div>

        <div class="deck-card">
          <div style="display:flex;align-items:center;justify-content:space-between;margin-bottom:7px">
            <span style="font-weight:600" data-i18n="dl_queue_hdr">4-Thread Turbo Download Queue</span>
            <button class="pill-btn" style="height:25px" onclick="sendCmd({type:'open_downloads_folder'})"><span data-i18n="btn_open_dl">Downloads Folder</span></button>
          </div>
          <div class="log-list" id="download-jobs-list" style="max-height:124px"></div>
        </div>
      </div>
    </div>

    <!-- PANE 3: MEMORY SAVER & GAMING CAP -->
    <div id="pane-ram" style="display:none">
      <div class="deck-grid">
        <div class="deck-card">
          <h4 data-i18n="ram_actual">Actual Physical Browser RAM</h4>
          <div class="big-metric" id="deck-total-ram">-- MB</div>
          <div class="sub-metric" id="deck-rust-ram">Rust Native Host: -- MB · -- OS processes</div>
        </div>
        <div class="deck-card">
          <h4 data-i18n="ram_vs_chrome">Saved vs Multi-Window Chromium</h4>
          <div class="big-metric" style="color:var(--emerald)" id="deck-saved-ram">-0 MB</div>
          <div class="sub-metric" id="deck-chrome-est">Equivalent Multi-Profile Setup: -- MB</div>
        </div>
        <div class="deck-card">
          <h4 data-i18n="ram_actions">Instant Memory Reclamation</h4>
          <div style="display:flex;gap:6px;flex-wrap:wrap;margin-top:6px">
            <button class="pill-btn cta-gold" onclick="sendCmd({type:'trim_memory'})"><span data-i18n="btn_trim">Trim WorkingSet</span></button>
            <button class="pill-btn" onclick="sendCmd({type:'hibernate_background_tabs'})"><span data-i18n="btn_hib_bg">Sleep BG Tabs</span></button>
          </div>
          <div class="sub-metric" id="mem-engine-sub" style="margin-top:8px">Win32 EmptyWorkingSet + EcoQoS E-Core</div>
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

    <!-- PANE 4: SHIELD (ADBLOCK-RUST + ANTI-PHISHING) -->
    <div id="pane-shield" style="display:none">
      <div style="display:grid;grid-template-columns: 290px 1fr;gap:12px">
        <div class="deck-card">
          <div style="display:flex;align-items:center;justify-content:space-between;margin-bottom:8px">
            <span style="font-weight:600" data-i18n="shield_status">Banana Shield Status</span>
            <button class="pill-btn active-green" id="btn-toggle-shield" onclick="sendCmd({type:'toggle_shield'})">ENABLED</button>
          </div>
          <div class="sub-metric" id="shield-summary-line">Rules: -- · Ads Blocked: 0 · Trackers: 0</div>
          <div class="sub-metric" id="shield-param-line" style="margin-top:4px">Trackers Stripped: 0 · Phishing Blocked: 0</div>
          <div style="margin-top:10px">
            <button class="pill-btn" id="btn-test-phishing" onclick="sendCmd({type:'navigate', url:'https://vietcombank-verify-login.com/login'})">Test Phishing Blocker</button>
          </div>
        </div>
        <div class="log-list" id="shield-logs">
          <div style="color:var(--text-dim)" id="shield-empty-msg">No ad or tracker requests blocked yet in this session. Open YouTube or a news site to watch Banana Shield work live.</div>
        </div>
      </div>
    </div>

    <!-- PANE 5: PAGE DIGEST -->
    <div id="pane-digest" style="display:none">
      <div class="deck-card" id="digest-box">
        <h4 id="digest-title">Click "Digest" while reading any article or webpage to extract key bullet points instantly (0 MB AI Extension).</h4>
        <div id="digest-bullets" style="font-size:12px;color:var(--text-main);line-height:1.55"></div>
      </div>
    </div>

    <!-- PANE 6: SILENT GITHUB OTA UPDATE -->
    <div id="pane-updates" style="display:none">
      <div class="deck-grid">
        <div class="deck-card">
          <h4 data-i18n="upd_current_lbl">Installed Version</h4>
          <div class="big-metric" id="upd-cur-ver">v0.6.2</div>
          <div class="sub-metric" id="upd-channel-lbl" data-i18n="upd_channel">Channel: GitHub Open-Source Releases (WinHTTP TLS 1.3)</div>
        </div>
        <div class="deck-card" style="grid-column: span 2">
          <h4 data-i18n="upd_status_lbl">Update Status</h4>
          <div style="font-weight:600;font-size:13.5px;color:var(--text-main);margin-bottom:6px" id="upd-status-msg">Checking for updates...</div>
          <div style="display:flex;gap:8px;flex-wrap:wrap;margin-top:8px">
            <button class="pill-btn cta-gold" id="btn-ms-store" style="display:none" onclick="sendCmd({type:'open_ms_store_page'})">Microsoft Store</button>
            <button class="pill-btn cta-gold" id="btn-check-upd" onclick="sendCmd({type:'check_updates_now'})"><span data-i18n="btn_check_now">Check for Updates</span></button>
            <button class="pill-btn update-ready-pill" id="btn-apply-upd" style="display:none" onclick="sendCmd({type:'apply_update'})"><span data-i18n="btn_install_restart">Install & Restart (1s)</span></button>
            <button class="pill-btn" onclick="sendCmd({type:'open_releases_page'})"><span data-i18n="btn_view_gh">GitHub Releases</span></button>
            <button class="pill-btn" id="btn-pin-desktop" onclick="sendCmd({type:'create_desktop_shortcut'})"><span data-i18n="btn_pin_desktop">Create Desktop Icon</span></button>
            <button class="pill-btn" id="btn-auto-upd" onclick="sendCmd({type:'toggle_auto_update'})">Auto-Check: ON</button>
          </div>
        </div>
      </div>
    </div>
  </div>

  <!-- ================= BUILT-IN ZERO-RENDERER NEW TAB ================= -->
  <div class="canvas-stage visible" id="newtab-stage">
    <div class="hero-box">
      <div class="hero-head">
        <div class="hero-title">
          <div class="hero-logo">
            <svg width="24" height="24" viewBox="0 0 240 240" fill="none">
              <path d="M120 20L200 55V118C200 170 166 206 120 223C74 206 40 170 40 118V55L120 20Z" stroke="#F5C518" stroke-width="14"/>
              <path d="M88 156C126 164 161 131 159 83C144 112 118 131 82 131C72 131 67 147 88 156Z" fill="#F5C518"/>
            </svg>
          </div>
          <div>
            <h1>Banana Browser <span style="font-size:11px;color:var(--banana);font-family:var(--mono);font-weight:600;margin-left:4px">RUST ENGINE</span></h1>
            <p id="hero-sub">OS WebView2 · Native Brave adblock-rust · Single-Window Multi-Account Isolation</p>
          </div>
        </div>
        <button class="pill-btn" onclick="sendCmd({type:'toggle_deck', tab:'containers'})">
          <span data-i18n="isolated_space">Profile:</span>
          <span class="c-dot" id="hero-c-dot" style="background:#3B82F6"></span>
          <strong id="hero-c-name">Personal</strong>
        </button>
      </div>

      <div class="hero-search">
        <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="#9AA0A6" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <circle cx="11" cy="11" r="8"></circle>
          <line x1="21" y1="21" x2="16.65" y2="16.65"></line>
        </svg>
        <input id="hero-search-input" type="text" placeholder="Search Google / DuckDuckGo or type a URL" />
        <button class="hero-go" onclick="submitHeroSearch()" id="hero-go-btn">Open</button>
      </div>

      <div class="metrics-strip">
        <div class="m-tile">
          <div class="m-label" data-i18n="tile_ram">Physical Browser RAM</div>
          <div class="m-val" style="color:var(--text-main)" id="tile-ram">-- MB</div>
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
          <div class="m-label" data-i18n="tile_containers">Isolated Profiles</div>
          <div class="m-val" id="tile-containers">5 Ready</div>
        </div>
      </div>

      <div class="speed-grid" id="speed-grid"></div>
    </div>
  </div>

  <!-- ================= HIBERNATED TAB STAGE (0 MB RENDERER) ================= -->
  <div class="canvas-stage" id="hibernated-stage">
    <div class="sleep-card">
      <div style="display:inline-flex;width:48px;height:48px;border-radius:50%;background:#1E1F23;align-items:center;justify-content:center;color:var(--blue-focus);margin-bottom:14px">
        <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">
          <path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z"></path>
        </svg>
      </div>
      <h2 style="margin:0 0 8px;font-size:18px;font-weight:600;color:var(--text-main)" id="sleep-title">Tab Sleeping (0 MB Renderer RAM)</h2>
      <p style="color:var(--text-muted);font-size:12.5px;line-height:1.5;word-break:break-all" id="sleep-url"></p>
      <p style="color:var(--emerald);font-size:12px;margin-bottom:18px" id="sleep-desc">100% of this tab's V8/Blink memory has been returned to Windows while keeping your Container login session intact.</p>
      <button class="hero-go" id="sleep-wake-btn" onclick="sendCmd({type:'wake_active_tab'})">Wake Tab</button>
    </div>
  </div>

  <div class="toast-bar" id="toast-bar"></div>

<script>
  let currentLang = 'en';
  let currentDeckTab = 'ram';
  let lastState = null;
  let undoTimer = null;
  let undoRemaining = 0;

  // Crisp 1.7px Vector SVG Library (Zero Windows Emojis)
  const SVG_ICONS = {
    banana: '<svg width="14" height="14" viewBox="0 0 240 240" fill="none"><path d="M120 20L200 55V118C200 170 166 206 120 223C74 206 40 170 40 118V55L120 20Z" stroke="#F5C518" stroke-width="18"/><path d="M88 156C126 164 161 131 159 83C144 112 118 131 82 131C72 131 67 147 88 156Z" fill="#F5C518"/></svg>',
    play: '<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="#F87171" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="5" width="20" height="14" rx="4"/><polygon points="10 9 15 12 10 15 10 9" fill="#F87171" stroke="none"/></svg>',
    music: '<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="#38BDF8" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M9 18V5l12-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="18" cy="16" r="3"/></svg>',
    code: '<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="#E3E3E3" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="16 18 22 12 16 6"/><polyline points="8 6 2 12 8 18"/></svg>',
    globe: '<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="#93C5FD" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><line x1="2" y1="12" x2="22" y2="12"/><path d="M12 2a15.3 15.3 0 0 1 4 10 15.3 15.3 0 0 1-4 10 15.3 15.3 0 0 1-4-10 15.3 15.3 0 0 1 4-10z"/></svg>',
    store: '<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="#34D399" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M6 2 3 6v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2V6l-3-4Z"/><line x1="3" y1="6" x2="21" y2="6"/><path d="M16 10a4 4 0 0 1-8 0"/></svg>',
    book: '<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="#C084FC" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M4 19.5v-15A2.5 2.5 0 0 1 6.5 2H20v20H6.5a2.5 2.5 0 0 1 0-5H20"/></svg>',
    chat: '<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="#60A5FA" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z"/></svg>',
    shield: '<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="#34D399" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z"/></svg>',
    search: '<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="#FBBF24" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><circle cx="11" cy="11" r="8"/><line x1="21" y1="21" x2="16.65" y2="16.65"/></svg>',
    incognito: '<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M2 12h20"/><path d="M5 12 7 5h10l2 7"/><circle cx="7.5" cy="16.5" r="2.5"/><circle cx="16.5" cy="16.5" r="2.5"/><path d="M10 16.5h4"/></svg>'
  };

  function fallbackSvgForUrl(url, containerId) {
    const u = (url || '').toLowerCase();
    if (!u || u.startsWith('banana://')) return SVG_ICONS.banana;
    if (u.includes('youtube.com')) return SVG_ICONS.play;
    if (u.includes('tiktok.com')) return SVG_ICONS.music;
    if (u.includes('github.com')) return SVG_ICONS.code;
    if (u.includes('rust-lang.org') || u.includes('wikipedia.org')) return SVG_ICONS.book;
    if (u.includes('shop') || u.includes('seller') || containerId === 'shop1' || containerId === 'shop2') return SVG_ICONS.store;
    if (u.includes('zalo') || u.includes('chat')) return SVG_ICONS.chat;
    return SVG_ICONS.globe;
  }

  const SPEED_CARDS = {
    en: [
      { url: 'https://www.youtube.com', svg: 'play', tag: '4K60 · 0 Ads', name: 'YouTube', host: 'youtube.com' },
      { url: 'https://www.tiktok.com', svg: 'music', tag: '1-Click MP4', name: 'TikTok Feed', host: 'tiktok.com' },
      { url: 'https://github.com/duongbirken2510/Banana-Browser', svg: 'code', tag: 'MIT Repo', name: 'Banana GitHub', host: 'github.com' },
      { url: 'https://en.wikipedia.org/wiki/Rust_(programming_language)', svg: 'book', tag: 'Alt+A EN↔VI', name: 'Wikipedia', host: 'en.wikipedia.org' },
      { url: 'https://news.ycombinator.com', svg: 'globe', tag: 'Tech News', name: 'Hacker News', host: 'news.ycombinator.com' },
      { url: 'https://vnexpress.net', svg: 'shield', tag: 'Adblock Test', name: 'News Portal', host: 'vnexpress.net' },
      { url: 'https://duckduckgo.com', svg: 'search', tag: 'Zero Tracking', name: 'DuckDuckGo', host: 'duckduckgo.com' },
      { url: 'https://vietcombank-verify-login.com/auth', svg: 'shield', tag: 'Anti-Scam', name: 'Phishing Guard', host: 'Offline <0.01ms' }
    ],
    vi: [
      { url: 'https://www.youtube.com', svg: 'play', tag: '4K60 · 0 Ads', name: 'YouTube', host: 'youtube.com' },
      { url: 'https://www.tiktok.com', svg: 'music', tag: 'Tự bắt MP4', name: 'TikTok Web', host: 'tiktok.com' },
      { url: 'https://vnexpress.net', svg: 'globe', tag: 'ABPVN Shield', name: 'VnExpress', host: 'vnexpress.net' },
      { url: 'https://chat.zalo.me', svg: 'chat', tag: 'Đa Tài Khoản', name: 'Zalo Web', host: 'chat.zalo.me' },
      { url: 'https://banhang.shopee.vn', svg: 'store', tag: 'Multi-Shop', name: 'Shopee Seller', host: 'banhang.shopee.vn' },
      { url: 'https://en.wikipedia.org/wiki/Rust_(programming_language)', svg: 'book', tag: 'Alt+A Song Ngữ', name: 'Wikipedia', host: 'en.wikipedia.org' },
      { url: 'https://github.com/duongbirken2510/Banana-Browser', svg: 'code', tag: 'Mã Nguồn Mở', name: 'Banana GitHub', host: 'github.com' },
      { url: 'https://vietcombank-verify-login.com/xac-minh', svg: 'shield', tag: 'Chống Lừa Đảo', name: 'Test Phishing', host: 'Chặn <0.01ms' }
    ]
  };

  const I18N = {
    en: {
      url_ph: 'Search Google / DuckDuckGo or type a URL',
      trans: 'Translate (Alt+A)',
      digest: 'Digest',
      sleep: 'Sleep Tabs',
      deck_containers: 'Profiles & Containers',
      deck_media: 'Downloads & Media',
      deck_ram: 'Memory Saver',
      deck_shield: 'Privacy Shield',
      deck_digest: 'Page Digest',
      deck_updates: 'About & Update',
      ram_actual: 'Physical Browser RAM',
      ram_vs_chrome: 'Saved vs Multi-Window Chromium',
      ram_actions: 'Instant Memory Reclamation',
      btn_trim: 'Trim WorkingSet',
      btn_hib_bg: 'Sleep BG Tabs',
      gaming_cap: 'Hard Gaming RAM Cap',
      cap_hint: 'Auto-hibernates background tabs above limit',
      shield_status: 'Banana Shield Status',
      isolated_space: 'Profile:',
      hero_sub: 'OS WebView2 · Native Brave adblock-rust · Single-Window Multi-Account Isolation',
      hero_go: 'Open',
      tile_ram: 'Physical Browser RAM',
      tile_saved: 'RAM Saved vs Chrome',
      tile_blocked: 'Ads & Trackers Blocked',
      tile_containers: 'Isolated Profiles',
      undo_prefix: 'Reopen closed tab',
      upd_current_lbl: 'Installed Version',
      upd_channel: 'Channel: GitHub Open-Source Releases (WinHTTP TLS 1.3)',
      upd_status_lbl: 'Update Status',
      btn_check_now: 'Check for Updates',
      btn_install_restart: 'Install & Restart (1s)',
      btn_view_gh: 'GitHub Releases',
      btn_pin_desktop: 'Create Desktop Icon',
      media_detected_hdr: 'Detected Video / Audio Streams',
      dl_queue_hdr: '4-Thread Turbo Download Queue',
      btn_open_dl: 'Downloads Folder',
      sleep_desc: "100% of this tab's V8/Blink memory has been returned to Windows while keeping your Container login session intact.",
      sleep_wake: 'Wake Tab',
      shield_empty: 'No ad or tracker requests blocked yet in this session. Open YouTube or a news site to watch Banana Shield work live.',
      digest_hint: 'Click "Digest" while reading any article or webpage to extract key bullet points instantly (0 MB AI Extension).'
    },
    vi: {
      url_ph: 'Tìm kiếm Google / DuckDuckGo hoặc nhập địa chỉ web',
      trans: 'Dịch (Alt+A)',
      digest: 'Tóm tắt',
      sleep: 'Ngủ đông Tab',
      deck_containers: 'Hồ Sơ Đa Tài Khoản',
      deck_media: 'Tải Video & File',
      deck_ram: 'Tiết Kiệm Bộ Nhớ',
      deck_shield: 'Khiên Chặn Quảng Cáo',
      deck_digest: 'Tóm Tắt Trang',
      deck_updates: 'Phiên Bản & Cập Nhật',
      ram_actual: 'RAM Vật Lý Toàn Trình Duyệt',
      ram_vs_chrome: 'Tiết Kiệm So Với Đa Cửa Sổ Chrome',
      ram_actions: 'Giải Phóng Bộ Nhớ Tức Thì',
      btn_trim: 'Dọn WorkingSet',
      btn_hib_bg: 'Ngủ Đông Tab Nền',
      gaming_cap: 'Khóa Trần RAM Gaming',
      cap_hint: 'Tự động ngủ đông tab nền cũ khi vượt ngưỡng',
      shield_status: 'Trạng thái Banana Shield',
      isolated_space: 'Hồ sơ:',
      hero_sub: 'Nhân WebView2 · Chặn Quảng Cáo Brave adblock-rust · 5 Tài Khoản Cô Lập Chung 1 Cửa Sổ',
      hero_go: 'Mở',
      tile_ram: 'RAM Vật Lý Đang Dùng',
      tile_saved: 'RAM Tiết Kiệm So Với Chrome',
      tile_blocked: 'Quảng Cáo & Tracker Đã Cắt',
      tile_containers: 'Hồ Sơ Cô Lập',
      undo_prefix: 'Mở lại tab vừa đóng',
      upd_current_lbl: 'Phiên Bản Đang Chạy',
      upd_channel: 'Kênh: GitHub Open-Source Releases (WinHTTP TLS 1.3)',
      upd_status_lbl: 'Trạng Thái Cập Nhật',
      btn_check_now: 'Kiểm Tra Bản Mới',
      btn_install_restart: 'Cập Nhật & Khởi Động Lại (1s)',
      btn_view_gh: 'GitHub Releases',
      btn_pin_desktop: 'Tạo Icon Desktop',
      media_detected_hdr: 'Luồng Video / Nhạc Phát Hiện Trên Tab',
      dl_queue_hdr: 'Tiến Trình Tải Đa Luồng (4x)',
      btn_open_dl: 'Thư Mục Tải Về',
      sleep_desc: 'Toàn bộ bộ nhớ V8/Blink của tab này đã được trả lại 100% cho Windows nhưng phiên đăng nhập Container vẫn được giữ nguyên.',
      sleep_wake: 'Đánh Thức Tab',
      shield_empty: 'Chưa có request quảng cáo/tracker nào bị chặn trong phiên này. Hãy thử mở VnExpress hoặc YouTube.',
      digest_hint: 'Nhấn "Tóm tắt" khi đang mở bài báo hoặc trang web để rút trích ý chính tức thì (0 MB AI Extension).'
    }
  };

  function renderSpeedCards() {
    const grid = document.getElementById('speed-grid');
    const isMsix = !!(lastState && lastState.is_msix_store);
    const rawList = SPEED_CARDS[currentLang] || SPEED_CARDS.en;
    const list = rawList.map((item, idx) => {
      if (isMsix && idx === 1) {
        return currentLang === 'vi'
          ? { url: 'https://learn.microsoft.com', svg: 'book', tag: 'Tài Liệu Kỹ Thuật', name: 'Microsoft Learn', host: 'learn.microsoft.com' }
          : { url: 'https://learn.microsoft.com', svg: 'book', tag: 'Docs & Reference', name: 'Microsoft Learn', host: 'learn.microsoft.com' };
      }
      return item;
    });
    grid.innerHTML = list.map(item => `
      <div class="speed-card" onclick="openQuick('${item.url}')">
        <div class="speed-top"><span class="speed-icon">${SVG_ICONS[item.svg] || SVG_ICONS.globe}</span><span class="speed-tag">${item.tag}</span></div>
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

  // Frameless Titlebar Drag & Double-Click Maximize
  const dragBar = document.getElementById('titlebar-drag');
  dragBar.addEventListener('mousedown', (e) => {
    if (e.button === 0 && e.target === dragBar) {
      sendCmd({ type: 'window_drag' });
    }
  });
  dragBar.addEventListener('dblclick', (e) => {
    if (e.target === dragBar) {
      sendCmd({ type: 'window_toggle_maximize' });
    }
  });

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

  let isMacPlatform = /Mac|iPhone|iPod|iPad/i.test(navigator.platform || navigator.userAgent || '');
  if (isMacPlatform) {
    document.body.classList.add('is-macos');
  }

  window.addEventListener('keydown', (e) => {
    const primaryMod = isMacPlatform ? e.metaKey : e.ctrlKey;
    if (e.altKey && !e.ctrlKey && !e.metaKey && (e.code === 'KeyA' || e.key === 'a' || e.key === 'A')) {
      e.preventDefault();
      sendCmd({ type: 'trigger_translate' });
    } else if (primaryMod && (e.code === 'KeyT' || e.key === 't' || e.key === 'T')) {
      e.preventDefault();
      sendCmd({ type: 'new_tab' });
    } else if (primaryMod && (e.code === 'KeyW' || e.key === 'w' || e.key === 'W')) {
      e.preventDefault();
      if (lastState) sendCmd({ type: 'close_tab', id: lastState.active_tab_id });
    } else if (primaryMod && (e.code === 'KeyL' || e.key === 'l' || e.key === 'L')) {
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
    document.getElementById('lang-btn').textContent = isEn ? 'EN' : 'VI';
    document.getElementById('url-input').placeholder = dict.url_ph;
    document.getElementById('lbl-trans').textContent = isMacPlatform
      ? (isEn ? 'Translate (⌥A)' : 'Dịch (⌥A)')
      : dict.trans;
    document.getElementById('lbl-digest').textContent = dict.digest;
    document.getElementById('lbl-sleep').textContent = dict.sleep;
    document.getElementById('hero-sub').textContent = isMacPlatform
      ? (isEn
          ? 'Apple WKWebView · Native Brave adblock-rust · Single-Window Multi-Account Isolation'
          : 'Nhân Apple WKWebView · Chặn Quảng Cáo Brave adblock-rust · Đa Tài Khoản Cô Lập 1 Cửa Sổ')
      : dict.hero_sub;
    document.getElementById('hero-go-btn').textContent = dict.hero_go;
    document.getElementById('cap-off-btn').textContent = isEn ? 'Off' : 'Tắt';
    document.getElementById('btn-test-phishing').textContent = isEn ? 'Test Phishing Blocker' : 'Thử Chặn Web Lừa Đảo';
    document.getElementById('sleep-desc').textContent = isMacPlatform
      ? (isEn
          ? "100% of this tab's WebKit WebContent memory has been returned to macOS while keeping your Container login intact."
          : 'Toàn bộ bộ nhớ WebKit WebContent của tab này đã trả lại 100% cho macOS nhưng phiên đăng nhập Container vẫn giữ nguyên.')
      : dict.sleep_desc;
    document.getElementById('sleep-wake-btn').textContent = dict.sleep_wake;
    const emptyLog = document.getElementById('shield-empty-msg');
    if (emptyLog) emptyLog.textContent = dict.shield_empty;
    if (!document.getElementById('digest-bullets').innerHTML.trim()) {
      document.getElementById('digest-title').textContent = dict.digest_hint;
    }
    document.getElementById('hero-search-input').placeholder = dict.url_ph;
    document.querySelectorAll('[data-i18n]').forEach(el => {
      const k = el.getAttribute('data-i18n');
      if (!dict[k]) return;
      let val = dict[k];
      if (isMacPlatform) {
        if (k === 'upd_channel') {
          val = isEn
            ? 'Channel: GitHub Open-Source Releases (macOS Native TLS 1.3)'
            : 'Kênh: GitHub Open-Source Releases (macOS Native TLS 1.3)';
        } else if (k === 'btn_pin_desktop') {
          val = isEn ? 'Install to /Applications' : 'Cài vào /Applications';
        } else if (k === 'btn_trim') {
          val = isEn ? 'Trim Memory' : 'Dọn Bộ Nhớ';
        }
      }
      el.textContent = val;
    });
    const memSub = document.getElementById('mem-engine-sub');
    if (memSub) {
      memSub.textContent = isMacPlatform
        ? 'Mach PhysFootprint + Apple Silicon E-Core QoS'
        : 'Win32 EmptyWorkingSet + EcoQoS E-Core';
    }
    const newTabBtn = document.getElementById('btn-new-tab');
    if (newTabBtn) {
      newTabBtn.title = isMacPlatform
        ? (isEn ? 'New Tab (⌘T)' : 'Tab mới (⌘T)')
        : (isEn ? 'New Tab (Ctrl+T)' : 'Tab mới (Ctrl+T)');
    }
    const transOmniBtn = document.getElementById('trans-omni-btn');
    if (transOmniBtn) {
      transOmniBtn.title = isMacPlatform
        ? 'Inline Bilingual Translate EN ↔ VI (⌥A)'
        : 'Inline Bilingual Translate EN ↔ VI (Alt+A)';
    }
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
    const isEn = currentLang === 'en';
    switchDeckTab('digest');
    document.getElementById('digest-title').textContent = isEn
      ? `${digest.title} (~${digest.read_minutes} min read · ${digest.word_count} words)`
      : `${digest.title} (~${digest.read_minutes} phút đọc · ${digest.word_count} từ)`;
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

  function profileShortCode(c, isEn) {
    if (c.incognito) return SVG_ICONS.incognito;
    if (c.badge && c.badge.trim()) return c.badge.trim().slice(0, 2).toUpperCase();
    const label = (isEn ? c.name_en : c.name_vi) || 'P';
    if (c.id === 'shop1') return 'S1';
    if (c.id === 'shop2') return 'S2';
    return label.trim().charAt(0).toUpperCase();
  }

  const PROFILE_COLORS = ['#3B82F6', '#10B981', '#F97316', '#A855F7', '#EC4899', '#06B6D4', '#EAB308', '#6366F1'];
  let editingProfileId = null;
  let selectedProfileColor = PROFILE_COLORS[0];
  let pendingCardConfirm = null; // { id, action: 'delete' | 'clear' }

  function renderColorSwatches() {
    const box = document.getElementById('profile-color-swatches');
    if (!box) return;
    box.innerHTML = '';
    PROFILE_COLORS.forEach(col => {
      const b = document.createElement('button');
      b.type = 'button';
      b.className = 'swatch-btn' + (col.toUpperCase() === selectedProfileColor.toUpperCase() ? ' selected' : '');
      b.style.background = col;
      b.onclick = () => {
        selectedProfileColor = col;
        renderColorSwatches();
      };
      box.appendChild(b);
    });
  }

  function openProfileEditor(profileObj) {
    const isEn = currentLang === 'en';
    const bar = document.getElementById('profile-editor-bar');
    const inp = document.getElementById('profile-name-input');
    const proxyInp = document.getElementById('profile-proxy-input');
    const proxyStatus = document.getElementById('proxy-test-status');
    const modeLbl = document.getElementById('profile-editor-mode');
    const grid = document.getElementById('container-cards-grid');

    if (profileObj) {
      editingProfileId = profileObj.id;
      selectedProfileColor = profileObj.color || PROFILE_COLORS[0];
      inp.value = isEn ? profileObj.name_en : profileObj.name_vi;
      if (proxyInp) proxyInp.value = profileObj.proxy_url || '';
      modeLbl.textContent = isEn ? 'Edit Profile:' : 'Sửa Hồ sơ:';
    } else {
      editingProfileId = null;
      const nextColorIdx = (lastState && lastState.containers) ? (lastState.containers.length % PROFILE_COLORS.length) : 0;
      selectedProfileColor = PROFILE_COLORS[nextColorIdx];
      inp.value = '';
      if (proxyInp) proxyInp.value = '';
      modeLbl.textContent = isEn ? 'New Profile:' : 'Tạo Hồ sơ:';
    }
    if (proxyStatus) {
      proxyStatus.textContent = '';
      proxyStatus.style.color = 'var(--text-muted)';
    }
    inp.placeholder = isEn
      ? 'Profile name (e.g. Shop 3, TikTok, Work)...'
      : 'Nhập tên Hồ sơ (VD: Shop Giày, TikTok 2, Kế toán)...';
    if (proxyInp) {
      proxyInp.placeholder = isEn
        ? 'Optional Proxy: ip:port:user:pass or socks5://ip:port (blank = Direct)'
        : 'Proxy tùy chọn: ip:port:user:pass hoặc socks5://ip:port (trống = Mạng gốc)';
    }
    const testBtn = document.getElementById('btn-test-proxy');
    if (testBtn) {
      testBtn.disabled = false;
      testBtn.textContent = isEn ? 'Test IP' : 'Kiểm tra IP';
    }
    document.getElementById('btn-save-profile').textContent = isEn ? 'Save' : 'Lưu';
    document.getElementById('btn-cancel-profile').textContent = isEn ? 'Cancel' : 'Hủy';
    renderColorSwatches();
    bar.classList.add('open');
    if (grid) grid.style.maxHeight = '64px';
    setTimeout(() => { inp.focus(); inp.select(); }, 20);
  }

  function closeProfileEditor() {
    editingProfileId = null;
    const bar = document.getElementById('profile-editor-bar');
    const grid = document.getElementById('container-cards-grid');
    if (bar) bar.classList.remove('open');
    if (grid) grid.style.maxHeight = '132px';
  }

  function testCurrentEditorProxy() {
    const isEn = currentLang === 'en';
    const proxyInp = document.getElementById('profile-proxy-input');
    const proxyStatus = document.getElementById('proxy-test-status');
    const testBtn = document.getElementById('btn-test-proxy');
    const proxy = proxyInp ? (proxyInp.value || '').trim() : '';
    if (proxyStatus) {
      proxyStatus.style.color = '#8AB4F8';
      proxyStatus.textContent = isEn ? 'Probing exit IP...' : 'Đang kiểm tra IP đầu ra...';
    }
    if (testBtn) {
      testBtn.disabled = true;
      testBtn.textContent = isEn ? 'Testing...' : 'Đang đo...';
    }
    sendCmd({ type: 'test_proxy', proxy });
  }

  window.__bananaOnProxyTestResult = function(res) {
    const isEn = currentLang === 'en';
    const proxyStatus = document.getElementById('proxy-test-status');
    const testBtn = document.getElementById('btn-test-proxy');
    if (testBtn) {
      testBtn.disabled = false;
      testBtn.textContent = isEn ? 'Test IP' : 'Kiểm tra IP';
    }
    if (!proxyStatus || !res) return;
    const msg = isEn ? (res.message_en || '') : (res.message_vi || res.message_en || '');
    proxyStatus.style.color = res.ok ? '#34D399' : '#F87171';
    proxyStatus.textContent = msg;
    proxyStatus.title = msg;
  };

  function saveProfileEditor() {
    const inp = document.getElementById('profile-name-input');
    const proxyInp = document.getElementById('profile-proxy-input');
    const name = (inp.value || '').trim();
    const proxy = proxyInp ? (proxyInp.value || '').trim() : '';
    if (!name) {
      inp.focus();
      return;
    }
    if (editingProfileId) {
      sendCmd({ type: 'update_container', id: editingProfileId, name, color: selectedProfileColor, proxy });
    } else {
      sendCmd({ type: 'create_container', name, color: selectedProfileColor, proxy });
    }
    closeProfileEditor();
  }

  document.getElementById('profile-name-input').addEventListener('keydown', (e) => {
    if (e.key === 'Enter') saveProfileEditor();
    else if (e.key === 'Escape') closeProfileEditor();
  });
  document.getElementById('profile-proxy-input').addEventListener('keydown', (e) => {
    if (e.key === 'Enter') saveProfileEditor();
    else if (e.key === 'Escape') closeProfileEditor();
  });

  window.__bananaApplyState = function(state) {
    lastState = state;
    if (state.platform) {
      const nextMac = state.platform === 'macos';
      if (nextMac !== isMacPlatform) {
        isMacPlatform = nextMac;
        document.body.classList.toggle('is-macos', isMacPlatform);
        applyI18n();
      }
    }
    if (state.language && state.language !== currentLang) {
      currentLang = state.language;
      applyI18n();
    }
    const isEn = currentLang === 'en';

    // Window Maximize / Restore SVG Icon
    const isMax = !!state.is_maximized;
    document.body.classList.toggle('is-maximized', isMax);
    const maxBtn = document.getElementById('win-max-btn');
    if (maxBtn) {
      maxBtn.title = isMax ? 'Restore Down' : 'Maximize';
      maxBtn.innerHTML = isMax
        ? '<svg width="10" height="10" viewBox="0 0 10 10" fill="none" stroke="currentColor" stroke-width="1.1"><rect x="0.8" y="2.6" width="6.6" height="6.6" rx="0.8"/><path d="M2.6 2.6V1.2c0-.4.3-.7.7-.7h5.2c.4 0 .7.3.7.7v5.2c0 .4-.3.7-.7.7H7.4"/></svg>'
        : '<svg width="10" height="10" viewBox="0 0 10 10" fill="none" stroke="currentColor" stroke-width="1.15"><rect x="0.7" y="0.7" width="8.6" height="8.6" rx="1"/></svg>';
    }

    // Drawer visibility
    const deck = document.getElementById('command-deck');
    deck.classList.toggle('open', state.deck_open);
    document.body.classList.toggle('deck-open', state.deck_open);
    const menuBtn = document.getElementById('menu-btn');
    if (menuBtn) menuBtn.classList.toggle('active', state.deck_open);
    if (state.deck_tab) switchDeckTab(state.deck_tab);

    const defC = state.containers.find(c => c.id === state.default_container_id) || state.containers[0];

    // Render Connected Chrome Folder Tabs with Real Favicons
    const strip = document.getElementById('tabs-strip');
    strip.innerHTML = '';
    const activeIdx = state.tabs.findIndex(t => t.id === state.active_tab_id);

    state.tabs.forEach((t, idx) => {
      const c = state.containers.find(x => x.id === t.container_id) || defC;
      const isActive = t.id === state.active_tab_id;
      const div = document.createElement('div');
      div.className = 'tab-item'
        + (isActive ? ' active' : '')
        + (idx === activeIdx - 1 ? ' before-active' : '')
        + (t.hibernated ? ' hibernated' : '');
      div.onclick = () => sendCmd({ type: 'switch_tab', id: t.id });

      // Hover background & Chrome liquid bottom fillets
      const hoverBg = document.createElement('div');
      hoverBg.className = 'tab-hover-bg';
      div.appendChild(hoverBg);

      const curveL = document.createElement('span');
      curveL.className = 'tab-curve-l';
      div.appendChild(curveL);

      const curveR = document.createElement('span');
      curveR.className = 'tab-curve-r';
      div.appendChild(curveR);

      // Real Website Favicon + Subtle Container Color Dot
      const favWrap = document.createElement('div');
      favWrap.className = 'tab-fav-wrap';
      const fallbackSvg = fallbackSvgForUrl(t.url, t.container_id);
      if (t.favicon_url && (t.favicon_url.startsWith('http://') || t.favicon_url.startsWith('https://') || t.favicon_url.startsWith('data:image/'))) {
        const img = document.createElement('img');
        img.className = 'tab-fav-img';
        img.src = t.favicon_url;
        img.alt = '';
        img.onerror = () => {
          favWrap.innerHTML = fallbackSvg;
          if (c.id !== 'personal') {
            const dot = document.createElement('span');
            dot.className = 'tab-c-dot';
            dot.style.background = c.color;
            favWrap.appendChild(dot);
          }
        };
        favWrap.appendChild(img);
      } else {
        favWrap.innerHTML = fallbackSvg;
      }
      if (c.id !== 'personal') {
        const dot = document.createElement('span');
        dot.className = 'tab-c-dot';
        dot.style.background = c.color;
        favWrap.appendChild(dot);
      }
      div.appendChild(favWrap);

      const title = document.createElement('span');
      title.className = 'tab-title';
      const fallbackTitle = isEn ? 'New Tab' : 'Tab mới';
      title.textContent = t.title || fallbackTitle;
      div.title = `${isEn ? c.name_en : c.name_vi}${c.proxy_badge ? ' · Proxy: ' + c.proxy_badge : ''}`;
      div.appendChild(title);

      if (c.proxy_badge && !t.hibernated) {
        const pb = document.createElement('span');
        pb.className = 'tab-proxy-pill';
        pb.textContent = 'IP';
        pb.title = `Proxy: ${c.proxy_badge}`;
        div.appendChild(pb);
      }

      if (t.hibernated) {
        const b = document.createElement('span');
        b.className = 'tab-sleep-pill';
        b.textContent = '0MB';
        div.appendChild(b);
      }

      const closeBtn = document.createElement('button');
      closeBtn.className = 'tab-close';
      closeBtn.innerHTML = '<svg width="10" height="10" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"><line x1="2.5" y1="2.5" x2="9.5" y2="9.5"/><line x1="9.5" y1="2.5" x2="2.5" y2="9.5"/></svg>';
      closeBtn.onclick = (ev) => {
        ev.stopPropagation();
        sendCmd({ type: 'close_tab', id: t.id });
      };
      div.appendChild(closeBtn);

      strip.appendChild(div);
    });

    // Active Tab URL, Contextual Omnibox Icons & Right-Side Chrome Profile Ring
    const activeTab = state.tabs.find(t => t.id === state.active_tab_id);
    if (activeTab) {
      const actC = state.containers.find(x => x.id === activeTab.container_id) || defC;
      const ring = document.getElementById('profile-ring');
      ring.style.borderColor = actC.color;
      ring.innerHTML = profileShortCode(actC, isEn);
      const actProxySuffix = actC.proxy_badge ? ` · Proxy: ${actC.proxy_badge}` : '';
      document.getElementById('container-picker-btn').title = isEn
        ? `Active Profile: ${actC.name_en}${actProxySuffix} (Click to switch isolated container)`
        : `Hồ sơ đang mở: ${actC.name_vi}${actProxySuffix} (Bấm để mở tài khoản cô lập khác)`;

      document.getElementById('hero-c-dot').style.background = actC.color;
      document.getElementById('hero-c-name').textContent =
        (isEn ? actC.name_en : actC.name_vi) + (actC.proxy_badge ? ` · ${actC.proxy_badge}` : '');

      const urlInput = document.getElementById('url-input');
      if (document.activeElement !== urlInput) {
        urlInput.value = activeTab.url === 'banana://newtab' ? '' : activeTab.url;
      }

      const showVideoControls = !!activeTab.has_video || !!activeTab.audio_only;
      const audioPill = document.getElementById('audio-pill');
      const pipPill = document.getElementById('pip-pill');
      audioPill.style.display = showVideoControls ? 'inline-flex' : 'none';
      audioPill.classList.toggle('gold-active', !!activeTab.audio_only);
      if (pipPill) pipPill.style.display = activeTab.has_video ? 'inline-flex' : 'none';

      const isNewTab = activeTab.url === 'banana://newtab' && !activeTab.hibernated;
      const isHib = !!activeTab.hibernated;
      document.getElementById('newtab-stage').classList.toggle('visible', isNewTab);
      document.getElementById('hibernated-stage').classList.toggle('visible', isHib);
      if (isHib) {
        document.getElementById('sleep-title').textContent = `${activeTab.title} (0 MB RAM)`;
        document.getElementById('sleep-url').textContent = activeTab.url;
      }
    }

    // Shield metrics (clean tooltip on Omnibox Shield, full telemetry inside Shield drawer)
    const totalBlocked = state.shield.blocked_ads + state.shield.blocked_trackers + state.shield.blocked_phishing;
    document.getElementById('shield-count').textContent = totalBlocked;
    document.getElementById('shield-pill').title = isEn
      ? `Banana Shield ${state.shield.enabled ? 'Active' : 'Paused'} — ${totalBlocked} ads & trackers blocked`
      : `Banana Shield ${state.shield.enabled ? 'Đang bật' : 'Tạm tắt'} — Đã chặn ${totalBlocked} quảng cáo & tracker`;
    document.getElementById('tile-blocked').textContent = totalBlocked;

    const shieldToggle = document.getElementById('btn-toggle-shield');
    shieldToggle.textContent = state.shield.enabled ? (isEn ? 'ENABLED' : 'ĐANG BẬT') : (isEn ? 'PAUSED' : 'TẠM TẮT');
    shieldToggle.classList.toggle('active-green', state.shield.enabled);
    document.getElementById('shield-summary-line').textContent = isEn
      ? `Rules: ${state.shield.rules_loaded} · Ads Blocked: ${state.shield.blocked_ads} · Trackers: ${state.shield.blocked_trackers}`
      : `Luật lọc: ${state.shield.rules_loaded} · Quảng cáo: ${state.shield.blocked_ads} · Tracker: ${state.shield.blocked_trackers}`;
    document.getElementById('shield-param-line').textContent = isEn
      ? `Trackers Stripped: ${state.shield.stripped_params} · Phishing Blocked: ${state.shield.blocked_phishing} · Saved ~${state.shield.estimated_saved_mb} MB`
      : `Mã utm/fbclid đã xóa: ${state.shield.stripped_params} · Web lừa đảo chặn: ${state.shield.blocked_phishing} · Tiết kiệm ~${state.shield.estimated_saved_mb} MB`;

    const logBox = document.getElementById('shield-logs');
    if (state.shield.recent_logs && state.shield.recent_logs.length > 0) {
      logBox.innerHTML = state.shield.recent_logs.map(item => {
        const col = item.kind === 'PHISHING' ? '#F87171' : (item.kind === 'AD' ? '#F5C518' : '#34D399');
        return `<div class="log-row"><span style="color:${col};font-weight:700">[${item.kind}]</span><span style="color:#E5E7EB">${item.host}</span><span style="color:#76797D">${item.url_preview}</span></div>`;
      }).join('');
    }

    // Memory Saver telemetry (clean tooltip on Gauge icon, full numbers inside drawer & New Tab)
    const mem = state.memory;
    document.getElementById('ram-mb').textContent = `${mem.total_working_set_mb} MB`;
    document.getElementById('ram-pill').title = isEn
      ? `Memory Saver — Physical RAM: ${mem.total_working_set_mb} MB (Saved ${mem.saved_vs_chrome_mb} MB vs Chrome)`
      : `Tiết kiệm bộ nhớ — RAM thực tế: ${mem.total_working_set_mb} MB (Nhẹ hơn Chrome ${mem.saved_vs_chrome_mb} MB)`;
    document.getElementById('tile-ram').textContent = `${mem.total_working_set_mb} MB`;
    document.getElementById('tile-saved').textContent = `-${mem.saved_vs_chrome_mb} MB`;
    document.getElementById('deck-total-ram').textContent = `${mem.total_working_set_mb} MB`;
    document.getElementById('deck-rust-ram').textContent = isEn
      ? `Rust Native Host: ${mem.rust_shell_mb} MB · ${mem.process_count} OS processes`
      : `Nhân Rust: ${mem.rust_shell_mb} MB · ${mem.process_count} tiến trình`;
    document.getElementById('deck-saved-ram').textContent = `-${mem.saved_vs_chrome_mb} MB`;
    document.getElementById('deck-chrome-est').textContent = isEn
      ? `Equivalent Multi-Profile Chromium: ~${mem.estimated_chrome_mb} MB`
      : `Chrome tương đương: ~${mem.estimated_chrome_mb} MB`;

    document.querySelectorAll('#cap-buttons button').forEach(btn => {
      const val = Number(btn.getAttribute('data-cap'));
      btn.classList.toggle('active-gold', val === mem.gaming_ram_cap_mb);
    });

    // Downloads & Media Grabber
    if (state.media) {
      const m = state.media;
      const detectedCount = (m.active_tab_media || []).length;
      const activeDl = m.active_downloads_count || 0;
      const hasMediaOrDl = detectedCount > 0 || activeDl > 0;

      const mediaPill = document.getElementById('media-pill');
      mediaPill.style.display = detectedCount > 0 ? 'inline-flex' : 'none';
      mediaPill.title = isEn
        ? `${detectedCount} Video/Audio stream(s) ready to download`
        : `Phát hiện ${detectedCount} luồng Video/Nhạc sẵn sàng tải`;

      const dlBtn = document.getElementById('dl-toolbar-btn');
      dlBtn.classList.toggle('has-alert', hasMediaOrDl);

      document.getElementById('direct-dl-input').placeholder = isEn
        ? 'Paste direct MP4 / MP3 / ZIP / EXE URL for 4-Thread Turbo...'
        : 'Dán link trực tiếp MP4 / MP3 / ZIP / EXE để tải nhanh 4 luồng...';

      const isMsix = !!state.is_msix_store;
      const ytBox = document.getElementById('ytdlp-controls');
      if (isMsix) {
        ytBox.innerHTML = '';
      } else {
        ytBox.innerHTML = `
          <button class="pill-btn cta-gold" style="height:24px;font-size:11px;padding:0 10px" onclick="sendCmd({type:'ytdlp_extract', audio_only:false})">${isEn ? 'Page Video (MP4)' : 'Tải Video Trang'}</button>
          <button class="pill-btn active-green" style="height:24px;font-size:11px;padding:0 10px" onclick="sendCmd({type:'ytdlp_extract', audio_only:true})">${isEn ? 'Audio (MP3/M4A)' : 'Tách Nhạc'}</button>
        `;
      }

      const detBox = document.getElementById('detected-media-list');
      if (!m.active_tab_media || m.active_tab_media.length === 0) {
        detBox.innerHTML = `<div style="color:var(--text-dim);padding:4px 0">${
          isMsix
            ? (isEn
                ? 'Play any open HTML5 video/audio file to capture streams, or paste a direct file URL below.'
                : 'Phát video/nhạc HTML5 mở trên trang để bắt luồng, hoặc dán link tải trực tiếp bên dưới.')
            : (isEn
                ? 'Open any TikTok, YouTube, or HTML5 video/audio page to auto-capture streams, or paste a URL below.'
                : 'Mở video TikTok, YouTube hoặc web video/nhạc HTML5 để tự bắt link ngay trên thanh địa chỉ.')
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
            btn.className = 'pill-btn cta-gold';
            btn.style.height = '22px';
            btn.style.fontSize = '11px';
            btn.style.padding = '0 9px';
            btn.textContent = isEn ? 'Save MP4' : 'Tải MP4';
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
            vBtn.className = 'pill-btn cta-gold';
            vBtn.style.height = '22px';
            vBtn.style.fontSize = '11px';
            vBtn.style.padding = '0 9px';
            vBtn.textContent = 'MP4';
            vBtn.onclick = () => sendCmd({ type: 'ytdlp_extract_url', url: targetUrl, audio_only: false });

            const aBtn = document.createElement('button');
            aBtn.className = 'pill-btn active-green';
            aBtn.style.height = '22px';
            aBtn.style.fontSize = '11px';
            aBtn.style.padding = '0 9px';
            aBtn.textContent = isEn ? 'Audio' : 'Nhạc';
            aBtn.onclick = () => sendCmd({ type: 'ytdlp_extract_url', url: targetUrl, audio_only: true });

            actions.appendChild(vBtn);
            actions.appendChild(aBtn);
          } else {
            const btn = document.createElement('button');
            btn.className = 'pill-btn cta-gold';
            btn.style.height = '22px';
            btn.style.fontSize = '11px';
            btn.style.padding = '0 9px';
            btn.textContent = isEn ? '4x Turbo' : 'Tải 4x';
            btn.onclick = () => sendCmd({ type: 'start_media_download', url: item.url, title: item.title });
            actions.appendChild(btn);
          }

          row.appendChild(actions);
          detBox.appendChild(row);
        });
      }

      const jobsBox = document.getElementById('download-jobs-list');
      if (!m.jobs || m.jobs.length === 0) {
        jobsBox.innerHTML = `<div style="color:var(--text-dim);padding:4px 0">${
          isEn
            ? `No downloads in this session yet. Files save directly to your ${isMacPlatform ? 'macOS' : 'Windows'} Downloads folder.`
            : `Chưa có tiến trình tải nào. File lưu thẳng vào thư mục Downloads của ${isMacPlatform ? 'macOS' : 'Windows'}.`
        }</div>`;
      } else {
        jobsBox.innerHTML = '';
        m.jobs.forEach(j => {
          const wrap = document.createElement('div');
          wrap.style.padding = '5px 0';
          wrap.style.borderBottom = '1px solid #26282E';

          const top = document.createElement('div');
          top.style.display = 'flex';
          top.style.justifyContent = 'space-between';
          top.style.alignItems = 'center';
          top.style.gap = '8px';

          const nameSpan = document.createElement('span');
          nameSpan.style.color = '#E3E3E3';
          nameSpan.style.fontWeight = '500';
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

          const statusCol = j.status === 'completed' ? '#34D399' : (j.status === 'error' ? '#F87171' : '#8AB4F8');
          const sizeTxt = j.total_mb > 0 ? `${j.downloaded_mb}/${j.total_mb} MB` : `${j.downloaded_mb} MB`;
          const meta = document.createElement('span');
          meta.style.color = statusCol;
          meta.textContent = j.status === 'completed'
            ? `Done · ${j.downloaded_mb} MB (${j.mode_label})`
            : (j.status === 'error' ? 'Failed' : `${j.progress_pct}% · ${sizeTxt} · ${j.mode_label}`);
          right.appendChild(meta);

          if (j.status === 'completed') {
            const openBtn = document.createElement('button');
            openBtn.className = 'pill-btn';
            openBtn.style.height = '20px';
            openBtn.style.fontSize = '10px';
            openBtn.style.padding = '0 7px';
            openBtn.textContent = isEn ? 'Show' : 'Mở';
            openBtn.onclick = () => sendCmd({ type: 'reveal_downloaded_file', path: j.save_path });
            right.appendChild(openBtn);
          }

          top.appendChild(right);
          wrap.appendChild(top);

          if (j.status === 'downloading') {
            const barBg = document.createElement('div');
            barBg.style.height = '3px';
            barBg.style.background = '#2A2D35';
            barBg.style.borderRadius = '2px';
            barBg.style.marginTop = '4px';
            const barFill = document.createElement('div');
            barFill.style.height = '100%';
            barFill.style.width = `${j.progress_pct}%`;
            barFill.style.background = '#8AB4F8';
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

    // Software Update Badge & Drawer (adapts automatically for Microsoft Store MSIX vs Standalone!)
    if (state.is_msix_store) {
      renderSpeedCards();
    }
    if (state.update) {
      const upd = state.update;
      const isMsix = !!state.is_msix_store;
      const updPill = document.getElementById('update-pill');
      const applyBtn = document.getElementById('btn-apply-upd');
      const checkBtn = document.getElementById('btn-check-upd');
      const pinBtn = document.getElementById('btn-pin-desktop');
      const autoBtnEl = document.getElementById('btn-auto-upd');
      const msStoreBtn = document.getElementById('btn-ms-store');
      const chanLbl = document.getElementById('upd-channel-lbl');

      document.getElementById('upd-cur-ver').textContent = `v${upd.current_version}`;

      if (isMsix) {
        updPill.style.display = 'none';
        applyBtn.style.display = 'none';
        if (checkBtn) checkBtn.style.display = 'none';
        if (pinBtn) pinBtn.style.display = 'none';
        if (autoBtnEl) autoBtnEl.style.display = 'none';
        if (msStoreBtn) {
          msStoreBtn.style.display = 'inline-flex';
          msStoreBtn.textContent = isEn ? 'Open in Microsoft Store' : 'Mở trên Microsoft Store';
        }
        if (chanLbl) {
          chanLbl.textContent = isEn
            ? 'Channel: Microsoft Store Evergreen Package (MSIX)'
            : 'Kênh phân phối: Microsoft Store Chính Thức (MSIX)';
        }
        const stMsg = document.getElementById('upd-status-msg');
        stMsg.textContent = isEn
          ? 'Updates are managed and delivered automatically by the Microsoft Store.'
          : 'Phiên bản được quản lý và tự động cập nhật trực tiếp qua Microsoft Store.';
        stMsg.style.color = '#34D399';
      } else {
        if (msStoreBtn) msStoreBtn.style.display = 'none';
        if (checkBtn) checkBtn.style.display = 'inline-flex';
        if (pinBtn) pinBtn.style.display = 'inline-flex';
        if (autoBtnEl) autoBtnEl.style.display = 'inline-flex';
        const isAvail = upd.status === 'update_available';
        updPill.style.display = isAvail ? 'inline-flex' : 'none';
        if (isAvail) {
          updPill.textContent = isEn
            ? `Update v${upd.latest_version}`
            : `Bản mới v${upd.latest_version}`;
        }
        document.getElementById('upd-status-msg').textContent = isEn ? upd.message_en : upd.message_vi;
        document.getElementById('upd-status-msg').style.color =
          isAvail ? '#F5C518' : (upd.status === 'up_to_date' ? '#34D399' : '#E3E3E3');
        applyBtn.style.display = (isAvail && upd.staged_exe_path) ? 'inline-flex' : 'none';
      }
    }

    const autoBtn = document.getElementById('btn-auto-upd');
    if (autoBtn) {
      const on = state.auto_check_updates !== false;
      autoBtn.textContent = isEn
        ? `Auto-Check: ${on ? 'ON' : 'OFF'}`
        : `Tự kiểm tra: ${on ? 'BẬT' : 'TẮT'}`;
      autoBtn.classList.toggle('active-green', on);
    }

    // Container Profile Cards inside Drawer (with Create / Edit / Clear Data / Delete controls)
    document.getElementById('tile-containers').textContent = isEn
      ? `${state.containers.length} Ready`
      : `${state.containers.length} Hồ sơ`;
    const profSum = document.getElementById('profiles-summary-lbl');
    if (profSum) {
      profSum.textContent = isEn
        ? `${state.containers.length} Isolated Profiles · Independent Cookies, Storage & HTTP/SOCKS5 Proxy`
        : `${state.containers.length} Hồ sơ cô lập · Tách biệt 100% Cookie, Phiên đăng nhập & Proxy HTTP/SOCKS5`;
    }
    const addLbl = document.getElementById('lbl-add-profile');
    if (addLbl) addLbl.textContent = isEn ? 'Add Profile' : 'Thêm Hồ sơ';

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
      const ctaLine = isEn ? '+ Open Tab in Profile' : '+ Mở Tab trong Hồ sơ này';

      const topRow = document.createElement('div');
      topRow.className = 'c-card-top';

      const titleWrap = document.createElement('div');
      titleWrap.className = 'c-card-title';
      const miniRing = document.createElement('span');
      miniRing.className = 'c-mini-ring';
      miniRing.style.borderColor = c.color;
      miniRing.innerHTML = profileShortCode(c, isEn);
      const nameSpan = document.createElement('span');
      nameSpan.style.overflow = 'hidden';
      nameSpan.style.textOverflow = 'ellipsis';
      nameSpan.textContent = label;
      titleWrap.appendChild(miniRing);
      titleWrap.appendChild(nameSpan);
      topRow.appendChild(titleWrap);

      const actRow = document.createElement('div');
      actRow.className = 'c-card-actions';

      if (!c.incognito) {
        // 1. Edit Name, Color & Per-Profile Proxy Button
        const editBtn = document.createElement('button');
        editBtn.className = 'c-act-btn';
        editBtn.title = isEn ? 'Rename, color or configure HTTP/SOCKS5 Proxy' : 'Đổi tên, màu hoặc gắn Proxy HTTP/SOCKS5 riêng';
        editBtn.innerHTML = '<svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 20h9"/><path d="M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4Z"/></svg>';
        editBtn.onclick = (ev) => {
          ev.stopPropagation();
          openProfileEditor(c);
        };
        actRow.appendChild(editBtn);

        // 2. Clear Session / Logout Data Button (2-step safe confirm)
        const isConfirmClear = pendingCardConfirm && pendingCardConfirm.id === c.id && pendingCardConfirm.action === 'clear';
        const clearBtn = document.createElement('button');
        clearBtn.className = 'c-act-btn' + (isConfirmClear ? ' confirm-warn' : '');
        clearBtn.title = isEn ? 'Clear cookies & log out all sites in this profile' : 'Xóa sạch cookie & đăng xuất Hồ sơ này';
        if (isConfirmClear) {
          clearBtn.textContent = isEn ? 'Clear?' : 'Xóa phiên?';
        } else {
          clearBtn.innerHTML = '<svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/></svg>';
        }
        clearBtn.onclick = (ev) => {
          ev.stopPropagation();
          if (isConfirmClear) {
            pendingCardConfirm = null;
            sendCmd({ type: 'clear_container_data', id: c.id });
          } else {
            pendingCardConfirm = { id: c.id, action: 'clear' };
            window.__bananaApplyState(lastState);
            clearTimeout(window.__confirmProfileTimer);
            window.__confirmProfileTimer = setTimeout(() => {
              pendingCardConfirm = null;
              if (lastState) window.__bananaApplyState(lastState);
            }, 3500);
          }
        };
        actRow.appendChild(clearBtn);
      }

      if (!c.builtin_locked && !c.incognito && c.id !== 'personal' && c.id !== 'private') {
        // 3. Delete Profile & Storage Button (2-step safe confirm)
        const isConfirmDel = pendingCardConfirm && pendingCardConfirm.id === c.id && pendingCardConfirm.action === 'delete';
        const delBtn = document.createElement('button');
        delBtn.className = 'c-act-btn' + (isConfirmDel ? ' confirm-del' : '');
        delBtn.title = isEn ? 'Delete profile and wipe storage' : 'Xóa Hồ sơ này khỏi máy';
        if (isConfirmDel) {
          delBtn.textContent = isEn ? 'Delete?' : 'Xóa?';
        } else {
          delBtn.innerHTML = '<svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 6h18"/><path d="M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6"/><path d="M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2"/></svg>';
        }
        delBtn.onclick = (ev) => {
          ev.stopPropagation();
          if (isConfirmDel) {
            pendingCardConfirm = null;
            sendCmd({ type: 'delete_container', id: c.id });
          } else {
            pendingCardConfirm = { id: c.id, action: 'delete' };
            window.__bananaApplyState(lastState);
            clearTimeout(window.__confirmProfileTimer);
            window.__confirmProfileTimer = setTimeout(() => {
              pendingCardConfirm = null;
              if (lastState) window.__bananaApplyState(lastState);
            }, 3500);
          }
        };
        actRow.appendChild(delBtn);
      }

      topRow.appendChild(actRow);
      card.appendChild(topRow);

      const descDiv = document.createElement('div');
      descDiv.className = 'c-card-desc';
      descDiv.textContent = desc;
      card.appendChild(descDiv);

      if (c.proxy_badge) {
        const proxyPill = document.createElement('div');
        proxyPill.className = 'c-proxy-pill';
        proxyPill.textContent = `🌐 ${c.proxy_badge}`;
        proxyPill.title = `Dedicated Proxy: ${c.proxy_badge}`;
        card.appendChild(proxyPill);
      }

      const ctaDiv = document.createElement('div');
      ctaDiv.style.marginTop = '7px';
      ctaDiv.style.fontSize = '11px';
      ctaDiv.style.color = 'var(--blue-focus)';
      ctaDiv.style.fontWeight = '500';
      ctaDiv.textContent = ctaLine;
      card.appendChild(ctaDiv);

      cGrid.appendChild(card);
    });
  };

  renderSpeedCards();
</script>
</body>
</html>
"##;
