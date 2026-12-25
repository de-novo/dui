//! Owns what the server remembers between requests.

use super::{
    http::Response,
    live::LiveServer,
    opened_archive::OpenedArchive,
    server_search::{ServerSearch, Servers},
    sessions::HotSessions,
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard},
};

pub(super) type SharedState = Arc<Mutex<ViewerState>>;

pub(super) fn lock(state: &SharedState) -> Result<MutexGuard<'_, ViewerState>, Response> {
    state.lock().map_err(|_| Response::state_unavailable())
}

pub(super) struct ViewerState {
    pub(super) responsive_sessions: BTreeSet<String>,
    pub(super) live_project: Option<PathBuf>,
    pub(super) cli_paths: Vec<PathBuf>,
    /// The run that stands before all saved ones.
    pub(super) first_run: Option<PathBuf>,
    pub(super) diff_overlay_dirs: BTreeMap<String, PathBuf>,
    pub(super) run_roots: BTreeMap<String, PathBuf>,
    pub(super) default_run_key: Option<String>,
    pub(super) archives: BTreeMap<String, Arc<OpenedArchive>>,
    pub(super) audit_cache: BTreeMap<String, Value>,
    pub(super) hot_sessions: HotSessions,
    pub(super) execution_enabled: bool,
    pub(super) execution_assets: tempfile::TempDir,
    /// The developer's running server, when `dui open` was given one.
    pub(super) live: Option<LiveServer>,
    /// The searches for a server that `dui open` was not given, by run. None for a run that its
    /// project has a newer one of.
    pub(super) searches: BTreeMap<String, Option<ServerSearch>>,
    pub(super) servers: Servers,
}

impl Drop for ViewerState {
    fn drop(&mut self) {
        for dir in self.diff_overlay_dirs.values() {
            let _ = fs::remove_dir_all(dir);
        }
    }
}

pub(super) fn new_state(
    run_dirs: Vec<PathBuf>,
    execution_enabled: bool,
    execution_assets: tempfile::TempDir,
) -> ViewerState {
    ViewerState {
        responsive_sessions: BTreeSet::new(),
        live_project: std::env::current_dir()
            .ok()
            .and_then(|p| p.canonicalize().ok()),
        cli_paths: run_dirs,
        first_run: None,
        diff_overlay_dirs: BTreeMap::new(),
        run_roots: BTreeMap::new(),
        default_run_key: None,
        archives: BTreeMap::new(),
        audit_cache: BTreeMap::new(),
        hot_sessions: HotSessions::default(),
        execution_enabled,
        execution_assets,
        live: None,
        searches: BTreeMap::new(),
        servers: Servers::default(),
    }
}
