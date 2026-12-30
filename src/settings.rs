use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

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

pub fn normalize_host_key(raw: &str) -> String {
    let trimmed = raw.trim().to_ascii_lowercase();
    let host_part = if trimmed.contains("://") {
        url::Url::parse(&trimmed)
            .ok()
            .and_then(|u| u.host_str().map(|s| s.to_string()))
            .unwrap_or_default()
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
    host_part
        .trim_start_matches("www.")
        .trim_matches('.')
        .to_string()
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
        }
    }
}

impl AppSettings {
    pub fn effective_home_url(&self) -> String {
        let trimmed = self.custom_home_url.trim();
        if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("banana://newtab") {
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
                parsed.popup_allow_hosts = parsed
                    .popup_allow_hosts
                    .into_iter()
                    .map(|h| normalize_host_key(&h))
                    .filter(|h| !h.is_empty())
                    .collect();
                parsed.popup_allow_hosts.sort();
                parsed.popup_allow_hosts.dedup();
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
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, json);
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
        self.popup_allow_hosts
            .iter()
            .any(|allowed| key == *allowed || key.ends_with(&format!(".{allowed}")))
    }

    /// Toggles a host in `popup_allow_hosts`. Returns `Some(true)` if added, `Some(false)` if removed.
    pub fn toggle_popup_allow_host(&mut self, raw_url_or_host: &str) -> Option<(String, bool)> {
        let key = normalize_host_key(raw_url_or_host);
        if key.is_empty() {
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
}
