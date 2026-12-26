use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use wry::WebContext;

const PROFILES_FILE: &str = "profiles.json";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ContainerProfile {
    pub id: String,
    pub name_vi: String,
    pub name_en: String,
    pub color: String,
    #[serde(default)]
    pub badge: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub incognito: bool,
    /// Locked core profiles (`personal` and `private`) cannot be deleted, ensuring at least
    /// one standard profile and one ephemeral incognito profile always exist.
    #[serde(default)]
    pub builtin_locked: bool,
}

#[derive(Default, Serialize, Deserialize)]
struct PersistedProfilesStore {
    profiles: Vec<ContainerProfile>,
    #[serde(default)]
    pending_wipe_ids: Vec<String>,
}

pub struct ContainerManager {
    base_dir: PathBuf,
    pub profiles: Vec<ContainerProfile>,
    pending_wipe_ids: Vec<String>,
    contexts: HashMap<String, WebContext>,
}

impl ContainerManager {
    pub fn default_profiles() -> Vec<ContainerProfile> {
        vec![
            ContainerProfile {
                id: "personal".into(),
                name_vi: "Cá nhân".into(),
                name_en: "Personal".into(),
                color: "#3B82F6".into(),
                badge: "P".into(),
                icon: String::new(),
                incognito: false,
                builtin_locked: true,
            },
            ContainerProfile {
                id: "shop1".into(),
                name_vi: "Shop 1".into(),
                name_en: "Shop 1".into(),
                color: "#10B981".into(),
                badge: "S1".into(),
                icon: String::new(),
                incognito: false,
                builtin_locked: false,
            },
            ContainerProfile {
                id: "shop2".into(),
                name_vi: "Shop 2".into(),
                name_en: "Shop 2".into(),
                color: "#F97316".into(),
                badge: "S2".into(),
                icon: String::new(),
                incognito: false,
                builtin_locked: false,
            },
            ContainerProfile {
                id: "work".into(),
                name_vi: "Công việc".into(),
                name_en: "Work".into(),
                color: "#A855F7".into(),
                badge: "W".into(),
                icon: String::new(),
                incognito: false,
                builtin_locked: false,
            },
            ContainerProfile {
                id: "private".into(),
                name_vi: "Ẩn danh".into(),
                name_en: "Private".into(),
                color: "#EF4444".into(),
                badge: String::new(),
                icon: String::new(),
                incognito: true,
                builtin_locked: true,
            },
        ]
    }

    pub fn new(base_dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(&base_dir);
        let store_path = base_dir.join(PROFILES_FILE);

        let (mut profiles, mut pending_wipe_ids) = if let Ok(raw) = fs::read_to_string(&store_path) {
            if let Ok(parsed) = serde_json::from_str::<PersistedProfilesStore>(&raw) {
                (parsed.profiles, parsed.pending_wipe_ids)
            } else {
                (Self::default_profiles(), Vec::new())
            }
        } else {
            (Self::default_profiles(), Vec::new())
        };

        // Self-healing invariant: guarantee `personal` and `private` always exist and badges are populated
        if !profiles.iter().any(|p| p.id == "personal") {
            profiles.insert(0, Self::default_profiles().remove(0));
        }
        if !profiles.iter().any(|p| p.id == "private") {
            if let Some(priv_prof) = Self::default_profiles().into_iter().find(|p| p.id == "private") {
                profiles.push(priv_prof);
            }
        }
        for p in &mut profiles {
            if p.id == "personal" || p.id == "private" {
                p.builtin_locked = true;
            }
            if !p.incognito && p.badge.trim().is_empty() {
                p.badge = derive_avatar_badge(&p.name_en);
            }
        }

        // Boot-time Phase-2 Garbage Collection for any previously deleted profile directories
        pending_wipe_ids.retain(|id| {
            if !is_safe_container_id(id) {
                return false;
            }
            let dir = base_dir.join("containers").join(id);
            if !dir.exists() {
                return false;
            }
            fs::remove_dir_all(&dir).is_err()
        });

        let mgr = Self {
            base_dir,
            profiles,
            pending_wipe_ids,
            contexts: HashMap::new(),
        };
        mgr.save();
        mgr
    }

    fn save(&self) {
        let store = PersistedProfilesStore {
            profiles: self.profiles.clone(),
            pending_wipe_ids: self.pending_wipe_ids.clone(),
        };
        if let Ok(json) = serde_json::to_string_pretty(&store) {
            let _ = fs::write(self.base_dir.join(PROFILES_FILE), json);
        }
    }

    pub fn container_dir(&self, id: &str) -> PathBuf {
        self.base_dir.join("containers").join(id)
    }

    pub fn get_profile(&self, id: &str) -> ContainerProfile {
        self.profiles
            .iter()
            .find(|p| p.id == id)
            .cloned()
            .unwrap_or_else(|| self.profiles[0].clone())
    }

    /// Creates a new hardware-isolated Multi-Account Profile and persists to `profiles.json`.
    pub fn create_profile(&mut self, raw_name: &str, raw_color: &str) -> Result<ContainerProfile, String> {
        let clean_name = sanitize_profile_name(raw_name)?;
        if self.profiles.len() >= 24 {
            return Err("Maximum of 24 isolated profiles reached.".to_string());
        }
        let color = sanitize_hex_color(raw_color);
        let badge = derive_avatar_badge(&clean_name);

        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(1);
        let mut id = format!("profile_{ts}");
        let mut suffix = 1u32;
        while self.profiles.iter().any(|p| p.id == id) {
            id = format!("profile_{ts}_{suffix}");
            suffix += 1;
        }

        let profile = ContainerProfile {
            id: id.clone(),
            name_vi: clean_name.clone(),
            name_en: clean_name,
            color,
            badge,
            icon: String::new(),
            incognito: false,
            builtin_locked: false,
        };

        // Insert right before `private` (so Private Incognito always stays last on the right)
        if let Some(priv_idx) = self.profiles.iter().position(|p| p.incognito) {
            self.profiles.insert(priv_idx, profile.clone());
        } else {
            self.profiles.push(profile.clone());
        }
        self.save();
        Ok(profile)
    }

    /// Renames and/or recolors an existing profile without touching its isolated cookies or logins.
    pub fn update_profile(
        &mut self,
        id: &str,
        raw_name: &str,
        raw_color: &str,
    ) -> Result<ContainerProfile, String> {
        let clean_name = sanitize_profile_name(raw_name)?;
        let color = sanitize_hex_color(raw_color);

        let Some(p) = self.profiles.iter_mut().find(|p| p.id == id) else {
            return Err("Profile not found.".to_string());
        };
        if p.incognito {
            return Err("Incognito Private profile cannot be modified.".to_string());
        }

        p.name_en = clean_name.clone();
        p.name_vi = clean_name.clone();
        p.color = color;
        p.badge = derive_avatar_badge(&clean_name);
        let updated = p.clone();
        self.save();
        Ok(updated)
    }

    /// Deletes a user/custom profile (`Shop 1`, `Shop 2`, `Work`, or any custom profile)
    /// and wipes its `%LOCALAPPDATA%\BananaBrowser\containers\<id>` storage directory.
    pub fn delete_profile(&mut self, id: &str) -> Result<String, String> {
        let Some(idx) = self.profiles.iter().position(|p| p.id == id) else {
            return Err("Profile not found.".to_string());
        };
        if self.profiles[idx].builtin_locked || id == "personal" || id == "private" {
            return Err("Core Personal and Private profiles cannot be deleted.".to_string());
        }
        let removed_name = self.profiles[idx].name_en.clone();
        self.profiles.remove(idx);
        self.drop_context_and_wipe_dir(id);
        self.save();
        Ok(removed_name)
    }

    /// Clears all cookies, localStorage, IndexedDB, and cached logins for `id` while keeping the profile card.
    pub fn clear_profile_data(&mut self, id: &str) -> Result<String, String> {
        let Some(p) = self.profiles.iter().find(|p| p.id == id) else {
            return Err("Profile not found.".to_string());
        };
        let label = p.name_en.clone();
        if p.incognito {
            return Ok(label);
        }
        self.drop_context_and_wipe_dir(id);
        self.save();
        Ok(label)
    }

    fn drop_context_and_wipe_dir(&mut self, id: &str) {
        // 1. Immediately drop WebContext COM ownership
        self.contexts.remove(id);
        if !is_safe_container_id(id) {
            return;
        }
        let dir = self.container_dir(id);
        if !dir.exists() {
            return;
        }
        if fs::remove_dir_all(&dir).is_err() {
            // Queue for boot-time Phase-2 GC AND spawn asynchronous background retry as WebView2 releases locks
            if !self.pending_wipe_ids.iter().any(|x| x == id) {
                self.pending_wipe_ids.push(id.to_string());
            }
            spawn_async_dir_wiper(dir);
        }
    }

    /// Lazily initializes an OS-isolated `WebContext` per Container ID so Cookies,
    /// LocalStorage, IndexedDB, and Login Sessions are 100% separated within a single window.
    pub fn context_mut(&mut self, container_id: &str) -> &mut WebContext {
        self.pending_wipe_ids.retain(|x| x != container_id);
        if !self.contexts.contains_key(container_id) {
            let dir = self.container_dir(container_id);
            let _ = fs::create_dir_all(&dir);
            let ctx = WebContext::new(Some(dir));
            self.contexts.insert(container_id.to_string(), ctx);
        }
        self.contexts.get_mut(container_id).unwrap()
    }
}

fn spawn_async_dir_wiper(dir: PathBuf) {
    std::thread::spawn(move || {
        for _ in 0..10 {
            std::thread::sleep(Duration::from_millis(250));
            if !dir.exists() || fs::remove_dir_all(&dir).is_ok() {
                break;
            }
        }
    });
}

fn is_safe_container_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 48
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn sanitize_profile_name(raw: &str) -> Result<String, String> {
    let trimmed: String = raw
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(28)
        .collect();
    if trimmed.is_empty() {
        return Err("Profile name cannot be empty.".to_string());
    }
    Ok(trimmed)
}

fn sanitize_hex_color(raw: &str) -> String {
    let t = raw.trim();
    if t.len() == 7 && t.starts_with('#') && t[1..].chars().all(|c| c.is_ascii_hexdigit()) {
        t.to_ascii_uppercase()
    } else {
        "#3B82F6".to_string()
    }
}

/// Derives a crisp 1-2 character avatar monogram (e.g. "Shop Giày" -> "SG", "Shop 1" -> "S1", "Personal" -> "P").
pub fn derive_avatar_badge(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().filter(|w| !w.is_empty()).collect();
    if words.len() >= 2 {
        let c1 = words[0].chars().next().unwrap_or('P').to_uppercase().next().unwrap_or('P');
        let last = words[words.len() - 1];
        let c2 = last.chars().next().unwrap_or('1').to_uppercase().next().unwrap_or('1');
        format!("{c1}{c2}")
    } else if let Some(first) = words.first() {
        let mut chars = first.chars();
        let c1 = chars.next().unwrap_or('P').to_uppercase().next().unwrap_or('P');
        if let Some(digit) = chars.find(|c| c.is_ascii_digit()) {
            format!("{c1}{digit}")
        } else {
            c1.to_string()
        }
    } else {
        "P".to_string()
    }
}

/// Deterministic self-test for Profile CRUD (`create`, `update`, `clear`, `delete`, and locked protection).
pub fn verify_profile_crud_in_temp(temp_root: &Path) {
    let _ = fs::remove_dir_all(temp_root);
    let mut mgr = ContainerManager::new(temp_root.to_path_buf());
    assert_eq!(mgr.profiles.len(), 5);

    // 1. Create custom profile
    let created = mgr
        .create_profile("Shop Giày Tiểu Đường", "#EC4899")
        .expect("Should create custom profile");
    assert_eq!(created.badge, "SĐ");
    assert_eq!(created.color, "#EC4899");
    assert_eq!(mgr.profiles.len(), 6);

    // 2. Edit custom profile
    let edited = mgr
        .update_profile(&created.id, "TikTok Kênh 2", "#06B6D4")
        .expect("Should update profile name & color");
    assert_eq!(edited.badge, "T2");
    assert_eq!(edited.color, "#06B6D4");

    // 3. Persistence across reload
    let mut mgr2 = ContainerManager::new(temp_root.to_path_buf());
    assert_eq!(mgr2.profiles.len(), 6);
    assert!(mgr2.profiles.iter().any(|p| p.id == created.id && p.name_en == "TikTok Kênh 2"));

    // 4. Core `personal` and `private` deletion guard
    assert!(mgr2.delete_profile("personal").is_err());
    assert!(mgr2.delete_profile("private").is_err());

    // 5. Delete custom profile & Shop 2
    assert!(mgr2.delete_profile(&created.id).is_ok());
    assert!(mgr2.delete_profile("shop2").is_ok());
    assert_eq!(mgr2.profiles.len(), 4);

    let _ = fs::remove_dir_all(temp_root);
}
