//! Owns answering the documents that a running execution sends, each identical one once.

use super::super::{
    live_snapshots::{
        SnapshotRoutes, TextPage, rectangle_frame_limit, rectangle_reply, snapshot_boxes,
    },
    probe_context::ProbeContext,
};
use crate::archive_text::FontSession;
use dui_core::source_model::SourceModel;
use dui_expand::ExpandOptions;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

/// How many texts of kept pages one expansion measures. A worker asks for at most 256.
const FURTHER_TEXTS: usize = 1024;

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
        if let Some(page) = snapshot["sameTextPage"].as_str() {
            return self.replies.further_text(page, snapshot, self.fonts);
        }
        let mut text_page = None;
        let answer = self.replies.reply(snapshot, self.compact_retry, || {
            if snapshot["rectangle"] == true && snapshot.get("probeTexts").is_some() {
                let (answer, page) = TextPage::of(
                    snapshot,
                    self.context,
                    self.source,
                    self.routes,
                    self.fonts,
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
                self.fonts,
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
    last_delivery: Option<([u8; 32], Value)>,
    /// The last page that a script measured texts in, and what it asked for after the first one.
    text_page: Option<(String, TextPage)>,
    texts: BTreeMap<[u8; 32], Option<Value>>,
    pub(super) compact_documents: bool,
}

impl LiveReplies {
    pub(super) fn new() -> Self {
        Self {
            rectangles: BTreeMap::new(),
            last_delivery: None,
            text_page: None,
            texts: BTreeMap::new(),
            compact_documents: true,
        }
    }

    /// The rectangle of one more text in the page with `name`. The same text in the same page
    /// always has the same one.
    fn further_text(
        &mut self,
        name: &str,
        question: &Value,
        fonts: &mut FontSession<'_>,
    ) -> Option<Value> {
        let key: [u8; 32] = Sha256::digest(serde_json::to_vec(question).ok()?).into();
        if let Some(answer) = self.texts.get(&key) {
            return answer.clone();
        }
        let page = self.text_page.as_ref().filter(|(held, _)| held == name);
        let (_, page) = page.filter(|_| self.texts.len() < FURTHER_TEXTS)?;
        let answer = page.answer(question, fonts);
        self.texts.insert(key, answer.clone());
        answer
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
