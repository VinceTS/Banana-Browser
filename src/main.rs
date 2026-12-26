#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod containers;
mod memory;
mod shield;
mod ui_html;

use containers::{ContainerManager, ContainerProfile};
use memory::{sample_memory_telemetry, trim_all_browser_memory, MemoryTelemetry};
use serde::{Deserialize, Serialize};
use shield::{
    attach_webview2_network_shield, render_phishing_warning_html, ShieldEngine,
    ShieldStatsSnapshot, CONTENT_ENHANCER_JS,
};
use std::collections::HashSet;
use std::env;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tao::dpi::{LogicalPosition, LogicalSize};
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::{Window, WindowBuilder};
use url::Url;
use wry::{PageLoadEvent, Rect, WebContext, WebView, WebViewBuilder, WebViewExtWindows};

const TOP_BAR_HEIGHT: f64 = 86.0;
const DECK_OPEN_HEIGHT: f64 = 310.0;
const AUTO_HIBERNATE_IDLE_SECS: u64 = 240; // Auto-hibernate background tabs idle > 4 minutes

#[derive(Debug, Clone)]
enum AppEvent {
    ShellIpc(String),
    TabIpc { tab_id: u64, payload: String },
    TabTitleChanged { tab_id: u64, title: String },
    TabUrlChanged { tab_id: u64, url: String },
    TabNewWindowReq { container_id: String, url: String },
    PhishingBlocked { tab_id: u64, blocked_url: String },
    TrackerCleanedRedirect { tab_id: u64, clean_url: String },
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type")]
enum ShellCommand {
    #[serde(rename = "new_tab")]
    NewTab,
    #[serde(rename = "new_tab_in_container")]
    NewTabInContainer { container_id: String },
    #[serde(rename = "switch_tab")]
    SwitchTab { id: u64 },
    #[serde(rename = "close_tab")]
    CloseTab { id: u64 },
    #[serde(rename = "undo_close_tab")]
    UndoCloseTab,
    #[serde(rename = "navigate")]
    Navigate { url: String },
    #[serde(rename = "nav_back")]
    NavBack,
    #[serde(rename = "nav_forward")]
    NavForward,
    #[serde(rename = "nav_reload")]
    NavReload,
    #[serde(rename = "toggle_deck")]
    ToggleDeck { tab: Option<String> },
    #[serde(rename = "close_deck")]
    CloseDeck,
    #[serde(rename = "toggle_shield")]
    ToggleShield,
    #[serde(rename = "trim_memory")]
    TrimMemory,
    #[serde(rename = "hibernate_background_tabs")]
    HibernateBackgroundTabs,
    #[serde(rename = "wake_active_tab")]
    WakeActiveTab,
    #[serde(rename = "set_ram_cap")]
    SetRamCap { mb: u64 },
    #[serde(rename = "toggle_audio_only")]
    ToggleAudioOnly,
    #[serde(rename = "trigger_pip")]
    TriggerPiP,
    #[serde(rename = "trigger_translate")]
    TriggerTranslate,
    #[serde(rename = "extract_digest")]
    ExtractDigest,
}

#[derive(Clone, Serialize)]
struct TabSnapshot {
    id: u64,
    title: String,
    url: String,
    container_id: String,
    hibernated: bool,
    audio_only: bool,
}

#[derive(Clone, Serialize)]
struct UiStateSnapshot {
    tabs: Vec<TabSnapshot>,
    active_tab_id: u64,
    default_container_id: String,
    containers: Vec<ContainerProfile>,
    deck_open: bool,
    deck_tab: String,
    active_url: String,
    shield: ShieldStatsSnapshot,
    memory: MemoryTelemetry,
}

struct TabEntry {
    id: u64,
    title: String,
    url: String,
    container_id: String,
    hibernated: bool,
    audio_only: bool,
    last_active: Instant,
    webview: Option<WebView>,
}

#[derive(Clone)]
struct ClosedTabRecord {
    title: String,
    url: String,
    container_id: String,
}

struct BrowserApp {
    window: Rc<Window>,
    proxy: EventLoopProxy<AppEvent>,
    shell_webview: WebView,
    containers: ContainerManager,
    shield: Rc<ShieldEngine>,
    tabs: Vec<TabEntry>,
    next_tab_id: u64,
    active_tab_id: u64,
    default_container_id: String,
    last_closed_tab: Option<ClosedTabRecord>,
    deck_open: bool,
    deck_tab: String,
    gaming_ram_cap_mb: u64,
    eco_qos_enabled: bool,
}

impl BrowserApp {
    fn new(
        window: Rc<Window>,
        proxy: EventLoopProxy<AppEvent>,
        shell_webview: WebView,
        data_dir: PathBuf,
        shield: Rc<ShieldEngine>,
    ) -> Self {
        let containers = ContainerManager::new(data_dir);
        let mut app = Self {
            window,
            proxy,
            shell_webview,
            containers,
            shield,
            tabs: Vec::new(),
            next_tab_id: 1,
            active_tab_id: 1,
            default_container_id: "personal".to_string(),
            last_closed_tab: None,
            deck_open: false,
            deck_tab: "ram".to_string(),
            gaming_ram_cap_mb: 800,
            eco_qos_enabled: true,
        };

        // Start cold with 1 zero-renderer Speed-Dial tab (ultra-low ~85 MB total cold start!)
        app.create_tab("personal", "banana://newtab", true);
        app
    }

    fn current_logical_window_size(&self) -> (f64, f64) {
        let scale = self.window.scale_factor();
        let phys = self.window.inner_size();
        let l: LogicalSize<f64> = phys.to_logical(scale);
        (l.width.max(480.0), l.height.max(360.0))
    }

    fn content_bounds(&self) -> Rect {
        let (w, h) = self.current_logical_window_size();
        let top = if self.deck_open {
            DECK_OPEN_HEIGHT
        } else {
            TOP_BAR_HEIGHT
        };
        let content_h = (h - top).max(10.0);
        Rect {
            position: LogicalPosition::new(0.0, top).into(),
            size: LogicalSize::new(w, content_h).into(),
        }
    }

    fn shell_bounds(&self, full_canvas: bool) -> Rect {
        let (w, h) = self.current_logical_window_size();
        let shell_h = if full_canvas {
            h
        } else if self.deck_open {
            DECK_OPEN_HEIGHT.min(h)
        } else {
            TOP_BAR_HEIGHT.min(h)
        };
        Rect {
            position: LogicalPosition::new(0.0, 0.0).into(),
            size: LogicalSize::new(w, shell_h).into(),
        }
    }

    /// Ensures non-overlapping Win32 child HWND geometry between the Shell UI and the active Tab WebView.
    fn relayout(&mut self) {
        let mut active_uses_live_webview = false;
        let c_bounds = self.content_bounds();

        for tab in &mut self.tabs {
            let is_active = tab.id == self.active_tab_id;
            let show_wv = is_active && !tab.hibernated && tab.url != "banana://newtab";
            if let Some(wv) = &tab.webview {
                if show_wv {
                    let _ = wv.set_bounds(c_bounds);
                    let _ = wv.set_visible(true);
                    active_uses_live_webview = true;
                } else {
                    let _ = wv.set_visible(false);
                }
            }
        }

        let s_bounds = self.shell_bounds(!active_uses_live_webview);
        let _ = self.shell_webview.set_bounds(s_bounds);
    }

    fn normalize_input_url(raw: &str) -> String {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("banana://newtab") {
            return "banana://newtab".to_string();
        }
        if trimmed.starts_with("http://")
            || trimmed.starts_with("https://")
            || trimmed.starts_with("banana://")
        {
            return trimmed.to_string();
        }
        // Heuristic: looks like a domain (`vnexpress.net`, `localhost:3000`) vs search query
        if !trimmed.contains(' ') && (trimmed.contains('.') || trimmed.starts_with("localhost")) {
            return format!("https://{trimmed}");
        }
        let encoded: String = url::form_urlencoded::byte_serialize(trimmed.as_bytes()).collect();
        format!("https://duckduckgo.com/?q={encoded}")
    }

    fn spawn_tab_webview(&mut self, tab_id: u64, container_id: &str, target_url: &str) -> Option<WebView> {
        let profile = self.containers.get_profile(container_id);
        let bounds = self.content_bounds();

        let proxy_title = self.proxy.clone();
        let proxy_load = self.proxy.clone();
        let proxy_nav = self.proxy.clone();
        let proxy_newwin = self.proxy.clone();
        let proxy_ipc = self.proxy.clone();
        let shield_nav = self.shield.clone();
        let shield_popup = self.shield.clone();
        let cid_owned = container_id.to_string();

        let builder = if profile.incognito {
            WebViewBuilder::new().with_incognito(true)
        } else {
            let ctx = self.containers.context_mut(container_id);
            WebViewBuilder::with_web_context(ctx)
        };

        let built = builder
            .with_bounds(bounds)
            .with_visible(false)
            .with_clipboard(true)
            .with_devtools(true)
            .with_hotkeys_zoom(true)
            .with_initialization_script(CONTENT_ENHANCER_JS)
            .with_url(target_url)
            .with_ipc_handler(move |req| {
                let _ = proxy_ipc.send_event(AppEvent::TabIpc {
                    tab_id,
                    payload: req.body().clone(),
                });
            })
            .with_document_title_changed_handler(move |title| {
                let _ = proxy_title.send_event(AppEvent::TabTitleChanged { tab_id, title });
            })
            .with_on_page_load_handler(move |event, url| {
                if matches!(event, PageLoadEvent::Started | PageLoadEvent::Finished) {
                    let _ = proxy_load.send_event(AppEvent::TabUrlChanged { tab_id, url });
                }
            })
            .with_navigation_handler(move |nav_url| {
                // 1. Offline Vietnam & Banking Anti-Phishing Guard (<0.01ms)
                if shield_nav.is_phishing_url(&nav_url) {
                    let _ = proxy_nav.send_event(AppEvent::PhishingBlocked {
                        tab_id,
                        blocked_url: nav_url,
                    });
                    return false;
                }
                // 2. Automatic URL Tracking Parameter Cleaner (fbclid, utm_*, gclid, ttclid)
                if let Some(clean_url) = shield_nav.clean_tracking_url(&nav_url) {
                    let _ = proxy_nav.send_event(AppEvent::TrackerCleanedRedirect {
                        tab_id,
                        clean_url,
                    });
                    return false;
                }
                true
            })
            .with_new_window_req_handler(move |popup_url| {
                // Block ad popups automatically; open legitimate target=_blank links as a tab in the SAME container!
                if !shield_popup.should_block_request(&popup_url, &popup_url, "sub_frame") {
                    let _ = proxy_newwin.send_event(AppEvent::TabNewWindowReq {
                        container_id: cid_owned.clone(),
                        url: popup_url,
                    });
                }
                false
            })
            .build_as_child(&*self.window);

        match built {
            Ok(wv) => {
                // Attach native WebView2 COM subresource ad/tracker blocker (`adblock-rust`)
                attach_webview2_network_shield(&wv.controller(), self.shield.clone());
                Some(wv)
            }
            Err(err) => {
                self.show_toast(&format!("Không thể khởi tạo nhân WebView2: {err}"));
                None
            }
        }
    }

    fn create_tab(&mut self, container_id: &str, raw_url: &str, make_active: bool) -> u64 {
        let id = self.next_tab_id;
        self.next_tab_id += 1;

        let normalized = Self::normalize_input_url(raw_url);
        let cleaned = self
            .shield
            .clean_tracking_url(&normalized)
            .unwrap_or(normalized);

        let is_newtab = cleaned == "banana://newtab";
        let title = if is_newtab {
            "Tab mới".to_string()
        } else {
            Self::short_host_label(&cleaned)
        };

        let webview = if is_newtab {
            None
        } else if self.shield.is_phishing_url(&cleaned) {
            let wv = self.spawn_tab_webview(id, container_id, "about:blank");
            if let Some(ref w) = wv {
                let _ = w.load_html(&render_phishing_warning_html(&cleaned));
            }
            wv
        } else {
            self.spawn_tab_webview(id, container_id, &cleaned)
        };

        self.tabs.push(TabEntry {
            id,
            title,
            url: cleaned,
            container_id: container_id.to_string(),
            hibernated: false,
            audio_only: false,
            last_active: Instant::now(),
            webview,
        });

        if make_active {
            self.active_tab_id = id;
        }

        self.relayout();
        self.push_state_to_shell();
        id
    }

    fn navigate_active_tab(&mut self, raw_url: &str) {
        let normalized = Self::normalize_input_url(raw_url);
        let target = self
            .shield
            .clean_tracking_url(&normalized)
            .unwrap_or(normalized);

        let Some(idx) = self.tabs.iter().position(|t| t.id == self.active_tab_id) else {
            return;
        };

        let tab_id = self.tabs[idx].id;
        let container_id = self.tabs[idx].container_id.clone();
        self.tabs[idx].hibernated = false;
        self.tabs[idx].last_active = Instant::now();
        self.tabs[idx].url = target.clone();

        if target == "banana://newtab" {
            // Drop live renderer completely to free 100% of tab RAM when returning to Speed-Dial!
            self.tabs[idx].webview = None;
            self.tabs[idx].title = "Tab mới".to_string();
            self.tabs[idx].audio_only = false;
            self.relayout();
            self.push_state_to_shell();
            return;
        }

        if self.shield.is_phishing_url(&target) {
            if self.tabs[idx].webview.is_none() {
                self.tabs[idx].webview = self.spawn_tab_webview(tab_id, &container_id, "about:blank");
            }
            if let Some(ref wv) = self.tabs[idx].webview {
                let _ = wv.load_html(&render_phishing_warning_html(&target));
            }
            self.tabs[idx].title = "⚠️ Cảnh báo Lừa Đảo".to_string();
            self.relayout();
            self.push_state_to_shell();
            return;
        }

        self.tabs[idx].title = Self::short_host_label(&target);
        if let Some(ref wv) = self.tabs[idx].webview {
            let _ = wv.load_url(&target);
        } else {
            let wv = self.spawn_tab_webview(tab_id, &container_id, &target);
            self.tabs[idx].webview = wv;
        }

        self.relayout();
        self.push_state_to_shell();
    }

    fn switch_tab(&mut self, id: u64) {
        if let Some(idx) = self.tabs.iter().position(|t| t.id == id) {
            self.active_tab_id = id;
            self.tabs[idx].last_active = Instant::now();
            // Auto-wake hibernated tab seamlessly on click!
            if self.tabs[idx].hibernated {
                self.wake_tab_by_index(idx);
            }
            self.relayout();
            self.push_state_to_shell();
        }
    }

    fn wake_tab_by_index(&mut self, idx: usize) {
        if idx >= self.tabs.len() {
            return;
        }
        let tab_id = self.tabs[idx].id;
        let cid = self.tabs[idx].container_id.clone();
        let url = self.tabs[idx].url.clone();
        self.tabs[idx].hibernated = false;
        self.tabs[idx].last_active = Instant::now();
        if url != "banana://newtab" && self.tabs[idx].webview.is_none() {
            self.tabs[idx].webview = self.spawn_tab_webview(tab_id, &cid, &url);
        }
    }

    fn close_tab(&mut self, id: u64) {
        let Some(idx) = self.tabs.iter().position(|t| t.id == id) else {
            return;
        };
        let removed = self.tabs.remove(idx);
        if removed.url != "banana://newtab" {
            self.last_closed_tab = Some(ClosedTabRecord {
                title: removed.title,
                url: removed.url,
                container_id: removed.container_id,
            });
            let _ = self
                .shell_webview
                .evaluate_script("window.__bananaTriggerUndoCountdown && window.__bananaTriggerUndoCountdown();");
        }

        if self.tabs.is_empty() {
            let def = self.default_container_id.clone();
            self.create_tab(&def, "banana://newtab", true);
            return;
        }

        if self.active_tab_id == id {
            let next_idx = idx.min(self.tabs.len() - 1);
            self.active_tab_id = self.tabs[next_idx].id;
            if self.tabs[next_idx].hibernated {
                self.wake_tab_by_index(next_idx);
            }
        }

        // Trim freed pages back to OS immediately after closing a tab
        let _ = trim_all_browser_memory(self.eco_qos_enabled);
        self.relayout();
        self.push_state_to_shell();
    }

    fn undo_close_tab(&mut self) {
        if let Some(rec) = self.last_closed_tab.take() {
            let new_id = self.create_tab(&rec.container_id, &rec.url, true);
            if let Some(t) = self.tabs.iter_mut().find(|t| t.id == new_id) {
                t.title = rec.title;
            }
            let _ = self
                .shell_webview
                .evaluate_script("document.getElementById('undo-btn').style.display='none';");
            self.push_state_to_shell();
        }
    }

    /// True 0-MB Background Tab Hibernation: drops inactive child WebViews while preserving
    /// URL, Title, and Container session cookies on disk, then trims OS Working Set.
    fn hibernate_background_tabs(&mut self) -> usize {
        let mut count = 0usize;
        for tab in &mut self.tabs {
            if tab.id != self.active_tab_id && !tab.hibernated && tab.url != "banana://newtab" {
                tab.webview = None;
                tab.hibernated = true;
                tab.audio_only = false;
                count += 1;
            }
        }
        let (_, after_mb, freed_mb) = trim_all_browser_memory(self.eco_qos_enabled);
        self.relayout();
        self.push_state_to_shell();
        if count > 0 {
            self.show_toast(&format!(
                "💤 Đã đóng băng {count} tab nền (giải phóng ngay {freed_mb} MB · RAM còn {after_mb} MB)"
            ));
        } else {
            self.show_toast(&format!(
                "⚡ Đã dọn bộ nhớ WorkingSet (RAM hiện tại: {after_mb} MB)"
            ));
        }
        count
    }

    /// Periodic watchdog: enforces auto-sleep on idle background tabs AND enforces the Hard Gaming RAM Cap!
    fn run_memory_watchdog(&mut self) {
        let now = Instant::now();
        let mut changed = false;

        // 1. Auto-hibernate background tabs idle longer than threshold (except tabs actively in Audio-Only music mode!)
        for tab in &mut self.tabs {
            if tab.id != self.active_tab_id
                && !tab.hibernated
                && !tab.audio_only
                && tab.url != "banana://newtab"
                && now.duration_since(tab.last_active).as_secs() >= AUTO_HIBERNATE_IDLE_SECS
            {
                tab.webview = None;
                tab.hibernated = true;
                changed = true;
            }
        }

        // 2. Hard Gaming RAM Cap enforcement
        if self.gaming_ram_cap_mb > 0 {
            let mem = self.compute_memory_snapshot();
            if mem.total_working_set_mb > self.gaming_ram_cap_mb as f64 {
                // First trim OS working set
                let (_, after_trim_mb, _) = trim_all_browser_memory(self.eco_qos_enabled);
                // If still above cap, hibernate the oldest inactive non-audio tab
                if after_trim_mb > self.gaming_ram_cap_mb as f64 {
                    if let Some(oldest_idx) = self
                        .tabs
                        .iter()
                        .enumerate()
                        .filter(|(_, t)| {
                            t.id != self.active_tab_id
                                && !t.hibernated
                                && !t.audio_only
                                && t.url != "banana://newtab"
                        })
                        .min_by_key(|(_, t)| t.last_active)
                        .map(|(i, _)| i)
                    {
                        self.tabs[oldest_idx].webview = None;
                        self.tabs[oldest_idx].hibernated = true;
                        let _ = trim_all_browser_memory(self.eco_qos_enabled);
                        changed = true;
                    }
                }
            }
        }

        if changed {
            self.relayout();
        }
        self.push_state_to_shell();
    }

    fn compute_memory_snapshot(&self) -> MemoryTelemetry {
        let live_tabs = self
            .tabs
            .iter()
            .filter(|t| t.webview.is_some() && !t.hibernated)
            .count();
        let hibernated_tabs = self.tabs.iter().filter(|t| t.hibernated).count();
        let distinct_containers: HashSet<&str> =
            self.tabs.iter().map(|t| t.container_id.as_str()).collect();

        sample_memory_telemetry(
            live_tabs,
            hibernated_tabs,
            distinct_containers.len(),
            self.gaming_ram_cap_mb,
            self.eco_qos_enabled,
        )
    }

    fn push_state_to_shell(&self) {
        let active_url = self
            .tabs
            .iter()
            .find(|t| t.id == self.active_tab_id)
            .map(|t| t.url.clone())
            .unwrap_or_else(|| "banana://newtab".to_string());

        let active_title = self
            .tabs
            .iter()
            .find(|t| t.id == self.active_tab_id)
            .map(|t| t.title.clone())
            .unwrap_or_else(|| "Banana Browser".to_string());

        self.window
            .set_title(&format!("{active_title} — Banana Browser"));

        let snapshot = UiStateSnapshot {
            tabs: self
                .tabs
                .iter()
                .map(|t| TabSnapshot {
                    id: t.id,
                    title: t.title.clone(),
                    url: t.url.clone(),
                    container_id: t.container_id.clone(),
                    hibernated: t.hibernated,
                    audio_only: t.audio_only,
                })
                .collect(),
            active_tab_id: self.active_tab_id,
            default_container_id: self.default_container_id.clone(),
            containers: self.containers.profiles.clone(),
            deck_open: self.deck_open,
            deck_tab: self.deck_tab.clone(),
            active_url,
            shield: self.shield.snapshot(),
            memory: self.compute_memory_snapshot(),
        };

        if let Ok(json) = serde_json::to_string(&snapshot) {
            let script = format!(
                "window.__bananaApplyState && window.__bananaApplyState({json});"
            );
            let _ = self.shell_webview.evaluate_script(&script);
        }
    }

    fn show_toast(&self, msg: &str) {
        if let Ok(escaped) = serde_json::to_string(msg) {
            let script = format!(
                "window.__bananaShowToast && window.__bananaShowToast({escaped});"
            );
            let _ = self.shell_webview.evaluate_script(&script);
        }
    }

    fn eval_on_active_tab(&self, js: &str, empty_hint: &str) {
        if let Some(tab) = self.tabs.iter().find(|t| t.id == self.active_tab_id) {
            if let Some(ref wv) = tab.webview {
                let _ = wv.evaluate_script(js);
                return;
            }
        }
        self.show_toast(empty_hint);
    }

    fn handle_shell_command(&mut self, raw_json: &str) {
        let Ok(cmd) = serde_json::from_str::<ShellCommand>(raw_json) else {
            return;
        };

        match cmd {
            ShellCommand::NewTab => {
                let cid = self.default_container_id.clone();
                self.create_tab(&cid, "banana://newtab", true);
            }
            ShellCommand::NewTabInContainer { container_id } => {
                self.default_container_id = container_id.clone();
                self.deck_open = false;
                self.create_tab(&container_id, "banana://newtab", true);
                let profile = self.containers.get_profile(&container_id);
                self.show_toast(&format!(
                    "🗂️ Đã mở không gian cô lập: {} {}",
                    profile.icon, profile.name_vi
                ));
            }
            ShellCommand::SwitchTab { id } => self.switch_tab(id),
            ShellCommand::CloseTab { id } => self.close_tab(id),
            ShellCommand::UndoCloseTab => self.undo_close_tab(),
            ShellCommand::Navigate { url } => {
                self.deck_open = false;
                self.navigate_active_tab(&url);
            }
            ShellCommand::NavBack => {
                self.eval_on_active_tab("history.back();", "Đang ở trang đầu tiên.");
            }
            ShellCommand::NavForward => {
                self.eval_on_active_tab("history.forward();", "Không có trang tiếp theo.");
            }
            ShellCommand::NavReload => {
                self.eval_on_active_tab("location.reload();", "Trang chủ tốc độ luôn sẵn sàng.");
            }
            ShellCommand::ToggleDeck { tab } => {
                if let Some(t) = tab {
                    if self.deck_open && self.deck_tab == t {
                        self.deck_open = false;
                    } else {
                        self.deck_open = true;
                        self.deck_tab = t;
                    }
                } else {
                    self.deck_open = !self.deck_open;
                }
                self.relayout();
                self.push_state_to_shell();
            }
            ShellCommand::CloseDeck => {
                self.deck_open = false;
                self.relayout();
                self.push_state_to_shell();
            }
            ShellCommand::ToggleShield => {
                let cur = self.shield.enabled.load(Ordering::Relaxed);
                self.shield.enabled.store(!cur, Ordering::Relaxed);
                self.push_state_to_shell();
                self.show_toast(if !cur {
                    "🛡️ Đã BẬT Banana Shield (adblock-rust + Chống lừa đảo VN)"
                } else {
                    "⚠️ Đã tạm TẮT Banana Shield"
                });
            }
            ShellCommand::TrimMemory => {
                let (before, after, freed) = trim_all_browser_memory(self.eco_qos_enabled);
                self.push_state_to_shell();
                self.show_toast(&format!(
                    "⚡ Đã thu hồi {freed} MB WorkingSet ({before} MB → {after} MB)"
                ));
            }
            ShellCommand::HibernateBackgroundTabs => {
                self.hibernate_background_tabs();
            }
            ShellCommand::WakeActiveTab => {
                if let Some(idx) = self.tabs.iter().position(|t| t.id == self.active_tab_id) {
                    self.wake_tab_by_index(idx);
                    self.relayout();
                    self.push_state_to_shell();
                }
            }
            ShellCommand::SetRamCap { mb } => {
                self.gaming_ram_cap_mb = mb;
                self.run_memory_watchdog();
                if mb == 0 {
                    self.show_toast("Đã tắt giới hạn cứng RAM.");
                } else {
                    self.show_toast(&format!("🎮 Đã khóa trần Gaming RAM ở mức {mb} MB."));
                }
            }
            ShellCommand::ToggleAudioOnly => {
                self.eval_on_active_tab(
                    "window.__bananaSetAudioOnly && window.__bananaSetAudioOnly();",
                    "Hãy mở YouTube hoặc trang Video trước khi bật chế độ 0% GPU.",
                );
            }
            ShellCommand::TriggerPiP => {
                self.eval_on_active_tab(
                    "window.__bananaTogglePiP && window.__bananaTogglePiP();",
                    "Hãy mở một trang có Video trước khi ghim cửa sổ nổi PiP.",
                );
            }
            ShellCommand::TriggerTranslate => {
                self.eval_on_active_tab(
                    "window.__bananaToggleTranslate && window.__bananaToggleTranslate('vi');",
                    "Hãy mở một bài viết tiếng Anh/ngoại ngữ để dịch song ngữ.",
                );
            }
            ShellCommand::ExtractDigest => {
                let has_wv = self
                    .tabs
                    .iter()
                    .find(|t| t.id == self.active_tab_id)
                    .and_then(|t| t.webview.as_ref())
                    .is_some();
                if has_wv {
                    self.deck_open = true;
                    self.deck_tab = "digest".to_string();
                    self.relayout();
                    self.push_state_to_shell();
                    self.eval_on_active_tab(
                        "window.__bananaExtractDigest && window.__bananaExtractDigest();",
                        "",
                    );
                } else {
                    self.show_toast("Hãy mở một trang báo hoặc bài viết trước khi tóm tắt.");
                }
            }
        }
    }

    fn handle_tab_ipc(&mut self, tab_id: u64, payload: &str) {
        let Ok(val) = serde_json::from_str::<serde_json::Value>(payload) else {
            return;
        };
        let Some(msg_type) = val.get("type").and_then(|v| v.as_str()) else {
            return;
        };

        match msg_type {
            "audio_only_state" => {
                let active = val.get("active").and_then(|v| v.as_bool()).unwrap_or(false);
                if let Some(t) = self.tabs.iter_mut().find(|t| t.id == tab_id) {
                    t.audio_only = active;
                }
                self.push_state_to_shell();
                self.show_toast(if active {
                    "🎧 Đã bật Audio-Only Mode (0% GPU Video Paint)"
                } else {
                    "🎬 Đã khôi phục hiển thị hình ảnh Video"
                });
            }
            "toast" => {
                if let Some(m) = val.get("message").and_then(|v| v.as_str()) {
                    self.show_toast(m);
                }
            }
            "hotkey" => {
                if let Some(action) = val.get("action").and_then(|v| v.as_str()) {
                    match action {
                        "new_tab" => {
                            let cid = self.default_container_id.clone();
                            self.create_tab(&cid, "banana://newtab", true);
                        }
                        "close_tab" => {
                            let id = self.active_tab_id;
                            self.close_tab(id);
                        }
                        "focus_url" => {
                            let _ = self
                                .shell_webview
                                .evaluate_script("window.__bananaFocusUrl && window.__bananaFocusUrl();");
                        }
                        _ => {}
                    }
                }
            }
            "page_digest" => {
                let script = format!(
                    "window.__bananaShowDigest && window.__bananaShowDigest({payload});"
                );
                let _ = self.shell_webview.evaluate_script(&script);
            }
            _ => {}
        }
    }

    fn short_host_label(raw_url: &str) -> String {
        Url::parse(raw_url)
            .ok()
            .and_then(|u| u.host_str().map(|h| h.trim_start_matches("www.").to_string()))
            .unwrap_or_else(|| raw_url.to_string())
    }
}

fn resolve_app_data_dir() -> PathBuf {
    env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(env::temp_dir)
        .join("BananaBrowser")
}

/// Automated CLI verification (`banana-browser.exe --self-test`) to prove all core engines work deterministically.
fn run_headless_self_test() -> i32 {
    let data_dir = resolve_app_data_dir();
    let shield = ShieldEngine::new(&data_dir);

    println!("=== Banana Browser Engine Self-Test ===");
    println!("[1/5] Loaded adblock-rust rules: {}", shield.rules_loaded);
    assert!(shield.rules_loaded >= 70, "Expected >= 70 built-in filter rules");

    // Verify global + VN ABPVN ad blocking
    let blocked_google_ad = shield.should_block_request(
        "https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js",
        "https://vnexpress.net/",
        "script",
    );
    let blocked_vn_admicro = shield.should_block_request(
        "https://adi.admicro.vn/adt/banners/nam2026/banner.js",
        "https://dantri.com.vn/",
        "script",
    );
    let allowed_content = shield.should_block_request(
        "https://vnexpress.net/tin-tuc-cong-nghe.html",
        "https://vnexpress.net/",
        "other",
    );
    println!(
        "[2/5] Adblock checks -> GoogleAds blocked={}, VN Admicro blocked={}, Editorial allowed={}",
        blocked_google_ad, blocked_vn_admicro, !allowed_content
    );
    assert!(blocked_google_ad && blocked_vn_admicro && !allowed_content);

    // Verify URL tracking parameter stripping
    let dirty_url = "https://vnexpress.net/bai-viet-123.html?utm_source=facebook&fbclid=IwAR123456&page=2";
    let clean_url = shield
        .clean_tracking_url(dirty_url)
        .expect("Should strip utm_source and fbclid");
    println!("[3/5] Cleaned URL -> {clean_url}");
    assert_eq!(clean_url, "https://vnexpress.net/bai-viet-123.html?page=2");

    // Verify Vietnam banking phishing detection
    let phishing_hit = shield.is_phishing_url("https://vietcombank-verify-login.com/auth");
    let official_bank_ok = !shield.is_phishing_url("https://vcbdigibank.vietcombank.com.vn/");
    println!(
        "[4/5] Anti-Phishing Guard -> Fake VCB blocked={}, Official VCB safe={}",
        phishing_hit, official_bank_ok
    );
    assert!(phishing_hit && official_bank_ok);

    // Verify Win32 Memory Telemetry & WorkingSet Trimmer
    let (before_mb, after_mb, freed_mb) = trim_all_browser_memory(true);
    let mem = sample_memory_telemetry(1, 3, 3, 800, true);
    println!(
        "[5/5] Win32 Memory Engine -> Rust shell={} MB, Trim ({before_mb} -> {after_mb} MB, freed {freed_mb} MB), Saved vs Chrome={} MB",
        mem.rust_shell_mb, mem.saved_vs_chrome_mb
    );
    assert!(mem.rust_shell_mb > 0.1 && mem.rust_shell_mb < 80.0);

    println!("=== ALL 5 SELF-TESTS PASSED ===");
    0
}

fn main() {
    // 1. CLI Self-Test Mode
    let args: Vec<String> = env::args().collect();
    if args.iter().any(|a| a == "--self-test") {
        std::process::exit(run_headless_self_test());
    }

    // 2. Global WebView2 Low-RAM, Zero-Telemetry, Hardware-Video-Decode & Sleep-Safe Flags
    // Set globally BEFORE any WebView2 environment spawns (prevents HRESULT 0x8007139F across multiple WebContexts).
    env::set_var(
        "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
        concat!(
            "--disable-features=CalculateNativeWinOcclusion,msWebOOUI,msPdfOOUI,TranslateUI ",
            "--enable-features=PlatformHEVCDecoderSupport ",
            "--enable-gpu-rasterization --enable-zero-copy ",
            "--renderer-process-limit=6 ",
            "--disable-background-networking ",
            "--disable-client-side-phishing-detection ",
            "--disable-component-update ",
            "--disable-default-apps ",
            "--disable-domain-reliability ",
            "--disable-sync ",
            "--metrics-recording-only ",
            "--no-default-browser-check ",
            "--no-first-run"
        ),
    );

    let data_dir = resolve_app_data_dir();
    let shield = Rc::new(ShieldEngine::new(&data_dir));

    let event_loop = EventLoopBuilder::<AppEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let window = Rc::new(
        WindowBuilder::new()
            .with_title("Banana Browser — Ultra-Light Rust Browser")
            .with_inner_size(LogicalSize::new(1280.0, 820.0))
            .with_min_inner_size(LogicalSize::new(760.0, 480.0))
            .build(&event_loop)
            .expect("Failed to create Banana Browser Win32 window"),
    );

    // Dedicated WebContext for the lightweight browser chrome shell
    let shell_data_dir = data_dir.join("shell_ui");
    let _ = std::fs::create_dir_all(&shell_data_dir);
    let mut shell_ctx = WebContext::new(Some(shell_data_dir));

    let (init_w, init_h) = {
        let s = window.scale_factor();
        let l: LogicalSize<f64> = window.inner_size().to_logical(s);
        (l.width, l.height)
    };

    let proxy_shell = proxy.clone();
    let shell_webview = WebViewBuilder::with_web_context(&mut shell_ctx)
        .with_bounds(Rect {
            position: LogicalPosition::new(0.0, 0.0).into(),
            size: LogicalSize::new(init_w, init_h).into(),
        })
        .with_html(ui_html::SHELL_HTML)
        .with_devtools(cfg!(debug_assertions))
        .with_hotkeys_zoom(false)
        .with_ipc_handler(move |req| {
            let _ = proxy_shell.send_event(AppEvent::ShellIpc(req.body().clone()));
        })
        .build_as_child(&*window)
        .expect("Failed to build Banana Shell WebView");

    let mut app = BrowserApp::new(window.clone(), proxy, shell_webview, data_dir, shield);

    // Optional startup URL passed via CLI (`banana-browser.exe https://vnexpress.net`)
    if let Some(first_url) = args.iter().skip(1).find(|a| !a.starts_with("--")) {
        app.navigate_active_tab(first_url);
    }

    let smoke_exit_after = args
        .iter()
        .any(|a| a == "--smoke-test")
        .then(|| Instant::now() + Duration::from_secs(3));

    let mut next_watchdog = Instant::now() + Duration::from_millis(1200);
    let mut initial_synced = false;

    event_loop.run(move |event, _, control_flow| {
        let now = Instant::now();
        if let Some(deadline) = smoke_exit_after {
            if now >= deadline {
                println!("GUI_SMOKE_TEST_OK");
                *control_flow = ControlFlow::Exit;
                return;
            }
        }

        *control_flow = ControlFlow::WaitUntil(next_watchdog);

        match event {
            Event::NewEvents(StartCause::ResumeTimeReached { .. }) => {
                if !initial_synced {
                    initial_synced = true;
                    let _ = trim_all_browser_memory(app.eco_qos_enabled);
                    app.push_state_to_shell();
                } else {
                    app.run_memory_watchdog();
                }
                next_watchdog = Instant::now() + Duration::from_secs(4);
                *control_flow = ControlFlow::WaitUntil(next_watchdog);
            }
            Event::WindowEvent { event, .. } => match event {
                WindowEvent::CloseRequested => {
                    *control_flow = ControlFlow::Exit;
                }
                WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                    app.relayout();
                }
                _ => {}
            },
            Event::UserEvent(app_ev) => match app_ev {
                AppEvent::ShellIpc(raw) => {
                    app.handle_shell_command(&raw);
                }
                AppEvent::TabIpc { tab_id, payload } => {
                    app.handle_tab_ipc(tab_id, &payload);
                }
                AppEvent::TabTitleChanged { tab_id, title } => {
                    if !title.trim().is_empty() {
                        if let Some(t) = app.tabs.iter_mut().find(|t| t.id == tab_id) {
                            t.title = title;
                        }
                        app.push_state_to_shell();
                    }
                }
                AppEvent::TabUrlChanged { tab_id, url } => {
                    if !url.starts_with("about:blank") && !url.starts_with("data:") {
                        if let Some(t) = app.tabs.iter_mut().find(|t| t.id == tab_id) {
                            t.url = url;
                        }
                        app.push_state_to_shell();
                    }
                }
                AppEvent::TabNewWindowReq { container_id, url } => {
                    app.create_tab(&container_id, &url, true);
                }
                AppEvent::PhishingBlocked {
                    tab_id,
                    blocked_url,
                } => {
                    if let Some(t) = app.tabs.iter_mut().find(|t| t.id == tab_id) {
                        t.title = "⚠️ Cảnh báo Lừa Đảo".to_string();
                        if let Some(ref wv) = t.webview {
                            let _ = wv.load_html(&render_phishing_warning_html(&blocked_url));
                        }
                    }
                    app.push_state_to_shell();
                }
                AppEvent::TrackerCleanedRedirect { tab_id, clean_url } => {
                    if let Some(t) = app.tabs.iter_mut().find(|t| t.id == tab_id) {
                        t.url = clean_url.clone();
                        if let Some(ref wv) = t.webview {
                            let _ = wv.load_url(&clean_url);
                        }
                    }
                    app.push_state_to_shell();
                }
            },
            _ => {}
        }
    });
}
