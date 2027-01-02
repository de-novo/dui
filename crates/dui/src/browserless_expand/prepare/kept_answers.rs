//! Owns the layout answers that the last execution of a screen agreed with. The next execution,
//! after a save for example, starts with them. One run is then enough where a page that reads its
//! own layout takes two or more: one without answers, and one for each time that they change.
//!
//! The answers are a guess about the new page. They count only when its own layout confirms each
//! of them that it read; otherwise the rounds go on as after any other run.

use super::{
    super::{
        live_snapshots::{AnswerTools, AnsweredPages, SnapshotRoutes},
        probe::execute_probe_detailed,
        probe_context::{ProbeContext, ProbeFailure},
        request::PrepareModelRequest,
    },
    answers::refuted_answer,
    cache_file,
    first_run::layout_options,
    live_replies::{LiveLayout, LiveReplies},
    more_questions,
    opening::window_key,
    plan::ExecutionPlan,
};
use crate::archive_text::FontSession;
use dui_core::source_model::SourceModel;
use dui_expand::ExpandOptions;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::BTreeSet,
    fs,
    path::PathBuf,
    sync::{Arc, Mutex, PoisonError},
};

mod exploration;
pub(super) use exploration::{first_candidate_run, targets_are_measured};

/// Changes when the meaning of an entry does.
const FOLDER: &str = "layout-answers/v1";
/// The reads that only the box of their own element answers, and for the first ones only the
/// part of it that has their name.
const OF_ONE_BOX: [&str; 15] = [
    "clientWidth",
    "clientHeight",
    "offsetWidth",
    "offsetHeight",
    "offsetLeft",
    "offsetTop",
    "scrollWidth",
    "scrollHeight",
    "ResizeObserver",
    "getBoundingClientRect",
    "getClientRects",
    "IntersectionObserver",
    "lazy-image",
    "scrollTo",
    "scrollBy",
];
/// What decides how the worker reads a box, whichever part of it is asked for.
const KIND: [&str; 7] = [
    "hidden",
    "inline",
    "sizeOnly",
    "rectSize",
    "scrollFlow",
    "visualRectRequired",
    "insideScrollport",
];

#[derive(Deserialize, Serialize)]
pub(super) struct KeptAnswers {
    /// The measurements as an execution takes them.
    measurements: Value,
    /// The paths that a live rectangle reply may answer.
    reply_paths: BTreeSet<String>,
}

impl KeptAnswers {
    /// The answers that the run with `reads` agreed with; nothing for one that asked nothing.
    pub(super) fn of(
        mut measurements: Value,
        reply_paths: BTreeSet<String>,
        reads: &Value,
    ) -> Option<Self> {
        // A rectangle that is still to be sampled is a question and no answer.
        let is_open = measurements
            .get("readTime")
            .is_some_and(|sample| sample.get("box").is_none());
        if is_open || reads["count"].as_u64().unwrap_or(0) == 0 {
            return None;
        }
        // Only the reports of this execution name them.
        for part in ["unresolved", "fontAdvances", "counts"] {
            measurements.as_object_mut()?.remove(part);
        }
        Some(Self {
            measurements,
            reply_paths,
        })
    }
}

/// Keeps `answers` for the next execution of the request at `place`, or drops what is there.
pub(super) fn keep(place: &PathBuf, answers: Option<&KeptAnswers>) {
    match answers {
        Some(answers) => cache_file::write(place, answers),
        None => cache_file::remove(place),
    }
}

/// The place of the answers for a request. They hold for one size of the window.
pub(super) fn place(request: &PrepareModelRequest<'_>, plan: &ExecutionPlan) -> Option<PathBuf> {
    let key = answers_key(window_key(request, plan)?, env!("DUI_VERSION"));
    cache_file::place(FOLDER, &key)
}

fn answers_key(mut window: Value, build: &str) -> Value {
    window["dui"] = Value::from(build);
    window
}

/// The answers that an execution starts with, and what its live layouts need beside them.
pub(in super::super) struct StartingAnswers {
    kept: KeptAnswers,
    options: ExpandOptions,
    model_path: PathBuf,
    /// What the live layouts of the last execution answered.
    replies: Mutex<Option<LiveReplies>>,
}

impl StartingAnswers {
    pub(super) fn read(
        request: &PrepareModelRequest<'_>,
        plan: &ExecutionPlan,
    ) -> Option<Arc<Self>> {
        let options = request.expand_options?;
        Some(Arc::new(Self {
            kept: cache_file::read(&place(request, plan)?)?,
            options: layout_options(options, &plan.context, plan.color_scheme),
            model_path: request.model_path.to_owned(),
            replies: Mutex::default(),
        }))
    }

    pub(super) fn measurements(&self) -> &Value {
        &self.kept.measurements
    }

    pub(super) fn take_replies(&self) -> Option<LiveReplies> {
        self.replies
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }

    pub(super) fn reply_paths(&self) -> &BTreeSet<String> {
        &self.kept.reply_paths
    }

    /// Runs the document of `context` with the answers.
    pub(in super::super) fn execute(
        &self,
        context: &ProbeContext,
        source: &SourceModel,
        component: &str,
        input_provenance: &str,
    ) -> Result<(Value, SourceModel), ProbeFailure> {
        let routes = SnapshotRoutes {
            request: &context.base_url,
            source: (component, context.proof_url()),
            // No run of the new page has proven another address yet.
            destination: None,
        };
        let mut replies = LiveReplies::new();
        let mut layout = LiveLayout {
            context,
            source,
            routes: &routes,
            options: &self.options,
            tools: AnswerTools {
                fonts: &mut FontSession::executing(&self.model_path),
                pages: &mut AnsweredPages::default(),
            },
            replies: &mut replies,
            compact_retry: self.measurements()["compactFeedback"] == true,
            reply_paths: &self.kept.reply_paths,
        };
        let unusable = |error: String| {
            ProbeFailure::without_output(format!("execution-input-missing: {error}"))
        };
        let folder = tempfile::tempdir().map_err(|error| unusable(error.to_string()))?;
        let file = folder.path().join("measurements.json");
        let bytes =
            serde_json::to_vec(self.measurements()).map_err(|error| unusable(error.to_string()))?;
        fs::write(&file, bytes).map_err(|error| unusable(error.to_string()))?;
        let result = execute_probe_detailed(
            context,
            source,
            component,
            Some(file),
            input_provenance,
            Some(&mut |snapshot: &Value| layout.answer(snapshot)),
        );
        *self.replies.lock().unwrap_or_else(PoisonError::into_inner) = Some(replies);
        result
    }

    /// Whether the page that started with the answers read none that `now`, the boxes of its own
    /// layout, contradicts.
    pub(super) fn are_confirmed(&self, reads: &Value, lookups: &Value, now: &Value) -> bool {
        confirms(self.measurements(), reads, lookups, now)
    }
}

/// Whether another run that is told `now` would read what this one, which was told `told`, did.
pub(super) fn confirms(told: &Value, reads: &Value, lookups: &Value, now: &Value) -> bool {
    let same = same_questions(&told["lookups"], lookups);
    if !same && !more_questions::are_answered(told, reads, lookups, now) {
        return false;
    }
    if same && told["boxes"] == *now {
        return true;
    }
    if reads["truncated"].as_u64() != Some(0) {
        return false;
    }
    let rows = || reads["reads"].as_array().into_iter().flatten();
    let asked = |api: &str| rows().any(|read| read["api"] == api);
    let of_one_box = rows()
        .filter(|read| read["status"] != "deterministic")
        .all(|read| {
            read["api"]
                .as_str()
                .is_some_and(|api| OF_ONE_BOX.contains(&api))
        });
    let boxes = |parts: Option<&[&str]>| {
        settled_paths(lookups).all(|path| {
            let (told, now) = (&told["boxes"][path], &now[path]);
            parts.map_or_else(
                || told == now,
                |parts| parts.iter().all(|part| told[*part] == now[*part]),
            )
        })
    };
    of_one_box
        && boxes(Some(&KIND))
        // The limits of a scroll are made of several parts.
        && (!(asked("scrollTo") || asked("scrollBy")) || boxes(None))
        // The page is scrolled through as far as it goes for whoever observes intersections.
        && (!(asked("IntersectionObserver") || asked("lazy-image"))
            || page_extent(&told["boxes"]) == page_extent(now))
        // The reads name the box of an element by its path at that moment.
        && moved_paths(lookups).all(|path| told["boxes"][path] == now[path])
        && refuted_answer(Some(told), &without_measured_texts(reads, lookups), lookups, now).is_none()
}

/// The reads without those of an element that was asked for nothing but the sizes of its texts.
/// Its last box is that of its last text and contradicts none of them.
fn without_measured_texts(reads: &Value, lookups: &Value) -> Value {
    let rows = || lookups.as_array().into_iter().flatten();
    let paths = |texts: bool| {
        let rows = rows().filter(move |row| more_questions::is_measured_text(row) == texts);
        rows.filter_map(|row| row["xpath"].as_str())
            .collect::<BTreeSet<_>>()
    };
    let (texts, others) = (paths(true), paths(false));
    let is_text = |read: &Value| {
        let path = read["xpath"].as_str();
        read["readTime"] == true
            && path.is_some_and(|path| texts.contains(path) && !others.contains(path))
    };
    let list = reads["reads"].as_array().into_iter().flatten();
    let mut kept = reads.clone();
    kept["reads"] = list.filter(|read| !is_text(read)).cloned().collect();
    kept
}

/// Whether two runs asked for the same elements in the same order, and each ended up in the same
/// place. What a live layout answered in between is no guess and may differ.
fn same_questions(before: &Value, after: &Value) -> bool {
    const IDENTITY: [&str; 4] = ["xpath", "settledXpath", "registration", "disconnected"];
    let (Some(before), Some(after)) = (before.as_array(), after.as_array()) else {
        return false;
    };
    let mut pairs = before.iter().zip(after);
    before.len() == after.len()
        && pairs.all(|(before, after)| IDENTITY.iter().all(|part| before[*part] == after[*part]))
}

fn settled_paths(lookups: &Value) -> impl Iterator<Item = &str> {
    let rows = lookups.as_array().into_iter().flatten();
    rows.filter(|row| row["disconnected"] != true && !more_questions::is_measured_text(row))
        .filter_map(|lookup| lookup["settledXpath"].as_str())
}

/// The places of the elements that were somewhere else when the page asked for them.
fn moved_paths(lookups: &Value) -> impl Iterator<Item = &str> {
    let rows = lookups.as_array().into_iter().flatten();
    rows.filter(|lookup| lookup["xpath"] != lookup["settledXpath"])
        .filter_map(|lookup| lookup["settledXpath"].as_str())
}

/// How far down the boxes reach, as the worker reckons it.
fn page_extent(boxes: &Value) -> f64 {
    let boxes = boxes
        .as_object()
        .into_iter()
        .flat_map(|boxes| boxes.values());
    boxes
        .filter(|entry| entry["hidden"] != true && entry["insideScrollport"] != true)
        .filter_map(|entry| Some(entry["y"].as_f64()? + entry["height"].as_f64()?))
        .fold(0.0, f64::max)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const PATH: &str = "/html[1]/p[1]";

    fn told(entry: Value) -> Value {
        json!({"boxes": {PATH: entry}, "lookups": lookups(PATH)})
    }

    fn lookups(settled: &str) -> Value {
        json!([{"xpath": PATH, "settledXpath": settled}])
    }

    fn read(api: &str) -> Value {
        json!({"count": 1, "truncated": 0, "reads": [
            {"api": api, "xpath": PATH, "status": "known", "lookupIndex": 0},
        ]})
    }

    fn holds(api: &str, before: Value, now: Value) -> bool {
        confirms(
            &told(before),
            &read(api),
            &lookups(PATH),
            &json!({PATH: now}),
        )
    }

    #[test]
    fn the_size_of_a_text_is_contradicted_by_no_later_text_of_its_element() {
        let ruler = "/html[1]/span[1]";
        let box_of = |width: f64| json!({"x": 0.0, "width": width});
        let text = json!({"xpath": ruler, "settledXpath": ruler, "textRun": ["a", 0, 0, 5, 9]});
        let told = json!({"boxes": {PATH: box_of(40.0)}, "lookups": lookups(PATH)});
        let mut reads = read("getBoundingClientRect");
        let asked = json!({"api": "getBoundingClientRect", "xpath": ruler, "status": "known",
            "readTime": true, "settledXpath": ruler});
        reads["reads"].as_array_mut().expect("reads").push(asked);
        let holds = |rows: &[&Value], width: f64| {
            let rows: Vec<_> = [&lookups(PATH)[0]]
                .iter()
                .chain(rows)
                .copied()
                .cloned()
                .collect();
            let mut reads = reads.clone();
            reads["lookupCount"] = json!(rows.len());
            let now = json!({PATH: box_of(width), ruler: box_of(7.0)});
            confirms(&told, &reads, &json!(rows), &now)
        };
        assert!(holds(&[&text], 40.0));
        assert!(!holds(&[&text], 41.0), "the box beside the texts changed");
        let plain = json!({"xpath": ruler, "settledXpath": ruler});
        assert!(!holds(&[&text, &plain], 40.0), "something else asked too");
        let mut open = text.clone();
        open["textRun"] = json!([1, null, null, null, null]);
        assert!(!holds(&[&open], 40.0), "nobody answered");
    }

    #[test]
    fn a_read_confirms_only_the_part_of_the_box_that_it_asked_for() {
        let entry = |x: f64, width: f64| json!({"x": x, "clientWidth": width});
        assert!(holds("clientWidth", entry(0.0, 40.0), entry(9.0, 40.0)));
        assert!(!holds("clientWidth", entry(0.0, 40.0), entry(0.0, 41.0)));
        assert!(!holds(
            "getBoundingClientRect",
            entry(0.0, 40.0),
            entry(9.0, 40.0)
        ));
    }

    #[test]
    fn a_box_that_is_read_in_another_way_confirms_nothing() {
        let part = json!({"clientWidth": 40.0, "sizeOnly": true});
        assert!(!holds("clientWidth", json!({"clientWidth": 40.0}), part));
    }

    #[test]
    fn a_read_that_the_whole_page_answers_needs_the_same_page() {
        let entry = |x: f64| json!({"x": x, "clientWidth": 40.0});
        assert!(holds("innerText", entry(0.0), entry(0.0)));
        assert!(!holds("innerText", entry(0.0), entry(9.0)));
        // A scroll takes its limits from the whole box.
        assert!(!holds("scrollTo", entry(0.0), entry(9.0)));
        let high = |height: f64| json!({"y": 0.0, "height": height});
        let boxes = |height: f64| json!({PATH: {"y": 0.0}, "/html[1]/p[2]": high(height)});
        let seen = |now: f64| {
            let told = json!({"boxes": boxes(500.0), "lookups": lookups(PATH)});
            confirms(
                &told,
                &read("IntersectionObserver"),
                &lookups(PATH),
                &boxes(now),
            )
        };
        assert!(seen(500.0));
        assert!(!seen(900.0));
    }

    #[test]
    fn other_questions_confirm_nothing() {
        let entry = json!({"clientWidth": 40.0});
        let now = json!({PATH: entry});
        let elsewhere = lookups("/html[1]/p[2]");
        assert!(!confirms(
            &told(entry),
            &read("clientWidth"),
            &elsewhere,
            &now
        ));
    }

    #[test]
    fn the_box_of_an_element_that_moved_has_to_be_the_same() {
        let elsewhere = "/html[1]/p[2]";
        let told =
            json!({"boxes": {elsewhere: {"clientWidth": 40.0}}, "lookups": lookups(elsewhere)});
        let now = |width: f64| json!({elsewhere: {"x": 9.0, "clientWidth": width}});
        let holds = |now: &Value| confirms(&told, &read("clientWidth"), &lookups(elsewhere), now);
        assert!(!holds(&now(41.0)));
        assert!(!holds(&now(40.0)));
        assert!(holds(&told["boxes"]));
    }

    #[test]
    fn the_same_window_has_separate_answers_for_each_build() {
        let window = json!({"window":[1440,920],"project":"example"});
        let first = answers_key(window.clone(), "0.0.1-dev+aaaa");
        let next = answers_key(window.clone(), "0.0.1-dev+bbbb");
        assert_ne!(first, next);
        assert_ne!(first, window);
        assert_eq!(first["window"], window["window"]);
        assert_eq!(first, answers_key(window, "0.0.1-dev+aaaa"));
    }

    #[test]
    fn only_answers_are_kept() {
        let kept = |measurements: Value, reads: &Value| {
            KeptAnswers::of(measurements, BTreeSet::new(), reads).map(|kept| kept.measurements)
        };
        let reads = read("clientWidth");
        assert_eq!(kept(json!({}), &json!({"count": 0})), None);
        assert_eq!(kept(json!({"readTime": {"index": 1}}), &reads), None);
        let sampled = json!({"boxes": {}, "readTime": {"index": 1, "box": {}}});
        let mut reported = sampled.clone();
        reported["counts"] = json!({"known": 1});
        assert_eq!(kept(reported, &reads), Some(sampled));
    }
}
