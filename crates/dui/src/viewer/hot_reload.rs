//! Source watching and incremental source-model updates for the embedded viewer. This module
//! never writes to the immutable run archive and never starts an app host, browser or emulator.

#[cfg(test)]
mod astro_graph_tests;
mod build_age;
mod diff;
mod executed_routes;
mod extraction;
mod pace;
#[cfg(test)]
mod router_screen_tests;
mod screen_map;
#[cfg(test)]
mod slow_save_tests;
mod source_scan;
#[cfg(test)]
mod standing_back_tests;
mod state;
#[cfg(test)]
mod test_support;
mod timing;
mod type_overlay;
mod watcher;

pub(super) use build_age::newer_than_pictures;
pub(super) use pace::ServedPictures;
pub(super) use screen_map::ScreenMap;

use super::execution::{ExecutionModel, ExecutionService};
use dui_core::source_model::SourceModel;
use serde_json::{Value, json};
use state::{HotState, Inner};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::{
        Arc, Condvar, Mutex, Weak,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread,
    time::{Duration, Instant, SystemTime},
};
use watcher::{Sources, watch_loop, watch_source_root};

/// What the archive says of a map, beside its model.
pub(crate) struct ArchivedMap {
    pub(crate) nodes: Vec<Value>,
    pub(crate) edges: Vec<Value>,
    pub(crate) discovery: Value,
}

const CLIENT_ACTIVITY_GRACE: Duration = Duration::from_secs(2);
const LONG_POLL: Duration = Duration::from_secs(8);

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_millis() as u64)
}

#[derive(Clone)]
pub(crate) struct HotSession {
    inner: Arc<Inner>,
    project: Arc<Path>,
}

/// What the last analysis found out.
pub(crate) struct KnownSources {
    pub(crate) model: Arc<ExecutionModel>,
    /// None before the first one of this session.
    pub(in crate::viewer) map: Option<Arc<ScreenMap>>,
    /// The files that were saved after it.
    pub(crate) saved: BTreeSet<String>,
}

// Keep the immutable snapshot alive through serialization without converting
// the model to a second, untyped JSON tree under the watcher lock.
pub(crate) struct HotResponse {
    fields: Value,
    model: Option<Arc<ExecutionModel>>,
}

impl serde::Serialize for HotResponse {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[derive(serde::Serialize)]
        struct Wire<'a> {
            #[serde(flatten)]
            fields: &'a Value,
            #[serde(skip_serializing_if = "Option::is_none")]
            model: Option<&'a SourceModel>,
        }
        Wire {
            fields: &self.fields,
            model: self.model.as_ref().map(|model| model.source()),
        }
        .serialize(serializer)
    }
}

impl HotSession {
    pub(crate) fn start(
        project: PathBuf,
        entries: Vec<PathBuf>,
        archive_model: SourceModel,
        archive_map: ArchivedMap,
        astro_state: Option<Value>,
        may_execute: bool,
    ) -> Self {
        let archive_model = Arc::new(archive_model);
        let inner = Arc::new(Inner {
            state: Mutex::new(HotState {
                source_edit_ns: 0,
                revision: 0,
                status_revision: 0,
                watch_status: "starting",
                reason: None,
                saved: BTreeSet::new(),
                map: None,
                model: ExecutionModel::new(Arc::clone(&archive_model)),
                nodes: archive_map.nodes,
                edges: archive_map.edges,
                discovery: archive_map.discovery,
                routes: None,
                patch: None,
                graph_patch: None,
            }),
            changed: Condvar::new(),
            client_active_until_ms: AtomicU64::new(0),
            pictures: Mutex::default(),
            sources_needed: AtomicBool::new(false),
            executions: ExecutionService::new(),
        });
        let thread_inner = Arc::clone(&inner);
        let root = Arc::from(project.as_path());
        thread::spawn(move || {
            let sources = Sources {
                project,
                entries,
                archive_model,
                astro_state,
                may_execute,
            };
            watch_loop(thread_inner, sources);
        });
        Self {
            inner,
            project: root,
        }
    }

    /// The analysis of a save stands back for `pictures` from now on, as long as they are there.
    pub(crate) fn stand_back_for(&self, pictures: Weak<dyn ServedPictures>) {
        if let Ok(mut known) = self.inner.pictures.lock() {
            known.retain(|pictures| pictures.strong_count() > 0);
            known.push(pictures);
        }
    }

    /// What is known of the sources.
    pub(crate) fn sources(&self) -> Option<KnownSources> {
        let state = self.inner.state.lock().ok()?;
        Some(KnownSources {
            model: Arc::clone(&state.model),
            map: state.map.clone(),
            saved: state.saved.clone(),
        })
    }

    /// Why the list of the routes may be older than the sources.
    pub(crate) fn routes_note(&self) -> Option<Value> {
        self.inner.state.lock().ok()?.routes.clone()
    }

    /// A screen has no picture from the server and shows what the sources say: a save that was not
    /// analysed yet is now.
    pub(crate) fn need_sources(&self) {
        self.inner.sources_needed.store(true, Ordering::SeqCst);
    }

    /// The folder of the application.
    pub(crate) fn project(&self) -> &Path {
        &self.project
    }

    /// The folder whose files may be a part of the application.
    pub(crate) fn source_root(&self) -> PathBuf {
        watch_source_root(&self.project)
    }

    pub(crate) fn response(
        &self,
        since: Option<u64>,
        status_since: Option<u64>,
        wait: bool,
    ) -> HotResponse {
        let Ok(mut guard) = self.inner.state.lock() else {
            return HotResponse {
                fields: json!({"status":"error","reason":"watch-state-poisoned"}),
                model: None,
            };
        };
        self.inner.client_active_until_ms.store(
            now_millis() + CLIENT_ACTIVITY_GRACE.as_millis() as u64,
            Ordering::Relaxed,
        );
        if wait {
            let deadline = Instant::now() + LONG_POLL;
            loop {
                let unchanged_revision = since.is_some_and(|revision| guard.revision == revision);
                let unchanged_status =
                    status_since.is_none_or(|revision| guard.status_revision == revision);
                if !unchanged_revision || !unchanged_status {
                    break;
                }
                let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
                    break;
                };
                let Ok((next, timeout)) = self.inner.changed.wait_timeout(guard, remaining) else {
                    return HotResponse {
                        fields: json!({"status":"error","reason":"watch-state-poisoned"}),
                        model: None,
                    };
                };
                guard = next;
                if timeout.timed_out() {
                    break;
                }
            }
        }
        let revision = guard.revision;
        let status_revision = guard.status_revision;
        let mut body = json!({
            "status":"ok",
            "revision":revision,
            "statusRevision":status_revision,
            "watch":{"status":guard.watch_status,"reason":guard.reason},
        });
        if let Some(routes) = &guard.routes {
            body["watch"]["routes"] = routes.clone();
        }
        let stale_client = since.is_some_and(|since| {
            revision != since
                && guard
                    .patch
                    .as_ref()
                    .and_then(|patch| patch["baseRevision"].as_u64())
                    != Some(since)
        });
        let snapshot = since.is_none() || stale_client;
        if snapshot {
            body["kind"] = json!("snapshot");
            body["graph"] = json!({
                "nodes":guard.nodes,
                "edges":guard.edges,
                "screenDiscovery":guard.discovery,
            });
        } else if revision != since.unwrap_or(revision) {
            body["kind"] = json!("patch");
        } else {
            body["kind"] = json!("unchanged");
        }
        if let Some(patch) = &guard.patch {
            body["patch"] = patch.clone();
        }
        if let Some(patch) = &guard.graph_patch {
            body["graphPatch"] = patch.clone();
        }
        HotResponse {
            fields: body,
            model: snapshot.then(|| Arc::clone(&guard.model)),
        }
    }

    pub(crate) fn execution_service(&self) -> ExecutionService {
        self.inner.executions.clone()
    }

    pub(crate) fn execution_snapshot(&self) -> Option<(u64, Arc<ExecutionModel>, u128)> {
        self.inner.state.lock().ok().map(|state| {
            (
                state.revision,
                Arc::clone(&state.model),
                state.source_edit_ns,
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{test_support::model, *};

    #[test]
    fn response_serializes_the_captured_model_only_for_snapshots() {
        let model = Arc::new(model(vec![], vec![]));
        let fields = json!({"kind":"snapshot","revision":2,"graph":{"nodes":[],"edges":[]}});
        let response = HotResponse {
            fields: fields.clone(),
            model: Some(ExecutionModel::new(Arc::clone(&model))),
        };
        let mut expected = fields;
        expected["model"] = serde_json::to_value(model.as_ref()).expect("model");
        assert_eq!(serde_json::to_value(response).expect("snapshot"), expected);
        for kind in ["patch", "unchanged"] {
            let fields = json!({"kind":kind,"revision":3});
            let response = HotResponse {
                fields: fields.clone(),
                model: None,
            };
            assert_eq!(serde_json::to_value(response).expect("metadata"), fields);
        }
    }
}
