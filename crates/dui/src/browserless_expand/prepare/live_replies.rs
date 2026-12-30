//! Owns answering the documents that a running execution sends, each identical one once.

use super::super::{
    live_snapshots::{
        SnapshotBoxes, SnapshotRoutes, rectangle_frame_limit, rectangle_reply, snapshot_boxes,
    },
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
            let laid_out = snapshot_boxes(
                snapshot,
                self.context,
                self.source,
                self.routes,
                self.fonts,
                self.options,
                None,
            )?;
            let is_reply = snapshot["rectangle"] == true && snapshot.get("probeTexts").is_none();
            Some(SnapshotBoxes {
                boxes: if is_reply {
                    rectangle_reply(laid_out.boxes, self.reply_paths)?
                } else {
                    laid_out.boxes
                },
                ..laid_out
            })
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

    /// The boxes for `snapshot`, taken from `measure` when no document with the same layout was
    /// answered.
    pub(super) fn reply(
        &mut self,
        snapshot: &Value,
        compact_retry: bool,
        measure: impl FnOnce() -> Option<SnapshotBoxes>,
    ) -> Option<Value> {
        let keys = DocumentKeys::of(snapshot)?;
        let compact = keys.size <= 524_288;
        if snapshot["rectangle"] == true {
            if let Some(entry) = keys.find(&self.rectangles) {
                return entry.clone();
            }
            let limit = rectangle_frame_limit(compact_retry, self.compact_documents, compact);
            if self.rectangles.len() >= limit {
                return None;
            }
            self.compact_documents &= compact;
            let reply = measure();
            let key = keys.of_reply(reply.as_ref());
            let reply = reply.map(|reply| reply.boxes);
            self.rectangles.insert(key, reply.clone());
            return reply;
        }
        if let Some(boxes) = keys.find(&self.deliveries) {
            return Some(boxes.clone());
        }
        let reply = measure()?;
        if self.deliveries.len() < DELIVERIES {
            let key = keys.of_reply(Some(&reply));
            self.deliveries.insert(key, reply.boxes.clone());
        }
        Some(reply.boxes)
    }

    /// What a document with the same layout was answered. A page that repeats an execution gets
    /// nothing else.
    pub(super) fn known(&self, snapshot: &Value) -> Option<Value> {
        let keys = DocumentKeys::of(snapshot)?;
        if snapshot["rectangle"] == true {
            return keys.find(&self.rectangles)?.clone();
        }
        keys.find(&self.deliveries).cloned()
    }
}

/// What a document is found by. Some servers write a new id into a script of each document they
/// send, so the text of the scripts does not count while the page displays none of them. A
/// document with the same rest has the same styles, so it displays none either.
struct DocumentKeys {
    whole: [u8; 32],
    without_scripts: [u8; 32],
    size: usize,
}

impl DocumentKeys {
    fn of(snapshot: &Value) -> Option<Self> {
        let document = serde_json::to_vec(snapshot).ok()?;
        let whole = Sha256::digest(&document).into();
        let mut rest = snapshot.clone();
        let without_scripts = if leave_out_scripts(&mut rest["tree"]) {
            Sha256::digest(serde_json::to_vec(&rest).ok()?).into()
        } else {
            whole
        };
        Some(Self {
            whole,
            without_scripts,
            size: document.len(),
        })
    }

    fn find<'a, T>(&self, answered: &'a BTreeMap<[u8; 32], T>) -> Option<&'a T> {
        let found = answered.get(&self.without_scripts);
        found.or_else(|| answered.get(&self.whole))
    }

    /// The one to keep `reply` by. Without a layout nobody knows whether a script is displayed.
    fn of_reply(&self, reply: Option<&SnapshotBoxes>) -> [u8; 32] {
        if reply.is_some_and(|reply| !reply.shows_script) {
            self.without_scripts
        } else {
            self.whole
        }
    }
}

/// Replaces every text in a script. A script without one stays empty: a selector can tell.
fn leave_out_scripts(tree: &mut Value) -> bool {
    let mut found = false;
    let mut waiting = vec![(tree, false)];
    while let Some((node, in_script)) = waiting.pop() {
        if in_script && node["kind"] == "text" && node["value"] != "" {
            node["value"] = Value::from("script");
            found = true;
        }
        let is_script = node["tag"] == "script";
        if let Some(children) = node.get_mut("children").and_then(Value::as_array_mut) {
            waiting.extend(children.iter_mut().map(|child| (child, is_script)));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn laid_out(shows_script: bool) -> SnapshotBoxes {
        SnapshotBoxes {
            boxes: json!({"/html[1]": {"width": 40.0}}),
            shows_script,
        }
    }

    fn page(rectangle: bool, words: &str, script: &str) -> Value {
        let text = |value: &str| json!({"kind": "text", "value": value});
        json!({"rectangle": rectangle, "targets": [], "tree": {
            "kind": "element", "tag": "body", "children": [
                {"kind": "element", "tag": "p", "children": [text(words)]},
                {"kind": "element", "tag": "script", "children": [text(script)]},
            ],
        }})
    }

    #[test]
    fn only_a_document_with_the_same_layout_gets_the_answer_of_an_earlier_one() {
        let mut replies = LiveReplies::new();
        let answer = Some(laid_out(false).boxes);
        for rectangle in [true, false] {
            let page = |words: &str| page(rectangle, words, "");
            assert_eq!(replies.known(&page("a")), None);
            let given = replies.reply(&page("a"), false, || Some(laid_out(false)));
            assert_eq!(given, answer);
            assert_eq!(replies.known(&page("a")), answer);
            assert_eq!(replies.known(&page("b")), None);
            // One more document does not push the first one out.
            assert!(
                replies
                    .reply(&page("b"), false, || Some(laid_out(false)))
                    .is_some()
            );
            assert_eq!(replies.known(&page("a")), answer);
        }
    }

    #[test]
    fn the_text_of_a_script_counts_only_while_the_page_displays_it() {
        for rectangle in [true, false] {
            let page = |script: &str| page(rectangle, "a", script);
            for shows_script in [false, true] {
                let mut replies = LiveReplies::new();
                let first = replies.reply(&page("id=1"), false, || Some(laid_out(shows_script)));
                assert_eq!(replies.known(&page("id=1")), first);
                assert_eq!(replies.known(&page("id=2")).is_some(), !shows_script);
                // What the page shows counts beside a new id.
                assert_eq!(replies.known(&self::page(rectangle, "b", "id=2")), None);
                let mut styled = page("id=2");
                styled["tree"]["attributes"] = json!({"style": "font-size: 20px"});
                assert_eq!(replies.known(&styled), None);
                // A selector can tell an empty script from one with a text.
                assert_eq!(replies.known(&page("")), None);
            }
        }
    }

    #[test]
    fn a_document_without_a_layout_answers_only_for_itself() {
        let mut replies = LiveReplies::new();
        assert_eq!(
            replies.reply(&page(true, "a", "id=1"), false, || None),
            None
        );
        let other = replies.reply(&page(true, "a", "id=2"), false, || Some(laid_out(false)));
        assert_eq!(other, Some(laid_out(false).boxes));
    }
}
