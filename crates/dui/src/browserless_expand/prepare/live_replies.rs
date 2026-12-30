//! Owns answering the documents that a running execution sends, each identical one once.

use super::super::{
    live_snapshots::{SnapshotRoutes, rectangle_frame_limit, rectangle_reply, snapshot_boxes},
    probe_context::ProbeContext,
};
use crate::archive_text::FontSession;
use dui_core::source_model::SourceModel;
use dui_expand::ExpandOptions;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

/// How many documents are kept with the sizes that an observer was told.
const DELIVERIES: usize = 16;

/// The layout that answers one execution while it runs.
pub(super) struct LiveLayout<'l, 'm> {
    pub(super) context: &'l ProbeContext,
    pub(super) source: &'l SourceModel,
    pub(super) routes: &'l SnapshotRoutes<'l>,
    pub(super) options: &'l ExpandOptions,
    pub(super) fonts: &'l mut FontSession<'m>,
    pub(super) replies: &'l mut LiveReplies,
    pub(super) compact_retry: bool,
    /// The paths that a rectangle reply may answer.
    pub(super) reply_paths: &'l BTreeSet<String>,
}

impl LiveLayout<'_, '_> {
    pub(super) fn answer(&mut self, snapshot: &Value) -> Option<Value> {
        // Recheck authorization even for an identical cached frame.
        self.routes.resolve(snapshot)?;
        self.replies.reply(snapshot, self.compact_retry, || {
            let boxes = snapshot_boxes(
                snapshot,
                self.context,
                self.source,
                self.routes,
                self.fonts,
                self.options,
                None,
            )?;
            if snapshot["rectangle"] == true && snapshot.get("probeTexts").is_none() {
                rectangle_reply(boxes, self.reply_paths)
            } else {
                Some(boxes)
            }
        })
    }
}

/// A fresh worker still verifies element and registration identity. Only the pure layout
/// result of an identical request (including targets) is reused within one expansion, under
/// the same model, viewport and font session.
pub(super) struct LiveReplies {
    rectangles: BTreeMap<[u8; 32], Option<Value>>,
    deliveries: BTreeMap<[u8; 32], Value>,
    pub(super) compact_documents: bool,
}

impl LiveReplies {
    pub(super) fn new() -> Self {
        Self {
            rectangles: BTreeMap::new(),
            deliveries: BTreeMap::new(),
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
        let (key, size) = document_key(snapshot)?;
        let compact = size <= 524_288;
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
        if let Some(boxes) = self.deliveries.get(&key) {
            return Some(boxes.clone());
        }
        let reply = measure();
        if let Some(boxes) = &reply
            && self.deliveries.len() < DELIVERIES
        {
            self.deliveries.insert(key, boxes.clone());
        }
        reply
    }

    /// What an identical document was answered. A page that repeats an execution gets nothing else.
    pub(super) fn known(&self, snapshot: &Value) -> Option<Value> {
        let (key, _) = document_key(snapshot)?;
        if snapshot["rectangle"] == true {
            return self.rectangles.get(&key)?.clone();
        }
        self.deliveries.get(&key).cloned()
    }
}

fn document_key(snapshot: &Value) -> Option<([u8; 32], usize)> {
    let document = serde_json::to_vec(snapshot).ok()?;
    let size = document.len();
    Some((Sha256::digest(document).into(), size))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_an_identical_document_gets_the_answer_of_an_earlier_one() {
        let mut replies = LiveReplies::new();
        for rectangle in [true, false] {
            let page = |text: &str| json!({"rectangle": rectangle, "tree": text, "targets": []});
            let answer = json!({"/html[1]": {"width": 40.0}});
            assert_eq!(replies.known(&page("a")), None);
            let given = replies.reply(&page("a"), false, || Some(answer.clone()));
            assert_eq!(given.as_ref(), Some(&answer));
            assert_eq!(replies.known(&page("a")), Some(answer));
            assert_eq!(replies.known(&page("b")), None);
            // One more document does not push the first one out.
            assert!(
                replies
                    .reply(&page("b"), false, || Some(json!({})))
                    .is_some()
            );
            assert_eq!(replies.known(&page("a")), given);
        }
    }
}
