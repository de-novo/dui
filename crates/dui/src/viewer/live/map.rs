//! What a viewer has to know to keep its map: the screens that the sources have by now and how
//! they lead to each other.

use crate::viewer::hot_reload::ScreenMap;
use serde_json::{Value, json};

#[derive(Default)]
pub(super) struct Map {
    /// When the viewer has to hear about it again.
    revision: u64,
    known: Option<ScreenMap>,
}

impl Map {
    /// Whether `map` is another one than the last.
    pub(super) fn take(&mut self, map: &ScreenMap, revision: u64) -> bool {
        let is_new = self.known.as_ref() != Some(map);
        if is_new {
            self.revision = revision;
            self.known = Some(map.clone());
        }
        is_new
    }

    /// None when it did not change after `since`.
    pub(super) fn report(&self, since: Option<u64>) -> Option<Value> {
        let is_heard = since.is_some_and(|since| self.revision <= since);
        let map = self.known.as_ref().filter(|_| !is_heard)?;
        Some(json!({"nodes": map.nodes, "edges": map.edges, "gone": map.gone}))
    }
}
