//! The published state of a hot session, which every client reads.

use super::{
    super::execution::{ExecutionModel, ExecutionService},
    pace::ServedPictures,
    screen_map::ScreenMap,
};
use serde_json::Value;
use std::{
    collections::BTreeSet,
    sync::{
        Arc, Condvar, Mutex, Weak,
        atomic::{AtomicBool, AtomicU64},
    },
};

pub(super) struct Inner {
    pub(super) state: Mutex<HotState>,
    pub(super) changed: Condvar,
    pub(super) client_active_until_ms: AtomicU64,
    pub(super) executions: ExecutionService,
    /// What the analysis of a save stands back for.
    pub(super) pictures: Mutex<Vec<Weak<dyn ServedPictures>>>,
    /// Somebody looks at what the sources say.
    pub(super) sources_needed: AtomicBool,
}

impl Inner {
    /// The pictures of the running server in each size. None when nothing follows a server.
    pub(super) fn pictures(&self) -> Vec<Arc<dyn ServedPictures>> {
        self.pictures
            .lock()
            .map(|known| known.iter().filter_map(Weak::upgrade).collect())
            .unwrap_or_default()
    }
}

pub(super) struct HotState {
    pub(super) source_edit_ns: u128,
    pub(super) revision: u64,
    pub(super) status_revision: u64,
    pub(super) watch_status: &'static str,
    pub(super) reason: Option<String>,
    /// The files that were saved after the model was made, while their analysis stands back.
    pub(super) saved: BTreeSet<String>,
    /// The screens of the last analysis that could read everything.
    pub(super) map: Option<Arc<ScreenMap>>,
    pub(super) model: Arc<ExecutionModel>,
    pub(super) nodes: Vec<Value>,
    pub(super) edges: Vec<Value>,
    pub(super) discovery: Value,
    /// Why the screens of the project's router may be older than the sources.
    pub(super) routes: Option<Value>,
    pub(super) patch: Option<Value>,
    pub(super) graph_patch: Option<Value>,
}

pub(super) fn state_nodes(inner: &Inner) -> Vec<Value> {
    inner
        .state
        .lock()
        .map(|state| state.nodes.clone())
        .unwrap_or_default()
}

pub(super) fn state_edges(inner: &Inner) -> Vec<Value> {
    inner
        .state
        .lock()
        .map(|state| state.edges.clone())
        .unwrap_or_default()
}

pub(super) fn state_discovery(inner: &Inner) -> Value {
    inner
        .state
        .lock()
        .map(|state| state.discovery.clone())
        .unwrap_or(Value::Null)
}

pub(super) fn publish_state(inner: &Inner, update: impl FnOnce(&mut HotState)) {
    if let Ok(mut guard) = inner.state.lock() {
        update(&mut guard);
        inner.changed.notify_all();
    }
}
