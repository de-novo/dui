//! `/archive/`: the files of saved runs, under the names the viewer's manifest uses.

use crate::{
    snapshot_assets,
    viewer::{
        http::{IMMUTABLE, JSON, NO_STORE, Request, Response},
        opened_archive::{
            OpenedArchive, is_safe_snapshot_name, open_archive, parse_render_tree_index,
        },
        run_list::{find_run, index_runs, is_run_key, review_api, run_manifest},
        snapshots::{execution_asset, snapshot_policy, with_asset_base},
        state::{SharedState, lock},
    },
};
use serde_json::Value;
use std::{fs, path::Path, sync::Arc};

/// Fonts load in CORS mode from the sandboxed (opaque-origin) snapshot.
const SHARED_ASSET_HEADERS: &str =
    "Access-Control-Allow-Origin: *\r\nX-Content-Type-Options: nosniff\r\n";

/// Answers Pages-style members and legacy `/archive/r/<run>/<name>` snapshots.
pub(super) fn answer(
    request: &Request,
    member: &str,
    state: &SharedState,
) -> Result<Response, Response> {
    if request.method == "GET"
        && let Some(api) = review_api(member)
    {
        return Ok(Response::empty(307).with_headers(format!("Location: {api}\r\n")));
    }
    let (path_key, name) = split_run_key(member);
    request.require_get()?;
    if name == "runs.json" {
        let archives = index_runs(&mut *lock(state)?);
        return Ok(Response::json(200, &Value::Array(run_manifest(archives))));
    }
    let requested = path_key.or_else(|| request.query.get("run").map(String::as_str));
    let run = SavedRun::open(state, requested)?;
    if name == "graph.json" {
        let graph = run.archive.graph.response();
        let graph = graph.map_err(|_| Response::empty(500))?.into_owned();
        return Ok(Response::new(200, JSON, NO_STORE, graph));
    }
    if let Some(index) = parse_render_tree_index(name) {
        // The default run changes; a named one does not.
        let cache = if requested.is_some() {
            IMMUTABLE
        } else {
            NO_STORE
        };
        return Ok(run.render_tree(index, name).map_or_else(
            || Response::empty(404),
            |tree| Response::new(200, JSON, cache, tree),
        ));
    }
    if let Some(model) = run.archive.screen_models.get(name) {
        let cache = if requested.is_some() {
            IMMUTABLE
        } else {
            NO_STORE
        };
        return model
            .map(|model| Response::new(200, JSON, cache, model))
            .map_err(|_| Response::empty(404));
    }
    run.file(name, request)
        .or_else(|| executed_asset(state, name))
        .ok_or_else(|| Response::empty(404))
}

/// The run a member names, if it does, and the member's name within the run.
fn split_run_key(member: &str) -> (Option<&str>, &str) {
    member
        .strip_prefix("r/")
        .unwrap_or(member)
        .split_once('/')
        .filter(|(key, _)| is_run_key(key))
        .map_or((None, member), |(key, name)| (Some(key), name))
}

struct SavedRun {
    key: String,
    root: std::path::PathBuf,
    archive: Arc<OpenedArchive>,
}

impl SavedRun {
    /// Finds the run and reads it once; the server lock is not held during that read.
    fn open(state: &SharedState, requested: Option<&str>) -> Result<Self, Response> {
        let (key, root, cached) = {
            let mut guard = lock(state)?;
            let (key, root) =
                find_run(&mut guard, requested).ok_or_else(|| Response::empty(404))?;
            let cached = guard.archives.get(&key).cloned();
            (key, root, cached)
        };
        let archive = match cached {
            Some(archive) => archive,
            None => {
                let archive = Arc::new(open_archive(&root).map_err(|_| Response::empty(404))?);
                if let Ok(mut guard) = state.lock() {
                    guard.archives.insert(key.clone(), Arc::clone(&archive));
                }
                archive
            }
        };
        Ok(Self { key, root, archive })
    }

    /// A capture's element tree: taken out of the report on opening, or saved as its own file.
    fn render_tree(&self, index: usize, name: &str) -> Option<Vec<u8>> {
        if let Some(tree) = self.archive.render_trees.get(&index) {
            return Some(tree.clone());
        }
        if !self.archive.split_trees.contains(&index) {
            return None;
        }
        let root = self.root.canonicalize().ok()?;
        let path = root.join(name).canonicalize().ok()?;
        (path == root.join(name)).then(|| fs::read(path).ok())?
    }

    /// A file the opened run lists. Saved files are content-immutable per run directory.
    fn file(&self, name: &str, request: &Request) -> Option<Response> {
        if !self.archive.images.contains(name) {
            return None;
        }
        if is_model_file(name)
            && let Ok(bytes) = fs::read(self.root.join(name))
        {
            return Some(Response::new(200, JSON, IMMUTABLE, bytes));
        }
        let path = self.root.join(name).canonicalize().ok()?;
        if path.parent() != Some(self.root.as_path()) {
            return None;
        }
        let bytes = fs::read(&path).ok()?;
        Some(if is_safe_snapshot_name(name) {
            let host = request.header("host").unwrap_or_default();
            let html = with_asset_base(&bytes, &self.key);
            Response::new(200, "text/html; charset=utf-8", IMMUTABLE, html)
                .with_headers(snapshot_policy(host))
        } else if let Some(media) =
            snapshot_assets::media_type(name).filter(|_| snapshot_assets::is_asset_name(name))
        {
            Response::new(200, media, IMMUTABLE, bytes).with_headers(SHARED_ASSET_HEADERS)
        } else {
            Response::new(200, "image/png", IMMUTABLE, bytes)
        })
    }
}

fn is_model_file(name: &str) -> bool {
    [
        "source-model.json",
        crate::expanded_archive::ARCHIVE_FILE,
        crate::source_inputs::ARCHIVE_FILE,
    ]
    .contains(&name)
}

/// An asset that executing a component of some run produced.
fn executed_asset(state: &SharedState, name: &str) -> Option<Response> {
    let root = state
        .lock()
        .ok()
        .map(|guard| guard.execution_assets.path().to_path_buf())?;
    let (bytes, media) = execution_asset(Path::new(&root), name)?;
    Some(Response::new(200, media, IMMUTABLE, bytes).with_headers(SHARED_ASSET_HEADERS))
}
