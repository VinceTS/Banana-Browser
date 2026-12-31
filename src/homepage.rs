use crate::bookmarks::{effective_bookmark_container_id, PopupMenuEntry};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use url::Url;

pub const MAX_SPEED_DIAL_ITEMS: usize = 16;
pub const MAX_PINNED_TABS: usize = 20;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct SpeedDialItem {
    pub id: u64,
    pub title: String,
    pub url: String,
    #[serde(default)]
    pub tag: String,
    #[serde(default)]
    pub host: String,
    #[serde(default)]
    pub svg: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
struct SpeedDialDiskFile {
    #[serde(default)]
    next_id: u64,
    #[serde(default)]
    profiles: HashMap<String, Vec<SpeedDialItem>>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct PinnedTabRecord {
    pub url: String,
    pub title: String,
    pub container_id: String,
    #[serde(default)]
    pub muted: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TabContextMenuAction {
    TogglePin,
    ToggleMute,
    Duplicate,
    Hibernate,
    Reload,
    CloseTab,
    CloseOtherTabs,
    CloseTabsToRight,
}

pub struct HomepageManager {
    data_dir: PathBuf,
    next_id: u64,
    profiles: HashMap<String, Vec<SpeedDialItem>>,
}

pub fn infer_svg_key_for_url(raw_url: &str) -> String {
    let u = raw_url.to_ascii_lowercase();
    if u.contains("youtube.com") || u.contains("youtu.be") {
        "play".to_string()
    } else if u.contains("tiktok.com") || u.contains("soundcloud.com") || u.contains("spotify.com") {
        "music".to_string()
    } else if u.contains("github.com") || u.contains("gitlab.com") || u.contains("crates.io") {
        "code".to_string()
    } else if u.contains("wikipedia.org") || u.contains("medium.com") || u.contains("learn.microsoft.com") {
        "book".to_string()
    } else if u.contains("shop") || u.contains("seller") || u.contains("kiotviet") || u.contains("lazada") || u.contains("tiki") {
        "store".to_string()
    } else if u.contains("zalo") || u.contains("messenger") || u.contains("telegram") || u.contains("discord") {
        "chat".to_string()
    } else if u.contains("google.com") || u.contains("duckduckgo.com") || u.contains("bing.com") || u.contains("search.brave.com") {
        "search".to_string()
    } else if u.contains("vietcombank-verify") {
        "shield".to_string()
    } else {
        "globe".to_string()
    }
}

pub fn extract_clean_host_label(raw_url: &str) -> String {
    if let Ok(parsed) = Url::parse(raw_url) {
        if let Some(host) = parsed.host_str() {
            return host.strip_prefix("www.").unwrap_or(host).to_string();
        }
    }
    raw_url
        .trim()
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_start_matches("www.")
        .split('/')
        .next()
        .unwrap_or("website")
        .chars()
        .take(36)
        .collect()
}

pub fn normalize_shortcut_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().trim_matches('"').trim();
    if trimmed.is_empty() {
        return Err("URL cannot be empty.".to_string());
    }
    let with_scheme = if trimmed.starts_with("http://")
        || trimmed.starts_with("https://")
        || trimmed.starts_with("file://")
    {
        trimmed.to_string()
    } else if !trimmed.contains(' ') && (trimmed.contains('.') || trimmed.starts_with("localhost")) {
        format!("https://{trimmed}")
    } else {
        return Err("Please enter a valid website URL (e.g. shopee.vn or https://youtube.com).".to_string());
    };

    let parsed = Url::parse(&with_scheme)
        .map_err(|_| "Invalid URL format.".to_string())?;
    if !matches!(parsed.scheme(), "http" | "https" | "file") {
        return Err("Only http://, https://, or file:// shortcuts are supported.".to_string());
    }
    Ok(parsed.into())
}

pub fn default_speed_dial_items(lang: &str, is_msix_store: bool) -> Vec<SpeedDialItem> {
    let is_vi = lang == "vi";
    let mut items = if is_vi {
        vec![
            SpeedDialItem {
                id: 1,
                title: "YouTube".into(),
                url: "https://www.youtube.com".into(),
                tag: "4K60 · 0 Ads".into(),
                host: "youtube.com".into(),
                svg: "play".into(),
            },
            SpeedDialItem {
                id: 2,
                title: "TikTok Web".into(),
                url: "https://www.tiktok.com".into(),
                tag: "Tự bắt MP4".into(),
                host: "tiktok.com".into(),
                svg: "music".into(),
            },
            SpeedDialItem {
                id: 3,
                title: "VnExpress".into(),
                url: "https://vnexpress.net".into(),
                tag: "Chặn QC".into(),
                host: "vnexpress.net".into(),
                svg: "globe".into(),
            },
            SpeedDialItem {
                id: 4,
                title: "Zalo Web".into(),
                url: "https://chat.zalo.me".into(),
                tag: "Đa Tài Khoản".into(),
                host: "chat.zalo.me".into(),
                svg: "chat".into(),
            },
            SpeedDialItem {
                id: 5,
                title: "Shopee Seller".into(),
                url: "https://banhang.shopee.vn".into(),
                tag: "Multi-Shop".into(),
                host: "banhang.shopee.vn".into(),
                svg: "store".into(),
            },
            SpeedDialItem {
                id: 6,
                title: "Medium".into(),
                url: "https://medium.com".into(),
                tag: "1-Click DoH".into(),
                host: "medium.com".into(),
                svg: "book".into(),
            },
            SpeedDialItem {
                id: 7,
                title: "Banana GitHub".into(),
                url: "https://github.com/duongbirken2510/Banana-Browser".into(),
                tag: "Mã Nguồn Mở".into(),
                host: "github.com".into(),
                svg: "code".into(),
            },
            SpeedDialItem {
                id: 8,
                title: "Google Search".into(),
                url: "https://www.google.com".into(),
                tag: "Tìm Kiếm".into(),
                host: "google.com".into(),
                svg: "search".into(),
            },
        ]
    } else {
        vec![
            SpeedDialItem {
                id: 1,
                title: "YouTube".into(),
                url: "https://www.youtube.com".into(),
                tag: "4K60 · 0 Ads".into(),
                host: "youtube.com".into(),
                svg: "play".into(),
            },
            SpeedDialItem {
                id: 2,
                title: "TikTok Feed".into(),
                url: "https://www.tiktok.com".into(),
                tag: "1-Click MP4".into(),
                host: "tiktok.com".into(),
                svg: "music".into(),
            },
            SpeedDialItem {
                id: 3,
                title: "Banana GitHub".into(),
                url: "https://github.com/duongbirken2510/Banana-Browser".into(),
                tag: "MIT Repo".into(),
                host: "github.com".into(),
                svg: "code".into(),
            },
            SpeedDialItem {
                id: 4,
                title: "Wikipedia".into(),
                url: "https://en.wikipedia.org/wiki/Rust_(programming_language)".into(),
                tag: "Alt+A EN↔VI".into(),
                host: "en.wikipedia.org".into(),
                svg: "book".into(),
            },
            SpeedDialItem {
                id: 5,
                title: "Hacker News".into(),
                url: "https://news.ycombinator.com".into(),
                tag: "Tech News".into(),
                host: "news.ycombinator.com".into(),
                svg: "globe".into(),
            },
            SpeedDialItem {
                id: 6,
                title: "Medium".into(),
                url: "https://medium.com".into(),
                tag: "DoH Ready".into(),
                host: "medium.com".into(),
                svg: "book".into(),
            },
            SpeedDialItem {
                id: 7,
                title: "Google Search".into(),
                url: "https://www.google.com".into(),
                tag: "Default Search".into(),
                host: "google.com".into(),
                svg: "search".into(),
            },
            SpeedDialItem {
                id: 8,
                title: "Phishing Guard".into(),
                url: "https://vietcombank-verify-login.com/auth".into(),
                tag: "Anti-Scam".into(),
                host: "Offline <0.01ms".into(),
                svg: "shield".into(),
            },
        ]
    };

    if is_msix_store && items.len() > 1 {
        items[1] = if is_vi {
            SpeedDialItem {
                id: 2,
                title: "Microsoft Learn".into(),
                url: "https://learn.microsoft.com".into(),
                tag: "Tài Liệu Kỹ Thuật".into(),
                host: "learn.microsoft.com".into(),
                svg: "book".into(),
            }
        } else {
            SpeedDialItem {
                id: 2,
                title: "Microsoft Learn".into(),
                url: "https://learn.microsoft.com".into(),
                tag: "Docs & Reference".into(),
                host: "learn.microsoft.com".into(),
                svg: "book".into(),
            }
        };
    }

    items
}

impl HomepageManager {
    pub fn load(data_dir: &Path) -> Self {
        let path = data_dir.join("speed_dial.json");
        if let Ok(raw) = fs::read_to_string(&path) {
            if let Ok(mut parsed) = serde_json::from_str::<SpeedDialDiskFile>(&raw) {
                let mut max_id = 100u64;
                for list in parsed.profiles.values_mut() {
                    for item in list.iter_mut() {
                        if item.host.is_empty() {
                            item.host = extract_clean_host_label(&item.url);
                        }
                        if item.svg.is_empty() {
                            item.svg = infer_svg_key_for_url(&item.url);
                        }
                        max_id = max_id.max(item.id);
                    }
                }
                return Self {
                    data_dir: data_dir.to_path_buf(),
                    next_id: parsed.next_id.max(max_id + 1),
                    profiles: parsed.profiles,
                };
            }
        }

        Self {
            data_dir: data_dir.to_path_buf(),
            next_id: 101,
            profiles: HashMap::new(),
        }
    }

    pub fn save(&self) {
        let _ = fs::create_dir_all(&self.data_dir);
        let disk = SpeedDialDiskFile {
            next_id: self.next_id,
            profiles: self.profiles.clone(),
        };
        if let Ok(json) = serde_json::to_string_pretty(&disk) {
            let final_path = self.data_dir.join("speed_dial.json");
            let tmp_path = self.data_dir.join("speed_dial.json.tmp");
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

    pub fn is_customized_for(&self, container_id: &str) -> bool {
        let cid = effective_bookmark_container_id(container_id);
        self.profiles.contains_key(&cid)
    }

    pub fn items_for(
        &self,
        container_id: &str,
        lang: &str,
        is_msix_store: bool,
    ) -> Vec<SpeedDialItem> {
        let cid = effective_bookmark_container_id(container_id);
        if let Some(custom) = self.profiles.get(&cid) {
            return custom.clone();
        }
        default_speed_dial_items(lang, is_msix_store)
    }

    fn ensure_materialized_mut(
        &mut self,
        cid: &str,
        lang: &str,
        is_msix_store: bool,
    ) -> &mut Vec<SpeedDialItem> {
        if !self.profiles.contains_key(cid) {
            let mut seeded = default_speed_dial_items(lang, is_msix_store);
            for item in &mut seeded {
                item.id = self.next_id;
                self.next_id += 1;
            }
            self.profiles.insert(cid.to_string(), seeded);
        }
        self.profiles.get_mut(cid).expect("materialized profile speed dial")
    }

    pub fn upsert_shortcut(
        &mut self,
        container_id: &str,
        edit_id: Option<u64>,
        raw_title: &str,
        raw_url: &str,
        raw_tag: &str,
        lang: &str,
        is_msix_store: bool,
    ) -> Result<SpeedDialItem, String> {
        let clean_url = normalize_shortcut_url(raw_url)?;
        let host = extract_clean_host_label(&clean_url);
        let clean_title: String = {
            let t = raw_title.trim();
            if t.is_empty() {
                host.clone()
            } else {
                t.chars().take(36).collect()
            }
        };
        let clean_tag: String = raw_tag.trim().chars().take(20).collect();
        let svg = infer_svg_key_for_url(&clean_url);
        let cid = effective_bookmark_container_id(container_id);

        // Remember index match when editing an unmaterialized default card (id 1..=8)
        let default_pos_if_unmaterialized = if !self.profiles.contains_key(&cid) {
            edit_id.and_then(|eid| {
                default_speed_dial_items(lang, is_msix_store)
                    .iter()
                    .position(|d| d.id == eid)
            })
        } else {
            None
        };

        let next_alloc_id = self.next_id;
        let list = self.ensure_materialized_mut(&cid, lang, is_msix_store);

        if let Some(pos) = default_pos_if_unmaterialized {
            if pos < list.len() {
                let existing_id = list[pos].id;
                let updated = SpeedDialItem {
                    id: existing_id,
                    title: clean_title,
                    url: clean_url,
                    tag: clean_tag,
                    host,
                    svg,
                };
                list[pos] = updated.clone();
                self.save();
                return Ok(updated);
            }
        }

        if let Some(eid) = edit_id {
            if let Some(existing) = list.iter_mut().find(|x| x.id == eid) {
                existing.title = clean_title;
                existing.url = clean_url;
                existing.tag = clean_tag;
                existing.host = host;
                existing.svg = svg;
                let out = existing.clone();
                self.save();
                return Ok(out);
            }
        }

        if list.len() >= MAX_SPEED_DIAL_ITEMS {
            return Err(if lang == "vi" {
                format!("Tối đa {MAX_SPEED_DIAL_ITEMS} ô lối tắt trên Trang chủ mỗi Hồ sơ.")
            } else {
                format!("Maximum {MAX_SPEED_DIAL_ITEMS} homepage shortcuts per profile.")
            });
        }

        let new_id = self.next_id.max(next_alloc_id);
        self.next_id = new_id + 1;
        let created = SpeedDialItem {
            id: new_id,
            title: clean_title,
            url: clean_url,
            tag: clean_tag,
            host,
            svg,
        };
        self.profiles
            .get_mut(&cid)
            .expect("profile exists")
            .push(created.clone());
        self.save();
        Ok(created)
    }

    pub fn remove_shortcut(
        &mut self,
        container_id: &str,
        id: u64,
        lang: &str,
        is_msix_store: bool,
    ) -> bool {
        let cid = effective_bookmark_container_id(container_id);
        let default_pos = if !self.profiles.contains_key(&cid) {
            default_speed_dial_items(lang, is_msix_store)
                .iter()
                .position(|d| d.id == id)
        } else {
            None
        };

        let list = self.ensure_materialized_mut(&cid, lang, is_msix_store);
        if let Some(pos) = default_pos {
            if pos < list.len() {
                list.remove(pos);
                self.save();
                return true;
            }
        }

        let before = list.len();
        list.retain(|x| x.id != id);
        let changed = list.len() != before;
        if changed {
            self.save();
        }
        changed
    }

    pub fn move_shortcut(
        &mut self,
        container_id: &str,
        id: u64,
        delta: isize,
        lang: &str,
        is_msix_store: bool,
    ) -> bool {
        if delta == 0 {
            return false;
        }
        let cid = effective_bookmark_container_id(container_id);
        let default_pos = if !self.profiles.contains_key(&cid) {
            default_speed_dial_items(lang, is_msix_store)
                .iter()
                .position(|d| d.id == id)
        } else {
            None
        };

        let list = self.ensure_materialized_mut(&cid, lang, is_msix_store);
        let Some(pos) = default_pos.or_else(|| list.iter().position(|x| x.id == id)) else {
            return false;
        };
        let target = pos as isize + delta;
        if target < 0 || target >= list.len() as isize {
            return false;
        }
        list.swap(pos, target as usize);
        self.save();
        true
    }

    pub fn reset_profile(&mut self, container_id: &str) -> bool {
        let cid = effective_bookmark_container_id(container_id);
        if self.profiles.remove(&cid).is_some() {
            self.save();
            true
        } else {
            false
        }
    }

    pub fn delete_by_container(&mut self, container_id: &str) {
        let cid = effective_bookmark_container_id(container_id);
        if cid != "personal" && self.profiles.remove(&cid).is_some() {
            self.save();
        }
    }
}

pub fn load_pinned_tabs(data_dir: &Path) -> Vec<PinnedTabRecord> {
    let path = data_dir.join("pinned_tabs.json");
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(parsed) = serde_json::from_str::<Vec<PinnedTabRecord>>(&raw) {
            return parsed
                .into_iter()
                .filter(|r| {
                    !r.url.trim().is_empty()
                        && r.url != "banana://newtab"
                        && !r.container_id.eq_ignore_ascii_case("private")
                })
                .take(MAX_PINNED_TABS)
                .collect();
        }
    }
    Vec::new()
}

pub fn save_pinned_tabs(data_dir: &Path, records: &[PinnedTabRecord]) {
    let _ = fs::create_dir_all(data_dir);
    let filtered: Vec<PinnedTabRecord> = records
        .iter()
        .filter(|r| {
            !r.url.trim().is_empty()
                && r.url != "banana://newtab"
                && !r.container_id.eq_ignore_ascii_case("private")
        })
        .take(MAX_PINNED_TABS)
        .cloned()
        .collect();
    if let Ok(json) = serde_json::to_string_pretty(&filtered) {
        let final_path = data_dir.join("pinned_tabs.json");
        let tmp_path = data_dir.join("pinned_tabs.json.tmp");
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

pub fn build_tab_context_menu_model(
    tab_pinned: bool,
    tab_muted: bool,
    can_hibernate: bool,
    can_reload: bool,
    has_other_unpinned: bool,
    has_right_unpinned: bool,
    is_en: bool,
) -> (Vec<PopupMenuEntry>, Vec<TabContextMenuAction>) {
    let mut entries = Vec::new();
    let mut actions = Vec::new();

    fn push_act(
        entries: &mut Vec<PopupMenuEntry>,
        actions: &mut Vec<TabContextMenuAction>,
        label: String,
        enabled: bool,
        act: TabContextMenuAction,
    ) {
        actions.push(act);
        let cmd_id = actions.len();
        entries.push(PopupMenuEntry::Action {
            cmd_id,
            label,
            enabled,
        });
    }

    push_act(
        &mut entries,
        &mut actions,
        if tab_pinned {
            if is_en {
                "📌 Unpin Tab".into()
            } else {
                "📌 Bỏ ghim tab".into()
            }
        } else if is_en {
            "📌 Pin Tab".into()
        } else {
            "📌 Ghim tab cố định".into()
        },
        true,
        TabContextMenuAction::TogglePin,
    );

    push_act(
        &mut entries,
        &mut actions,
        if tab_muted {
            if is_en {
                "🔊 Unmute Tab\tCtrl+M".into()
            } else {
                "🔊 Bật âm thanh tab\tCtrl+M".into()
            }
        } else if is_en {
            "🔇 Mute Tab\tCtrl+M".into()
        } else {
            "🔇 Tắt tiếng tab này\tCtrl+M".into()
        },
        true,
        TabContextMenuAction::ToggleMute,
    );

    push_act(
        &mut entries,
        &mut actions,
        if is_en {
            "⧉ Duplicate Tab".into()
        } else {
            "⧉ Nhân đôi tab".into()
        },
        true,
        TabContextMenuAction::Duplicate,
    );

    push_act(
        &mut entries,
        &mut actions,
        if is_en {
            "💤 Sleep Tab (0 MB RAM)".into()
        } else {
            "💤 Ngủ đông tab (0 MB RAM)".into()
        },
        can_hibernate,
        TabContextMenuAction::Hibernate,
    );

    entries.push(PopupMenuEntry::Separator);

    push_act(
        &mut entries,
        &mut actions,
        if is_en {
            "↻ Reload Tab".into()
        } else {
            "↻ Tải lại trang".into()
        },
        can_reload,
        TabContextMenuAction::Reload,
    );

    push_act(
        &mut entries,
        &mut actions,
        if tab_pinned {
            if is_en {
                "✕ Close Pinned Tab".into()
            } else {
                "✕ Đóng tab đang ghim".into()
            }
        } else if is_en {
            "✕ Close Tab\tCtrl+W".into()
        } else {
            "✕ Đóng tab\tCtrl+W".into()
        },
        true,
        TabContextMenuAction::CloseTab,
    );

    push_act(
        &mut entries,
        &mut actions,
        if is_en {
            "Close Other Tabs".into()
        } else {
            "Đóng các tab khác".into()
        },
        has_other_unpinned,
        TabContextMenuAction::CloseOtherTabs,
    );

    push_act(
        &mut entries,
        &mut actions,
        if is_en {
            "Close Tabs to the Right".into()
        } else {
            "Đóng các tab bên phải".into()
        },
        has_right_unpinned,
        TabContextMenuAction::CloseTabsToRight,
    );

    (entries, actions)
}

/// Deterministic Stage 18 Self-Test verifying Per-Profile Speed Dial CRUD, Reordering, Reset,
/// MSIX Store Compliance, Pinned Tabs Persistence, and Native Tab Context Menu Model.
pub fn run_homepage_and_pinned_tabs_self_test() {
    let tmp_dir = env::temp_dir().join("BananaBrowser_HomepagePinned_SelfTest");
    let _ = fs::remove_dir_all(&tmp_dir);
    let _ = fs::create_dir_all(&tmp_dir);

    // 1. Default Speed Dial & MSIX Store Guard
    let msix_en = default_speed_dial_items("en", true);
    assert_eq!(msix_en.len(), 8);
    assert_eq!(msix_en[1].title, "Microsoft Learn");
    let std_en = default_speed_dial_items("en", false);
    assert_eq!(std_en[1].title, "TikTok Feed");

    // 2. Per-Profile Speed Dial Isolation (`banle` vs `personal`)
    let mut mgr = HomepageManager::load(&tmp_dir);
    assert!(!mgr.is_customized_for("banle"));
    assert!(!mgr.is_customized_for("personal"));

    // Remove Hacker News (default id 5 in EN) only in `banle`
    assert!(mgr.remove_shortcut("banle", 5, "en", false));
    assert!(mgr.is_customized_for("banle"));
    assert!(!mgr.is_customized_for("personal"));
    assert_eq!(mgr.items_for("banle", "en", false).len(), 7);
    assert_eq!(mgr.items_for("personal", "en", false).len(), 8);

    // Add a custom shortcut into `banle` without scheme -> auto-normalized to https://
    let added = mgr
        .upsert_shortcut(
            "banle",
            None,
            "Shopee Seller VN",
            "banhang.shopee.vn",
            "Order Hub",
            "en",
            false,
        )
        .expect("add shortcut");
    assert_eq!(added.url, "https://banhang.shopee.vn/");
    assert_eq!(added.host, "banhang.shopee.vn");
    assert_eq!(added.svg, "store");

    // Edit the newly added shortcut & move it left
    let edited = mgr
        .upsert_shortcut(
            "banle",
            Some(added.id),
            "Shopee Banle",
            "https://banhang.shopee.vn/portal",
            "VIP Shop",
            "en",
            false,
        )
        .expect("edit shortcut");
    assert_eq!(edited.title, "Shopee Banle");
    assert!(mgr.move_shortcut("banle", added.id, -1, "en", false));

    // Reload from disk & verify persistence + profile isolation
    let mut reloaded = HomepageManager::load(&tmp_dir);
    let banle_items = reloaded.items_for("banle", "en", false);
    assert_eq!(banle_items.len(), 8);
    assert_eq!(banle_items[6].title, "Shopee Banle");
    assert_eq!(reloaded.items_for("personal", "en", false).len(), 8);

    // Reset `banle` back to clean defaults
    assert!(reloaded.reset_profile("banle"));
    assert!(!reloaded.is_customized_for("banle"));

    // 3. Pinned Tabs Persistence (excluding incognito `private` & `banana://newtab`)
    let records = vec![
        PinnedTabRecord {
            url: "https://banhang.shopee.vn/".into(),
            title: "Shopee Seller".into(),
            container_id: "banle".into(),
            muted: true,
        },
        PinnedTabRecord {
            url: "https://secret.example".into(),
            title: "Incognito".into(),
            container_id: "private".into(),
            muted: false,
        },
        PinnedTabRecord {
            url: "banana://newtab".into(),
            title: "New Tab".into(),
            container_id: "personal".into(),
            muted: false,
        },
    ];
    save_pinned_tabs(&tmp_dir, &records);
    let loaded_pins = load_pinned_tabs(&tmp_dir);
    assert_eq!(loaded_pins.len(), 1);
    assert_eq!(loaded_pins[0].container_id, "banle");
    assert!(loaded_pins[0].muted);

    // 4. Native Dark Tab Context Menu Model
    let (menu_entries, menu_actions) =
        build_tab_context_menu_model(true, true, false, true, true, false, false);
    assert_eq!(menu_actions[0], TabContextMenuAction::TogglePin);
    assert_eq!(menu_actions[1], TabContextMenuAction::ToggleMute);
    assert!(menu_entries.len() >= 8);

    let _ = fs::remove_dir_all(&tmp_dir);
}
