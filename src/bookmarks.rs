use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_BOOKMARKS: usize = 2000;

fn default_bookmark_container() -> String {
    "personal".to_string()
}

/// Normalizes a tab's `container_id` into its persistent bookmark storage profile
/// (`"private"` incognito tabs read/save against `"personal"` so bookmarks are never lost).
pub fn effective_bookmark_container_id(raw_cid: &str) -> String {
    let trimmed = raw_cid.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("private") {
        "personal".to_string()
    } else {
        trimmed.to_string()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BookmarkEntry {
    pub id: u64,
    pub title: String,
    pub url: String,
    /// Empty string `""` = Top Bookmarks Bar root; `"Work/Project A"` = nested folder on Bookmarks Bar;
    /// `"Other"` or `"Other/Reading"` = Other Bookmarks bucket pinned on the right of the bar.
    #[serde(default)]
    pub folder: String,
    /// Isolated Profile (`ContainerProfile.id`) owning this bookmark (`"personal"` by default).
    #[serde(default = "default_bookmark_container")]
    pub container_id: String,
    #[serde(default)]
    pub created_at: u64,
}

#[derive(Clone, Debug, Serialize)]
pub struct TopBarNodeSnapshot {
    /// `"url"` or `"folder"`
    pub kind: String,
    pub id: u64,
    pub label: String,
    pub url: String,
    pub folder: String,
    pub count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PopupMenuAction {
    OpenUrl(String),
    OpenAllUrls(Vec<String>),
    BookmarkCurrentHere(String),
    ManageAndSearch(String),
    NewSubfolder(String),
    RenameFolder(String),
    DeleteFolder(String),
}

#[derive(Clone, Debug)]
pub enum PopupMenuEntry {
    Action {
        cmd_id: usize,
        label: String,
        enabled: bool,
    },
    Separator,
    Submenu {
        label: String,
        children: Vec<PopupMenuEntry>,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct BookmarkFolderRecord {
    #[serde(default = "default_bookmark_container")]
    pub container_id: String,
    pub folder: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
struct BookmarksDiskFile {
    #[serde(default)]
    next_id: u64,
    #[serde(default)]
    items: Vec<BookmarkEntry>,
    #[serde(default)]
    folders: Vec<BookmarkFolderRecord>,
}

#[derive(Clone, Debug, Serialize)]
pub struct DetectedBrowserSource {
    pub id: String,
    pub name: String,
    pub installed: bool,
    pub bookmarks_count: usize,
    pub profiles_count: usize,
    pub path_display: String,
}

#[derive(Clone, Debug, Serialize, Default)]
pub struct BrowserImportReport {
    pub ok: bool,
    pub source_name: String,
    pub bookmarks_added: usize,
    pub bookmarks_skipped_dup: usize,
    pub profiles_imported: Vec<String>,
    pub custom_adblock_rules_added: usize,
    pub imported_search_engine: Option<String>,
    pub imported_secure_dns: Option<String>,
    pub message_en: String,
    pub message_vi: String,
}

pub struct BookmarkManager {
    data_dir: PathBuf,
    next_id: u64,
    pub items: Vec<BookmarkEntry>,
    pub folders: Vec<BookmarkFolderRecord>,
}

fn unix_now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn normalize_bookmark_key(url: &str) -> String {
    url.trim().trim_end_matches('/').to_ascii_lowercase()
}

fn sanitize_folder_path(raw_folder: &str) -> String {
    let cleaned: Vec<String> = raw_folder
        .split('/')
        .map(|seg| seg.trim().to_string())
        .filter(|seg| !seg.is_empty())
        .collect();
    cleaned.join("/").chars().take(160).collect()
}

pub fn is_other_bookmarks_folder(folder: &str) -> bool {
    let trimmed = folder.trim();
    if trimmed.is_empty() {
        return false;
    }
    let first_seg = trimmed.split('/').next().unwrap_or("").trim().to_lowercase();
    matches!(
        first_seg.as_str(),
        "other"
            | "other bookmarks"
            | "dấu trang khác"
            | "mobile bookmarks"
            | "dấu trang trên di động"
            | "synced"
    )
}

pub fn strip_other_bookmarks_prefix(folder: &str) -> &str {
    let trimmed = folder.trim();
    if !is_other_bookmarks_folder(trimmed) {
        return trimmed;
    }
    match trimmed.find('/') {
        Some(idx) => trimmed[idx + 1..].trim(),
        None => "",
    }
}

impl BookmarkManager {
    pub fn load(data_dir: &Path) -> Self {
        let file_path = data_dir.join("bookmarks.json");
        if let Ok(raw) = fs::read_to_string(&file_path) {
            if let Ok(parsed) = serde_json::from_str::<BookmarksDiskFile>(&raw) {
                let max_id = parsed.items.iter().map(|b| b.id).max().unwrap_or(0);
                return Self {
                    data_dir: data_dir.to_path_buf(),
                    next_id: parsed.next_id.max(max_id + 1).max(1),
                    items: parsed.items,
                    folders: parsed.folders,
                };
            }
        }
        Self {
            data_dir: data_dir.to_path_buf(),
            next_id: 1,
            items: Vec::new(),
            folders: Vec::new(),
        }
    }

    pub fn save(&self) {
        let _ = fs::create_dir_all(&self.data_dir);
        let disk = BookmarksDiskFile {
            next_id: self.next_id,
            items: self.items.clone(),
            folders: self.folders.clone(),
        };
        if let Ok(json) = serde_json::to_string_pretty(&disk) {
            let _ = fs::write(self.data_dir.join("bookmarks.json"), json);
        }
    }

    pub fn is_bookmarked_in(&self, container_id: &str, url: &str) -> bool {
        let cid = effective_bookmark_container_id(container_id);
        let key = normalize_bookmark_key(url);
        if key.is_empty() || key.starts_with("banana://") || key == "about:blank" {
            return false;
        }
        self.items.iter().any(|b| {
            effective_bookmark_container_id(&b.container_id) == cid
                && normalize_bookmark_key(&b.url) == key
        })
    }

    pub fn has_bookmarks_for(&self, container_id: &str) -> bool {
        let cid = effective_bookmark_container_id(container_id);
        self.items
            .iter()
            .any(|b| effective_bookmark_container_id(&b.container_id) == cid)
            || self
                .folders
                .iter()
                .any(|f| effective_bookmark_container_id(&f.container_id) == cid && !f.folder.trim().is_empty())
    }

    pub fn find_bookmark_in(&self, container_id: &str, url: &str) -> Option<BookmarkEntry> {
        let cid = effective_bookmark_container_id(container_id);
        let key = normalize_bookmark_key(url);
        if key.is_empty() || key.starts_with("banana://") || key == "about:blank" {
            return None;
        }
        self.items
            .iter()
            .find(|b| {
                effective_bookmark_container_id(&b.container_id) == cid
                    && normalize_bookmark_key(&b.url) == key
            })
            .cloned()
    }

    /// Lists all distinct folder paths (including empty created folders & parent prefixes) inside `container_id`.
    pub fn list_folders_for(&self, container_id: &str) -> Vec<String> {
        let cid = effective_bookmark_container_id(container_id);
        let mut out: Vec<String> = Vec::new();
        let mut push_hierarchy = |raw: &str| {
            let clean = sanitize_folder_path(raw);
            if clean.is_empty() {
                return;
            }
            let mut acc = String::new();
            for seg in clean.split('/') {
                if !acc.is_empty() {
                    acc.push('/');
                }
                acc.push_str(seg);
                if !out.iter().any(|existing| existing.eq_ignore_ascii_case(&acc)) {
                    out.push(acc.clone());
                }
            }
        };

        for f in &self.folders {
            if effective_bookmark_container_id(&f.container_id) == cid {
                push_hierarchy(&f.folder);
            }
        }
        for b in &self.items {
            if effective_bookmark_container_id(&b.container_id) == cid && !b.folder.trim().is_empty() {
                push_hierarchy(&b.folder);
            }
        }
        out
    }

    pub fn create_folder_in(
        &mut self,
        container_id: &str,
        raw_folder: &str,
    ) -> Result<String, String> {
        let cid = effective_bookmark_container_id(container_id);
        let clean = sanitize_folder_path(raw_folder);
        if clean.is_empty() {
            return Err("Folder name cannot be empty.".to_string());
        }
        if !self
            .folders
            .iter()
            .any(|f| effective_bookmark_container_id(&f.container_id) == cid && f.folder.eq_ignore_ascii_case(&clean))
        {
            self.folders.push(BookmarkFolderRecord {
                container_id: cid,
                folder: clean.clone(),
            });
            self.save();
        }
        Ok(clean)
    }

    pub fn rename_folder_in(
        &mut self,
        container_id: &str,
        old_raw: &str,
        new_raw: &str,
    ) -> Result<(String, usize), String> {
        let cid = effective_bookmark_container_id(container_id);
        let old_clean = sanitize_folder_path(old_raw);
        let new_clean = sanitize_folder_path(new_raw);
        if old_clean.is_empty() || new_clean.is_empty() {
            return Err("Folder name cannot be empty.".to_string());
        }
        let old_low = old_clean.to_lowercase();
        let old_prefix = format!("{old_low}/");

        let mut moved_bookmarks = 0usize;
        for b in &mut self.items {
            if effective_bookmark_container_id(&b.container_id) != cid {
                continue;
            }
            let cur = sanitize_folder_path(&b.folder);
            let cur_low = cur.to_lowercase();
            if cur_low == old_low {
                b.folder = new_clean.clone();
                moved_bookmarks += 1;
            } else if cur_low.starts_with(&old_prefix) {
                let suffix = &cur[old_clean.len() + 1..];
                b.folder = format!("{new_clean}/{suffix}");
                moved_bookmarks += 1;
            }
        }

        let mut matched_explicit = false;
        for f in &mut self.folders {
            if effective_bookmark_container_id(&f.container_id) != cid {
                continue;
            }
            let cur = sanitize_folder_path(&f.folder);
            let cur_low = cur.to_lowercase();
            if cur_low == old_low {
                f.folder = new_clean.clone();
                matched_explicit = true;
            } else if cur_low.starts_with(&old_prefix) {
                let suffix = &cur[old_clean.len() + 1..];
                f.folder = format!("{new_clean}/{suffix}");
                matched_explicit = true;
            }
        }

        if moved_bookmarks == 0 && !matched_explicit {
            self.folders.push(BookmarkFolderRecord {
                container_id: cid.clone(),
                folder: new_clean.clone(),
            });
        }

        // Deduplicate explicit folder records case-insensitively per profile
        let mut seen: HashSet<(String, String)> = HashSet::new();
        self.folders.retain(|f| {
            let k = (
                effective_bookmark_container_id(&f.container_id),
                f.folder.to_lowercase(),
            );
            seen.insert(k)
        });
        self.save();
        Ok((new_clean, moved_bookmarks))
    }

    pub fn delete_folder_in(
        &mut self,
        container_id: &str,
        target_raw: &str,
        delete_bookmarks_inside: bool,
    ) -> usize {
        let cid = effective_bookmark_container_id(container_id);
        let target_clean = sanitize_folder_path(target_raw);
        if target_clean.is_empty() {
            return 0;
        }
        let target_low = target_clean.to_lowercase();
        let prefix = format!("{target_low}/");

        self.folders.retain(|f| {
            if effective_bookmark_container_id(&f.container_id) != cid {
                return true;
            }
            let fl = sanitize_folder_path(&f.folder).to_lowercase();
            fl != target_low && !fl.starts_with(&prefix)
        });

        let mut affected = 0usize;
        if delete_bookmarks_inside {
            let before = self.items.len();
            self.items.retain(|b| {
                if effective_bookmark_container_id(&b.container_id) != cid {
                    return true;
                }
                let bl = sanitize_folder_path(&b.folder).to_lowercase();
                bl != target_low && !bl.starts_with(&prefix)
            });
            affected = before.saturating_sub(self.items.len());
        } else {
            // Move bookmarks out of the deleted folder up to its parent folder (or root bar)
            let parent_folder = match target_clean.rfind('/') {
                Some(idx) => target_clean[..idx].to_string(),
                None => String::new(),
            };
            for b in &mut self.items {
                if effective_bookmark_container_id(&b.container_id) != cid {
                    continue;
                }
                let bl = sanitize_folder_path(&b.folder).to_lowercase();
                if bl == target_low || bl.starts_with(&prefix) {
                    b.folder = parent_folder.clone();
                    affected += 1;
                }
            }
        }
        self.save();
        affected
    }

    pub fn update_bookmark(
        &mut self,
        id: u64,
        title: &str,
        url: &str,
        folder: &str,
    ) -> Result<BookmarkEntry, String> {
        let clean_url = url.trim();
        if !(clean_url.starts_with("http://")
            || clean_url.starts_with("https://")
            || clean_url.starts_with("file://"))
        {
            return Err("Invalid bookmark URL.".to_string());
        }
        let clean_folder = sanitize_folder_path(folder);
        let Some(pos) = self.items.iter().position(|b| b.id == id) else {
            return Err("Bookmark not found.".to_string());
        };
        let clean_title = title.trim();
        self.items[pos].url = clean_url.to_string();
        self.items[pos].title = if clean_title.is_empty() {
            url::Url::parse(clean_url)
                .ok()
                .and_then(|u| u.host_str().map(|h| h.trim_start_matches("www.").to_string()))
                .unwrap_or_else(|| clean_url.to_string())
        } else {
            clean_title.chars().take(90).collect()
        };
        self.items[pos].folder = clean_folder;
        let updated = self.items[pos].clone();
        self.save();
        Ok(updated)
    }

    pub fn count_for(&self, container_id: &str) -> usize {
        let cid = effective_bookmark_container_id(container_id);
        self.items
            .iter()
            .filter(|b| effective_bookmark_container_id(&b.container_id) == cid)
            .count()
    }

    /// Toggles bookmark for `(title, url)` inside a specific isolated profile (`container_id`).
    /// Returns `Some(true)` when added, `Some(false)` when removed, or `None` if URL is not bookmarkable.
    pub fn toggle_bookmark_in(
        &mut self,
        container_id: &str,
        title: &str,
        url: &str,
        folder: &str,
    ) -> Option<bool> {
        let cid = effective_bookmark_container_id(container_id);
        let clean_url = url.trim();
        if clean_url.is_empty()
            || clean_url.starts_with("banana://")
            || clean_url.starts_with("about:")
            || clean_url.starts_with("javascript:")
        {
            return None;
        }
        let key = normalize_bookmark_key(clean_url);
        if let Some(pos) = self.items.iter().position(|b| {
            effective_bookmark_container_id(&b.container_id) == cid
                && normalize_bookmark_key(&b.url) == key
        }) {
            self.items.remove(pos);
            self.save();
            return Some(false);
        }

        let _ = self.add_deduped_in(&cid, title, clean_url, folder);
        self.save();
        Some(true)
    }

    pub fn add_deduped_in(
        &mut self,
        container_id: &str,
        title: &str,
        url: &str,
        folder: &str,
    ) -> bool {
        if self.items.len() >= MAX_BOOKMARKS {
            return false;
        }
        let cid = effective_bookmark_container_id(container_id);
        let clean_url = url.trim();
        if !(clean_url.starts_with("http://")
            || clean_url.starts_with("https://")
            || clean_url.starts_with("file://"))
        {
            return false;
        }
        let key = normalize_bookmark_key(clean_url);
        if self.items.iter().any(|b| {
            effective_bookmark_container_id(&b.container_id) == cid
                && normalize_bookmark_key(&b.url) == key
        }) {
            return false;
        }

        let clean_title = title.trim();
        let final_title = if clean_title.is_empty() {
            url::Url::parse(clean_url)
                .ok()
                .and_then(|u| u.host_str().map(|h| h.trim_start_matches("www.").to_string()))
                .unwrap_or_else(|| clean_url.to_string())
        } else {
            clean_title.chars().take(90).collect()
        };

        let id = self.next_id;
        self.next_id += 1;
        self.items.push(BookmarkEntry {
            id,
            title: final_title,
            url: clean_url.to_string(),
            folder: sanitize_folder_path(folder),
            container_id: cid,
            created_at: unix_now_secs(),
        });
        true
    }

    /// Used during per-profile browser/HTML import: inserts new bookmarks into `container_id`
    /// or upgrades the hierarchical folder path of already-imported URLs in that same profile.
    pub fn import_upsert_in(
        &mut self,
        container_id: &str,
        title: &str,
        url: &str,
        folder: &str,
    ) -> bool {
        let cid = effective_bookmark_container_id(container_id);
        let clean_url = url.trim();
        let key = normalize_bookmark_key(clean_url);
        let clean_folder = sanitize_folder_path(folder);
        if let Some(existing) = self.items.iter_mut().find(|b| {
            effective_bookmark_container_id(&b.container_id) == cid
                && normalize_bookmark_key(&b.url) == key
        }) {
            if !existing.folder.is_empty()
                && !clean_folder.is_empty()
                && clean_folder != existing.folder
                && clean_folder
                    .to_lowercase()
                    .ends_with(&format!("/{}", existing.folder.to_lowercase()))
            {
                existing.folder = clean_folder;
            }
            if existing.title.is_empty() && !title.trim().is_empty() {
                existing.title = title.trim().chars().take(90).collect();
            }
            return false;
        }
        self.add_deduped_in(&cid, title, clean_url, &clean_folder)
    }

    /// Automatically migrates legacy `v0.9.0`/`v0.9.1` secondary-profile bookmarks that were previously
    /// imported under `"personal"` with `folder == "<ProfileName>"` or `"<ProfileName>/..."` directly
    /// into their matching isolated Banana Container (`profile_id`), stripping the redundant profile folder wrapper!
    pub fn migrate_legacy_merged_profiles(&mut self, custom_profiles: &[(String, String)]) -> usize {
        if custom_profiles.is_empty() {
            return 0;
        }
        let mut migrated = 0usize;
        let mut to_remove_ids: HashSet<u64> = HashSet::new();

        // Snapshot existing `(container_id, normalized_url)` pairs in target profiles to prevent duplicates
        let mut existing_in_targets: HashSet<(String, String)> = self
            .items
            .iter()
            .filter(|b| effective_bookmark_container_id(&b.container_id) != "personal")
            .map(|b| {
                (
                    effective_bookmark_container_id(&b.container_id),
                    normalize_bookmark_key(&b.url),
                )
            })
            .collect();

        for item in &mut self.items {
            if effective_bookmark_container_id(&item.container_id) != "personal" {
                continue;
            }
            let tf = item.folder.trim();
            if tf.is_empty() {
                continue;
            }
            let mut parts = tf.splitn(2, '/');
            let head = parts.next().unwrap_or("").trim();
            let tail = parts.next().unwrap_or("").trim();

            if let Some((target_cid, _)) = custom_profiles
                .iter()
                .find(|(_, pname)| !pname.trim().is_empty() && head.eq_ignore_ascii_case(pname.trim()))
            {
                let url_key = normalize_bookmark_key(&item.url);
                if existing_in_targets.insert((target_cid.clone(), url_key)) {
                    item.container_id = target_cid.clone();
                    item.folder = sanitize_folder_path(tail);
                    migrated += 1;
                } else {
                    to_remove_ids.insert(item.id);
                    migrated += 1;
                }
            }
        }

        if !to_remove_ids.is_empty() {
            self.items.retain(|b| !to_remove_ids.contains(&b.id));
        }
        if migrated > 0 {
            self.save();
        }
        migrated
    }

    /// Removes all bookmarks belonging to a deleted custom profile (`container_id`).
    pub fn delete_by_container(&mut self, container_id: &str) -> usize {
        let cid = effective_bookmark_container_id(container_id);
        if cid == "personal" {
            return 0;
        }
        let before = self.items.len();
        self.items
            .retain(|b| effective_bookmark_container_id(&b.container_id) != cid);
        let before_f = self.folders.len();
        self.folders
            .retain(|f| effective_bookmark_container_id(&f.container_id) != cid);
        let removed = before.saturating_sub(self.items.len());
        if removed > 0 || self.folders.len() != before_f {
            self.save();
        }
        removed
    }

    /// Partitions bookmarks belonging to `container_id` into ordered Top-Level Bookmarks Bar nodes
    /// (root links + grouped top-level folders) and the count of items in `Other Bookmarks`.
    pub fn compute_bar_layout_for(&self, container_id: &str) -> (Vec<TopBarNodeSnapshot>, usize) {
        let cid = effective_bookmark_container_id(container_id);
        let mut nodes: Vec<TopBarNodeSnapshot> = Vec::new();
        let mut seen_folders: Vec<(String, usize)> = Vec::new();
        let mut other_count = 0usize;

        for b in self
            .items
            .iter()
            .filter(|b| effective_bookmark_container_id(&b.container_id) == cid)
        {
            if is_other_bookmarks_folder(&b.folder) {
                other_count += 1;
                continue;
            }
            let trimmed_folder = b.folder.trim();
            if trimmed_folder.is_empty() {
                nodes.push(TopBarNodeSnapshot {
                    kind: "url".to_string(),
                    id: b.id,
                    label: b.title.clone(),
                    url: b.url.clone(),
                    folder: String::new(),
                    count: 1,
                });
            } else {
                let top_seg = trimmed_folder.split('/').next().unwrap_or(trimmed_folder).trim();
                let top_lower = top_seg.to_lowercase();
                if let Some(&(_, node_idx)) = seen_folders.iter().find(|(k, _)| k == &top_lower) {
                    nodes[node_idx].count += 1;
                } else {
                    let idx = nodes.len();
                    seen_folders.push((top_lower, idx));
                    nodes.push(TopBarNodeSnapshot {
                        kind: "folder".to_string(),
                        id: 0,
                        label: top_seg.to_string(),
                        url: String::new(),
                        folder: top_seg.to_string(),
                        count: 1,
                    });
                }
            }
        }

        // Also include explicit user-created empty top-level folders so `📁+ New Folder` appears immediately on the bar!
        for f in self
            .folders
            .iter()
            .filter(|f| effective_bookmark_container_id(&f.container_id) == cid)
        {
            if is_other_bookmarks_folder(&f.folder) {
                continue;
            }
            let tf = f.folder.trim();
            if tf.is_empty() {
                continue;
            }
            let top_seg = tf.split('/').next().unwrap_or(tf).trim();
            let top_lower = top_seg.to_lowercase();
            if !seen_folders.iter().any(|(k, _)| k == &top_lower) {
                let idx = nodes.len();
                seen_folders.push((top_lower, idx));
                nodes.push(TopBarNodeSnapshot {
                    kind: "folder".to_string(),
                    id: 0,
                    label: top_seg.to_string(),
                    url: String::new(),
                    folder: top_seg.to_string(),
                    count: 0,
                });
            }
        }

        (nodes, other_count)
    }

    pub fn delete_by_id(&mut self, id: u64) -> bool {
        if let Some(pos) = self.items.iter().position(|b| b.id == id) {
            self.items.remove(pos);
            self.save();
            true
        } else {
            false
        }
    }
}

/// Resolves standard Chromium-family `User Data` root folders on Windows & macOS.
fn resolve_browser_user_data_root(source_id: &str) -> Option<(String, PathBuf)> {
    #[cfg(target_os = "windows")]
    {
        let local = PathBuf::from(env::var_os("LOCALAPPDATA")?);
        match source_id {
            "brave" => Some((
                "Brave Browser".to_string(),
                local
                    .join("BraveSoftware")
                    .join("Brave-Browser")
                    .join("User Data"),
            )),
            "chrome" => Some((
                "Google Chrome".to_string(),
                local.join("Google").join("Chrome").join("User Data"),
            )),
            "edge" => Some((
                "Microsoft Edge".to_string(),
                local.join("Microsoft").join("Edge").join("User Data"),
            )),
            "coccoc" => Some((
                "Cốc Cốc".to_string(),
                local.join("CocCoc").join("Browser").join("User Data"),
            )),
            _ => None,
        }
    }
    #[cfg(target_os = "macos")]
    {
        let support = PathBuf::from(env::var_os("HOME")?)
            .join("Library")
            .join("Application Support");
        match source_id {
            "brave" => Some((
                "Brave Browser".to_string(),
                support.join("BraveSoftware").join("Brave-Browser"),
            )),
            "chrome" => Some((
                "Google Chrome".to_string(),
                support.join("Google").join("Chrome"),
            )),
            "edge" => Some((
                "Microsoft Edge".to_string(),
                support.join("Microsoft Edge"),
            )),
            "coccoc" => Some(("Cốc Cốc".to_string(), support.join("Coccoc"))),
            _ => None,
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let cfg = PathBuf::from(env::var_os("HOME")?).join(".config");
        match source_id {
            "brave" => Some((
                "Brave Browser".to_string(),
                cfg.join("BraveSoftware").join("Brave-Browser"),
            )),
            "chrome" => Some(("Google Chrome".to_string(), cfg.join("google-chrome"))),
            "edge" => Some(("Microsoft Edge".to_string(), cfg.join("microsoft-edge"))),
            _ => None,
        }
    }
}

/// Discovers profile folders (`Default`, `Profile 1`, `Profile 2`, ...) and their human display names.
fn list_chromium_profiles(user_data_dir: &Path) -> Vec<(PathBuf, String)> {
    let mut results = Vec::new();
    if !user_data_dir.is_dir() {
        return results;
    }

    // Read human-friendly profile names from `Local State` -> `profile.info_cache`
    let local_state_val: Option<serde_json::Value> = fs::read_to_string(user_data_dir.join("Local State"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok());

    let lookup_display_name = |dir_name: &str| -> String {
        if let Some(ref ls) = local_state_val {
            if let Some(entry) = ls
                .get("profile")
                .and_then(|p| p.get("info_cache"))
                .and_then(|c| c.get(dir_name))
            {
                if let Some(n) = entry.get("name").and_then(|v| v.as_str()) {
                    let trimmed = n.trim();
                    if !trimmed.is_empty() {
                        return trimmed.to_string();
                    }
                }
            }
        }
        dir_name.to_string()
    };

    let def_dir = user_data_dir.join("Default");
    if def_dir.is_dir() {
        let name = lookup_display_name("Default");
        results.push((def_dir, name));
    }

    if let Ok(entries) = fs::read_dir(user_data_dir) {
        let mut extra: Vec<(String, PathBuf)> = entries
            .flatten()
            .filter_map(|e| {
                let p = e.path();
                let fname = e.file_name().to_string_lossy().into_owned();
                if p.is_dir() && fname.starts_with("Profile ") {
                    Some((fname, p))
                } else {
                    None
                }
            })
            .collect();
        extra.sort_by(|a, b| a.0.cmp(&b.0));
        for (dir_name, path) in extra {
            let label = lookup_display_name(&dir_name);
            results.push((path, label));
        }
    }

    results
}

fn collect_bookmarks_from_chromium_node(
    node: &serde_json::Value,
    current_folder: &str,
    out: &mut Vec<(String, String, String)>,
) {
    let node_type = node.get("type").and_then(|v| v.as_str()).unwrap_or("");
    if node_type == "url" {
        if let Some(url) = node.get("url").and_then(|v| v.as_str()) {
            let name = node.get("name").and_then(|v| v.as_str()).unwrap_or("");
            out.push((
                name.to_string(),
                url.to_string(),
                current_folder.to_string(),
            ));
        }
        return;
    }

    if let Some(children) = node.get("children").and_then(|v| v.as_array()) {
        let next_folder = if node_type == "folder" {
            let fname = node.get("name").and_then(|v| v.as_str()).unwrap_or("").trim();
            let clean_seg = fname.replace('/', "·").trim().to_string();
            let guid_or_id = node.get("guid").and_then(|v| v.as_str()).unwrap_or("");
            let is_bar_root = fname.eq_ignore_ascii_case("Bookmarks bar")
                || fname.eq_ignore_ascii_case("Bookmark Bar")
                || fname.eq_ignore_ascii_case("Thanh dấu trang")
                || fname.eq_ignore_ascii_case("Favorites bar")
                || guid_or_id == "0bc5d13f-2cba-5d74-951f-3f233fe6c908";
            let is_other_root = fname.eq_ignore_ascii_case("Other bookmarks")
                || fname.eq_ignore_ascii_case("Dấu trang khác")
                || fname.eq_ignore_ascii_case("Mobile bookmarks")
                || fname.eq_ignore_ascii_case("Dấu trang trên di động")
                || fname.eq_ignore_ascii_case("Synced bookmarks")
                || guid_or_id == "82b081ec-3dd3-529c-8475-ab6c344590dd"
                || guid_or_id == "4cf2e351-0e85-532b-bb37-df045d8f8d0f";

            if is_bar_root || clean_seg.is_empty() {
                current_folder.to_string()
            } else if is_other_root && is_other_bookmarks_folder(current_folder) {
                current_folder.to_string()
            } else if current_folder.is_empty() {
                clean_seg
            } else {
                format!("{current_folder}/{clean_seg}")
            }
        } else {
            current_folder.to_string()
        };

        for child in children {
            collect_bookmarks_from_chromium_node(child, &next_folder, out);
        }
    }
}

pub fn parse_chromium_bookmarks_json(raw_json: &str, root_folder_prefix: &str) -> Vec<(String, String, String)> {
    let mut collected = Vec::new();
    let Ok(val) = serde_json::from_str::<serde_json::Value>(raw_json) else {
        return collected;
    };
    let Some(roots) = val.get("roots").and_then(|r| r.as_object()) else {
        return collected;
    };

    if let Some(bar) = roots.get("bookmark_bar") {
        collect_bookmarks_from_chromium_node(bar, root_folder_prefix, &mut collected);
    }
    let other_default = if root_folder_prefix.is_empty() {
        "Other".to_string()
    } else {
        root_folder_prefix.to_string()
    };
    if let Some(other) = roots.get("other") {
        collect_bookmarks_from_chromium_node(other, &other_default, &mut collected);
    }
    if let Some(synced) = roots.get("synced") {
        collect_bookmarks_from_chromium_node(synced, &other_default, &mut collected);
    }
    collected
}

fn unescape_html_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
}

/// Parses standard Netscape Bookmark `.html` files exported from Brave, Chrome, Safari, Firefox, or Edge,
/// preserving nested `<DL><H3>Folder</H3>...</DL>` folder hierarchies.
pub fn parse_netscape_bookmarks_html(raw_html: &str) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    // Each stack entry is `Some(folder_segment)` or `None` for the root Bookmarks Bar `<DL>`.
    let mut folder_stack: Vec<Option<String>> = Vec::new();
    let mut pending_folder: Option<Option<String>> = None;

    for line in raw_html.lines() {
        let trimmed = line.trim();
        let upper = trimmed.to_ascii_uppercase();

        if let Some(h3_start) = upper.find("<H3") {
            if let Some(gt_rel) = trimmed[h3_start..].find('>') {
                let content_start = h3_start + gt_rel + 1;
                if let Some(end_rel) = upper[content_start..].find("</H3>") {
                    let folder_raw =
                        unescape_html_entities(trimmed[content_start..content_start + end_rel].trim())
                            .replace('/', "·");
                    let is_bar = upper.contains("PERSONAL_TOOLBAR_FOLDER")
                        || folder_raw.eq_ignore_ascii_case("Bookmarks bar")
                        || folder_raw.eq_ignore_ascii_case("Bookmarks Toolbar")
                        || folder_raw.eq_ignore_ascii_case("Favorites Bar")
                        || folder_raw.eq_ignore_ascii_case("Thanh dấu trang");
                    pending_folder = Some(if is_bar || folder_raw.is_empty() {
                        None
                    } else {
                        Some(folder_raw)
                    });
                }
            }
        }

        if upper.contains("<DL") {
            folder_stack.push(pending_folder.take().unwrap_or(None));
        }

        if let Some(href_idx) = upper.find("HREF=\"") {
            let url_start = href_idx + 6;
            if let Some(quote_rel) = trimmed[url_start..].find('"') {
                let url = unescape_html_entities(&trimmed[url_start..url_start + quote_rel]);
                let after_url = url_start + quote_rel + 1;
                let mut title = String::new();
                if let Some(gt_rel) = trimmed[after_url..].find('>') {
                    let text_start = after_url + gt_rel + 1;
                    if let Some(end_a) = upper[text_start..].find("</A>") {
                        title = unescape_html_entities(trimmed[text_start..text_start + end_a].trim());
                    }
                }
                if url.starts_with("http://") || url.starts_with("https://") {
                    let joined_folder: String = folder_stack
                        .iter()
                        .filter_map(|opt| opt.as_deref())
                        .collect::<Vec<_>>()
                        .join("/");
                    out.push((title, url, joined_folder));
                }
            }
        }

        if upper.contains("</DL>") {
            let _ = folder_stack.pop();
        }
    }

    out
}

pub fn detect_installed_browsers(downloads_dir: &Path) -> Vec<DetectedBrowserSource> {
    let mut list = Vec::new();
    for id in ["brave", "chrome", "edge", "coccoc"] {
        if let Some((name, root)) = resolve_browser_user_data_root(id) {
            let profiles = list_chromium_profiles(&root);
            let mut bm_count = 0usize;
            for (pdir, _) in &profiles {
                if let Ok(raw) = fs::read_to_string(pdir.join("Bookmarks")) {
                    bm_count += parse_chromium_bookmarks_json(&raw, "").len();
                }
            }
            let installed = root.is_dir() && !profiles.is_empty();
            list.push(DetectedBrowserSource {
                id: id.to_string(),
                name,
                installed,
                bookmarks_count: bm_count,
                profiles_count: profiles.len(),
                path_display: root.to_string_lossy().into_owned(),
            });
        }
    }

    // Check if there is a `bookmarks*.html` export in Downloads
    let mut found_html: Option<PathBuf> = None;
    if let Ok(entries) = fs::read_dir(downloads_dir) {
        for e in entries.flatten() {
            let p = e.path();
            let fname = e.file_name().to_string_lossy().to_ascii_lowercase();
            if p.is_file()
                && (fname.ends_with(".html") || fname.ends_with(".htm"))
                && (fname.contains("bookmark") || fname.contains("dấu trang") || fname.contains("favorites"))
            {
                found_html = Some(p);
                break;
            }
        }
    }
    if let Some(html_path) = found_html {
        let count = fs::read_to_string(&html_path)
            .map(|s| parse_netscape_bookmarks_html(&s).len())
            .unwrap_or(0);
        list.push(DetectedBrowserSource {
            id: "html_downloads".to_string(),
            name: "Bookmarks HTML (Downloads)".to_string(),
            installed: count > 0,
            bookmarks_count: count,
            profiles_count: 1,
            path_display: html_path.to_string_lossy().into_owned(),
        });
    }

    list
}

/// Extracts safe, unencrypted settings from a Chromium/Brave `User Data` directory:
/// - Custom Adblock / Brave Shields filter rules (`brave.shields` / `ad_block.custom_filters`)
/// - Default Search Engine (`google` | `brave` | `duckduckgo` | `bing`)
/// - Secure DNS (DoH) provider (`cloudflare` | `adguard` | `google`)
pub fn extract_chromium_safe_settings(
    user_data_dir: &Path,
) -> (Vec<String>, Option<String>, Option<String>) {
    let mut custom_rules = Vec::new();
    let mut detected_search: Option<String> = None;
    let mut detected_dns: Option<String> = None;

    // 1. Inspect `Local State` (Brave Shields custom filters & DoH templates live here)
    if let Ok(raw_ls) = fs::read_to_string(user_data_dir.join("Local State")) {
        if let Ok(ls) = serde_json::from_str::<serde_json::Value>(&raw_ls) {
            // Brave custom adblock filters: `brave.ad_block.custom_filters` or `ad_block.custom_filters`
            for path in [
                &["brave", "ad_block", "custom_filters"][..],
                &["ad_block", "custom_filters"][..],
            ] {
                let mut cur = Some(&ls);
                for key in path {
                    cur = cur.and_then(|v| v.get(*key));
                }
                if let Some(filters_str) = cur.and_then(|v| v.as_str()) {
                    for line in filters_str.lines() {
                        let t = line.trim();
                        if !t.is_empty() && !t.starts_with('!') && !t.starts_with('#') {
                            custom_rules.push(t.to_string());
                        }
                    }
                }
            }

            // DoH settings (`dns_over_https.templates` / `dns_over_https.mode`)
            if let Some(doh) = ls.get("dns_over_https") {
                let tmpl = doh
                    .get("templates")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                let mode = doh
                    .get("mode")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if tmpl.contains("cloudflare") || tmpl.contains("1.1.1.1") {
                    detected_dns = Some("cloudflare".to_string());
                } else if tmpl.contains("adguard") {
                    detected_dns = Some("adguard".to_string());
                } else if tmpl.contains("dns.google") || tmpl.contains("8.8.8.8") {
                    detected_dns = Some("google".to_string());
                } else if mode == "secure" {
                    detected_dns = Some("cloudflare".to_string());
                }
            }
        }
    }

    // 2. Inspect `Default/Preferences` for Search Engine & profile-level custom rules
    if let Ok(raw_pref) = fs::read_to_string(user_data_dir.join("Default").join("Preferences")) {
        if let Ok(pref) = serde_json::from_str::<serde_json::Value>(&raw_pref) {
            if let Some(turl) = pref
                .get("default_search_provider_data")
                .and_then(|d| d.get("template_url_data"))
            {
                let blob = format!(
                    "{} {} {}",
                    turl.get("short_name").and_then(|v| v.as_str()).unwrap_or(""),
                    turl.get("keyword").and_then(|v| v.as_str()).unwrap_or(""),
                    turl.get("url").and_then(|v| v.as_str()).unwrap_or("")
                )
                .to_ascii_lowercase();

                if blob.contains("brave") {
                    detected_search = Some("brave".to_string());
                } else if blob.contains("duckduckgo") {
                    detected_search = Some("duckduckgo".to_string());
                } else if blob.contains("bing.com") {
                    detected_search = Some("bing".to_string());
                } else if blob.contains("google") {
                    detected_search = Some("google".to_string());
                }
            }
        }
    }

    (custom_rules, detected_search, detected_dns)
}

/// Appends new custom adblock filter rules to `<banana_data_dir>/custom_filters.txt`, deduplicating existing lines.
pub fn merge_custom_adblock_rules(banana_data_dir: &Path, incoming_rules: &[String]) -> usize {
    if incoming_rules.is_empty() {
        return 0;
    }
    let custom_path = banana_data_dir.join("custom_filters.txt");
    let existing_raw = fs::read_to_string(&custom_path).unwrap_or_default();
    let mut existing_set: HashSet<String> = existing_raw
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect();

    let mut to_append = Vec::new();
    for r in incoming_rules {
        let trimmed = r.trim();
        if !trimmed.is_empty() && existing_set.insert(trimmed.to_string()) {
            to_append.push(trimmed.to_string());
        }
    }
    if to_append.is_empty() {
        return 0;
    }

    let _ = fs::create_dir_all(banana_data_dir);
    let mut updated = existing_raw;
    if !updated.is_empty() && !updated.ends_with('\n') {
        updated.push('\n');
    }
    updated.push_str("# Imported from Brave Shields\n");
    for line in &to_append {
        updated.push_str(line);
        updated.push('\n');
    }
    let _ = fs::write(&custom_path, updated);
    to_append.len()
}

/// Imports Bookmarks (mapped `1:1` per Profile!), Brave Shields custom filter rules, Search Engine, and Secure DNS
/// from an explicitly provided Chromium/Brave `User Data` directory.
/// - `primary_container_id`: Banana Container receiving `Default` (Profile 0) bookmarks (e.g. `"personal"`).
/// - `resolve_secondary_profile(idx, profile_name)`: returns `Some(container_id)` to map secondary Brave/Chrome
///   profiles (`Profile 1`, `Profile 2`, ...) `1:1` into their own isolated Banana Containers, or `None` to skip secondary profiles.
pub fn import_from_chromium_dir(
    source_label: &str,
    user_data_dir: &Path,
    banana_data_dir: &Path,
    primary_container_id: &str,
    bookmarks: &mut BookmarkManager,
    resolve_secondary_profile: &mut dyn FnMut(usize, &str) -> Option<String>,
) -> BrowserImportReport {
    let profiles = list_chromium_profiles(user_data_dir);
    if profiles.is_empty() {
        return BrowserImportReport {
            ok: false,
            source_name: source_label.to_string(),
            message_en: format!("No {source_label} profile data found on this computer."),
            message_vi: format!("Không tìm thấy dữ liệu {source_label} trên máy tính này."),
            ..Default::default()
        };
    }

    let primary_cid = effective_bookmark_container_id(primary_container_id);
    let mut added = 0usize;
    let mut skipped = 0usize;
    let mut extra_profile_names = Vec::new();
    let mut mapped_pairs: Vec<(String, String)> = Vec::new();

    // Pre-resolve secondary container IDs & clean up any legacy v0.9.0/v0.9.1 merged folders in `personal`
    let mut resolved_targets: Vec<Option<String>> = Vec::with_capacity(profiles.len());
    for (idx, (_, pname)) in profiles.iter().enumerate() {
        if idx == 0 {
            resolved_targets.push(Some(primary_cid.clone()));
        } else {
            let trimmed_name = pname.trim();
            if let Some(sec_cid) = resolve_secondary_profile(idx, trimmed_name) {
                if !trimmed_name.is_empty() {
                    extra_profile_names.push(trimmed_name.to_string());
                    mapped_pairs.push((sec_cid.clone(), trimmed_name.to_string()));
                }
                resolved_targets.push(Some(sec_cid));
            } else {
                resolved_targets.push(None);
            }
        }
    }

    if !mapped_pairs.is_empty() {
        let _ = bookmarks.migrate_legacy_merged_profiles(&mapped_pairs);
    }

    for ((pdir, _), target_opt) in profiles.iter().zip(resolved_targets.into_iter()) {
        let Some(target_cid) = target_opt else {
            continue;
        };
        if let Ok(raw_bm) = fs::read_to_string(pdir.join("Bookmarks")) {
            let entries = parse_chromium_bookmarks_json(&raw_bm, "");
            for (title, url, folder) in entries {
                if bookmarks.import_upsert_in(&target_cid, &title, &url, &folder) {
                    added += 1;
                } else {
                    skipped += 1;
                }
            }
        }
    }
    bookmarks.save();

    let (rules, search_opt, dns_opt) = extract_chromium_safe_settings(user_data_dir);
    let added_rules = merge_custom_adblock_rules(banana_data_dir, &rules);

    let mut extras_en = Vec::new();
    let mut extras_vi = Vec::new();
    if !extra_profile_names.is_empty() {
        extras_en.push(format!("{} isolated profiles", extra_profile_names.len() + 1));
        extras_vi.push(format!("tách riêng {} Hồ sơ", extra_profile_names.len() + 1));
    }
    if added_rules > 0 {
        extras_en.push(format!("{added_rules} Brave Shield rules"));
        extras_vi.push(format!("{added_rules} luật chặn quảng cáo Brave"));
    }
    if let Some(ref se) = search_opt {
        extras_en.push(format!("Search: {se}"));
        extras_vi.push(format!("Tìm kiếm: {se}"));
    }
    if let Some(ref d) = dns_opt {
        extras_en.push(format!("DoH: {d}"));
        extras_vi.push(format!("DNS: {d}"));
    }

    let suffix_en = if extras_en.is_empty() {
        String::new()
    } else {
        format!(" · Synced {}", extras_en.join(", "))
    };
    let suffix_vi = if extras_vi.is_empty() {
        String::new()
    } else {
        format!(" · Đồng bộ {}", extras_vi.join(", "))
    };

    BrowserImportReport {
        ok: true,
        source_name: source_label.to_string(),
        bookmarks_added: added,
        bookmarks_skipped_dup: skipped,
        profiles_imported: extra_profile_names,
        custom_adblock_rules_added: added_rules,
        imported_search_engine: search_opt,
        imported_secure_dns: dns_opt,
        message_en: format!(
            "✓ Imported {added} bookmarks from {source_label} ({skipped} duplicates skipped){suffix_en}"
        ),
        message_vi: format!(
            "✓ Đã nhập {added} dấu trang từ {source_label} (bỏ qua {skipped} link trùng){suffix_vi}"
        ),
    }
}

pub fn import_from_source(
    source_id_or_path: &str,
    banana_data_dir: &Path,
    downloads_dir: &Path,
    primary_container_id: &str,
    bookmarks: &mut BookmarkManager,
    resolve_secondary_profile: &mut dyn FnMut(usize, &str) -> Option<String>,
) -> BrowserImportReport {
    let trimmed = source_id_or_path.trim().trim_matches('"');
    let primary_cid = effective_bookmark_container_id(primary_container_id);

    // Case 1: Netscape `.html` file (imports directly into the active profile!)
    if trimmed == "html_downloads"
        || trimmed.to_ascii_lowercase().ends_with(".html")
        || trimmed.to_ascii_lowercase().ends_with(".htm")
    {
        let target_path = if trimmed == "html_downloads" {
            detect_installed_browsers(downloads_dir)
                .into_iter()
                .find(|b| b.id == "html_downloads")
                .map(|b| PathBuf::from(b.path_display))
        } else {
            Some(PathBuf::from(trimmed))
        };

        let Some(p) = target_path else {
            return BrowserImportReport {
                ok: false,
                source_name: "Bookmarks HTML".to_string(),
                message_en: "No bookmarks*.html file found in your Downloads folder.".to_string(),
                message_vi: "Không tìm thấy tệp bookmarks*.html trong thư mục Downloads.".to_string(),
                ..Default::default()
            };
        };

        let Ok(raw_html) = fs::read_to_string(&p) else {
            return BrowserImportReport {
                ok: false,
                source_name: "Bookmarks HTML".to_string(),
                message_en: format!("Could not read HTML file: {}", p.display()),
                message_vi: format!("Không đọc được tệp HTML: {}", p.display()),
                ..Default::default()
            };
        };

        let entries = parse_netscape_bookmarks_html(&raw_html);
        let mut added = 0usize;
        let mut skipped = 0usize;
        for (title, url, folder) in entries {
            if bookmarks.import_upsert_in(&primary_cid, &title, &url, &folder) {
                added += 1;
            } else {
                skipped += 1;
            }
        }
        bookmarks.save();
        return BrowserImportReport {
            ok: true,
            source_name: "Bookmarks HTML".to_string(),
            bookmarks_added: added,
            bookmarks_skipped_dup: skipped,
            message_en: format!("✓ Imported {added} bookmarks from HTML file into this profile ({skipped} duplicates skipped)"),
            message_vi: format!("✓ Đã nhập {added} dấu trang từ tệp HTML vào Hồ sơ hiện tại (bỏ qua {skipped} link trùng)"),
            ..Default::default()
        };
    }

    // Case 2: Installed Chromium/Brave browser ID (`brave` | `chrome` | `edge` | `coccoc`)
    if let Some((label, root)) = resolve_browser_user_data_root(trimmed) {
        return import_from_chromium_dir(
            &label,
            &root,
            banana_data_dir,
            &primary_cid,
            bookmarks,
            resolve_secondary_profile,
        );
    }

    // Case 3: Custom directory path containing `Bookmarks` (single profile) or `User Data` (multi-profile)
    let custom_dir = PathBuf::from(trimmed);
    if custom_dir.join("Bookmarks").is_file() {
        if let Ok(raw_bm) = fs::read_to_string(custom_dir.join("Bookmarks")) {
            let entries = parse_chromium_bookmarks_json(&raw_bm, "");
            let mut added = 0usize;
            for (t, u, f) in entries {
                if bookmarks.import_upsert_in(&primary_cid, &t, &u, &f) {
                    added += 1;
                }
            }
            bookmarks.save();
            return BrowserImportReport {
                ok: true,
                source_name: "Custom Profile".to_string(),
                bookmarks_added: added,
                message_en: format!("✓ Imported {added} bookmarks into this profile."),
                message_vi: format!("✓ Đã nhập {added} dấu trang vào Hồ sơ hiện tại."),
                ..Default::default()
            };
        }
    } else if custom_dir.is_dir() {
        return import_from_chromium_dir(
            "Custom Browser",
            &custom_dir,
            banana_data_dir,
            &primary_cid,
            bookmarks,
            resolve_secondary_profile,
        );
    }

    BrowserImportReport {
        ok: false,
        source_name: trimmed.to_string(),
        message_en: "Could not locate browser profile folder or bookmarks.html file.".to_string(),
        message_vi: "Không tìm thấy thư mục trình duyệt hoặc tệp bookmarks.html tại đường dẫn này.".to_string(),
        ..Default::default()
    }
}

/// Truncates menu labels cleanly so ultra-long webpage titles never stretch popup menus across the whole screen.
fn truncate_menu_label(raw: &str, max_chars: usize) -> String {
    let single_line: String = raw
        .chars()
        .map(|c| if c == '\n' || c == '\r' || c == '\t' { ' ' } else { c })
        .collect();
    let trimmed = single_line.trim();
    if trimmed.chars().count() <= max_chars {
        trimmed.to_string()
    } else {
        let mut s: String = trimmed.chars().take(max_chars.saturating_sub(1)).collect();
        s.push('…');
        s
    }
}

fn push_menu_action(
    actions: &mut Vec<PopupMenuAction>,
    action: PopupMenuAction,
    label: String,
) -> PopupMenuEntry {
    actions.push(action);
    PopupMenuEntry::Action {
        cmd_id: actions.len(), // 1-based command ID (`0` = cancelled in Win32 / AppKit)
        label,
        enabled: true,
    }
}

/// Recursively turns `(relative_subpath, &BookmarkEntry)` items into nested `PopupMenuEntry::Submenu` folders
/// and leaf `PopupMenuEntry::Action` links (capped at 6 nesting levels & 120 items per level for instant rendering).
fn build_recursive_folder_entries(
    scoped_items: &[(&str, &BookmarkEntry)],
    depth: usize,
    is_en: bool,
    actions: &mut Vec<PopupMenuAction>,
) -> Vec<PopupMenuEntry> {
    let mut entries = Vec::new();
    let mut direct_links: Vec<&BookmarkEntry> = Vec::new();
    let mut child_buckets: Vec<(String, Vec<(&str, &BookmarkEntry)>)> = Vec::new();

    for &(rel_path, bm) in scoped_items {
        let trimmed = rel_path.trim().trim_matches('/');
        if trimmed.is_empty() || depth >= 5 {
            direct_links.push(bm);
        } else {
            let (head, tail) = match trimmed.find('/') {
                Some(idx) => (trimmed[..idx].trim(), trimmed[idx + 1..].trim()),
                None => (trimmed, ""),
            };
            let head_lower = head.to_lowercase();
            if let Some((_, bucket)) = child_buckets
                .iter_mut()
                .find(|(k, _)| k.to_lowercase() == head_lower)
            {
                bucket.push((tail, bm));
            } else {
                child_buckets.push((head.to_string(), vec![(tail, bm)]));
            }
        }
    }

    // 1. Subfolders first (standard Chrome / Brave folder menu order)
    for (sub_name, bucket) in child_buckets {
        let total = bucket.len();
        let sub_children = build_recursive_folder_entries(&bucket, depth + 1, is_en, actions);
        let lbl = format!("📁 {} ({})", truncate_menu_label(&sub_name, 38), total);
        entries.push(PopupMenuEntry::Submenu {
            label: lbl,
            children: sub_children,
        });
    }

    // 2. Direct links in this folder (up to 85 directly shown; if more, add a quick Search action)
    let max_direct = 85usize;
    for bm in direct_links.iter().take(max_direct) {
        let display = if bm.title.trim().is_empty() {
            truncate_menu_label(&bm.url, 56)
        } else {
            truncate_menu_label(&bm.title, 56)
        };
        entries.push(push_menu_action(
            actions,
            PopupMenuAction::OpenUrl(bm.url.clone()),
            display,
        ));
    }

    if direct_links.len() > max_direct {
        let rem = direct_links.len() - max_direct;
        let more_lbl = if is_en {
            format!("🔍 +{rem} more items — Open Search Panel...")
        } else {
            format!("🔍 Còn +{rem} trang nữa — Mở khung Tìm kiếm...")
        };
        entries.push(PopupMenuEntry::Separator);
        entries.push(push_menu_action(
            actions,
            PopupMenuAction::ManageAndSearch(String::new()),
            more_lbl,
        ));
    }

    entries
}

impl BookmarkManager {
    /// Builds a platform-agnostic hierarchical popup menu tree + `1`-indexed `PopupMenuAction` table
    /// scoped strictly to `container_id` (the active tab's isolated profile!).
    pub fn build_popup_menu_model_for(
        &self,
        container_id: &str,
        kind: &str,
        folder: &str,
        start_index: usize,
        is_en: bool,
    ) -> (Vec<PopupMenuEntry>, Vec<PopupMenuAction>) {
        let cid = effective_bookmark_container_id(container_id);
        let profile_count = self.count_for(&cid);
        let mut actions = Vec::new();
        let mut root_entries = Vec::new();

        match kind {
            "other" => {
                let scoped: Vec<(&str, &BookmarkEntry)> = self
                    .items
                    .iter()
                    .filter(|b| {
                        effective_bookmark_container_id(&b.container_id) == cid
                            && is_other_bookmarks_folder(&b.folder)
                    })
                    .map(|b| (strip_other_bookmarks_prefix(&b.folder), b))
                    .collect();

                root_entries.extend(build_recursive_folder_entries(&scoped, 0, is_en, &mut actions));

                if root_entries.is_empty() {
                    root_entries.push(PopupMenuEntry::Action {
                        cmd_id: 0,
                        label: if is_en {
                            "(Empty folder)".to_string()
                        } else {
                            "(Thư mục trống)".to_string()
                        },
                        enabled: false,
                    });
                }

                root_entries.push(PopupMenuEntry::Separator);
                root_entries.push(push_menu_action(
                    &mut actions,
                    PopupMenuAction::BookmarkCurrentHere("Other".to_string()),
                    if is_en {
                        "★ Bookmark Current Tab to Other Bookmarks".to_string()
                    } else {
                        "★ Lưu Tab hiện tại vào Dấu trang khác".to_string()
                    },
                ));
                root_entries.push(push_menu_action(
                    &mut actions,
                    PopupMenuAction::ManageAndSearch("Other".to_string()),
                    if is_en {
                        "🔍 Search & Manage Other Bookmarks...".to_string()
                    } else {
                        "🔍 Tìm kiếm & Quản lý Dấu trang khác...".to_string()
                    },
                ));
            }
            "overflow" => {
                let (bar_nodes, _) = self.compute_bar_layout_for(&cid);
                let slice = if start_index < bar_nodes.len() {
                    &bar_nodes[start_index..]
                } else {
                    &[]
                };

                for node in slice.iter().take(90) {
                    if node.kind == "folder" {
                        let target_lower = node.folder.to_lowercase();
                        let scoped: Vec<(&str, &BookmarkEntry)> = self
                            .items
                            .iter()
                            .filter(|b| {
                                effective_bookmark_container_id(&b.container_id) == cid
                                    && !is_other_bookmarks_folder(&b.folder)
                            })
                            .filter_map(|b| {
                                let tf = b.folder.trim();
                                let mut parts = tf.splitn(2, '/');
                                let head = parts.next().unwrap_or("").trim();
                                if !head.is_empty() && head.to_lowercase() == target_lower {
                                    Some((parts.next().unwrap_or("").trim(), b))
                                } else {
                                    None
                                }
                            })
                            .collect();
                        let mut sub_children =
                            build_recursive_folder_entries(&scoped, 1, is_en, &mut actions);
                        sub_children.push(PopupMenuEntry::Separator);
                        sub_children.push(push_menu_action(
                            &mut actions,
                            PopupMenuAction::BookmarkCurrentHere(node.folder.clone()),
                            if is_en {
                                format!("★ Bookmark Current Tab in \"{}\"", truncate_menu_label(&node.folder, 24))
                            } else {
                                format!("★ Lưu Tab này vào \"{}\"", truncate_menu_label(&node.folder, 24))
                            },
                        ));
                        root_entries.push(PopupMenuEntry::Submenu {
                            label: format!("📁 {} ({})", truncate_menu_label(&node.label, 38), node.count),
                            children: sub_children,
                        });
                    } else {
                        let lbl = if node.label.trim().is_empty() {
                            truncate_menu_label(&node.url, 56)
                        } else {
                            truncate_menu_label(&node.label, 56)
                        };
                        root_entries.push(push_menu_action(
                            &mut actions,
                            PopupMenuAction::OpenUrl(node.url.clone()),
                            lbl,
                        ));
                    }
                }

                if slice.len() > 90 {
                    let extra = slice.len() - 90;
                    root_entries.push(PopupMenuEntry::Separator);
                    root_entries.push(push_menu_action(
                        &mut actions,
                        PopupMenuAction::ManageAndSearch(String::new()),
                        if is_en {
                            format!("🔍 +{extra} more items — Search Bookmarks...")
                        } else {
                            format!("🔍 Còn +{extra} mục nữa — Mở Tìm kiếm Dấu trang...")
                        },
                    ));
                }

                root_entries.push(PopupMenuEntry::Separator);
                root_entries.push(push_menu_action(
                    &mut actions,
                    PopupMenuAction::ManageAndSearch(String::new()),
                    if is_en {
                        format!("🔍 Search & Manage Profile Bookmarks ({profile_count})...")
                    } else {
                        format!("🔍 Tìm kiếm & Quản lý dấu trang Hồ sơ này ({profile_count})...")
                    },
                ));
            }
            _ => {
                // Specific top-level folder on the active profile's Bookmarks Bar (`kind == "folder"`)
                let target = folder.trim();
                let target_lower = target.to_lowercase();
                let scoped: Vec<(&str, &BookmarkEntry)> = self
                    .items
                    .iter()
                    .filter(|b| {
                        effective_bookmark_container_id(&b.container_id) == cid
                            && !is_other_bookmarks_folder(&b.folder)
                    })
                    .filter_map(|b| {
                        let tf = b.folder.trim();
                        let mut parts = tf.splitn(2, '/');
                        let head = parts.next().unwrap_or("").trim();
                        if !head.is_empty() && head.to_lowercase() == target_lower {
                            Some((parts.next().unwrap_or("").trim(), b))
                        } else {
                            None
                        }
                    })
                    .collect();

                let all_folder_urls: Vec<String> = scoped.iter().map(|(_, b)| b.url.clone()).collect();
                root_entries.extend(build_recursive_folder_entries(&scoped, 1, is_en, &mut actions));

                // Include any explicit empty subfolders directly inside `target`
                let prefix_low = format!("{target_lower}/");
                for f in &self.folders {
                    if effective_bookmark_container_id(&f.container_id) != cid {
                        continue;
                    }
                    let cf = sanitize_folder_path(&f.folder);
                    let cf_low = cf.to_lowercase();
                    if cf_low.starts_with(&prefix_low) {
                        let sub_tail = cf[target.len() + 1..].trim();
                        let sub_head = sub_tail.split('/').next().unwrap_or("").trim();
                        if !sub_head.is_empty() {
                            let full_sub = format!("{target}/{sub_head}");
                            let sub_lbl_check = format!("📁 {sub_head}");
                            let already_shown = root_entries.iter().any(|e| {
                                matches!(e, PopupMenuEntry::Submenu { label, .. } if label.to_lowercase().starts_with(&sub_lbl_check.to_lowercase()))
                            });
                            if !already_shown {
                                let mut empty_sub_children = vec![
                                    PopupMenuEntry::Action {
                                        cmd_id: 0,
                                        label: if is_en {
                                            "(Empty folder)".to_string()
                                        } else {
                                            "(Thư mục trống)".to_string()
                                        },
                                        enabled: false,
                                    },
                                    PopupMenuEntry::Separator,
                                ];
                                empty_sub_children.push(push_menu_action(
                                    &mut actions,
                                    PopupMenuAction::BookmarkCurrentHere(full_sub.clone()),
                                    if is_en {
                                        "★ Bookmark Current Tab Here".to_string()
                                    } else {
                                        "★ Lưu Tab hiện tại vào thư mục này".to_string()
                                    },
                                ));
                                empty_sub_children.push(push_menu_action(
                                    &mut actions,
                                    PopupMenuAction::DeleteFolder(full_sub),
                                    if is_en {
                                        "🗑 Delete Subfolder".to_string()
                                    } else {
                                        "🗑 Xóa thư mục con này".to_string()
                                    },
                                ));
                                root_entries.push(PopupMenuEntry::Submenu {
                                    label: format!("📁 {} (0)", truncate_menu_label(sub_head, 38)),
                                    children: empty_sub_children,
                                });
                            }
                        }
                    }
                }

                if root_entries.is_empty() {
                    root_entries.push(PopupMenuEntry::Action {
                        cmd_id: 0,
                        label: if is_en {
                            "(Empty folder)".to_string()
                        } else {
                            "(Thư mục trống)".to_string()
                        },
                        enabled: false,
                    });
                }

                root_entries.push(PopupMenuEntry::Separator);
                root_entries.push(push_menu_action(
                    &mut actions,
                    PopupMenuAction::BookmarkCurrentHere(target.to_string()),
                    if is_en {
                        "★ Bookmark Current Tab Here".to_string()
                    } else {
                        "★ Lưu Tab hiện tại vào thư mục này".to_string()
                    },
                ));
                if (2..=12).contains(&all_folder_urls.len()) {
                    let n = all_folder_urls.len();
                    root_entries.push(push_menu_action(
                        &mut actions,
                        PopupMenuAction::OpenAllUrls(all_folder_urls),
                        if is_en {
                            format!("↗ Open All {n} Bookmarks in New Tabs")
                        } else {
                            format!("↗ Mở tất cả {n} trang trong Tab mới")
                        },
                    ));
                }
                root_entries.push(push_menu_action(
                    &mut actions,
                    PopupMenuAction::NewSubfolder(target.to_string()),
                    if is_en {
                        "📁+ New Subfolder...".to_string()
                    } else {
                        "📁+ Tạo thư mục con...".to_string()
                    },
                ));
                root_entries.push(push_menu_action(
                    &mut actions,
                    PopupMenuAction::RenameFolder(target.to_string()),
                    if is_en {
                        format!("✎ Rename \"{}\"...", truncate_menu_label(target, 24))
                    } else {
                        format!("✎ Đổi tên \"{}\"...", truncate_menu_label(target, 24))
                    },
                ));
                root_entries.push(push_menu_action(
                    &mut actions,
                    PopupMenuAction::DeleteFolder(target.to_string()),
                    if is_en {
                        format!("🗑 Delete Folder \"{}\"...", truncate_menu_label(target, 22))
                    } else {
                        format!("🗑 Xóa thư mục \"{}\"...", truncate_menu_label(target, 22))
                    },
                ));
                root_entries.push(push_menu_action(
                    &mut actions,
                    PopupMenuAction::ManageAndSearch(target.to_string()),
                    if is_en {
                        format!("🔍 Search in \"{}\"...", truncate_menu_label(target, 26))
                    } else {
                        format!("🔍 Tìm & Quản lý trong \"{}\"...", truncate_menu_label(target, 26))
                    },
                ));
            }
        }

        (root_entries, actions)
    }
}

static WIN32_MENU_THEME_MODE: std::sync::atomic::AtomicI32 =
    std::sync::atomic::AtomicI32::new(-1);

/// Synchronizes Windows 10/11 Win32 `CreatePopupMenu` theme (`uxtheme.dll` ordinals 135 & 136):
/// - `"light"` -> `3` (`ForceLight`)
/// - `"system"` -> `1` (`AllowDark`, follows OS theme)
/// - `"dark"` -> `2` (`ForceDark`)
#[cfg(target_os = "windows")]
pub fn sync_win32_popup_menu_theme(theme: &str) {
    use std::sync::atomic::Ordering;
    use windows::core::{HSTRING, PCSTR};
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

    let desired_mode = match theme {
        "light" => 3,
        "system" => 1,
        _ => 2,
    };
    if WIN32_MENU_THEME_MODE.swap(desired_mode, Ordering::Relaxed) == desired_mode {
        return;
    }

    unsafe {
        let dll = HSTRING::from("uxtheme.dll");
        if let Ok(hmod) = LoadLibraryW(&dll) {
            if let Some(proc_135) = GetProcAddress(hmod, PCSTR::from_raw(135usize as *const u8)) {
                let set_mode: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(proc_135);
                let _ = set_mode(desired_mode);
            }
            if let Some(proc_136) = GetProcAddress(hmod, PCSTR::from_raw(136usize as *const u8)) {
                let flush_themes: unsafe extern "system" fn() = std::mem::transmute(proc_136);
                flush_themes();
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub fn sync_win32_popup_menu_theme(_theme: &str) {}

#[cfg(target_os = "windows")]
unsafe fn populate_win32_hmenu(
    menu: windows::Win32::UI::WindowsAndMessaging::HMENU,
    entries: &[PopupMenuEntry],
) {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING,
    };

    for entry in entries {
        match entry {
            PopupMenuEntry::Separator => {
                let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            }
            PopupMenuEntry::Action {
                cmd_id,
                label,
                enabled,
            } => {
                let escaped = label.replace('&', "&&");
                let w = HSTRING::from(escaped);
                let mut flags = MF_STRING;
                if !*enabled {
                    flags |= MF_GRAYED;
                }
                let _ = AppendMenuW(menu, flags, *cmd_id, PCWSTR(w.as_ptr()));
            }
            PopupMenuEntry::Submenu { label, children } => {
                if let Ok(sub) = CreatePopupMenu() {
                    populate_win32_hmenu(sub, children);
                    let escaped = label.replace('&', "&&");
                    let w = HSTRING::from(escaped);
                    let _ = AppendMenuW(menu, MF_POPUP, sub.0 as usize, PCWSTR(w.as_ptr()));
                }
            }
        }
    }
}

/// Displays a native OS multi-level popup menu directly above all child WebViews (`0 MB` RAM, `0.1 ms` open,
/// zero `HWND` clipping) and returns the selected `1`-based `cmd_id` (or `None` if dismissed).
#[cfg(target_os = "windows")]
pub fn show_native_bookmark_popup_menu(
    entries: &[PopupMenuEntry],
    _shell_webview: &wry::WebView,
    screen_x: i32,
    screen_y: i32,
    _logical_x: f64,
    _logical_y: f64,
) -> Option<usize> {
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        CreatePopupMenu, DestroyMenu, GetAncestor, GetForegroundWindow, PostMessageW,
        SetForegroundWindow, TrackPopupMenuEx, GA_ROOT, TPM_LEFTALIGN, TPM_RETURNCMD,
        TPM_RIGHTBUTTON, TPM_TOPALIGN, WM_NULL,
    };

    if entries.is_empty() {
        return None;
    }

    unsafe {
        let menu = CreatePopupMenu().ok()?;
        populate_win32_hmenu(menu, entries);

        let fg = GetForegroundWindow();
        let owner = {
            let root = GetAncestor(fg, GA_ROOT);
            if root.is_invalid() { fg } else { root }
        };
        if !owner.is_invalid() {
            let _ = SetForegroundWindow(owner);
        }

        let flags = (TPM_RETURNCMD | TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RIGHTBUTTON).0;
        let selected = TrackPopupMenuEx(menu, flags, screen_x, screen_y, owner, None);
        if !owner.is_invalid() {
            let _ = PostMessageW(owner, WM_NULL, WPARAM(0), LPARAM(0));
        }
        let _ = DestroyMenu(menu);

        if selected.0 > 0 {
            Some(selected.0 as usize)
        } else {
            None
        }
    }
}

#[cfg(target_os = "macos")]
static MACOS_SELECTED_CMD: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

#[cfg(target_os = "macos")]
fn ensure_macos_menu_target_class() -> Option<&'static objc2::runtime::AnyClass> {
    use objc2::runtime::{AnyClass, AnyObject};
    use std::ffi::{c_char, c_void, CString};
    use std::sync::OnceLock;

    static CLS: OnceLock<Option<&'static AnyClass>> = OnceLock::new();

    extern "C" {
        fn objc_allocateClassPair(
            superclass: *const c_void,
            name: *const c_char,
            extra_bytes: usize,
        ) -> *mut c_void;
        fn class_addMethod(
            cls: *mut c_void,
            name: *const c_void,
            imp: unsafe extern "C" fn(*mut AnyObject, *const c_void, *mut AnyObject),
            types: *const c_char,
        ) -> bool;
        fn objc_registerClassPair(cls: *mut c_void);
        fn sel_registerName(str: *const c_char) -> *const c_void;
    }

    unsafe extern "C" fn handle_menu_pick(
        _this: *mut AnyObject,
        _cmd: *const c_void,
        sender: *mut AnyObject,
    ) {
        if !sender.is_null() {
            let tag: isize = objc2::msg_send![sender, tag];
            if tag > 0 {
                MACOS_SELECTED_CMD.store(tag as usize, std::sync::atomic::Ordering::SeqCst);
            }
        }
    }

    *CLS.get_or_init(|| unsafe {
        if let Some(existing) = AnyClass::get("BananaBookmarkMenuTarget") {
            return Some(existing);
        }
        let super_cls = AnyClass::get("NSObject")?;
        let cname = CString::new("BananaBookmarkMenuTarget").ok()?;
        let pair = objc_allocateClassPair(
            super_cls as *const AnyClass as *const c_void,
            cname.as_ptr(),
            0,
        );
        if pair.is_null() {
            return AnyClass::get("BananaBookmarkMenuTarget");
        }
        let sel_name = CString::new("onBananaBookmarkMenuPick:").ok()?;
        let sel_ptr = sel_registerName(sel_name.as_ptr());
        let types = CString::new("v@:@").ok()?;
        let _ = class_addMethod(pair, sel_ptr, handle_menu_pick, types.as_ptr());
        objc_registerClassPair(pair);
        AnyClass::get("BananaBookmarkMenuTarget")
    })
}

#[cfg(target_os = "macos")]
unsafe fn build_macos_nsmenu(
    entries: &[PopupMenuEntry],
    target_obj: &objc2::runtime::AnyObject,
) -> Option<objc2::rc::Retained<objc2::runtime::AnyObject>> {
    use objc2::{
        msg_send, msg_send_id,
        rc::Retained,
        runtime::{AnyClass, AnyObject},
        sel,
    };
    use objc2_foundation::NSString;

    let menu_cls = AnyClass::get("NSMenu")?;
    let item_cls = AnyClass::get("NSMenuItem")?;
    let menu: Retained<AnyObject> = msg_send_id![menu_cls, new];
    let _: () = msg_send![&menu, setAutoenablesItems: false];
    let empty_key = NSString::from_str("");

    for entry in entries {
        match entry {
            PopupMenuEntry::Separator => {
                let sep: Retained<AnyObject> = msg_send_id![item_cls, separatorItem];
                let _: () = msg_send![&menu, addItem: &*sep];
            }
            PopupMenuEntry::Action {
                cmd_id,
                label,
                enabled,
            } => {
                let ns_title = NSString::from_str(label);
                let item: Retained<AnyObject> = if *enabled && *cmd_id > 0 {
                    msg_send_id![
                        &menu,
                        addItemWithTitle: &*ns_title,
                        action: Some(sel!(onBananaBookmarkMenuPick:)),
                        keyEquivalent: &*empty_key
                    ]
                } else {
                    msg_send_id![
                        &menu,
                        addItemWithTitle: &*ns_title,
                        action: None::<objc2::runtime::Sel>,
                        keyEquivalent: &*empty_key
                    ]
                };
                if *enabled && *cmd_id > 0 {
                    let _: () = msg_send![&item, setTarget: Some(target_obj)];
                    let _: () = msg_send![&item, setTag: *cmd_id as isize];
                }
                let _: () = msg_send![&item, setEnabled: *enabled];
            }
            PopupMenuEntry::Submenu { label, children } => {
                if let Some(sub_menu) = build_macos_nsmenu(children, target_obj) {
                    let ns_title = NSString::from_str(label);
                    let item: Retained<AnyObject> = msg_send_id![
                        &menu,
                        addItemWithTitle: &*ns_title,
                        action: None::<objc2::runtime::Sel>,
                        keyEquivalent: &*empty_key
                    ];
                    let _: () = msg_send![&item, setSubmenu: Some(&*sub_menu)];
                }
            }
        }
    }
    Some(menu)
}

#[cfg(target_os = "macos")]
pub fn show_native_bookmark_popup_menu(
    entries: &[PopupMenuEntry],
    shell_webview: &wry::WebView,
    _screen_x: i32,
    _screen_y: i32,
    logical_x: f64,
    logical_y: f64,
) -> Option<usize> {
    use objc2::{msg_send, msg_send_id, rc::Retained, runtime::AnyObject};
    use objc2_foundation::{NSPoint, NSRect};
    use std::sync::atomic::Ordering;
    use wry::WebViewExtMacOS;

    if entries.is_empty() {
        return None;
    }
    MACOS_SELECTED_CMD.store(0, Ordering::SeqCst);
    let target_cls = ensure_macos_menu_target_class()?;

    unsafe {
        let target_obj: Retained<AnyObject> = msg_send_id![target_cls, new];
        let root_menu = build_macos_nsmenu(entries, &target_obj)?;
        let raw_wv = shell_webview.webview();
        let flipped: bool = msg_send![&raw_wv, isFlipped];
        let y_in_view = if flipped {
            logical_y
        } else {
            let bounds: NSRect = msg_send![&raw_wv, bounds];
            (bounds.size.height - logical_y).max(0.0)
        };
        let pt = NSPoint::new(logical_x, y_in_view);
        let _: bool = msg_send![
            &root_menu,
            popUpMenuPositioningItem: None::<&AnyObject>,
            atLocation: pt,
            inView: Some(&*raw_wv)
        ];
    }

    let picked = MACOS_SELECTED_CMD.swap(0, Ordering::SeqCst);
    (picked > 0).then_some(picked)
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub fn show_native_bookmark_popup_menu(
    _entries: &[PopupMenuEntry],
    _shell_webview: &wry::WebView,
    _screen_x: i32,
    _screen_y: i32,
    _logical_x: f64,
    _logical_y: f64,
) -> Option<usize> {
    None
}

/// Deterministic Stage 14+15 Self-Test verifying Brave JSON Bookmarks + Nested Multi-Level Folders +
/// Other Bookmarks Partitioning + Overflow Popup Menu Tree + Brave Shields Rules + DoH + Search + Netscape HTML Import.
pub fn run_bookmarks_and_brave_import_self_test() {
    let tmp_root = env::temp_dir().join("BananaBrowser_BraveImport_SelfTest");
    let _ = fs::remove_dir_all(&tmp_root);
    let mock_brave = tmp_root.join("MockBraveUserData");
    let banana_data = tmp_root.join("MockBananaData");
    let _ = fs::create_dir_all(mock_brave.join("Default"));
    let _ = fs::create_dir_all(mock_brave.join("Profile 1"));
    let _ = fs::create_dir_all(&banana_data);

    // 1. Mock Brave `Local State` with multi-profile names, Brave Shields custom adblock filters & Cloudflare DoH
    let local_state_json = r#"{
        "profile": {
            "info_cache": {
                "Default": { "name": "Personal Brave" },
                "Profile 1": { "name": "TikTok Shop US" }
            }
        },
        "brave": {
            "ad_block": {
                "custom_filters": "||annoying-popup-banner.example^\n! comment\n||tracker-pixel.example/collect"
            }
        },
        "dns_over_https": {
            "mode": "secure",
            "templates": "https://mozilla.cloudflare-dns.com/dns-query"
        }
    }"#;
    fs::write(mock_brave.join("Local State"), local_state_json).expect("write mock Local State");

    // 2. Mock Brave `Default/Preferences` with Brave Search
    let pref_json = r#"{
        "default_search_provider_data": {
            "template_url_data": {
                "short_name": "Brave",
                "keyword": ":br",
                "url": "https://search.brave.com/search?q={searchTerms}"
            }
        }
    }"#;
    fs::write(mock_brave.join("Default").join("Preferences"), pref_json)
        .expect("write mock Preferences");

    // 3. Mock Brave `Default/Bookmarks` & `Profile 1/Bookmarks`
    let bm_default = r#"{
        "roots": {
            "bookmark_bar": {
                "type": "folder",
                "name": "Bookmarks bar",
                "children": [
                    { "type": "url", "name": "GitHub Rust", "url": "https://github.com/rust-lang/rust" },
                    {
                        "type": "folder",
                        "name": "Dev Tools",
                        "children": [
                            { "type": "url", "name": "Crates.io", "url": "https://crates.io" },
                            {
                                "type": "folder",
                                "name": "Rust Docs",
                                "children": [
                                    { "type": "url", "name": "Std Lib", "url": "https://doc.rust-lang.org/std/" }
                                ]
                            }
                        ]
                    }
                ]
            },
            "other": {
                "type": "folder",
                "name": "Other bookmarks",
                "children": [
                    { "type": "url", "name": "Duong Birken", "url": "https://duongbirken.deta.vn" },
                    {
                        "type": "folder",
                        "name": "Reading",
                        "children": [
                            { "type": "url", "name": "MDN Web Docs", "url": "https://developer.mozilla.org" }
                        ]
                    }
                ]
            }
        }
    }"#;
    fs::write(mock_brave.join("Default").join("Bookmarks"), bm_default).expect("write Default Bookmarks");

    let bm_prof1 = r#"{
        "roots": {
            "bookmark_bar": {
                "type": "folder",
                "name": "Bookmarks bar",
                "children": [
                    { "type": "url", "name": "Seller Center", "url": "https://seller-us.tiktok.com" },
                    { "type": "url", "name": "Duplicate GitHub", "url": "https://github.com/rust-lang/rust/" }
                ]
            }
        }
    }"#;
    fs::write(mock_brave.join("Profile 1").join("Bookmarks"), bm_prof1)
        .expect("write Profile 1 Bookmarks");

    let mut mgr = BookmarkManager::load(&banana_data);
    // Simulate legacy v0.9.0/v0.9.1 merged profile bookmark in `personal` before per-profile migration
    let _ = mgr.add_deduped_in(
        "personal",
        "Legacy TikTok Ads",
        "https://ads.tiktok.com",
        "TikTok Shop US/Campaigns",
    );
    let report = import_from_chromium_dir(
        "Brave Browser",
        &mock_brave,
        &banana_data,
        "personal",
        &mut mgr,
        &mut |_idx, pname| {
            if pname == "TikTok Shop US" {
                Some("tiktok_shop_us".to_string())
            } else {
                None
            }
        },
    );
    assert!(report.ok);
    // Both `Default` (5 bookmarks) AND `Profile 1` (2 bookmarks, including its own copy of GitHub Rust!)
    // now import cleanly into their respective isolated profiles!
    assert_eq!(report.bookmarks_added, 7);
    assert_eq!(report.bookmarks_skipped_dup, 0);
    assert_eq!(report.profiles_imported, vec!["TikTok Shop US".to_string()]);
    assert_eq!(report.custom_adblock_rules_added, 2);
    assert_eq!(report.imported_search_engine.as_deref(), Some("brave"));
    assert_eq!(report.imported_secure_dns.as_deref(), Some("cloudflare"));
    assert!(mgr.is_bookmarked_in("personal", "https://crates.io"));
    assert!(mgr.is_bookmarked_in("personal", "https://doc.rust-lang.org/std/"));
    assert!(!mgr.is_bookmarked_in("personal", "https://seller-us.tiktok.com"));
    assert!(mgr.is_bookmarked_in("tiktok_shop_us", "https://seller-us.tiktok.com"));
    assert!(mgr.is_bookmarked_in("tiktok_shop_us", "https://github.com/rust-lang/rust"));
    // Legacy merged entry moved out of `personal` into `tiktok_shop_us` under `Campaigns`!
    assert!(!mgr.is_bookmarked_in("personal", "https://ads.tiktok.com"));
    assert!(mgr.is_bookmarked_in("tiktok_shop_us", "https://ads.tiktok.com"));

    // Verify Top-Bar folder grouping + `Other Bookmarks` separation per profile!
    let (personal_bar, personal_other) = mgr.compute_bar_layout_for("personal");
    assert_eq!(personal_other, 2, "Expected 2 items partitioned into Personal Other Bookmarks");
    assert_eq!(
        personal_bar.len(),
        2,
        "Expected 2 clean top-level bar nodes on Personal: GitHub Rust (url) & Dev Tools (folder)"
    );
    assert_eq!(personal_bar[1].kind, "folder");
    assert_eq!(personal_bar[1].label, "Dev Tools");
    assert_eq!(personal_bar[1].count, 2);

    let (shop_bar, shop_other) = mgr.compute_bar_layout_for("tiktok_shop_us");
    assert_eq!(shop_other, 0);
    assert_eq!(
        shop_bar.len(),
        3,
        "Expected 3 bar nodes on TikTok Shop US: Campaigns (migrated folder), Seller Center, Duplicate GitHub"
    );

    let (dev_menu, dev_actions) =
        mgr.build_popup_menu_model_for("personal", "folder", "Dev Tools", 0, true);
    assert!(
        dev_menu
            .iter()
            .any(|e| matches!(e, PopupMenuEntry::Submenu { label, .. } if label.contains("Rust Docs"))),
        "Expected nested 'Rust Docs' submenu inside 'Dev Tools' folder popup"
    );
    assert!(
        dev_actions
            .iter()
            .any(|a| a == &PopupMenuAction::OpenUrl("https://doc.rust-lang.org/std/".to_string())),
        "Expected nested Std Lib action in popup action table"
    );
    let (overflow_menu, _) =
        mgr.build_popup_menu_model_for("personal", "overflow", "", 1, false);
    assert!(
        overflow_menu
            .iter()
            .any(|e| matches!(e, PopupMenuEntry::Submenu { label, .. } if label.contains("Dev Tools"))),
        "Expected overflow menu starting at index 1 to contain 'Dev Tools' folder submenu"
    );
    let (other_menu, _) = mgr.build_popup_menu_model_for("personal", "other", "", 0, false);
    assert!(
        other_menu
            .iter()
            .any(|e| matches!(e, PopupMenuEntry::Submenu { label, .. } if label.contains("Reading"))),
        "Expected Other Bookmarks popup menu to contain nested 'Reading' submenu"
    );

    // 4. Verify Netscape HTML Bookmark Import into a specific profile & Toggle Persistence
    let sample_html = r#"<!DOCTYPE NETSCAPE-Bookmark-file-1>
    <DL><p>
        <DT><H3 PERSONAL_TOOLBAR_FOLDER="true">Bookmarks bar</H3>
        <DL><p>
            <DT><A HREF="https://news.ycombinator.com">Hacker &amp; News</A>
        </DL><p>
    </DL><p>"#;
    let html_file = tmp_root.join("bookmarks_export.html");
    fs::write(&html_file, sample_html).expect("write sample html");
    let html_rep = import_from_source(
        &html_file.to_string_lossy(),
        &banana_data,
        &tmp_root,
        "tiktok_shop_us",
        &mut mgr,
        &mut |_, _| None,
    );
    assert!(html_rep.ok && html_rep.bookmarks_added == 1);
    assert!(mgr.is_bookmarked_in("tiktok_shop_us", "https://news.ycombinator.com"));
    assert!(!mgr.is_bookmarked_in("personal", "https://news.ycombinator.com"));

    // Toggle off in `tiktok_shop_us` & reload from disk
    assert_eq!(
        mgr.toggle_bookmark_in("tiktok_shop_us", "HN", "https://news.ycombinator.com", ""),
        Some(false)
    );
    let reloaded = BookmarkManager::load(&banana_data);
    assert_eq!(reloaded.count_for("personal"), 5);
    assert_eq!(reloaded.count_for("tiktok_shop_us"), 3);
    assert!(!reloaded.is_bookmarked_in("tiktok_shop_us", "https://news.ycombinator.com"));

    // 5. Verify Empty Folder Creation, Nested Subfolders, Bookmark Move, Folder Rename & Delete
    let mut fmgr = BookmarkManager::load(&banana_data);
    let created = fmgr
        .create_folder_in("personal", "Bán Hàng")
        .expect("create folder");
    assert_eq!(created, "Bán Hàng");
    let (bar_with_empty, _) = fmgr.compute_bar_layout_for("personal");
    assert!(bar_with_empty
        .iter()
        .any(|n| n.kind == "folder" && n.label == "Bán Hàng" && n.count == 0));

    let _ = fmgr
        .create_folder_in("personal", "Bán Hàng/Shopee")
        .expect("create subfolder");
    assert!(fmgr.add_deduped_in(
        "personal",
        "Shopee Seller",
        "https://banhang.shopee.vn",
        "Bán Hàng/Shopee"
    ));
    let saved_bm = fmgr
        .find_bookmark_in("personal", "https://banhang.shopee.vn")
        .expect("find newly added bookmark");
    let updated_bm = fmgr
        .update_bookmark(
            saved_bm.id,
            "Shopee Kênh Người Bán",
            "https://banhang.shopee.vn",
            "Bán Hàng/Shopee",
        )
        .expect("update bookmark");
    assert_eq!(updated_bm.title, "Shopee Kênh Người Bán");

    let (renamed_to, moved_cnt) = fmgr
        .rename_folder_in("personal", "Bán Hàng", "Kinh Doanh")
        .expect("rename folder tree");
    assert_eq!(renamed_to, "Kinh Doanh");
    assert_eq!(moved_cnt, 1);
    assert_eq!(
        fmgr.find_bookmark_in("personal", "https://banhang.shopee.vn")
            .unwrap()
            .folder,
        "Kinh Doanh/Shopee"
    );

    // Delete folder without deleting bookmarks -> moves bookmark cleanly to root bar (`""`)
    let rescued = fmgr.delete_folder_in("personal", "Kinh Doanh", false);
    assert_eq!(rescued, 1);
    assert_eq!(
        fmgr.find_bookmark_in("personal", "https://banhang.shopee.vn")
            .unwrap()
            .folder,
        ""
    );

    let _ = fs::remove_dir_all(&tmp_root);
}
