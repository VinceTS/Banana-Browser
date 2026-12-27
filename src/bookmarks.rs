use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_BOOKMARKS: usize = 2000;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BookmarkEntry {
    pub id: u64,
    pub title: String,
    pub url: String,
    /// Empty string `""` = Top Bookmarks Bar; non-empty = Folder name.
    #[serde(default)]
    pub folder: String,
    #[serde(default)]
    pub created_at: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
struct BookmarksDiskFile {
    #[serde(default)]
    next_id: u64,
    #[serde(default)]
    items: Vec<BookmarkEntry>,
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
        let disk = BookmarksDiskFile {
            next_id: self.next_id,
            items: self.items.clone(),
        };
        if let Ok(json) = serde_json::to_string_pretty(&disk) {
            let _ = fs::write(self.data_dir.join("bookmarks.json"), json);
        }
    }

    pub fn is_bookmarked(&self, url: &str) -> bool {
        let key = normalize_bookmark_key(url);
        if key.is_empty() || key.starts_with("banana://") || key == "about:blank" {
            return false;
        }
        self.items
            .iter()
            .any(|b| normalize_bookmark_key(&b.url) == key)
    }

    /// Toggles bookmark for `(title, url)`: removes if already saved, otherwise adds to Bookmarks Bar.
    /// Returns `Some(true)` when added, `Some(false)` when removed, or `None` if URL is not bookmarkable.
    pub fn toggle_bookmark(&mut self, title: &str, url: &str, folder: &str) -> Option<bool> {
        let clean_url = url.trim();
        if clean_url.is_empty()
            || clean_url.starts_with("banana://")
            || clean_url.starts_with("about:")
            || clean_url.starts_with("javascript:")
        {
            return None;
        }
        let key = normalize_bookmark_key(clean_url);
        if let Some(pos) = self
            .items
            .iter()
            .position(|b| normalize_bookmark_key(&b.url) == key)
        {
            self.items.remove(pos);
            self.save();
            return Some(false);
        }

        let _ = self.add_deduped(title, clean_url, folder);
        self.save();
        Some(true)
    }

    pub fn add_deduped(&mut self, title: &str, url: &str, folder: &str) -> bool {
        if self.items.len() >= MAX_BOOKMARKS {
            return false;
        }
        let clean_url = url.trim();
        if !(clean_url.starts_with("http://")
            || clean_url.starts_with("https://")
            || clean_url.starts_with("file://"))
        {
            return false;
        }
        let key = normalize_bookmark_key(clean_url);
        if self
            .items
            .iter()
            .any(|b| normalize_bookmark_key(&b.url) == key)
        {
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
            folder: folder.trim().chars().take(42).collect(),
            created_at: unix_now_secs(),
        });
        true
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
            // Keep top-level Bookmarks Bar roots directly on the bar (`""`)
            let guid_or_id = node.get("guid").and_then(|v| v.as_str()).unwrap_or("");
            let is_bar_root = fname.eq_ignore_ascii_case("Bookmarks bar")
                || fname.eq_ignore_ascii_case("Bookmark Bar")
                || fname.eq_ignore_ascii_case("Thanh dấu trang")
                || fname.eq_ignore_ascii_case("Favorites bar")
                || guid_or_id == "0bc5d13f-2cba-5d74-951f-3f233fe6c908";
            if is_bar_root {
                current_folder.to_string()
            } else if fname.is_empty() {
                current_folder.to_string()
            } else {
                fname.to_string()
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

/// Parses standard Netscape Bookmark `.html` files exported from Brave, Chrome, Safari, Firefox, or Edge.
pub fn parse_netscape_bookmarks_html(raw_html: &str) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    let mut current_folder = String::new();

    for line in raw_html.lines() {
        let trimmed = line.trim();
        let upper = trimmed.to_ascii_uppercase();

        // Folder header: `<DT><H3 ...>Folder Name</H3>`
        if let Some(h3_start) = upper.find("<H3") {
            if let Some(gt_rel) = trimmed[h3_start..].find('>') {
                let content_start = h3_start + gt_rel + 1;
                if let Some(end_rel) = upper[content_start..].find("</H3>") {
                    let folder_raw = unescape_html_entities(trimmed[content_start..content_start + end_rel].trim());
                    let is_bar = folder_raw.eq_ignore_ascii_case("Bookmarks bar")
                        || folder_raw.eq_ignore_ascii_case("Bookmarks Toolbar")
                        || folder_raw.eq_ignore_ascii_case("Favorites Bar")
                        || folder_raw.eq_ignore_ascii_case("Thanh dấu trang");
                    current_folder = if is_bar { String::new() } else { folder_raw };
                }
            }
        } else if upper.contains("</DL>") {
            current_folder.clear();
        }

        // Link entry: `<DT><A HREF="https://..." ...>Title</A>`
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
                    out.push((title, url, current_folder.clone()));
                }
            }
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

/// Imports Bookmarks, extra Profiles, Brave Shields custom filter rules, Search Engine, and Secure DNS
/// from an explicitly provided Chromium/Brave `User Data` directory (or `.html` file).
pub fn import_from_chromium_dir(
    source_label: &str,
    user_data_dir: &Path,
    banana_data_dir: &Path,
    bookmarks: &mut BookmarkManager,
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

    let mut added = 0usize;
    let mut skipped = 0usize;
    let mut extra_profile_names = Vec::new();

    for (idx, (pdir, pname)) in profiles.iter().enumerate() {
        if idx > 0 && !pname.trim().is_empty() {
            extra_profile_names.push(pname.clone());
        }
        let prefix = if idx == 0 { "" } else { pname.as_str() };
        if let Ok(raw_bm) = fs::read_to_string(pdir.join("Bookmarks")) {
            let entries = parse_chromium_bookmarks_json(&raw_bm, prefix);
            for (title, url, folder) in entries {
                if bookmarks.add_deduped(&title, &url, &folder) {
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
    bookmarks: &mut BookmarkManager,
) -> BrowserImportReport {
    let trimmed = source_id_or_path.trim().trim_matches('"');

    // Case 1: Netscape `.html` file (explicit path or auto-detected in Downloads)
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
            if bookmarks.add_deduped(&title, &url, &folder) {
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
            message_en: format!("✓ Imported {added} bookmarks from HTML file ({skipped} duplicates skipped)"),
            message_vi: format!("✓ Đã nhập {added} dấu trang từ tệp HTML (bỏ qua {skipped} link trùng)"),
            ..Default::default()
        };
    }

    // Case 2: Installed Chromium/Brave browser ID (`brave` | `chrome` | `edge` | `coccoc`)
    if let Some((label, root)) = resolve_browser_user_data_root(trimmed) {
        return import_from_chromium_dir(&label, &root, banana_data_dir, bookmarks);
    }

    // Case 3: Custom directory path containing `Bookmarks` or `Default/Bookmarks`
    let custom_dir = PathBuf::from(trimmed);
    if custom_dir.join("Bookmarks").is_file() {
        if let Ok(raw_bm) = fs::read_to_string(custom_dir.join("Bookmarks")) {
            let entries = parse_chromium_bookmarks_json(&raw_bm, "");
            let mut added = 0usize;
            for (t, u, f) in entries {
                if bookmarks.add_deduped(&t, &u, &f) {
                    added += 1;
                }
            }
            bookmarks.save();
            return BrowserImportReport {
                ok: true,
                source_name: "Custom Profile".to_string(),
                bookmarks_added: added,
                message_en: format!("✓ Imported {added} bookmarks from custom folder."),
                message_vi: format!("✓ Đã nhập {added} dấu trang từ thư mục tùy chọn."),
                ..Default::default()
            };
        }
    } else if custom_dir.is_dir() {
        return import_from_chromium_dir("Custom Browser", &custom_dir, banana_data_dir, bookmarks);
    }

    BrowserImportReport {
        ok: false,
        source_name: trimmed.to_string(),
        message_en: "Could not locate browser profile folder or bookmarks.html file.".to_string(),
        message_vi: "Không tìm thấy thư mục trình duyệt hoặc tệp bookmarks.html tại đường dẫn này.".to_string(),
        ..Default::default()
    }
}

/// Deterministic Stage 14 Self-Test verifying Brave JSON Bookmarks + Folders + Brave Shields Rules + DoH + Search + Netscape HTML Import.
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
                            { "type": "url", "name": "Crates.io", "url": "https://crates.io" }
                        ]
                    }
                ]
            },
            "other": {
                "type": "folder",
                "name": "Other bookmarks",
                "children": [
                    { "type": "url", "name": "Duong Birken", "url": "https://duongbirken.deta.vn" }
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
    let report = import_from_chromium_dir("Brave Browser", &mock_brave, &banana_data, &mut mgr);
    assert!(report.ok);
    assert_eq!(report.bookmarks_added, 4);
    assert_eq!(report.bookmarks_skipped_dup, 1);
    assert_eq!(report.profiles_imported, vec!["TikTok Shop US".to_string()]);
    assert_eq!(report.custom_adblock_rules_added, 2);
    assert_eq!(report.imported_search_engine.as_deref(), Some("brave"));
    assert_eq!(report.imported_secure_dns.as_deref(), Some("cloudflare"));
    assert!(mgr.is_bookmarked("https://crates.io"));

    // 4. Verify Netscape HTML Bookmark Import & Toggle Persistence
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
        &mut mgr,
    );
    assert!(html_rep.ok && html_rep.bookmarks_added == 1);
    assert!(mgr.is_bookmarked("https://news.ycombinator.com"));

    // Toggle off & reload from disk
    assert_eq!(
        mgr.toggle_bookmark("HN", "https://news.ycombinator.com", ""),
        Some(false)
    );
    let reloaded = BookmarkManager::load(&banana_data);
    assert_eq!(reloaded.items.len(), 4);
    assert!(!reloaded.is_bookmarked("https://news.ycombinator.com"));

    let _ = fs::remove_dir_all(&tmp_root);
}
