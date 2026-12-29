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
}
