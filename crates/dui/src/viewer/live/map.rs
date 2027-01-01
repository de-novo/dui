//! What a viewer has to know to keep its map: the screens that the sources have by now and how
//! they lead to each other.

use crate::viewer::hot_reload::ScreenMap;
use serde_json::{Value, json};
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct Map {
    /// When the viewer has to hear about it again.
    revision: u64,
    known: Option<ScreenMap>,
}

impl Map {
    /// Reconcile the previous snapshot for this size, including a paused
    /// one. Only original archive IDs need removal notices on the wire.
    pub(super) fn take(&mut self, map: &ScreenMap, revision: u64) -> Option<BTreeSet<String>> {
        if self.known.as_ref() == Some(map) {
            return None;
        }
        let mut gone = map.gone.clone();
        if let Some(previous) = &self.known {
            let now = map.names();
            gone.extend(
                previous
                    .screens()
                    .filter(|id| !now.contains(*id))
                    .map(str::to_owned),
            );
        }
        self.revision = revision;
        self.known = Some(map.clone());
        Some(gone)
    }

    pub(super) fn changed_at(&self, revision: u64) -> bool {
        self.revision >= revision
    }

    /// None when it did not change after `since`.
    pub(super) fn report(&self, since: Option<u64>) -> Option<Value> {
        let is_heard = since.is_some_and(|since| self.revision <= since);
        let map = self.known.as_ref().filter(|_| !is_heard)?;
        Some(json!({"nodes": map.nodes, "edges": map.edges, "gone": map.gone}))
    }
}
