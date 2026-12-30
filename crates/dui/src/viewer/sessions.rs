//! Starts one hot-reload session per run and shares it between requests.

use super::{hot_reload, json_file::read_optional_json};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    sync::{Arc, OnceLock},
};

pub(super) fn resolve_project_path(meta: Option<&Value>) -> Option<PathBuf> {
    let meta = meta?;
    let base = meta["worktree"]
        .as_str()
        .filter(|s| !s.is_empty())
        .or_else(|| meta["projectRoot"].as_str().filter(|s| !s.is_empty()))?;
    let app = meta["app"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or(".");
    let full = Path::new(base).join(app);
    if full.exists() {
        return Some(full);
    }
    if let Some(root) = meta["projectRoot"].as_str().filter(|s| *s != base) {
        let fallback = Path::new(root).join(app);
        if fallback.exists() {
            return Some(fallback);
        }
    }
    None
}

type SessionResult = Result<hot_reload::HotSession, (u16, &'static str)>;
type SessionSlot = Arc<OnceLock<SessionResult>>;

#[derive(Default)]
pub(super) struct HotSessions(BTreeMap<String, SessionSlot>);

impl HotSessions {
    pub(super) fn reserve(&mut self, key: &str) -> SessionSlot {
        Arc::clone(self.0.entry(key.to_owned()).or_default())
    }

    /// The session of a run, if somebody opened it already.
    pub(super) fn opened(&self, key: &str) -> Option<hot_reload::HotSession> {
        self.0.get(key)?.get()?.as_ref().ok().cloned()
    }

    pub(super) fn discard_failed(&mut self, key: &str, failed: &SessionSlot) {
        // A late waiter must not evict a retry that already replaced its slot.
        if self
            .0
            .get(key)
            .is_some_and(|slot| Arc::ptr_eq(slot, failed))
        {
            self.0.remove(key);
        }
    }
}

/// Where the sources of a run begin. Empty when nobody knows it. `files` are the files of its
/// screens.
fn source_entries(
    project: &Path,
    graph: &Value,
    report: &Value,
    files: impl FnOnce() -> BTreeSet<String>,
) -> Vec<PathBuf> {
    let declared = graph["sourceEntries"].as_array().into_iter().flatten();
    let declared: Vec<PathBuf> = declared
        .filter_map(Value::as_str)
        .map(PathBuf::from)
        .collect();
    if !declared.is_empty() {
        return declared;
    }
    // These maps come from the whole project, and so does each later one.
    if crate::vue::is_vue_project(project)
        || graph["screenDiscovery"]["kind"] == crate::route_inventory::DISCOVERY
    {
        return vec![PathBuf::new()];
    }
    let entry = graph["sourceEntry"]
        .as_str()
        .or_else(|| report["sourceEntry"].as_str())
        .map(PathBuf::from)
        .or_else(|| {
            let files = files();
            if files.len() == 1 {
                return files.into_iter().next().map(PathBuf::from);
            }
            let entry = crate::tsx_map::entry(project).ok().flatten()?;
            crate::tsx_map::project_relative_entry(project, &entry).map(PathBuf::from)
        });
    entry.into_iter().collect()
}

/// Why the screens of the run in `root` cannot be shown as its server has them, in lines that
/// have room on a card.
pub(super) fn cannot_follow(root: &Path) -> Option<&'static str> {
    #[derive(serde::Deserialize)]
    struct Model {
        screens: Vec<Screen>,
    }
    #[derive(serde::Deserialize)]
    struct Screen {
        location: Location,
    }
    #[derive(serde::Deserialize)]
    struct Location {
        file: String,
    }
    let read = |name: &str| read_optional_json(&root.join(name)).unwrap_or_default();
    let Some(project) = resolve_project_path(Some(&read("snapshot.json"))) else {
        return Some("The server cannot be followed:\nthe project folder is gone");
    };
    let entries = source_entries(&project, &read("graph.json"), &read("report.json"), || {
        let text = fs::read_to_string(root.join("source-model.json")).unwrap_or_default();
        let screens = serde_json::from_str(&text).map_or(Vec::new(), |model: Model| model.screens);
        let files = screens.into_iter().map(|screen| screen.location.file);
        files.collect()
    });
    entries
        .is_empty()
        .then_some("The server cannot be followed:\nno entry file found in the project")
}

pub(super) fn start_hot_session(root: &Path, may_execute: bool) -> SessionResult {
    let mut archive_model = {
        let text = fs::read_to_string(root.join("source-model.json"))
            .map_err(|_| (404, "source-model-unavailable"))?;
        dui_core::source_model::SourceModel::from_json(&text)
            .map_err(|_| (500, "invalid-archived-source-model"))?
    };
    let archive_inputs = read_optional_json(&root.join(crate::source_inputs::ARCHIVE_FILE));
    crate::document_ancestry::verify_archived_proofs(
        &mut archive_model,
        root,
        archive_inputs.as_ref(),
    );
    let mut graph = read_optional_json(&root.join("graph.json")).unwrap_or_else(|| json!({}));
    let report = read_optional_json(&root.join("report.json")).unwrap_or_else(|| json!({}));
    let meta = read_optional_json(&root.join("snapshot.json"));
    let project = resolve_project_path(meta.as_ref()).ok_or((404, "project-unavailable"))?;
    let entries = source_entries(&project, &graph, &report, || {
        let files = archive_model.screens.iter();
        files.map(|screen| screen.location.file.clone()).collect()
    });
    if entries.is_empty() {
        return Err((404, "source-entry-unavailable"));
    }
    let nodes = graph
        .get_mut("nodes")
        .and_then(Value::as_array_mut)
        .map(std::mem::take)
        .unwrap_or_default();
    let edges = graph
        .get_mut("edges")
        .and_then(Value::as_array_mut)
        .map(std::mem::take)
        .unwrap_or_default();
    let discovery = graph
        .get_mut("screenDiscovery")
        .map(Value::take)
        .unwrap_or_default();
    Ok(hot_reload::HotSession::start(
        project,
        entries,
        archive_model,
        hot_reload::ArchivedMap {
            nodes,
            edges,
            discovery,
        },
        read_optional_json(&root.join("astro-source-state.json")),
        may_execute,
    ))
}

#[cfg(test)]
mod tests {
    use super::{HotSessions, start_hot_session};
    use std::{fs, sync::Arc, thread};

    #[test]
    fn overlapping_session_requests_share_one_attempt_and_late_errors_cannot_evict_retries() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let mut sessions = HotSessions::default();
        let first = sessions.reserve("first");
        let other = sessions.reserve("other");
        let starts = AtomicUsize::new(0);
        thread::scope(|scope| {
            for _ in 0..5 {
                let slot = sessions.reserve("first");
                let starts = &starts;
                scope.spawn(move || {
                    let result = slot.get_or_init(|| {
                        starts.fetch_add(1, Ordering::SeqCst);
                        Err((404, "source-model-unavailable"))
                    });
                    assert!(matches!(result, Err((404, "source-model-unavailable"))));
                });
            }
        });
        assert_eq!(starts.load(Ordering::SeqCst), 1);
        assert!(other.get().is_none());
        sessions.discard_failed("first", &first);
        let retry = sessions.reserve("first");
        assert!(retry.get().is_none());
        sessions.discard_failed("first", &first);
        assert!(Arc::ptr_eq(&sessions.reserve("first"), &retry));
        assert!(Arc::ptr_eq(&sessions.reserve("other"), &other));
    }

    #[test]
    fn a_run_without_a_known_entry_promises_no_live_page_and_says_why() {
        use crate::viewer::{live::LiveServer, run_list::list_archives, test_support::state};
        use serde_json::json;
        let home = tempfile::tempdir().expect("home");
        let (project, run) = (home.path().join("shop"), home.path().join("run"));
        fs::create_dir_all(&project).expect("project");
        fs::create_dir_all(&run).expect("run");
        let screens = ["a", "b"].map(|name| {
            let at =
                json!({"file": format!("{name}.ts"), "line": 1, "column": 1, "start": 0, "end": 1});
            json!({"id": name, "name": name, "route": format!("/{name}"), "component": name,
                "origin": "syntax", "location": at})
        });
        let model = json!({"schemaVersion": 1, "extractor": {"name": "test", "version": "0"},
            "files": [], "components": [], "screens": screens});
        let write = |name: &str, body: serde_json::Value| {
            fs::write(run.join(name), body.to_string()).expect("archive");
        };
        write("source-model.json", model);
        write("graph.json", json!({}));
        write("snapshot.json", json!({"projectRoot": project, "app": "."}));
        let listed = |served: bool| {
            let state = state(vec![run.clone()]);
            let mut state = state.lock().expect("state");
            let server = url::Url::parse("http://localhost:1/").expect("address");
            state.live = served.then(|| LiveServer::new(server));
            list_archives(&state).remove(0).run
        };
        let refused = listed(true);
        assert_eq!(refused["liveAvailable"], false);
        assert!(refused["followsServer"].is_null(), "{refused}");
        let reason = refused["cannotFollow"].as_str().expect("reason");
        assert!(reason.contains("no entry file"), "{reason}");
        // Without a server the viewer still hears of newer sources.
        assert_eq!(listed(false)["followsServer"], true);

        write("graph.json", json!({"sourceEntries": ["a.ts"]}));
        let followed = listed(true);
        assert_eq!(followed["liveAvailable"], true);
        assert_eq!(followed["followsServer"], true);
        assert!(followed["cannotFollow"].is_null(), "{followed}");

        fs::remove_dir(&project).expect("project");
        let reason = listed(true)["cannotFollow"].to_string();
        assert!(reason.contains("project folder is gone"), "{reason}");
    }

    #[test]
    fn session_start_preserves_missing_and_invalid_model_errors() {
        let dir = tempfile::tempdir().expect("archive");
        assert!(matches!(
            start_hot_session(dir.path(), true),
            Err((404, "source-model-unavailable"))
        ));
        fs::write(dir.path().join("source-model.json"), b"{}").expect("invalid archive");
        assert!(matches!(
            start_hot_session(dir.path(), true),
            Err((500, "invalid-archived-source-model"))
        ));
    }
}
