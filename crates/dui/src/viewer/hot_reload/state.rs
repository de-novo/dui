//! The published state of a hot session, which every client reads.

use super::super::execution::{ExecutionModel, ExecutionService};
use serde_json::Value;
use std::sync::{Arc, Condvar, Mutex, atomic::AtomicU64};

pub(super) struct Inner {
    pub(super) state: Mutex<HotState>,
    pub(super) changed: Condvar,
    pub(super) client_active_until_ms: AtomicU64,
    pub(super) executions: ExecutionService,
}

pub(super) struct HotState {
    pub(super) source_edit_ns: u128,
    pub(super) revision: u64,
    pub(super) status_revision: u64,
    pub(super) watch_status: &'static str,
    pub(super) reason: Option<String>,
    pub(super) model: Arc<ExecutionModel>,
    pub(super) nodes: Vec<Value>,
    pub(super) edges: Vec<Value>,
    pub(super) discovery: Value,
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
