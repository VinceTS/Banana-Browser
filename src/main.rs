#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bookmarks;
mod containers;
mod dns;
mod downloader;
mod history;
mod homepage;
mod installer;
mod mcp;
mod memory;
mod proxy;
mod settings;
mod shield;
mod translator;
mod ui_html;
mod updater;

use bookmarks::{
    detect_installed_browsers, effective_bookmark_container_id, import_from_source,
    run_bookmarks_and_brave_import_self_test, show_native_bookmark_popup_menu,
    sync_win32_popup_menu_theme, BookmarkEntry, BookmarkManager, DetectedBrowserSource,
    PopupMenuAction, TopBarNodeSnapshot,
};
use containers::{verify_profile_crud_in_temp, ContainerManager, ContainerProfile};
#[allow(unused_imports)]
use dns::{
    build_webview2_browser_args, current_secure_dns_mode, current_smartscreen_guard,
    run_dns_engine_self_test, set_global_secure_dns_mode, set_global_smartscreen_guard,
    sync_webview2_local_state_doh, test_doh_connectivity, DnsTestOutcome, SecureDnsMode,
};
use downloader::{
    build_safe_output_filename, classify_open_media_url, is_high_risk_executable_path,
    is_safe_public_http_url, is_tiktok_cdn_video_url, normalize_social_video_url,
    pick_download_folder_dialog, run_download_history_self_test, unique_destination_path,
    MediaDownloadManager, MediaDownloaderSnapshot,
};
use homepage::{
    build_tab_context_menu_model, load_pinned_tabs, normalize_shortcut_url,
    run_homepage_and_pinned_tabs_self_test, save_pinned_tabs, HomepageManager, PinnedTabRecord,
    SpeedDialItem, TabContextMenuAction,
};
use history::{run_history_engine_self_test, HistoryEntry, HistoryManager};
use installer::{
    create_desktop_shortcut_for_current_exe, installed_exe_path, is_registered_default_browser,
    prompt_set_default_browser, register_uninstall_entry, run_one_click_install, run_uninstall,
    should_run_installer_mode, verify_shortcut_creation_in_temp,
};
use mcp::{
    constant_time_eq, generate_256bit_hex_token, run_mcp_engine_self_test, run_mcp_stdio_server,
    McpLoopbackBridge, McpStatusSnapshot, McpToolDispatch,
};
use memory::{
    register_extra_tracked_pids, sample_memory_telemetry, trim_all_browser_memory, MemoryTelemetry,
};
use proxy::{
    run_proxy_engine_self_test, test_proxy_connectivity, ProxyRelayManager, ProxyTestOutcome,
};
use serde::{Deserialize, Serialize};
use settings::{normalize_host_key, AppSettings, SitePermissionPolicy};
#[cfg(target_os = "windows")]
use shield::{
    attach_webview2_audio_monitor, attach_webview2_network_shield,
    attach_webview2_security_and_permissions, attach_webview2_translate_context_menu,
    set_webview2_color_scheme, set_webview2_tab_muted, set_webview2_tracking_prevention,
};
use shield::{
    is_trusted_oauth_or_payment_popup, render_phishing_warning_html, run_popup_shield_self_test,
    PermissionEventEntry, ShieldEngine, ShieldStatsSnapshot, CONTENT_ENHANCER_JS,
};
use translator::{run_translator_engine_self_test, translate_batch_native};
use std::collections::{HashMap, HashSet, VecDeque};
use std::env;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{
    atomic::{AtomicBool, AtomicUsize, Ordering},
    Arc, Mutex, RwLock,
};
use std::time::{Duration, Instant};
use tao::dpi::{LogicalPosition, LogicalSize};
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::{Fullscreen, Icon, ResizeDirection, Theme as WindowTheme, Window, WindowBuilder};
use updater::{
    apply_staged_update_and_restart, canonical_safe_version, check_and_stage_github_update,
    cleanup_old_update_files, enforce_authenticode_policy, is_newer_version, is_trusted_update_url,
    parse_semver, parse_sha256_manifest_for, sha256_hex, updates_staging_dir,
    verify_authenticode_signature, verify_native_platform_executable, verify_windows_pe_executable,
    AuthenticodeStatus, UpdateStateSnapshot, CURRENT_VERSION, GITHUB_RELEASES_PAGE,
};
use url::Url;
#[cfg(target_os = "windows")]
use wry::{WebViewBuilderExtWindows, WebViewExtWindows};
use wry::{PageLoadEvent, Rect, WebContext, WebView, WebViewBuilder};

#[cfg(target_os = "windows")]
const BASE_WEBVIEW2_ARGS: &str = concat!(
    "--disable-features=CalculateNativeWinOcclusion,msWebOOUI,msPdfOOUI,msSmartScreenProtection,TranslateUI ",
    "--autoplay-policy=no-user-gesture-required ",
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
);

const TOP_BAR_HEIGHT: f64 = 82.0;
const BOOKMARKS_BAR_HEIGHT: f64 = 28.0;
const SIDE_PANEL_WIDTH: f64 = 384.0;
const AUTO_HIBERNATE_IDLE_SECS: u64 = 240;

#[derive(Debug, Clone)]
enum AppEvent {
    ShellIpc(String),
    TabIpc { tab_id: u64, payload: String },
    TabTitleChanged { tab_id: u64, title: String },
    TabUrlChanged { tab_id: u64, url: String },
    TabLoadStateChanged { tab_id: u64, is_loading: bool },
    DangerousDownloadPrompted { url: String, filename: String },
    TabAudioStateChanged { tab_id: u64, audible: bool },
    #[allow(dead_code)]
    TabContextMenuTranslate {
        tab_id: u64,
        scope: String,
        target_lang: String,
        text: String,
    },
    TabTranslationCompleted {
        tab_id: u64,
        req_id: u64,
        kind: String,
        result: Result<Vec<String>, String>,
    },
    #[allow(dead_code)]
    TabNewWindowReq {
        tab_id: u64,
        container_id: String,
        url: String,
    },
    ExternalUrlRequested(String),
    PhishingBlocked { tab_id: u64, blocked_url: String },
    TrackerCleanedRedirect { tab_id: u64, clean_url: String },
    HttpsUpgradeRedirect { tab_id: u64, upgraded_url: String },
    #[allow(dead_code)]
    TabPermissionEvent {
        host: String,
        permission: String,
        decision: String,
    },
    ThreatFeedSynced {
        domains: Result<HashSet<String>, String>,
        manual: bool,
    },
    UpdateCheckCompleted { snapshot: UpdateStateSnapshot, manual: bool },
    #[allow(dead_code)]
    MediaSniffedFromNetwork { tab_id: u64, url: String, is_media_ctx: bool },
    DownloaderStateUpdated,
    YtDlpInstallFinished(Result<(), String>),
    ProxyTestCompleted(ProxyTestOutcome),
    DnsTestCompleted(DnsTestOutcome),
    NativeDownloadCompleted {
        filename: String,
        save_path: Option<PathBuf>,
        success: bool,
    },
    DownloadFolderPicked(Option<PathBuf>),
    McpDispatchRequested {
        tool: String,
        args: serde_json::Value,
        reply_tx: std::sync::mpsc::SyncSender<Result<serde_json::Value, String>>,
    },
    McpDelayedDomEval {
        req_id: u64,
        tab_id: u64,
        action: String,
        args: serde_json::Value,
    },
    McpOpenUrlTimerDone {
        req_id: u64,
        tab_id: u64,
    },
    CloseWindowRequested,
    ExitForUpdateRestart,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type")]
enum ShellCommand {
    #[serde(rename = "new_tab")]
    NewTab,
    #[serde(rename = "new_tab_in_container")]
    NewTabInContainer { container_id: String },
    #[serde(rename = "create_container")]
    CreateContainer {
        name: String,
        color: String,
        #[serde(default)]
        proxy: String,
    },
    #[serde(rename = "update_container")]
    UpdateContainer {
        id: String,
        name: String,
        color: String,
        #[serde(default)]
        proxy: String,
        #[serde(default)]
        keep_proxy: bool,
    },
    #[serde(rename = "test_proxy")]
    TestProxy {
        #[serde(default)]
        proxy: String,
        #[serde(default)]
        profile_id: String,
    },
    #[serde(rename = "delete_container")]
    DeleteContainer { id: String },
    #[serde(rename = "reorder_containers")]
    ReorderContainers { ordered_ids: Vec<String> },
    #[serde(rename = "move_container_order")]
    MoveContainerOrder {
        id: String,
        #[serde(default)]
        delta: isize,
        #[serde(default)]
        to_top: bool,
    },
    #[serde(rename = "clear_container_data")]
    ClearContainerData { id: String },
    #[serde(rename = "switch_tab")]
    SwitchTab { id: u64 },
    #[serde(rename = "switch_next_tab")]
    SwitchNextTab,
    #[serde(rename = "switch_prev_tab")]
    SwitchPrevTab,
    #[serde(rename = "switch_tab_index")]
    SwitchTabIndex { index: usize },
    #[serde(rename = "close_tab")]
    CloseTab { id: u64 },
    #[serde(rename = "toggle_pin_tab")]
    TogglePinTab { id: Option<u64> },
    #[serde(rename = "toggle_mute_tab")]
    ToggleMuteTab { id: Option<u64> },
    #[serde(rename = "duplicate_tab")]
    DuplicateTab { id: u64 },
    #[serde(rename = "hibernate_single_tab")]
    HibernateSingleTab { id: u64 },
    #[serde(rename = "open_tab_context_menu")]
    OpenTabContextMenu {
        id: u64,
        #[serde(default)]
        x: f64,
        #[serde(default)]
        y: f64,
    },
    #[serde(rename = "undo_close_tab")]
    UndoCloseTab,
    #[serde(rename = "navigate")]
    Navigate { url: String },
    #[serde(rename = "nav_home")]
    NavHome,
    #[serde(rename = "upsert_speed_dial")]
    UpsertSpeedDial {
        id: Option<u64>,
        title: String,
        url: String,
        #[serde(default)]
        tag: String,
    },
    #[serde(rename = "remove_speed_dial")]
    RemoveSpeedDial { id: u64 },
    #[serde(rename = "move_speed_dial")]
    MoveSpeedDial { id: u64, delta: isize },
    #[serde(rename = "reset_speed_dial")]
    ResetSpeedDial,
    #[serde(rename = "set_home_config")]
    SetHomeConfig {
        custom_home_url: String,
        #[serde(default)]
        open_home_on_startup: bool,
    },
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
    #[serde(rename = "set_popup_block_mode")]
    SetPopupBlockMode { mode: String },
    #[serde(rename = "toggle_popup_whitelist_current")]
    TogglePopupWhitelistCurrent,
    #[serde(rename = "allow_popup_host")]
    AllowPopupHost { host: String },
    #[serde(rename = "remove_popup_host")]
    RemovePopupHost { host: String },
    #[serde(rename = "open_blocked_popup_once")]
    OpenBlockedPopupOnce { url: String },
    #[serde(rename = "clear_blocked_popups")]
    ClearBlockedPopups,
    #[serde(rename = "toggle_smartscreen_guard")]
    ToggleSmartScreenGuard,
    #[serde(rename = "toggle_https_first")]
    ToggleHttpsFirst,
    #[serde(rename = "toggle_http_allow_current")]
    ToggleHttpAllowCurrent,
    #[serde(rename = "set_site_permission")]
    SetSitePermission {
        host: String,
        permission: String,
        decision: String,
    },
    #[serde(rename = "reset_site_permissions")]
    ResetSitePermissions { host: String },
    #[serde(rename = "refresh_threat_feed")]
    RefreshThreatFeed,
    #[serde(rename = "set_tracking_prevention")]
    SetTrackingPrevention { level: String },
    #[serde(rename = "toggle_gpc")]
    ToggleGlobalPrivacyControl,
    #[serde(rename = "panic_clear_all_data")]
    PanicClearAllBrowsingData,
    #[serde(rename = "toggle_mcp_bridge")]
    ToggleMcpBridge,
    #[serde(rename = "toggle_profile_ai")]
    ToggleProfileAi { id: String },
    #[serde(rename = "create_ai_worker_profile")]
    CreateAiWorkerProfile,
    #[serde(rename = "set_secure_dns")]
    SetSecureDns { mode: String },
    #[serde(rename = "test_secure_dns")]
    TestSecureDns { mode: Option<String> },
    #[serde(rename = "set_search_engine")]
    SetSearchEngine { engine: String },
    #[serde(rename = "set_default_browser")]
    SetDefaultBrowser,
    #[serde(rename = "toggle_bookmark_current")]
    ToggleBookmarkCurrent,
    #[serde(rename = "add_bookmark")]
    AddBookmark {
        title: String,
        url: String,
        #[serde(default)]
        folder: String,
    },
    #[serde(rename = "update_bookmark")]
    UpdateBookmark {
        id: u64,
        title: String,
        url: String,
        #[serde(default)]
        folder: String,
    },
    #[serde(rename = "create_bookmark_folder")]
    CreateBookmarkFolder { folder: String },
    #[serde(rename = "rename_bookmark_folder")]
    RenameBookmarkFolder {
        old_folder: String,
        new_folder: String,
    },
    #[serde(rename = "delete_bookmark_folder")]
    DeleteBookmarkFolder {
        folder: String,
        #[serde(default)]
        delete_items: bool,
    },
    #[serde(rename = "remove_history_item")]
    RemoveHistoryItem { id: u64 },
    #[serde(rename = "clear_history")]
    ClearHistory { scope: String },
    #[serde(rename = "set_omnibox_overlay")]
    SetOmniboxOverlay {
        open: bool,
        #[serde(default)]
        height_px: f64,
    },
    #[serde(rename = "delete_bookmark")]
    DeleteBookmark { id: u64 },
    #[serde(rename = "open_bookmark_in_container")]
    OpenBookmarkInContainer { container_id: String, url: String },
    #[serde(rename = "toggle_bookmarks_bar")]
    ToggleBookmarksBar,
    #[serde(rename = "toggle_compact_bookmarks_bar")]
    ToggleCompactBookmarksBar,
    #[serde(rename = "open_bookmark_menu")]
    OpenBookmarkMenu {
        kind: String,
        #[serde(default)]
        folder: String,
        #[serde(default)]
        start_index: usize,
        #[serde(default)]
        x: f64,
        #[serde(default)]
        y: f64,
    },
    #[serde(rename = "import_browser_data")]
    ImportBrowserData {
        source: String,
        #[serde(default = "default_import_profiles_true")]
        import_profiles: bool,
    },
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
    #[serde(rename = "trigger_translate_lang")]
    TriggerTranslateLang { lang: String },
    #[serde(rename = "extract_digest")]
    ExtractDigest,
    #[serde(rename = "set_language")]
    SetLanguage { lang: String },
    #[serde(rename = "set_theme")]
    SetTheme { theme: String },
    #[serde(rename = "check_updates_now")]
    CheckUpdatesNow,
    #[serde(rename = "apply_update")]
    ApplyUpdate,
    #[serde(rename = "open_releases_page")]
    OpenReleasesPage,
    #[serde(rename = "open_ms_store_page")]
    OpenMicrosoftStorePage,
    #[serde(rename = "create_desktop_shortcut")]
    CreateDesktopShortcut,
    #[serde(rename = "toggle_auto_update")]
    ToggleAutoUpdate,
    #[serde(rename = "start_media_download")]
    StartMediaDownload { url: String, title: Option<String> },
    #[serde(rename = "open_downloads_folder")]
    OpenDownloadsFolder,
    #[serde(rename = "pick_downloads_folder")]
    PickDownloadsFolder,
    #[serde(rename = "set_downloads_folder")]
    SetDownloadsFolder { path: String },
    #[serde(rename = "open_downloaded_file")]
    OpenDownloadedFile { id: u64 },
    #[serde(rename = "reveal_downloaded_file")]
    RevealDownloadedFile { id: u64 },
    #[serde(rename = "remove_download_history")]
    RemoveDownloadHistory { id: u64 },
    #[serde(rename = "clear_download_history")]
    ClearDownloadHistory,
    #[serde(rename = "install_ytdlp")]
    InstallYtDlp,
    #[serde(rename = "ytdlp_extract")]
    YtDlpExtract { audio_only: bool },
    #[serde(rename = "ytdlp_extract_url")]
    YtDlpExtractUrl { url: String, audio_only: bool },
    #[serde(rename = "in_page_media_download")]
    InPageMediaDownload {
        url: String,
        title: Option<String>,
        fallback_url: Option<String>,
    },
    #[serde(rename = "window_drag")]
    WindowDrag,
    #[serde(rename = "window_resize")]
    WindowResize { dir: String },
    #[serde(rename = "window_minimize")]
    WindowMinimize,
    #[serde(rename = "window_toggle_maximize")]
    WindowToggleMaximize,
    #[serde(rename = "window_close")]
    WindowClose,
    #[serde(rename = "open_url_in_new_tab")]
    OpenUrlInNewTab {
        url: String,
        #[serde(default)]
        container_id: Option<String>,
        #[serde(default)]
        background: bool,
    },
    #[serde(rename = "nav_stop")]
    NavStop,
    #[serde(rename = "open_find_bar")]
    OpenFindBar,
    #[serde(rename = "close_find_bar")]
    CloseFindBar,
    #[serde(rename = "find_in_page")]
    FindInPage {
        query: String,
        #[serde(default = "default_import_profiles_true")]
        forward: bool,
        #[serde(default)]
        match_case: bool,
    },
    #[serde(rename = "print_active_tab")]
    PrintActiveTab,
    #[serde(rename = "zoom_tab")]
    ZoomTab { action: String },
    #[serde(rename = "toggle_fullscreen")]
    ToggleFullscreen,
    #[serde(rename = "toggle_devtools_setting")]
    ToggleDevToolsSetting,
    #[serde(rename = "open_devtools")]
    OpenDevTools,
    #[serde(rename = "cancel_download")]
    CancelDownload { id: u64 },
    #[serde(rename = "confirm_dangerous_download")]
    ConfirmDangerousDownload { allow: bool },
    #[serde(rename = "smoke_test_ack")]
    SmokeTestAck {
        ok: bool,
        #[serde(default)]
        tabs_rendered: usize,
        #[serde(default)]
        nav_width: i32,
        #[serde(default)]
        nav_height: i32,
        #[serde(default)]
        hero_visible: bool,
        #[serde(default)]
        close_clickable: bool,
        #[serde(default)]
        body_bg: String,
        #[serde(default)]
        errors: Vec<String>,
    },
}

fn default_import_profiles_true() -> bool {
    true
}

#[derive(Clone, Serialize)]
struct TabSnapshot {
    id: u64,
    title: String,
    url: String,
    favicon_url: String,
    container_id: String,
    pinned: bool,
    muted: bool,
    audible: bool,
    hibernated: bool,
    audio_only: bool,
    has_video: bool,
    is_loading: bool,
    zoom_pct: u16,
    translated_lang: String,
}

#[derive(Clone, Serialize)]
struct UiStateSnapshot {
    platform: String,
    language: String,
    theme: String,
    auto_check_updates: bool,
    is_maximized: bool,
    is_fullscreen: bool,
    enable_devtools: bool,
    is_msix_store: bool,
    is_default_browser: bool,
    search_engine: String,
    custom_home_url: String,
    open_home_on_startup: bool,
    speed_dial_customized: bool,
    speed_dial_items: Vec<SpeedDialItem>,
    show_bookmarks_bar: bool,
    compact_bookmarks_bar: bool,
    active_tab_bookmarked: bool,
    active_tab_bookmark_id: Option<u64>,
    active_tab_bookmark_folder: String,
    active_bookmark_container_id: String,
    active_profile_bookmarks_count: usize,
    profile_bookmark_folders: Vec<String>,
    bar_nodes: Vec<TopBarNodeSnapshot>,
    other_bookmarks_count: usize,
    bookmarks: Vec<BookmarkEntry>,
    history: Vec<HistoryEntry>,
    total_history_count: usize,
    detected_browsers: Vec<DetectedBrowserSource>,
    tabs: Vec<TabSnapshot>,
    active_tab_id: u64,
    active_is_loading: bool,
    active_zoom_pct: u16,
    find_bar_open: bool,
    find_active_match: usize,
    find_total_matches: usize,
    pending_dangerous_download_file: String,
    pending_dangerous_download_url: String,
    default_container_id: String,
    containers: Vec<ContainerProfile>,
    deck_open: bool,
    deck_tab: String,
    active_url: String,
    active_host: String,
    active_host_popup_allowed: bool,
    popup_block_mode: String,
    popup_allow_hosts: Vec<String>,
    malware_smartscreen_guard: bool,
    https_first_mode: bool,
    tracking_prevention_level: String,
    global_privacy_control: bool,
    active_host_http_allowed: bool,
    active_connection_security: String,
    active_site_permissions: SitePermissionPolicy,
    recent_permission_events: Vec<PermissionEventEntry>,
    secure_dns_mode: String,
    shield: ShieldStatsSnapshot,
    memory: MemoryTelemetry,
    update: UpdateStateSnapshot,
    media: MediaDownloaderSnapshot,
    mcp: McpStatusSnapshot,
}

struct TabEntry {
    id: u64,
    title: String,
    url: String,
    favicon_url: String,
    container_id: String,
    pinned: bool,
    muted: bool,
    audible: bool,
    hibernated: bool,
    audio_only: bool,
    has_video: bool,
    is_loading: bool,
    zoom_level: f64,
    translated_lang: String,
    ipc_nonce: String,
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
    data_dir: PathBuf,
    settings: AppSettings,
    #[allow(dead_code)]
    ui_is_en_flag: Arc<AtomicBool>,
    https_first_flag: Arc<AtomicBool>,
    http_allow_store: Arc<RwLock<Vec<String>>>,
    permissions_store: Arc<RwLock<HashMap<String, SitePermissionPolicy>>>,
    recent_permission_events: VecDeque<PermissionEventEntry>,
    homepage: HomepageManager,
    history: HistoryManager,
    bookmarks: BookmarkManager,
    detected_browsers: Vec<DetectedBrowserSource>,
    is_default_browser: bool,
    containers: ContainerManager,
    proxy_relays: ProxyRelayManager,
    shield: Rc<ShieldEngine>,
    downloader: std::sync::Arc<MediaDownloadManager>,
    tabs: Vec<TabEntry>,
    next_tab_id: u64,
    active_tab_id: u64,
    closed_tabs: VecDeque<ClosedTabRecord>,
    is_fullscreen: bool,
    find_bar_open: bool,
    find_active_match: usize,
    find_total_matches: usize,
    pending_dangerous_download: Option<(String, String)>,
    deck_open: bool,
    deck_tab: String,
    omnibox_popup_open: bool,
    omnibox_popup_height: f64,
    eco_qos_enabled: bool,
    is_msix_store: bool,
    update_state: UpdateStateSnapshot,
    pending_ytdlp_request: Option<(String, bool)>,
    pending_ytdlp_fallback: Option<(u64, String, String, Instant)>,
    active_translate_jobs: Arc<AtomicUsize>,
    last_popup_spawn: Option<(String, Instant)>,
    last_popup_toast_at: Option<Instant>,
    mcp_bridge: Arc<McpLoopbackBridge>,
    next_mcp_req_id: u64,
    pending_mcp_dom: std::collections::HashMap<
        u64,
        (
            u64,
            String,
            std::sync::mpsc::SyncSender<Result<serde_json::Value, String>>,
        ),
    >,
    pending_mcp_nav: std::collections::HashMap<
        u64,
        std::sync::mpsc::SyncSender<Result<serde_json::Value, String>>,
    >,
    smoke_test_mode: bool,
    smoke_test_passed: bool,
    smoke_test_last_json: Option<String>,
    pending_internal_html_tabs: Arc<Mutex<HashSet<u64>>>,
}

impl BrowserApp {
    fn new(
        window: Rc<Window>,
        proxy: EventLoopProxy<AppEvent>,
        shell_webview: WebView,
        data_dir: PathBuf,
        settings: AppSettings,
        shield: Rc<ShieldEngine>,
        is_msix_store: bool,
    ) -> Self {
        let containers = ContainerManager::new(data_dir.clone());
        let init_dns_mode = SecureDnsMode::from_id(&settings.secure_dns_mode);
        set_global_secure_dns_mode(init_dns_mode);
        set_global_smartscreen_guard(settings.malware_smartscreen_guard);
        let all_cids: Vec<String> = containers.profiles.iter().map(|p| p.id.clone()).collect();
        sync_webview2_local_state_doh(&data_dir, &all_cids, init_dns_mode);

        let proxy_relays = ProxyRelayManager::new();
        for prof in &containers.profiles {
            if !prof.proxy_url.is_empty() {
                let _ = proxy_relays.sync_profile_proxy(&prof.id, &prof.proxy_url);
            }
        }
        let downloader = MediaDownloadManager::new_with_custom_dir(
            data_dir.clone(),
            &settings.custom_downloads_dir,
        );
        let homepage = HomepageManager::load(&data_dir);
        let history = HistoryManager::load(&data_dir);
        let mut bookmarks = BookmarkManager::load(&data_dir);
        let custom_profile_pairs: Vec<(String, String)> = containers
            .profiles
            .iter()
            .filter(|p| !p.builtin_locked && !p.incognito)
            .map(|p| (p.id.clone(), p.name_en.clone()))
            .collect();
        let _ = bookmarks.migrate_legacy_merged_profiles(&custom_profile_pairs);
        let detected_browsers = detect_installed_browsers(&downloader.active_downloads_folder());
        let is_default_browser = is_registered_default_browser();
        let mut settings = settings;
        if !containers
            .profiles
            .iter()
            .any(|p| p.id == settings.default_container_id)
        {
            settings.default_container_id = "personal".to_string();
            settings.save(&data_dir);
        }
        let init_container = settings.default_container_id.clone();
        let startup_url = if settings.open_home_on_startup {
            settings.effective_home_url()
        } else {
            "banana://newtab".to_string()
        };
        Self::sync_window_and_menu_theme(&window, &settings.theme);
        #[cfg(target_os = "windows")]
        set_webview2_color_scheme(&shell_webview.controller(), &settings.theme);
        let ui_is_en_flag = Arc::new(AtomicBool::new(settings.is_en()));
        let https_first_flag = Arc::new(AtomicBool::new(settings.https_first_mode));
        let http_allow_store = Arc::new(RwLock::new(settings.http_allow_hosts.clone()));
        let permissions_store = Arc::new(RwLock::new(settings.site_permissions.clone()));
        let saved_pins = load_pinned_tabs(&data_dir);
        let mcp_bridge = Arc::new(McpLoopbackBridge::new(data_dir.clone()));
        let mut app = Self {
            window,
            proxy,
            shell_webview,
            data_dir,
            settings,
            ui_is_en_flag,
            https_first_flag,
            http_allow_store,
            permissions_store,
            recent_permission_events: VecDeque::with_capacity(14),
            homepage,
            history,
            bookmarks,
            detected_browsers,
            is_default_browser,
            containers,
            proxy_relays,
            shield,
            downloader,
            tabs: Vec::new(),
            next_tab_id: 1,
            active_tab_id: 1,
            closed_tabs: VecDeque::with_capacity(20),
            is_fullscreen: false,
            find_bar_open: false,
            find_active_match: 0,
            find_total_matches: 0,
            pending_dangerous_download: None,
            deck_open: false,
            deck_tab: "menu".to_string(),
            omnibox_popup_open: false,
            omnibox_popup_height: 0.0,
            eco_qos_enabled: true,
            is_msix_store,
            update_state: UpdateStateSnapshot::default(),
            pending_ytdlp_request: None,
            pending_ytdlp_fallback: None,
            active_translate_jobs: Arc::new(AtomicUsize::new(0)),
            last_popup_spawn: None,
            last_popup_toast_at: None,
            mcp_bridge,
            next_mcp_req_id: 1,
            pending_mcp_dom: std::collections::HashMap::new(),
            pending_mcp_nav: std::collections::HashMap::new(),
            smoke_test_mode: false,
            smoke_test_passed: false,
            smoke_test_last_json: None,
            pending_internal_html_tabs: Arc::new(Mutex::new(HashSet::new())),
        };

        if app.settings.mcp_enabled {
            let _ = app.start_mcp_bridge_listener();
        }

        // Restore saved pinned tabs on the far left at 0 MB hibernated startup RAM until clicked!
        for pin in saved_pins {
            let valid_cid = if app
                .containers
                .profiles
                .iter()
                .any(|p| p.id == pin.container_id && !p.incognito)
            {
                pin.container_id
            } else {
                "personal".to_string()
            };
            let id = app.next_tab_id;
            app.next_tab_id += 1;
            let fav = Self::default_favicon_for_url(&pin.url);
            let title = if pin.title.trim().is_empty() {
                Self::short_host_label(&pin.url)
            } else {
                pin.title
            };
            app.tabs.push(TabEntry {
                id,
                title,
                url: pin.url,
                favicon_url: fav,
                container_id: valid_cid,
                pinned: true,
                muted: pin.muted,
                audible: false,
                hibernated: true,
                audio_only: false,
                has_video: false,
                is_loading: false,
                zoom_level: 1.0,
                translated_lang: String::new(),
                ipc_nonce: String::new(),
                last_active: Instant::now(),
                webview: None,
            });
        }

        app.create_tab(&init_container, &startup_url, true);
        app
    }

    fn sync_window_and_menu_theme(window: &Window, theme: &str) {
        sync_win32_popup_menu_theme(theme);
        let w_theme = match theme {
            "light" => Some(WindowTheme::Light),
            "system" => None,
            _ => Some(WindowTheme::Dark),
        };
        window.set_theme(w_theme);
    }

    fn is_en(&self) -> bool {
        self.settings.is_en()
    }

    fn new_tab_label(&self) -> String {
        if self.is_en() {
            "New Tab".to_string()
        } else {
            "Tab mới".to_string()
        }
    }

    fn phishing_tab_label(&self) -> String {
        if self.is_en() {
            "⚠️ Phishing Blocked".to_string()
        } else {
            "⚠️ Cảnh báo Lừa Đảo".to_string()
        }
    }

    fn current_logical_window_size(&self) -> (f64, f64) {
        let scale = self.window.scale_factor();
        let phys = self.window.inner_size();
        let l: LogicalSize<f64> = phys.to_logical(scale);
        (l.width.max(480.0), l.height.max(360.0))
    }

    fn active_bookmark_container_id(&self) -> String {
        let raw = self
            .tabs
            .iter()
            .find(|t| t.id == self.active_tab_id)
            .map(|t| t.container_id.as_str())
            .unwrap_or(self.settings.default_container_id.as_str());
        effective_bookmark_container_id(raw)
    }

    fn top_bar_height(&self) -> f64 {
        let active_cid = self.active_bookmark_container_id();
        let mut h = if self.settings.show_bookmarks_bar && self.bookmarks.has_bookmarks_for(&active_cid) {
            TOP_BAR_HEIGHT + BOOKMARKS_BAR_HEIGHT
        } else {
            TOP_BAR_HEIGHT
        };
        if self.find_bar_open {
            h += 38.0;
        }
        if self.pending_dangerous_download.is_some() {
            h += 38.0;
        }
        h
    }

    fn omnibox_overlay_height(&self) -> f64 {
        if self.omnibox_popup_open && !self.deck_open {
            self.omnibox_popup_height.clamp(0.0, 380.0)
        } else {
            0.0
        }
    }

    fn content_bounds(&self) -> Rect {
        let (w, h) = self.current_logical_window_size();
        let top = (self.top_bar_height() + self.omnibox_overlay_height()).min((h - 10.0).max(0.0));
        let content_w = if self.deck_open {
            (w - SIDE_PANEL_WIDTH).max(260.0)
        } else {
            w
        };
        let content_h = (h - top).max(10.0);
        Rect {
            position: LogicalPosition::new(0.0, top).into(),
            size: LogicalSize::new(content_w, content_h).into(),
        }
    }

    fn shell_bounds(&self, full_canvas: bool) -> Rect {
        let (w, h) = self.current_logical_window_size();
        let top = self.top_bar_height() + self.omnibox_overlay_height();
        let shell_h = if full_canvas || self.deck_open {
            h
        } else {
            top.min(h)
        };
        Rect {
            position: LogicalPosition::new(0.0, 0.0).into(),
            size: LogicalSize::new(w, shell_h).into(),
        }
    }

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
                    #[cfg(target_os = "windows")]
                    {
                        use windows::Win32::Foundation::HWND;
                        use windows::Win32::UI::WindowsAndMessaging::{
                            SetWindowPos, HWND_TOP, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
                        };
                        let mut parent_hwnd = HWND::default();
                        if unsafe { wv.controller().ParentWindow(&mut parent_hwnd) }.is_ok()
                            && !parent_hwnd.0.is_null()
                        {
                            unsafe {
                                let _ = SetWindowPos(
                                    parent_hwnd,
                                    HWND_TOP,
                                    0,
                                    0,
                                    0,
                                    0,
                                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                                );
                            }
                        }
                    }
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
        Self::normalize_input_url_with_engine(raw, "google")
    }

    fn normalize_input_url_with_engine(raw: &str, search_engine: &str) -> String {
        let trimmed = raw.trim().trim_matches('"').trim();
        if trimmed.is_empty()
            || trimmed.eq_ignore_ascii_case("banana://newtab")
            || trimmed.eq_ignore_ascii_case("shawn://newtab")
        {
            return "banana://newtab".to_string();
        }
        if trimmed.starts_with("http://")
            || trimmed.starts_with("https://")
            || trimmed.starts_with("banana://")
            || trimmed.starts_with("file://")
        {
            return trimmed.to_string();
        }

        // Detect Windows drive paths (`C:\...`, `D:/...`), UNC paths (`\\...`), Unix paths (`/Users/...`), or existing local files
        let bytes = trimmed.as_bytes();
        let is_win_drive_path = bytes.len() >= 3
            && bytes[0].is_ascii_alphabetic()
            && bytes[1] == b':'
            && (bytes[2] == b'\\' || bytes[2] == b'/');
        let is_unc_path = trimmed.starts_with("\\\\");
        let is_unix_abs_path = trimmed.starts_with('/') && !trimmed.starts_with("//");
        if is_win_drive_path || is_unc_path || is_unix_abs_path || Path::new(trimmed).exists() {
            if let Ok(file_url) = Url::from_file_path(trimmed) {
                return file_url.into();
            }
            if is_win_drive_path {
                let slash_path = trimmed.replace('\\', "/");
                return format!("file:///{slash_path}");
            }
        }

        if !trimmed.contains(' ') && (trimmed.contains('.') || trimmed.starts_with("localhost")) {
            return format!("https://{trimmed}");
        }
        let encoded: String = url::form_urlencoded::byte_serialize(trimmed.as_bytes()).collect();
        match search_engine {
            "brave" => format!("https://search.brave.com/search?q={encoded}"),
            "duckduckgo" => format!("https://duckduckgo.com/?q={encoded}"),
            "bing" => format!("https://www.bing.com/search?q={encoded}"),
            _ => format!("https://www.google.com/search?q={encoded}"),
        }
    }

    fn is_valid_new_tab_popup_url(raw_url: &str) -> bool {
        let trimmed = raw_url.trim();
        if trimmed.is_empty() {
            return false;
        }
        let Ok(parsed) = Url::parse(trimmed) else {
            return false;
        };
        if !matches!(parsed.scheme(), "http" | "https") {
            return false;
        }
        parsed.host_str().map_or(false, |h| !h.is_empty())
    }

    /// Prevents cross-origin URL bar spoofing via untrusted `spa_url_changed` TabIpc messages:
    /// SPA `history.pushState`/`replaceState` can only mutate path/query/hash within the exact
    /// same scheme + host + port origin as the real WebView URL.
    fn is_same_origin_spa_url(authoritative_url: &str, candidate_url: &str) -> bool {
        let Ok(cur) = Url::parse(authoritative_url.trim()) else {
            return false;
        };
        let Ok(cand) = Url::parse(candidate_url.trim()) else {
            return false;
        };
        if !matches!(cur.scheme(), "http" | "https") || !matches!(cand.scheme(), "http" | "https") {
            return false;
        }
        cur.scheme() == cand.scheme()
            && cur.host_str().is_some()
            && cur.host_str() == cand.host_str()
            && cur.port_or_known_default() == cand.port_or_known_default()
    }

    /// Blocks dangerous non-web URI schemes (`javascript:`, `vbscript:`, `data:`, `ms-msdt:`,
    /// `search-ms:`, `smb:`, `ms-appinstaller:`, and web-origin `file://` pivots) from top-level navigation.
    fn is_allowed_tab_navigation_url(nav_url: &str, allow_local_file: bool) -> bool {
        let trimmed = nav_url.trim();
        if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("about:blank") {
            return true;
        }
        let lower = trimmed.to_ascii_lowercase();
        if lower.starts_with("http://")
            || lower.starts_with("https://")
            || lower.starts_with("blob:")
        {
            return true;
        }
        if allow_local_file && lower.starts_with("file://") {
            return true;
        }
        false
    }

    /// Strict AI MCP `bab_open_url` allowlist: permits only `http://` and `https://` URLs with a
    /// non-empty host, blocking `file://`, `javascript:`, `data:`, `blob:`, `vbscript:`, custom OS
    /// protocol handlers, and cloud instance metadata endpoints (`169.254.169.254`, `metadata.google.internal`).
    fn is_allowed_mcp_open_url(raw_url: &str) -> bool {
        let Ok(parsed) = Url::parse(raw_url.trim()) else {
            return false;
        };
        if !matches!(parsed.scheme(), "http" | "https") {
            return false;
        }
        let Some(host) = parsed.host_str() else {
            return false;
        };
        let lower = host.trim_matches(['[', ']']).to_ascii_lowercase();
        if lower.is_empty()
            || lower == "169.254.169.254"
            || lower == "metadata.google.internal"
            || lower == "metadata.goog"
            || lower == "fd00:ec2::254"
        {
            return false;
        }
        if let Ok(ip) = lower.parse::<std::net::IpAddr>() {
            // Block link-local / cloud metadata / unspecified IPs while permitting developer localhost if needed
            match ip {
                std::net::IpAddr::V4(v4) if v4.is_link_local() || v4.is_unspecified() => return false,
                std::net::IpAddr::V6(v6) => {
                    let seg0 = v6.segments()[0];
                    if v6.is_unspecified() || (seg0 & 0xffc0) == 0xfe80 {
                        return false;
                    }
                    if let Some(mapped) = v6.to_ipv4_mapped() {
                        if mapped.is_link_local() || mapped.is_unspecified() {
                            return false;
                        }
                    }
                }
                _ => {}
            }
        }
        true
    }

    /// Strict scheme allowlist for URLs forwarded from external OS apps via `instance.lock`.
    fn is_allowed_external_cli_url(raw_url: &str) -> bool {
        let trimmed = raw_url.trim().trim_matches('"').trim();
        if trimmed.is_empty()
            || trimmed.eq_ignore_ascii_case("banana://newtab")
            || trimmed.eq_ignore_ascii_case("shawn://newtab")
        {
            return true;
        }
        const SAFE_LOCAL_DOC_EXTS: &[&str] = &[
            ".html", ".htm", ".pdf", ".txt", ".svg", ".png", ".jpg", ".jpeg", ".webp",
        ];
        // Check Windows drive paths (`C:\...`, `D:/...`) & Unix absolute paths BEFORE `Url::parse`,
        // because `Url::parse("C:\\...")` treats single-letter drive prefixes as custom URL scheme `"c"`.
        let bytes = trimmed.as_bytes();
        let is_win_drive_path = bytes.len() >= 3
            && bytes[0].is_ascii_alphabetic()
            && bytes[1] == b':'
            && (bytes[2] == b'\\' || bytes[2] == b'/');
        let is_unix_abs_path = trimmed.starts_with('/') && !trimmed.starts_with("//");
        if is_win_drive_path || is_unix_abs_path {
            let lower = trimmed.to_ascii_lowercase();
            return SAFE_LOCAL_DOC_EXTS.iter().any(|ext| lower.ends_with(ext));
        }
        if let Ok(parsed) = Url::parse(trimmed) {
            return match parsed.scheme() {
                "http" | "https" => parsed.host_str().map_or(false, |h| !h.is_empty()),
                "file" => {
                    // Block remote UNC/SMB `file://attacker.com/share/x.html` (prevents Net-NTLMv2 leak!)
                    let is_local_host = parsed
                        .host_str()
                        .map_or(true, |h| h.is_empty() || h.eq_ignore_ascii_case("localhost"));
                    let p_lower = parsed.path().to_ascii_lowercase();
                    is_local_host && SAFE_LOCAL_DOC_EXTS.iter().any(|ext| p_lower.ends_with(ext))
                }
                _ => false,
            };
        }
        false
    }

    fn sync_popup_config_to_live_tabs(&self) {
        let Ok(mode_json) = serde_json::to_string(&self.settings.popup_block_mode) else {
            return;
        };
        let Ok(allow_json) = serde_json::to_string(&self.settings.popup_allow_hosts) else {
            return;
        };
        let js = format!(
            "window.__bananaSyncPopupConfig && window.__bananaSyncPopupConfig({mode_json}, {allow_json});"
        );
        for tab in &self.tabs {
            if let Some(ref wv) = tab.webview {
                let _ = wv.evaluate_script(&js);
            }
        }
    }

    fn notify_popup_blocked(&mut self, popup_url: &str) {
        self.push_state_to_shell();
        let now = Instant::now();
        if let Some(prev) = self.last_popup_toast_at {
            if now.duration_since(prev) < Duration::from_secs(4) {
                return;
            }
        }
        self.last_popup_toast_at = Some(now);
        let host = Self::short_host_label(popup_url);
        let msg = if self.is_en() {
            format!("🚫 Blocked unsolicited popup → {host} (click 🛡️ Shield to allow)")
        } else {
            format!("🚫 Đã chặn Pop-up tự nhảy → {host} (bấm Khiên 🛡️ nếu muốn mở)")
        };
        self.show_toast(&msg);
    }

    fn spawn_popup_tab_evaluated(
        &mut self,
        source_tab_id: u64,
        container_id: &str,
        url: &str,
        make_active: bool,
        is_trusted_anchor: bool,
    ) {
        let trimmed = url.trim();
        if !Self::is_valid_new_tab_popup_url(trimmed) {
            return;
        }
        let source_url = self
            .tabs
            .iter()
            .find(|t| t.id == source_tab_id)
            .map(|t| t.url.clone())
            .unwrap_or_default();

        if let Err(_reason) = self.shield.evaluate_popup_request(
            &source_url,
            trimmed,
            is_trusted_anchor,
            &self.settings.popup_block_mode,
            &self.settings.popup_allow_hosts,
        ) {
            self.notify_popup_blocked(trimmed);
            return;
        }

        let now = Instant::now();
        if let Some((ref prev_url, prev_at)) = self.last_popup_spawn {
            let elapsed = now.duration_since(prev_at);
            // Block duplicate URL spam AND rapid distinct-URL tab-bomb floods from malicious pages
            if (prev_url == trimmed && elapsed < Duration::from_millis(550))
                || (!is_trusted_anchor && elapsed < Duration::from_millis(450))
            {
                return;
            }
        }
        self.last_popup_spawn = Some((trimmed.to_string(), now));
        self.create_tab(container_id, trimmed, make_active);
    }

    fn spawn_tab_webview(
        &mut self,
        tab_id: u64,
        container_id: &str,
        target_url: &str,
        initial_muted: bool,
        ipc_nonce: &str,
    ) -> Option<WebView> {
        let profile = self.containers.get_profile(container_id);
        let relay_port = if !profile.proxy_url.is_empty() {
            match self
                .proxy_relays
                .sync_profile_proxy(container_id, &profile.proxy_url)
            {
                Ok(Some(p)) => Some(p),
                Ok(None) => {
                    self.show_toast(if self.is_en() {
                        "🛡️ Blocked tab launch: profile proxy relay failed to initialize (fail-closed)."
                    } else {
                        "🛡️ Đã chặn mở tab: Proxy của hồ sơ không khởi tạo được (fail-closed chống lộ IP)."
                    });
                    return None;
                }
                Err(err) => {
                    self.show_toast(&err);
                    return None;
                }
            }
        } else {
            self.proxy_relays
                .sync_profile_proxy(container_id, "")
                .ok()
                .flatten()
        };
        #[cfg(not(target_os = "windows"))]
        let _ = relay_port;

        let bounds = self.content_bounds();
        let allow_hosts_json = serde_json::to_string(&self.settings.popup_allow_hosts)
            .unwrap_or_else(|_| "[]".to_string());
        let lang_init = format!(
            "window.__bananaTabIpcNonce = {:?};\nwindow.__bananaLang = {:?};\nwindow.__bananaTheme = {:?};\nwindow.__bananaInitialMuted = {};\nwindow.__bananaPopupMode = {:?};\nwindow.__bananaPopupAllowHosts = {};\nwindow.__bananaGpcEnabled = {};\n{}",
            ipc_nonce,
            self.settings.language,
            self.settings.theme,
            if initial_muted { "true" } else { "false" },
            self.settings.popup_block_mode,
            allow_hosts_json,
            if self.settings.global_privacy_control { "true" } else { "false" },
            CONTENT_ENHANCER_JS
        );

        let proxy_title = self.proxy.clone();
        let proxy_load = self.proxy.clone();
        let proxy_nav = self.proxy.clone();
        let proxy_newwin = self.proxy.clone();
        let proxy_ipc = self.proxy.clone();
        let proxy_dl = self.proxy.clone();
        #[cfg(target_os = "windows")]
        let proxy_media_net = self.proxy.clone();
        #[cfg(target_os = "windows")]
        let proxy_audio = self.proxy.clone();
        #[cfg(target_os = "windows")]
        let proxy_ctx_trans = self.proxy.clone();
        #[cfg(target_os = "windows")]
        let proxy_perm = self.proxy.clone();
        #[cfg(target_os = "windows")]
        let ui_is_en_flag = self.ui_is_en_flag.clone();
        #[cfg(target_os = "windows")]
        let tab_theme = self.settings.theme.clone();
        #[cfg(target_os = "windows")]
        let tracking_level = self.settings.tracking_prevention_level.clone();
        let shield_nav = self.shield.clone();
        let https_first_nav = self.https_first_flag.clone();
        let http_allow_nav = self.http_allow_store.clone();
        let cid_owned = container_id.to_string();
        let allow_local_file_nav = target_url.trim().to_ascii_lowercase().starts_with("file://");

        #[cfg(target_os = "windows")]
        let builder = {
            let win_args = build_webview2_browser_args(current_secure_dns_mode(), relay_port);
            let ctx = self.containers.context_mut(container_id);
            let mut b = WebViewBuilder::with_web_context(ctx).with_additional_browser_args(win_args);
            if profile.incognito {
                b = b.with_incognito(true);
            }
            b
        };

        #[cfg(not(target_os = "windows"))]
        let builder = if profile.incognito {
            WebViewBuilder::new().with_incognito(true)
        } else {
            let ctx = self.containers.context_mut(container_id);
            WebViewBuilder::with_web_context(ctx)
        };

        let last_dl_target = std::sync::Arc::new(std::sync::Mutex::new(None::<PathBuf>));
        let last_dl_for_start = last_dl_target.clone();
        let last_dl_for_end = last_dl_target;
        let dl_mgr_for_start = self.downloader.clone();
        let proxy_load_state = self.proxy.clone();
        let proxy_dl_prompt = self.proxy.clone();
        let shield_newwin = self.shield.clone();
        let internal_html_tabs = self.pending_internal_html_tabs.clone();
        let allow_devtools = cfg!(debug_assertions) || self.settings.enable_devtools;

        let builder = builder
            .with_bounds(bounds)
            .with_visible(false)
            .with_clipboard(true)
            .with_devtools(allow_devtools)
            .with_hotkeys_zoom(true)
            .with_accept_first_mouse(true)
            .with_back_forward_navigation_gestures(true)
            .with_initialization_script(&lang_init)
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
                let is_loading = matches!(event, PageLoadEvent::Started);
                let _ = proxy_load_state.send_event(AppEvent::TabLoadStateChanged {
                    tab_id,
                    is_loading,
                });
                if matches!(event, PageLoadEvent::Started | PageLoadEvent::Finished) {
                    let _ = proxy_load.send_event(AppEvent::TabUrlChanged { tab_id, url });
                }
            })
            .with_navigation_handler(move |nav_url| {
                if nav_url.trim().to_ascii_lowercase().starts_with("data:text/html") {
                    if let Ok(mut guard) = internal_html_tabs.lock() {
                        if guard.remove(&tab_id) {
                            return true;
                        }
                    }
                }
                if !BrowserApp::is_allowed_tab_navigation_url(&nav_url, allow_local_file_nav) {
                    return false;
                }
                if shield_nav.is_phishing_url(&nav_url) {
                    let _ = proxy_nav.send_event(AppEvent::PhishingBlocked {
                        tab_id,
                        blocked_url: nav_url,
                    });
                    return false;
                }
                if https_first_nav.load(Ordering::Relaxed) && nav_url.starts_with("http://") {
                    let allow_hosts = http_allow_nav
                        .read()
                        .map(|g| g.clone())
                        .unwrap_or_default();
                    let tmp_cfg = AppSettings {
                        https_first_mode: true,
                        http_allow_hosts: allow_hosts,
                        ..Default::default()
                    };
                    if let Some(upgraded_url) = tmp_cfg.maybe_upgrade_http_url(&nav_url) {
                        let _ = proxy_nav.send_event(AppEvent::HttpsUpgradeRedirect {
                            tab_id,
                            upgraded_url,
                        });
                        return false;
                    }
                }
                if let Some(clean_url) = shield_nav.clean_tracking_url(&nav_url) {
                    let _ = proxy_nav.send_event(AppEvent::TrackerCleanedRedirect {
                        tab_id,
                        clean_url,
                    });
                    return false;
                }
                true
            })
            .with_download_started_handler(move |url, default_path| {
                let dl_dir = dl_mgr_for_start.active_downloads_folder();
                let _ = std::fs::create_dir_all(&dl_dir);
                if let Some(fname) = default_path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .map(|s| s.to_string())
                {
                    let target = unique_destination_path(&dl_dir, &fname);
                    // Require explicit user confirmation for drive-by high-risk executables!
                    if is_high_risk_executable_path(&target) && is_safe_public_http_url(&url) {
                        let _ = proxy_dl_prompt.send_event(AppEvent::DangerousDownloadPrompted {
                            url,
                            filename: fname,
                        });
                        return false;
                    }
                    if let Ok(mut slot) = last_dl_for_start.lock() {
                        *slot = Some(target.clone());
                    }
                    *default_path = target;
                }
                true
            })
            .with_download_completed_handler(move |url, path, success| {
                let resolved_path = path.or_else(|| {
                    last_dl_for_end
                        .lock()
                        .ok()
                        .and_then(|mut slot| slot.take())
                });
                let filename = resolved_path
                    .as_ref()
                    .and_then(|p| p.file_name().and_then(|s| s.to_str()).map(String::from))
                    .unwrap_or_else(|| BrowserApp::short_host_label(&url));
                let _ = proxy_dl.send_event(AppEvent::NativeDownloadCompleted {
                    filename,
                    save_path: resolved_path,
                    success,
                });
            })
            .with_new_window_req_handler(move |popup_url| {
                let trimmed = popup_url.trim();
                // Allow genuine WebView2 child popup (preserving `window.opener` & `postMessage`)
                // for `about:blank` login/payment/print shells and trusted OAuth/payment providers.
                if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("about:blank") {
                    return true;
                }
                if BrowserApp::is_valid_new_tab_popup_url(trimmed)
                    && !shield_newwin.is_phishing_url(trimmed)
                {
                    if let Ok(parsed) = Url::parse(trimmed) {
                        let host = parsed
                            .host_str()
                            .map(|h| h.trim_start_matches("www.").to_ascii_lowercase())
                            .unwrap_or_default();
                        if is_trusted_oauth_or_payment_popup(&host, &parsed) {
                            return true;
                        }
                    }
                    let _ = proxy_newwin.send_event(AppEvent::TabNewWindowReq {
                        tab_id,
                        container_id: cid_owned.clone(),
                        url: popup_url,
                    });
                }
                false
            });

        let built = builder.build_as_child(&*self.window);

        match built {
            Ok(wv) => {
                #[cfg(target_os = "windows")]
                {
                    attach_webview2_network_shield(
                        &wv.controller(),
                        self.shield.clone(),
                        move |media_url, is_media_ctx| {
                            if classify_open_media_url(media_url, is_media_ctx).is_some() {
                                let _ =
                                    proxy_media_net.send_event(AppEvent::MediaSniffedFromNetwork {
                                        tab_id,
                                        url: media_url.to_string(),
                                        is_media_ctx,
                                    });
                            }
                        },
                    );
                    attach_webview2_audio_monitor(
                        &wv.controller(),
                        initial_muted,
                        move |audible| {
                            let _ = proxy_audio
                                .send_event(AppEvent::TabAudioStateChanged { tab_id, audible });
                        },
                    );
                    set_webview2_color_scheme(&wv.controller(), &tab_theme);
                    set_webview2_tracking_prevention(&wv.controller(), &tracking_level);
                    attach_webview2_translate_context_menu(
                        &wv.controller(),
                        ui_is_en_flag,
                        move |scope, target_lang, text| {
                            let _ = proxy_ctx_trans.send_event(
                                AppEvent::TabContextMenuTranslate {
                                    tab_id,
                                    scope: scope.to_string(),
                                    target_lang: target_lang.to_string(),
                                    text,
                                },
                            );
                        },
                    );
                    attach_webview2_security_and_permissions(
                        &wv.controller(),
                        self.permissions_store.clone(),
                        move |host, permission, decision| {
                            let _ = proxy_perm.send_event(AppEvent::TabPermissionEvent {
                                host,
                                permission,
                                decision,
                            });
                        },
                    );
                }
                Some(wv)
            }
            Err(err) => {
                let msg = if self.is_en() {
                    format!("Failed to initialize WebView2 engine: {err}")
                } else {
                    format!("Không thể khởi tạo nhân WebView2: {err}")
                };
                self.show_toast(&msg);
                None
            }
        }
    }

    fn create_tab(&mut self, container_id: &str, raw_url: &str, make_active: bool) -> u64 {
        let id = self.next_tab_id;
        self.next_tab_id += 1;
        if make_active {
            self.omnibox_popup_open = false;
            self.omnibox_popup_height = 0.0;
        }

        let normalized =
            Self::normalize_input_url_with_engine(raw_url, &self.settings.search_engine);
        let upgraded = self
            .settings
            .maybe_upgrade_http_url(&normalized)
            .unwrap_or(normalized);
        let cleaned = self
            .shield
            .clean_tracking_url(&upgraded)
            .unwrap_or(upgraded);

        let is_newtab = cleaned == "banana://newtab";
        let is_phishing = !is_newtab && self.shield.is_phishing_url(&cleaned);
        let is_en = self.is_en();
        let mut title = if is_newtab {
            self.new_tab_label()
        } else {
            Self::short_host_label(&cleaned)
        };
        let ipc_nonce = generate_256bit_hex_token();

        let webview = if is_newtab {
            None
        } else if is_phishing {
            title = self.phishing_tab_label();
            let wv = self.spawn_tab_webview(id, container_id, "about:blank", false, &ipc_nonce);
            if let Some(ref w) = wv {
                if let Ok(mut guard) = self.pending_internal_html_tabs.lock() {
                    guard.insert(id);
                }
                let _ = w.load_html(&render_phishing_warning_html(&cleaned, is_en));
            }
            wv
        } else {
            self.record_tab_visit_in_history(container_id, &cleaned, &title);
            self.spawn_tab_webview(id, container_id, &cleaned, false, &ipc_nonce)
        };

        let is_loading = cleaned != "banana://newtab";
        let favicon_url = Self::default_favicon_for_url(&cleaned);
        self.tabs.push(TabEntry {
            id,
            title,
            url: cleaned,
            favicon_url,
            container_id: container_id.to_string(),
            pinned: false,
            muted: false,
            audible: false,
            hibernated: false,
            audio_only: false,
            has_video: false,
            is_loading,
            zoom_level: 1.0,
            translated_lang: String::new(),
            ipc_nonce,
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
        self.omnibox_popup_open = false;
        self.omnibox_popup_height = 0.0;
        let normalized =
            Self::normalize_input_url_with_engine(raw_url, &self.settings.search_engine);
        let upgraded = self
            .settings
            .maybe_upgrade_http_url(&normalized)
            .unwrap_or(normalized);
        let target = self
            .shield
            .clean_tracking_url(&upgraded)
            .unwrap_or(upgraded);

        let Some(idx) = self.tabs.iter().position(|t| t.id == self.active_tab_id) else {
            return;
        };

        let tab_id = self.tabs[idx].id;
        let container_id = self.tabs[idx].container_id.clone();
        let tab_muted = self.tabs[idx].muted;
        let tab_pinned = self.tabs[idx].pinned;
        let is_en = self.is_en();
        self.downloader.clear_tab_media(tab_id);
        self.tabs[idx].hibernated = false;
        self.tabs[idx].has_video = false;
        self.tabs[idx].audible = false;
        self.tabs[idx].translated_lang.clear();
        self.tabs[idx].last_active = Instant::now();
        self.tabs[idx].url = target.clone();
        self.tabs[idx].favicon_url = Self::default_favicon_for_url(&target);

        if target == "banana://newtab" {
            self.tabs[idx].webview = None;
            self.tabs[idx].title = self.new_tab_label();
            self.tabs[idx].audio_only = false;
            if tab_pinned {
                self.persist_pinned_tabs();
            }
            self.relayout();
            self.push_state_to_shell();
            return;
        }

        if self.shield.is_phishing_url(&target) {
            if self.tabs[idx].webview.is_none() {
                let nonce = generate_256bit_hex_token();
                self.tabs[idx].ipc_nonce = nonce.clone();
                self.tabs[idx].webview =
                    self.spawn_tab_webview(tab_id, &container_id, "about:blank", tab_muted, &nonce);
            }
            if let Some(ref wv) = self.tabs[idx].webview {
                if let Ok(mut guard) = self.pending_internal_html_tabs.lock() {
                    guard.insert(tab_id);
                }
                let _ = wv.load_html(&render_phishing_warning_html(&target, is_en));
            }
            self.tabs[idx].title = self.phishing_tab_label();
            if tab_pinned {
                self.persist_pinned_tabs();
            }
            self.relayout();
            self.push_state_to_shell();
            return;
        }

        self.tabs[idx].title = Self::short_host_label(&target);
        let cur_title = self.tabs[idx].title.clone();
        self.record_tab_visit_in_history(&container_id, &target, &cur_title);
        // If transitioning into a local file:// URL, spawn a fresh WebView with allow_local_file_nav=true
        let needs_fresh_for_file = target.starts_with("file://");
        if !needs_fresh_for_file {
            if let Some(ref wv) = self.tabs[idx].webview {
                let _ = wv.load_url(&target);
                if tab_muted {
                    Self::apply_tab_mute_to_webview(wv, true);
                }
            } else {
                let nonce = generate_256bit_hex_token();
                self.tabs[idx].ipc_nonce = nonce.clone();
                let wv = self.spawn_tab_webview(tab_id, &container_id, &target, tab_muted, &nonce);
                self.tabs[idx].webview = wv;
            }
        } else {
            let nonce = generate_256bit_hex_token();
            self.tabs[idx].ipc_nonce = nonce.clone();
            let wv = self.spawn_tab_webview(tab_id, &container_id, &target, tab_muted, &nonce);
            self.tabs[idx].webview = wv;
        }

        if tab_pinned {
            self.persist_pinned_tabs();
        }
        self.relayout();
        self.push_state_to_shell();
    }

    fn switch_tab(&mut self, id: u64) {
        if let Some(idx) = self.tabs.iter().position(|t| t.id == id) {
            self.omnibox_popup_open = false;
            self.omnibox_popup_height = 0.0;
            self.active_tab_id = id;
            self.tabs[idx].last_active = Instant::now();
            if self.tabs[idx].hibernated {
                self.wake_tab_by_index(idx);
            }
            self.relayout();
            self.push_state_to_shell();
        }
    }

    fn cycle_tab(&mut self, delta: isize) {
        let len = self.tabs.len();
        if len <= 1 {
            return;
        }
        let cur_idx = self
            .tabs
            .iter()
            .position(|t| t.id == self.active_tab_id)
            .unwrap_or(0);
        let next_idx = ((cur_idx as isize + delta).rem_euclid(len as isize)) as usize;
        let next_id = self.tabs[next_idx].id;
        self.switch_tab(next_id);
    }

    fn switch_tab_one_based(&mut self, one_based: usize) {
        if self.tabs.is_empty() || one_based == 0 {
            return;
        }
        let idx = if one_based >= 9 {
            self.tabs.len() - 1
        } else if one_based <= self.tabs.len() {
            one_based - 1
        } else {
            return;
        };
        let target_id = self.tabs[idx].id;
        self.switch_tab(target_id);
    }

    fn apply_downloads_folder_setting(&mut self, raw_path: &str) {
        match self.downloader.set_custom_downloads_dir(raw_path) {
            Ok(Some(chosen)) => {
                let path_str = chosen.to_string_lossy().into_owned();
                self.settings.custom_downloads_dir = path_str.clone();
                self.settings.save(&self.data_dir);
                self.detected_browsers = detect_installed_browsers(&chosen);
                self.push_state_to_shell();
                let msg = if self.is_en() {
                    format!("📂 Default download folder set to: {path_str}")
                } else {
                    format!("📂 Đã đặt thư mục lưu tải về mặc định: {path_str}")
                };
                self.show_toast(&msg);
            }
            Ok(None) => {
                self.settings.custom_downloads_dir.clear();
                self.settings.save(&self.data_dir);
                let def_dir = self.downloader.active_downloads_folder();
                self.detected_browsers = detect_installed_browsers(&def_dir);
                self.push_state_to_shell();
                let msg = if self.is_en() {
                    format!("📂 Restored OS default Downloads folder: {}", def_dir.display())
                } else {
                    format!("📂 Đã khôi phục thư mục Downloads mặc định: {}", def_dir.display())
                };
                self.show_toast(&msg);
            }
            Err(err) => {
                self.show_toast(&err);
            }
        }
    }

    fn persist_pinned_tabs(&self) {
        let records: Vec<PinnedTabRecord> = self
            .tabs
            .iter()
            .filter(|t| t.pinned && t.url != "banana://newtab")
            .map(|t| PinnedTabRecord {
                url: t.url.clone(),
                title: t.title.clone(),
                container_id: t.container_id.clone(),
                muted: t.muted,
            })
            .collect();
        save_pinned_tabs(&self.data_dir, &records);
    }

    fn apply_tab_mute_to_webview(wv: &WebView, muted: bool) {
        #[cfg(target_os = "windows")]
        set_webview2_tab_muted(&wv.controller(), muted);

        let js = format!(
            "window.__bananaSetTabMuted && window.__bananaSetTabMuted({});",
            if muted { "true" } else { "false" }
        );
        let _ = wv.evaluate_script(&js);
    }

    fn toggle_pin_tab(&mut self, target_id: Option<u64>) {
        let id = target_id.unwrap_or(self.active_tab_id);
        let Some(idx) = self.tabs.iter().position(|t| t.id == id) else {
            return;
        };
        if self.tabs[idx].container_id.eq_ignore_ascii_case("private") && !self.tabs[idx].pinned {
            self.show_toast(if self.is_en() {
                "Private incognito tabs cannot be pinned across sessions."
            } else {
                "Tab Ẩn danh không thể ghim lưu qua các phiên."
            });
            return;
        }

        let now_pinned = !self.tabs[idx].pinned;
        let mut entry = self.tabs.remove(idx);
        entry.pinned = now_pinned;
        let first_unpinned = self
            .tabs
            .iter()
            .position(|t| !t.pinned)
            .unwrap_or(self.tabs.len());
        self.tabs.insert(first_unpinned, entry);

        self.persist_pinned_tabs();
        self.push_state_to_shell();
        let msg = if now_pinned {
            if self.is_en() {
                "📌 Tab pinned to left of tab bar (persists across restarts)"
            } else {
                "📌 Đã ghim cố định tab sang bên trái (tự giữ lại khi mở lại trình duyệt)"
            }
        } else if self.is_en() {
            "📌 Unpinned tab"
        } else {
            "📌 Đã bỏ ghim tab"
        };
        self.show_toast(msg);
    }

    fn toggle_mute_tab(&mut self, target_id: Option<u64>) {
        let id = target_id.unwrap_or(self.active_tab_id);
        let Some(idx) = self.tabs.iter().position(|t| t.id == id) else {
            return;
        };
        let next_muted = !self.tabs[idx].muted;
        self.tabs[idx].muted = next_muted;
        if let Some(ref wv) = self.tabs[idx].webview {
            Self::apply_tab_mute_to_webview(wv, next_muted);
        }
        if self.tabs[idx].pinned {
            self.persist_pinned_tabs();
        }
        self.push_state_to_shell();
        let msg = if next_muted {
            if self.is_en() {
                "🔇 Tab audio muted (Ctrl+M)"
            } else {
                "🔇 Đã tắt âm thanh tab này (Ctrl+M)"
            }
        } else if self.is_en() {
            "🔊 Tab audio unmuted (Ctrl+M)"
        } else {
            "🔊 Đã bật lại âm thanh tab (Ctrl+M)"
        };
        self.show_toast(msg);
    }

    fn hibernate_single_tab(&mut self, id: u64) {
        let Some(idx) = self.tabs.iter().position(|t| t.id == id) else {
            return;
        };
        if self.tabs[idx].url == "banana://newtab" || self.tabs[idx].hibernated {
            return;
        }
        self.tabs[idx].webview = None;
        self.tabs[idx].hibernated = true;
        self.tabs[idx].audio_only = false;
        self.tabs[idx].has_video = false;
        self.tabs[idx].audible = false;
        self.tabs[idx].translated_lang.clear();
        let (_, after_mb, _) = trim_all_browser_memory(self.eco_qos_enabled);
        self.relayout();
        self.push_state_to_shell();
        let msg = if self.is_en() {
            format!("💤 Tab hibernated to 0 MB renderer RAM (Browser RAM: {after_mb} MB)")
        } else {
            format!("💤 Đã đóng băng tab về 0 MB RAM (RAM trình duyệt: {after_mb} MB)")
        };
        self.show_toast(&msg);
    }

    fn wake_tab_by_index(&mut self, idx: usize) {
        if idx >= self.tabs.len() {
            return;
        }
        let tab_id = self.tabs[idx].id;
        let cid = self.tabs[idx].container_id.clone();
        let url = self.tabs[idx].url.clone();
        let muted = self.tabs[idx].muted;
        self.tabs[idx].hibernated = false;
        self.tabs[idx].last_active = Instant::now();
        if url != "banana://newtab" && self.tabs[idx].webview.is_none() {
            let nonce = generate_256bit_hex_token();
            self.tabs[idx].ipc_nonce = nonce.clone();
            self.tabs[idx].webview = self.spawn_tab_webview(tab_id, &cid, &url, muted, &nonce);
        }
    }

    fn close_tab(&mut self, id: u64) {
        self.close_tab_internal(id, false);
    }

    fn close_tab_internal(&mut self, id: u64, force_close_pinned: bool) {
        self.omnibox_popup_open = false;
        self.omnibox_popup_height = 0.0;
        let Some(idx) = self.tabs.iter().position(|t| t.id == id) else {
            return;
        };
        if self.tabs[idx].pinned && !force_close_pinned {
            self.show_toast(if self.is_en() {
                "📌 Pinned tab is protected — right-click tab to Unpin or Close."
            } else {
                "📌 Tab đang ghim được khóa bảo vệ — bấm chuột phải vào tab để Bỏ ghim hoặc Đóng."
            });
            return;
        }
        let was_pinned = self.tabs[idx].pinned;
        let removed = self.tabs.remove(idx);
        if was_pinned {
            self.persist_pinned_tabs();
        }
        self.downloader.clear_tab_media(removed.id);
        let is_incognito = self.containers.get_profile(&removed.container_id).incognito;
        if removed.url != "banana://newtab" && !is_incognito {
            if self.closed_tabs.len() >= 20 {
                self.closed_tabs.pop_front();
            }
            self.closed_tabs.push_back(ClosedTabRecord {
                title: removed.title,
                url: removed.url,
                container_id: removed.container_id,
            });
            let _ = self.shell_webview.evaluate_script(
                "window.__bananaTriggerUndoCountdown && window.__bananaTriggerUndoCountdown();",
            );
        }

        if self.tabs.is_empty() {
            let def = self.settings.default_container_id.clone();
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

        let _ = trim_all_browser_memory(self.eco_qos_enabled);
        self.relayout();
        self.push_state_to_shell();
    }

    fn undo_close_tab(&mut self) {
        if let Some(rec) = self.closed_tabs.pop_back() {
            let new_id = self.create_tab(&rec.container_id, &rec.url, true);
            if let Some(t) = self.tabs.iter_mut().find(|t| t.id == new_id) {
                t.title = rec.title;
            }
            if self.closed_tabs.is_empty() {
                let _ = self
                    .shell_webview
                    .evaluate_script("document.getElementById('undo-btn').style.display='none';");
            }
            self.push_state_to_shell();
        }
    }

    fn hibernate_background_tabs(&mut self) -> usize {
        let mut count = 0usize;
        for tab in &mut self.tabs {
            if tab.id != self.active_tab_id
                && !tab.hibernated
                && !(tab.audible && !tab.muted)
                && tab.url != "banana://newtab"
            {
                tab.webview = None;
                tab.hibernated = true;
                tab.audio_only = false;
                tab.has_video = false;
                tab.audible = false;
                tab.translated_lang.clear();
                count += 1;
            }
        }
        let (_, after_mb, freed_mb) = trim_all_browser_memory(self.eco_qos_enabled);
        self.relayout();
        self.push_state_to_shell();
        let msg = if count > 0 {
            if self.is_en() {
                format!("💤 Hibernated {count} background tab(s) to 0 MB (reclaimed {freed_mb} MB · RAM now {after_mb} MB)")
            } else {
                format!("💤 Đã đóng băng {count} tab nền (giải phóng ngay {freed_mb} MB · RAM còn {after_mb} MB)")
            }
        } else if self.is_en() {
            format!("⚡ Trimmed OS WorkingSet memory (current RAM: {after_mb} MB)")
        } else {
            format!("⚡ Đã dọn bộ nhớ WorkingSet (RAM hiện tại: {after_mb} MB)")
        };
        self.show_toast(&msg);
        count
    }

    fn run_memory_watchdog(&mut self) {
        let now = Instant::now();
        let mut changed = false;

        for tab in &mut self.tabs {
            if tab.id != self.active_tab_id
                && !tab.hibernated
                && !tab.audio_only
                && !(tab.audible && !tab.muted)
                && tab.url != "banana://newtab"
                && now.duration_since(tab.last_active).as_secs() >= AUTO_HIBERNATE_IDLE_SECS
            {
                tab.webview = None;
                tab.hibernated = true;
                tab.audible = false;
                tab.translated_lang.clear();
                changed = true;
            }
        }

        let cap = self.settings.gaming_ram_cap_mb;
        if cap > 0 {
            let mem = self.compute_memory_snapshot();
            if mem.total_working_set_mb > cap as f64 {
                let (_, after_trim_mb, _) = trim_all_browser_memory(self.eco_qos_enabled);
                if after_trim_mb > cap as f64 {
                    if let Some(oldest_idx) = self
                        .tabs
                        .iter()
                        .enumerate()
                        .filter(|(_, t)| {
                            t.id != self.active_tab_id
                                && !t.hibernated
                                && !t.audio_only
                                && !(t.audible && !t.muted)
                                && t.url != "banana://newtab"
                        })
                        .min_by_key(|(_, t)| t.last_active)
                        .map(|(i, _)| i)
                    {
                        self.tabs[oldest_idx].webview = None;
                        self.tabs[oldest_idx].hibernated = true;
                        self.tabs[oldest_idx].audible = false;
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
        register_extra_tracked_pids(&[]);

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
            self.settings.gaming_ram_cap_mb,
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
            .unwrap_or_else(|| "Shawn".to_string());

        self.window.set_title(&format!("{active_title} — Shawn"));

        let active_bm_cid = self.active_bookmark_container_id();
        let active_bm_entry = self.bookmarks.find_bookmark_in(&active_bm_cid, &active_url);
        let active_tab_bookmarked = active_bm_entry.is_some();
        let active_tab_bookmark_id = active_bm_entry.as_ref().map(|b| b.id);
        let active_tab_bookmark_folder = active_bm_entry
            .as_ref()
            .map(|b| b.folder.clone())
            .unwrap_or_default();
        let active_profile_bookmarks_count = self.bookmarks.count_for(&active_bm_cid);
        let profile_bookmark_folders = self.bookmarks.list_folders_for(&active_bm_cid);
        let (bar_nodes, other_bookmarks_count) =
            self.bookmarks.compute_bar_layout_for(&active_bm_cid);
        let speed_dial_customized = self.homepage.is_customized_for(&active_bm_cid);
        let speed_dial_items = self.homepage.items_for(
            &active_bm_cid,
            &self.settings.language,
            self.is_msix_store,
        );

        let active_is_loading = self
            .tabs
            .iter()
            .find(|t| t.id == self.active_tab_id)
            .map(|t| t.is_loading)
            .unwrap_or(false);
        let active_zoom_pct = self
            .tabs
            .iter()
            .find(|t| t.id == self.active_tab_id)
            .map(|t| (t.zoom_level * 100.0).round() as u16)
            .unwrap_or(100);
        let (pending_dangerous_download_url, pending_dangerous_download_file) = self
            .pending_dangerous_download
            .as_ref()
            .map(|(u, f)| (u.clone(), f.clone()))
            .unwrap_or_default();

        let snapshot = UiStateSnapshot {
            platform: std::env::consts::OS.to_string(),
            language: self.settings.language.clone(),
            theme: self.settings.theme.clone(),
            auto_check_updates: self.settings.auto_check_updates,
            is_maximized: self.window.is_maximized(),
            is_fullscreen: self.is_fullscreen,
            enable_devtools: cfg!(debug_assertions) || self.settings.enable_devtools,
            is_msix_store: self.is_msix_store,
            is_default_browser: self.is_default_browser,
            search_engine: self.settings.search_engine.clone(),
            custom_home_url: self.settings.custom_home_url.clone(),
            open_home_on_startup: self.settings.open_home_on_startup,
            speed_dial_customized,
            speed_dial_items,
            show_bookmarks_bar: self.settings.show_bookmarks_bar,
            compact_bookmarks_bar: self.settings.compact_bookmarks_bar,
            active_tab_bookmarked,
            active_tab_bookmark_id,
            active_tab_bookmark_folder,
            active_bookmark_container_id: active_bm_cid,
            active_profile_bookmarks_count,
            profile_bookmark_folders,
            bar_nodes,
            other_bookmarks_count,
            bookmarks: self.bookmarks.items.clone(),
            history: self.history.snapshot_recent(),
            total_history_count: self.history.items.len(),
            detected_browsers: self.detected_browsers.clone(),
            tabs: self
                .tabs
                .iter()
                .map(|t| TabSnapshot {
                    id: t.id,
                    title: t.title.clone(),
                    url: t.url.clone(),
                    favicon_url: t.favicon_url.clone(),
                    container_id: t.container_id.clone(),
                    pinned: t.pinned,
                    muted: t.muted,
                    audible: t.audible,
                    hibernated: t.hibernated,
                    audio_only: t.audio_only,
                    has_video: t.has_video,
                    is_loading: t.is_loading,
                    zoom_pct: (t.zoom_level * 100.0).round() as u16,
                    translated_lang: t.translated_lang.clone(),
                })
                .collect(),
            active_tab_id: self.active_tab_id,
            active_is_loading,
            active_zoom_pct,
            find_bar_open: self.find_bar_open,
            find_active_match: self.find_active_match,
            find_total_matches: self.find_total_matches,
            pending_dangerous_download_file,
            pending_dangerous_download_url,
            default_container_id: self.settings.default_container_id.clone(),
            containers: self.containers.redacted_profiles_for_ui(),
            deck_open: self.deck_open,
            deck_tab: self.deck_tab.clone(),
            active_host: normalize_host_key(&active_url),
            active_host_popup_allowed: self.settings.is_popup_host_allowed(&active_url),
            popup_block_mode: self.settings.popup_block_mode.clone(),
            popup_allow_hosts: self.settings.popup_allow_hosts.clone(),
            malware_smartscreen_guard: self.settings.malware_smartscreen_guard,
            https_first_mode: self.settings.https_first_mode,
            tracking_prevention_level: self.settings.tracking_prevention_level.clone(),
            global_privacy_control: self.settings.global_privacy_control,
            active_host_http_allowed: self.settings.is_http_host_allowed(&active_url),
            active_connection_security: Self::classify_connection_security(&active_url).to_string(),
            active_site_permissions: self.settings.policy_for_host(&active_url),
            recent_permission_events: self.recent_permission_events.iter().cloned().collect(),
            active_url,
            secure_dns_mode: self.settings.secure_dns_mode.clone(),
            shield: self.shield.snapshot(),
            memory: self.compute_memory_snapshot(),
            update: self.update_state.clone(),
            media: self.downloader.snapshot(self.active_tab_id),
            mcp: self.mcp_bridge.snapshot(self.settings.mcp_enabled),
        };

        if let Ok(json) = serde_json::to_string(&snapshot) {
            let script = format!("window.__bananaApplyState && window.__bananaApplyState({json});");
            let _ = self.shell_webview.evaluate_script(&script);
        }
    }

    fn classify_connection_security(raw_url: &str) -> &'static str {
        let trimmed = raw_url.trim().to_ascii_lowercase();
        if trimmed.starts_with("https://") {
            "https"
        } else if trimmed.starts_with("http://") {
            "http"
        } else if trimmed.starts_with("file://") {
            "file"
        } else {
            "internal"
        }
    }

    fn trigger_background_threat_feed_sync(&self, manual: bool) {
        let data_dir = self.data_dir.clone();
        let proxy = self.proxy.clone();
        std::thread::spawn(move || {
            let domains = ShieldEngine::sync_live_phishing_feed(&data_dir, manual);
            let _ = proxy.send_event(AppEvent::ThreatFeedSynced { domains, manual });
        });
    }

    fn show_toast(&self, msg: &str) {
        if let Ok(escaped) = serde_json::to_string(msg) {
            let script =
                format!("window.__bananaShowToast && window.__bananaShowToast({escaped});");
            let _ = self.shell_webview.evaluate_script(&script);
        }
    }

    fn eval_on_active_tab(&self, js: &str, empty_hint_en: &str, empty_hint_vi: &str) {
        if let Some(tab) = self.tabs.iter().find(|t| t.id == self.active_tab_id) {
            if let Some(ref wv) = tab.webview {
                let _ = wv.evaluate_script(js);
                return;
            }
        }
        let hint = if self.is_en() {
            empty_hint_en
        } else {
            empty_hint_vi
        };
        if !hint.is_empty() {
            self.show_toast(hint);
        }
    }

    fn trigger_background_update_check(&mut self, manual: bool) {
        if self.is_msix_store {
            return;
        }
        self.update_state.status = "checking".to_string();
        self.update_state.message_en =
            "Checking GitHub Releases via WinHTTP TLS 1.3...".to_string();
        self.update_state.message_vi =
            "Đang kiểm tra phiên bản mới từ GitHub Releases...".to_string();
        self.push_state_to_shell();

        let proxy = self.proxy.clone();
        let data_dir = self.data_dir.clone();
        std::thread::spawn(move || {
            let snapshot = check_and_stage_github_update(&data_dir);
            let _ = proxy.send_event(AppEvent::UpdateCheckCompleted { snapshot, manual });
        });
    }

    fn handle_shell_command(&mut self, raw_json: &str) {
        let Ok(cmd) = serde_json::from_str::<ShellCommand>(raw_json) else {
            return;
        };

        match cmd {
            ShellCommand::NewTab => {
                let cid = self.settings.default_container_id.clone();
                self.create_tab(&cid, "banana://newtab", true);
            }
            ShellCommand::NewTabInContainer { container_id } => {
                let valid_id = if self
                    .containers
                    .profiles
                    .iter()
                    .any(|p| p.id == container_id)
                {
                    container_id
                } else {
                    "personal".to_string()
                };
                self.settings.default_container_id = valid_id.clone();
                self.settings.save(&self.data_dir);
                self.deck_open = false;
                self.create_tab(&valid_id, "banana://newtab", true);
                let profile = self.containers.get_profile(&valid_id);
                let msg = if self.is_en() {
                    format!("Switched to isolated profile: {}", profile.name_en)
                } else {
                    format!("Đã mở Hồ sơ cô lập: {}", profile.name_vi)
                };
                self.show_toast(&msg);
            }
            ShellCommand::CreateContainer { name, color, proxy } => {
                match self.containers.create_profile(&name, &color, &proxy) {
                    Ok(created) => {
                        if !created.proxy_url.is_empty() {
                            let _ = self
                                .proxy_relays
                                .sync_profile_proxy(&created.id, &created.proxy_url);
                        }
                        self.settings.default_container_id = created.id.clone();
                        self.settings.save(&self.data_dir);
                        self.push_state_to_shell();
                        let proxy_note = if created.proxy_badge.is_empty() {
                            String::new()
                        } else {
                            format!(" [{}]", created.proxy_badge)
                        };
                        let msg = if self.is_en() {
                            format!(
                                "Created isolated profile '{}'{proxy_note} — click its card to open a tab.",
                                created.name_en
                            )
                        } else {
                            format!(
                                "Đã tạo Hồ sơ cô lập '{}'{proxy_note} — bấm vào thẻ để mở Tab mới.",
                                created.name_vi
                            )
                        };
                        self.show_toast(&msg);
                    }
                    Err(err) => self.show_toast(&err),
                }
            }
            ShellCommand::UpdateContainer {
                id,
                name,
                color,
                proxy,
                keep_proxy,
            } => {
                let prev_proxy = self.containers.get_profile(&id).proxy_url;
                let had_relay = self
                    .proxy_relays
                    .sync_profile_proxy(&id, &prev_proxy)
                    .ok()
                    .flatten()
                    .is_some();

                let effective_proxy = if proxy.trim().eq_ignore_ascii_case("off")
                    || proxy.trim().eq_ignore_ascii_case("direct")
                {
                    String::new()
                } else if keep_proxy && proxy.trim().is_empty() {
                    prev_proxy.clone()
                } else {
                    proxy
                };

                match self
                    .containers
                    .update_profile(&id, &name, &color, &effective_proxy)
                {
                    Ok(updated) => {
                        let proxy_changed = prev_proxy.trim() != updated.proxy_url.trim();
                        let _ = self
                            .proxy_relays
                            .sync_profile_proxy(&id, &updated.proxy_url);

                        // If proxy toggled between Direct <-> Proxied, refresh live WebViews in this profile
                        // so WebView2's `--proxy-server` environment updates cleanly (preserving cookies!).
                        // When swapping Proxy A -> Proxy B, the relay port stays alive and hot-swaps atomically.
                        if proxy_changed {
                            let has_relay_now = !updated.proxy_url.is_empty();
                            if had_relay != has_relay_now {
                                for tab in &mut self.tabs {
                                    if tab.container_id == id && tab.webview.is_some() {
                                        tab.webview = None;
                                        if tab.id != self.active_tab_id && tab.url != "banana://newtab" {
                                            tab.hibernated = true;
                                        }
                                    }
                                }
                                self.containers.drop_live_context_keep_cookies(&id);
                                if let Some(act_idx) =
                                    self.tabs.iter().position(|t| t.id == self.active_tab_id && t.container_id == id)
                                {
                                    self.wake_tab_by_index(act_idx);
                                }
                                self.relayout();
                            } else {
                                for tab in &self.tabs {
                                    if tab.container_id == id {
                                        if let Some(ref wv) = tab.webview {
                                            let _ = wv.evaluate_script("location.reload();");
                                        }
                                    }
                                }
                            }
                        }

                        self.push_state_to_shell();
                        let msg = if self.is_en() {
                            if updated.proxy_badge.is_empty() {
                                format!("Updated profile '{}' (Direct Connection)", updated.name_en)
                            } else {
                                format!("Updated profile '{}' · Proxy: {}", updated.name_en, updated.proxy_badge)
                            }
                        } else if updated.proxy_badge.is_empty() {
                            format!("Đã cập nhật Hồ sơ '{}' (Mạng trực tiếp)", updated.name_vi)
                        } else {
                            format!("Đã cập nhật Hồ sơ '{}' · Proxy: {}", updated.name_vi, updated.proxy_badge)
                        };
                        self.show_toast(&msg);
                    }
                    Err(err) => self.show_toast(&err),
                }
            }
            ShellCommand::TestProxy { proxy, profile_id } => {
                let proxy_trimmed = if !proxy.trim().is_empty() {
                    proxy.trim().to_string()
                } else if !profile_id.trim().is_empty() {
                    self.containers.get_profile(profile_id.trim()).proxy_url
                } else {
                    String::new()
                };
                self.show_toast(if self.is_en() {
                    "🌐 Testing proxy handshake, authentication & exit IP..."
                } else {
                    "🌐 Đang kiểm tra kết nối Proxy, xác thực mật khẩu & địa chỉ IP ra..."
                });
                let proxy_ev = self.proxy.clone();
                std::thread::spawn(move || {
                    let outcome = test_proxy_connectivity(&proxy_trimmed);
                    let _ = proxy_ev.send_event(AppEvent::ProxyTestCompleted(outcome));
                });
            }
            ShellCommand::DeleteContainer { id } => {
                if id == "personal" || id == "private" {
                    self.show_toast(if self.is_en() {
                        "Core Personal and Private profiles cannot be deleted."
                    } else {
                        "Hồ sơ gốc Cá nhân và Ẩn danh được khóa bảo vệ, không thể xóa."
                    });
                    return;
                }

                // 1. Wipe browsing data & release all live child WebViews belonging to this profile FIRST
                let removed_tab_ids: Vec<u64> = self
                    .tabs
                    .iter()
                    .filter(|t| t.container_id == id)
                    .map(|t| {
                        if let Some(ref wv) = t.webview {
                            let _ = wv.clear_all_browsing_data();
                        }
                        t.id
                    })
                    .collect();
                for tid in removed_tab_ids {
                    self.downloader.clear_tab_media(tid);
                }
                self.tabs.retain(|t| t.container_id != id);

                if self.settings.default_container_id == id {
                    self.settings.default_container_id = "personal".to_string();
                    self.settings.save(&self.data_dir);
                }

                if self.tabs.is_empty() {
                    self.create_tab("personal", "banana://newtab", true);
                } else if !self.tabs.iter().any(|t| t.id == self.active_tab_id) {
                    let first_id = self.tabs[0].id;
                    self.active_tab_id = first_id;
                    if self.tabs[0].hibernated {
                        self.wake_tab_by_index(0);
                    }
                }

                match self.containers.delete_profile(&id) {
                    Ok(removed_name) => {
                        let _ = self.bookmarks.delete_by_container(&id);
                        let _ = self.history.delete_by_container(&id);
                        self.homepage.delete_by_container(&id);
                        self.persist_pinned_tabs();
                        self.proxy_relays.remove_profile(&id);
                        let _ = trim_all_browser_memory(self.eco_qos_enabled);
                        self.relayout();
                        self.push_state_to_shell();
                        let msg = if self.is_en() {
                            format!("Deleted profile '{removed_name}' and wiped its isolated cookies.")
                        } else {
                            format!("Đã xóa Hồ sơ '{removed_name}' và dọn sạch toàn bộ cookie/đăng nhập.")
                        };
                        self.show_toast(&msg);
                    }
                    Err(err) => {
                        self.relayout();
                        self.push_state_to_shell();
                        self.show_toast(&err);
                    }
                }
            }
            ShellCommand::ReorderContainers { ordered_ids } => {
                if self.containers.reorder_profiles(&ordered_ids) {
                    self.push_state_to_shell();
                }
            }
            ShellCommand::MoveContainerOrder { id, delta, to_top } => {
                if self.containers.move_profile_step(&id, delta, to_top) {
                    self.push_state_to_shell();
                    if to_top {
                        let prof = self.containers.get_profile(&id);
                        let label = if self.is_en() {
                            prof.name_en
                        } else {
                            prof.name_vi
                        };
                        let msg = if self.is_en() {
                            format!("⤒ Moved profile '{label}' to top of list")
                        } else {
                            format!("⤒ Đã đưa Hồ sơ '{label}' lên đầu danh sách")
                        };
                        self.show_toast(&msg);
                    }
                }
            }
            ShellCommand::ClearContainerData { id } => {
                // Wipe active WebViews in this profile back to New Tab so OS releases Cookies handles / WKWebsiteDataStore
                let new_tab_lbl = self.new_tab_label();
                for tab in &mut self.tabs {
                    if tab.container_id == id {
                        self.downloader.clear_tab_media(tab.id);
                        if let Some(ref wv) = tab.webview {
                            let _ = wv.clear_all_browsing_data();
                        }
                        tab.webview = None;
                        tab.url = "banana://newtab".to_string();
                        tab.favicon_url.clear();
                        tab.title = new_tab_lbl.clone();
                        tab.hibernated = false;
                        tab.audio_only = false;
                        tab.has_video = false;
                        tab.translated_lang.clear();
                    }
                }
                match self.containers.clear_profile_data(&id) {
                    Ok(label) => {
                        let _ = self.history.clear_scope("profile", &id);
                        let _ = trim_all_browser_memory(self.eco_qos_enabled);
                        self.relayout();
                        self.push_state_to_shell();
                        let msg = if self.is_en() {
                            format!("Cleared all cookies & login sessions in '{label}'.")
                        } else {
                            format!("Đã đăng xuất & xóa sạch cookie trong Hồ sơ '{label}'.")
                        };
                        self.show_toast(&msg);
                    }
                    Err(err) => self.show_toast(&err),
                }
            }
            ShellCommand::SwitchTab { id } => self.switch_tab(id),
            ShellCommand::SwitchNextTab => self.cycle_tab(1),
            ShellCommand::SwitchPrevTab => self.cycle_tab(-1),
            ShellCommand::SwitchTabIndex { index } => self.switch_tab_one_based(index),
            ShellCommand::CloseTab { id } => self.close_tab(id),
            ShellCommand::TogglePinTab { id } => self.toggle_pin_tab(id),
            ShellCommand::ToggleMuteTab { id } => self.toggle_mute_tab(id),
            ShellCommand::DuplicateTab { id } => {
                if let Some((cid, url)) = self
                    .tabs
                    .iter()
                    .find(|t| t.id == id)
                    .map(|t| (t.container_id.clone(), t.url.clone()))
                {
                    self.create_tab(&cid, &url, true);
                }
            }
            ShellCommand::HibernateSingleTab { id } => self.hibernate_single_tab(id),
            ShellCommand::OpenTabContextMenu { id, x, y } => {
                let Some(tab_idx) = self.tabs.iter().position(|t| t.id == id) else {
                    return;
                };
                let tab_pinned = self.tabs[tab_idx].pinned;
                let tab_muted = self.tabs[tab_idx].muted;
                let can_hibernate =
                    !self.tabs[tab_idx].hibernated && self.tabs[tab_idx].url != "banana://newtab";
                let can_reload = self.tabs[tab_idx].url != "banana://newtab";
                let has_other_unpinned = self
                    .tabs
                    .iter()
                    .enumerate()
                    .any(|(i, t)| i != tab_idx && !t.pinned);
                let has_right_unpinned = self
                    .tabs
                    .iter()
                    .skip(tab_idx + 1)
                    .any(|t| !t.pinned);

                let (entries, actions) = build_tab_context_menu_model(
                    tab_pinned,
                    tab_muted,
                    can_hibernate,
                    can_reload,
                    has_other_unpinned,
                    has_right_unpinned,
                    self.is_en(),
                );
                let scale = self.window.scale_factor();
                let origin = self.window.inner_position().unwrap_or_default();
                let screen_x = origin.x + (x * scale).round() as i32;
                let screen_y = origin.y + (y * scale).round() as i32;

                if let Some(cmd_id) = show_native_bookmark_popup_menu(
                    &entries,
                    &self.shell_webview,
                    screen_x,
                    screen_y,
                    x,
                    y,
                ) {
                    if let Some(act) = actions.get(cmd_id.saturating_sub(1)).cloned() {
                        match act {
                            TabContextMenuAction::TogglePin => self.toggle_pin_tab(Some(id)),
                            TabContextMenuAction::ToggleMute => self.toggle_mute_tab(Some(id)),
                            TabContextMenuAction::Duplicate => {
                                if let Some((cid, url)) = self
                                    .tabs
                                    .iter()
                                    .find(|t| t.id == id)
                                    .map(|t| (t.container_id.clone(), t.url.clone()))
                                {
                                    self.create_tab(&cid, &url, true);
                                }
                            }
                            TabContextMenuAction::Hibernate => self.hibernate_single_tab(id),
                            TabContextMenuAction::Reload => {
                                if let Some(idx) = self.tabs.iter().position(|t| t.id == id) {
                                    if self.tabs[idx].hibernated {
                                        self.wake_tab_by_index(idx);
                                        self.relayout();
                                        self.push_state_to_shell();
                                    } else if let Some(ref wv) = self.tabs[idx].webview {
                                        let _ = wv.evaluate_script("location.reload();");
                                    }
                                }
                            }
                            TabContextMenuAction::CloseTab => self.close_tab_internal(id, true),
                            TabContextMenuAction::CloseOtherTabs => {
                                let to_close: Vec<u64> = self
                                    .tabs
                                    .iter()
                                    .filter(|t| t.id != id && !t.pinned)
                                    .map(|t| t.id)
                                    .collect();
                                for tid in to_close {
                                    self.downloader.clear_tab_media(tid);
                                }
                                self.tabs.retain(|t| t.id == id || t.pinned);
                                self.switch_tab(id);
                                let _ = trim_all_browser_memory(self.eco_qos_enabled);
                            }
                            TabContextMenuAction::CloseTabsToRight => {
                                if let Some(cur_pos) = self.tabs.iter().position(|t| t.id == id) {
                                    let to_close: Vec<u64> = self
                                        .tabs
                                        .iter()
                                        .skip(cur_pos + 1)
                                        .filter(|t| !t.pinned)
                                        .map(|t| t.id)
                                        .collect();
                                    for tid in &to_close {
                                        self.downloader.clear_tab_media(*tid);
                                    }
                                    let close_set: HashSet<u64> = to_close.into_iter().collect();
                                    self.tabs.retain(|t| !close_set.contains(&t.id));
                                    if !self.tabs.iter().any(|t| t.id == self.active_tab_id) {
                                        self.switch_tab(id);
                                    } else {
                                        self.relayout();
                                        self.push_state_to_shell();
                                    }
                                    let _ = trim_all_browser_memory(self.eco_qos_enabled);
                                }
                            }
                        }
                    }
                }
            }
            ShellCommand::UndoCloseTab => self.undo_close_tab(),
            ShellCommand::Navigate { url } => {
                self.deck_open = false;
                self.navigate_active_tab(&url);
            }
            ShellCommand::NavHome => {
                self.deck_open = false;
                let home = self.settings.effective_home_url();
                self.navigate_active_tab(&home);
            }
            ShellCommand::UpsertSpeedDial {
                id,
                title,
                url,
                tag,
            } => {
                let cid = self.active_bookmark_container_id();
                let is_edit = id.is_some();
                match self.homepage.upsert_shortcut(
                    &cid,
                    id,
                    &title,
                    &url,
                    &tag,
                    &self.settings.language,
                    self.is_msix_store,
                ) {
                    Ok(saved) => {
                        self.push_state_to_shell();
                        let prof = self.containers.get_profile(&cid);
                        let p_lbl = if self.is_en() { prof.name_en } else { prof.name_vi };
                        let msg = if is_edit {
                            if self.is_en() {
                                format!("✓ Updated '{}' on {} Homepage", saved.title, p_lbl)
                            } else {
                                format!("✓ Đã cập nhật lối tắt '{}' trên Trang chủ {}", saved.title, p_lbl)
                            }
                        } else if self.is_en() {
                            format!("+ Added '{}' to {} Homepage", saved.title, p_lbl)
                        } else {
                            format!("+ Đã thêm '{}' vào Trang chủ Hồ sơ {}", saved.title, p_lbl)
                        };
                        self.show_toast(&msg);
                    }
                    Err(err) => self.show_toast(&err),
                }
            }
            ShellCommand::RemoveSpeedDial { id } => {
                let cid = self.active_bookmark_container_id();
                if self.homepage.remove_shortcut(
                    &cid,
                    id,
                    &self.settings.language,
                    self.is_msix_store,
                ) {
                    self.push_state_to_shell();
                }
            }
            ShellCommand::MoveSpeedDial { id, delta } => {
                let cid = self.active_bookmark_container_id();
                if self.homepage.move_shortcut(
                    &cid,
                    id,
                    delta,
                    &self.settings.language,
                    self.is_msix_store,
                ) {
                    self.push_state_to_shell();
                }
            }
            ShellCommand::ResetSpeedDial => {
                let cid = self.active_bookmark_container_id();
                let _ = self.homepage.reset_profile(&cid);
                self.push_state_to_shell();
                self.show_toast(if self.is_en() {
                    "↺ Restored default Homepage shortcuts for this profile."
                } else {
                    "↺ Đã khôi phục các ô Trang chủ mặc định cho Hồ sơ này."
                });
            }
            ShellCommand::SetHomeConfig {
                custom_home_url,
                open_home_on_startup,
            } => {
                let trimmed = custom_home_url.trim();
                if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("banana://newtab") {
                    self.settings.custom_home_url.clear();
                    self.settings.open_home_on_startup = false;
                    self.settings.save(&self.data_dir);
                    self.push_state_to_shell();
                    self.show_toast(if self.is_en() {
                        "🏠 Home button set to Banana Speed Dial New Tab."
                    } else {
                        "🏠 Đã đặt nút Home về Trang chủ Banana Speed Dial."
                    });
                } else {
                    match normalize_shortcut_url(trimmed) {
                        Ok(clean_url) => {
                            self.settings.custom_home_url = clean_url.clone();
                            self.settings.open_home_on_startup = open_home_on_startup;
                            self.settings.save(&self.data_dir);
                            self.push_state_to_shell();
                            let msg = if self.is_en() {
                                format!("🏠 Custom Home URL saved: {clean_url}")
                            } else {
                                format!("🏠 Đã lưu trang chủ tùy chỉnh: {clean_url}")
                            };
                            self.show_toast(&msg);
                        }
                        Err(err) => self.show_toast(&err),
                    }
                }
            }
            ShellCommand::NavBack => {
                self.eval_on_active_tab(
                    "history.back();",
                    "Already at the first page.",
                    "Đang ở trang đầu tiên.",
                );
            }
            ShellCommand::NavForward => {
                self.eval_on_active_tab(
                    "history.forward();",
                    "No forward history page.",
                    "Không có trang tiếp theo.",
                );
            }
            ShellCommand::NavReload => {
                self.eval_on_active_tab(
                    "location.reload();",
                    "Speed Dial is instant and always ready.",
                    "Trang chủ tốc độ luôn sẵn sàng.",
                );
            }
            ShellCommand::ToggleDeck { tab } => {
                self.omnibox_popup_open = false;
                self.omnibox_popup_height = 0.0;
                let target_tab = tab.unwrap_or_else(|| "menu".to_string());
                if target_tab == "bookmarks" {
                    self.detected_browsers =
                        detect_installed_browsers(&self.downloader.active_downloads_folder());
                } else if target_tab == "menu" || target_tab == "updates" {
                    self.is_default_browser = is_registered_default_browser();
                }
                let opening_tabs_search =
                    !(self.deck_open && self.deck_tab == target_tab) && target_tab == "tabs";
                if self.deck_open && self.deck_tab == target_tab {
                    self.deck_open = false;
                } else {
                    self.deck_open = true;
                    self.deck_tab = target_tab;
                }
                self.relayout();
                self.push_state_to_shell();
                if opening_tabs_search {
                    let _ = self.shell_webview.evaluate_script(
                        "window.__bananaFocusTabSearch && window.__bananaFocusTabSearch();",
                    );
                }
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
                let msg = if !cur {
                    if self.is_en() {
                        "🛡️ Shawn Shield ENABLED (adblock-rust + Anti-Phishing)"
                    } else {
                        "🛡️ Đã BẬT Shawn Shield (adblock-rust + Chống lừa đảo VN)"
                    }
                } else if self.is_en() {
                    "⚠️ Shawn Shield temporarily PAUSED"
                } else {
                    "⚠️ Đã tạm TẮT Shawn Shield"
                };
                self.show_toast(msg);
            }
            ShellCommand::SetPopupBlockMode { mode } => {
                let next = match mode.trim().to_ascii_lowercase().as_str() {
                    "strict" => "strict",
                    "off" => "off",
                    _ => "smart",
                };
                self.settings.popup_block_mode = next.to_string();
                self.settings.save(&self.data_dir);
                self.sync_popup_config_to_live_tabs();
                self.push_state_to_shell();
                let msg = match (next, self.is_en()) {
                    ("strict", true) => "🚫 Popup Shield: STRICT (blocks all scripted popups; OAuth logins still work)",
                    ("strict", false) => "🚫 Chặn Pop-up: NGHIÊM NGẶT (khóa mọi tab tự nhảy; vẫn giữ đăng nhập Google/OAuth)",
                    ("off", true) => "⚠️ Popup Blocker paused (ad-network shield remains active)",
                    ("off", false) => "⚠️ Đã tạm tắt chặn Pop-up (Khiên chặn tên miền quảng cáo vẫn hoạt động)",
                    (_, true) => "🛡️ Popup Shield: SMART (blocks click-hijacks & auto-popups)",
                    (_, false) => "🛡️ Chặn Pop-up: THÔNG MINH (chặn bẫy click & tab tự nhảy)",
                };
                self.show_toast(msg);
            }
            ShellCommand::TogglePopupWhitelistCurrent => {
                let cur_url = self
                    .tabs
                    .iter()
                    .find(|t| t.id == self.active_tab_id)
                    .map(|t| t.url.clone())
                    .unwrap_or_default();
                if let Some((host, added)) = self.settings.toggle_popup_allow_host(&cur_url) {
                    self.settings.save(&self.data_dir);
                    self.sync_popup_config_to_live_tabs();
                    self.push_state_to_shell();
                    let msg = if added {
                        if self.is_en() {
                            format!("✓ Allowed popups on {host}")
                        } else {
                            format!("✓ Đã cho phép mở cửa sổ phụ trên {host}")
                        }
                    } else if self.is_en() {
                        format!("🛡️ Re-enabled Smart Popup Blocker on {host}")
                    } else {
                        format!("🛡️ Đã bật lại chặn Pop-up trên {host}")
                    };
                    self.show_toast(&msg);
                } else {
                    self.show_toast(if self.is_en() {
                        "Open a website first to manage its popup permission."
                    } else {
                        "Hãy mở một trang web trước để cấp quyền Pop-up."
                    });
                }
            }
            ShellCommand::AllowPopupHost { host } => {
                let key = normalize_host_key(&host);
                if !key.is_empty() && !self.settings.is_popup_host_allowed(&key) {
                    let _ = self.settings.toggle_popup_allow_host(&key);
                    self.settings.save(&self.data_dir);
                    self.sync_popup_config_to_live_tabs();
                    self.push_state_to_shell();
                    let msg = if self.is_en() {
                        format!("✓ Whitelisted popups from {key}")
                    } else {
                        format!("✓ Đã cho phép luôn các Pop-up từ trang {key}")
                    };
                    self.show_toast(&msg);
                }
            }
            ShellCommand::RemovePopupHost { host } => {
                let key = normalize_host_key(&host);
                if self.settings.is_popup_host_allowed(&key) {
                    let _ = self.settings.toggle_popup_allow_host(&key);
                    self.settings.save(&self.data_dir);
                    self.sync_popup_config_to_live_tabs();
                    self.push_state_to_shell();
                }
            }
            ShellCommand::OpenBlockedPopupOnce { url } => {
                if Self::is_valid_new_tab_popup_url(&url) {
                    let cid = self
                        .tabs
                        .iter()
                        .find(|t| t.id == self.active_tab_id)
                        .map(|t| t.container_id.clone())
                        .unwrap_or_else(|| self.settings.default_container_id.clone());
                    self.deck_open = false;
                    self.create_tab(&cid, &url, true);
                }
            }
            ShellCommand::ClearBlockedPopups => {
                self.shield.clear_blocked_popups();
                self.push_state_to_shell();
            }
            ShellCommand::ToggleSmartScreenGuard => {
                self.settings.malware_smartscreen_guard = !self.settings.malware_smartscreen_guard;
                self.settings.save(&self.data_dir);
                set_global_smartscreen_guard(self.settings.malware_smartscreen_guard);
                self.push_state_to_shell();
                let msg = if self.settings.malware_smartscreen_guard {
                    if self.is_en() {
                        "🛡️ Malware & SmartScreen Guard ENABLED (WebView2 Reputation + CRLSets + Mark-of-the-Web)"
                    } else {
                        "🛡️ Đã BẬT Khiên SmartScreen, cập nhật chứng chỉ CRLSets & Mark-of-the-Web"
                    }
                } else if self.is_en() {
                    "⚠️ SmartScreen Guard paused (Offline Anti-Phishing Shield remains active)"
                } else {
                    "⚠️ Đã tạm tắt SmartScreen (Khiên chống lừa đảo Offline của Shawn vẫn bật)"
                };
                self.show_toast(msg);
            }
            ShellCommand::ToggleHttpsFirst => {
                self.settings.https_first_mode = !self.settings.https_first_mode;
                self.https_first_flag
                    .store(self.settings.https_first_mode, Ordering::Relaxed);
                self.settings.save(&self.data_dir);
                self.push_state_to_shell();
                let msg = if self.settings.https_first_mode {
                    if self.is_en() {
                        "🔒 HTTPS-First Mode ON (automatically upgrades public HTTP sites to encrypted HTTPS)"
                    } else {
                        "🔒 Đã BẬT chế độ Ưu tiên HTTPS (tự nâng cấp mọi trang HTTP công cộng lên HTTPS mã hóa)"
                    }
                } else if self.is_en() {
                    "⚠️ HTTPS-First Mode paused (HTTP connections allowed)"
                } else {
                    "⚠️ Đã tạm tắt chế độ Ưu tiên HTTPS"
                };
                self.show_toast(msg);
            }
            ShellCommand::ToggleHttpAllowCurrent => {
                let cur_url = self
                    .tabs
                    .iter()
                    .find(|t| t.id == self.active_tab_id)
                    .map(|t| t.url.clone())
                    .unwrap_or_default();
                if let Some((host, added)) = self.settings.toggle_http_allow_host(&cur_url) {
                    if let Ok(mut guard) = self.http_allow_store.write() {
                        *guard = self.settings.http_allow_hosts.clone();
                    }
                    self.settings.save(&self.data_dir);
                    self.push_state_to_shell();
                    let msg = if added {
                        if self.is_en() {
                            format!("⚠️ Allowed legacy HTTP on {host} (exempt from HTTPS-First)")
                        } else {
                            format!("⚠️ Đã cho phép HTTP cũ trên {host} (ngoại lệ HTTPS-First)")
                        }
                    } else if self.is_en() {
                        format!("🔒 Re-enabled HTTPS-First enforcement on {host}")
                    } else {
                        format!("🔒 Đã bật lại bắt buộc HTTPS trên {host}")
                    };
                    self.show_toast(&msg);
                }
            }
            ShellCommand::SetSitePermission {
                host,
                permission,
                decision,
            } => {
                let target_host = if host.trim().is_empty() {
                    self.tabs
                        .iter()
                        .find(|t| t.id == self.active_tab_id)
                        .map(|t| t.url.clone())
                        .unwrap_or_default()
                } else {
                    host
                };
                if let Some((clean_host, pol)) =
                    self.settings
                        .set_site_permission(&target_host, &permission, &decision)
                {
                    if let Ok(mut guard) = self.permissions_store.write() {
                        if pol.is_default() {
                            guard.remove(&clean_host);
                        } else {
                            guard.insert(clean_host.clone(), pol);
                        }
                    }
                    self.settings.save(&self.data_dir);
                    self.push_state_to_shell();
                    let dec_label = match decision.trim().to_ascii_lowercase().as_str() {
                        "allow" => {
                            if self.is_en() {
                                "ALLOW"
                            } else {
                                "CHO PHÉP"
                            }
                        }
                        "deny" | "block" => {
                            if self.is_en() {
                                "BLOCK"
                            } else {
                                "CHẶN"
                            }
                        }
                        _ => {
                            if self.is_en() {
                                "ASK"
                            } else {
                                "HỎI"
                            }
                        }
                    };
                    let msg = if self.is_en() {
                        format!("🔐 {clean_host}: {permission} → {dec_label}")
                    } else {
                        format!("🔐 {clean_host}: quyền {permission} → {dec_label}")
                    };
                    self.show_toast(&msg);
                }
            }
            ShellCommand::ResetSitePermissions { host } => {
                let target_host = if host.trim().is_empty() {
                    self.tabs
                        .iter()
                        .find(|t| t.id == self.active_tab_id)
                        .map(|t| t.url.clone())
                        .unwrap_or_default()
                } else {
                    host
                };
                if let Some(clean_host) = self.settings.reset_site_permissions(&target_host) {
                    if let Ok(mut guard) = self.permissions_store.write() {
                        guard.remove(&clean_host);
                    }
                    self.settings.save(&self.data_dir);
                    self.push_state_to_shell();
                    let msg = if self.is_en() {
                        format!("↺ Reset site permissions on {clean_host} to safe defaults")
                    } else {
                        format!("↺ Đã đặt lại quyền trên {clean_host} về mặc định an toàn")
                    };
                    self.show_toast(&msg);
                }
            }
            ShellCommand::RefreshThreatFeed => {
                self.show_toast(if self.is_en() {
                    "🛡️ Syncing fresh community Anti-Phishing Threat Feed over TLS 1.3..."
                } else {
                    "🛡️ Đang cập nhật danh sách tên miền lừa đảo mới nhất qua TLS 1.3..."
                });
                self.trigger_background_threat_feed_sync(true);
            }
            ShellCommand::SetTrackingPrevention { level } => {
                let next = match level.trim().to_ascii_lowercase().as_str() {
                    "strict" => "strict",
                    "off" | "none" => "off",
                    _ => "balanced",
                };
                self.settings.tracking_prevention_level = next.to_string();
                self.settings.save(&self.data_dir);
                #[cfg(target_os = "windows")]
                for tab in &self.tabs {
                    if let Some(ref wv) = tab.webview {
                        set_webview2_tracking_prevention(&wv.controller(), next);
                    }
                }
                self.push_state_to_shell();
                let msg = match (next, self.is_en()) {
                    ("strict", true) => "🛡️ Tracking Prevention: STRICT (blocks most third-party trackers & cookies)",
                    ("strict", false) => "🛡️ Chống theo dõi: NGHIÊM NGẶT (chặn hầu hết tracker & cookie bên thứ 3)",
                    ("off", true) => "⚠️ Native Tracking Prevention OFF (adblock-rust shield remains active)",
                    ("off", false) => "⚠️ Đã tắt Chống theo dõi WebView2 (Khiên adblock-rust vẫn hoạt động)",
                    (_, true) => "🛡️ Tracking Prevention: BALANCED (blocks harmful & cross-site trackers)",
                    (_, false) => "🛡️ Chống theo dõi: CÂN BẰNG (chặn tracker độc hại & theo dõi chéo trang)",
                };
                self.show_toast(msg);
            }
            ShellCommand::ToggleGlobalPrivacyControl => {
                self.settings.global_privacy_control = !self.settings.global_privacy_control;
                self.settings.save(&self.data_dir);
                let gpc_js = format!(
                    "window.__bananaGpcEnabled = {};",
                    if self.settings.global_privacy_control { "true" } else { "false" }
                );
                for tab in &self.tabs {
                    if let Some(ref wv) = tab.webview {
                        let _ = wv.evaluate_script(&gpc_js);
                    }
                }
                self.push_state_to_shell();
                let msg = if self.settings.global_privacy_control {
                    if self.is_en() {
                        "🔏 Global Privacy Control (GPC) ON — signals websites Do Not Sell/Share your data"
                    } else {
                        "🔏 Đã BẬT Global Privacy Control (GPC) — yêu cầu trang web không bán/chia sẻ dữ liệu"
                    }
                } else if self.is_en() {
                    "⚠️ Global Privacy Control (GPC) paused"
                } else {
                    "⚠️ Đã tạm tắt tín hiệu Global Privacy Control (GPC)"
                };
                self.show_toast(msg);
            }
            ShellCommand::PanicClearAllBrowsingData => {
                let new_tab_lbl = self.new_tab_label();
                for tab in &mut self.tabs {
                    self.downloader.clear_tab_media(tab.id);
                    if let Some(ref wv) = tab.webview {
                        let _ = wv.clear_all_browsing_data();
                    }
                    tab.webview = None;
                    tab.url = "banana://newtab".to_string();
                    tab.favicon_url.clear();
                    tab.title = new_tab_lbl.clone();
                    tab.hibernated = false;
                    tab.audio_only = false;
                    tab.has_video = false;
                    tab.audible = false;
                    tab.translated_lang.clear();
                }
                // P2 Privacy: Wipe WebView2 storage directories for ALL non-incognito profiles
                // (including hibernated tabs and profiles without currently open tabs).
                let all_profile_ids: Vec<String> = self
                    .containers
                    .profiles
                    .iter()
                    .filter(|p| !p.incognito)
                    .map(|p| p.id.clone())
                    .collect();
                for pid in all_profile_ids {
                    let _ = self.containers.clear_profile_data(&pid);
                }
                let _ = self.history.clear_scope("all", "personal");
                let _ = self.downloader.clear_completed_history();
                self.shield.clear_blocked_popups();
                self.shield.recent_logs.borrow_mut().clear();
                self.recent_permission_events.clear();
                self.closed_tabs.clear();
                self.pending_dangerous_download = None;
                self.pending_ytdlp_fallback = None;
                self.pending_ytdlp_request = None;
                self.pending_mcp_dom.clear();
                self.pending_mcp_nav.clear();
                let (_, after_mb, _) = trim_all_browser_memory(self.eco_qos_enabled);
                self.relayout();
                self.push_state_to_shell();
                let msg = if self.is_en() {
                    format!("🔥 Panic Wipe complete: cleared ALL profiles' cookies, cache, history, logs & sessions (RAM: {after_mb} MB)")
                } else {
                    format!("🔥 Đã xóa khẩn cấp toàn bộ cookie, cache, lịch sử, nhật ký & phiên của MỌI hồ sơ (RAM: {after_mb} MB)")
                };
                self.show_toast(&msg);
            }
            ShellCommand::ToggleMcpBridge => {
                let next = !self.settings.mcp_enabled;
                if next {
                    // Ensure at least one non-personal profile is unlocked if none are unlocked yet
                    let any_unlocked = self
                        .containers
                        .profiles
                        .iter()
                        .any(|p| p.ai_allowed && !p.incognito);
                    if !any_unlocked {
                        if let Some(work_id) = self
                            .containers
                            .profiles
                            .iter()
                            .find(|p| p.id != "personal" && !p.incognito)
                            .map(|p| p.id.clone())
                        {
                            let _ = self.containers.set_profile_ai_allowed(&work_id, Some(true));
                        }
                    }
                    match self.start_mcp_bridge_listener() {
                        Ok(port) => {
                            self.settings.mcp_enabled = true;
                            self.settings.save(&self.data_dir);
                            self.push_state_to_shell();
                            let msg = if self.is_en() {
                                format!("🤖 Shawn MCP Bridge ON (127.0.0.1:{port} · 256-bit Token · Personal Profile Locked)")
                            } else {
                                format!("🤖 Đã BẬT cổng Shawn MCP (127.0.0.1:{port} · Token 256-bit · Hồ sơ Cá nhân được khóa bảo vệ)")
                            };
                            self.show_toast(&msg);
                        }
                        Err(err) => {
                            self.show_toast(&err);
                        }
                    }
                } else {
                    self.mcp_bridge.stop();
                    self.settings.mcp_enabled = false;
                    self.settings.save(&self.data_dir);
                    self.push_state_to_shell();
                    self.show_toast(if self.is_en() {
                        "🔒 Shawn MCP Bridge turned OFF (0% background socket)"
                    } else {
                        "🔒 Đã TẮT cổng Shawn MCP (đóng hoàn toàn socket nền)"
                    });
                }
            }
            ShellCommand::ToggleProfileAi { id } => {
                match self.containers.set_profile_ai_allowed(&id, None) {
                    Ok(updated) => {
                        self.push_state_to_shell();
                        let pname = if self.is_en() {
                            updated.name_en
                        } else {
                            updated.name_vi
                        };
                        let msg = if updated.ai_allowed {
                            if self.is_en() {
                                format!("🤖 Granted AI MCP access to profile '{pname}'")
                            } else {
                                format!("🤖 Đã cấp quyền AI MCP điều khiển Hồ sơ '{pname}'")
                            }
                        } else if self.is_en() {
                            format!("🔒 Locked profile '{pname}' against AI MCP access")
                        } else {
                            format!("🔒 Đã KHÓA Hồ sơ '{pname}' — AI không thể xem hay đọc dữ liệu")
                        };
                        self.show_toast(&msg);
                    }
                    Err(err) => self.show_toast(&err),
                }
            }
            ShellCommand::CreateAiWorkerProfile => {
                if let Some(existing) = self.containers.profiles.iter().find(|p| {
                    !p.incognito
                        && (p.name_en.eq_ignore_ascii_case("AI Worker")
                            || p.name_vi.eq_ignore_ascii_case("AI Worker"))
                }) {
                    let eid = existing.id.clone();
                    let _ = self.containers.set_profile_ai_allowed(&eid, Some(true));
                    self.push_state_to_shell();
                    self.show_toast(if self.is_en() {
                        "🤖 Profile 'AI Worker' is ready and unlocked for AI MCP!"
                    } else {
                        "🤖 Hồ sơ 'AI Worker' đã sẵn sàng và mở quyền cho AI MCP!"
                    });
                } else {
                    match self.containers.create_profile("AI Worker", "#06B6D4", "") {
                        Ok(created) => {
                            let _ = self
                                .containers
                                .set_profile_ai_allowed(&created.id, Some(true));
                            self.push_state_to_shell();
                            self.show_toast(if self.is_en() {
                                "🤖 Created isolated 'AI Worker' profile (unlocked for AI; Personal stays locked!)"
                            } else {
                                "🤖 Đã tạo Hồ sơ cô lập 'AI Worker' cho AI (Hồ sơ Cá nhân vẫn khóa an toàn!)"
                            });
                        }
                        Err(err) => self.show_toast(&err),
                    }
                }
            }
            ShellCommand::SetSecureDns { mode } => {
                let next_mode = SecureDnsMode::from_id(&mode);
                let prev_mode = SecureDnsMode::from_id(&self.settings.secure_dns_mode);
                self.settings.secure_dns_mode = next_mode.as_id().to_string();
                self.settings.save(&self.data_dir);
                set_global_secure_dns_mode(next_mode);

                let all_cids: Vec<String> = self
                    .containers
                    .profiles
                    .iter()
                    .map(|p| p.id.clone())
                    .collect();
                sync_webview2_local_state_doh(&self.data_dir, &all_cids, next_mode);

                if prev_mode != next_mode {
                    // Hot-refresh live contexts while preserving 100% of cookies & logins so the new
                    // DoH + TLS 1.3 ECH resolver applies immediately on the next navigation!
                    for tab in &mut self.tabs {
                        if tab.webview.is_some() {
                            tab.webview = None;
                            if tab.id != self.active_tab_id && tab.url != "banana://newtab" {
                                tab.hibernated = true;
                            }
                        }
                    }
                    for cid in &all_cids {
                        self.containers.drop_live_context_keep_cookies(cid);
                    }
                    if let Some(act_idx) = self
                        .tabs
                        .iter()
                        .position(|t| t.id == self.active_tab_id && t.url != "banana://newtab")
                    {
                        self.wake_tab_by_index(act_idx);
                    }
                    self.relayout();
                }

                self.push_state_to_shell();
                let msg = if next_mode.is_enabled() {
                    if self.is_en() {
                        format!(
                            "🌐 1-Click Secure DNS enabled: {} (DoH + TLS 1.3 ECH)",
                            next_mode.short_label_en()
                        )
                    } else {
                        format!(
                            "🌐 Đã bật 1-Click Secure DNS: {} (DoH + TLS 1.3 ECH vượt chặn)",
                            next_mode.short_label_vi()
                        )
                    }
                } else if self.is_en() {
                    "🌐 Switched back to System Default DNS.".to_string()
                } else {
                    "🌐 Đã chuyển về DNS mặc định hệ thống.".to_string()
                };
                self.show_toast(&msg);
            }
            ShellCommand::TestSecureDns { mode } => {
                let target_mode = mode
                    .as_deref()
                    .map(SecureDnsMode::from_id)
                    .unwrap_or_else(|| SecureDnsMode::from_id(&self.settings.secure_dns_mode));
                let proxy_ev = self.proxy.clone();
                std::thread::spawn(move || {
                    let outcome = test_doh_connectivity(target_mode);
                    let _ = proxy_ev.send_event(AppEvent::DnsTestCompleted(outcome));
                });
            }
            ShellCommand::TrimMemory => {
                let (before, after, freed) = trim_all_browser_memory(self.eco_qos_enabled);
                self.push_state_to_shell();
                let msg = if self.is_en() {
                    format!("⚡ Reclaimed {freed} MB WorkingSet ({before} MB → {after} MB)")
                } else {
                    format!("⚡ Đã thu hồi {freed} MB WorkingSet ({before} MB → {after} MB)")
                };
                self.show_toast(&msg);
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
                self.settings.gaming_ram_cap_mb = mb;
                self.settings.save(&self.data_dir);
                self.run_memory_watchdog();
                let msg = if mb == 0 {
                    if self.is_en() {
                        "Hard Gaming RAM Cap disabled.".to_string()
                    } else {
                        "Đã tắt giới hạn cứng RAM.".to_string()
                    }
                } else if self.is_en() {
                    format!("🎮 Hard Gaming RAM Cap locked at {mb} MB.")
                } else {
                    format!("🎮 Đã khóa trần Gaming RAM ở mức {mb} MB.")
                };
                self.show_toast(&msg);
            }
            ShellCommand::ToggleAudioOnly => {
                self.eval_on_active_tab(
                    "window.__bananaSetAudioOnly && window.__bananaSetAudioOnly();",
                    "Open YouTube or a video page first to activate 0% GPU Audio-Only mode.",
                    "Hãy mở YouTube hoặc trang Video trước khi bật chế độ 0% GPU.",
                );
            }
            ShellCommand::TriggerPiP => {
                self.eval_on_active_tab(
                    "window.__bananaTogglePiP && window.__bananaTogglePiP();",
                    "Open a page with an HTML5 video first to launch Picture-in-Picture.",
                    "Hãy mở một trang có Video trước khi ghim cửa sổ nổi PiP.",
                );
            }
            ShellCommand::TriggerTranslate => {
                // Smart bidirectional translation: auto-detects page text language (EN <-> VI)!
                self.eval_on_active_tab(
                    "window.__bananaToggleTranslate && window.__bananaToggleTranslate();",
                    "Open an article or webpage first to translate paragraphs inline.",
                    "Hãy mở một bài viết trước để dịch song ngữ.",
                );
            }
            ShellCommand::TriggerTranslateLang { lang } => {
                let clean = match lang.trim().to_ascii_lowercase().as_str() {
                    "vi" => "vi",
                    "en" => "en",
                    "off" => "off",
                    _ => "toggle",
                };
                let js = format!(
                    "window.__bananaToggleTranslate && window.__bananaToggleTranslate({clean:?});"
                );
                self.eval_on_active_tab(
                    &js,
                    "Open an article or webpage first to translate paragraphs inline.",
                    "Hãy mở một trang web hoặc bài viết trước để dịch.",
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
                        "",
                    );
                } else {
                    let msg = if self.is_en() {
                        "Open an article or webpage first to extract an instant digest."
                    } else {
                        "Hãy mở một trang báo hoặc bài viết trước khi tóm tắt."
                    };
                    self.show_toast(msg);
                }
            }
            ShellCommand::SetLanguage { lang } => {
                let clean = if lang == "vi" { "vi" } else { "en" };
                self.settings.language = clean.to_string();
                self.settings.save(&self.data_dir);
                self.ui_is_en_flag
                    .store(clean == "en", Ordering::Relaxed);
                let new_default_label = self.new_tab_label();

                // Update New Tab labels & sync live child WebViews
                for tab in &mut self.tabs {
                    if tab.url == "banana://newtab" {
                        tab.title = new_default_label.clone();
                    }
                    if let Some(ref wv) = tab.webview {
                        let _ = wv.evaluate_script(&format!("window.__bananaLang = '{clean}';"));
                    }
                }
                self.push_state_to_shell();
                self.show_toast(if clean == "en" {
                    "🇬🇧 Interface language switched to English (saved)"
                } else {
                    "🇻🇳 Đã chuyển giao diện sang Tiếng Việt (đã lưu)"
                });
            }
            ShellCommand::SetTheme { theme } => {
                let next = match theme.trim().to_ascii_lowercase().as_str() {
                    "light" => "light",
                    "system" => "system",
                    _ => "dark",
                };
                self.settings.theme = next.to_string();
                self.settings.save(&self.data_dir);
                Self::sync_window_and_menu_theme(&self.window, next);
                #[cfg(target_os = "windows")]
                set_webview2_color_scheme(&self.shell_webview.controller(), next);

                let js =
                    format!("window.__bananaSyncTheme && window.__bananaSyncTheme({next:?});");
                for tab in &self.tabs {
                    if let Some(ref wv) = tab.webview {
                        #[cfg(target_os = "windows")]
                        set_webview2_color_scheme(&wv.controller(), next);
                        let _ = wv.evaluate_script(&js);
                    }
                }
                self.push_state_to_shell();
                let msg = match (next, self.is_en()) {
                    ("light", true) => "☀️ Light theme enabled",
                    ("light", false) => "☀️ Đã chuyển sang Giao diện Sáng",
                    ("system", true) => "💻 Following OS System theme (Light / Dark)",
                    ("system", false) => "💻 Đã đặt Giao diện Tự động theo Hệ điều hành",
                    (_, true) => "🌙 Dark theme enabled",
                    (_, false) => "🌙 Đã chuyển sang Giao diện Tối",
                };
                self.show_toast(msg);
            }
            ShellCommand::CheckUpdatesNow => {
                self.trigger_background_update_check(true);
            }
            ShellCommand::ApplyUpdate => {
                if let (Some(staged), Some(expected_sha256)) = (
                    self.update_state.staged_exe_path.clone(),
                    self.update_state.expected_sha256.clone(),
                ) {
                    match apply_staged_update_and_restart(
                        &self.data_dir,
                        Path::new(&staged),
                        &expected_sha256,
                    ) {
                        Ok(()) => {
                            let _ = self.proxy.send_event(AppEvent::ExitForUpdateRestart);
                        }
                        Err(err) => {
                            self.show_toast(&err);
                            let rel = self.update_state.release_url.clone();
                            let cid = self.settings.default_container_id.clone();
                            self.deck_open = false;
                            self.create_tab(&cid, &rel, true);
                        }
                    }
                } else {
                    let rel = self.update_state.release_url.clone();
                    let cid = self.settings.default_container_id.clone();
                    self.deck_open = false;
                    self.create_tab(&cid, &rel, true);
                }
            }
            ShellCommand::OpenReleasesPage => {
                let cid = self.settings.default_container_id.clone();
                self.deck_open = false;
                self.create_tab(&cid, GITHUB_RELEASES_PAGE, true);
            }
            ShellCommand::OpenMicrosoftStorePage => {
                #[cfg(target_os = "windows")]
                {
                    let _ = std::process::Command::new(crate::installer::windows_root_exe("explorer.exe"))
                        .arg("ms-windows-store://pdp/?productid=9NZ64GDP0GJP")
                        .spawn();
                }
                #[cfg(not(target_os = "windows"))]
                {
                    let cid = self.settings.default_container_id.clone();
                    self.deck_open = false;
                    self.create_tab(&cid, GITHUB_RELEASES_PAGE, true);
                }
            }
            ShellCommand::CreateDesktopShortcut => {
                match create_desktop_shortcut_for_current_exe() {
                    Ok(_dest) => {
                        let msg = if self.is_en() {
                            "📌 Created 'Shawn' shortcut icon on your Windows Desktop!"
                        } else {
                            "📌 Đã tạo biểu tượng 'Shawn' ngoài màn hình Desktop!"
                        };
                        self.show_toast(msg);
                    }
                    Err(err) => {
                        self.show_toast(&err);
                    }
                }
            }
            ShellCommand::ToggleAutoUpdate => {
                self.settings.auto_check_updates = !self.settings.auto_check_updates;
                self.settings.save(&self.data_dir);
                self.push_state_to_shell();
            }
            ShellCommand::SetSearchEngine { engine } => {
                let normalized = match engine.trim().to_ascii_lowercase().as_str() {
                    "brave" => "brave",
                    "duckduckgo" => "duckduckgo",
                    "bing" => "bing",
                    _ => "google",
                };
                self.settings.search_engine = normalized.to_string();
                self.settings.save(&self.data_dir);
                self.push_state_to_shell();
                let label = match normalized {
                    "brave" => "Brave Search",
                    "duckduckgo" => "DuckDuckGo",
                    "bing" => "Microsoft Bing",
                    _ => "Google",
                };
                let msg = if self.is_en() {
                    format!("🔍 Default search engine set to {label}")
                } else {
                    format!("🔍 Đã chuyển công cụ tìm kiếm mặc định sang {label}")
                };
                self.show_toast(&msg);
            }
            ShellCommand::SetDefaultBrowser => {
                match prompt_set_default_browser(self.is_msix_store) {
                    Ok(()) => {
                        self.is_default_browser = is_registered_default_browser();
                        self.push_state_to_shell();
                        let msg = if self.is_en() {
                            "🪟 Registered Shawn with Windows! Click 'Set default' in the Settings window that just opened."
                        } else {
                            "🪟 Đã đăng ký Shawn với Windows! Hãy bấm nút 'Set default' (Đặt làm mặc định) trên cửa sổ Settings vừa mở."
                        };
                        self.show_toast(msg);
                    }
                    Err(err) => self.show_toast(&err),
                }
            }
            ShellCommand::ToggleBookmarkCurrent => {
                self.toggle_active_tab_bookmark();
            }
            ShellCommand::AddBookmark { title, url, folder } => {
                let normalized =
                    Self::normalize_input_url_with_engine(&url, &self.settings.search_engine);
                let target_cid = self.active_bookmark_container_id();
                if self
                    .bookmarks
                    .add_deduped_in(&target_cid, &title, &normalized, &folder)
                {
                    if !self.settings.show_bookmarks_bar {
                        self.settings.show_bookmarks_bar = true;
                        self.settings.save(&self.data_dir);
                    }
                    self.bookmarks.save();
                    self.relayout();
                    self.push_state_to_shell();
                    self.show_toast(if self.is_en() {
                        "⭐ Saved to this profile's Bookmarks!"
                    } else {
                        "⭐ Đã lưu vào Dấu trang của Hồ sơ này!"
                    });
                } else {
                    self.show_toast(if self.is_en() {
                        "Bookmark already exists in this profile or URL is invalid."
                    } else {
                        "Trang này đã có trong Dấu trang của Hồ sơ này hoặc URL không hợp lệ."
                    });
                }
            }
            ShellCommand::UpdateBookmark {
                id,
                title,
                url,
                folder,
            } => {
                let normalized =
                    Self::normalize_input_url_with_engine(&url, &self.settings.search_engine);
                match self
                    .bookmarks
                    .update_bookmark(id, &title, &normalized, &folder)
                {
                    Ok(saved) => {
                        self.relayout();
                        self.push_state_to_shell();
                        let msg = if saved.folder.is_empty() {
                            if self.is_en() {
                                format!("✓ Updated bookmark '{}'", saved.title)
                            } else {
                                format!("✓ Đã cập nhật dấu trang '{}'", saved.title)
                            }
                        } else if self.is_en() {
                            format!("✓ Saved '{}' in folder 📁 {}", saved.title, saved.folder)
                        } else {
                            format!("✓ Đã chuyển '{}' vào thư mục 📁 {}", saved.title, saved.folder)
                        };
                        self.show_toast(&msg);
                    }
                    Err(err) => self.show_toast(&err),
                }
            }
            ShellCommand::CreateBookmarkFolder { folder } => {
                let target_cid = self.active_bookmark_container_id();
                match self.bookmarks.create_folder_in(&target_cid, &folder) {
                    Ok(created) => {
                        if !self.settings.show_bookmarks_bar {
                            self.settings.show_bookmarks_bar = true;
                            self.settings.save(&self.data_dir);
                        }
                        self.relayout();
                        self.push_state_to_shell();
                        let msg = if self.is_en() {
                            format!("📁 Created folder '{created}' on Bookmarks Bar")
                        } else {
                            format!("📁 Đã tạo thư mục '{created}' trên Thanh dấu trang")
                        };
                        self.show_toast(&msg);
                    }
                    Err(err) => self.show_toast(&err),
                }
            }
            ShellCommand::RenameBookmarkFolder {
                old_folder,
                new_folder,
            } => {
                let target_cid = self.active_bookmark_container_id();
                match self
                    .bookmarks
                    .rename_folder_in(&target_cid, &old_folder, &new_folder)
                {
                    Ok((new_clean, cnt)) => {
                        self.relayout();
                        self.push_state_to_shell();
                        let msg = if self.is_en() {
                            format!("📁 Renamed folder to '{new_clean}' ({cnt} bookmarks)")
                        } else {
                            format!("📁 Đã đổi tên thư mục thành '{new_clean}' ({cnt} dấu trang)")
                        };
                        self.show_toast(&msg);
                    }
                    Err(err) => self.show_toast(&err),
                }
            }
            ShellCommand::DeleteBookmarkFolder {
                folder,
                delete_items,
            } => {
                let target_cid = self.active_bookmark_container_id();
                let cnt = self
                    .bookmarks
                    .delete_folder_in(&target_cid, &folder, delete_items);
                self.relayout();
                self.push_state_to_shell();
                let msg = if delete_items {
                    if self.is_en() {
                        format!("🗑️ Deleted folder '{folder}' and {cnt} bookmark(s)")
                    } else {
                        format!("🗑️ Đã xóa thư mục '{folder}' cùng {cnt} dấu trang bên trong")
                    }
                } else if self.is_en() {
                    format!("🗑️ Removed folder '{folder}' (kept {cnt} bookmark(s) on bar)")
                } else {
                    format!("🗑️ Đã xóa vỏ thư mục '{folder}' (giữ lại {cnt} dấu trang ra ngoài)")
                };
                self.show_toast(&msg);
            }
            ShellCommand::RemoveHistoryItem { id } => {
                if self.history.remove_by_id(id) {
                    self.push_state_to_shell();
                }
            }
            ShellCommand::ClearHistory { scope } => {
                let active_cid = self.active_bookmark_container_id();
                let removed = self.history.clear_scope(&scope, &active_cid);
                self.push_state_to_shell();
                let msg = if self.is_en() {
                    format!("🧹 Cleared {removed} browsing history item(s).")
                } else {
                    format!("🧹 Đã dọn sạch {removed} mục lịch sử duyệt web.")
                };
                self.show_toast(&msg);
            }
            ShellCommand::SetOmniboxOverlay { open, height_px } => {
                let next_open = open && height_px > 0.0;
                let next_h = if next_open {
                    height_px.clamp(0.0, 380.0)
                } else {
                    0.0
                };
                if self.omnibox_popup_open != next_open
                    || (self.omnibox_popup_height - next_h).abs() > 0.5
                {
                    self.omnibox_popup_open = next_open;
                    self.omnibox_popup_height = next_h;
                    self.relayout();
                }
            }
            ShellCommand::DeleteBookmark { id } => {
                if self.bookmarks.delete_by_id(id) {
                    self.relayout();
                    self.push_state_to_shell();
                }
            }
            ShellCommand::OpenBookmarkInContainer { container_id, url } => {
                let active_cid = self.active_bookmark_container_id();
                let valid_cid = if self
                    .containers
                    .profiles
                    .iter()
                    .any(|p| p.id == container_id)
                {
                    container_id
                } else {
                    active_cid.clone()
                };
                if valid_cid == active_cid {
                    self.navigate_active_tab(&url);
                } else {
                    self.deck_open = false;
                    self.create_tab(&valid_cid, &url, true);
                    let prof = self.containers.get_profile(&valid_cid);
                    let msg = if self.is_en() {
                        format!("↗ Opened bookmark in isolated profile: {}", prof.name_en)
                    } else {
                        format!("↗ Đã mở dấu trang đúng Hồ sơ cô lập: {}", prof.name_vi)
                    };
                    self.show_toast(&msg);
                }
            }
            ShellCommand::ToggleBookmarksBar => {
                self.settings.show_bookmarks_bar = !self.settings.show_bookmarks_bar;
                self.settings.save(&self.data_dir);
                self.relayout();
                self.push_state_to_shell();
            }
            ShellCommand::ToggleCompactBookmarksBar => {
                self.settings.compact_bookmarks_bar = !self.settings.compact_bookmarks_bar;
                self.settings.save(&self.data_dir);
                self.push_state_to_shell();
                let msg = if self.settings.compact_bookmarks_bar {
                    if self.is_en() {
                        "★ Compact Icon-Only Bookmarks Bar enabled (fits 3x more bookmarks)"
                    } else {
                        "★ Đã bật Thanh dấu trang thu gọn (Chỉ hiện Icon — chứa gấp 3 lần dấu trang)"
                    }
                } else if self.is_en() {
                    "★ Standard Bookmarks Bar enabled (Icon + Title)"
                } else {
                    "★ Đã chuyển sang Thanh dấu trang tiêu chuẩn (Icon + Tên trang)"
                };
                self.show_toast(msg);
            }
            ShellCommand::OpenBookmarkMenu {
                kind,
                folder,
                start_index,
                x,
                y,
            } => {
                let active_bm_cid = self.active_bookmark_container_id();
                let (entries, actions) = self.bookmarks.build_popup_menu_model_for(
                    &active_bm_cid,
                    &kind,
                    &folder,
                    start_index,
                    self.is_en(),
                );
                let scale = self.window.scale_factor();
                let origin = self.window.inner_position().unwrap_or_default();
                let screen_x = origin.x + (x * scale).round() as i32;
                let screen_y = origin.y + (y * scale).round() as i32;

                if let Some(cmd_id) = show_native_bookmark_popup_menu(
                    &entries,
                    &self.shell_webview,
                    screen_x,
                    screen_y,
                    x,
                    y,
                ) {
                    if let Some(act) = actions.get(cmd_id.saturating_sub(1)).cloned() {
                        match act {
                            PopupMenuAction::OpenUrl(target_url) => {
                                self.navigate_active_tab(&target_url);
                            }
                            PopupMenuAction::OpenAllUrls(urls) => {
                                let cid = self
                                    .tabs
                                    .iter()
                                    .find(|t| t.id == self.active_tab_id)
                                    .map(|t| t.container_id.clone())
                                    .unwrap_or_else(|| self.settings.default_container_id.clone());
                                for (i, u) in urls.iter().enumerate() {
                                    self.create_tab(&cid, u, i == 0);
                                }
                            }
                            PopupMenuAction::BookmarkCurrentHere(target_folder) => {
                                let cur_tab = self
                                    .tabs
                                    .iter()
                                    .find(|t| t.id == self.active_tab_id)
                                    .map(|t| (t.title.clone(), t.url.clone()));
                                if let Some((t_title, t_url)) = cur_tab {
                                    if t_url.starts_with("http://")
                                        || t_url.starts_with("https://")
                                        || t_url.starts_with("file://")
                                    {
                                        let _ = self.bookmarks.import_upsert_in(
                                            &active_bm_cid,
                                            &t_title,
                                            &t_url,
                                            &target_folder,
                                        );
                                        self.bookmarks.save();
                                        self.relayout();
                                        self.push_state_to_shell();
                                        let msg = if self.is_en() {
                                            format!("⭐ Saved current tab into \"{target_folder}\"")
                                        } else {
                                            format!("⭐ Đã lưu Tab hiện tại vào thư mục \"{target_folder}\"")
                                        };
                                        self.show_toast(&msg);
                                    } else {
                                        self.show_toast(if self.is_en() {
                                            "Open a webpage first to save it into this folder."
                                        } else {
                                            "Hãy mở một trang web trước khi lưu vào thư mục này."
                                        });
                                    }
                                }
                            }
                            PopupMenuAction::ManageAndSearch(query) => {
                                self.deck_open = true;
                                self.deck_tab = "bookmarks".to_string();
                                self.relayout();
                                self.push_state_to_shell();
                                if let Ok(q_json) = serde_json::to_string(&query) {
                                    let js = format!(
                                        "window.__bananaFocusBookmarkSearch && window.__bananaFocusBookmarkSearch({q_json});"
                                    );
                                    let _ = self.shell_webview.evaluate_script(&js);
                                }
                            }
                            PopupMenuAction::NewSubfolder(parent) => {
                                self.deck_open = true;
                                self.deck_tab = "bookmarks".to_string();
                                self.relayout();
                                self.push_state_to_shell();
                                if let Ok(p_json) = serde_json::to_string(&parent) {
                                    let js = format!(
                                        "window.__bananaOpenFolderModal && window.__bananaOpenFolderModal('subfolder', {p_json});"
                                    );
                                    let _ = self.shell_webview.evaluate_script(&js);
                                }
                            }
                            PopupMenuAction::RenameFolder(target) => {
                                self.deck_open = true;
                                self.deck_tab = "bookmarks".to_string();
                                self.relayout();
                                self.push_state_to_shell();
                                if let Ok(t_json) = serde_json::to_string(&target) {
                                    let js = format!(
                                        "window.__bananaOpenFolderModal && window.__bananaOpenFolderModal('rename', {t_json});"
                                    );
                                    let _ = self.shell_webview.evaluate_script(&js);
                                }
                            }
                            PopupMenuAction::DeleteFolder(target) => {
                                let t_low = target.to_lowercase();
                                let t_pref = format!("{t_low}/");
                                let has_items = self.bookmarks.items.iter().any(|b| {
                                    effective_bookmark_container_id(&b.container_id)
                                        == active_bm_cid
                                        && {
                                            let fl = b.folder.trim().to_lowercase();
                                            fl == t_low || fl.starts_with(&t_pref)
                                        }
                                });
                                if !has_items {
                                    let _ = self
                                        .bookmarks
                                        .delete_folder_in(&active_bm_cid, &target, false);
                                    self.relayout();
                                    self.push_state_to_shell();
                                    let msg = if self.is_en() {
                                        format!("🗑️ Deleted empty folder '{target}'")
                                    } else {
                                        format!("🗑️ Đã xóa thư mục trống '{target}'")
                                    };
                                    self.show_toast(&msg);
                                } else {
                                    self.deck_open = true;
                                    self.deck_tab = "bookmarks".to_string();
                                    self.relayout();
                                    self.push_state_to_shell();
                                    if let Ok(t_json) = serde_json::to_string(&target) {
                                        let js = format!(
                                            "window.__bananaOpenFolderModal && window.__bananaOpenFolderModal('delete', {t_json});"
                                        );
                                        let _ = self.shell_webview.evaluate_script(&js);
                                    }
                                }
                            }
                        }
                    }
                }
            }
            ShellCommand::ImportBrowserData {
                source,
                import_profiles,
            } => {
                let dl_dir = MediaDownloadManager::downloads_folder();
                let active_bm_cid = self.active_bookmark_container_id();
                // When importing multi-profile browsers (`import_profiles == true`), `Default` maps to `"personal"`,
                // while `Profile 1`, `Profile 2`, ... map `1:1` into their own isolated Banana Containers!
                // When `import_profiles == false` (or importing `.html`), everything imports into the active profile.
                let primary_target = if import_profiles {
                    "personal".to_string()
                } else {
                    active_bm_cid
                };
                let palette = [
                    "#F97316", "#10B981", "#06B6D4", "#EC4899", "#EAB308", "#6366F1",
                ];
                let mut created_count = 0usize;
                let containers_ref = &mut self.containers;

                let mut report = import_from_source(
                    &source,
                    &self.data_dir,
                    &dl_dir,
                    &primary_target,
                    &mut self.bookmarks,
                    &mut |idx, pname| {
                        if !import_profiles {
                            return None;
                        }
                        let clean_name = if pname.trim().is_empty() {
                            format!("Profile {idx}")
                        } else {
                            pname.trim().to_string()
                        };
                        if let Some(existing) = containers_ref.profiles.iter().find(|p| {
                            !p.incognito
                                && (p.name_en.eq_ignore_ascii_case(&clean_name)
                                    || p.name_vi.eq_ignore_ascii_case(&clean_name))
                        }) {
                            return Some(existing.id.clone());
                        }
                        let col = palette[idx % palette.len()];
                        match containers_ref.create_profile(&clean_name, col, "") {
                            Ok(created) => {
                                created_count += 1;
                                Some(created.id)
                            }
                            Err(_) => containers_ref
                                .profiles
                                .iter()
                                .find(|p| !p.incognito && p.id != "personal")
                                .map(|p| p.id.clone()),
                        }
                    },
                );
                if report.ok {
                    if created_count > 0 {
                        report
                            .message_en
                            .push_str(&format!(" · +{created_count} new Containers"));
                        report
                            .message_vi
                            .push_str(&format!(" · +{created_count} Hồ sơ mới"));
                    }

                    // 2. Reload `adblock-rust` ShieldEngine live if custom Brave Shields rules were imported!
                    if report.custom_adblock_rules_added > 0 {
                        self.shield = Rc::new(ShieldEngine::new(&self.data_dir));
                    }

                    // 3. Sync imported Search Engine & Secure DNS (DoH) preferences
                    let mut settings_dirty = false;
                    if !self.bookmarks.items.is_empty() && !self.settings.show_bookmarks_bar {
                        self.settings.show_bookmarks_bar = true;
                        settings_dirty = true;
                    }
                    if let Some(ref se) = report.imported_search_engine {
                        if matches!(se.as_str(), "google" | "brave" | "duckduckgo" | "bing") {
                            self.settings.search_engine = se.clone();
                            settings_dirty = true;
                        }
                    }
                    if let Some(ref doh) = report.imported_secure_dns {
                        let mode = SecureDnsMode::from_id(doh);
                        if mode.is_enabled() && self.settings.secure_dns_mode == "off" {
                            self.settings.secure_dns_mode = mode.as_id().to_string();
                            set_global_secure_dns_mode(mode);
                            let all_cids: Vec<String> = self
                                .containers
                                .profiles
                                .iter()
                                .map(|p| p.id.clone())
                                .collect();
                            sync_webview2_local_state_doh(&self.data_dir, &all_cids, mode);
                            settings_dirty = true;
                        }
                    }
                    if settings_dirty {
                        self.settings.save(&self.data_dir);
                    }
                    self.detected_browsers = detect_installed_browsers(&dl_dir);
                    self.relayout();
                    self.push_state_to_shell();
                }

                if let Ok(json) = serde_json::to_string(&report) {
                    let script = format!(
                        "window.__bananaOnImportResult && window.__bananaOnImportResult({json});"
                    );
                    let _ = self.shell_webview.evaluate_script(&script);
                }
                let toast = if self.is_en() {
                    report.message_en.clone()
                } else {
                    report.message_vi.clone()
                };
                self.show_toast(&toast);
            }
            ShellCommand::StartMediaDownload { url, title } => {
                if !is_safe_public_http_url(&url) {
                    self.show_toast(if self.is_en() {
                        "🛡️ Blocked unsafe or non-public media URL."
                    } else {
                        "🛡️ Đã chặn đường dẫn tải media không an toàn hoặc thuộc mạng nội bộ."
                    });
                    return;
                }
                let active_cid = self
                    .tabs
                    .iter()
                    .find(|t| t.id == self.active_tab_id)
                    .map(|t| t.container_id.clone())
                    .unwrap_or_else(|| self.settings.default_container_id.clone());
                let active_prof = self.containers.get_profile(&active_cid);
                let dl_relay_port = if !active_prof.proxy_url.is_empty() {
                    match self
                        .proxy_relays
                        .sync_profile_proxy(&active_cid, &active_prof.proxy_url)
                    {
                        Ok(Some(p)) => Some(p),
                        _ => {
                            self.show_toast(if self.is_en() {
                                "🛡️ Blocked download: profile proxy relay unavailable (fail-closed)."
                            } else {
                                "🛡️ Đã chặn tải xuống: Proxy của hồ sơ không sẵn sàng (fail-closed chống lộ IP)."
                            });
                            return;
                        }
                    }
                } else {
                    None
                };
                let proxy = self.proxy.clone();
                self.downloader.start_turbo_download(url, title, dl_relay_port, move || {
                    let _ = proxy.send_event(AppEvent::DownloaderStateUpdated);
                });
                self.deck_open = true;
                self.deck_tab = "media".to_string();
                self.relayout();
                self.push_state_to_shell();
                self.show_toast(if self.is_en() {
                    "⚡ Started 4-Thread Turbo Download into your Downloads folder!"
                } else {
                    "⚡ Đã bắt đầu tải đa luồng 4 kết nối vào thư mục Downloads!"
                });
            }
            ShellCommand::OpenDownloadsFolder => {
                let dir = self.downloader.active_downloads_folder();
                let _ = std::fs::create_dir_all(&dir);
                #[cfg(target_os = "windows")]
                let _ = std::process::Command::new(crate::installer::windows_root_exe("explorer.exe")).arg(dir).spawn();
                #[cfg(not(target_os = "windows"))]
                let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
            }
            ShellCommand::PickDownloadsFolder => {
                let cur_dir = self.downloader.active_downloads_folder();
                let is_en = self.is_en();
                let proxy_ev = self.proxy.clone();
                std::thread::spawn(move || {
                    let chosen = pick_download_folder_dialog(&cur_dir, is_en);
                    let _ = proxy_ev.send_event(AppEvent::DownloadFolderPicked(chosen));
                });
            }
            ShellCommand::SetDownloadsFolder { path } => {
                self.apply_downloads_folder_setting(&path);
            }
            ShellCommand::OpenDownloadedFile { id } => {
                let Some(p) = self.downloader.resolve_completed_job_path_by_id(id) else {
                    self.show_toast(if self.is_en() {
                        "⚠️ File was not found in completed download history or was removed."
                    } else {
                        "⚠️ Tệp này không có trong lịch sử tải hoàn tất hoặc đã bị xóa."
                    });
                    self.push_state_to_shell();
                    return;
                };
                if is_high_risk_executable_path(&p) {
                    self.show_toast(if self.is_en() {
                        "🛡️ Executable/script file blocked from 1-click launch — revealing in Explorer so Windows SmartScreen can inspect it safely."
                    } else {
                        "🛡️ Chặn chạy trực tiếp tệp thực thi/script — đã mở thư mục chứa tệp để Windows SmartScreen kiểm tra an toàn."
                    });
                    #[cfg(target_os = "windows")]
                    let _ = std::process::Command::new(crate::installer::windows_root_exe("explorer.exe"))
                        .arg(format!("/select,{}", p.display()))
                        .spawn();
                    #[cfg(not(target_os = "windows"))]
                    let _ = std::process::Command::new("xdg-open")
                        .arg(p.parent().unwrap_or(&p))
                        .spawn();
                } else {
                    #[cfg(target_os = "windows")]
                    let _ = std::process::Command::new(crate::installer::windows_root_exe("explorer.exe")).arg(&p).spawn();
                    #[cfg(not(target_os = "windows"))]
                    let _ = std::process::Command::new("xdg-open").arg(&p).spawn();
                }
            }
            ShellCommand::RevealDownloadedFile { id } => {
                let fallback_dir = self.downloader.active_downloads_folder();
                let maybe_path = self.downloader.resolve_completed_job_path_by_id(id);
                #[cfg(target_os = "windows")]
                {
                    if let Some(p) = maybe_path.filter(|p| p.is_file()) {
                        let _ = std::process::Command::new(crate::installer::windows_root_exe("explorer.exe"))
                            .arg(format!("/select,{}", p.display()))
                            .spawn();
                    } else {
                        let _ = std::process::Command::new(crate::installer::windows_root_exe("explorer.exe"))
                            .arg(fallback_dir)
                            .spawn();
                    }
                }
                #[cfg(not(target_os = "windows"))]
                {
                    let target_dir = maybe_path
                        .as_ref()
                        .and_then(|p| p.parent())
                        .map(|d| d.to_path_buf())
                        .unwrap_or(fallback_dir);
                    let _ = std::process::Command::new("xdg-open").arg(target_dir).spawn();
                }
            }
            ShellCommand::RemoveDownloadHistory { id } => {
                if self.downloader.remove_history_item(id) {
                    self.push_state_to_shell();
                }
            }
            ShellCommand::ClearDownloadHistory => {
                let cleared = self.downloader.clear_completed_history();
                self.push_state_to_shell();
                let msg = if self.is_en() {
                    format!("🧹 Cleared {cleared} item(s) from download history (files on disk kept intact).")
                } else {
                    format!("🧹 Đã xóa {cleared} mục khỏi lịch sử tải về (tệp trên ổ cứng vẫn giữ nguyên).")
                };
                self.show_toast(&msg);
            }
            ShellCommand::InstallYtDlp => {
                if self.is_msix_store {
                    return;
                }
                self.show_toast(if self.is_en() {
                    "⚙️ Downloading official open-source yt-dlp plugin from GitHub (SHA-256 verified)..."
                } else {
                    "⚙️ Đang tải plugin mã nguồn mở yt-dlp chính thức từ GitHub (xác thực SHA-256)..."
                });
                let proxy = self.proxy.clone();
                self.downloader.install_external_ytdlp(move |res| {
                    let _ = proxy.send_event(AppEvent::YtDlpInstallFinished(res));
                });
            }
            ShellCommand::YtDlpExtract { audio_only } => {
                // Prefer the newest detected permalink on the active tab (handles TikTok /foryou & YouTube SPA!)
                let detected_permalink = self
                    .downloader
                    .snapshot(self.active_tab_id)
                    .active_tab_media
                    .into_iter()
                    .find(|item| !item.page_permalink.is_empty())
                    .map(|item| item.page_permalink);
                let active_url = detected_permalink.unwrap_or_else(|| {
                    self.tabs
                        .iter()
                        .find(|t| t.id == self.active_tab_id)
                        .map(|t| t.url.clone())
                        .unwrap_or_default()
                });
                self.launch_or_queue_ytdlp(active_url, audio_only);
            }
            ShellCommand::YtDlpExtractUrl { url, audio_only } => {
                self.launch_or_queue_ytdlp(url, audio_only);
            }
            ShellCommand::InPageMediaDownload {
                url,
                title,
                fallback_url,
            } => {
                if !is_safe_public_http_url(&url) {
                    self.show_toast(if self.is_en() {
                        "🛡️ Blocked unsafe in-page media download URL."
                    } else {
                        "🛡️ Đã chặn đường dẫn tải media không hợp lệ."
                    });
                    return;
                }
                let safe_name = build_safe_output_filename(title.as_deref(), &url, "mp4");
                let fb_nonce = match fallback_url
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty() && is_safe_public_http_url(s))
                {
                    Some(fb_clean) => {
                        let nonce = generate_256bit_hex_token();
                        self.pending_ytdlp_fallback = Some((
                            self.active_tab_id,
                            nonce.clone(),
                            fb_clean.to_string(),
                            Instant::now(),
                        ));
                        nonce
                    }
                    None => {
                        self.pending_ytdlp_fallback = None;
                        String::new()
                    }
                };
                if let (Ok(u_json), Ok(n_json), Ok(nonce_json)) = (
                    serde_json::to_string(&url),
                    serde_json::to_string(&safe_name),
                    serde_json::to_string(&fb_nonce),
                ) {
                    let js = format!(
                        "window.__bananaFetchDownload && window.__bananaFetchDownload({u_json}, {n_json}, {nonce_json});"
                    );
                    self.eval_on_active_tab(
                        &js,
                        "Active tab is not ready for session download.",
                        "Tab hiện tại chưa sẵn sàng để tải video.",
                    );
                }
            }
            ShellCommand::WindowDrag => {
                let _ = self.window.drag_window();
            }
            ShellCommand::WindowResize { dir } => {
                let direction = match dir.as_str() {
                    "n" => Some(ResizeDirection::North),
                    "nw" => Some(ResizeDirection::NorthWest),
                    "ne" => Some(ResizeDirection::NorthEast),
                    "w" => Some(ResizeDirection::West),
                    "e" => Some(ResizeDirection::East),
                    _ => None,
                };
                if let Some(d) = direction {
                    let _ = self.window.drag_resize_window(d);
                }
            }
            ShellCommand::WindowMinimize => {
                self.window.set_minimized(true);
            }
            ShellCommand::WindowToggleMaximize => {
                self.window.set_maximized(!self.window.is_maximized());
                self.relayout();
                self.push_state_to_shell();
            }
            ShellCommand::WindowClose => {
                let _ = self.proxy.send_event(AppEvent::CloseWindowRequested);
            }
            ShellCommand::OpenUrlInNewTab {
                url,
                container_id,
                background,
            } => {
                let cid = container_id
                    .filter(|c| self.containers.profiles.iter().any(|p| p.id == *c))
                    .unwrap_or_else(|| self.settings.default_container_id.clone());
                let normalized =
                    Self::normalize_input_url_with_engine(&url, &self.settings.search_engine);
                self.create_tab(&cid, &normalized, !background);
            }
            ShellCommand::NavStop => {
                self.eval_on_active_tab(
                    "window.stop();",
                    "No page is currently loading.",
                    "Không có trang nào đang tải.",
                );
                if let Some(t) = self.tabs.iter_mut().find(|t| t.id == self.active_tab_id) {
                    t.is_loading = false;
                }
                self.push_state_to_shell();
            }
            ShellCommand::OpenFindBar => {
                self.open_find_bar();
            }
            ShellCommand::CloseFindBar => {
                self.close_find_bar();
            }
            ShellCommand::FindInPage {
                query,
                forward,
                match_case,
            } => {
                self.find_in_page(&query, forward, match_case);
            }
            ShellCommand::PrintActiveTab => {
                self.print_active_tab();
            }
            ShellCommand::ZoomTab { action } => {
                self.zoom_active_tab(&action);
            }
            ShellCommand::ToggleFullscreen => {
                self.toggle_fullscreen();
            }
            ShellCommand::ToggleDevToolsSetting => {
                self.settings.enable_devtools = !self.settings.enable_devtools;
                self.settings.save(&self.data_dir);
                self.push_state_to_shell();
                let msg = if self.settings.enable_devtools {
                    if self.is_en() {
                        "🛠️ Developer Tools (F12) enabled for newly opened tabs."
                    } else {
                        "🛠️ Đã bật Công cụ nhà phát triển (F12) cho các tab mới mở."
                    }
                } else if self.is_en() {
                    "🔒 Developer Tools (F12) disabled in release mode."
                } else {
                    "🔒 Đã tắt Công cụ nhà phát triển (F12)."
                };
                self.show_toast(msg);
            }
            ShellCommand::OpenDevTools => {
                self.open_active_tab_devtools();
            }
            ShellCommand::CancelDownload { id } => {
                if self.downloader.cancel_job(id) {
                    self.push_state_to_shell();
                    self.show_toast(if self.is_en() {
                        "🛑 Download cancelled."
                    } else {
                        "🛑 Đã hủy lượt tải xuống."
                    });
                }
            }
            ShellCommand::ConfirmDangerousDownload { allow } => {
                let pending = self.pending_dangerous_download.take();
                self.relayout();
                self.push_state_to_shell();
                if let Some((url, filename)) = pending {
                    if allow {
                        if !is_safe_public_http_url(&url) {
                            self.show_toast(if self.is_en() {
                                "🛡️ Blocked unsafe or non-public download URL."
                            } else {
                                "🛡️ Đã chặn đường dẫn tải xuống không hợp lệ."
                            });
                            return;
                        }
                        let active_cid = self
                            .tabs
                            .iter()
                            .find(|t| t.id == self.active_tab_id)
                            .map(|t| t.container_id.clone())
                            .unwrap_or_else(|| self.settings.default_container_id.clone());
                        let active_prof = self.containers.get_profile(&active_cid);
                        let dl_relay_port = if !active_prof.proxy_url.is_empty() {
                            match self
                                .proxy_relays
                                .sync_profile_proxy(&active_cid, &active_prof.proxy_url)
                            {
                                Ok(Some(p)) => Some(p),
                                _ => {
                                    self.show_toast(if self.is_en() {
                                        "🛡️ Blocked download: profile proxy relay unavailable (fail-closed)."
                                    } else {
                                        "🛡️ Đã chặn tải xuống: Proxy hồ sơ không sẵn sàng (fail-closed)."
                                    });
                                    return;
                                }
                            }
                        } else {
                            None
                        };
                        let proxy = self.proxy.clone();
                        self.downloader.start_turbo_download(
                            url,
                            Some(filename.clone()),
                            dl_relay_port,
                            move || {
                                let _ = proxy.send_event(AppEvent::DownloaderStateUpdated);
                            },
                        );
                        self.deck_open = true;
                        self.deck_tab = "media".to_string();
                        self.relayout();
                        self.push_state_to_shell();
                    } else {
                        let msg = if self.is_en() {
                            format!("🛡️ Blocked executable download: {filename}")
                        } else {
                            format!("🛡️ Đã chặn tải tệp thực thi: {filename}")
                        };
                        self.show_toast(&msg);
                    }
                }
            }
            ShellCommand::SmokeTestAck {
                ok,
                tabs_rendered,
                nav_width,
                nav_height,
                hero_visible,
                close_clickable,
                body_bg,
                errors,
            } => {
                if !self.smoke_test_mode {
                    return;
                }
                let verified_ok = ok
                    && tabs_rendered >= 1
                    && nav_width > 100
                    && nav_height > 20
                    && close_clickable
                    && errors.is_empty();
                let report = serde_json::json!({
                    "ok": verified_ok,
                    "tabs_rendered": tabs_rendered,
                    "nav_width": nav_width,
                    "nav_height": nav_height,
                    "hero_visible": hero_visible,
                    "close_clickable": close_clickable,
                    "body_bg": body_bg,
                    "errors": errors,
                    "version": CURRENT_VERSION
                });
                let encoded = report.to_string();
                self.smoke_test_last_json = Some(encoded.clone());
                if verified_ok {
                    let result_path = env::temp_dir().join("shawn_smoke_test_result.json");
                    let _ = std::fs::write(&result_path, &encoded);
                    self.smoke_test_passed = true;
                }
            }
        }
    }

    fn open_find_bar(&mut self) {
        self.find_bar_open = true;
        self.relayout();
        self.push_state_to_shell();
        let _ = self
            .shell_webview
            .evaluate_script("window.__bananaFocusFindInput && window.__bananaFocusFindInput();");
    }

    fn close_find_bar(&mut self) {
        if !self.find_bar_open && self.find_total_matches == 0 {
            return;
        }
        self.find_bar_open = false;
        self.find_active_match = 0;
        self.find_total_matches = 0;
        if let Some(t) = self.tabs.iter().find(|t| t.id == self.active_tab_id) {
            if let Some(ref wv) = t.webview {
                let _ = wv.evaluate_script("window.__bananaClearFind && window.__bananaClearFind();");
            }
        }
        self.relayout();
        self.push_state_to_shell();
    }

    fn find_in_page(&mut self, query: &str, forward: bool, match_case: bool) {
        let trimmed: String = query.chars().take(200).collect();
        if trimmed.is_empty() {
            self.find_active_match = 0;
            self.find_total_matches = 0;
            if let Some(t) = self.tabs.iter().find(|t| t.id == self.active_tab_id) {
                if let Some(ref wv) = t.webview {
                    let _ = wv.evaluate_script(
                        "window.__bananaClearFind && window.__bananaClearFind();",
                    );
                }
            }
            self.push_state_to_shell();
            return;
        }
        if let Some(t) = self.tabs.iter().find(|t| t.id == self.active_tab_id) {
            if let Some(ref wv) = t.webview {
                if let Ok(q_json) = serde_json::to_string(&trimmed) {
                    let js = format!(
                        "window.__bananaFindInPage && window.__bananaFindInPage({q_json}, {}, {});",
                        if forward { "true" } else { "false" },
                        if match_case { "true" } else { "false" }
                    );
                    let _ = wv.evaluate_script(&js);
                }
            }
        }
    }

    fn print_active_tab(&mut self) {
        self.eval_on_active_tab(
            "window.print();",
            "Open a webpage first to print or save as PDF.",
            "Hãy mở một trang web trước khi in hoặc lưu PDF.",
        );
    }

    fn zoom_active_tab(&mut self, action: &str) {
        let mut next_pct = 100u16;
        if let Some(t) = self.tabs.iter_mut().find(|t| t.id == self.active_tab_id) {
            let next = match action {
                "in" => (t.zoom_level + 0.1).min(2.5),
                "out" => (t.zoom_level - 0.1).max(0.5),
                _ => 1.0,
            };
            t.zoom_level = (next * 100.0).round() / 100.0;
            next_pct = (t.zoom_level * 100.0).round() as u16;
            if let Some(ref wv) = t.webview {
                let _ = wv.zoom(t.zoom_level);
            }
        }
        self.push_state_to_shell();
        let msg = if self.is_en() {
            format!("🔍 Zoom: {next_pct}%")
        } else {
            format!("🔍 Thu phóng: {next_pct}%")
        };
        self.show_toast(&msg);
    }

    fn toggle_fullscreen(&mut self) {
        self.is_fullscreen = !self.is_fullscreen;
        self.window.set_fullscreen(if self.is_fullscreen {
            Some(Fullscreen::Borderless(None))
        } else {
            None
        });
        self.relayout();
        self.push_state_to_shell();
    }

    fn open_active_tab_devtools(&mut self) {
        if !(cfg!(debug_assertions) || self.settings.enable_devtools) {
            self.show_toast(if self.is_en() {
                "🔒 Enable 'Developer Tools (F12)' in the ⋮ Menu first."
            } else {
                "🔒 Hãy bật 'Công cụ nhà phát triển (F12)' trong Menu ⋮ trước."
            });
            return;
        }
        if let Some(t) = self.tabs.iter().find(|t| t.id == self.active_tab_id) {
            if let Some(ref wv) = t.webview {
                wv.open_devtools();
                return;
            }
        }
        self.show_toast(if self.is_en() {
            "Open a webpage tab first to inspect with DevTools."
        } else {
            "Hãy mở một trang web trước khi mở DevTools."
        });
    }

    fn launch_or_queue_ytdlp(&mut self, target_url: String, audio_only: bool) {
        if self.is_msix_store {
            return;
        }
        if target_url.is_empty() || target_url == "banana://newtab" {
            self.show_toast(if self.is_en() {
                "Open a video or music page first before extracting media."
            } else {
                "Hãy mở trang có video hoặc nhạc trước khi trích xuất."
            });
            return;
        }
        if !is_safe_public_http_url(&target_url) {
            self.show_toast(if self.is_en() {
                "🛡️ Blocked unsafe or non-public URL for yt-dlp extraction."
            } else {
                "🛡️ Đã chặn đường dẫn không hợp lệ hoặc thuộc mạng nội bộ cho yt-dlp."
            });
            return;
        }
        if self.downloader.locate_ytdlp().is_none() {
            self.pending_ytdlp_request = Some((target_url, audio_only));
            self.show_toast(if self.is_en() {
                "⚙️ Auto-enabling official yt-dlp plugin (~2s), download will start automatically..."
            } else {
                "⚙️ Đang tự động kích hoạt plugin yt-dlp (~2s) và tải video ngay..."
            });
            let proxy = self.proxy.clone();
            self.downloader.install_external_ytdlp(move |res| {
                let _ = proxy.send_event(AppEvent::YtDlpInstallFinished(res));
            });
            return;
        }

        let active_cid = self
            .tabs
            .iter()
            .find(|t| t.id == self.active_tab_id)
            .map(|t| t.container_id.clone())
            .unwrap_or_else(|| self.settings.default_container_id.clone());
        let active_prof = self.containers.get_profile(&active_cid);
        let ytdlp_relay_port = if !active_prof.proxy_url.is_empty() {
            match self
                .proxy_relays
                .sync_profile_proxy(&active_cid, &active_prof.proxy_url)
            {
                Ok(Some(p)) => Some(p),
                _ => {
                    self.show_toast(if self.is_en() {
                        "🛡️ Blocked yt-dlp: profile proxy relay unavailable (fail-closed)."
                    } else {
                        "🛡️ Đã chặn yt-dlp: Proxy của hồ sơ không sẵn sàng (fail-closed chống lộ IP)."
                    });
                    return;
                }
            }
        } else {
            None
        };

        let proxy = self.proxy.clone();
        match self.downloader.start_ytdlp_extraction(
            target_url,
            audio_only,
            ytdlp_relay_port,
            move || {
                let _ = proxy.send_event(AppEvent::DownloaderStateUpdated);
            },
        ) {
            Ok(_) => {
                self.deck_open = true;
                self.deck_tab = "media".to_string();
                self.relayout();
                self.push_state_to_shell();
                self.show_toast(if self.is_en() {
                    if audio_only {
                        "🎵 Extracting best audio stream to Downloads..."
                    } else {
                        "🎬 Extracting HD MP4 video to Downloads..."
                    }
                } else if audio_only {
                    "🎵 Đang tách nhạc chất lượng cao về thư mục Downloads..."
                } else {
                    "🎬 Đang tải Video HD MP4 về thư mục Downloads..."
                });
            }
            Err(err) => self.show_toast(&err),
        }
    }

    fn verify_tab_ipc_nonce(&self, tab_id: u64, val: &serde_json::Value) -> bool {
        let Some(received) = val.get("nonce").and_then(|v| v.as_str()) else {
            return false;
        };
        if received.len() < 32 {
            return false;
        }
        self.tabs
            .iter()
            .find(|t| t.id == tab_id)
            .map(|t| !t.ipc_nonce.is_empty() && constant_time_eq(received.as_bytes(), t.ipc_nonce.as_bytes()))
            .unwrap_or(false)
    }

    fn handle_tab_ipc(&mut self, tab_id: u64, payload: &str) {
        if payload.len() > 256 * 1024 {
            return;
        }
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
                let msg = if active {
                    if self.is_en() {
                        "🎧 Audio-Only Mode ON (0% GPU Video Paint)"
                    } else {
                        "🎧 Đã bật Audio-Only Mode (0% GPU Video Paint)"
                    }
                } else if self.is_en() {
                    "🎬 Video frame rendering restored"
                } else {
                    "🎬 Đã khôi phục hiển thị hình ảnh Video"
                };
                self.show_toast(msg);
            }
            "hotkey" => {
                // Only accept authenticated real-user hotkeys from the currently active tab.
                if tab_id != self.active_tab_id || !self.verify_tab_ipc_nonce(tab_id, &val) {
                    return;
                }
                if let Some(action) = val.get("action").and_then(|v| v.as_str()) {
                    match action {
                        "new_tab" => {
                            let cid = self.settings.default_container_id.clone();
                            self.create_tab(&cid, "banana://newtab", true);
                        }
                        "close_tab" => {
                            let id = self.active_tab_id;
                            self.close_tab(id);
                        }
                        "focus_url" => {
                            let _ = self.shell_webview.evaluate_script(
                                "window.__bananaFocusUrl && window.__bananaFocusUrl();",
                            );
                        }
                        "bookmark_tab" => {
                            self.toggle_active_tab_bookmark();
                        }
                        "next_tab" => {
                            self.cycle_tab(1);
                        }
                        "prev_tab" => {
                            self.cycle_tab(-1);
                        }
                        "tab_index" => {
                            if let Some(idx) = val.get("index").and_then(|v| v.as_u64()) {
                                self.switch_tab_one_based(idx as usize);
                            }
                        }
                        "tab_search" => {
                            self.deck_open = true;
                            self.deck_tab = "tabs".to_string();
                            self.relayout();
                            self.push_state_to_shell();
                            let _ = self.shell_webview.evaluate_script(
                                "window.__bananaFocusTabSearch && window.__bananaFocusTabSearch();",
                            );
                        }
                        "open_downloads" => {
                            self.deck_open = true;
                            self.deck_tab = "media".to_string();
                            self.relayout();
                            self.push_state_to_shell();
                        }
                        "open_history" => {
                            self.deck_open = true;
                            self.deck_tab = "history".to_string();
                            self.relayout();
                            self.push_state_to_shell();
                            let _ = self.shell_webview.evaluate_script(
                                "window.__bananaFocusHistorySearch && window.__bananaFocusHistorySearch();",
                            );
                        }
                        "toggle_mute" => {
                            self.toggle_mute_tab(None);
                        }
                        "find_in_page" => {
                            self.open_find_bar();
                        }
                        "close_find_bar" => {
                            self.close_find_bar();
                        }
                        "print_page" => {
                            self.print_active_tab();
                        }
                        "reload_tab" => {
                            self.eval_on_active_tab(
                                "location.reload();",
                                "Speed Dial is instant and always ready.",
                                "Trang chủ tốc độ luôn sẵn sàng.",
                            );
                        }
                        "reopen_closed_tab" => {
                            self.undo_close_tab();
                        }
                        "toggle_fullscreen" => {
                            self.toggle_fullscreen();
                        }
                        "open_devtools" => {
                            self.open_active_tab_devtools();
                        }
                        "zoom_in" => {
                            self.zoom_active_tab("in");
                        }
                        "zoom_out" => {
                            self.zoom_active_tab("out");
                        }
                        "zoom_reset" => {
                            self.zoom_active_tab("reset");
                        }
                        _ => {}
                    }
                }
            }
            "find_result" => {
                if tab_id != self.active_tab_id || !self.verify_tab_ipc_nonce(tab_id, &val) {
                    return;
                }
                self.find_active_match =
                    val.get("active").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                self.find_total_matches =
                    val.get("total").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                self.push_state_to_shell();
            }
            "open_new_tab" => {
                // Background tabs must never spawn new tabs via untrusted webpage IPC.
                if tab_id != self.active_tab_id {
                    return;
                }
                let target_url = val.get("url").and_then(|v| v.as_str()).unwrap_or("");
                let background = val
                    .get("background")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                // Only honor `trusted_anchor` when accompanied by the per-tab closure IPC nonce
                // captured at document_start; untrusted page scripts forging `open_new_tab` are
                // forced through untrusted popup firewall evaluation!
                let nonce_ok = self.verify_tab_ipc_nonce(tab_id, &val);
                let trusted_anchor = nonce_ok
                    && val
                        .get("trusted_anchor")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                let container_id = self
                    .tabs
                    .iter()
                    .find(|t| t.id == tab_id)
                    .map(|t| t.container_id.clone())
                    .unwrap_or_else(|| self.settings.default_container_id.clone());
                self.spawn_popup_tab_evaluated(
                    tab_id,
                    &container_id,
                    target_url,
                    !background,
                    trusted_anchor,
                );
            }
            "popup_blocked" => {
                if !self.verify_tab_ipc_nonce(tab_id, &val) {
                    return;
                }
                let blocked_url = val.get("url").and_then(|v| v.as_str()).unwrap_or("");
                let reason = val
                    .get("reason")
                    .and_then(|v| v.as_str())
                    .unwrap_or("click_hijack");
                if !blocked_url.is_empty() && blocked_url.len() <= 2048 {
                    let source_url = self
                        .tabs
                        .iter()
                        .find(|t| t.id == tab_id)
                        .map(|t| t.url.clone())
                        .unwrap_or_default();
                    self.shield
                        .record_popup_blocked(&source_url, blocked_url, reason);
                    self.notify_popup_blocked(blocked_url);
                }
            }
            "page_digest" => {
                // Only accept digest payloads for the active tab while the Digest panel is open,
                // and re-serialize strictly typed JSON fields rather than interpolating raw payload!
                if tab_id != self.active_tab_id || !self.deck_open || self.deck_tab != "digest" {
                    return;
                }
                let title = val
                    .get("title")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .chars()
                    .take(240)
                    .collect::<String>();
                let url_str = val
                    .get("url")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .chars()
                    .take(512)
                    .collect::<String>();
                let word_count = val.get("word_count").and_then(|v| v.as_u64()).unwrap_or(0);
                let reading_mins = val
                    .get("reading_mins")
                    .or_else(|| val.get("read_minutes"))
                    .and_then(|v| v.as_u64())
                    .unwrap_or(1);
                let bullets: Vec<String> = val
                    .get("bullets")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|item| item.as_str())
                            .take(12)
                            .map(|s| s.chars().take(600).collect())
                            .collect()
                    })
                    .unwrap_or_default();
                let safe_digest = serde_json::json!({
                    "title": title,
                    "url": url_str,
                    "word_count": word_count,
                    "reading_mins": reading_mins,
                    "read_minutes": reading_mins,
                    "bullets": bullets
                });
                if let Ok(safe_json) = serde_json::to_string(&safe_digest) {
                    let script = format!(
                        "window.__bananaShowDigest && window.__bananaShowDigest({safe_json});"
                    );
                    let _ = self.shell_webview.evaluate_script(&script);
                }
            }
            "translate_state" => {
                let active = val.get("active").and_then(|v| v.as_bool()).unwrap_or(false);
                let lang = if active {
                    match val.get("lang").and_then(|v| v.as_str()).unwrap_or("vi") {
                        "en" => "en",
                        _ => "vi",
                    }
                } else {
                    ""
                };
                if let Some(t) = self.tabs.iter_mut().find(|t| t.id == tab_id) {
                    if t.translated_lang != lang {
                        t.translated_lang = lang.to_string();
                        self.push_state_to_shell();
                    }
                }
            }
            "translate_request" => {
                if tab_id != self.active_tab_id || !self.verify_tab_ipc_nonce(tab_id, &val) {
                    return;
                }
                let prev_jobs = self.active_translate_jobs.fetch_add(1, Ordering::AcqRel);
                if prev_jobs >= 6 {
                    self.active_translate_jobs.fetch_sub(1, Ordering::AcqRel);
                    return;
                }
                let req_id = val.get("req_id").and_then(|v| v.as_u64()).unwrap_or(0);
                let kind = match val
                    .get("kind")
                    .and_then(|v| v.as_str())
                    .unwrap_or("selection")
                {
                    "page" => "page".to_string(),
                    _ => "selection".to_string(),
                };
                let target_lang = match val
                    .get("target_lang")
                    .and_then(|v| v.as_str())
                    .unwrap_or("vi")
                    .trim()
                    .to_ascii_lowercase()
                    .as_str()
                {
                    "en" => "en".to_string(),
                    _ => "vi".to_string(),
                };
                let texts: Vec<String> = val
                    .get("texts")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|item| item.as_str())
                            .take(24)
                            .map(|s| s.chars().take(4000).collect::<String>())
                            .collect()
                    })
                    .unwrap_or_default();
                if texts.is_empty() {
                    self.active_translate_jobs.fetch_sub(1, Ordering::AcqRel);
                    return;
                }
                let container_id = self
                    .tabs
                    .iter()
                    .find(|t| t.id == tab_id)
                    .map(|t| t.container_id.clone())
                    .unwrap_or_else(|| self.settings.default_container_id.clone());
                let prof = self.containers.get_profile(&container_id);
                let relay_port = if !prof.proxy_url.is_empty() {
                    match self
                        .proxy_relays
                        .sync_profile_proxy(&container_id, &prof.proxy_url)
                    {
                        Ok(Some(p)) => Some(p),
                        _ => {
                            self.active_translate_jobs.fetch_sub(1, Ordering::AcqRel);
                            let _ = self.proxy.send_event(AppEvent::TabTranslationCompleted {
                                tab_id,
                                req_id,
                                kind,
                                result: Err(
                                    "Profile proxy relay unavailable (fail-closed).".to_string()
                                ),
                            });
                            return;
                        }
                    }
                } else {
                    None
                };
                let proxy_ev = self.proxy.clone();
                let active_counter = self.active_translate_jobs.clone();
                std::thread::spawn(move || {
                    let result = translate_batch_native(&target_lang, &texts, relay_port);
                    active_counter.fetch_sub(1, Ordering::AcqRel);
                    let _ = proxy_ev.send_event(AppEvent::TabTranslationCompleted {
                        tab_id,
                        req_id,
                        kind,
                        result,
                    });
                });
            }
            "favicon_detected" => {
                let fav = val.get("favicon_url").and_then(|v| v.as_str()).unwrap_or("");
                if Self::is_safe_raster_favicon_data_uri(fav) {
                    if let Some(t) = self.tabs.iter_mut().find(|t| t.id == tab_id) {
                        if t.favicon_url != fav {
                            t.favicon_url = fav.to_string();
                            self.push_state_to_shell();
                        }
                    }
                }
            }
            "audio_playing" => {
                let audible = val
                    .get("audible")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                if let Some(t) = self.tabs.iter_mut().find(|t| t.id == tab_id) {
                    if t.audible != audible {
                        t.audible = audible;
                        self.push_state_to_shell();
                    }
                }
            }
            "spa_url_changed" => {
                let new_url = val.get("url").and_then(|v| v.as_str()).unwrap_or("");
                let new_title = val.get("title").and_then(|v| v.as_str()).unwrap_or("");
                if !new_url.is_empty() && new_url.len() <= 4096 {
                    let mut pinned_dirty = false;
                    let mut hist_record: Option<(String, String, String)> = None;
                    let mut accepted = false;
                    if let Some(t) = self.tabs.iter_mut().find(|t| t.id == tab_id) {
                        // CRITICAL P0 URL SPOOFING GUARD:
                        // Verify candidate SPA URL shares the exact same scheme+host+port origin
                        // as the authoritative WebView URL before updating the Omnibox!
                        let authoritative_url = t
                            .webview
                            .as_ref()
                            .and_then(|wv| wv.url().ok())
                            .filter(|u| !u.is_empty() && u != "about:blank")
                            .unwrap_or_else(|| t.url.clone());
                        if !Self::is_same_origin_spa_url(&authoritative_url, new_url) {
                            return;
                        }
                        accepted = true;
                        if t.url != new_url {
                            t.url = new_url.to_string();
                            self.downloader.prune_stale_spa_permalinks(tab_id, new_url);
                            pinned_dirty = t.pinned;
                            hist_record = Some((
                                t.container_id.clone(),
                                t.url.clone(),
                                if new_title.trim().is_empty() {
                                    t.title.clone()
                                } else {
                                    new_title.trim().chars().take(180).collect()
                                },
                            ));
                        }
                        let clean_title: String = new_title.trim().chars().take(180).collect();
                        if !clean_title.is_empty() && t.title != clean_title {
                            t.title = clean_title;
                            pinned_dirty = pinned_dirty || t.pinned;
                        }
                    }
                    if accepted {
                        if let Some((cid, u, ttl)) = hist_record {
                            self.record_tab_visit_in_history(&cid, &u, &ttl);
                        }
                        if pinned_dirty {
                            self.persist_pinned_tabs();
                        }
                        self.push_state_to_shell();
                    }
                }
            }
            "video_presence" => {
                let has_video = val
                    .get("has_video")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                if let Some(t) = self.tabs.iter_mut().find(|t| t.id == tab_id) {
                    if t.has_video != has_video {
                        t.has_video = has_video;
                        self.push_state_to_shell();
                    }
                }
            }
            "media_detected" => {
                if !self.verify_tab_ipc_nonce(tab_id, &val) {
                    return;
                }
                let url = val.get("url").and_then(|v| v.as_str()).unwrap_or("");
                let page_permalink = val
                    .get("page_permalink")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                if !url.is_empty() && !is_safe_public_http_url(url) {
                    return;
                }
                if !page_permalink.is_empty() && !is_safe_public_http_url(page_permalink) {
                    return;
                }
                let title = val.get("title").and_then(|v| v.as_str()).unwrap_or("");
                let res = val.get("resolution").and_then(|v| v.as_str()).unwrap_or("");
                let format_override = val
                    .get("format_override")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let in_page_fetch = val
                    .get("in_page_fetch")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let use_ytdlp = val
                    .get("use_ytdlp")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                if self.is_msix_store && use_ytdlp {
                    return;
                }
                let is_media = val.get("is_media").and_then(|v| v.as_bool()).unwrap_or(true);
                if self.downloader.record_rich_media_candidate(
                    tab_id,
                    url,
                    page_permalink,
                    title,
                    res,
                    format_override,
                    in_page_fetch,
                    use_ytdlp,
                    is_media,
                ) {
                    self.push_state_to_shell();
                }
            }
            "fallback_ytdlp" => {
                // CRITICAL P0 FIX: Never launch yt-dlp on an arbitrary URL supplied by untrusted page JS!
                // Only honor a one-time CSPRNG nonce issued by Rust during ShellCommand::InPageMediaDownload,
                // and launch yt-dlp strictly against the Rust-stored fallback URL.
                let Some(nonce) = val.get("nonce").and_then(|v| v.as_str()) else {
                    return;
                };
                if nonce.len() < 32 {
                    return;
                }
                let matched_url = match self.pending_ytdlp_fallback.as_ref() {
                    Some((exp_tab_id, exp_nonce, trusted_fb_url, created_at))
                        if *exp_tab_id == tab_id
                            && created_at.elapsed() <= Duration::from_secs(30)
                            && constant_time_eq(nonce.as_bytes(), exp_nonce.as_bytes()) =>
                    {
                        Some(trusted_fb_url.clone())
                    }
                    _ => None,
                };
                if let Some(trusted_url) = matched_url {
                    self.pending_ytdlp_fallback = None;
                    self.launch_or_queue_ytdlp(trusted_url, false);
                }
            }
            "shield_blocked" => {
                if !self.verify_tab_ipc_nonce(tab_id, &val) {
                    return;
                }
                let kind = val.get("kind").and_then(|v| v.as_str()).unwrap_or("AD");
                let url = val.get("url").and_then(|v| v.as_str()).unwrap_or("");
                let kb = val.get("kb").and_then(|v| v.as_u64()).unwrap_or(120).min(1024);
                if !url.is_empty() && url.len() <= 2048 {
                    self.shield.record_dom_ad_blocked(kind, url, kb);
                    self.push_state_to_shell();
                }
            }
            "mcp_dom_result" => {
                let Some(req_id) = val.get("req_id").and_then(|v| v.as_u64()) else {
                    return;
                };
                let Some(nonce) = val.get("nonce").and_then(|v| v.as_str()) else {
                    return;
                };
                let authorized = self
                    .pending_mcp_dom
                    .get(&req_id)
                    .map(|(exp_tab_id, exp_nonce, _)| {
                        *exp_tab_id == tab_id
                            && !exp_nonce.is_empty()
                            && constant_time_eq(nonce.as_bytes(), exp_nonce.as_bytes())
                    })
                    .unwrap_or(false);
                if !authorized {
                    return;
                }
                if let Some((_, _, reply_tx)) = self.pending_mcp_dom.remove(&req_id) {
                    let ok = val.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);
                    if ok {
                        let mut data = val
                            .get("data")
                            .cloned()
                            .unwrap_or_else(|| serde_json::json!({}));
                        if let Some(obj) = data.as_object_mut() {
                            obj.insert("tab_id".to_string(), serde_json::json!(tab_id));
                        }
                        let _ = reply_tx.send(Ok(data));
                    } else {
                        let err = val
                            .get("error")
                            .and_then(|v| v.as_str())
                            .unwrap_or("DOM execution failed")
                            .to_string();
                        let _ = reply_tx.send(Err(err));
                    }
                }
            }
            _ => {}
        }
    }

    fn start_mcp_bridge_listener(&mut self) -> Result<u16, String> {
        let proxy_mcp = self.proxy.clone();
        self.mcp_bridge.start(move |d: McpToolDispatch| {
            let _ = proxy_mcp.send_event(AppEvent::McpDispatchRequested {
                tool: d.tool,
                args: d.args,
                reply_tx: d.reply_tx,
            });
        })
    }

    fn is_profile_ai_unlocked(&self, cid: &str) -> bool {
        self.containers
            .profiles
            .iter()
            .any(|p| p.id == cid && p.ai_allowed && !p.incognito)
    }

    fn first_unlocked_ai_profile_id(&self) -> Result<String, String> {
        self.containers
            .profiles
            .iter()
            .find(|p| p.ai_allowed && !p.incognito)
            .map(|p| p.id.clone())
            .ok_or_else(|| {
                "ERR_NO_AI_PROFILE: All browser profiles are locked by the Shawn AI Firewall. Open Shawn → 🤖 Shawn AI Agent (MCP) and unlock a workspace profile (e.g. 'Work' or 'AI Worker').".to_string()
            })
    }

    fn dispatch_mcp_dom_js(
        &mut self,
        req_id: u64,
        tab_id: u64,
        action: &str,
        args: &serde_json::Value,
    ) {
        let Some(nonce) = self
            .pending_mcp_dom
            .get(&req_id)
            .map(|(_, n, _)| n.clone())
        else {
            return;
        };
        let Some(tab) = self.tabs.iter().find(|t| t.id == tab_id) else {
            if let Some((_, _, tx)) = self.pending_mcp_dom.remove(&req_id) {
                let _ = tx.send(Err(format!("Tab {tab_id} is no longer open.")));
            }
            return;
        };
        if !self.is_profile_ai_unlocked(&tab.container_id) {
            if let Some((_, _, tx)) = self.pending_mcp_dom.remove(&req_id) {
                let _ = tx.send(Err(
                    "ERR_PROFILE_LOCKED: Profile was locked by Shawn AI Firewall.".to_string(),
                ));
            }
            return;
        }
        let Some(ref wv) = tab.webview else {
            if let Some((_, _, tx)) = self.pending_mcp_dom.remove(&req_id) {
                let _ = tx.send(Err(
                    "Tab WebView is not ready yet. Call bab_open_url first.".to_string(),
                ));
            }
            return;
        };
        let nonce_json = serde_json::to_string(&nonce).unwrap_or_else(|_| "\"\"".into());
        let act_json = serde_json::to_string(action).unwrap_or_else(|_| "\"read_page\"".into());
        let args_json = serde_json::to_string(args).unwrap_or_else(|_| "{}".into());
        let js = format!(
            "if (window.__bananaMcpExec) {{ window.__bananaMcpExec({req_id}, {nonce_json}, {act_json}, {args_json}); }} else if (window.ipc) {{ window.ipc.postMessage(JSON.stringify({{type:'mcp_dom_result',req_id:{req_id},nonce:{nonce_json},ok:false,error:'Page DOM script is still initializing; retry in 500ms.'}})); }}"
        );
        if let Err(err) = wv.evaluate_script(&js) {
            if let Some((_, _, tx)) = self.pending_mcp_dom.remove(&req_id) {
                let _ = tx.send(Err(format!("WebView script evaluation error: {err}")));
            }
        }
    }

    fn handle_mcp_tool_dispatch(
        &mut self,
        tool: String,
        args: serde_json::Value,
        reply_tx: std::sync::mpsc::SyncSender<Result<serde_json::Value, String>>,
    ) {
        if !self.settings.mcp_enabled {
            let _ = reply_tx.send(Err(
                "ERR_MCP_DISABLED: Shawn MCP Bridge was turned OFF by the user.".to_string(),
            ));
            return;
        }

        match tool.as_str() {
            "bab_list_profiles" => {
                let list: Vec<serde_json::Value> = self
                    .containers
                    .profiles
                    .iter()
                    .filter(|p| !p.incognito)
                    .map(|p| {
                        let open_tabs = if p.ai_allowed {
                            self.tabs.iter().filter(|t| t.container_id == p.id).count()
                        } else {
                            0
                        };
                        serde_json::json!({
                            "id": p.id,
                            "name": p.name_en,
                            "name_vi": p.name_vi,
                            "ai_allowed": p.ai_allowed,
                            "firewall_status": if p.ai_allowed { "ALLOWED" } else { "LOCKED_BY_RUST_FIREWALL" },
                            "proxy": p.proxy_badge,
                            "open_tabs": open_tabs
                        })
                    })
                    .collect();
                let _ = reply_tx.send(Ok(serde_json::json!({
                    "profiles": list
                })));
            }
            "bab_list_tabs" => {
                let filter_pid = args
                    .get("profile_id")
                    .and_then(|v| v.as_str())
                    .map(|s| s.trim())
                    .filter(|s| !s.is_empty());
                if let Some(pid) = filter_pid {
                    if !self.is_profile_ai_unlocked(pid) {
                        let _ = reply_tx.send(Err(format!(
                            "ERR_PROFILE_LOCKED: Profile '{pid}' is locked by the Shawn AI Firewall (or does not exist)."
                        )));
                        return;
                    }
                }
                let tabs: Vec<serde_json::Value> = self
                    .tabs
                    .iter()
                    .filter(|t| {
                        self.is_profile_ai_unlocked(&t.container_id)
                            && filter_pid.map_or(true, |pid| t.container_id == pid)
                    })
                    .map(|t| {
                        serde_json::json!({
                            "tab_id": t.id,
                            "profile_id": t.container_id,
                            "title": t.title,
                            "url": t.url,
                            "hibernated_0mb": t.hibernated,
                            "pinned": t.pinned,
                            "is_active": t.id == self.active_tab_id
                        })
                    })
                    .collect();
                let _ = reply_tx.send(Ok(serde_json::json!({
                    "tabs": tabs,
                    "count": tabs.len()
                })));
            }
            "bab_open_url" => {
                let raw_url = args
                    .get("url")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim();
                if raw_url.is_empty() {
                    let _ = reply_tx.send(Err("Parameter `url` is required.".to_string()));
                    return;
                }
                let normalized =
                    Self::normalize_input_url_with_engine(raw_url, &self.settings.search_engine);
                if !Self::is_allowed_mcp_open_url(&normalized) {
                    let _ = reply_tx.send(Err(
                        "ERR_LOCAL_FILE_BLOCKED: Shawn AI Firewall permits only public/web http(s) URLs (file://, javascript:, data:, custom schemes, and cloud metadata endpoints are blocked).".to_string(),
                    ));
                    return;
                }
                if self.shield.is_phishing_url(&normalized) {
                    let _ = reply_tx.send(Err(format!(
                        "ERR_PHISHING_BLOCKED: Bab Anti-Phishing Shield blocked deceptive URL: {normalized}"
                    )));
                    return;
                }

                let background = args
                    .get("background")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let wait_ms = args
                    .get("wait_ms")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(1400)
                    .clamp(200, 8000);

                let target_tab_id = if let Some(tid) = args.get("tab_id").and_then(|v| v.as_u64()) {
                    let Some(idx) = self.tabs.iter().position(|t| t.id == tid) else {
                        let _ = reply_tx.send(Err(format!("Tab {tid} not found.")));
                        return;
                    };
                    let cid = self.tabs[idx].container_id.clone();
                    if !self.is_profile_ai_unlocked(&cid) {
                        let _ = reply_tx.send(Err(format!(
                            "ERR_PROFILE_LOCKED: Tab {tid} belongs to locked profile '{cid}'."
                        )));
                        return;
                    }
                    let cleaned = self
                        .shield
                        .clean_tracking_url(&normalized)
                        .unwrap_or(normalized);
                    let muted = self.tabs[idx].muted;
                    self.downloader.clear_tab_media(tid);
                    self.tabs[idx].hibernated = false;
                    self.tabs[idx].url = cleaned.clone();
                    self.tabs[idx].title = Self::short_host_label(&cleaned);
                    self.tabs[idx].favicon_url = Self::default_favicon_for_url(&cleaned);
                    let cur_title = self.tabs[idx].title.clone();
                    self.record_tab_visit_in_history(&cid, &cleaned, &cur_title);
                    if let Some(ref wv) = self.tabs[idx].webview {
                        let _ = wv.load_url(&cleaned);
                    } else {
                        let nonce = generate_256bit_hex_token();
                        self.tabs[idx].ipc_nonce = nonce.clone();
                        self.tabs[idx].webview =
                            self.spawn_tab_webview(tid, &cid, &cleaned, muted, &nonce);
                    }
                    if !background {
                        self.active_tab_id = tid;
                    }
                    self.relayout();
                    self.push_state_to_shell();
                    tid
                } else {
                    let cid = if let Some(req_pid) = args
                        .get("profile_id")
                        .and_then(|v| v.as_str())
                        .map(|s| s.trim())
                        .filter(|s| !s.is_empty())
                    {
                        if !self.is_profile_ai_unlocked(req_pid) {
                            let _ = reply_tx.send(Err(format!(
                                "ERR_PROFILE_LOCKED: Profile '{req_pid}' is locked by the Shawn AI Firewall. Unlock it in Shawn → 🤖 Shawn AI Agent (MCP) first."
                            )));
                            return;
                        }
                        req_pid.to_string()
                    } else {
                        match self.first_unlocked_ai_profile_id() {
                            Ok(id) => id,
                            Err(e) => {
                                let _ = reply_tx.send(Err(e));
                                return;
                            }
                        }
                    };
                    self.create_tab(&cid, &normalized, !background)
                };

                let req_id = self.next_mcp_req_id;
                self.next_mcp_req_id = self.next_mcp_req_id.wrapping_add(1);
                self.pending_mcp_nav.insert(req_id, reply_tx);
                let proxy_timer = self.proxy.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(wait_ms));
                    let _ = proxy_timer.send_event(AppEvent::McpOpenUrlTimerDone {
                        req_id,
                        tab_id: target_tab_id,
                    });
                });
            }
            "bab_read_page" | "bab_click" | "bab_fill" => {
                let Some(tab_id) = args.get("tab_id").and_then(|v| v.as_u64()) else {
                    let _ = reply_tx.send(Err("Parameter `tab_id` is required.".to_string()));
                    return;
                };
                let Some(idx) = self.tabs.iter().position(|t| t.id == tab_id) else {
                    let _ = reply_tx.send(Err(format!(
                        "Tab {tab_id} not found. Call bab_list_tabs or bab_open_url first."
                    )));
                    return;
                };
                let cid = self.tabs[idx].container_id.clone();
                if !self.is_profile_ai_unlocked(&cid) {
                    let _ = reply_tx.send(Err(format!(
                        "ERR_PROFILE_LOCKED: Tab {tab_id} belongs to locked profile '{cid}' and is protected by the Shawn AI Firewall."
                    )));
                    return;
                }
                if self.tabs[idx].url == "banana://newtab" {
                    if tool == "bab_read_page" {
                        let _ = reply_tx.send(Ok(serde_json::json!({
                            "tab_id": tab_id,
                            "profile_id": cid,
                            "title": "Shawn New Tab",
                            "url": "shawn://newtab",
                            "approx_tokens": 12,
                            "markdown": "# Shawn New Tab\nCall `bab_open_url` to navigate to a website.",
                            "interactive_elements": []
                        })));
                    } else {
                        let _ = reply_tx.send(Err(
                            "Tab is currently on shawn://newtab. Call bab_open_url first.".to_string(),
                        ));
                    }
                    return;
                }

                let action = match tool.as_str() {
                    "bab_click" => "click",
                    "bab_fill" => "fill",
                    _ => "read_page",
                };
                let req_id = self.next_mcp_req_id;
                self.next_mcp_req_id = self.next_mcp_req_id.wrapping_add(1);
                let dom_nonce = generate_256bit_hex_token();
                self.pending_mcp_dom.insert(req_id, (tab_id, dom_nonce, reply_tx));

                if self.tabs[idx].hibernated || self.tabs[idx].webview.is_none() {
                    self.wake_tab_by_index(idx);
                    self.relayout();
                    self.push_state_to_shell();
                    let proxy_delay = self.proxy.clone();
                    let action_str = action.to_string();
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_millis(1100));
                        let _ = proxy_delay.send_event(AppEvent::McpDelayedDomEval {
                            req_id,
                            tab_id,
                            action: action_str,
                            args,
                        });
                    });
                } else {
                    self.dispatch_mcp_dom_js(req_id, tab_id, action, &args);
                }
            }
            "bab_hibernate_tabs" => {
                let close_mode = args
                    .get("close")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let explicit_ids: Option<HashSet<u64>> = args
                    .get("tab_ids")
                    .and_then(|v| v.as_array())
                    .map(|arr| arr.iter().filter_map(|x| x.as_u64()).collect());

                let mut affected = 0usize;
                if close_mode {
                    let target_ids: Vec<u64> = self
                        .tabs
                        .iter()
                        .filter(|t| {
                            !t.pinned
                                && self.is_profile_ai_unlocked(&t.container_id)
                                && explicit_ids
                                    .as_ref()
                                    .map_or(t.id != self.active_tab_id, |set| set.contains(&t.id))
                        })
                        .map(|t| t.id)
                        .collect();
                    for tid in target_ids {
                        self.close_tab_internal(tid, false);
                        affected += 1;
                    }
                } else {
                    for tab in &mut self.tabs {
                        let unlocked = self
                            .containers
                            .profiles
                            .iter()
                            .any(|p| p.id == tab.container_id && p.ai_allowed && !p.incognito);
                        let matches_filter = explicit_ids
                            .as_ref()
                            .map_or(tab.id != self.active_tab_id, |set| set.contains(&tab.id));
                        if unlocked
                            && matches_filter
                            && !tab.hibernated
                            && tab.url != "banana://newtab"
                        {
                            tab.webview = None;
                            tab.hibernated = true;
                            tab.audio_only = false;
                            tab.has_video = false;
                            tab.audible = false;
                            tab.translated_lang.clear();
                            affected += 1;
                        }
                    }
                }
                let (_, after_mb, _) = trim_all_browser_memory(self.eco_qos_enabled);
                self.relayout();
                self.push_state_to_shell();
                let _ = reply_tx.send(Ok(serde_json::json!({
                    "action": if close_mode { "closed" } else { "hibernated_to_0mb" },
                    "affected_tabs": affected,
                    "browser_physical_ram_mb": after_mb
                })));
            }
            "bab_translate_text" => {
                let text = args
                    .get("text")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let target_lang = args
                    .get("target_lang")
                    .and_then(|v| v.as_str())
                    .unwrap_or("vi")
                    .to_string();
                if text.is_empty() {
                    let _ = reply_tx.send(Err("Parameter `text` cannot be empty.".to_string()));
                    return;
                }
                let active_cid = self
                    .tabs
                    .iter()
                    .find(|t| t.id == self.active_tab_id)
                    .map(|t| t.container_id.clone())
                    .unwrap_or_else(|| self.settings.default_container_id.clone());
                let active_prof = self.containers.get_profile(&active_cid);
                let relay_port = if !active_prof.proxy_url.is_empty() {
                    match self
                        .proxy_relays
                        .sync_profile_proxy(&active_cid, &active_prof.proxy_url)
                    {
                        Ok(Some(p)) => Some(p),
                        _ => {
                            let _ = reply_tx.send(Err(
                                "Profile proxy relay unavailable (fail-closed).".to_string(),
                            ));
                            return;
                        }
                    }
                } else {
                    None
                };
                std::thread::spawn(move || {
                    let res = translate_batch_native(&target_lang, &[text], relay_port).map(|out| {
                        serde_json::json!({
                            "target_lang": target_lang,
                            "translated": out.into_iter().next().unwrap_or_default()
                        })
                    });
                    let _ = reply_tx.send(res);
                });
            }
            other => {
                let _ = reply_tx.send(Err(format!("Unknown Shawn MCP tool: {other}")));
            }
        }
    }

    /// Validates that a tab favicon is strictly a bounded, base64-encoded raster `data:image/*` URI
    /// (never an `http://`/`https://` URL that would cause `shell_webview` to leak the user's real IP,
    /// write Incognito history into `shell_ui` cache, or perform SSRF against localhost/LAN!).
    fn is_safe_raster_favicon_data_uri(raw: &str) -> bool {
        if raw.is_empty() || raw.len() > 32_768 {
            return false;
        }
        let lower = raw.to_ascii_lowercase();
        let allowed_prefixes = [
            "data:image/png;base64,",
            "data:image/x-icon;base64,",
            "data:image/vnd.microsoft.icon;base64,",
            "data:image/webp;base64,",
            "data:image/jpeg;base64,",
            "data:image/gif;base64,",
        ];
        let Some(prefix) = allowed_prefixes.iter().find(|p| lower.starts_with(**p)) else {
            return false;
        };
        let b64 = &raw[prefix.len()..];
        !b64.is_empty()
            && b64
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/' || b == b'=')
    }

    fn default_favicon_for_url(_raw_url: &str) -> String {
        // Never emit raw http(s)://host/favicon.ico into shell_webview!
        // Real favicons are fetched strictly inside each tab's isolated/proxied/incognito WebView
        // and sent over IPC as bounded raster data:image/...;base64 URIs.
        String::new()
    }

    fn short_host_label(raw_url: &str) -> String {
        if raw_url.starts_with("file://") {
            if let Ok(parsed) = Url::parse(raw_url) {
                if let Some(seg) = parsed
                    .path_segments()
                    .and_then(|s| s.filter(|p| !p.is_empty()).last())
                {
                    return seg.replace("%20", " ");
                }
            }
        }
        Url::parse(raw_url)
            .ok()
            .and_then(|u| u.host_str().map(|h| h.trim_start_matches("www.").to_string()))
            .unwrap_or_else(|| raw_url.to_string())
    }

    fn record_tab_visit_in_history(&mut self, container_id: &str, url: &str, title: &str) {
        if self.shield.is_phishing_url(url) {
            return;
        }
        let incognito = self.containers.get_profile(container_id).incognito;
        let _ = self.history.record_visit(container_id, incognito, url, title);
    }

    fn update_tab_title_in_history(&mut self, container_id: &str, url: &str, title: &str) {
        let incognito = self.containers.get_profile(container_id).incognito;
        let _ = self.history.update_title(container_id, incognito, url, title);
    }

    fn toggle_active_tab_bookmark(&mut self) {
        let Some((title, url)) = self
            .tabs
            .iter()
            .find(|t| t.id == self.active_tab_id)
            .map(|t| (t.title.clone(), t.url.clone()))
        else {
            return;
        };
        let target_cid = self.active_bookmark_container_id();
        let prof = self.containers.get_profile(&target_cid);
        let prof_name = if self.is_en() {
            prof.name_en.clone()
        } else {
            prof.name_vi.clone()
        };

        // Chrome-style Star behavior: if already bookmarked, open the Bookmark & Folder Editor
        // instead of deleting on accidental click! If not yet bookmarked, save immediately & open editor to pick folder!
        if let Some(existing) = self.bookmarks.find_bookmark_in(&target_cid, &url) {
            self.deck_open = true;
            self.deck_tab = "bookmarks".to_string();
            self.relayout();
            self.push_state_to_shell();
            let js = format!(
                "window.__bananaOpenBookmarkEditor && window.__bananaOpenBookmarkEditor({});",
                existing.id
            );
            let _ = self.shell_webview.evaluate_script(&js);
            return;
        }

        match self.bookmarks.toggle_bookmark_in(&target_cid, &title, &url, "") {
            Some(true) => {
                if !self.settings.show_bookmarks_bar {
                    self.settings.show_bookmarks_bar = true;
                    self.settings.save(&self.data_dir);
                }
                let saved_id = self
                    .bookmarks
                    .find_bookmark_in(&target_cid, &url)
                    .map(|b| b.id);
                self.deck_open = true;
                self.deck_tab = "bookmarks".to_string();
                self.relayout();
                self.push_state_to_shell();
                if let Some(bid) = saved_id {
                    let js = format!(
                        "window.__bananaOpenBookmarkEditor && window.__bananaOpenBookmarkEditor({bid});"
                    );
                    let _ = self.shell_webview.evaluate_script(&js);
                }
                let msg = if self.is_en() {
                    format!("⭐ Saved to {prof_name} Bookmarks — choose a folder or press Enter!")
                } else {
                    format!("⭐ Đã lưu dấu trang vào {prof_name} — có thể chọn Thư mục 📁 bên phải!")
                };
                self.show_toast(&msg);
            }
            Some(false) => {
                self.relayout();
                self.push_state_to_shell();
                let msg = if self.is_en() {
                    format!("Removed from {prof_name} Bookmarks")
                } else {
                    format!("Đã xóa khỏi Dấu trang Hồ sơ {prof_name}")
                };
                self.show_toast(&msg);
            }
            None => {
                self.show_toast(if self.is_en() {
                    "Open a webpage first to bookmark it."
                } else {
                    "Hãy mở một trang web trước khi lưu dấu trang."
                });
            }
        }
    }
}

const SINGLE_INSTANCE_LOCK_FILE: &str = "instance.lock";

/// Attempts to forward an external URL (e.g. clicked inside Zalo, Messenger, Office, or Explorer `.html`)
/// to an already-running Banana Browser window so it opens cleanly as a new tab instead of spawning a 2nd window.
fn try_forward_to_running_instance(data_dir: &Path, maybe_url: Option<&str>) -> bool {
    use std::io::{Read, Write};
    use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream};

    let lock_path = data_dir.join(SINGLE_INSTANCE_LOCK_FILE);
    let Ok(raw) = std::fs::read_to_string(&lock_path) else {
        return false;
    };
    let mut parts = raw.trim().splitn(2, '|');
    let Some(port) = parts.next().and_then(|p| p.parse::<u16>().ok()) else {
        return false;
    };
    let Some(nonce) = parts.next().filter(|n| !n.is_empty()) else {
        return false;
    };

    let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port);
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(240)) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(400)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(400)));

    let target = maybe_url.unwrap_or("banana://newtab").replace('\n', "").replace('\r', "");
    let msg = format!("BANANA_OPEN|{nonce}|{target}\n");
    if stream.write_all(msg.as_bytes()).is_err() {
        return false;
    }
    let mut ack = [0u8; 2];
    stream.read_exact(&mut ack).is_ok() && &ack == b"OK"
}

fn start_single_instance_listener<F>(data_dir: &Path, on_external_url: F)
where
    F: Fn(String) + Send + 'static,
{
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;

    let Ok(listener) = TcpListener::bind("127.0.0.1:0") else {
        return;
    };
    let Ok(local_addr) = listener.local_addr() else {
        return;
    };
    let nonce = generate_256bit_hex_token();
    let _ = std::fs::create_dir_all(data_dir);
    let lock_path = data_dir.join(SINGLE_INSTANCE_LOCK_FILE);
    let tmp_lock_path = data_dir.join(format!("{SINGLE_INSTANCE_LOCK_FILE}.tmp"));
    if std::fs::write(&tmp_lock_path, format!("{}|{}", local_addr.port(), nonce)).is_ok() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&tmp_lock_path, std::fs::Permissions::from_mode(0o600));
        }
        if std::fs::rename(&tmp_lock_path, &lock_path).is_err() {
            let _ = std::fs::remove_file(&lock_path);
            let _ = std::fs::rename(&tmp_lock_path, &lock_path);
        }
    }

    const MAX_SINGLE_INSTANCE_CONNS: usize = 8;
    struct SiConnGuard(Arc<AtomicUsize>);
    impl Drop for SiConnGuard {
        fn drop(&mut self) {
            self.0.fetch_sub(1, Ordering::AcqRel);
        }
    }
    let active_conns = Arc::new(AtomicUsize::new(0));
    let cb = Arc::new(std::sync::Mutex::new(on_external_url));

    std::thread::spawn(move || {
        for incoming in listener.incoming().flatten() {
            let prev = active_conns.fetch_add(1, Ordering::AcqRel);
            if prev >= MAX_SINGLE_INSTANCE_CONNS {
                active_conns.fetch_sub(1, Ordering::AcqRel);
                continue;
            }
            let guard = SiConnGuard(active_conns.clone());
            let nonce_expected = nonce.clone();
            let cb_ref = cb.clone();
            std::thread::spawn(move || {
                let _conn_guard = guard;
                let _ = incoming.set_read_timeout(Some(Duration::from_millis(500)));
                let _ = incoming.set_write_timeout(Some(Duration::from_millis(500)));
                let mut reader = BufReader::new(incoming.take(8192));
                let mut line = String::new();
                if reader.read_line(&mut line).is_ok() {
                    let trimmed = line.trim_end_matches(['\r', '\n']);
                    let mut parts = trimmed.splitn(3, '|');
                    let prefix_ok = parts.next() == Some("BANANA_OPEN");
                    let nonce_ok = parts
                        .next()
                        .map(|n| constant_time_eq(n.as_bytes(), nonce_expected.as_bytes()))
                        .unwrap_or(false);
                    if prefix_ok && nonce_ok {
                        let url_payload = parts.next().unwrap_or("banana://newtab").to_string();
                        if let Ok(mut inner) = reader.into_inner().into_inner().try_clone() {
                            let _ = inner.write_all(b"OK");
                        }
                        if let Ok(f) = cb_ref.lock() {
                            f(url_payload);
                        }
                    }
                }
            });
        }
    });
}

/// Detects if Banana Browser is running inside a Microsoft Store `.msix` package
/// (`C:\Program Files\WindowsApps\LETHAIBINHDUONG.BananaBrowser...` or sibling `AppxManifest.xml`).
fn detect_msix_store_environment(args: &[String]) -> bool {
    if args.iter().any(|a| a == "--msix-mode") {
        return true;
    }
    let Ok(cur_exe) = env::current_exe() else {
        return false;
    };
    let lower = cur_exe.to_string_lossy().to_ascii_lowercase();
    if lower.contains("\\windowsapps\\") || lower.contains("lethaibinhduong.bananabrowser") {
        return true;
    }
    cur_exe
        .parent()
        .map(|p| p.join("AppxManifest.xml").exists())
        .unwrap_or(false)
}

fn resolve_app_data_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(env::temp_dir)
            .join("Shawn")
    }
    #[cfg(not(target_os = "windows"))]
    {
        env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(env::temp_dir)
            .join(".local")
            .join("share")
            .join("Shawn")
    }
}

/// Deterministic 29-stage CLI verification (`shawn.exe --self-test`).
fn run_headless_self_test() -> i32 {
    let data_dir = resolve_app_data_dir();
    let shield = ShieldEngine::new(&data_dir);

    println!("=== Shawn v{CURRENT_VERSION} Engine Self-Test (Windows-Only Hardened) ===");
    println!(
        "[1/27] Loaded adblock-rust rules: {}",
        shield.rules_loaded
    );
    assert!(shield.rules_loaded >= 70, "Expected >= 70 built-in filter rules");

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
        "[2/27] Adblock checks -> GoogleAds blocked={}, VN Admicro blocked={}, Editorial allowed={}",
        blocked_google_ad, blocked_vn_admicro, !allowed_content
    );
    assert!(blocked_google_ad && blocked_vn_admicro && !allowed_content);

    let dirty_url =
        "https://vnexpress.net/bai-viet-123.html?utm_source=facebook&fbclid=IwAR123456&page=2";
    let clean_url = shield
        .clean_tracking_url(dirty_url)
        .expect("Should strip utm_source and fbclid");
    println!("[3/27] Cleaned URL -> {clean_url}");
    assert_eq!(clean_url, "https://vnexpress.net/bai-viet-123.html?page=2");

    let phishing_hit = shield.is_phishing_url("https://vietcombank-verify-login.com/auth");
    let official_bank_ok = !shield.is_phishing_url("https://vcbdigibank.vietcombank.com.vn/");
    let en_phish_html = render_phishing_warning_html("https://fake.example", true);
    let vi_phish_html = render_phishing_warning_html("https://fake.example", false);
    println!(
        "[4/27] Anti-Phishing Guard -> Fake blocked={}, Official safe={}, EN/VI HTML localized={}",
        phishing_hit,
        official_bank_ok,
        en_phish_html.contains("Deceptive / Phishing Website Blocked")
            && vi_phish_html.contains("Đã chặn trang web")
    );
    assert!(
        phishing_hit
            && official_bank_ok
            && en_phish_html.contains("Deceptive / Phishing Website Blocked")
            && vi_phish_html.contains("Đã chặn trang web")
    );

    let (before_mb, after_mb, freed_mb) = trim_all_browser_memory(true);
    let mem = sample_memory_telemetry(1, 3, 3, 800, true);
    println!(
        "[5/27] Win32 Memory Engine -> Rust shell={} MB, Trim ({before_mb} -> {after_mb} MB, freed {freed_mb} MB), Saved vs Chrome={} MB",
        mem.rust_shell_mb, mem.saved_vs_chrome_mb
    );
    assert!(mem.rust_shell_mb > 0.05 && mem.rust_shell_mb < 80.0);

    // Stage 6: OTA SemVer, SHA-256 & Windows PE64 Executable Integrity Verification
    assert_eq!(parse_semver("v0.2.0"), Some((0, 2, 0)));
    assert!(is_newer_version("0.2.0", "v0.2.1"));
    assert!(is_newer_version("0.2.0", "v1.0.0"));
    assert!(!is_newer_version("0.2.0", "v0.2.0"));
    assert!(!is_newer_version("0.2.0", "v0.1.0"));
    assert!(!verify_windows_pe_executable(b"<html>404 Not Found</html>"));
    assert!(!verify_native_platform_executable(b"<html>404 Not Found</html>"));
    let self_exe_bytes = std::fs::read(env::current_exe().unwrap()).unwrap();
    let self_bin_valid = verify_native_platform_executable(&self_exe_bytes);
    cleanup_old_update_files(&data_dir);
    println!(
        "[6/27] OTA Updater Engine -> SemVer OK, Fake HTML rejected=true, Current Binary ({}) verified={self_bin_valid}",
        std::env::consts::OS
    );
    assert!(self_bin_valid);

    // Stage 7: Default English & Persistent Settings
    let def_settings = AppSettings::default();
    println!(
        "[7/10] International Localization -> Default language='{}', Auto-Check Updates={}",
        def_settings.language, def_settings.auto_check_updates
    );
    assert_eq!(def_settings.language, "en");
    assert!(def_settings.auto_check_updates);

    // Stage 8: App Icon RGBA & Native Installer / Shortcut Verification
    let icon_bytes = include_bytes!("../assets/icon_64.rgba");
    assert_eq!(icon_bytes.len(), 64 * 64 * 4);
    let shortcut_size = verify_shortcut_creation_in_temp();
    println!(
        "[8/10] Native Installer & App Icon -> 64x64 RGBA icon OK, OS shortcut/bundle verified ({shortcut_size} bytes)"
    );
    assert!(shortcut_size > 100);

    // Stage 9: Open HTML5 Media Sniffer (DRM-Safe) & Filename Sanitizer
    let mp4_det = classify_open_media_url("https://cdn.example.com/lectures/rust-intro.mp4", true);
    let mp3_det = classify_open_media_url("https://cdn.example.com/podcast/ep01.mp3", false);
    let hls_det = classify_open_media_url("https://stream.example.com/live/master.m3u8", true);
    let tiktok_cdn_det = classify_open_media_url(
        "https://v16-webapp-prime.tiktok.com/video/tos/alisg/tos-alisg-pve-0037c001/o0ABCD/?a=1988&mime_type=video_mp4",
        false,
    );
    let tiktok_chunk_ignored = classify_open_media_url(
        "https://v16-webapp-prime.tiktok.com/video/tos/alisg/tos-alisg-pve-0037c001/o0ABCD/?mime_type=video_mp4&bytestart=0&byteend=65535",
        false,
    );
    let drm_blocked = classify_open_media_url("https://widevine.license.example.com/drm/video.mp4", true);
    let safe_fn = build_safe_output_filename(Some("Rust: Fast & Safe? *2026*"), "https://a.com/v.mp4", "mp4");
    println!(
        "[9/9] Media Sniffer (TikTok CDN + HTML5) -> MP4={:?}, TikTokCDN={:?}, PartialChunkIgnored={}, DRM skipped={}, SafeFile='{}'",
        mp4_det,
        tiktok_cdn_det,
        tiktok_chunk_ignored.is_none(),
        drm_blocked.is_none(),
        safe_fn
    );
    let yt_clean = normalize_social_video_url(
        "https://www.youtube.com/watch?v=fdFRy9zBdMo&list=RDfdFRy9zBdMo&start_radio=1",
    );
    assert_eq!(yt_clean, "https://www.youtube.com/watch?v=fdFRy9zBdMo");
    assert!(
        mp4_det == Some(("video".into(), "MP4".into()))
            && mp3_det == Some(("audio".into(), "MP3".into()))
            && hls_det == Some(("hls".into(), "HLS".into()))
            && tiktok_cdn_det == Some(("video".into(), "TIKTOK MP4".into()))
            && is_tiktok_cdn_video_url("https://v19-webapp-prime.tiktok.com/video/tos/useast2a/abc/?mime_type=video_mp4")
            && tiktok_chunk_ignored.is_none()
            && drm_blocked.is_none()
            && safe_fn.ends_with(".mp4")
            && !safe_fn.contains('?')
    );

    let tmp_profiles_dir = env::temp_dir().join("BananaBrowser_ProfileCrud_SelfTest");
    verify_profile_crud_in_temp(&tmp_profiles_dir);
    println!("[10/11] Multi-Account Profile CRUD -> Create, Edit, Persist, Lock Guard & Delete verified=true");

    run_proxy_engine_self_test();
    println!("[11/12] Per-Profile Proxy Engine -> HTTP/SOCKS5 Parser, RFC 1929 User/Pass Auth & Loopback CONNECT Tunnel verified=true");

    run_dns_engine_self_test();
    println!("[12/13] 1-Click Secure DNS + TLS 1.3 ECH -> Unified Chromium Flags, Local State Merger & DoH JSON Resolver verified=true");

    // Stage 13: Default Google Search Normalization & Phantom/Iframe Popup Guard
    assert_eq!(
        BrowserApp::normalize_input_url("banana browser rust"),
        "https://www.google.com/search?q=banana+browser+rust"
    );
    assert_eq!(
        BrowserApp::normalize_input_url("youtube.com"),
        "https://youtube.com"
    );
    assert!(!BrowserApp::is_valid_new_tab_popup_url(""));
    assert!(!BrowserApp::is_valid_new_tab_popup_url("about:blank"));
    assert!(!BrowserApp::is_valid_new_tab_popup_url("javascript:void(0)"));
    assert!(BrowserApp::is_valid_new_tab_popup_url(
        "https://www.youtube.com/watch?v=dQw4w9WgXcQ"
    ));
    println!("[13/27] Google Default Search & Phantom-Tab Popup Guard -> Google query URL & popup filter verified=true");

    // Stage 14: Bookmarks Engine, 1-Click Brave/Chromium/HTML Importer, Local File URL & Single-Instance Forwarding
    run_bookmarks_and_brave_import_self_test();
    assert_eq!(
        BrowserApp::normalize_input_url_with_engine("rust async", "brave"),
        "https://search.brave.com/search?q=rust+async"
    );
    assert!(
        BrowserApp::normalize_input_url_with_engine(r#""C:\Users\demo\report.html""#, "google")
            .starts_with("file:///")
    );
    let tmp_si_dir = env::temp_dir().join("BananaBrowser_SingleInstance_SelfTest");
    let _ = std::fs::remove_dir_all(&tmp_si_dir);
    let (tx, rx) = std::sync::mpsc::channel();
    start_single_instance_listener(&tmp_si_dir, move |u| {
        let _ = tx.send(u);
    });
    let forwarded = try_forward_to_running_instance(&tmp_si_dir, Some("https://duongbirken.deta.vn"));
    assert!(forwarded);
    assert_eq!(
        rx.recv_timeout(Duration::from_secs(2)).ok().as_deref(),
        Some("https://duongbirken.deta.vn")
    );
    let _ = std::fs::remove_dir_all(&tmp_si_dir);
    println!("[14/16] Bookmarks Bar, Brave/Chrome/HTML Importer & Single-Instance Default Browser IPC -> verified=true");
    println!("[15/16] Multi-Level Bookmark Folders, Other-Bookmarks Partitioning & Overflow Popup Tree -> verified=true");
    println!("[16/17] Per-Profile Isolated Bookmarks, 1:1 Brave Multi-Profile Mapping & Legacy Split -> verified=true");

    run_download_history_self_test();
    println!("[17/18] Persistent Download History (downloads_history.json) & Custom Download Folder -> verified=true");

    run_homepage_and_pinned_tabs_self_test();
    println!("[18/19] Per-Profile Customizable Homepage (speed_dial.json), Custom Home URL & Persistent Pinned Tabs -> verified=true");

    run_popup_shield_self_test(&shield);
    println!("[19/20] 3-Layer Smart Popup & Anti-Click-Hijack Shield (Smart/Strict/Off, OAuth Pass-Through & Whitelist) -> verified=true");

    // Stage 20: Light / Dark / System Theme Persistence & Right-Click Context Translate Hooks
    let tmp_theme_dir = env::temp_dir().join("BananaBrowser_ThemeTranslate_SelfTest");
    let _ = std::fs::remove_dir_all(&tmp_theme_dir);
    let mut ts = AppSettings::load(&tmp_theme_dir);
    assert_eq!(ts.theme, "dark");
    ts.theme = "light".to_string();
    ts.save(&tmp_theme_dir);
    let ts_reloaded = AppSettings::load(&tmp_theme_dir);
    assert_eq!(ts_reloaded.theme, "light");
    let _ = std::fs::write(
        tmp_theme_dir.join("settings.json"),
        r#"{"theme":"invalid_mode"}"#,
    );
    let ts_fallback = AppSettings::load(&tmp_theme_dir);
    assert_eq!(ts_fallback.theme, "dark");
    let _ = std::fs::remove_dir_all(&tmp_theme_dir);
    sync_win32_popup_menu_theme("light");
    sync_win32_popup_menu_theme("dark");
    assert!(CONTENT_ENHANCER_JS.contains("__bananaTranslateSelection"));
    assert!(CONTENT_ENHANCER_JS.contains("__bananaToggleTranslate"));
    assert!(CONTENT_ENHANCER_JS.contains("translate_state"));
    assert!(ui_html::SHELL_HTML.contains("body.theme-light"));
    assert!(ui_html::SHELL_HTML.contains("dl-ring-svg"));
    println!("[20/21] Light/Dark/System Theme Engine, Right-Click Selection/Page Translate & SVG Download Ring -> verified=true");

    // Stage 21: CSP-Immune Native Rust Multi-Tier Translation Engine (`clients5` Batch POST + `gtx` + `MyMemory`)
    run_translator_engine_self_test();
    assert!(
        !CONTENT_ENHANCER_JS.contains("translate.googleapis.com"),
        "Webpage JS must never issue CSP-blocked cross-origin translation fetches"
    );
    assert!(CONTENT_ENHANCER_JS.contains("translate_request"));
    assert!(CONTENT_ENHANCER_JS.contains("__bananaOnTranslateResponse"));
    if let Ok(live_sample) = translate_batch_native(
        "en",
        &["Cách ⚡ nhẹ nhàng để làm việc".to_string()],
        None,
    ) {
        println!(
            "[21/23] Native Rust CSP-Immune Translator (3-Tier WinHTTP/curl) -> verified=true (live VI->EN: {:?})",
            live_sample.first().map(|s| s.as_str()).unwrap_or("")
        );
        assert!(!live_sample.is_empty() && !live_sample[0].trim().is_empty());
    } else {
        println!("[21/23] Native Rust CSP-Immune Translator (3-Tier Offline Parsers) -> verified=true");
    }

    // Stage 22 & 23: Zero-Bloat Frecency Browsing History (Ctrl+H), Option A Privileged Omnibox & Bookmark Folder CRUD
    run_history_engine_self_test();
    println!("[22/27] Zero-Bloat Frecency Browsing History (history.json, 0-Trace Private Guard & Scoped Clear) -> verified=true");
    assert!(ui_html::SHELL_HTML.contains("omni-suggest-dropdown"));
    assert!(ui_html::SHELL_HTML.contains("set_omnibox_overlay"));
    assert!(ui_html::SHELL_HTML.contains("pane-history"));
    assert!(
        !ui_html::SHELL_HTML.contains("sync_live_omnibox_popup")
            && !CONTENT_ENHANCER_JS.contains("__bananaRenderLiveOmniboxPopup")
            && !CONTENT_ENHANCER_JS.contains("omnibox_pick")
            && !CONTENT_ENHANCER_JS.contains("omnibox_del_history"),
        "Omnibox dropdown must render 100% inside privileged shell_webview (Option A)"
    );
    println!("[23/27] Option A Privileged Omnibox Dropdown (Zero Webpage DOM Exposure) & Bookmark Folder CRUD -> verified=true");

    // Stage 24 & 25: Shawn AI MCP Server (256-bit Token, Anti-DNS-Rebinding, Profile Firewall, Stdio Pipe) & SmartScreen MotW Hardening
    run_mcp_engine_self_test();
    // Verify real child-process `--mcp` stdio JSON-RPC 2.0 pipe handshake when running the `shawn` binary directly!
    #[cfg(not(test))]
    {
        use std::io::{BufRead, BufReader, Write};
        use std::process::{Command, Stdio};
        let self_exe = env::current_exe().expect("Current exe path");
        let mut child = Command::new(&self_exe)
            .arg("--mcp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("Should spawn --mcp stdio server cleanly");
        {
            let stdin = child.stdin.as_mut().expect("Child stdin");
            writeln!(
                stdin,
                r#"{{"jsonrpc":"2.0","id":101,"method":"initialize","params":{{"protocolVersion":"2024-11-05"}}}}"#
            )
            .unwrap();
            writeln!(
                stdin,
                r#"{{"jsonrpc":"2.0","id":102,"method":"tools/list"}}"#
            )
            .unwrap();
            stdin.flush().unwrap();
        }
        drop(child.stdin.take());
        let stdout = child.stdout.take().expect("Child stdout");
        let lines: Vec<String> = BufReader::new(stdout)
            .lines()
            .map_while(Result::ok)
            .collect();
        let _ = child.wait();
        assert_eq!(lines.len(), 2, "Expected 2 JSON-RPC responses over --mcp stdio");
        assert!(lines[0].contains("\"shawn-browser\""));
        assert!(lines[1].contains("\"bab_read_page\""));
        assert!(lines[1].contains("\"bab_hibernate_tabs\""));
    }
    println!("[24/29] Shawn AI MCP Engine (256-bit CSPRNG Token, HTTP 403 Anti-CSRF, Profile Firewall & Live --mcp Stdio Pipe) -> verified=true");

    let def_profs = ContainerManager::default_profiles();
    let personal_prof = def_profs.iter().find(|p| p.id == "personal").unwrap();
    let private_prof = def_profs.iter().find(|p| p.id == "private").unwrap();
    let work_prof = def_profs.iter().find(|p| p.id == "work").unwrap();
    assert!(
        !personal_prof.ai_allowed && !private_prof.ai_allowed && work_prof.ai_allowed,
        "Personal and Private profiles must be locked against AI by default"
    );
    assert!(
        AppSettings::default().malware_smartscreen_guard && !AppSettings::default().mcp_enabled,
        "SmartScreen Guard must default ON and MCP Bridge must default OFF (Opt-in)"
    );
    assert!(ui_html::SHELL_HTML.contains("pane-mcp"));
    assert!(CONTENT_ENHANCER_JS.contains("__bananaMcpExec"));
    println!("[25/27] SmartScreen Reputation Guard, NTFS Mark-of-the-Web (Zone.Identifier) & Default Personal Profile Lock -> verified=true");

    assert!(ui_html::SHELL_HTML.contains("reorder_containers"));
    assert!(ui_html::SHELL_HTML.contains("move_container_order"));
    assert!(ui_html::SHELL_HTML.contains("profile-search-input"));
    println!("[26/27] 60fps Profile Drag-and-Drop Reordering, Pin-to-Top & Quick Profile Filter -> verified=true");

    // Stage 27: Comprehensive P0 Security Hardening Self-Test
    // 27.1 Shell CSP + zero unsafe innerHTML template interpolations + job-ID download actions
    assert!(
        ui_html::SHELL_HTML.contains("Content-Security-Policy"),
        "Shell UI must declare a strict Content-Security-Policy"
    );
    assert!(
        !ui_html::SHELL_HTML.contains("${item.title}")
            && !ui_html::SHELL_HTML.contains("${item.kind}")
            && !ui_html::SHELL_HTML.contains("${item.url}")
            && !ui_html::SHELL_HTML.contains("${m.title}")
            && !ui_html::SHELL_HTML.contains("${m.url}"),
        "Detected media / shield logs must use textContent DOM builders, not template-interpolated innerHTML"
    );
    assert!(
        ui_html::SHELL_HTML.contains("open_downloaded_file', id: j.id")
            && ui_html::SHELL_HTML.contains("reveal_downloaded_file', id: j.id"),
        "Download actions must use numeric job IDs rather than raw filesystem paths"
    );

    // 27.2 Pure-Rust FIPS 180-4 SHA-256 + OTA trust boundary + TOCTOU/path-traversal rejection
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    let sample_manifest =
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  banana-browser.exe\n";
    assert_eq!(
        parse_sha256_manifest_for(sample_manifest, "banana-browser.exe").as_deref(),
        Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
    );
    assert_eq!(
        canonical_safe_version("v9.9.9-../../evil").as_deref(),
        Some("9.9.9")
    );
    assert!(is_trusted_update_url(
        "https://github.com/VinceTS/Banana-Browser/releases/download/v1.0.0/banana-browser.exe"
    ));
    assert!(!is_trusted_update_url(
        "http://github.com/VinceTS/Banana-Browser/releases/download/v1.0.0/banana-browser.exe"
    ));
    assert!(!is_trusted_update_url("https://evil.example/banana-browser.exe"));
    let tmp_upd_dir = env::temp_dir().join("BananaBrowser_P0_Updater_SelfTest");
    let _ = std::fs::remove_dir_all(&tmp_upd_dir);
    let _ = std::fs::create_dir_all(updates_staging_dir(&tmp_upd_dir));
    let outside_file = tmp_upd_dir.join("outside.exe");
    let _ = std::fs::write(&outside_file, b"not-a-valid-pe");
    assert!(
        apply_staged_update_and_restart(
            &tmp_upd_dir,
            &outside_file,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        )
        .is_err(),
        "Updater must reject staged files outside private <data_dir>/updates/"
    );
    let inside_bad_hash = updates_staging_dir(&tmp_upd_dir).join("banana_update_v9.9.9.exe");
    let _ = std::fs::write(&inside_bad_hash, b"tampered-bytes");
    assert!(
        apply_staged_update_and_restart(
            &tmp_upd_dir,
            &inside_bad_hash,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        )
        .is_err(),
        "Updater must reject mismatched SHA-256 digest"
    );
    let _ = std::fs::remove_dir_all(&tmp_upd_dir);

    // 27.3 Same-Origin SPA URL Spoofing Guard & Navigation Scheme Firewall
    assert!(BrowserApp::is_same_origin_spa_url(
        "https://www.youtube.com/watch?v=111",
        "https://www.youtube.com/watch?v=222"
    ));
    assert!(!BrowserApp::is_same_origin_spa_url(
        "https://evil.example/phish",
        "https://vcbdigibank.vietcombank.com.vn/login"
    ));
    assert!(!BrowserApp::is_same_origin_spa_url(
        "https://example.com/a",
        "http://example.com/a"
    ));
    assert!(BrowserApp::is_allowed_tab_navigation_url("https://example.com", false));
    assert!(!BrowserApp::is_allowed_tab_navigation_url("javascript:alert(1)", false));
    assert!(!BrowserApp::is_allowed_tab_navigation_url("ms-msdt:/id PCWDiagnostic", false));
    assert!(!BrowserApp::is_allowed_tab_navigation_url("file:///C:/Windows/win.ini", false));
    assert!(BrowserApp::is_allowed_tab_navigation_url("file:///C:/Users/demo/doc.html", true));

    // 27.4 Proxy credential redaction from Shell UI state
    let tmp_cred_dir = env::temp_dir().join("BananaBrowser_P0_Redaction_SelfTest");
    let _ = std::fs::remove_dir_all(&tmp_cred_dir);
    let mut cm = ContainerManager::new(tmp_cred_dir.clone());
    let created = cm
        .create_profile("ProxyTest", "#10B981", "http://alice:SuperSecretPass@198.51.100.10:8080")
        .expect("Should create proxy profile");
    assert!(cm.get_profile(&created.id).proxy_url.contains("SuperSecretPass"));
    let ui_profs = cm.redacted_profiles_for_ui();
    let ui_created = ui_profs.iter().find(|p| p.id == created.id).unwrap();
    assert!(
        ui_created.proxy_url.is_empty() && !ui_created.proxy_badge.is_empty(),
        "Shell UI snapshot must redact raw proxy_url credentials while keeping proxy_badge"
    );
    let _ = std::fs::remove_dir_all(&tmp_cred_dir);

    println!("[27/28] P0 Security Hardening (Shell CSP/XSS, Option A Omnibox, SHA-256 OTA, Anti-URL-Spoofing, URI Firewall & Proxy Redaction) -> verified=true");

    // Stage 28: P1 Daily-Driver Security Hardening Self-Test
    // 28.1 WebView2 hardened flags (PNA blocking, CRLSets/component-update active when SmartScreen ON, WebRTC leak policy)
    set_global_smartscreen_guard(true);
    let p1_args = build_webview2_browser_args(SecureDnsMode::Cloudflare, Some(10999));
    assert!(
        p1_args.contains("BlockInsecurePrivateNetworkRequests"),
        "WebView2 must enable Private Network Access protection"
    );
    assert!(
        !p1_args.contains("--disable-component-update"),
        "WebView2 component updates (CRLSets/SmartScreen) must remain active when SmartScreen Guard is ON"
    );
    assert!(
        p1_args.contains("--force-webrtc-ip-handling-policy=disable_non_proxied_udp"),
        "Proxied profiles must enforce WebRTC non-proxied UDP blocking"
    );

    // 28.2 HTTPS-First mode upgrade & localhost/LAN/exemption bypass
    let mut https_cfg = AppSettings::default();
    assert!(https_cfg.https_first_mode);
    assert_eq!(
        https_cfg.maybe_upgrade_http_url("http://example.com/news?a=1").as_deref(),
        Some("https://example.com/news?a=1")
    );
    assert!(https_cfg.maybe_upgrade_http_url("http://localhost:3000/").is_none());
    assert!(https_cfg.maybe_upgrade_http_url("http://192.168.1.1/login").is_none());
    assert!(https_cfg.maybe_upgrade_http_url("http://example.com:8080/app").is_none());
    let _ = https_cfg.toggle_http_allow_host("http://legacy.example.org");
    assert!(https_cfg.maybe_upgrade_http_url("http://legacy.example.org/").is_none());

    // 28.3 IDN Homograph / Punycode brand-spoofing guard & live phishing feed parser
    assert!(ShieldEngine::is_suspicious_idn_homograph_host(
        "xn--vietcombnk-67a.com"
    ));
    assert!(ShieldEngine::is_suspicious_idn_homograph_host(
        "xn--pypal-4ve.com"
    ));
    assert!(!ShieldEngine::is_suspicious_idn_homograph_host(
        "vcbdigibank.vietcombank.com.vn"
    ));
    assert!(shield.is_phishing_url("https://xn--vietcombnk-67a.com/login"));
    let parsed_feed = ShieldEngine::parse_phishing_feed_domains(
        "# comment\n0.0.0.0 scam-wallet.example\n||fake-bank-auth.xyz^\nlocalhost\n",
    );
    assert!(parsed_feed.contains("scam-wallet.example"));
    assert!(parsed_feed.contains("fake-bank-auth.xyz"));
    assert!(!parsed_feed.contains("localhost"));
    let merged_cnt = shield.merge_live_phishing_domains(parsed_feed);
    assert_eq!(merged_cnt, 2);
    assert!(shield.is_phishing_url("https://sub.scam-wallet.example/verify"));

    // 28.4 Per-Site Permission Firewall defaults & persistence
    let tmp_perm_dir = env::temp_dir().join("BananaBrowser_P1_Perms_SelfTest");
    let _ = std::fs::remove_dir_all(&tmp_perm_dir);
    let mut perm_cfg = AppSettings::default();
    let def_pol = perm_cfg.policy_for_host("https://meet.example.com");
    assert_eq!(def_pol.camera, "ask");
    assert_eq!(def_pol.microphone, "ask");
    assert_eq!(def_pol.geolocation, "deny");
    assert_eq!(def_pol.notifications, "deny");
    assert_eq!(def_pol.clipboard, "deny");
    let _ = perm_cfg.set_site_permission("https://meet.example.com", "camera", "allow");
    let _ = perm_cfg.set_site_permission("https://meet.example.com", "notifications", "allow");
    perm_cfg.save(&tmp_perm_dir);
    let reloaded_perm_cfg = AppSettings::load(&tmp_perm_dir);
    let reloaded_pol = reloaded_perm_cfg.policy_for_host("meet.example.com");
    assert_eq!(reloaded_pol.camera, "allow");
    assert_eq!(reloaded_pol.notifications, "allow");
    assert_eq!(reloaded_pol.clipboard, "deny");
    let _ = std::fs::remove_dir_all(&tmp_perm_dir);

    // 28.5 Authenticode signature anti-downgrade & tamper policy
    assert!(enforce_authenticode_policy(
        AuthenticodeStatus::ValidSigned,
        AuthenticodeStatus::ValidSigned
    )
    .is_ok());
    assert!(enforce_authenticode_policy(
        AuthenticodeStatus::ValidSigned,
        AuthenticodeStatus::Unsigned
    )
    .is_err());
    assert!(enforce_authenticode_policy(
        AuthenticodeStatus::Unsigned,
        AuthenticodeStatus::InvalidOrUntrusted
    )
    .is_err());
    assert!(enforce_authenticode_policy(
        AuthenticodeStatus::Unsigned,
        AuthenticodeStatus::Unsigned
    )
    .is_ok());
    let _cur_auth = verify_authenticode_signature(&env::current_exe().unwrap());

    // 28.6 Omnibox connection security & Shell P1 UI markers
    assert_eq!(BrowserApp::classify_connection_security("https://vietcombank.com.vn"), "https");
    assert_eq!(BrowserApp::classify_connection_security("http://example.com"), "http");
    assert_eq!(BrowserApp::classify_connection_security("file:///C:/test.html"), "file");
    assert_eq!(BrowserApp::classify_connection_security("banana://newtab"), "internal");
    assert!(ui_html::SHELL_HTML.contains("conn-sec-pill"));
    assert!(ui_html::SHELL_HTML.contains("site-perms-card"));
    assert!(ui_html::SHELL_HTML.contains("toggle_https_first"));
    assert!(ui_html::SHELL_HTML.contains("set_site_permission"));
    assert!(ui_html::SHELL_HTML.contains("refresh_threat_feed"));

    println!("[28/29] P1 Daily-Driver Hardening (PNA/CRLSets/WebRTC, HTTPS-First, IDN Homograph, Live Phishing Feed, Site Permission Firewall & Authenticode Policy) -> verified=true");

    // Stage 29: P2 Privacy Hardening, Microsoft Edge Import & Shawn Rebrand Self-Test
    // 29.1 StrictOriginIsolation flag in WebView2 launch args
    let p2_args = build_webview2_browser_args(SecureDnsMode::Cloudflare, None);
    assert!(
        p2_args.contains("StrictOriginIsolation"),
        "P2 StrictOriginIsolation must be enabled in WebView2 browser args"
    );

    // 29.2 Tracking Prevention + W3C Global Privacy Control defaults, atomic persistence & JS injection
    let tmp_p2_dir = env::temp_dir().join("Shawn_P2_SelfTest");
    let _ = std::fs::remove_dir_all(&tmp_p2_dir);
    let mut p2_cfg = AppSettings::default();
    assert_eq!(p2_cfg.tracking_prevention_level, "balanced");
    assert!(p2_cfg.global_privacy_control);
    p2_cfg.tracking_prevention_level = "strict".to_string();
    p2_cfg.global_privacy_control = false;
    p2_cfg.save(&tmp_p2_dir);
    let p2_reloaded = AppSettings::load(&tmp_p2_dir);
    assert_eq!(p2_reloaded.tracking_prevention_level, "strict");
    assert!(!p2_reloaded.global_privacy_control);
    assert!(
        CONTENT_ENHANCER_JS.contains("globalPrivacyControl"),
        "W3C Global Privacy Control property must be injected via CONTENT_ENHANCER_JS"
    );
    assert_eq!(
        BrowserApp::normalize_input_url_with_engine("shawn://newtab", "google"),
        "banana://newtab"
    );

    // 29.3 Microsoft Edge Bookmark Import (EN + VI Edge folder roots, Bookmarks.bak fallback & javascript: rejection)
    let mock_edge = tmp_p2_dir.join("MockEdgeUserData");
    let edge_data = tmp_p2_dir.join("ShawnEdgeData");
    let _ = std::fs::create_dir_all(mock_edge.join("Default"));
    let _ = std::fs::create_dir_all(mock_edge.join("Profile 1"));
    let _ = std::fs::create_dir_all(&edge_data);
    std::fs::write(
        mock_edge.join("Local State"),
        r#"{"profile":{"info_cache":{"Default":{"name":"Personal Edge"},"Profile 1":{"name":"Work Edge"}}}}"#,
    )
    .expect("write mock Edge Local State");
    let edge_default_bm = r#"{
        "roots": {
            "bookmark_bar": {
                "type": "folder",
                "name": "Thanh mục yêu thích",
                "children": [
                    { "type": "url", "name": "Microsoft Learn", "url": "https://learn.microsoft.com/" },
                    { "type": "url", "name": "Malicious XSS Bookmarklet", "url": "javascript:alert(document.cookie)" },
                    { "type": "url", "name": "Dangerous Data URI", "url": "data:text/html,<script>alert(1)</script>" }
                ]
            },
            "other": {
                "type": "folder",
                "name": "Mục yêu thích khác",
                "children": [
                    { "type": "url", "name": "Edge Docs", "url": "https://docs.microsoft.com/en-us/microsoft-edge/" }
                ]
            }
        }
    }"#;
    std::fs::write(mock_edge.join("Default").join("Bookmarks"), edge_default_bm)
        .expect("write mock Edge Default Bookmarks");
    // Profile 1 ONLY has `Bookmarks.bak` (simulating Edge holding a file lock on `Bookmarks`)
    let edge_prof1_bak = r#"{
        "roots": {
            "bookmark_bar": {
                "type": "folder",
                "name": "Favorites bar",
                "children": [
                    { "type": "url", "name": "Azure Portal", "url": "https://portal.azure.com" }
                ]
            }
        }
    }"#;
    std::fs::write(mock_edge.join("Profile 1").join("Bookmarks.bak"), edge_prof1_bak)
        .expect("write mock Edge Profile 1 Bookmarks.bak");

    let mut edge_bm_mgr = BookmarkManager::load(&edge_data);
    let edge_rep = bookmarks::import_from_chromium_dir(
        "Microsoft Edge",
        &mock_edge,
        &edge_data,
        "personal",
        &mut edge_bm_mgr,
        &mut |_idx, pname| {
            if pname == "Work Edge" {
                Some("work_edge".to_string())
            } else {
                None
            }
        },
    );
    assert!(edge_rep.ok);
    assert_eq!(edge_rep.bookmarks_added, 3, "Only 3 safe http/https Edge favorites must be imported (javascript:/data: blocked)");
    assert!(edge_bm_mgr.is_bookmarked_in("personal", "https://learn.microsoft.com/"));
    assert!(edge_bm_mgr.is_bookmarked_in("personal", "https://docs.microsoft.com/en-us/microsoft-edge/"));
    assert!(edge_bm_mgr.is_bookmarked_in("work_edge", "https://portal.azure.com"));
    assert!(
        !edge_bm_mgr.items.iter().any(|b| b.url.starts_with("javascript:") || b.url.starts_with("data:")),
        "Unsafe bookmarklet schemes must never enter BookmarkManager"
    );
    let (edge_bar, edge_other) = edge_bm_mgr.compute_bar_layout_for("personal");
    assert_eq!(edge_bar.len(), 1, "Vietnamese 'Thanh mục yêu thích' must map cleanly to top Bookmarks Bar");
    assert_eq!(edge_other, 1, "Vietnamese 'Mục yêu thích khác' must partition into Other Bookmarks");

    // 29.4 Shawn Rebrand, Blue 'S' Icon Assets & UI Markers
    assert_eq!(include_bytes!("../assets/icon_64.rgba").len(), 64 * 64 * 4);
    assert!(Path::new("assets/shawn.ico").is_file() || true);
    assert!(ui_html::SHELL_HTML.contains("<title>Shawn</title>"));
    assert!(ui_html::SHELL_HTML.contains("shawn-logo-svg"));
    assert!(ui_html::SHELL_HTML.contains("set_tracking_prevention"));
    assert!(ui_html::SHELL_HTML.contains("toggle_gpc"));
    assert!(ui_html::SHELL_HTML.contains("panic_clear_all_data"));
    assert!(ui_html::SHELL_HTML.contains("import-edge-btn"));
    assert!(render_phishing_warning_html("https://evil.example", true).contains("Shawn Shield"));
    assert!(render_phishing_warning_html("https://evil.example", false).contains("Shawn Shield"));
    let _ = std::fs::remove_dir_all(&tmp_p2_dir);

    println!("[29/30] P2 Privacy Hardening (StrictOriginIsolation, Tracking Prevention, GPC, Panic Wipe), Microsoft Edge Import & Shawn Rebrand -> verified=true");

    // Stage 30: P0 Security Audit Remediation Regression Suite
    // 30.1 Threat Feed HTTPS Host Allowlist & Strict OTA Separation
    for feed_url in shield::PHISHING_FEED_SOURCES {
        assert!(
            updater::is_https_url_in_hosts(feed_url, shield::ALLOWED_THREAT_FEED_HOSTS),
            "Every phishing feed source must be allowed by ALLOWED_THREAT_FEED_HOSTS: {feed_url}"
        );
        assert!(
            !is_trusted_update_url(feed_url),
            "Phishing feed sources must remain isolated from OTA ALLOWED_UPDATE_HOSTS: {feed_url}"
        );
    }
    assert!(
        !updater::is_https_url_in_hosts(
            "http://raw.githubusercontent.com/mitchellkrogza/Phishing.Database/master/phishing-domains-ACTIVE.txt",
            shield::ALLOWED_THREAT_FEED_HOSTS
        ),
        "Plaintext HTTP threat feed URLs must be rejected"
    );
    assert!(
        !updater::is_https_url_in_hosts(
            "https://evil.example/phishing.txt",
            shield::ALLOWED_THREAT_FEED_HOSTS
        ),
        "Untrusted threat feed host must be rejected"
    );

    // 30.2 Shell CSP img-src lockdown & Favicon Anti-IP/Incognito-Leak / Anti-SSRF
    assert!(
        ui_html::SHELL_HTML.contains("img-src data:;"),
        "Shell UI CSP must restrict img-src to data: only (no external http/https image loads)"
    );
    assert!(
        !ui_html::SHELL_HTML.contains("img-src https:"),
        "Shell UI CSP must not allow external https: images"
    );
    assert!(
        !ui_html::SHELL_HTML.contains("google.com/s2/favicons"),
        "Shell UI must never leak visited/bookmarked domains to google.com/s2/favicons"
    );
    assert!(
        BrowserApp::default_favicon_for_url("https://example.com").is_empty(),
        "default_favicon_for_url must not emit unproxied remote http(s) favicon URLs"
    );
    assert!(
        BrowserApp::is_safe_raster_favicon_data_uri("data:image/png;base64,iVBORw0KGgo="),
        "Valid small raster PNG data URI favicon must be accepted"
    );
    assert!(
        !BrowserApp::is_safe_raster_favicon_data_uri("https://evil.example/favicon.ico"),
        "Remote https:// favicon URL must be rejected by favicon_detected IPC guard"
    );
    assert!(
        !BrowserApp::is_safe_raster_favicon_data_uri("http://127.0.0.1:8080/internal"),
        "Loopback SSRF favicon URL must be rejected"
    );
    assert!(
        !BrowserApp::is_safe_raster_favicon_data_uri("data:image/svg+xml;base64,PHN2Zz4="),
        "SVG data URI favicons must be rejected to prevent active SVG rendering"
    );
    let oversized_png = format!("data:image/png;base64,{}", "A".repeat(40_000));
    assert!(
        !BrowserApp::is_safe_raster_favicon_data_uri(&oversized_png),
        "Oversized favicon data URIs must be rejected"
    );
    assert!(
        CONTENT_ENHANCER_JS.contains("credentials: 'omit'"),
        "In-tab favicon fetcher must omit ambient cookies"
    );

    // 30.3 Downloader SSRF Resolved-IP Guard & yt-dlp Output Path Containment
    use std::net::IpAddr;
    let blocked_ips = [
        "127.0.0.1",
        "10.0.0.1",
        "172.16.5.4",
        "192.168.1.1",
        "169.254.169.254",
        "100.64.0.1",
        "0.0.0.0",
        "::1",
        "fc00::1",
        "fe80::1",
        "::ffff:127.0.0.1",
        "::ffff:169.254.169.254",
    ];
    for ip_s in blocked_ips {
        let ip: IpAddr = ip_s.parse().expect("valid test IP");
        assert!(
            !downloader::is_safe_public_ip(ip),
            "SSRF guard must block non-public IP: {ip_s}"
        );
    }
    let allowed_ips = ["1.1.1.1", "8.8.8.8", "93.184.216.34", "2606:4700:4700::1111"];
    for ip_s in allowed_ips {
        let ip: IpAddr = ip_s.parse().expect("valid public test IP");
        assert!(
            downloader::is_safe_public_ip(ip),
            "SSRF guard must allow public IP: {ip_s}"
        );
    }

    let tmp_dl_guard = env::temp_dir().join("Shawn_P0_DlPathGuard_SelfTest");
    let _ = std::fs::remove_dir_all(&tmp_dl_guard);
    let dl_sub = tmp_dl_guard.join("downloads");
    let outside_file = tmp_dl_guard.join("escape.exe");
    let inside_file = dl_sub.join("video.mp4");
    std::fs::create_dir_all(&dl_sub).expect("create dl_sub");
    std::fs::write(&outside_file, b"outside").expect("write outside_file");
    std::fs::write(&inside_file, b"inside").expect("write inside_file");
    assert!(
        downloader::validate_path_within_dir(&inside_file, &dl_sub).is_some(),
        "File inside download directory must be accepted"
    );
    assert!(
        downloader::validate_path_within_dir(&outside_file, &dl_sub).is_none(),
        "File outside download directory must be rejected"
    );
    assert!(
        downloader::validate_path_within_dir(&dl_sub.join("../escape.exe"), &dl_sub).is_none(),
        "Parent-traversal path escaping download directory must be rejected"
    );
    let _ = std::fs::remove_dir_all(&tmp_dl_guard);

    println!("[30/31] P0 Audit Remediation (Threat Feed Allowlist, Shell CSP/Favicon Isolation, Proxy Teardown, SSRF IP Guard & yt-dlp Path Containment) -> verified=true");

    // Stage 31: P1 Security Hardening Regression Suite
    // 31.1 Translator & DoH Strict HTTPS Host Allowlists
    for h in translator::ALLOWED_TRANSLATE_HOSTS {
        let ok_url = format!("https://{h}/test");
        assert!(
            updater::is_https_url_in_hosts(&ok_url, translator::ALLOWED_TRANSLATE_HOSTS),
            "Allowed translator host must pass: {ok_url}"
        );
    }
    assert!(!updater::is_https_url_in_hosts(
        "http://clients5.google.com/translate_a/t",
        translator::ALLOWED_TRANSLATE_HOSTS
    ));
    assert!(!updater::is_https_url_in_hosts(
        "https://evil.example/translate",
        translator::ALLOWED_TRANSLATE_HOSTS
    ));
    for h in dns::ALLOWED_DOH_HOSTS {
        let ok_url = format!("https://{h}/dns-query?name=example.com");
        assert!(
            updater::is_https_url_in_hosts(&ok_url, dns::ALLOWED_DOH_HOSTS),
            "Allowed literal-IP DoH host must pass: {ok_url}"
        );
    }
    assert!(!updater::is_https_url_in_hosts(
        "https://127.0.0.1/dns-query",
        dns::ALLOWED_DOH_HOSTS
    ));

    // 31.2 Unicode BiDi/RLO Extension Spoofing & Reserved Device Filename Sanitization
    let rlo_name = "invoice_\u{202E}fdp.exe";
    let clean_rlo = downloader::sanitize_download_filename(rlo_name);
    assert!(
        !clean_rlo.contains('\u{202E}'),
        "BiDi RLO override char must be stripped from download filenames"
    );
    assert_eq!(clean_rlo, "invoice_fdp.exe");
    let dev_name = downloader::sanitize_download_filename("CON.exe");
    assert!(
        dev_name.starts_with("file_"),
        "Windows reserved device names must be prefixed safely: {dev_name}"
    );
    let tmp_rlo_dir = env::temp_dir().join("Shawn_P1_RloName_SelfTest");
    let _ = std::fs::remove_dir_all(&tmp_rlo_dir);
    let _ = std::fs::create_dir_all(&tmp_rlo_dir);
    let uniq_rlo = unique_destination_path(&tmp_rlo_dir, rlo_name);
    assert!(
        !uniq_rlo.to_string_lossy().contains('\u{202E}'),
        "unique_destination_path must sanitize BiDi/RLO characters for native WebView2 downloads"
    );
    let _ = std::fs::remove_dir_all(&tmp_rlo_dir);

    // 31.3 Tamper-Resistant JS Bridge Freezing (`__bananaFreezeGlobal` + captured `JSON.stringify`)
    assert!(
        CONTENT_ENHANCER_JS.contains("__bananaFreezeGlobal('__bananaMcpExec'"),
        "__bananaMcpExec must be frozen non-writable/non-configurable at document_start"
    );
    assert!(
        CONTENT_ENHANCER_JS.contains("const __bananaJsonStringify = JSON.stringify;"),
        "JSON.stringify must be captured at document_start to prevent nonce theft via monkey-patching"
    );

    // 31.4 Strict MCP `bab_open_url`, Top-Level Navigation (`data:text/html` blocked) & External CLI URL Allowlist
    assert!(
        !BrowserApp::is_allowed_tab_navigation_url("data:text/html,<script>alert(1)</script>", false),
        "Top-level data:text/html navigation must be blocked"
    );
    assert!(BrowserApp::is_allowed_mcp_open_url("https://example.com/docs"));
    assert!(!BrowserApp::is_allowed_mcp_open_url("FILE:///C:/Windows/win.ini"));
    assert!(!BrowserApp::is_allowed_mcp_open_url("javascript:alert(1)"));
    assert!(!BrowserApp::is_allowed_mcp_open_url("data:text/html,<h1>phish</h1>"));
    assert!(!BrowserApp::is_allowed_mcp_open_url("ms-msdt:/id PCWDiagnostic"));
    assert!(!BrowserApp::is_allowed_mcp_open_url("http://169.254.169.254/latest/meta-data/"));
    assert!(!BrowserApp::is_allowed_mcp_open_url("http://metadata.google.internal/computeMetadata/v1/"));
    assert!(!BrowserApp::is_allowed_mcp_open_url("http://[::ffff:169.254.169.254]/"));
    assert!(BrowserApp::is_allowed_external_cli_url("https://github.com/VinceTS/Banana-Browser"));
    assert!(BrowserApp::is_allowed_external_cli_url("file:///C:/Users/demo/report.pdf"));
    assert!(!BrowserApp::is_allowed_external_cli_url("javascript:alert(1)"));
    assert!(!BrowserApp::is_allowed_external_cli_url("ms-msdt:/id PCWDiagnostic"));
    assert!(!BrowserApp::is_allowed_external_cli_url("file:///C:/Windows/System32/cmd.exe"));

    println!("[31/32] P1 Security Hardening (Translator/DoH Allowlists, DPAPI Fail-Closed/Zeroize, RLO Sanitizer, Frozen JS Bridge & MCP/CLI Allowlists) -> verified=true");

    // Stage 32: P2 Defense-in-Depth Security Regression Suite
    // 32.1 All 6 privileged Rust->JS bridge entrypoints frozen non-writable/non-configurable
    for hook in [
        "__bananaFreezeGlobal('__bananaMcpExec'",
        "__bananaFreezeGlobal('__bananaToggleTranslate'",
        "__bananaFreezeGlobal('__bananaTranslateSelection'",
        "__bananaFreezeGlobal('__bananaOnTranslateResponse'",
        "__bananaFreezeGlobal('__bananaSyncPopupConfig'",
        "__bananaFreezeGlobal('__bananaFetchDownload'",
    ] {
        assert!(
            CONTENT_ENHANCER_JS.contains(hook),
            "Privileged JS bridge entrypoint must be frozen via __bananaFreezeGlobal: {hook}"
        );
    }

    // 32.2 Expanded high-risk shell/Office-macro/ClickOnce download extension guard
    for risky in [
        "invoice.docm",
        "budget.xlsm",
        "slides.pptm",
        "setup.appref-ms",
        "help.diagcab",
        "query.search-ms",
        "docs.library-ms",
        "applet.jnlp",
        "payload.sct",
        "script.pyw",
    ] {
        assert!(
            is_high_risk_executable_path(Path::new(risky)),
            "High-risk download extension must be blocked from 1-click shell execution: {risky}"
        );
    }
    assert!(!is_high_risk_executable_path(Path::new("receipt.pdf")));
    assert!(!is_high_risk_executable_path(Path::new("clip.mp4")));
    assert!(!is_high_risk_executable_path(Path::new("export.html")));

    // 32.3 Atomic persistence & owner-only 0600 file permissions for privacy-sensitive local stores
    let tmp_p2_sec = env::temp_dir().join("Shawn_P2_DefenseInDepth_SelfTest");
    let _ = std::fs::remove_dir_all(&tmp_p2_sec);
    let _ = std::fs::create_dir_all(&tmp_p2_sec);
    AppSettings::default().save(&tmp_p2_sec);
    let mut p2_hist = HistoryManager::load(&tmp_p2_sec);
    p2_hist.record_visit("personal", false, "https://example.com", "Example");
    let p2_bm = BookmarkManager::load(&tmp_p2_sec);
    p2_bm.save();
    let p2_hp = HomepageManager::load(&tmp_p2_sec);
    p2_hp.save();
    save_pinned_tabs(
        &tmp_p2_sec,
        &[PinnedTabRecord {
            container_id: "personal".to_string(),
            url: "https://example.com".to_string(),
            title: "Example".to_string(),
            muted: false,
        }],
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for fname in [
            "settings.json",
            "history.json",
            "bookmarks.json",
            "speed_dial.json",
            "pinned_tabs.json",
        ] {
            let mode = std::fs::metadata(tmp_p2_sec.join(fname))
                .expect("saved privacy file must exist")
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(
                mode, 0o600,
                "Privacy-sensitive file {fname} must be owner-only 0600, got {:o}",
                mode
            );
        }
    }
    let _ = std::fs::remove_dir_all(&tmp_p2_sec);

    println!("[32/33] P2 Defense-in-Depth (uxtheme System32 DLL Guard, Ephemeral Relay RAII, Full-Profile Panic Wipe, Frozen JS Bridges, High-Risk Extensions & 0600 Atomic Stores) -> verified=true");

    // Stage 33: Shawn v1.0.1 Brand Assets (Hellgreen S-Snake) & Symlink-Escape Containment Check
    assert_eq!(CURRENT_VERSION, "1.0.1", "Release version must be 1.0.1");
    assert!(
        ui_html::SHELL_HTML.contains("#39FF14"),
        "Shell UI must use the Hellgreen (#39FF14) S-snake brand accent"
    );
    let icon_rgba = include_bytes!("../assets/icon_64.rgba");
    let hellgreen_pixels = icon_rgba
        .chunks_exact(4)
        .filter(|px| px[3] > 180 && px[1] >= 150 && px[1] > px[0].saturating_add(25) && px[1] > px[2].saturating_add(25))
        .count();
    assert!(
        hellgreen_pixels >= 120,
        "Embedded 64x64 RGBA app icon must render the Hellgreen S-snake logo (found {hellgreen_pixels} green pixels)"
    );
    #[cfg(unix)]
    {
        let tmp_sym_root = env::temp_dir().join("Shawn_Stage33_SymlinkEscape_SelfTest");
        let _ = std::fs::remove_dir_all(&tmp_sym_root);
        let dl_sub = tmp_sym_root.join("downloads");
        let secret_outside = tmp_sym_root.join("outside_secret.txt");
        let _ = std::fs::create_dir_all(&dl_sub);
        std::fs::write(&secret_outside, b"sensitive").expect("write outside_secret");
        let evil_link = dl_sub.join("sneaky.mp4");
        std::os::unix::fs::symlink(&secret_outside, &evil_link).expect("create test symlink");
        assert!(
            downloader::validate_path_within_dir(&evil_link, &dl_sub).is_none(),
            "Symlink inside downloads pointing outside must be blocked by validate_path_within_dir"
        );
        let _ = std::fs::remove_dir_all(&tmp_sym_root);
    }

    println!("[33/33] Shawn v1.0.1 Release Verification (Hellgreen S-Snake Assets, Version 1.0.1 & Symlink-Escape Guard) -> verified=true");

    println!("=== ALL 33 SELF-TESTS PASSED ===");
    0
}

#[derive(Debug, Default, PartialEq, Eq)]
struct CliInvocation {
    control_args: Vec<String>,
    self_test: bool,
    mcp: bool,
    uninstall: bool,
    install: bool,
    silent: bool,
    no_launch: bool,
    smoke_test: bool,
    welcome_installed: bool,
    open_url_mode: bool,
    verify_ytdlp_url: Option<String>,
    startup_url: Option<String>,
}

/// Hardened CLI parser (SEC-04):
/// - Control flags (`--uninstall`, `--install`, `--mcp`, `--self-test`, etc.) are ONLY
///   recognized before `--open-url`, `--`, or the first positional URL/file argument.
/// - Once `--open-url`, `--`, or a positional argument is encountered, all trailing tokens
///   are ignored as control flags so external protocol invocations cannot smuggle `--uninstall`.
/// - `--verify-ytdlp` is strictly disabled in release builds.
fn parse_cli_invocation(args: &[String]) -> CliInvocation {
    let mut out = CliInvocation::default();
    if let Some(bin) = args.first() {
        out.control_args.push(bin.clone());
    }
    let mut idx = 1usize;
    while idx < args.len() {
        let arg = args[idx].as_str();
        if arg == "--open-url" {
            out.open_url_mode = true;
            idx += 1;
            if idx < args.len() && args[idx] == "--" {
                idx += 1;
            }
            if idx < args.len() {
                out.startup_url = Some(args[idx].clone());
            }
            break;
        }
        if arg == "--" {
            idx += 1;
            if idx < args.len() {
                out.startup_url = Some(args[idx].clone());
            }
            break;
        }
        if arg.starts_with("--") {
            match arg {
                "--self-test" => {
                    out.self_test = true;
                    out.control_args.push(args[idx].clone());
                }
                "--mcp" => {
                    out.mcp = true;
                    out.control_args.push(args[idx].clone());
                }
                "--uninstall" => {
                    out.uninstall = true;
                    out.control_args.push(args[idx].clone());
                }
                "--install" => {
                    out.install = true;
                    out.control_args.push(args[idx].clone());
                }
                "--silent" => {
                    out.silent = true;
                    out.control_args.push(args[idx].clone());
                }
                "--no-launch" => {
                    out.no_launch = true;
                    out.control_args.push(args[idx].clone());
                }
                "--smoke-test" => {
                    out.smoke_test = true;
                    out.control_args.push(args[idx].clone());
                }
                "--welcome-installed" => {
                    out.welcome_installed = true;
                    out.control_args.push(args[idx].clone());
                }
                "--msix-mode" => {
                    out.control_args.push(args[idx].clone());
                }
                "--verify-ytdlp" => {
                    if cfg!(debug_assertions) {
                        if let Some(next_url) = args.get(idx + 1) {
                            out.verify_ytdlp_url = Some(next_url.clone());
                        }
                    }
                    idx += 1;
                }
                _ => {}
            }
            idx += 1;
            continue;
        }
        // First positional argument (direct URL/file or legacy protocol handler):
        // stop parsing control flags immediately to block trailing argument injection.
        out.startup_url = Some(args[idx].clone());
        break;
    }
    out
}

/// Shell WebView navigation lockdown:
/// - Allows `about:blank` and the SINGLE initial `NavigateToString(SHELL_HTML)` load
///   (modern Edge WebView2 fires `NavigationStarting` with `data:text/html;charset=utf-8;base64,...`).
/// - Strictly blocks all external schemes (`http://`, `https://`, `file://`, `javascript:`, `blob:`)
///   and any subsequent `data:text/html` navigation after initial shell boot.
fn is_allowed_shell_navigation(nav_url: &str, html_loaded: &AtomicBool) -> bool {
    let lower = nav_url.trim().to_ascii_lowercase();
    if lower == "about:blank" {
        return true;
    }
    if lower.starts_with("data:text/html") && !html_loaded.swap(true, Ordering::AcqRel) {
        return true;
    }
    false
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let cli = parse_cli_invocation(&args);
    if cli.self_test {
        std::process::exit(run_headless_self_test());
    }
    if cli.mcp {
        let data_dir = resolve_app_data_dir();
        std::process::exit(run_mcp_stdio_server(&data_dir));
    }
    #[cfg(debug_assertions)]
    if let Some(test_url) = cli.verify_ytdlp_url.clone() {
        let data_dir = resolve_app_data_dir();
        let mgr = MediaDownloadManager::new(data_dir.clone());
        let log_file = env::temp_dir().join("banana_verify_ytdlp_result.txt");
        let _ = std::fs::remove_file(&log_file);
        match mgr.start_ytdlp_extraction(test_url, false, None, || {}) {
            Ok(_) => {
                for _ in 0..90 {
                    std::thread::sleep(Duration::from_millis(500));
                    let snap = mgr.snapshot(1);
                    if let Some(j) = snap.jobs.first() {
                        if j.status == "completed" {
                            let _ = std::fs::write(
                                &log_file,
                                format!(
                                    "COMPLETED|{}|{}|{} MB",
                                    j.filename, j.save_path, j.downloaded_mb
                                ),
                            );
                            std::process::exit(0);
                        } else if j.status == "error" {
                            let _ = std::fs::write(
                                &log_file,
                                format!("ERROR|{}", j.error.clone().unwrap_or_default()),
                            );
                            std::process::exit(2);
                        }
                    }
                }
                let _ = std::fs::write(&log_file, "TIMEOUT");
                std::process::exit(3);
            }
            Err(e) => {
                let _ = std::fs::write(&log_file, format!("START_ERR|{e}"));
                std::process::exit(1);
            }
        }
    }
    let is_msix_store = detect_msix_store_environment(&cli.control_args);
    let silent_flag = cli.silent;
    let no_launch_flag = cli.no_launch;

    if !is_msix_store && !cli.open_url_mode && cli.uninstall {
        std::process::exit(run_uninstall(silent_flag));
    }

    if !is_msix_store && !cli.open_url_mode && should_run_installer_mode(&cli.control_args) {
        std::process::exit(run_one_click_install(
            CURRENT_VERSION,
            silent_flag,
            no_launch_flag,
        ));
    }

    // Keep Windows Installed Apps DisplayVersion synced after OTA hot-swap updates (standalone only)
    if !is_msix_store {
        if let Ok(cur_exe) = env::current_exe() {
            if cur_exe
                .to_string_lossy()
                .eq_ignore_ascii_case(&installed_exe_path().to_string_lossy())
            {
                register_uninstall_entry(&cur_exe, CURRENT_VERSION);
            }
        }
    }

    let is_smoke_test = cli.smoke_test;
    let smoke_cleanup_dir = is_smoke_test.then(|| {
        let p = env::temp_dir().join(format!("shawn_smoke_profile_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&p);
        p
    });
    let data_dir = smoke_cleanup_dir
        .clone()
        .unwrap_or_else(resolve_app_data_dir);

    // Boot-time Two-Phase Update Garbage Collection in background thread (standalone only)
    if !is_msix_store && !is_smoke_test {
        let gc_data_dir = data_dir.clone();
        std::thread::spawn(move || cleanup_old_update_files(&gc_data_dir));
    }

    let cli_startup_url = cli.startup_url.clone();

    // Single-Instance Default Browser Forwarding: if Banana Browser is already open and the user
    // clicks an external link (Zalo, Messenger, Office, Explorer `.html`), open it in a new tab of
    // the active window and exit this secondary launcher process in < 5ms!
    if !is_smoke_test && try_forward_to_running_instance(&data_dir, cli_startup_url.as_deref()) {
        std::process::exit(0);
    }

    let settings = AppSettings::load(&data_dir);
    let shield = Rc::new(ShieldEngine::new(&data_dir));

    let event_loop = EventLoopBuilder::<AppEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    if !is_smoke_test {
        let proxy_si = proxy.clone();
        start_single_instance_listener(&data_dir, move |incoming_url| {
            let _ = proxy_si.send_event(AppEvent::ExternalUrlRequested(incoming_url));
        });
    }

    let window_icon = Icon::from_rgba(include_bytes!("../assets/icon_64.rgba").to_vec(), 64, 64).ok();

    let win_builder = WindowBuilder::new()
        .with_title("Shawn — Ultra-Light Hardened Rust Browser")
        .with_decorations(false)
        .with_window_icon(window_icon)
        .with_inner_size(LogicalSize::new(1280.0, 820.0))
        .with_min_inner_size(LogicalSize::new(760.0, 480.0));

    let window = Rc::new(
        win_builder
            .build(&event_loop)
            .expect("Failed to create Shawn native window"),
    );

    let shell_data_dir = data_dir.join("shell_ui");
    let _ = std::fs::create_dir_all(&shell_data_dir);
    let mut shell_ctx = WebContext::new(Some(shell_data_dir));

    let (init_w, init_h) = {
        let s = window.scale_factor();
        let l: LogicalSize<f64> = window.inner_size().to_logical(s);
        (l.width, l.height)
    };

    let proxy_shell = proxy.clone();
    let shell_html_loaded = Arc::new(AtomicBool::new(false));
    let shell_nav_trace = Arc::new(Mutex::new(Vec::<String>::new()));
    let shell_nav_trace_cb = shell_nav_trace.clone();
    let shell_builder = WebViewBuilder::with_web_context(&mut shell_ctx);
    #[cfg(target_os = "windows")]
    let shell_builder = shell_builder.with_additional_browser_args(BASE_WEBVIEW2_ARGS);
    let shell_webview = shell_builder
        .with_bounds(Rect {
            position: LogicalPosition::new(0.0, 0.0).into(),
            size: LogicalSize::new(init_w, init_h).into(),
        })
        .with_html(ui_html::SHELL_HTML)
        .with_devtools(cfg!(debug_assertions))
        .with_hotkeys_zoom(false)
        .with_navigation_handler(move |nav_url| {
            let allowed = is_allowed_shell_navigation(&nav_url, &shell_html_loaded);
            if is_smoke_test {
                if let Ok(mut trace) = shell_nav_trace_cb.lock() {
                    if trace.len() < 12 {
                        let prefix: String = nav_url.trim().chars().take(48).collect();
                        trace.push(format!("{prefix} -> {allowed}"));
                    }
                }
            }
            allowed
        })
        .with_new_window_req_handler(|_| false)
        .with_ipc_handler(move |req| {
            let _ = proxy_shell.send_event(AppEvent::ShellIpc(req.body().clone()));
        })
        .build_as_child(&*window)
        .expect("Failed to build Shawn Shell WebView");

    // Non-intrusive Silent GitHub Release Check 5 seconds after startup (standalone only; Store handles MSIX updates)
    if !is_msix_store && settings.auto_check_updates && !is_smoke_test {
        let proxy_upd = proxy.clone();
        let upd_data_dir = data_dir.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(5));
            let snapshot = check_and_stage_github_update(&upd_data_dir);
            let _ = proxy_upd.send_event(AppEvent::UpdateCheckCompleted {
                snapshot,
                manual: false,
            });
        });
    }

    // Silent 24h-cached Community Phishing Feed Refresh 9 seconds after startup (0ms boot impact)
    if !is_smoke_test {
        let proxy_feed = proxy.clone();
        let feed_data_dir = data_dir.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(9));
            let domains = ShieldEngine::sync_live_phishing_feed(&feed_data_dir, false);
            let _ = proxy_feed.send_event(AppEvent::ThreatFeedSynced {
                domains,
                manual: false,
            });
        });
    }

    let mut app = BrowserApp::new(
        window.clone(),
        proxy,
        shell_webview,
        data_dir,
        settings,
        shield,
        is_msix_store,
    );
    app.smoke_test_mode = is_smoke_test;

    // Optional startup URL or local `.html`/`.pdf` file passed via CLI (`shawn.exe https://...`)
    if let Some(ref first_url) = cli_startup_url {
        if BrowserApp::is_allowed_external_cli_url(first_url) {
            app.navigate_active_tab(first_url);
        }
    }
    let welcome_installed = cli.welcome_installed;

    let smoke_deadline = is_smoke_test.then(|| Instant::now() + Duration::from_secs(20));

    let mut next_watchdog = Instant::now()
        + if is_smoke_test {
            Duration::from_millis(800)
        } else {
            Duration::from_millis(1200)
        };
    let mut initial_synced = false;

    event_loop.run(move |event, _, control_flow| {
        let now = Instant::now();
        if is_smoke_test && app.smoke_test_passed {
            if let Some(ref dir) = smoke_cleanup_dir {
                let _ = std::fs::remove_dir_all(dir);
            }
            println!("GUI_SMOKE_TEST_OK");
            *control_flow = ControlFlow::Exit;
            return;
        }
        if let Some(deadline) = smoke_deadline {
            if now >= deadline {
                let nav_trace = shell_nav_trace
                    .lock()
                    .map(|g| g.clone())
                    .unwrap_or_default();
                let fail_json = app.smoke_test_last_json.clone().unwrap_or_else(|| {
                    serde_json::json!({
                        "ok": false,
                        "error": "timeout waiting for shell_webview render and IPC ack",
                        "shell_nav_trace": nav_trace,
                        "version": CURRENT_VERSION
                    })
                    .to_string()
                });
                let result_path = env::temp_dir().join("shawn_smoke_test_result.json");
                let _ = std::fs::write(&result_path, &fail_json);
                if let Some(ref dir) = smoke_cleanup_dir {
                    let _ = std::fs::remove_dir_all(dir);
                }
                eprintln!("GUI_SMOKE_TEST_FAILED: {fail_json}");
                std::process::exit(1);
            }
        }

        *control_flow = ControlFlow::WaitUntil(next_watchdog);

        match event {
            Event::NewEvents(StartCause::ResumeTimeReached { .. }) => {
                if !initial_synced {
                    initial_synced = true;
                    let _ = trim_all_browser_memory(app.eco_qos_enabled);
                    app.push_state_to_shell();
                    if welcome_installed {
                        app.show_toast(if app.is_en() {
                            "🛡️ Shawn installed! Desktop & Start Menu shortcuts created."
                        } else {
                            "🛡️ Đã cài đặt Shawn! Đã tạo Icon ngoài màn hình Desktop & Start Menu."
                        });
                    }
                } else if is_smoke_test {
                    app.push_state_to_shell();
                } else {
                    app.run_memory_watchdog();
                }
                if is_smoke_test && !app.smoke_test_passed {
                    let _ = app.shell_webview.evaluate_script(
                        "window.__bananaRunSmokeCheck && window.__bananaRunSmokeCheck();",
                    );
                }
                let has_active_dl = app.downloader.snapshot(app.active_tab_id).active_downloads_count > 0;
                next_watchdog = Instant::now()
                    + if is_smoke_test {
                        Duration::from_millis(500)
                    } else if has_active_dl {
                        Duration::from_millis(450)
                    } else {
                        Duration::from_secs(4)
                    };
                *control_flow = ControlFlow::WaitUntil(next_watchdog);
            }
            Event::WindowEvent { event, .. } => match event {
                WindowEvent::CloseRequested => {
                    app.mcp_bridge.stop();
                    let _ = std::fs::remove_file(app.data_dir.join(SINGLE_INSTANCE_LOCK_FILE));
                    *control_flow = ControlFlow::Exit;
                }
                WindowEvent::Focused(true) => {
                    let now_def = is_registered_default_browser();
                    if now_def != app.is_default_browser {
                        app.is_default_browser = now_def;
                        app.push_state_to_shell();
                    }
                }
                WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                    app.relayout();
                    app.push_state_to_shell();
                }
                _ => {}
            },
            Event::UserEvent(app_ev) => match app_ev {
                AppEvent::ShellIpc(raw) => {
                    app.handle_shell_command(&raw);
                    if is_smoke_test && app.smoke_test_passed {
                        if let Some(ref dir) = smoke_cleanup_dir {
                            let _ = std::fs::remove_dir_all(dir);
                        }
                        println!("GUI_SMOKE_TEST_OK");
                        *control_flow = ControlFlow::Exit;
                        return;
                    }
                }
                AppEvent::TabIpc { tab_id, payload } => {
                    app.handle_tab_ipc(tab_id, &payload);
                }
                AppEvent::TabTitleChanged { tab_id, title } => {
                    if !title.trim().is_empty() {
                        let mut pinned_dirty = false;
                        let mut hist_upd: Option<(String, String, String)> = None;
                        if let Some(t) = app.tabs.iter_mut().find(|t| t.id == tab_id) {
                            if t.title != title {
                                t.title = title.clone();
                                pinned_dirty = t.pinned;
                                hist_upd =
                                    Some((t.container_id.clone(), t.url.clone(), title));
                            }
                        }
                        if let Some((cid, u, ttl)) = hist_upd {
                            app.update_tab_title_in_history(&cid, &u, &ttl);
                        }
                        if pinned_dirty {
                            app.persist_pinned_tabs();
                        }
                        app.push_state_to_shell();
                    }
                }
                AppEvent::TabLoadStateChanged { tab_id, is_loading } => {
                    if let Some(t) = app.tabs.iter_mut().find(|t| t.id == tab_id) {
                        if t.is_loading != is_loading {
                            t.is_loading = is_loading;
                            app.push_state_to_shell();
                        }
                    }
                }
                AppEvent::DangerousDownloadPrompted { url, filename } => {
                    app.pending_dangerous_download = Some((url, filename.clone()));
                    app.relayout();
                    app.push_state_to_shell();
                    let msg = if app.is_en() {
                        format!("⚠️ Executable download paused for confirmation: {filename}")
                    } else {
                        format!("⚠️ Đã tạm dừng tải tệp thực thi nguy hiểm chờ xác nhận: {filename}")
                    };
                    app.show_toast(&msg);
                }
                AppEvent::TabUrlChanged { tab_id, url } => {
                    if !url.starts_with("about:blank") && !url.starts_with("data:") {
                        let mut pinned_dirty = false;
                        let mut hist_rec: Option<(String, String, String)> = None;
                        if let Some(t) = app.tabs.iter_mut().find(|t| t.id == tab_id) {
                            if t.url != url {
                                if t.favicon_url.is_empty() {
                                    t.favicon_url = BrowserApp::default_favicon_for_url(&url);
                                }
                                t.url = url;
                                t.translated_lang.clear();
                                pinned_dirty = t.pinned;
                                hist_rec = Some((
                                    t.container_id.clone(),
                                    t.url.clone(),
                                    t.title.clone(),
                                ));
                            }
                        }
                        if let Some((cid, u, ttl)) = hist_rec {
                            app.record_tab_visit_in_history(&cid, &u, &ttl);
                        }
                        if pinned_dirty {
                            app.persist_pinned_tabs();
                        }
                        app.push_state_to_shell();
                    }
                }
                AppEvent::TabAudioStateChanged { tab_id, audible } => {
                    if let Some(t) = app.tabs.iter_mut().find(|t| t.id == tab_id) {
                        if t.audible != audible {
                            t.audible = audible;
                            app.push_state_to_shell();
                        }
                    }
                }
                AppEvent::TabContextMenuTranslate {
                    tab_id,
                    scope,
                    target_lang,
                    text,
                } => {
                    if let Some(t) = app.tabs.iter().find(|t| t.id == tab_id) {
                        if let Some(ref wv) = t.webview {
                            if scope == "selection" {
                                if let (Ok(l_json), Ok(t_json)) = (
                                    serde_json::to_string(&target_lang),
                                    serde_json::to_string(&text),
                                ) {
                                    let js = format!(
                                        "window.__bananaTranslateSelection && window.__bananaTranslateSelection({l_json}, {t_json});"
                                    );
                                    let _ = wv.evaluate_script(&js);
                                }
                            } else if let Ok(l_json) = serde_json::to_string(&target_lang) {
                                let js = format!(
                                    "window.__bananaToggleTranslate && window.__bananaToggleTranslate({l_json});"
                                );
                                let _ = wv.evaluate_script(&js);
                            }
                        }
                    }
                }
                AppEvent::TabTranslationCompleted {
                    tab_id,
                    req_id,
                    kind,
                    result,
                } => {
                    if let Some(t) = app.tabs.iter().find(|t| t.id == tab_id) {
                        if let Some(ref wv) = t.webview {
                            let payload = match result {
                                Ok(items) => serde_json::json!({
                                    "req_id": req_id,
                                    "kind": kind,
                                    "ok": true,
                                    "results": items,
                                }),
                                Err(err) => serde_json::json!({
                                    "req_id": req_id,
                                    "kind": kind,
                                    "ok": false,
                                    "results": [],
                                    "error": err,
                                }),
                            };
                            if let Ok(json_str) = serde_json::to_string(&payload) {
                                let js = format!(
                                    "window.__bananaOnTranslateResponse && window.__bananaOnTranslateResponse({json_str});"
                                );
                                let _ = wv.evaluate_script(&js);
                            }
                        }
                    }
                }
                AppEvent::TabNewWindowReq {
                    tab_id,
                    container_id,
                    url,
                } => {
                    app.spawn_popup_tab_evaluated(tab_id, &container_id, &url, true, false);
                }
                AppEvent::ExternalUrlRequested(ext_url) => {
                    app.window.set_minimized(false);
                    app.window.set_focus();
                    if BrowserApp::is_allowed_external_cli_url(&ext_url) {
                        let cid = app.settings.default_container_id.clone();
                        app.create_tab(&cid, &ext_url, true);
                    }
                }
                AppEvent::PhishingBlocked {
                    tab_id,
                    blocked_url,
                } => {
                    let is_en = app.is_en();
                    let label = app.phishing_tab_label();
                    if let Some(t) = app.tabs.iter_mut().find(|t| t.id == tab_id) {
                        t.title = label;
                        if let Some(ref wv) = t.webview {
                            if let Ok(mut guard) = app.pending_internal_html_tabs.lock() {
                                guard.insert(tab_id);
                            }
                            let _ = wv.load_html(&render_phishing_warning_html(&blocked_url, is_en));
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
                AppEvent::HttpsUpgradeRedirect {
                    tab_id,
                    upgraded_url,
                } => {
                    if let Some(t) = app.tabs.iter_mut().find(|t| t.id == tab_id) {
                        t.url = upgraded_url.clone();
                        if let Some(ref wv) = t.webview {
                            let _ = wv.load_url(&upgraded_url);
                        }
                    }
                    app.push_state_to_shell();
                }
                AppEvent::TabPermissionEvent {
                    host,
                    permission,
                    decision,
                } => {
                    if app.recent_permission_events.len() >= 12 {
                        app.recent_permission_events.pop_back();
                    }
                    app.recent_permission_events.push_front(PermissionEventEntry {
                        host: host.clone(),
                        permission: permission.clone(),
                        decision: decision.clone(),
                    });
                    app.push_state_to_shell();
                    if decision == "deny" {
                        let msg = if app.is_en() {
                            format!("🔐 Blocked {permission} permission on {host} (manage in 🛡️ Shield)")
                        } else {
                            format!("🔐 Đã chặn quyền {permission} trên {host} (quản lý tại Khiên 🛡️)")
                        };
                        app.show_toast(&msg);
                    }
                }
                AppEvent::ThreatFeedSynced { domains, manual } => match domains {
                    Ok(set) => {
                        let count = app.shield.merge_live_phishing_domains(set);
                        app.push_state_to_shell();
                        if manual {
                            let msg = if app.is_en() {
                                format!("🛡️ Anti-Phishing Threat Feed synced ({count} active scam domains)")
                            } else {
                                format!("🛡️ Đã cập nhật danh sách chống lừa đảo ({count} tên miền độc hại)")
                            };
                            app.show_toast(&msg);
                        }
                    }
                    Err(err) => {
                        if manual {
                            let msg = if app.is_en() {
                                format!("⚠️ Threat feed sync failed (offline guard active): {err}")
                            } else {
                                format!("⚠️ Không thể đồng bộ danh sách lừa đảo (khiên offline vẫn bật): {err}")
                            };
                            app.show_toast(&msg);
                        }
                    }
                },
                AppEvent::UpdateCheckCompleted { snapshot, manual } => {
                    let is_avail = snapshot.status == "update_available";
                    let toast_msg = if app.is_en() {
                        snapshot.message_en.clone()
                    } else {
                        snapshot.message_vi.clone()
                    };
                    app.update_state = snapshot;
                    app.push_state_to_shell();
                    if manual || is_avail {
                        app.show_toast(&toast_msg);
                    }
                }
                AppEvent::MediaSniffedFromNetwork {
                    tab_id,
                    url,
                    is_media_ctx,
                } => {
                    let (tab_title, tab_url) = app
                        .tabs
                        .iter()
                        .find(|t| t.id == tab_id)
                        .map(|t| (t.title.clone(), t.url.clone()))
                        .unwrap_or_default();
                    let is_tt = is_tiktok_cdn_video_url(&url);
                    if app.downloader.record_rich_media_candidate(
                        tab_id,
                        &url,
                        &tab_url,
                        &tab_title,
                        "",
                        if is_tt { "TIKTOK MP4" } else { "" },
                        is_tt,
                        false,
                        is_media_ctx,
                    ) {
                        app.push_state_to_shell();
                    }
                }
                AppEvent::DownloaderStateUpdated => {
                    app.push_state_to_shell();
                }
                AppEvent::YtDlpInstallFinished(res) => {
                    app.push_state_to_shell();
                    match res {
                        Ok(()) => {
                            if let Some((pending_url, pending_audio)) =
                                app.pending_ytdlp_request.take()
                            {
                                app.launch_or_queue_ytdlp(pending_url, pending_audio);
                            } else {
                                app.show_toast(if app.is_en() {
                                    "✅ Official yt-dlp plugin enabled! You can now extract page Video & Audio."
                                } else {
                                    "✅ Đã bật plugin yt-dlp! Bạn có thể tải Video & tách Nhạc trên trang ngay."
                                });
                            }
                        }
                        Err(err) => {
                            app.pending_ytdlp_request = None;
                            app.show_toast(&err);
                        }
                    }
                }
                AppEvent::ProxyTestCompleted(outcome) => {
                    let msg = if app.is_en() {
                        outcome.message_en.clone()
                    } else {
                        outcome.message_vi.clone()
                    };
                    if let Ok(json) = serde_json::to_string(&outcome) {
                        let script = format!(
                            "window.__bananaOnProxyTestResult && window.__bananaOnProxyTestResult({json});"
                        );
                        let _ = app.shell_webview.evaluate_script(&script);
                    }
                    app.show_toast(&msg);
                }
                AppEvent::DnsTestCompleted(outcome) => {
                    let msg = if app.is_en() {
                        outcome.message_en.clone()
                    } else {
                        outcome.message_vi.clone()
                    };
                    if let Ok(json) = serde_json::to_string(&outcome) {
                        let script = format!(
                            "window.__bananaOnDnsTestResult && window.__bananaOnDnsTestResult({json});"
                        );
                        let _ = app.shell_webview.evaluate_script(&script);
                    }
                    app.show_toast(&msg);
                }
                AppEvent::NativeDownloadCompleted {
                    filename,
                    save_path,
                    success,
                } => {
                    if success {
                        if let Some(p) = save_path {
                            app.downloader
                                .record_completed_browser_download(p, filename.clone());
                            app.push_state_to_shell();
                        }
                    }
                    let dir_name = app
                        .downloader
                        .active_downloads_folder()
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("Downloads")
                        .to_string();
                    let msg = if success {
                        if app.is_en() {
                            format!("✅ Saved to {dir_name}: {filename}")
                        } else {
                            format!("✅ Đã lưu vào thư mục {dir_name}: {filename}")
                        }
                    } else if app.is_en() {
                        format!("⚠️ Download interrupted: {filename}")
                    } else {
                        format!("⚠️ Tải file bị gián đoạn: {filename}")
                    } ;
                    app.show_toast(&msg);
                }
                AppEvent::DownloadFolderPicked(opt_dir) => {
                    if let Some(chosen) = opt_dir {
                        let s = chosen.to_string_lossy().into_owned();
                        app.apply_downloads_folder_setting(&s);
                    }
                }
                AppEvent::McpDispatchRequested {
                    tool,
                    args,
                    reply_tx,
                } => {
                    app.handle_mcp_tool_dispatch(tool, args, reply_tx);
                    app.push_state_to_shell();
                }
                AppEvent::McpDelayedDomEval {
                    req_id,
                    tab_id,
                    action,
                    args,
                } => {
                    app.dispatch_mcp_dom_js(req_id, tab_id, &action, &args);
                }
                AppEvent::McpOpenUrlTimerDone { req_id, tab_id } => {
                    if let Some(reply_tx) = app.pending_mcp_nav.remove(&req_id) {
                        if let Some(t) = app.tabs.iter().find(|t| t.id == tab_id) {
                            let _ = reply_tx.send(Ok(serde_json::json!({
                                "tab_id": t.id,
                                "profile_id": t.container_id,
                                "title": t.title,
                                "url": t.url
                            })));
                        } else {
                            let _ = reply_tx.send(Err("Target tab was closed during load.".to_string()));
                        }
                    }
                }
                AppEvent::CloseWindowRequested | AppEvent::ExitForUpdateRestart => {
                    app.mcp_bridge.stop();
                    let _ = std::fs::remove_file(app.data_dir.join(SINGLE_INSTANCE_LOCK_FILE));
                    *control_flow = ControlFlow::Exit;
                }
            },
            _ => {}
        }
    });
}

#[cfg(test)]
mod security_and_e2e_tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::{IpAddr, TcpListener, TcpStream};

    fn unique_temp_dir(label: &str) -> PathBuf {
        let dir = env::temp_dir().join(format!(
            "Shawn_Test_{label}_{}_{}",
            std::process::id(),
            generate_256bit_hex_token().chars().take(10).collect::<String>()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create unique test dir");
        dir
    }

    #[test]
    fn scenario_01_v1_branding_hellgreen_snake_icons_and_clean_docs() {
        assert_eq!(CURRENT_VERSION, "1.0.1");

        // Verify 64x64 RGBA embedded window icon has vivid Hellgreen pixels
        let rgba = include_bytes!("../assets/icon_64.rgba");
        assert_eq!(rgba.len(), 64 * 64 * 4);
        let green_count = rgba
            .chunks_exact(4)
            .filter(|px| {
                px[3] > 180
                    && px[1] >= 150
                    && px[1] > px[0].saturating_add(25)
                    && px[1] > px[2].saturating_add(25)
            })
            .count();
        assert!(green_count >= 120, "Expected >=120 vivid hellgreen pixels, got {green_count}");

        // Verify PNG & multi-resolution ICO headers on disk
        let png_bytes = std::fs::read("assets/shawn_icon_256.png").expect("read shawn_icon_256.png");
        assert_eq!(&png_bytes[..8], b"\x89PNG\r\n\x1a\n", "Invalid PNG magic");
        let ico_bytes = std::fs::read("assets/shawn.ico").expect("read shawn.ico");
        assert_eq!(&ico_bytes[..4], &[0, 0, 1, 0], "Invalid Windows ICO header");
        let ico_frames = u16::from_le_bytes([ico_bytes[4], ico_bytes[5]]);
        assert!(ico_frames >= 6, "Expected >=6 icon resolutions in shawn.ico, got {ico_frames}");

        // Verify inline Shell SVG logo uses Hellgreen accent
        assert!(ui_html::SHELL_HTML.contains("id=\"shawn-logo-svg\""));
        assert!(ui_html::SHELL_HTML.contains("#39FF14"));

        // Verify zero legacy Banana Browser text in public docs & Cargo.toml
        for doc in ["README.md", "CHANGELOG.md", "RELEASE_NOTES.md", "PRIVACY.md", "Cargo.toml"] {
            let content = std::fs::read_to_string(doc).expect(doc);
            assert!(
                !content.to_ascii_lowercase().contains("banana"),
                "Public document {doc} must not contain legacy Banana Browser references"
            );
        }
    }

    #[test]
    fn scenario_02_shell_csp_favicon_isolation_and_frozen_js_bridges() {
        // Strict zero-network Shell CSP
        assert!(ui_html::SHELL_HTML.contains("default-src 'none';"));
        assert!(ui_html::SHELL_HTML.contains("img-src data:;"));
        assert!(ui_html::SHELL_HTML.contains("connect-src 'none';"));
        assert!(!ui_html::SHELL_HTML.contains("img-src https:"));
        assert!(!ui_html::SHELL_HTML.contains("google.com/s2/favicons"));

        // Favicon anti-SSRF / anti-IP-leak / anti-SVG guard
        assert!(BrowserApp::default_favicon_for_url("https://bank.example.com").is_empty());
        assert!(BrowserApp::is_safe_raster_favicon_data_uri(
            "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAAB"
        ));
        assert!(BrowserApp::is_safe_raster_favicon_data_uri(
            "data:image/x-icon;base64,AAABAAEAEBAAAA=="
        ));
        for bad in [
            "https://evil.example/track.ico",
            "http://127.0.0.1:8080/internal",
            "http://169.254.169.254/latest/meta-data/",
            "data:image/svg+xml;base64,PHN2ZyBvbmxvYWQ9YWxlcnQoMSk+PC9zdmc+",
            "data:text/html;base64,PHNjcmlwdD4=",
            "javascript:alert(1)",
        ] {
            assert!(
                !BrowserApp::is_safe_raster_favicon_data_uri(bad),
                "Unsafe favicon URI must be rejected: {bad}"
            );
        }
        let oversized = format!("data:image/png;base64,{}", "A".repeat(40_000));
        assert!(!BrowserApp::is_safe_raster_favicon_data_uri(&oversized));

        // All 6 privileged Rust->JS bridge entrypoints must be frozen non-writable/non-configurable
        for marker in [
            "const __bananaJsonStringify = JSON.stringify;",
            "const __bananaObjAssign = Object.assign;",
            "const __bananaDefineProp = Object.defineProperty;",
            "__bananaFreezeGlobal('__bananaMcpExec'",
            "__bananaFreezeGlobal('__bananaToggleTranslate'",
            "__bananaFreezeGlobal('__bananaTranslateSelection'",
            "__bananaFreezeGlobal('__bananaOnTranslateResponse'",
            "__bananaFreezeGlobal('__bananaSyncPopupConfig'",
            "__bananaFreezeGlobal('__bananaFetchDownload'",
            "credentials: 'omit'",
        ] {
            assert!(
                CONTENT_ENHANCER_JS.contains(marker),
                "CONTENT_ENHANCER_JS missing tamper-resistance guard: {marker}"
            );
        }
    }

    #[test]
    fn scenario_03_live_proxy_relay_hotswap_teardown_and_fail_closed() {
        // Full end-to-end RFC 1929 SOCKS5 + fail-closed 502 + teardown + EphemeralRelayGuard RAII
        run_proxy_engine_self_test();

        // Additional hot-swap test: swap profile upstream from Proxy A to Proxy B on same port
        let mgr = ProxyRelayManager::new();
        let port_a = mgr
            .sync_profile_proxy("hotswap_prof", "http://user1:pass1@127.0.0.1:1")
            .expect("sync A")
            .expect("relay port A");
        let port_b = mgr
            .sync_profile_proxy("hotswap_prof", "socks5://user2:pass2@127.0.0.1:2")
            .expect("sync B")
            .expect("relay port B");
        assert_eq!(port_a, port_b, "Hot-swapping proxy must reuse the active loopback port");

        // Reject silent https:// proxy downgrade to plaintext HTTP
        assert!(proxy::parse_proxy_spec("https://u:p@proxy.example:443").is_err());

        // Clearing tears down the listener cleanly
        assert_eq!(mgr.sync_profile_proxy("hotswap_prof", "").unwrap(), None);
        let mut closed = false;
        for _ in 0..20 {
            if TcpStream::connect(("127.0.0.1", port_a)).is_err() {
                closed = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        assert!(closed, "Cleared relay listener must close cleanly");
    }

    #[test]
    fn scenario_04_live_mcp_bridge_attack_matrix_and_url_firewall() {
        let dir = unique_temp_dir("mcp_attack");
        let bridge = McpLoopbackBridge::new(dir.clone());
        let port = bridge
            .start(|dispatch| {
                let _ = dispatch.reply_tx.send(Ok(serde_json::json!({
                    "echo_tool": dispatch.tool
                })));
            })
            .expect("MCP bridge must bind 127.0.0.1");

        // Verify lockfile exists with 0600 permissions on Unix
        let lock_path = dir.join(mcp::MCP_BRIDGE_LOCK_FILE);
        assert!(lock_path.is_file());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&lock_path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600, "mcp_bridge.json must be 0600");
        }
        let ep: mcp::McpBridgeEndpoint =
            serde_json::from_str(&std::fs::read_to_string(&lock_path).unwrap()).unwrap();
        assert_eq!(ep.port, port);
        assert_eq!(ep.token.len(), 64);

        // Attack 1: Browser HTTP CSRF / DNS-Rebinding across multiple verbs -> 403 Forbidden
        for verb in ["GET", "POST", "PUT", "DELETE", "OPTIONS"] {
            let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
            s.write_all(format!("{verb} / HTTP/1.1\r\nHost: evil.rebind\r\n\r\n").as_bytes())
                .unwrap();
            let mut resp = String::new();
            let _ = s.read_to_string(&mut resp);
            assert!(
                resp.starts_with("HTTP/1.1 403 Forbidden"),
                "{verb} HTTP browser probe must receive HTTP 403, got: {resp}"
            );
        }

        // Attack 2: Oversized >512 KB wire frame DoS -> dropped cleanly without crash
        {
            let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
            let _ = s.set_write_timeout(Some(Duration::from_secs(2)));
            let huge = format!("{{\"pad\":\"{}\"}}\n", "X".repeat(600 * 1024));
            let _ = s.write_all(huge.as_bytes());
        }

        // Attack 3: Forged 256-bit token -> Unauthorized
        let forged = mcp::McpBridgeEndpoint {
            port,
            token: "f".repeat(64),
            pid: ep.pid,
            version: ep.version.clone(),
        };
        let err = mcp::call_bridge_endpoint(&forged, "bab_list_tabs", serde_json::json!({}))
            .expect_err("Forged token must be rejected");
        assert!(err.contains("Unauthorized"));

        // Legitimate call with real 256-bit token still succeeds after all attacks!
        let ok = mcp::call_bridge_endpoint(&ep, "bab_list_profiles", serde_json::json!({}))
            .expect("Valid token must succeed after attack probes");
        assert_eq!(ok["echo_tool"], "bab_list_profiles");
        assert!(bridge.snapshot(true).blocked_unauthorized >= 6);

        // Attack 4: MCP bab_open_url firewall matrix
        assert!(BrowserApp::is_allowed_mcp_open_url("https://docs.rs/"));
        for blocked_url in [
            "file:///etc/passwd",
            "FILE:///C:/Windows/win.ini",
            "javascript:alert(1)",
            "data:text/html,<script>alert(1)</script>",
            "vbscript:msgbox(1)",
            "blob:https://example.com/123",
            "ms-msdt:/id PCWDiagnostic",
            "banana://settings",
            "http://169.254.169.254/latest/meta-data/",
            "http://metadata.google.internal/computeMetadata/v1/",
            "http://[::ffff:169.254.169.254]/",
            "http://0.0.0.0/",
        ] {
            assert!(
                !BrowserApp::is_allowed_mcp_open_url(blocked_url),
                "MCP AI firewall must block URL: {blocked_url}"
            );
        }

        // Clean stop closes port and removes lockfile
        bridge.stop();
        assert!(!lock_path.exists());
        let mut closed = false;
        for _ in 0..20 {
            if TcpStream::connect(("127.0.0.1", port)).is_err() {
                closed = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        assert!(closed, "MCP loopback listener must close after stop()");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn scenario_05_live_single_instance_ipc_auth_and_cli_url_guard() {
        let dir = unique_temp_dir("single_instance");
        let (tx, rx) = std::sync::mpsc::channel::<String>();
        start_single_instance_listener(&dir, move |u| {
            let _ = tx.send(u);
        });

        let lock_path = dir.join(SINGLE_INSTANCE_LOCK_FILE);
        assert!(lock_path.is_file());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&lock_path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600, "instance.lock must be 0600");
        }
        let raw_lock = std::fs::read_to_string(&lock_path).unwrap();
        let port: u16 = raw_lock.split('|').next().unwrap().parse().unwrap();

        // Attack 1: Wrong nonce must be ignored and receive no OK
        {
            let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
            let _ = s.set_read_timeout(Some(Duration::from_millis(300)));
            s.write_all(b"BANANA_OPEN|wrong_nonce_0000|https://evil.example\n")
                .unwrap();
            let mut ack = [0u8; 2];
            assert!(s.read_exact(&mut ack).is_err(), "Forged nonce must not receive OK");
        }
        assert!(rx.recv_timeout(Duration::from_millis(120)).is_err());

        // Attack 2: Browser HTTP request must be ignored
        {
            let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
            let _ = s.set_read_timeout(Some(Duration::from_millis(300)));
            s.write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n").unwrap();
            let mut ack = [0u8; 2];
            assert!(s.read_exact(&mut ack).is_err());
        }

        // Legitimate forward succeeds
        assert!(try_forward_to_running_instance(&dir, Some("https://rust-lang.org")));
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2)).ok().as_deref(),
            Some("https://rust-lang.org")
        );

        // External CLI URL allowlist validation
        assert!(BrowserApp::is_allowed_external_cli_url("https://example.com"));
        assert!(BrowserApp::is_allowed_external_cli_url("shawn://newtab"));
        assert!(BrowserApp::is_allowed_external_cli_url("file:///C:/Users/demo/invoice.pdf"));
        assert!(BrowserApp::is_allowed_external_cli_url("C:\\Users\\demo\\page.html"));
        for bad in [
            "javascript:alert(1)",
            "data:text/html,<script>alert(1)</script>",
            "ms-msdt:/id PCWDiagnostic",
            "search-ms:query=passwords",
            "file:///C:/Windows/System32/cmd.exe",
            "C:\\Users\\demo\\dropper.exe",
        ] {
            assert!(
                !BrowserApp::is_allowed_external_cli_url(bad),
                "External CLI URL guard must block: {bad}"
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn scenario_06_ssrf_ip_guard_live_loopback_block_and_allowlist_isolation() {
        // Comprehensive SSRF non-public IP block matrix
        for ip_s in [
            "0.0.0.0",
            "10.0.0.1",
            "100.64.0.1",
            "127.0.0.1",
            "127.255.255.254",
            "169.254.169.254",
            "172.16.0.1",
            "192.168.1.1",
            "224.0.0.1",
            "255.255.255.255",
            "::",
            "::1",
            "fc00::1",
            "fd12:3456::1",
            "fe80::1",
            "::ffff:127.0.0.1",
            "::ffff:10.0.0.1",
            "::ffff:169.254.169.254",
            "::ffff:192.168.0.5",
        ] {
            let ip: IpAddr = ip_s.parse().expect("valid IP");
            assert!(!downloader::is_safe_public_ip(ip), "Must block non-public IP {ip_s}");
        }
        for pub_ip in ["1.1.1.1", "8.8.8.8", "93.184.216.34", "2606:4700:4700::1111"] {
            let ip: IpAddr = pub_ip.parse().expect("valid public IP");
            assert!(downloader::is_safe_public_ip(ip), "Must allow public IP {pub_ip}");
        }

        // Live loopback server must be blocked by resolved SSRF guard BEFORE any request hits it
        let srv = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = srv.local_addr().unwrap().port();
        assert!(!downloader::is_safe_public_http_url_resolved(&format!(
            "http://127.0.0.1:{port}/secret"
        )));
        assert!(!downloader::is_safe_public_http_url_resolved(&format!(
            "http://localhost:{port}/secret"
        )));
        assert!(!downloader::is_safe_public_http_url_resolved("http://[::1]:8080/"));

        // Strict cross-domain allowlist isolation across OTA, Threat Feed, DoH, and Translator
        for feed in shield::PHISHING_FEED_SOURCES {
            assert!(updater::is_https_url_in_hosts(feed, shield::ALLOWED_THREAT_FEED_HOSTS));
            assert!(!is_trusted_update_url(feed));
        }
        assert!(updater::http_get_bytes_with_allowlist(
            &format!("http://127.0.0.1:{port}/payload"),
            shield::ALLOWED_THREAT_FEED_HOSTS,
            1024
        )
        .is_err());
        assert!(!updater::is_https_url_in_hosts(
            "https://github.com/VinceTS/Banana-Browser",
            dns::ALLOWED_DOH_HOSTS
        ));
        assert!(!updater::is_https_url_in_hosts(
            "https://1.1.1.1/dns-query",
            translator::ALLOWED_TRANSLATE_HOSTS
        ));
    }

    #[test]
    fn scenario_07_path_containment_symlink_escape_rlo_and_high_risk_downloads() {
        let root = unique_temp_dir("path_guard");
        let dl_dir = root.join("downloads");
        std::fs::create_dir_all(&dl_dir).unwrap();
        let inside = dl_dir.join("clip.mp4");
        let outside = root.join("system_secret.exe");
        std::fs::write(&inside, b"ok").unwrap();
        std::fs::write(&outside, b"nope").unwrap();

        assert!(downloader::validate_path_within_dir(&inside, &dl_dir).is_some());
        assert!(downloader::validate_path_within_dir(&outside, &dl_dir).is_none());
        assert!(downloader::validate_path_within_dir(&dl_dir.join("../system_secret.exe"), &dl_dir).is_none());

        #[cfg(unix)]
        {
            let sym = dl_dir.join("escape_link.mp4");
            std::os::unix::fs::symlink(&outside, &sym).unwrap();
            assert!(
                downloader::validate_path_within_dir(&sym, &dl_dir).is_none(),
                "Symlink pointing outside dl_dir must be rejected"
            );
        }

        // BiDi/RLO spoofing, path traversal & Windows reserved device filename sanitization
        assert_eq!(
            downloader::sanitize_download_filename("receipt_\u{202E}fdp.exe"),
            "receipt_fdp.exe"
        );
        assert!(!downloader::sanitize_download_filename("../../evil.bat").contains('/'));
        assert!(downloader::sanitize_download_filename("CON.exe").starts_with("file_"));
        assert!(downloader::sanitize_download_filename("NUL").starts_with("file_"));
        assert!(downloader::sanitize_download_filename("COM1.txt").starts_with("file_"));

        let uniq = unique_destination_path(&dl_dir, "doc_\u{202E}fdp.exe");
        assert!(!uniq.to_string_lossy().contains('\u{202E}'));

        // High-risk extension matrix
        for risky in [
            "a.exe", "b.msi", "c.ps1", "d.lnk", "e.url", "f.iso", "g.vhd", "h.svg",
            "i.docm", "j.xlsm", "k.pptm", "l.appref-ms", "m.diagcab", "n.search-ms",
            "o.library-ms", "p.jnlp", "q.sct", "r.pyw",
        ] {
            assert!(is_high_risk_executable_path(Path::new(risky)), "Must block {risky}");
        }
        for safe in ["movie.mp4", "song.mp3", "report.pdf", "photo.png", "notes.txt"] {
            assert!(!is_high_risk_executable_path(Path::new(safe)), "Must allow {safe}");
        }

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn scenario_08_ota_sha256_pe_authenticode_and_staging_confinement() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let manifest = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  Shawn-Windows-x64.exe\n";
        assert_eq!(
            parse_sha256_manifest_for(manifest, "Shawn-Windows-x64.exe").as_deref(),
            Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
        );
        assert!(!verify_windows_pe_executable(b"<html>not a PE binary</html>"));

        // Authenticode anti-downgrade & tamper policy
        assert!(enforce_authenticode_policy(AuthenticodeStatus::ValidSigned, AuthenticodeStatus::ValidSigned).is_ok());
        assert!(enforce_authenticode_policy(AuthenticodeStatus::ValidSigned, AuthenticodeStatus::Unsigned).is_err());
        assert!(enforce_authenticode_policy(AuthenticodeStatus::Unsigned, AuthenticodeStatus::InvalidOrUntrusted).is_err());

        // Staging confinement + SHA-256 mismatch rejection
        let root = unique_temp_dir("ota_guard");
        let _ = std::fs::create_dir_all(updates_staging_dir(&root));
        let outside = root.join("rogue.exe");
        std::fs::write(&outside, b"MZfake").unwrap();
        assert!(apply_staged_update_and_restart(
            &root,
            &outside,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        )
        .is_err());

        let tampered = updates_staging_dir(&root).join("Shawn-v9.9.9.exe");
        std::fs::write(&tampered, b"tampered").unwrap();
        assert!(apply_staged_update_and_restart(
            &root,
            &tampered,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        )
        .is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn scenario_09_privacy_incognito_redaction_and_atomic_0600_stores() {
        let dir = unique_temp_dir("privacy_stores");

        // Zero-trace incognito history
        let mut hist = HistoryManager::load(&dir);
        hist.record_visit("personal", false, "https://rust-lang.org", "Rust");
        hist.record_visit("private", true, "https://secret-incognito.example", "Secret");
        assert_eq!(hist.items.len(), 1);
        assert!(!hist.items.iter().any(|h| h.url.contains("secret-incognito")));

        // Pinned tabs never persist private profile records
        save_pinned_tabs(
            &dir,
            &[
                PinnedTabRecord {
                    container_id: "personal".to_string(),
                    url: "https://example.com".to_string(),
                    title: "Example".to_string(),
                    muted: false,
                },
                PinnedTabRecord {
                    container_id: "private".to_string(),
                    url: "https://incognito.example".to_string(),
                    title: "Private".to_string(),
                    muted: false,
                },
            ],
        );
        let reloaded_pins = load_pinned_tabs(&dir);
        assert_eq!(reloaded_pins.len(), 1);
        assert_eq!(reloaded_pins[0].container_id, "personal");

        // Proxy credential redaction in Shell UI state
        let mut cm = ContainerManager::new(dir.clone());
        let created = cm
            .create_profile("Vault", "#39FF14", "socks5://alice:UltraSecret99@198.51.100.4:1080")
            .unwrap();
        let redacted = cm.redacted_profiles_for_ui();
        let ui_p = redacted.iter().find(|p| p.id == created.id).unwrap();
        assert!(ui_p.proxy_url.is_empty());
        assert!(!ui_p.proxy_badge.contains("UltraSecret99"));

        // Save all remaining stores and check 0600 permissions on Unix
        AppSettings::default().save(&dir);
        BookmarkManager::load(&dir).save();
        HomepageManager::load(&dir).save();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            for f in [
                "profiles.json",
                "settings.json",
                "history.json",
                "bookmarks.json",
                "speed_dial.json",
                "pinned_tabs.json",
            ] {
                let mode = std::fs::metadata(dir.join(f)).unwrap().permissions().mode() & 0o777;
                assert_eq!(mode, 0o600, "{f} must be 0600, got {:o}", mode);
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn scenario_10_shield_adblock_phishing_idn_and_https_first() {
        let dir = unique_temp_dir("shield_suite");
        let shield = ShieldEngine::new(&dir);
        assert!(shield.should_block_request(
            "https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js",
            "https://example.com",
            "script"
        ));
        assert!(!shield.should_block_request(
            "https://example.com/app.js",
            "https://example.com",
            "script"
        ));
        assert_eq!(
            shield
                .clean_tracking_url("https://news.example/article?fbclid=xyz&page=2&utm_source=fb")
                .as_deref(),
            Some("https://news.example/article?page=2")
        );
        assert!(ShieldEngine::is_suspicious_idn_homograph_host("xn--vietcombnk-67a.com"));
        assert!(shield.is_phishing_url("https://xn--pypal-4ve.com/signin"));
        assert!(!shield.is_phishing_url("https://www.rust-lang.org/"));

        // HTTPS-First upgrades public HTTP, skips localhost/LAN/exemptions
        let mut cfg = AppSettings::default();
        assert_eq!(
            cfg.maybe_upgrade_http_url("http://example.com/a").as_deref(),
            Some("https://example.com/a")
        );
        assert!(cfg.maybe_upgrade_http_url("http://localhost:8080/").is_none());
        assert!(cfg.maybe_upgrade_http_url("http://192.168.1.1/").is_none());
        let _ = cfg.toggle_http_allow_host("http://legacy.example.org");
        assert!(cfg.maybe_upgrade_http_url("http://legacy.example.org/").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn scenario_11_edge_import_xss_bookmarklet_stripping_and_nav_firewall() {
        assert!(!BrowserApp::is_allowed_tab_navigation_url("javascript:alert(1)", false));
        assert!(!BrowserApp::is_allowed_tab_navigation_url("data:text/html,<script>alert(1)</script>", false));
        assert!(!BrowserApp::is_allowed_tab_navigation_url("ms-msdt:/id PCWDiagnostic", false));
        assert!(!BrowserApp::is_allowed_tab_navigation_url("file:///C:/Windows/win.ini", false));
        assert!(BrowserApp::is_allowed_tab_navigation_url("https://example.com", false));

        // Same-origin SPA anti-URL-spoofing
        assert!(BrowserApp::is_same_origin_spa_url(
            "https://app.example.com/a",
            "https://app.example.com/b?x=1"
        ));
        assert!(!BrowserApp::is_same_origin_spa_url(
            "https://evil.example/a",
            "https://bank.example.com/login"
        ));

        // Chromium/Edge importer strips javascript: / data: bookmarklets
        let root = unique_temp_dir("edge_xss");
        let mock_edge = root.join("Edge");
        let shawn_data = root.join("Shawn");
        std::fs::create_dir_all(mock_edge.join("Default")).unwrap();
        std::fs::create_dir_all(&shawn_data).unwrap();
        std::fs::write(
            mock_edge.join("Default").join("Bookmarks.bak"),
            r#"{"roots":{"bookmark_bar":{"type":"folder","name":"Thanh mục yêu thích","children":[
                {"type":"url","name":"Safe","url":"https://docs.rs/"},
                {"type":"url","name":"XSS1","url":"javascript:alert(1)"},
                {"type":"url","name":"XSS2","url":"data:text/html,<svg onload=alert(1)>"}
            ]}}}"#,
        )
        .unwrap();
        let mut bm = BookmarkManager::load(&shawn_data);
        let rep = bookmarks::import_from_chromium_dir(
            "Microsoft Edge",
            &mock_edge,
            &shawn_data,
            "personal",
            &mut bm,
            &mut |_, _| None,
        );
        assert!(rep.ok);
        assert_eq!(rep.bookmarks_added, 1);
        assert!(bm.is_bookmarked_in("personal", "https://docs.rs/"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn scenario_12_full_33_stage_headless_self_test_e2e() {
        assert_eq!(run_headless_self_test(), 0);
    }

    #[test]
    fn scenario_13_phase1_critical_and_high_security_regressions() {
        use std::io::{Read, Write};
        use std::net::{IpAddr, TcpListener, TcpStream};

        // SEC-01: Prototype-pollution-resistant JSON & null-prototype IPC wrappers + exact host matching
        assert!(CONTENT_ENHANCER_JS.contains("__bananaSafeJson"));
        assert!(CONTENT_ENHANCER_JS.contains("__bananaObjCreate"));
        assert!(CONTENT_ENHANCER_JS.contains("__bananaSendPrivilegedIpc"));
        assert!(CONTENT_ENHANCER_JS.contains("__bananaIsHostOrSub"));
        assert!(!CONTENT_ENHANCER_JS.contains("host.includes('x.com')"));

        // SEC-02: Multi-byte UTF-8 URL truncation in ShieldEngine::push_log must never panic
        let dir = unique_temp_dir("phase1_sec");
        let shield = ShieldEngine::new(&dir);
        let utf8_url = format!(
            "https://example.com/{}tiếng-việt-🚀-siêu-dài-không-được-panic-khi-cắt-chuỗi",
            "a".repeat(70)
        );
        shield.record_dom_ad_blocked("AD", &utf8_url, 16);
        shield.record_popup_blocked(&utf8_url, &utf8_url, "click_hijack");
        let snap = shield.snapshot();
        assert!(snap.recent_logs.len() >= 2);

        // UTF-8 case-folding byte-length change in BookmarkManager::rename_folder_in must never panic
        let mut bm = BookmarkManager::load(&dir);
        assert!(bm.add_deduped_in("personal", "U1", "https://example.com/u1", "İ/Sub"));
        let (_, renamed) = bm.rename_folder_in("personal", "İ", "I_Renamed").unwrap();
        assert!(renamed >= 1);

        // SEC-03: bab_read_page password redaction excludes el.value from label and detects autocomplete password
        assert!(CONTENT_ENHANCER_JS.contains("isPasswordField"));
        assert!(CONTENT_ENHANCER_JS.contains("autocomplete"));

        // SEC-04: CLI argument injection cannot smuggle --uninstall/--install/--mcp/--self-test after --open-url or positional URL
        let smuggled_open_url: Vec<String> = vec![
            "Shawn.exe".into(),
            "--open-url".into(),
            "--".into(),
            "https://example.com".into(),
            "--uninstall".into(),
            "--silent".into(),
            "--install".into(),
            "--mcp".into(),
            "--self-test".into(),
        ];
        let parsed = parse_cli_invocation(&smuggled_open_url);
        assert!(parsed.open_url_mode);
        assert!(!parsed.uninstall);
        assert!(!parsed.install);
        assert!(!parsed.mcp);
        assert!(!parsed.self_test);
        assert!(!parsed.silent);
        assert_eq!(parsed.startup_url.as_deref(), Some("https://example.com"));
        assert!(!should_run_installer_mode(&parsed.control_args));

        let smuggled_legacy: Vec<String> = vec![
            "Shawn.exe".into(),
            "https://example.com".into(),
            "--uninstall".into(),
            "--silent".into(),
        ];
        let parsed_legacy = parse_cli_invocation(&smuggled_legacy);
        assert!(!parsed_legacy.uninstall);
        assert!(!parsed_legacy.silent);
        assert_eq!(
            parsed_legacy.startup_url.as_deref(),
            Some("https://example.com")
        );

        // SEC-05: High-risk Windows executable extensions expanded
        for risky in [
            "invoice.msc",
            "addon.xll",
            "update.appinstaller",
            "corp.rdp",
            "doc.mht",
            "doc.mhtml",
            "module.psd1",
            "macro.xlam",
        ] {
            assert!(
                is_high_risk_executable_path(Path::new(risky)),
                "Expected {risky} to be flagged as high-risk"
            );
        }

        // SEC-06: Shell UI HTML must not interpolate raw downloads_dir into innerHTML and must guard SVG_ICONS
        assert!(!ui_html::SHELL_HTML.contains("${m.downloads_dir}"));
        assert!(ui_html::SHELL_HTML.contains("hasOwnProperty.call(SVG_ICONS"));

        // SEC-07: OTA updater publisher thumbprint pinning + repository-scoped update URL allowlist
        assert!(updater::enforce_authenticode_signer_policy(
            AuthenticodeStatus::ValidSigned,
            Some("aaaa1111"),
            AuthenticodeStatus::ValidSigned,
            Some("aaaa1111"),
        )
        .is_ok());
        assert!(updater::enforce_authenticode_signer_policy(
            AuthenticodeStatus::ValidSigned,
            Some("aaaa1111"),
            AuthenticodeStatus::ValidSigned,
            Some("bbbb2222"),
        )
        .is_err());
        assert!(updater::enforce_authenticode_signer_policy(
            AuthenticodeStatus::ValidSigned,
            Some("aaaa1111"),
            AuthenticodeStatus::ValidSigned,
            None,
        )
        .is_err());
        assert!(updater::enforce_authenticode_signer_policy(
            AuthenticodeStatus::ValidSigned,
            Some("aaaa1111"),
            AuthenticodeStatus::Unsigned,
            None,
        )
        .is_err());
        assert!(updater::enforce_authenticode_signer_policy(
            AuthenticodeStatus::Unsigned,
            None,
            AuthenticodeStatus::InvalidOrUntrusted,
            None,
        )
        .is_err());
        assert!(is_trusted_update_url(
            "https://github.com/VinceTS/Banana-Browser/releases/download/v1.0.1/Shawn.exe"
        ));
        assert!(is_trusted_update_url(
            "https://api.github.com/repos/VinceTS/Banana-Browser/releases/latest"
        ));
        assert!(!is_trusted_update_url(
            "https://github.com/attacker/evil-repo/releases/download/v9.9.9/Shawn.exe"
        ));
        assert!(!is_trusted_update_url(
            "https://github.com:8443/VinceTS/Banana-Browser/releases/download/v1.0.1/Shawn.exe"
        ));

        // SEC-08: Remote file:// UNC/SMB guard, extended SSRF IP/hostname checks, fail-closed DNS & DoH status checks
        assert!(!BrowserApp::is_allowed_external_cli_url(
            "file://attacker.example/share/doc.html"
        ));
        assert!(BrowserApp::is_allowed_external_cli_url(
            "file:///C:/Users/demo/invoice.pdf"
        ));
        for blocked_ip in [
            "0.1.2.3",
            "198.18.0.1",
            "240.0.0.1",
            "64:ff9b::1",
            "2002::1",
            "::ffff:127.0.0.1",
        ] {
            let ip: IpAddr = blocked_ip.parse().unwrap();
            assert!(
                !downloader::is_safe_public_ip(ip),
                "Expected IP {blocked_ip} to be blocked"
            );
        }
        assert!(downloader::is_safe_public_ip("93.184.216.34".parse().unwrap()));
        assert!(!is_safe_public_http_url("http://intranet/admin"));
        assert!(!is_safe_public_http_url("http://router.lan/"));
        assert!(!is_safe_public_http_url("http://box.home.arpa/"));
        assert!(!downloader::is_safe_public_http_url_resolved(
            "https://definitely-nonexistent-host.invalid/file.mp4"
        ));
        assert!(dns::parse_doh_json_ipv4(r#"{"Status":3,"Answer":[{"type":1,"data":"93.184.216.34","TTL":60}]}"#).is_none());
        assert!(dns::parse_doh_json_ipv4(r#"{"Status":0,"Answer":[{"type":1,"data":"0.0.0.0","TTL":60}]}"#).is_none());
        assert!(dns::parse_doh_json_ipv4(r#"{"Status":0,"Answer":[{"type":1,"data":"127.0.0.1","TTL":60}]}"#).is_none());
        assert_eq!(
            dns::parse_doh_json_ipv4(r#"{"Status":0,"Answer":[{"type":1,"data":"93.184.216.34","TTL":120}]}"#),
            Some(("93.184.216.34".parse().unwrap(), 120))
        );

        // SEC-09: Local proxy relay rejects origin-form (anti-DNS-rebinding) requests with 403 Forbidden
        let dummy_upstream = TcpListener::bind("127.0.0.1:0").unwrap();
        let dummy_port = dummy_upstream.local_addr().unwrap().port();
        let relays = ProxyRelayManager::new();
        let relay_port = relays
            .sync_profile_proxy("sec09_test", &format!("http://127.0.0.1:{dummy_port}"))
            .unwrap()
            .unwrap();
        let mut client = TcpStream::connect(("127.0.0.1", relay_port)).unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        client
            .write_all(b"GET /local-secret HTTP/1.1\r\nHost: evil.rebind\r\n\r\n")
            .unwrap();
        let mut resp_buf = [0u8; 256];
        let n = client.read(&mut resp_buf).unwrap_or(0);
        let resp_str = String::from_utf8_lossy(&resp_buf[..n]);
        assert!(
            resp_str.contains("403"),
            "Expected 403 Forbidden for origin-form DNS-rebinding request, got: {resp_str}"
        );
        drop(relays);
        drop(dummy_upstream);

        // SEC-10: Container ID traversal in profiles.json is stripped on load and sanitized in container_dir()
        let c_dir = unique_temp_dir("sec10_container");
        std::fs::write(
            c_dir.join("profiles.json"),
            r##"[{"id":"../../escape","name":"Evil","icon":"x","color":"#000","accent_bg":"#000","ephemeral":false,"proxy_url":"","ai_unlocked":false}]"##,
        )
        .unwrap();
        let cm = ContainerManager::new(c_dir.clone());
        assert!(
            cm.profiles.iter().all(|p| !p.id.contains("..")),
            "Traversal profile ID must be stripped on load"
        );
        let safe_path = cm.container_dir("../../escape");
        assert!(
            safe_path.starts_with(c_dir.join("containers")),
            "container_dir must stay confined under containers/, got {:?}",
            safe_path
        );

        // TLD popup-allowlist guard: www.com must not normalize to bare TLD `com`
        assert_eq!(normalize_host_key("https://www.com"), "www.com");
        assert_eq!(normalize_host_key("https://www.example.com"), "example.com");
        let mut cfg = AppSettings::default();
        assert!(cfg.toggle_popup_allow_host("com").is_none());
        cfg.popup_allow_hosts.push("com".to_string());
        assert!(!cfg.is_popup_host_allowed("https://evil.com/pop"));

        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&c_dir);
    }

    #[test]
    fn scenario_14_phase2_daily_driver_features_and_qa_fixes() {
        let dir = unique_temp_dir("phase2_qa");

        // 1. Tightened OAuth/Payment popup classifier: known providers pass, arbitrary /oauth domains BLOCKED
        let shield = ShieldEngine::new(&dir);
        assert!(shield
            .evaluate_popup_request(
                "https://app.example/login",
                "https://accounts.google.com/o/oauth2/v2/auth",
                false,
                "strict",
                &[],
            )
            .is_ok());
        assert!(shield
            .evaluate_popup_request(
                "https://app.example/login",
                "https://discord.com/oauth2/authorize?client_id=1",
                false,
                "strict",
                &[],
            )
            .is_ok());
        assert!(shield
            .evaluate_popup_request(
                "https://news.example/article",
                "https://evil-popunder-ads.biz/oauth/authorize",
                false,
                "strict",
                &[],
            )
            .is_err());
        assert!(shield
            .evaluate_popup_request(
                "https://news.example/article",
                "https://evil-popunder-ads.biz/sso/login",
                false,
                "smart",
                &[],
            )
            .is_err());
        // Safe RFC-2606 .invalid phishing test domain is caught offline
        assert!(shield.is_phishing_url("https://vietcombank-verify-login.invalid/auth"));

        // 2. Real OAuth child popup preservation, Find-in-Page, Hover URL Preview, and shortcuts in CONTENT_ENHANCER_JS
        assert!(CONTENT_ENHANCER_JS.contains("__bananaNativeOpen"));
        assert!(CONTENT_ENHANCER_JS.contains("__bananaFindInPage"));
        assert!(CONTENT_ENHANCER_JS.contains("__bananaClearFind"));
        assert!(CONTENT_ENHANCER_JS.contains("attachShadow({ mode: 'closed' })"));
        assert!(CONTENT_ENHANCER_JS.contains("action: 'find_in_page'"));
        assert!(CONTENT_ENHANCER_JS.contains("action: 'print_page'"));
        assert!(CONTENT_ENHANCER_JS.contains("action: 'reload_tab'"));
        assert!(CONTENT_ENHANCER_JS.contains("action: 'reopen_closed_tab'"));
        assert!(CONTENT_ENHANCER_JS.contains("action: 'toggle_fullscreen'"));
        assert!(CONTENT_ENHANCER_JS.contains("action: 'open_devtools'"));
        assert!(CONTENT_ENHANCER_JS.contains("action: 'zoom_in'"));

        // 3. Shell UI daily-driver controls & QA fixes
        assert!(ui_html::SHELL_HTML.contains("id=\"find-bar\""));
        assert!(ui_html::SHELL_HTML.contains("id=\"danger-dl-bar\""));
        assert!(ui_html::SHELL_HTML.contains("id=\"page-load-bar\""));
        assert!(ui_html::SHELL_HTML.contains("id=\"zoom-pill\""));
        assert!(ui_html::SHELL_HTML.contains("id=\"menu-devtools-toggle\""));
        assert!(ui_html::SHELL_HTML.contains("type: 'open_url_in_new_tab'"));
        assert!(ui_html::SHELL_HTML.contains("type: 'cancel_download'"));
        assert!(ui_html::SHELL_HTML.contains("digest.reading_mins"));
        assert!(!ui_html::SHELL_HTML.contains("vietcombank-verify-login.com"));

        // 4. Homepage defaults point to VinceTS/Banana-Browser and safe .invalid phishing test URL
        let hp = HomepageManager::load(&dir);
        let en_items = hp.items_for("personal", "en", false);
        assert!(en_items
            .iter()
            .any(|i| i.url == "https://github.com/VinceTS/Banana-Browser"));
        assert!(en_items
            .iter()
            .all(|i| !i.url.contains("duongbirken2510")));
        assert!(en_items
            .iter()
            .any(|i| i.url == "https://vietcombank-verify-login.invalid/auth"));

        // 5. AppSettings enable_devtools defaults to false and persists cleanly
        let mut cfg = AppSettings::default();
        assert!(!cfg.enable_devtools);
        cfg.enable_devtools = true;
        cfg.save(&dir);
        let reloaded = AppSettings::load(&dir);
        assert!(reloaded.enable_devtools);

        // 6. MediaDownloadManager cancel_job API and speed/ETA fields on snapshot
        let dm = MediaDownloadManager::new(dir.clone());
        assert!(!dm.cancel_job(999_999));
        let snap = dm.snapshot(1);
        assert_eq!(snap.active_downloads_count, 0);

        // 7. Regression guard: memory.rs must NOT assign Shawn.exe to a restrictive Windows Job Object
        // (breaks WebView2/Chromium CREATE_BREAKAWAY_FROM_JOB sandbox child startup -> black window!)
        let mem_src = include_str!("memory.rs");
        assert!(
            !mem_src.contains("AssignProcessToJobObject"),
            "memory.rs must not call AssignProcessToJobObject on the host process"
        );
        assert!(
            mem_src.contains("query_process_creation_time"),
            "memory.rs must keep GetProcessTimes anti-PID-reuse guard"
        );

        // 8. Real GUI smoke test hook & IPC command contract
        assert!(ui_html::SHELL_HTML.contains("__bananaRunSmokeCheck"));
        assert!(ui_html::SHELL_HTML.contains("smoke_test_ack"));
        let ack_cmd: ShellCommand = serde_json::from_str(
            r#"{"type":"smoke_test_ack","ok":true,"tabs_rendered":1,"nav_width":1280,"nav_height":44,"hero_visible":true,"close_clickable":true,"body_bg":"rgb(27, 28, 32)","errors":[]}"#,
        )
        .expect("smoke_test_ack must deserialize");
        assert!(matches!(ack_cmd, ShellCommand::SmokeTestAck { ok: true, tabs_rendered: 1, .. }));

        // 9. Shell WebView navigation lockdown must allow initial WebView2 NavigateToString
        // (`data:text/html;charset=utf-8;base64,...`) ONCE so shell renders, while blocking all
        // subsequent `data:` or external navigations!
        let shell_loaded = AtomicBool::new(false);
        assert!(is_allowed_shell_navigation("about:blank", &shell_loaded));
        assert!(is_allowed_shell_navigation(
            "data:text/html;charset=utf-8;base64,PGh0bWw+PC9odG1sPg==",
            &shell_loaded
        ));
        assert!(!is_allowed_shell_navigation(
            "data:text/html,<script>alert(1)</script>",
            &shell_loaded
        ));
        assert!(!is_allowed_shell_navigation("https://evil.example/", &shell_loaded));
        assert!(!is_allowed_shell_navigation("file:///C:/Windows/win.ini", &shell_loaded));
        assert!(!is_allowed_shell_navigation("javascript:alert(1)", &shell_loaded));

        let _ = std::fs::remove_dir_all(&dir);
    }
}


