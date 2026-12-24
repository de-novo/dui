//! Owns opening the cell cache of this machine's store for one capture run.

use crate::sqlite_store::SqliteStore;
use serde_json::Value;
use std::path::Path;

pub(crate) use dui_app::cache::CacheLookup;
pub(crate) type CellCache = dui_app::cache::CellCache<SqliteStore>;

pub(crate) fn open(
    dui_home: Option<&Path>,
    project_dir: Option<&Path>,
    analysis: &Value,
    spec: &Value,
    browser_version: Option<&Value>,
    force: bool,
) -> CellCache {
    let store = dui_home.and_then(|home| SqliteStore::open(home).ok().map(|(s, _)| s));
    dui_app::cache::CellCache::with_store(
        store,
        project_dir,
        analysis,
        spec,
        browser_version,
        force,
    )
    .built_by(crate::update::VERSION)
}
