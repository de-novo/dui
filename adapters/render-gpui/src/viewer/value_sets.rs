//! Saved interactive value sets for the GPUI viewer.
//!
//! Each saved value set snapshots the reviewer's selected declared state, overlay,
//! slot values, and list counts for one screen. Persistence uses `localStorage` on
//! WebAssembly and a local JSON file on native desktop, with zero network calls.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
#[cfg(not(target_family = "wasm"))]
use std::path::{Path, PathBuf};

/// Keep paths and URL query parameters out of viewer status and saved JSON.
pub fn archive_scope(platform: &str, location: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    format!("{platform}-{:x}", Sha256::digest(location))
}

pub const STORAGE_KEY: &str = "dui.gpui.valueSets.v1";
pub const SCHEMA_VERSION: u32 = 1;

/// Reviewer-selected item count for a schema-backed list on a screen.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ListCount {
    Zero,
    #[default]
    One,
    Many,
}

impl ListCount {
    pub const ALL: [Self; 3] = [Self::Zero, Self::One, Self::Many];

    pub fn count(self) -> usize {
        match self {
            Self::Zero => 0,
            Self::One => 1,
            Self::Many => 3,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Zero => "0",
            Self::One => "1",
            Self::Many => "many",
        }
    }

    pub fn from_len(len: usize) -> Self {
        match len {
            0 => Self::Zero,
            1 => Self::One,
            _ => Self::Many,
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "0" | "zero" | "empty" => Some(Self::Zero),
            "1" | "one" | "single" => Some(Self::One),
            "many" | "3" | "multiple" => Some(Self::Many),
            _ => None,
        }
    }
}

/// One named combination of reviewer toggles for a single screen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedValueSet {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overlay: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub slots: BTreeMap<String, Value>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    // Only explicit overrides are saved. An absent entry restores the source.
    pub list_counts: BTreeMap<String, ListCount>,
}

/// Versioned persistence container for saved value sets, keyed by length-prefixed project and route.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ValueSetStore {
    pub schema_version: u32,
    #[serde(default)]
    pub screens: BTreeMap<String, Vec<SavedValueSet>>,
}

impl Default for ValueSetStore {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            screens: BTreeMap::new(),
        }
    }
}

impl ValueSetStore {
    pub fn screen_key(project: &str, route: &str) -> String {
        format!("{}:{project}{route}", project.len())
    }

    pub fn from_json(text: &str) -> Result<Self, String> {
        let store: Self = serde_json::from_str(text).map_err(|e| e.to_string())?;
        if store.schema_version != SCHEMA_VERSION {
            return Err(format!(
                "unsupported value-set schemaVersion {}",
                store.schema_version
            ));
        }
        Ok(store)
    }

    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| e.to_string())
    }

    pub fn for_screen(&self, project: &str, route: &str) -> &[SavedValueSet] {
        let key = Self::screen_key(project, route);
        self.screens.get(&key).map_or(&[], Vec::as_slice)
    }

    pub fn get(&self, project: &str, route: &str, id_or_name: &str) -> Option<&SavedValueSet> {
        let sets = self.for_screen(project, route);
        sets.iter()
            .find(|set| set.id == id_or_name)
            .or_else(|| sets.iter().find(|set| set.name == id_or_name))
    }

    pub fn save(&mut self, project: &str, route: &str, mut set: SavedValueSet) -> String {
        let key = Self::screen_key(project, route);
        let list = self.screens.entry(key).or_default();
        if set.id.trim().is_empty() {
            set.id = slugify(&set.name, list.len() + 1);
        }
        if let Some(existing) = list.iter_mut().find(|item| item.name == set.name) {
            let id = existing.id.clone();
            set.id = id.clone();
            *existing = set;
            return id;
        }
        let base = set.id.clone();
        let mut suffix = 2;
        while list.iter().any(|item| item.id == set.id) {
            set.id = format!("{base}-{suffix}");
            suffix += 1;
        }
        let id = set.id.clone();
        list.push(set);
        id
    }

    pub fn delete(&mut self, project: &str, route: &str, id_or_name: &str) -> bool {
        let key = Self::screen_key(project, route);
        let Some(list) = self.screens.get_mut(&key) else {
            return false;
        };
        let Some(index) = list
            .iter()
            .position(|item| item.id == id_or_name)
            .or_else(|| list.iter().position(|item| item.name == id_or_name))
        else {
            return false;
        };
        list.remove(index);
        if list.is_empty() {
            self.screens.remove(&key);
        }
        true
    }

    /// Load from the platform backing store (`localStorage` on WASM, local JSON file on native).
    pub fn load_default() -> Result<Self, String> {
        #[cfg(target_family = "wasm")]
        {
            load_wasm()
        }
        #[cfg(not(target_family = "wasm"))]
        {
            Self::read_existing(&default_native_path().ok_or("Missing storage path")?)
        }
    }

    pub fn persist_default(&self) -> Result<(), String> {
        #[cfg(target_family = "wasm")]
        {
            persist_wasm(self)
        }
        #[cfg(not(target_family = "wasm"))]
        {
            self.save_to_path(&default_native_path().ok_or("Missing storage path")?)
        }
    }

    #[cfg(not(target_family = "wasm"))]
    fn read_existing(path: &Path) -> Result<Self, String> {
        match std::fs::read_to_string(path) {
            Ok(raw) => Self::from_json(&raw),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error.to_string()),
        }
    }

    #[cfg(not(target_family = "wasm"))]
    pub fn load_from_path(path: &Path) -> Result<Self, String> {
        let raw = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        Self::from_json(&raw)
    }

    #[cfg(not(target_family = "wasm"))]
    pub fn save_to_path(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        Self::read_existing(path)?;
        let raw = self.to_json()?;
        std::fs::write(path, format!("{raw}\n")).map_err(|e| e.to_string())
    }
}

pub fn slugify(name: &str, fallback_index: usize) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !out.is_empty() && !last_dash {
            out.push('-');
            last_dash = true;
        }
    }
    let trimmed = out.trim_matches('-');
    if trimmed.is_empty() {
        format!("set-{fallback_index}")
    } else {
        trimmed.to_owned()
    }
}

#[cfg(target_family = "wasm")]
fn load_wasm() -> Result<ValueSetStore, String> {
    let storage = web_sys::window()
        .ok_or("missing window")?
        .local_storage()
        .map_err(|_| "localStorage unavailable")?
        .ok_or("localStorage unavailable")?;
    let Some(raw) = storage
        .get_item(STORAGE_KEY)
        .map_err(|_| "localStorage read failed")?
    else {
        return Ok(ValueSetStore::default());
    };
    ValueSetStore::from_json(&raw)
}

#[cfg(target_family = "wasm")]
fn persist_wasm(store: &ValueSetStore) -> Result<(), String> {
    let storage = web_sys::window()
        .ok_or("missing window")?
        .local_storage()
        .map_err(|_| "localStorage unavailable")?
        .ok_or("localStorage unavailable")?;
    load_wasm()?;
    let raw = store.to_json()?;
    storage
        .set_item(STORAGE_KEY, &raw)
        .map_err(|_| "localStorage write failed".into())
}

#[cfg(not(target_family = "wasm"))]
fn default_native_path() -> Option<PathBuf> {
    if let Ok(explicit) = std::env::var("DUI_VIEWER_VALUE_SETS_PATH") {
        let trimmed = explicit.trim();
        if !trimmed.is_empty() {
            return Some(PathBuf::from(trimmed));
        }
    }
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
    Some(
        PathBuf::from(home)
            .join(".dui")
            .join("viewer-value-sets.json"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn value_set_store_round_trips_save_reload_apply_delete() {
        let dir = std::env::temp_dir().join(format!("dui-value-sets-{}", std::process::id()));
        let path = dir.join("sets.json");
        let _ = std::fs::remove_dir_all(&dir);

        let mut store = ValueSetStore::default();
        let saved_id = store.save(
            "workspace",
            "/orders",
            SavedValueSet {
                id: String::new(),
                name: "Open · 3 items".into(),
                state: Some("default".into()),
                overlay: None,
                slots: BTreeMap::from([("slot:isOpen".into(), json!(true))]),
                list_counts: BTreeMap::from([("list:items".into(), ListCount::Many)]),
            },
        );
        assert_eq!(saved_id, "open-3-items");
        store.save_to_path(&path).expect("save to disk");

        let mut reloaded = ValueSetStore::load_from_path(&path).expect("reload from disk");
        assert_eq!(reloaded.for_screen("workspace", "/orders").len(), 1);
        let found = reloaded
            .get("workspace", "/orders", "open-3-items")
            .expect("saved set present after reload");
        assert_eq!(found.slots.get("slot:isOpen"), Some(&json!(true)));
        assert_eq!(found.list_counts.get("list:items"), Some(&ListCount::Many));

        // Updating an existing set by name preserves its id and replaces values.
        let updated_id = reloaded.save(
            "workspace",
            "/orders",
            SavedValueSet {
                id: String::new(),
                name: "Open · 3 items".into(),
                state: Some("empty".into()),
                overlay: None,
                slots: BTreeMap::from([("slot:isOpen".into(), json!(false))]),
                list_counts: BTreeMap::from([("list:items".into(), ListCount::Zero)]),
            },
        );
        assert_eq!(updated_id, "open-3-items");
        assert_eq!(reloaded.for_screen("workspace", "/orders").len(), 1);
        assert_eq!(
            reloaded
                .get("workspace", "/orders", "open-3-items")
                .expect("updated")
                .list_counts
                .get("list:items"),
            Some(&ListCount::Zero)
        );

        assert!(reloaded.delete("workspace", "/orders", "open-3-items"));
        assert!(reloaded.for_screen("workspace", "/orders").is_empty());
        assert!(!reloaded.delete("workspace", "/orders", "open-3-items"));

        reloaded.save_to_path(&path).expect("save after delete");
        let after_delete = ValueSetStore::load_from_path(&path).expect("reload after delete");
        assert!(after_delete.for_screen("workspace", "/orders").is_empty());

        let mut collision = store.for_screen("workspace", "/orders")[0].clone();
        collision.name = "open-3-items".into();
        assert_eq!(
            store.save("workspace", "/orders", collision),
            "open-3-items-2"
        );
        assert!(store.delete("workspace", "/orders", "open-3-items"));
        assert_eq!(
            store.for_screen("workspace", "/orders")[0].id,
            "open-3-items-2"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn archive_scopes_isolate_shared_routes_after_reload() {
        assert_ne!(
            ValueSetStore::screen_key("a::b", "c"),
            ValueSetStore::screen_key("a", "b::c")
        );
        for platform in ["web", "native"] {
            let first = archive_scope(platform, b"/first/model.json");
            let second = archive_scope(platform, b"/second/model.json");
            let mut store = ValueSetStore::default();
            let preset = SavedValueSet {
                id: "set-1".into(),
                name: "Set 1".into(),
                state: None,
                overlay: None,
                slots: BTreeMap::new(),
                list_counts: BTreeMap::new(),
            };
            store.save(&first, "/", preset.clone());
            let mut loaded =
                ValueSetStore::from_json(&store.to_json().expect("serialize")).expect("reload");
            assert!(loaded.for_screen(&second, "/").is_empty());
            assert!(loaded.get(&second, "/", "set-1").is_none());
            assert!(!loaded.delete(&second, "/", "set-1"));
            assert_eq!(
                loaded.get(&archive_scope(platform, b"/first/model.json"), "/", "set-1"),
                Some(&preset)
            );
        }
    }

    #[test]
    fn invalid_or_future_storage_is_never_replaced() {
        let path = std::env::temp_dir().join(format!("dui-invalid-{}.json", std::process::id()));
        for raw in ["not JSON", r#"{"schemaVersion":99,"screens":{}}"#, "{}"] {
            std::fs::write(&path, raw).expect("seed");
            assert!(ValueSetStore::default().save_to_path(&path).is_err());
            assert_eq!(std::fs::read_to_string(&path).expect("unchanged"), raw);
        }
        std::fs::remove_file(path).expect("cleanup");
    }

    #[test]
    fn rejects_unknown_schema_version() {
        let err = ValueSetStore::from_json(r#"{"schemaVersion":99,"screens":{}}"#);
        assert!(err.is_err());
    }
}
