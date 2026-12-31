use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::net::IpAddr;
use std::path::PathBuf;

/// Per-site WebView2 permission overrides (`"ask"` | `"allow"` | `"deny"`).
/// By default, Banana enforces privacy-first defaults:
/// - `camera`, `microphone`: `"ask"` (prompt user explicitly)
/// - `geolocation`, `notifications`, `clipboard`: `"deny"` (stop spam & silent clipboard theft)
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SitePermissionPolicy {
    #[serde(default = "default_perm_ask")]
    pub camera: String,
    #[serde(default = "default_perm_ask")]
    pub microphone: String,
    #[serde(default = "default_perm_deny")]
    pub geolocation: String,
    #[serde(default = "default_perm_deny")]
    pub notifications: String,
    #[serde(default = "default_perm_deny")]
    pub clipboard: String,
}

fn default_perm_ask() -> String {
    "ask".to_string()
}

fn default_perm_deny() -> String {
    "deny".to_string()
}

pub fn normalize_permission_decision(raw: &str, fallback: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "allow" => "allow".to_string(),
        "deny" | "block" => "deny".to_string(),
        "ask" | "default" => "ask".to_string(),
        _ => fallback.to_string(),
    }
}

impl Default for SitePermissionPolicy {
    fn default() -> Self {
        Self {
            camera: default_perm_ask(),
            microphone: default_perm_ask(),
            geolocation: default_perm_deny(),
            notifications: default_perm_deny(),
            clipboard: default_perm_deny(),
        }
    }
}

impl SitePermissionPolicy {
    pub fn sanitize(&mut self) {
        self.camera = normalize_permission_decision(&self.camera, "ask");
        self.microphone = normalize_permission_decision(&self.microphone, "ask");
        self.geolocation = normalize_permission_decision(&self.geolocation, "deny");
        self.notifications = normalize_permission_decision(&self.notifications, "deny");
        self.clipboard = normalize_permission_decision(&self.clipboard, "deny");
    }

    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub fn decision_for(&self, permission: &str) -> &str {
        match permission {
            "camera" => self.camera.as_str(),
            "microphone" => self.microphone.as_str(),
            "geolocation" => self.geolocation.as_str(),
            "notifications" => self.notifications.as_str(),
            "clipboard" => self.clipboard.as_str(),
            _ => "deny",
        }
    }

    pub fn set_decision(&mut self, permission: &str, raw_decision: &str) -> bool {
        match permission {
            "camera" => {
                self.camera = normalize_permission_decision(raw_decision, "ask");
                true
            }
            "microphone" => {
                self.microphone = normalize_permission_decision(raw_decision, "ask");
                true
            }
            "geolocation" => {
                self.geolocation = normalize_permission_decision(raw_decision, "deny");
                true
            }
            "notifications" => {
                self.notifications = normalize_permission_decision(raw_decision, "deny");
                true
            }
            "clipboard" => {
                self.clipboard = normalize_permission_decision(raw_decision, "deny");
                true
            }
            _ => false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AppSettings {
    /// UI language: `"en"` (default for international open-source release) or `"vi"`.
    #[serde(default = "default_lang")]
    pub language: String,
    /// Hard Gaming RAM Cap in MB (0 = disabled).
    #[serde(default = "default_ram_cap")]
    pub gaming_ram_cap_mb: u64,
    /// Default isolated container ID for new tabs.
    #[serde(default = "default_container")]
    pub default_container_id: String,
    /// Automatically check GitHub Releases silently 5s after startup.
    #[serde(default = "default_true")]
    pub auto_check_updates: bool,
    /// 1-Click Secure DNS (DoH + TLS 1.3 ECH) mode: `"off"` | `"cloudflare"` | `"adguard"` | `"google"`.
    #[serde(default = "default_dns_mode")]
    pub secure_dns_mode: String,
    /// Omnibox default search engine: `"google"` | `"brave"` | `"duckduckgo"` | `"bing"`.
    #[serde(default = "default_search_engine")]
    pub search_engine: String,
    /// Show the 28px Bookmarks Bar under the Omnibox when bookmarks exist.
    #[serde(default = "default_true")]
    pub show_bookmarks_bar: bool,
    /// Compact Icon-Only mode on the 28px Bookmarks Bar so 25-35+ links fit on one row.
    #[serde(default)]
    pub compact_bookmarks_bar: bool,
    /// Optional user-configured default download folder (empty string = OS default `Downloads`).
    #[serde(default)]
    pub custom_downloads_dir: String,
    /// Optional custom Home URL when clicking the Home button (empty or `banana://newtab` = Speed Dial).
    #[serde(default)]
    pub custom_home_url: String,
    /// Open `custom_home_url` automatically on startup when configured.
    #[serde(default)]
    pub open_home_on_startup: bool,
    /// Smart Popup & Click-Hijack Blocker mode: `"smart"` (default) | `"strict"` | `"off"`.
    #[serde(default = "default_popup_mode")]
    pub popup_block_mode: String,
    /// User-whitelisted hostnames allowed to open popups freely (lowercase, without `www.`).
    #[serde(default)]
    pub popup_allow_hosts: Vec<String>,
    /// Browser UI & website color theme: `"dark"` (default) | `"light"` | `"system"`.
    #[serde(default = "default_theme")]
    pub theme: String,
    /// Local Bab AI MCP Loopback Bridge (`127.0.0.1` + 256-bit Token + Profile Firewall). Default: `false` (Opt-in).
    #[serde(default)]
    pub mcp_enabled: bool,
    /// Windows Defender SmartScreen + Mark-of-the-Web (`Zone.Identifier`) Malware Guard. Default: `true`.
    #[serde(default = "default_true")]
    pub malware_smartscreen_guard: bool,
    /// Automatically upgrade public `http://` navigations to `https://` (skipping localhost/LAN/exempted hosts). Default: `true`.
    #[serde(default = "default_true")]
    pub https_first_mode: bool,
    /// Hosts explicitly exempted from automatic HTTPS-First upgrade (lowercase, without `www.`).
    #[serde(default)]
    pub http_allow_hosts: Vec<String>,
    /// Per-host WebView2 permission overrides (Camera, Microphone, Geolocation, Notifications, Clipboard).
    #[serde(default)]
    pub site_permissions: HashMap<String, SitePermissionPolicy>,
    /// Native WebView2 Tracking Prevention level (`"balanced"` default | `"strict"` | `"off"`).
    #[serde(default = "default_tracking_prevention")]
    pub tracking_prevention_level: String,
    /// Advertise W3C Global Privacy Control (`navigator.globalPrivacyControl = true`). Default: `true`.
    #[serde(default = "default_true")]
    pub global_privacy_control: bool,
    /// Allow opening Chromium/WebView2 DevTools (F12 / Inspect) on content tabs in release builds. Default: `false`.
    #[serde(default)]
    pub enable_devtools: bool,
}

fn default_lang() -> String {
    "en".to_string()
}

fn default_ram_cap() -> u64 {
    800
}

fn default_container() -> String {
    "personal".to_string()
}

fn default_true() -> bool {
    true
}

fn default_dns_mode() -> String {
    "off".to_string()
}

fn default_search_engine() -> String {
    "google".to_string()
}

fn default_popup_mode() -> String {
    "smart".to_string()
}

fn default_theme() -> String {
    "dark".to_string()
}

fn default_tracking_prevention() -> String {
    "balanced".to_string()
}

pub fn normalize_host_key(raw: &str) -> String {
    let trimmed = raw.trim().to_ascii_lowercase();
    let host_part = if trimmed.contains("://") {
        url::Url::parse(&trimmed)
            .ok()
            .and_then(|u| u.host_str().map(|s| s.to_string()))
            .unwrap_or_default()
    } else if trimmed.starts_with('[') {
        trimmed
            .split(']')
            .next()
            .unwrap_or("")
            .trim_start_matches('[')
            .to_string()
    } else {
        trimmed
            .split('/')
            .next()
            .unwrap_or("")
            .split(':')
            .next()
            .unwrap_or("")
            .to_string()
    };
    let clean = host_part.trim_matches('.');
    // Only strip leading `www.` when a multi-label domain remains (prevents `www.com` -> `com` TLD wildcard!)
    let without_www = match clean.strip_prefix("www.") {
        Some(rest) if rest.contains('.') => rest,
        _ => clean,
    };
    without_www.trim_matches('.').to_string()
}

fn is_local_or_lan_host(host: &str) -> bool {
    let h = host.trim().trim_matches(['[', ']']).to_ascii_lowercase();
    if h.is_empty()
        || h == "localhost"
        || h.ends_with(".localhost")
        || h.ends_with(".local")
        || h.ends_with(".lan")
        || h.ends_with(".internal")
        || h.ends_with(".home.arpa")
        || !h.contains('.')
    {
        return true;
    }
    if let Ok(ip) = h.parse::<IpAddr>() {
        return match ip {
            IpAddr::V4(v4) => {
                v4.is_loopback()
                    || v4.is_private()
                    || v4.is_link_local()
                    || v4.is_unspecified()
                    || (v4.octets()[0] == 100 && (v4.octets()[1] & 0xC0) == 64)
            }
            IpAddr::V6(v6) => {
                v6.is_loopback()
                    || v6.is_unspecified()
                    || (v6.segments()[0] & 0xfe00) == 0xfc00
                    || (v6.segments()[0] & 0xffc0) == 0xfe80
            }
        };
    }
    false
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            language: default_lang(),
            gaming_ram_cap_mb: default_ram_cap(),
            default_container_id: default_container(),
            auto_check_updates: true,
            secure_dns_mode: default_dns_mode(),
            search_engine: default_search_engine(),
            show_bookmarks_bar: true,
            compact_bookmarks_bar: false,
            custom_downloads_dir: String::new(),
            custom_home_url: String::new(),
            open_home_on_startup: false,
            popup_block_mode: default_popup_mode(),
            popup_allow_hosts: Vec::new(),
            theme: default_theme(),
            mcp_enabled: false,
            malware_smartscreen_guard: true,
            https_first_mode: true,
            http_allow_hosts: Vec::new(),
            site_permissions: HashMap::new(),
            tracking_prevention_level: default_tracking_prevention(),
            global_privacy_control: true,
            enable_devtools: false,
        }
    }
}

impl AppSettings {
    pub fn effective_home_url(&self) -> String {
        let trimmed = self.custom_home_url.trim();
        if trimmed.is_empty()
            || trimmed.eq_ignore_ascii_case("banana://newtab")
            || trimmed.eq_ignore_ascii_case("shawn://newtab")
        {
            "banana://newtab".to_string()
        } else {
            trimmed.to_string()
        }
    }

    pub fn load(data_dir: &PathBuf) -> Self {
        let path = data_dir.join("settings.json");
        if let Ok(raw) = fs::read_to_string(&path) {
            if let Ok(mut parsed) = serde_json::from_str::<AppSettings>(&raw) {
                if parsed.language != "en" && parsed.language != "vi" {
                    parsed.language = "en".to_string();
                }
                if !matches!(
                    parsed.search_engine.as_str(),
                    "google" | "brave" | "duckduckgo" | "bing"
                ) {
                    parsed.search_engine = "google".to_string();
                }
                if !matches!(
                    parsed.popup_block_mode.as_str(),
                    "smart" | "strict" | "off"
                ) {
                    parsed.popup_block_mode = "smart".to_string();
                }
                if !matches!(parsed.theme.as_str(), "dark" | "light" | "system") {
                    parsed.theme = "dark".to_string();
                }
                if !matches!(
                    parsed.tracking_prevention_level.as_str(),
                    "balanced" | "strict" | "off"
                ) {
                    parsed.tracking_prevention_level = "balanced".to_string();
                }
                parsed.popup_allow_hosts = parsed
                    .popup_allow_hosts
                    .into_iter()
                    .map(|h| normalize_host_key(&h))
                    .filter(|h| !h.is_empty())
                    .collect();
                parsed.popup_allow_hosts.sort();
                parsed.popup_allow_hosts.dedup();

                parsed.http_allow_hosts = parsed
                    .http_allow_hosts
                    .into_iter()
                    .map(|h| normalize_host_key(&h))
                    .filter(|h| !h.is_empty())
                    .collect();
                parsed.http_allow_hosts.sort();
                parsed.http_allow_hosts.dedup();

                let mut clean_perms = HashMap::new();
                for (raw_host, mut pol) in parsed.site_permissions.into_iter().take(500) {
                    let key = normalize_host_key(&raw_host);
                    if !key.is_empty() {
                        pol.sanitize();
                        if !pol.is_default() {
                            clean_perms.insert(key, pol);
                        }
                    }
                }
                parsed.site_permissions = clean_perms;
                return parsed;
            }
        }
        let defaults = Self::default();
        defaults.save(data_dir);
        defaults
    }

    pub fn save(&self, data_dir: &PathBuf) {
        let _ = fs::create_dir_all(data_dir);
        let path = data_dir.join("settings.json");
        let tmp_path = data_dir.join("settings.json.tmp");
        if let Ok(json) = serde_json::to_string_pretty(self) {
            if fs::write(&tmp_path, json).is_ok() {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = fs::set_permissions(&tmp_path, fs::Permissions::from_mode(0o600));
                }
                if fs::rename(&tmp_path, &path).is_err() {
                    let _ = fs::remove_file(&path);
                    let _ = fs::rename(&tmp_path, &path);
                }
            }
        }
    }

    pub fn is_en(&self) -> bool {
        self.language != "vi"
    }

    pub fn is_popup_host_allowed(&self, raw_url_or_host: &str) -> bool {
        let key = normalize_host_key(raw_url_or_host);
        if key.is_empty() {
            return false;
        }
        self.popup_allow_hosts.iter().any(|allowed| {
            allowed.contains('.') && (key == *allowed || key.ends_with(&format!(".{allowed}")))
        })
    }

    /// Toggles a host in `popup_allow_hosts`. Returns `Some(true)` if added, `Some(false)` if removed.
    pub fn toggle_popup_allow_host(&mut self, raw_url_or_host: &str) -> Option<(String, bool)> {
        let key = normalize_host_key(raw_url_or_host);
        if key.is_empty() || !key.contains('.') {
            return None;
        }
        if let Some(pos) = self.popup_allow_hosts.iter().position(|h| *h == key) {
            self.popup_allow_hosts.remove(pos);
            Some((key, false))
        } else {
            if self.popup_allow_hosts.len() < 200 {
                self.popup_allow_hosts.push(key.clone());
                self.popup_allow_hosts.sort();
                self.popup_allow_hosts.dedup();
            }
            Some((key, true))
        }
    }

    pub fn is_http_host_allowed(&self, raw_url_or_host: &str) -> bool {
        let key = normalize_host_key(raw_url_or_host);
        if key.is_empty() {
            return false;
        }
        self.http_allow_hosts.iter().any(|h| *h == key)
    }

    pub fn toggle_http_allow_host(&mut self, raw_url_or_host: &str) -> Option<(String, bool)> {
        let key = normalize_host_key(raw_url_or_host);
        if key.is_empty() {
            return None;
        }
        if let Some(pos) = self.http_allow_hosts.iter().position(|h| *h == key) {
            self.http_allow_hosts.remove(pos);
            Some((key, false))
        } else {
            if self.http_allow_hosts.len() < 200 {
                self.http_allow_hosts.push(key.clone());
                self.http_allow_hosts.sort();
                self.http_allow_hosts.dedup();
            }
            Some((key, true))
        }
    }

    /// Returns an upgraded `https://` URL when HTTPS-First mode is active and `raw_url` targets
    /// a public `http://` site that is not localhost/LAN and not explicitly exempted by the user.
    pub fn maybe_upgrade_http_url(&self, raw_url: &str) -> Option<String> {
        if !self.https_first_mode {
            return None;
        }
        let Ok(mut parsed) = url::Url::parse(raw_url.trim()) else {
            return None;
        };
        if parsed.scheme() != "http" {
            return None;
        }
        // Preserve explicit non-80 HTTP ports (e.g. dev/admin appliances on :8080)
        if let Some(port) = parsed.port() {
            if port != 80 {
                return None;
            }
        }
        let Some(host) = parsed.host_str() else {
            return None;
        };
        if is_local_or_lan_host(host) || self.is_http_host_allowed(host) {
            return None;
        }
        if parsed.set_scheme("https").is_ok() {
            let _ = parsed.set_port(None);
            Some(parsed.into())
        } else {
            None
        }
    }

    pub fn policy_for_host(&self, raw_url_or_host: &str) -> SitePermissionPolicy {
        let key = normalize_host_key(raw_url_or_host);
        if key.is_empty() {
            return SitePermissionPolicy::default();
        }
        self.site_permissions
            .get(&key)
            .cloned()
            .unwrap_or_default()
    }

    pub fn set_site_permission(
        &mut self,
        raw_url_or_host: &str,
        permission: &str,
        decision: &str,
    ) -> Option<(String, SitePermissionPolicy)> {
        let key = normalize_host_key(raw_url_or_host);
        if key.is_empty() {
            return None;
        }
        let mut pol = self
            .site_permissions
            .get(&key)
            .cloned()
            .unwrap_or_default();
        if !pol.set_decision(permission, decision) {
            return None;
        }
        if pol.is_default() {
            self.site_permissions.remove(&key);
        } else if self.site_permissions.len() < 500 || self.site_permissions.contains_key(&key) {
            self.site_permissions.insert(key.clone(), pol.clone());
        }
        Some((key, pol))
    }

    pub fn reset_site_permissions(&mut self, raw_url_or_host: &str) -> Option<String> {
        let key = normalize_host_key(raw_url_or_host);
        if key.is_empty() {
            return None;
        }
        self.site_permissions.remove(&key);
        Some(key)
    }
}
