//! Owns answering the documents that a running execution sends, each identical one once.

use super::super::{
    live_snapshots::{
        AnswerTools, SnapshotBoxes, SnapshotRoutes, TextPage, rectangle_frame_limit,
        rectangle_reply, snapshot_boxes,
    },
    probe_context::ProbeContext,
};
use crate::{archive_text::FontSession, expand_image_assets::FilesRead};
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
        if let Some(name) = snapshot["sameTextPage"].as_str() {
            return self.replies.further_text(name, snapshot, self.tools.fonts);
        }
        let mut text_page = None;
        let answer = self.replies.reply(snapshot, self.compact_retry, || {
            if snapshot["rectangle"] == true && snapshot.get("probeTexts").is_some() {
                let (reply, page) = TextPage::of(
                    snapshot,
                    self.context,
                    self.source,
                    self.routes,
                    &mut self.tools,
                    self.options,
                )?;
                text_page = Some(page);
                return Some(reply);
            }
            let laid_out = snapshot_boxes(
                snapshot,
                self.context,
                self.source,
                self.routes,
                &mut self.tools,
                self.options,
                None,
            )?;
            Some(SnapshotBoxes {
                boxes: if snapshot["rectangle"] == true {
                    rectangle_reply(laid_out.boxes, self.reply_paths)?
                } else {
                    laid_out.boxes
                },
                ..laid_out
            })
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
    /// New work is bounded per execution. Cached replies span executions.
    pub(super) round: RectangleWork,
    rectangles: BTreeMap<[u8; 32], Option<Value>>,
    deliveries: BTreeMap<[u8; 32], Value>,
    /// A full probe can prove that a new document name differs only in hidden scripts.
    /// Only that probe authorizes its following small questions to use the original name.
    text_names: BTreeMap<[u8; 32], String>,
    current_probe: Option<(String, String)>,
    text_page: Option<(String, TextPage)>,
    texts: BTreeMap<[u8; 32], Value>,
    shown_scripts: ShownScripts,
    /// The files that the layouts took sizes from. Nothing when two of them saw different ones.
    files: Option<FilesRead>,
    pub(super) compact_documents: bool,
}

#[derive(Default, serde::Serialize)]
pub(super) struct RectangleWork {
    measured: usize,
    refused: usize,
    micros: u128,
}

impl LiveReplies {
    pub(super) fn new() -> Self {
        Self {
            round: RectangleWork::default(),
            rectangles: BTreeMap::new(),
            deliveries: BTreeMap::new(),
            text_names: BTreeMap::new(),
            current_probe: None,
            text_page: None,
            texts: BTreeMap::new(),
            shown_scripts: BTreeMap::new(),
            files: Some(FilesRead::default()),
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
        fonts: &mut FontSession<'_>,
    ) -> Option<Value> {
        let key = DocumentKeys::of(question)?.whole;
        if let Some(answer) = self.texts.get(&key) {
            return Some(answer.clone());
        }

        let name = match &self.current_probe {
            Some((current, first)) if current == name && current != first => {
                let mut original = question.clone();
                original["sameTextPage"] = json!(first);
                let previous = DocumentKeys::of(&original)?.whole;
                if let Some(answer) = self.texts.get(&previous) {
                    return Some(answer.clone());
                }
                first.as_str()
            }
            _ => name,
        };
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
            let probe = snapshot["textPage"]
                .as_str()
                .filter(|_| snapshot["probeTexts"].is_array());
            if let Some(entry) = keys.find(&self.shown_scripts, &self.rectangles) {
                self.current_probe = probe.and_then(|name| {
                    let first = keys.find(&self.shown_scripts, &self.text_names)?;
                    Some((name.to_owned(), first.clone()))
                });
                return entry.clone();
            }
            self.current_probe = None;
            let limit = rectangle_frame_limit(compact_retry, self.compact_documents, compact);
            if self.round.measured >= limit {
                self.round.refused += 1;
                return None;
            }
            self.compact_documents &= compact;
            self.round.measured += 1;
            let start = std::time::Instant::now();
            let mut reply = measure();
            self.round.micros += start.elapsed().as_micros();
            self.remember_files(reply.as_mut());
            let key = keys.of_reply(&mut self.shown_scripts, reply.as_ref());
            let reply = reply.map(|reply| reply.boxes);
            if let Some(name) = probe.filter(|_| reply.is_some()) {
                self.text_names.insert(key, name.to_owned());
            }
            self.rectangles.insert(key, reply.clone());
            return reply;
        }
        if let Some(boxes) = keys.find(&self.shown_scripts, &self.deliveries) {
            return Some(boxes.clone());
        }
        let mut reply = measure()?;
        self.remember_files(Some(&mut reply));
        if self.deliveries.len() < DELIVERIES {
            let key = keys.of_reply(&mut self.shown_scripts, Some(&reply));
            self.deliveries.insert(key, reply.boxes.clone());
        }
        Some(reply.boxes)
    }

    fn remember_files(&mut self, reply: Option<&mut SnapshotBoxes>) {
        if let Some(reply) = reply {
            let read = std::mem::take(&mut reply.files);
            self.files.take_if(|files| !files.add(read));
        }
    }

    /// Whether no picture or font file changed since its layout. The key of a document says
    /// nothing about them.
    pub(super) fn files_are_unchanged(&self) -> bool {
        self.files.as_ref().is_some_and(FilesRead::are_unchanged)
    }

    /// What a document with the same layout was answered. A page that repeats an execution gets
    /// nothing else.
    pub(super) fn known(&self, snapshot: &Value) -> Option<Value> {
        let keys = DocumentKeys::of(snapshot)?;
        if snapshot["sameTextPage"].is_string() {
            return self.texts.get(&keys.whole).cloned();
        }
        if snapshot["rectangle"] == true {
            return keys.find(&self.shown_scripts, &self.rectangles)?.clone();
        }
        keys.find(&self.shown_scripts, &self.deliveries).cloned()
    }
}

/// What a document is found by. Some servers write a new id into a script of each document they
/// send, so the text of a script counts only while the page displays it. The same document without
/// any of these texts has the same styles, so it displays the same scripts.
struct DocumentKeys {
    whole: [u8; 32],
    without_scripts: [u8; 32],
    /// The texts of each script, by its path.
    scripts: BTreeMap<String, Vec<String>>,
    size: usize,
}

/// The scripts that a document displays, by its key without the texts of any.
type ShownScripts = BTreeMap<[u8; 32], BTreeSet<String>>;

impl DocumentKeys {
    fn of(snapshot: &Value) -> Option<Self> {
        let document = serde_json::to_vec(snapshot).ok()?;
        let mut rest = snapshot.clone();
        let scripts = take_scripts(&mut rest["tree"]);
        // The worker names a text page by hashing the entire snapshot, including hidden
        // scripts. Only the layout key of a full probe can use the tree in place of that
        // name. Keep the exact key and the name of every follow-up request intact.
        if !scripts.is_empty()
            && rest["rectangle"] == true
            && rest["probeTexts"].is_array()
            && rest["textPage"].is_string()
            && rest.get("sameTextPage").is_none()
        {
            rest["textPage"] = Value::Null;
        }
        Some(Self {
            whole: Sha256::digest(&document).into(),
            without_scripts: Sha256::digest(serde_json::to_vec(&rest).ok()?).into(),
            scripts,
            size: document.len(),
        })
    }

    fn find<'a, T>(
        &self,
        shown: &ShownScripts,
        answered: &'a BTreeMap<[u8; 32], T>,
    ) -> Option<&'a T> {
        let key = shown.get(&self.without_scripts).map(|it| self.beside(it));
        let found = key.and_then(|key| answered.get(&key));
        found.or_else(|| answered.get(&self.whole))
    }

    /// The key of a document that displays the scripts `shown`.
    fn beside(&self, shown: &BTreeSet<String>) -> [u8; 32] {
        let mut key = Sha256::new_with_prefix(self.without_scripts);
        for text in shown.iter().filter_map(|path| self.scripts.get(path)) {
            key.update(json!(text).to_string());
        }
        key.finalize().into()
    }

    /// The one to keep `reply` by. Without a layout nobody knows which scripts are displayed.
    fn of_reply(&self, shown: &mut ShownScripts, reply: Option<&SnapshotBoxes>) -> [u8; 32] {
        let Some(scripts) = reply.and_then(|reply| reply.shown_scripts.as_ref()) else {
            return self.whole;
        };
        shown.insert(self.without_scripts, scripts.clone());
        self.beside(scripts)
    }
}

/// Replaces every text in a script and returns them. A script without one stays empty: a selector
/// can tell.
fn take_scripts(tree: &mut Value) -> BTreeMap<String, Vec<String>> {
    let mut texts = BTreeMap::<_, Vec<_>>::new();
    let mut waiting = vec![tree];
    while let Some(node) = waiting.pop() {
        let script = (node["tag"] == "script").then(|| node["xpath"].as_str().map(str::to_owned));
        let Some(children) = node.get_mut("children").and_then(Value::as_array_mut) else {
            continue;
        };
        // One without a path keeps its text.
        if let Some(Some(path)) = script {
            for child in children.iter_mut().filter(|child| child["kind"] == "text") {
                if let Some(text) = child["value"].as_str().filter(|text| !text.is_empty()) {
                    texts.entry(path.clone()).or_default().push(text.to_owned());
                    child["value"] = Value::from("script");
                }
            }
        }
        waiting.extend(children);
    }
    texts
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::browserless_expand::test_support::screens_model;

    #[test]
    fn only_a_page_that_is_not_held_is_asked_for_again() {
        let mut fonts = FontSession::executing(std::path::Path::new("unused"));
        let mut replies = LiveReplies::new();
        let question = |text: &str| {
            json!({
                "rectangle": true,
                "targets": ["/html[1]/body[1]/span[1]"],
                "probeTexts": [text],
                "sameTextPage": "page",
                "settledUrl": "http://localhost/chart"
            })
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
        let mut other = question("a");
        other["sameTextPage"] = json!("other");
        assert_eq!(replies.known(&other), None);
        assert_eq!(replies.further_text("other", &other, &mut fonts), None);
        assert_eq!(replies.known(&question("a")), without_size);
        assert_eq!(replies.texts.len(), 2);
        let mut navigated = question("a");
        navigated["settledUrl"] = json!("http://localhost/chart?new");
        assert_eq!(replies.known(&navigated), None);
        assert!(replies.rectangles.is_empty());
        assert!(replies.deliveries.is_empty());
        // The page is still held when no more texts are measured in it.
        for index in 0..FURTHER_TEXTS {
            let answer = replies.further_text("page", &question(&index.to_string()), &mut fonts);
            assert_eq!(answer, without_size);
        }
        assert!(replies.texts.len() > FURTHER_TEXTS);
        replies.text_page = None;
        assert_eq!(replies.known(&question("a")), without_size);
        assert_eq!(
            replies.further_text("page", &question("a"), &mut fonts),
            without_size
        );
    }

    fn laid_out(shown_scripts: &[&str]) -> SnapshotBoxes {
        let paths = shown_scripts.iter().map(|path| (*path).to_owned());
        SnapshotBoxes {
            boxes: json!({"/html[1]": {"width": 40.0}}),
            shown_scripts: Some(paths.collect()),
            files: FilesRead::default(),
        }
    }

    fn page(rectangle: bool, words: &str, script: &str) -> Value {
        let text = |value: &str| json!({"kind": "text", "value": value});
        json!({"rectangle": rectangle, "targets": [], "tree": {
            "kind": "element", "tag": "body", "children": [
                {"kind": "element", "tag": "p", "children": [text(words)]},
                {"kind": "element", "tag": "script", "xpath": "/script[1]", "children": [text(script)]},
                {"kind": "element", "tag": "script", "xpath": "/script[2]", "children": [text("menu")]},
            ],
        }})
    }

    #[test]
    fn only_a_document_with_the_same_layout_gets_the_answer_of_an_earlier_one() {
        let mut replies = LiveReplies::new();
        let answer = Some(laid_out(&[]).boxes);
        for rectangle in [true, false] {
            let page = |words: &str| page(rectangle, words, "");
            assert_eq!(replies.known(&page("a")), None);
            let given = replies.reply(&page("a"), false, || Some(laid_out(&[])));
            assert_eq!(given, answer);
            assert_eq!(replies.known(&page("a")), answer);
            assert_eq!(replies.known(&page("b")), None);
            // One more document does not push the first one out.
            assert!(
                replies
                    .reply(&page("b"), false, || Some(laid_out(&[])))
                    .is_some()
            );
            assert_eq!(replies.known(&page("a")), answer);
        }
    }

    #[test]
    fn the_text_of_a_script_counts_only_while_the_page_displays_it() {
        for rectangle in [true, false] {
            let page = |script: &str| page(rectangle, "a", script);
            for shown in ["/script[1]", "/script[2]"] {
                let shows_it = shown == "/script[1]";
                let mut replies = LiveReplies::new();
                let first = replies.reply(&page("id=1"), false, || Some(laid_out(&[shown])));
                assert_eq!(replies.known(&page("id=1")), first);
                assert_eq!(replies.known(&page("id=2")).is_some(), !shows_it);
                // What the page shows counts beside a new id.
                assert_eq!(replies.known(&self::page(rectangle, "b", "id=2")), None);
                let mut styled = page("id=2");
                styled["tree"]["attributes"] = json!({"style": "font-size: 20px"});
                assert_eq!(replies.known(&styled), None);
                // A selector can tell an empty script from one with a text.
                assert_eq!(replies.known(&page("")), None);
                let mut other = page("id=2");
                other["tree"]["children"][2]["children"][0]["value"] = json!("other menu");
                assert_eq!(replies.known(&other), None);
            }
        }
    }

    #[test]
    fn only_a_matching_full_probe_can_reuse_a_further_text() {
        let mut fonts = FontSession::executing(std::path::Path::new("unused"));
        let mut replies = LiveReplies::new();
        let probe = |id: &str| {
            let mut request = page(true, "Sales", id);
            request["textPage"] = json!(id);
            request["probeTexts"] = json!(["Jan"]);
            request
        };
        let question = |name: &str, text: &str| {
            json!({
                "rectangle": true, "targets": ["/span[1]"], "sameTextPage": name,
                "probeTexts": [text], "settledUrl": "http://localhost/chart"
            })
        };
        let answer = json!({"Feb": {"width": 21}});
        let key = DocumentKeys::of(&question("first", "Feb"))
            .expect("key")
            .whole;
        replies.texts.insert(key, answer.clone());
        let next = question("next", "Feb");
        let ask = |replies: &mut LiveReplies, fonts: &mut FontSession<'_>| {
            replies.further_text("next", &next, fonts)
        };
        replies.reply(&probe("first"), false, || Some(laid_out(&["/script[2]"])));
        assert_eq!(ask(&mut replies, &mut fonts), None);
        replies.reply(&probe("next"), false, || panic!("already measured"));
        assert_eq!(ask(&mut replies, &mut fonts), Some(answer));
        for (field, value) in [
            ("targets", json!(["/span[2]"])),
            ("probeTexts", json!(["Mar"])),
            ("settledUrl", json!("http://localhost/other")),
        ] {
            let mut changed = next.clone();
            changed[field] = value;
            assert_eq!(replies.further_text("next", &changed, &mut fonts), None);
        }
        let mut changed = probe("third");
        changed["stylesheets"] = json!(["span { font-size: 12px }"]);
        replies.reply(&changed, false, || None);
        assert_eq!(ask(&mut replies, &mut fonts), None);
    }

    #[test]
    fn a_full_text_probe_can_repeat_across_hidden_script_changes_only() {
        let probe = |id: &str| {
            let mut request = page(true, "Sales", id);
            request["textPage"] = json!(format!("snapshot-{id}"));
            request["probeTexts"] = json!(["Jan", "December"]);
            request["targets"] = json!(["/span[1]"]);
            request["settledUrl"] = json!("http://localhost/chart");
            request
        };
        let first = probe("load-1");
        let next = probe("load-2");
        let mut replies = LiveReplies::new();
        let answer = replies.reply(&first, false, || Some(laid_out(&["/script[2]"])));
        assert!(answer.is_some());
        assert_eq!(replies.known(&next), answer);
        for (path, value) in [
            ("/tree/children/2/children/0/value", "other menu"),
            ("/tree/children/0/children/0/value", "Costs"),
            ("/targets/0", "/span[2]"),
            ("/probeTexts/0", "July"),
            ("/settledUrl", "http://localhost/other"),
        ] {
            let mut changed = next.clone();
            *changed.pointer_mut(path).expect("probe field") = json!(value);
            assert_eq!(replies.known(&changed), None, "{path}");
        }
        let mut styled = next.clone();
        styled["stylesheets"] = json!(["span { letter-spacing: 10px }"]);
        assert_eq!(replies.known(&styled), None);
        let mut unknown = LiveReplies::new();
        unknown.reply(&first, false, || {
            Some(SnapshotBoxes {
                shown_scripts: None,
                ..laid_out(&[])
            })
        });
        assert_eq!(unknown.known(&first), answer);
        assert_eq!(unknown.known(&next), None);
    }

    #[test]
    fn each_run_has_its_own_number_of_layouts() {
        let mut replies = LiveReplies::new();
        let ask = |replies: &mut LiveReplies, words: String| {
            replies.reply(&page(true, &words, ""), false, || Some(laid_out(&[])))
        };
        for run in ["first", "second"] {
            replies.round = Default::default();
            for number in 0..6 {
                assert!(ask(&mut replies, format!("{run} {number}")).is_some());
            }
            assert_eq!(ask(&mut replies, format!("{run} 6")), None);
            assert_eq!(replies.round.refused, 1);
            // What was laid out before takes nothing away.
            assert!(ask(&mut replies, "first 0".to_owned()).is_some());
        }
    }

    #[test]
    fn a_document_without_a_layout_answers_only_for_itself() {
        let mut replies = LiveReplies::new();
        assert_eq!(
            replies.reply(&page(true, "a", "id=1"), false, || None),
            None
        );
        let other = replies.reply(&page(true, "a", "id=2"), false, || Some(laid_out(&[])));
        assert_eq!(other, Some(laid_out(&[]).boxes));
    }

    #[test]
    fn a_changed_file_makes_the_answers_worthless() {
        let folder = tempfile::tempdir().expect("a folder");
        let font = folder.path().join("a.woff2");
        let reads_the_font = || {
            let mut reply = laid_out(&[]);
            reply.files.remember(font.clone());
            Some(reply)
        };
        for rectangle in [true, false] {
            std::fs::write(&font, "first").expect("a font");
            let mut replies = LiveReplies::new();
            replies.reply(&page(rectangle, "a", ""), false, reads_the_font);
            assert!(replies.files_are_unchanged());
            std::fs::write(&font, "another").expect("a font");
            assert!(!replies.files_are_unchanged());
            // One more layout does not hide what the first one saw.
            replies.reply(&page(rectangle, "b", ""), false, reads_the_font);
            assert!(!replies.files_are_unchanged());
        }
    }
}
