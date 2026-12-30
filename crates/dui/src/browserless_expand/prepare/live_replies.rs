//! Owns answering the documents that a running execution sends, each identical one once.

use super::super::{
    live_snapshots::{
        AnswerTools, SnapshotRoutes, TextPage, rectangle_frame_limit, rectangle_reply,
        snapshot_boxes,
    },
    probe_context::ProbeContext,
};
use dui_core::source_model::SourceModel;
use dui_expand::ExpandOptions;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

/// How many texts of kept pages one expansion measures. A worker asks for at most 256.
const FURTHER_TEXTS: usize = 1024;
/// How many documents are kept with the sizes that an observer was told.
const DELIVERIES: usize = 16;

/// The layout that answers one execution while it runs.
pub(super) struct LiveLayout<'l, 'm> {
    pub(super) context: &'l ProbeContext,
    pub(super) source: &'l SourceModel,
    pub(super) routes: &'l SnapshotRoutes<'l>,
    pub(super) options: &'l ExpandOptions,
    pub(super) tools: AnswerTools<'l, 'm>,
    pub(super) replies: &'l mut LiveReplies,
    pub(super) compact_retry: bool,
    /// The paths that a rectangle reply may answer.
    pub(super) reply_paths: &'l BTreeSet<String>,
}

impl LiveLayout<'_, '_> {
    pub(super) fn answer(&mut self, snapshot: &Value) -> Option<Value> {
        // Recheck authorization even for an identical cached frame.
        self.routes.resolve(snapshot)?;
        if let Some(page) = snapshot["sameTextPage"].as_str() {
            return self.replies.further_text(page, snapshot, self.tools.fonts);
        }
        let mut text_page = None;
        let answer = self.replies.reply(snapshot, self.compact_retry, || {
            if snapshot["rectangle"] == true && snapshot.get("probeTexts").is_some() {
                let (answer, page) = TextPage::of(
                    snapshot,
                    self.context,
                    self.source,
                    self.routes,
                    &mut self.tools,
                    self.options,
                )?;
                text_page = Some(page);
                return Some(answer);
            }
            let boxes = snapshot_boxes(
                snapshot,
                self.context,
                self.source,
                self.routes,
                &mut self.tools,
                self.options,
                None,
            )?;
            if snapshot["rectangle"] == true {
                rectangle_reply(boxes, self.reply_paths)
            } else {
                Some(boxes)
            }
        });
        if let (Some(page), Some(name)) = (text_page, snapshot["textPage"].as_str()) {
            self.replies.text_page = Some((name.to_owned(), page));
        }
        answer
    }
}

/// A fresh worker still verifies element and registration identity. Only the pure layout
/// result of an identical request (including targets) is reused within one expansion, under
/// the same model, viewport and font session.
pub(super) struct LiveReplies {
    rectangles: BTreeMap<[u8; 32], Option<Value>>,
    deliveries: BTreeMap<[u8; 32], Value>,
    /// The last page that a script measured texts in, and what it asked for after the first one.
    text_page: Option<(String, TextPage)>,
    texts: BTreeMap<[u8; 32], Value>,
    pub(super) compact_documents: bool,
}

impl LiveReplies {
    pub(super) fn new() -> Self {
        Self {
            rectangles: BTreeMap::new(),
            deliveries: BTreeMap::new(),
            text_page: None,
            texts: BTreeMap::new(),
            compact_documents: true,
        }
    }

    /// The rectangle of one more text in the page with `name`. The same text in the same page
    /// always has the same one. `None` says only that this page is not held, so that the
    /// worker sends it again. A text without a size gets an answer without rectangles.
    fn further_text(
        &mut self,
        name: &str,
        question: &Value,
        fonts: &mut crate::archive_text::FontSession<'_>,
    ) -> Option<Value> {
        let (key, _) = document_key(question)?;
        if let Some(answer) = self.texts.get(&key) {
            return Some(answer.clone());
        }
        let (_, page) = self.text_page.as_ref().filter(|(held, _)| held == name)?;
        let measured = if self.texts.len() < FURTHER_TEXTS {
            page.answer(question, fonts)
        } else {
            None
        };
        let answer = measured.unwrap_or_else(|| json!({}));
        self.texts.insert(key, answer.clone());
        Some(answer)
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
        if snapshot["sameTextPage"].is_string() {
            return self.texts.get(&key).cloned();
        }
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
    use crate::{archive_text::FontSession, browserless_expand::test_support::screens_model};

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

    #[test]
    fn only_a_page_that_is_not_held_is_asked_for_again() {
        let mut fonts = FontSession::executing(std::path::Path::new("unused"));
        let mut replies = LiveReplies::new();
        let question = |text: &str| {
            json!({"targets": ["/html[1]/body[1]/span[1]"], "probeTexts": [text],
                "sameTextPage": "page"})
        };
        assert_eq!(
            replies.further_text("page", &question("a"), &mut fonts),
            None
        );
        // No text of this page has a size, since it has no such element.
        let page = TextPage::without_sizes(screens_model(&[]));
        replies.text_page = Some(("page".to_owned(), page));
        let without_size = Some(json!({}));
        for text in ["a", "b", "a"] {
            let answer = replies.further_text("page", &question(text), &mut fonts);
            assert_eq!(answer, without_size);
            // A page that repeats the run is told the same.
            assert_eq!(replies.known(&question(text)), without_size);
        }
        assert_eq!(replies.texts.len(), 2);
        assert_eq!(
            replies.further_text("other", &question("c"), &mut fonts),
            None
        );
        // The page is still held when no more texts are measured in it.
        for index in 0..FURTHER_TEXTS {
            let answer = replies.further_text("page", &question(&index.to_string()), &mut fonts);
            assert_eq!(answer, without_size);
        }
        assert!(replies.texts.len() > FURTHER_TEXTS);
    }
}
