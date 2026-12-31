use crate::proxy::parse_proxy_spec;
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
    /// Monotonic data-store generation counter used on macOS (`WKWebsiteDataStore`) to rotate
    /// into a pristine 128-bit UUID cookie store instantaneously when clearing profile data.
    #[serde(default)]
    pub store_nonce: u64,
    /// Optional per-profile HTTP or SOCKS5 proxy (`host:port:user:pass`, `http://...`, `socks5://...`).
    #[serde(default)]
    pub proxy_url: String,
    /// Masked UI display badge (e.g. `"SOCKS5 · 103.14.22.9:1080 (Auth)"`), never exposing passwords.
    #[serde(default)]
    pub proxy_badge: String,
    /// Profile-Scoped AI Firewall: when `false` (default on `Personal` & `Private`), AI MCP tools
    /// cannot see, read, click, or open tabs in this profile.
    #[serde(default)]
    pub ai_allowed: bool,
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
                store_nonce: 0,
                proxy_url: String::new(),
                proxy_badge: String::new(),
                ai_allowed: false,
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
                store_nonce: 0,
                proxy_url: String::new(),
                proxy_badge: String::new(),
                ai_allowed: false,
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
                store_nonce: 0,
                proxy_url: String::new(),
                proxy_badge: String::new(),
                ai_allowed: false,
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
                store_nonce: 0,
                proxy_url: String::new(),
                proxy_badge: String::new(),
                ai_allowed: true,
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
                store_nonce: 0,
                proxy_url: String::new(),
                proxy_badge: String::new(),
                ai_allowed: false,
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

        // Filter out any tampered/path-traversal profile IDs loaded from profiles.json (SEC-10)
        profiles.retain(|p| is_safe_container_id(&p.id));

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
            if p.incognito || p.id == "private" {
                // Ephemeral Private/Incognito profile is hard-locked against AI MCP access.
                p.ai_allowed = false;
            }
            if !p.incognito && p.badge.trim().is_empty() {
                p.badge = derive_avatar_badge(&p.name_en);
            }
            p.proxy_url = unprotect_proxy_secret(&p.proxy_url);
            p.proxy_badge = match parse_proxy_spec(&p.proxy_url) {
                Ok(Some(spec)) => spec.display_badge(),
                _ => {
                    p.proxy_url.clear();
                    String::new()
                }
            };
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

    /// Returns a UI-safe clone of all profiles with raw `proxy_url` credentials stripped
    /// so plaintext proxy passwords are NEVER sent to `shell_webview` JS memory.
    pub fn redacted_profiles_for_ui(&self) -> Vec<ContainerProfile> {
        self.profiles
            .iter()
            .map(|p| {
                let mut clean = p.clone();
                clean.proxy_url.clear();
                clean
            })
            .collect()
    }

    fn save(&self) {
        let mut protected_profiles = Vec::with_capacity(self.profiles.len());
        for p in &self.profiles {
            let mut copy = p.clone();
            if !copy.proxy_url.is_empty() {
                match protect_proxy_secret(&copy.proxy_url) {
                    Ok(sealed) => copy.proxy_url = sealed,
                    Err(_) => {
                        // Fail-closed: NEVER persist plaintext proxy credentials on Windows if DPAPI fails.
                        return;
                    }
                }
            }
            protected_profiles.push(copy);
        }
        let store = PersistedProfilesStore {
            profiles: protected_profiles,
            pending_wipe_ids: self.pending_wipe_ids.clone(),
        };
        let path = self.base_dir.join(PROFILES_FILE);
        let tmp_path = self.base_dir.join(format!("{PROFILES_FILE}.tmp"));
        if let Ok(json) = serde_json::to_string_pretty(&store) {
            let _ = fs::create_dir_all(&self.base_dir);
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

    pub fn container_dir(&self, id: &str) -> PathBuf {
        let safe_id = if is_safe_container_id(id) { id } else { "personal" };
        self.base_dir.join("containers").join(safe_id)
    }

    pub fn get_profile(&self, id: &str) -> ContainerProfile {
        self.profiles
            .iter()
            .find(|p| p.id == id)
            .or_else(|| self.profiles.iter().find(|p| p.id == "personal"))
            .cloned()
            .unwrap_or_else(|| self.profiles[0].clone())
    }

    /// Creates a new hardware-isolated Multi-Account Profile (with optional HTTP/SOCKS5 proxy) and persists to `profiles.json`.
    pub fn create_profile(
        &mut self,
        raw_name: &str,
        raw_color: &str,
        raw_proxy: &str,
    ) -> Result<ContainerProfile, String> {
        let clean_name = sanitize_profile_name(raw_name)?;
        if self.profiles.len() >= 24 {
            return Err("Maximum of 24 isolated profiles reached.".to_string());
        }
        let parsed_proxy = parse_proxy_spec(raw_proxy)?;
        let (proxy_url, proxy_badge) = match parsed_proxy {
            Some(spec) => (raw_proxy.trim().to_string(), spec.display_badge()),
            None => (String::new(), String::new()),
        };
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
            store_nonce: 0,
            proxy_url,
            proxy_badge,
            ai_allowed: false,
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

    /// Renames, recolors, and/or updates the dedicated HTTP/SOCKS5 proxy of an existing profile
    /// without touching its isolated cookies or logins.
    pub fn update_profile(
        &mut self,
        id: &str,
        raw_name: &str,
        raw_color: &str,
        raw_proxy: &str,
    ) -> Result<ContainerProfile, String> {
        let clean_name = sanitize_profile_name(raw_name)?;
        let parsed_proxy = parse_proxy_spec(raw_proxy)?;
        let (proxy_url, proxy_badge) = match parsed_proxy {
            Some(spec) => (raw_proxy.trim().to_string(), spec.display_badge()),
            None => (String::new(), String::new()),
        };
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
        p.proxy_url = proxy_url;
        p.proxy_badge = proxy_badge;
        let updated = p.clone();
        self.save();
        Ok(updated)
    }

    /// Toggles or explicitly sets the Profile-Scoped AI Firewall permission (`ai_allowed`) for `id`.
    /// Private/Incognito profiles are permanently hard-locked (`ai_allowed = false`).
    pub fn set_profile_ai_allowed(&mut self, id: &str, allowed: Option<bool>) -> Result<ContainerProfile, String> {
        let Some(p) = self.profiles.iter_mut().find(|p| p.id == id) else {
            return Err("Profile not found.".to_string());
        };
        if p.incognito || p.id == "private" {
            p.ai_allowed = false;
            return Err("Private Incognito profile is permanently locked against AI access.".to_string());
        }
        p.ai_allowed = allowed.unwrap_or(!p.ai_allowed);
        let updated = p.clone();
        self.save();
        Ok(updated)
    }

    /// Reorders non-incognito profiles according to `ordered_ids` while guaranteeing zero data loss
    /// (any omitted non-incognito profiles retain their relative order, and `Private` stays pinned last).
    pub fn reorder_profiles(&mut self, ordered_ids: &[String]) -> bool {
        let prev_ids: Vec<String> = self.profiles.iter().map(|p| p.id.clone()).collect();
        let mut next_list: Vec<ContainerProfile> = Vec::with_capacity(self.profiles.len());
        let mut placed = std::collections::HashSet::with_capacity(self.profiles.len());

        for req_id in ordered_ids {
            if placed.contains(req_id) {
                continue;
            }
            if let Some(p) = self
                .profiles
                .iter()
                .find(|p| !p.incognito && p.id == *req_id)
            {
                placed.insert(p.id.clone());
                next_list.push(p.clone());
            }
        }

        // Preserve any non-incognito profiles not present in `ordered_ids`
        for p in &self.profiles {
            if !p.incognito && !placed.contains(&p.id) {
                placed.insert(p.id.clone());
                next_list.push(p.clone());
            }
        }

        // Always keep ephemeral Incognito (`private`) profile anchored at the very bottom
        for p in &self.profiles {
            if p.incognito {
                next_list.push(p.clone());
            }
        }

        let new_ids: Vec<String> = next_list.iter().map(|p| p.id.clone()).collect();
        if new_ids == prev_ids {
            return false;
        }
        self.profiles = next_list;
        self.save();
        true
    }

    /// Moves a non-incognito profile up/down by `delta` steps (or directly to `#1` top when `to_top == true`),
    /// keeping `Private` anchored at the bottom and persisting to `profiles.json`.
    pub fn move_profile_step(&mut self, id: &str, delta: isize, to_top: bool) -> bool {
        let Some(idx) = self.profiles.iter().position(|p| p.id == id) else {
            return false;
        };
        if self.profiles[idx].incognito {
            return false;
        }
        let non_incog_len = self.profiles.iter().filter(|p| !p.incognito).count();
        if non_incog_len <= 1 {
            return false;
        }
        let target_idx = if to_top {
            0
        } else {
            (idx as isize + delta).clamp(0, (non_incog_len - 1) as isize) as usize
        };
        if target_idx == idx {
            return false;
        }
        let entry = self.profiles.remove(idx);
        self.profiles.insert(target_idx, entry);
        self.save();
        true
    }

    /// Releases the in-memory `WebContext` handle for `id` WITHOUT wiping its cookie storage directory,
    /// allowing Windows WebView2 to re-open the profile with updated `--proxy-server` environment flags.
    pub fn drop_live_context_keep_cookies(&mut self, id: &str) {
        self.contexts.remove(id);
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
        let Some(idx) = self.profiles.iter().position(|p| p.id == id) else {
            return Err("Profile not found.".to_string());
        };
        let label = self.profiles[idx].name_en.clone();
        if self.profiles[idx].incognito {
            return Ok(label);
        }
        self.profiles[idx].store_nonce = self.profiles[idx].store_nonce.wrapping_add(1);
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
        let safe_id = if is_safe_container_id(container_id) {
            container_id
        } else {
            "personal"
        };
        self.pending_wipe_ids.retain(|x| x != safe_id);
        if !self.contexts.contains_key(safe_id) {
            let dir = self.container_dir(safe_id);
            let _ = fs::create_dir_all(&dir);
            let ctx = WebContext::new(Some(dir));
            self.contexts.insert(safe_id.to_string(), ctx);
        }
        self.contexts.get_mut(safe_id).unwrap()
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

const DPAPI_PREFIX: &str = "dpapi_v1:";

fn zeroize_bytes(buf: &mut [u8]) {
    for b in buf.iter_mut() {
        unsafe {
            std::ptr::write_volatile(b, 0);
        }
    }
    std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
}

#[cfg(target_os = "windows")]
fn bytes_to_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

fn hex_to_bytes(hex: &str) -> Option<Vec<u8>> {
    if hex.len() % 2 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(hex.len() / 2);
    let raw = hex.as_bytes();
    for pair in raw.chunks_exact(2) {
        let hi = (pair[0] as char).to_digit(16)? as u8;
        let lo = (pair[1] as char).to_digit(16)? as u8;
        out.push((hi << 4) | lo);
    }
    Some(out)
}

/// Encrypts profile proxy credentials with Windows DPAPI (`CryptProtectData`, current-user scope)
/// so `profiles.json` on disk never stores plaintext proxy passwords.
/// On Windows this function is strictly fail-closed: it returns `Err` instead of falling back to plaintext.
fn protect_proxy_secret(raw_proxy: &str) -> Result<String, String> {
    if raw_proxy.is_empty() || raw_proxy.starts_with(DPAPI_PREFIX) {
        return Ok(raw_proxy.to_string());
    }
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::Foundation::LocalFree;
        use windows::Win32::Security::Cryptography::{
            CryptProtectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
        };
        let mut in_bytes = raw_proxy.as_bytes().to_vec();
        let in_blob = CRYPT_INTEGER_BLOB {
            cbData: in_bytes.len() as u32,
            pbData: in_bytes.as_mut_ptr(),
        };
        let mut out_blob = CRYPT_INTEGER_BLOB::default();
        let result = unsafe {
            if CryptProtectData(
                &in_blob,
                None,
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out_blob,
            )
            .is_ok()
                && !out_blob.pbData.is_null()
                && out_blob.cbData > 0
            {
                let enc = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
                let encoded = format!("{DPAPI_PREFIX}{}", bytes_to_hex(enc));
                let _ = LocalFree(windows::Win32::Foundation::HLOCAL(
                    out_blob.pbData as *mut core::ffi::c_void,
                ));
                Ok(encoded)
            } else {
                Err("Windows DPAPI CryptProtectData failed; refusing to store plaintext proxy credentials.".to_string())
            }
        };
        zeroize_bytes(&mut in_bytes);
        result
    }
    #[cfg(not(target_os = "windows"))]
    {
        Ok(raw_proxy.to_string())
    }
}

/// Decrypts Windows DPAPI-protected proxy strings loaded from `profiles.json`
/// (transparently upgrading legacy plaintext entries on next save).
fn unprotect_proxy_secret(stored: &str) -> String {
    let Some(hex_body) = stored.strip_prefix(DPAPI_PREFIX) else {
        return stored.to_string();
    };
    let Some(mut cipher) = hex_to_bytes(hex_body) else {
        return String::new();
    };
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::Foundation::LocalFree;
        use windows::Win32::Security::Cryptography::{
            CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
        };
        let in_blob = CRYPT_INTEGER_BLOB {
            cbData: cipher.len() as u32,
            pbData: cipher.as_mut_ptr(),
        };
        let mut out_blob = CRYPT_INTEGER_BLOB::default();
        let decoded = unsafe {
            if CryptUnprotectData(
                &in_blob,
                None,
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out_blob,
            )
            .is_ok()
                && !out_blob.pbData.is_null()
                && out_blob.cbData > 0
            {
                let plain_mut =
                    std::slice::from_raw_parts_mut(out_blob.pbData, out_blob.cbData as usize);
                let s = String::from_utf8_lossy(plain_mut).into_owned();
                zeroize_bytes(plain_mut);
                let _ = LocalFree(windows::Win32::Foundation::HLOCAL(
                    out_blob.pbData as *mut core::ffi::c_void,
                ));
                s
            } else {
                String::new()
            }
        };
        zeroize_bytes(&mut cipher);
        return decoded;
    }
    #[cfg(not(target_os = "windows"))]
    {
        zeroize_bytes(&mut cipher);
        String::new()
    }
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

    // 1. Create custom profile with authenticated proxy
    let created = mgr
        .create_profile("Shop Giày Tiểu Đường", "#EC4899", "103.14.22.9:8080:shop1:secret")
        .expect("Should create custom profile with proxy");
    assert_eq!(created.badge, "SĐ");
    assert_eq!(created.color, "#EC4899");
    assert!(created.proxy_badge.contains("103.14.22.9:8080"));
    assert!(!created.proxy_badge.contains("secret"));
    assert_eq!(mgr.profiles.len(), 6);

    // Reject malformed proxy string
    assert!(mgr.create_profile("Bad Proxy", "#3B82F6", "not_a_valid_proxy").is_err());

    // 2. Edit custom profile & switch to SOCKS5 proxy
    let edited = mgr
        .update_profile(&created.id, "TikTok Kênh 2", "#06B6D4", "socks5://u:p@45.77.1.2:1080")
        .expect("Should update profile name, color & proxy");
    assert_eq!(edited.badge, "T2");
    assert_eq!(edited.color, "#06B6D4");
    assert!(edited.proxy_badge.starts_with("SOCKS5"));

    // 3. Persistence across reload
    let mut mgr2 = ContainerManager::new(temp_root.to_path_buf());
    assert_eq!(mgr2.profiles.len(), 6);
    assert!(mgr2.profiles.iter().any(|p| p.id == created.id && p.name_en == "TikTok Kênh 2"));

    // 4. Core `personal` and `private` deletion guard
    assert!(mgr2.delete_profile("personal").is_err());
    assert!(mgr2.delete_profile("private").is_err());

    // 5. Verify profile data clearing increments store_nonce cleanly
    let nonce_before = mgr2.get_profile("shop1").store_nonce;
    assert!(mgr2.clear_profile_data("shop1").is_ok());
    let nonce_after = mgr2.get_profile("shop1").store_nonce;
    assert_ne!(nonce_before, nonce_after);

    // 6. Verify Profile Reordering (`move_profile_step`, `to_top`, `reorder_profiles`, and Private bottom anchor)
    assert!(mgr2.move_profile_step(&created.id, 0, true));
    assert_eq!(mgr2.profiles[0].id, created.id);
    assert_eq!(mgr2.profiles.last().unwrap().id, "private");
    assert!(!mgr2.move_profile_step("private", -1, true));
    assert!(mgr2.move_profile_step(&created.id, 1, false));
    assert_eq!(mgr2.profiles[1].id, created.id);
    assert!(mgr2.reorder_profiles(&["work".to_string(), created.id.clone(), "personal".to_string()]));
    let mgr3 = ContainerManager::new(temp_root.to_path_buf());
    assert_eq!(mgr3.profiles[0].id, "work");
    assert_eq!(mgr3.profiles[1].id, created.id);
    assert_eq!(mgr3.profiles[2].id, "personal");
    assert_eq!(mgr3.profiles.last().unwrap().id, "private");
    let mut mgr2 = mgr3;

    // 7. Delete custom profile & Shop 2
    assert!(mgr2.delete_profile(&created.id).is_ok());
    assert!(mgr2.delete_profile("shop2").is_ok());
    assert_eq!(mgr2.profiles.len(), 4);

    let _ = fs::remove_dir_all(temp_root);
}
