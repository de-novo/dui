//! Owns auditing a saved run with the coverage history of this machine's store.

use crate::{archive, sqlite_store::SqliteStore};
use dui_ports::Reply;
use serde_json::Value;
use std::path::Path;

pub fn audit_run(run_dir: &Path, goal_percent: Option<f64>) -> Reply {
    let mut store = archive::home_dir()
        .ok()
        .and_then(|home| SqliteStore::open(&home).ok().map(|(s, _)| s));
    dui_app::audit::audit_run(store.as_mut(), run_dir, goal_percent)
}

pub fn command(args: &Value) -> Reply {
    let mut store = archive::home_dir()
        .ok()
        .and_then(|home| SqliteStore::open(&home).ok().map(|(s, _)| s));
    dui_app::audit::command(store.as_mut(), args)
}
