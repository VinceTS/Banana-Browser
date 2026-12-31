use crate::bookmarks::effective_bookmark_container_id;
use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use url::Url;

const MAX_HISTORY_ENTRIES: usize = 1500;
const UI_SNAPSHOT_HISTORY_LIMIT: usize = 220;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: u64,
    pub url: String,
    pub title: String,
    pub host: String,
    pub container_id: String,
    pub visit_count: u32,
    pub last_visited: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
struct HistoryDiskFile {
    #[serde(default)]
    next_id: u64,
    #[serde(default)]
    items: Vec<HistoryEntry>,
}

pub struct HistoryManager {
    data_dir: PathBuf,
    next_id: u64,
    pub items: Vec<HistoryEntry>,
}

fn unix_now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Normalizes HTTP/HTTPS/file URLs for deduplication so `https://vnexpress.net/` and `https://vnexpress.net`
/// merge into one clean frecency record while preserving path/query case where significant.
pub fn normalize_history_url(raw_url: &str) -> Option<(String, String)> {
    let trimmed = raw_url.trim();
    if trimmed.is_empty()
        || trimmed.starts_with("banana://")
        || trimmed.starts_with("shawn://")
        || trimmed.starts_with("about:")
        || trimmed.starts_with("data:")
        || trimmed.starts_with("javascript:")
        || trimmed.starts_with("blob:")
    {
        return None;
    }
    let parsed = Url::parse(trimmed).ok()?;
    if !matches!(parsed.scheme(), "http" | "https" | "file") {
        return None;
    }
    let host = parsed
        .host_str()
        .unwrap_or("")
        .trim_start_matches("www.")
        .to_ascii_lowercase();
    if matches!(parsed.scheme(), "http" | "https") && host.is_empty() {
        return None;
    }

    let mut canonical = parsed.to_string();
    // Strip trailing slash ONLY on root origin (`https://vnexpress.net/` -> `https://vnexpress.net`)
    if parsed.path() == "/" && parsed.query().is_none() && parsed.fragment().is_none() {
        canonical = canonical.trim_end_matches('/').to_string();
    }
    Some((canonical, host))
}

fn history_dedup_key(url: &str) -> String {
    url.trim().trim_end_matches('/').to_ascii_lowercase()
}

fn is_meaningful_title(title: &str, host: &str, url: &str) -> bool {
    let t = title.trim();
    if t.is_empty() || t.eq_ignore_ascii_case("about:blank") || t.eq_ignore_ascii_case("new tab") || t.eq_ignore_ascii_case("tab mới") {
        return false;
    }
    let t_low = t.to_ascii_lowercase();
    t_low != host && t_low != url.to_ascii_lowercase()
}

impl HistoryManager {
    pub fn load(data_dir: &Path) -> Self {
        let path = data_dir.join("history.json");
        if let Ok(raw) = fs::read_to_string(&path) {
            if let Ok(mut parsed) = serde_json::from_str::<HistoryDiskFile>(&raw) {
                parsed
                    .items
                    .sort_by(|a, b| b.last_visited.cmp(&a.last_visited));
                if parsed.items.len() > MAX_HISTORY_ENTRIES {
                    parsed.items.truncate(MAX_HISTORY_ENTRIES);
                }
                let max_id = parsed.items.iter().map(|i| i.id).max().unwrap_or(0);
                return Self {
                    data_dir: data_dir.to_path_buf(),
                    next_id: parsed.next_id.max(max_id + 1).max(1),
                    items: parsed.items,
                };
            }
        }
        Self {
            data_dir: data_dir.to_path_buf(),
            next_id: 1,
            items: Vec::new(),
        }
    }

    pub fn save(&self) {
        let _ = fs::create_dir_all(&self.data_dir);
        let disk = HistoryDiskFile {
            next_id: self.next_id,
            items: self.items.clone(),
        };
        if let Ok(json) = serde_json::to_string(&disk) {
            let final_path = self.data_dir.join("history.json");
            let tmp_path = self.data_dir.join("history.json.tmp");
            if fs::write(&tmp_path, &json).is_ok() {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = fs::set_permissions(&tmp_path, fs::Permissions::from_mode(0o600));
                }
                if fs::rename(&tmp_path, &final_path).is_err() {
                    let _ = fs::remove_file(&final_path);
                    let _ = fs::rename(&tmp_path, &final_path);
                }
            }
        }
    }

    /// Records a webpage visit inside `container_id` (strictly skipped for Private/Incognito tabs!).
    pub fn record_visit(
        &mut self,
        container_id: &str,
        is_incognito: bool,
        raw_url: &str,
        raw_title: &str,
    ) -> bool {
        if is_incognito || container_id.trim().eq_ignore_ascii_case("private") {
            return false;
        }
        let Some((canonical_url, host)) = normalize_history_url(raw_url) else {
            return false;
        };
        let cid = effective_bookmark_container_id(container_id);
        let key = history_dedup_key(&canonical_url);
        let now = unix_now_secs();
        let clean_title: String = raw_title.trim().chars().take(120).collect();

        if let Some(pos) = self
            .items
            .iter()
            .position(|e| e.container_id == cid && history_dedup_key(&e.url) == key)
        {
            let mut entry = self.items.remove(pos);
            // Debounce rapid SPA/PageLoad duplicate events within 12s so 1 page open = 1 visit
            if now.saturating_sub(entry.last_visited) >= 12 {
                entry.visit_count = entry.visit_count.saturating_add(1);
            }
            entry.last_visited = now;
            entry.url = canonical_url;
            if is_meaningful_title(&clean_title, &host, &entry.url) || entry.title.is_empty() {
                if !clean_title.is_empty() {
                    entry.title = clean_title;
                }
            }
            self.items.insert(0, entry);
            self.save();
            return true;
        }

        let fallback_title = if clean_title.is_empty() {
            if host.is_empty() {
                canonical_url.clone()
            } else {
                host.clone()
            }
        } else {
            clean_title
        };

        let id = self.next_id;
        self.next_id += 1;
        self.items.insert(
            0,
            HistoryEntry {
                id,
                url: canonical_url,
                title: fallback_title,
                host,
                container_id: cid,
                visit_count: 1,
                last_visited: now,
            },
        );

        if self.items.len() > MAX_HISTORY_ENTRIES {
            // Keep high-frecency pages while evicting the oldest single-visit tail entries
            if let Some(evict_idx) = self
                .items
                .iter()
                .enumerate()
                .skip(MAX_HISTORY_ENTRIES - 150)
                .min_by_key(|(_, e)| (e.visit_count, e.last_visited))
                .map(|(i, _)| i)
            {
                self.items.remove(evict_idx);
            } else {
                self.items.truncate(MAX_HISTORY_ENTRIES);
            }
        }

        self.save();
        true
    }

    /// Upgrades the stored title of a recently recorded URL when `<title>` finishes loading.
    pub fn update_title(
        &mut self,
        container_id: &str,
        is_incognito: bool,
        raw_url: &str,
        new_title: &str,
    ) -> bool {
        if is_incognito || container_id.trim().eq_ignore_ascii_case("private") {
            return false;
        }
        let clean_title: String = new_title.trim().chars().take(120).collect();
        if clean_title.is_empty() {
            return false;
        }
        let Some((canonical_url, host)) = normalize_history_url(raw_url) else {
            return false;
        };
        if !is_meaningful_title(&clean_title, &host, &canonical_url) {
            return false;
        }
        let cid = effective_bookmark_container_id(container_id);
        let key = history_dedup_key(&canonical_url);
        if let Some(entry) = self
            .items
            .iter_mut()
            .find(|e| e.container_id == cid && history_dedup_key(&e.url) == key)
        {
            if entry.title != clean_title {
                entry.title = clean_title;
                self.save();
                return true;
            }
        }
        false
    }

    pub fn remove_by_id(&mut self, id: u64) -> bool {
        if let Some(pos) = self.items.iter().position(|e| e.id == id) {
            self.items.remove(pos);
            self.save();
            true
        } else {
            false
        }
    }

    /// Clears history by scope:
    /// - `"hour"`: last 3,600 seconds across all profiles
    /// - `"day"`: last 86,400 seconds across all profiles
    /// - `"profile"`: all entries belonging to `active_container_id`
    /// - `"all"`: entire browsing history
    pub fn clear_scope(&mut self, scope: &str, active_container_id: &str) -> usize {
        let before = self.items.len();
        let now = unix_now_secs();
        let cid = effective_bookmark_container_id(active_container_id);

        match scope {
            "hour" => {
                self.items
                    .retain(|e| now.saturating_sub(e.last_visited) > 3_600);
            }
            "day" => {
                self.items
                    .retain(|e| now.saturating_sub(e.last_visited) > 86_400);
            }
            "profile" => {
                self.items.retain(|e| e.container_id != cid);
            }
            _ => {
                self.items.clear();
            }
        }

        let removed = before.saturating_sub(self.items.len());
        if removed > 0 {
            self.save();
        }
        removed
    }

    pub fn delete_by_container(&mut self, container_id: &str) -> usize {
        let cid = effective_bookmark_container_id(container_id);
        if cid == "personal" {
            return 0;
        }
        self.clear_scope("profile", &cid)
    }

    pub fn snapshot_recent(&self) -> Vec<HistoryEntry> {
        self.items
            .iter()
            .take(UI_SNAPSHOT_HISTORY_LIMIT)
            .cloned()
            .collect()
    }
}

/// Deterministic Stage 22 Self-Test verifying Frecency Browsing History persistence,
/// Private/Incognito 0-trace isolation, root-URL deduplication, title upgrading, and scoped clearing.
pub fn run_history_engine_self_test() {
    let tmp_dir = env::temp_dir().join("BananaBrowser_History_SelfTest");
    let _ = fs::remove_dir_all(&tmp_dir);

    let mut mgr = HistoryManager::load(&tmp_dir);
    assert!(mgr.items.is_empty());

    // 1. Private / Incognito tabs & internal `banana://` URLs must NEVER be recorded
    assert!(!mgr.record_visit("private", true, "https://vnexpress.net", "VnExpress"));
    assert!(!mgr.record_visit("personal", false, "banana://newtab", "New Tab"));
    assert!(mgr.items.is_empty());

    // 2. Record real visits & verify root trailing-slash deduplication + title upgrade
    assert!(mgr.record_visit("personal", false, "https://vnexpress.net/", "vnexpress.net"));
    assert_eq!(mgr.items.len(), 1);
    assert_eq!(mgr.items[0].url, "https://vnexpress.net");
    assert_eq!(mgr.items[0].host, "vnexpress.net");

    // Backdate `last_visited` by 30s to test non-debounced repeat visit increment
    mgr.items[0].last_visited = mgr.items[0].last_visited.saturating_sub(30);
    assert!(mgr.record_visit(
        "personal",
        false,
        "https://vnexpress.net",
        "VnExpress - Báo tiếng Việt nhiều người xem nhất"
    ));
    assert_eq!(mgr.items.len(), 1);
    assert_eq!(mgr.items[0].visit_count, 2);
    assert!(mgr.items[0].title.contains("VnExpress - Báo tiếng Việt"));

    // 3. Isolated profile history record (`shop1`)
    assert!(mgr.record_visit("shop1", false, "https://banhang.shopee.vn/portal", "Shopee Seller"));
    assert_eq!(mgr.items.len(), 2);

    // 4. Reload from disk & verify persistence + per-profile clearing
    let mut reloaded = HistoryManager::load(&tmp_dir);
    assert_eq!(reloaded.items.len(), 2);
    assert_eq!(reloaded.items[0].host, "banhang.shopee.vn");
    assert_eq!(reloaded.items[1].visit_count, 2);

    assert_eq!(reloaded.clear_scope("profile", "shop1"), 1);
    assert_eq!(reloaded.items.len(), 1);
    assert_eq!(reloaded.items[0].host, "vnexpress.net");

    assert_eq!(reloaded.clear_scope("all", "personal"), 1);
    assert!(reloaded.items.is_empty());

    let _ = fs::remove_dir_all(&tmp_dir);
}
