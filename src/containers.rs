use serde::Serialize;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use wry::WebContext;

#[derive(Clone, Debug, Serialize)]
pub struct ContainerProfile {
    pub id: String,
    pub name_vi: String,
    pub name_en: String,
    pub color: String,
    pub icon: String,
    pub incognito: bool,
}

pub struct ContainerManager {
    base_dir: PathBuf,
    pub profiles: Vec<ContainerProfile>,
    contexts: HashMap<String, WebContext>,
}

impl ContainerManager {
    pub fn new(base_dir: PathBuf) -> Self {
        let profiles = vec![
            ContainerProfile {
                id: "personal".into(),
                name_vi: "Cá nhân".into(),
                name_en: "Personal".into(),
                color: "#3B82F6".into(),
                icon: "👤".into(),
                incognito: false,
            },
            ContainerProfile {
                id: "shop1".into(),
                name_vi: "Shop 1".into(),
                name_en: "Shop 1".into(),
                color: "#10B981".into(),
                icon: "🛍️".into(),
                incognito: false,
            },
            ContainerProfile {
                id: "shop2".into(),
                name_vi: "Shop 2".into(),
                name_en: "Shop 2".into(),
                color: "#F97316".into(),
                icon: "📦".into(),
                incognito: false,
            },
            ContainerProfile {
                id: "work".into(),
                name_vi: "Công việc".into(),
                name_en: "Work".into(),
                color: "#A855F7".into(),
                icon: "💼".into(),
                incognito: false,
            },
            ContainerProfile {
                id: "private".into(),
                name_vi: "Ẩn danh".into(),
                name_en: "Private".into(),
                color: "#EF4444".into(),
                icon: "🕵️".into(),
                incognito: true,
            },
        ];

        Self {
            base_dir,
            profiles,
            contexts: HashMap::new(),
        }
    }

    pub fn get_profile(&self, id: &str) -> ContainerProfile {
        self.profiles
            .iter()
            .find(|p| p.id == id)
            .cloned()
            .unwrap_or_else(|| self.profiles[0].clone())
    }

    /// Lazily initializes an OS-isolated `WebContext` per Container ID so Cookies,
    /// LocalStorage, IndexedDB, and Login Sessions are 100% separated within a single window.
    pub fn context_mut(&mut self, container_id: &str) -> &mut WebContext {
        if !self.contexts.contains_key(container_id) {
            let dir = self.base_dir.join("containers").join(container_id);
            let _ = fs::create_dir_all(&dir);
            let ctx = WebContext::new(Some(dir));
            self.contexts.insert(container_id.to_string(), ctx);
        }
        self.contexts.get_mut(container_id).unwrap()
    }
}
