//! Owns reusing layout answers for identical documents a running execution sends.

use super::super::live_snapshots::rectangle_frame_limit;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

/// A fresh worker still verifies element and registration identity. Only the pure layout
/// result of an identical request (including targets) is reused within one expansion, under
/// the same model, viewport and font session.
pub(super) struct LiveReplies {
    rectangles: BTreeMap<[u8; 32], Option<Value>>,
    last_delivery: Option<([u8; 32], Value)>,
    pub(super) compact_documents: bool,
}

impl LiveReplies {
    pub(super) fn new() -> Self {
        Self {
            rectangles: BTreeMap::new(),
            last_delivery: None,
            compact_documents: true,
        }
    }

    /// The boxes for `snapshot`, taken from `measure` when no identical document was answered.
    pub(super) fn reply(
        &mut self,
        snapshot: &Value,
        compact_retry: bool,
        measure: impl FnOnce() -> Option<Value>,
    ) -> Option<Value> {
        let document = serde_json::to_vec(snapshot).ok()?;
        let compact = document.len() <= 524_288;
        let key: [u8; 32] = Sha256::digest(document).into();
        if snapshot["rectangle"] == true {
            if let Some(entry) = self.rectangles.get(&key) {
                return entry.clone();
            }
            let limit = rectangle_frame_limit(compact_retry, self.compact_documents, compact);
            if self.rectangles.len() >= limit {
                return None;
            }
            self.compact_documents &= compact;
            let reply = measure();
            self.rectangles.insert(key, reply.clone());
            return reply;
        }
        if let Some((previous, boxes)) = &self.last_delivery
            && *previous == key
        {
            return Some(boxes.clone());
        }
        let reply = measure();
        if let Some(boxes) = &reply {
            self.last_delivery = Some((key, boxes.clone()));
        }
        reply
    }
}
