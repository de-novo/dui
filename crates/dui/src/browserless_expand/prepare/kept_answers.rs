//! Owns the layout answers that the last execution of a screen agreed with. The next execution,
//! after a save for example, starts with them. One run is then enough where a page that reads its
//! own layout takes two or more: one without answers, and one for each time that they change.
//!
//! The answers are a guess about the new page. They count only when its own layout confirms each
//! of them that it read; otherwise the rounds go on as after any other run.

use super::{
    super::{
        live_snapshots::SnapshotRoutes,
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
use std::{collections::BTreeSet, fs, path::PathBuf, sync::Arc};

mod exploration;
pub(super) use exploration::{first_candidate_run, only_targets};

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
    cache_file::place(FOLDER, &window_key(request, plan)?)
}

/// The answers that an execution starts with, and what its live layouts need beside them.
pub(in super::super) struct StartingAnswers {
    kept: KeptAnswers,
    options: ExpandOptions,
    model_path: PathBuf,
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
        }))
    }

    pub(super) fn measurements(&self) -> &Value {
        &self.kept.measurements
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
        // A search seed is private to the replay observer. Do not install it as
        // layout feedback, even for the independent repetition.
        if super::super::action_replay::exploring(&context.state) {
            let mut probe = context.clone();
            probe.state[super::super::action_replay::BINDING]["targetBoxes"] =
                self.measurements()["boxes"].clone();
            return execute_probe_detailed(&probe, source, component, None, input_provenance, None);
        }
        let unusable = |error: String| {
            ProbeFailure::without_output(format!("execution-input-missing: {error}"))
        };
        let folder = tempfile::tempdir().map_err(|error| unusable(error.to_string()))?;
        let file = folder.path().join("measurements.json");
        let bytes =
            serde_json::to_vec(self.measurements()).map_err(|error| unusable(error.to_string()))?;
        fs::write(&file, bytes).map_err(|error| unusable(error.to_string()))?;
        let routes = SnapshotRoutes {
            request: &context.base_url,
            source: (component, context.proof_url()),
            // No run of the new page has proven another address yet.
            destination: None,
        };
        let mut layout = LiveLayout {
            context,
            source,
            routes: &routes,
            options: &self.options,
            fonts: &mut FontSession::executing(&self.model_path),
            replies: &mut LiveReplies::new(),
            compact_retry: self.measurements()["compactFeedback"] == true,
            reply_paths: &self.kept.reply_paths,
        };
        execute_probe_detailed(
            context,
            source,
            component,
            Some(file),
            input_provenance,
            Some(&mut |snapshot: &Value| layout.answer(snapshot)),
        )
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
        && refuted_answer(Some(told), reads, lookups, now).is_none()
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
    rows.filter(|lookup| lookup["disconnected"] != true)
        .filter_map(|lookup| lookup["settledXpath"].as_str())
}

/// The places of the elements that were somewhere else when the page asked for them.
fn moved_paths(lookups: &Value) -> impl Iterator<Item = &str> {
    let rows = lookups.as_array().into_iter().flatten();
    rows.filter(|lookup| lookup["xpath"] != lookup["settledXpath"])
        .filter_map(|lookup| lookup["settledXpath"].as_str())
}

/// How far down the boxes reach, as the worker reckons it for observers.
fn page_extent(boxes: &Value) -> f64 {
    let boxes = boxes
        .as_object()
        .into_iter()
        .flat_map(|boxes| boxes.values())
        .map(|entry| match &entry["afterFrame"] {
            Value::Object(_) => &entry["afterFrame"],
            _ => entry,
        });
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
    fn a_target_that_moves_or_resizes_invalidates_the_seed() {
        let reads = json!({"count":1, "lookupCount":1, "truncated":0, "reads":[
            {"api":"getBoundingClientRect","xpath":PATH,"lookupIndex":0,"status":"known","replayProbe":true}
        ]});
        let before = told(json!({"x":12,"width":42}));
        let confirms_target = |x, width| {
            confirms(
                &before,
                &reads,
                &lookups(PATH),
                &json!({PATH:{"x":x,"width":width}}),
            )
        };
        assert!(confirms_target(12, 42));
        assert!(!confirms_target(13, 42));
        assert!(!confirms_target(12, 43));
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
    fn a_box_of_the_drawn_page_confirms_only_the_same_one() {
        let entry = |height: f64| json!({"afterFrame": {"y": 0.0, "height": height}});
        let api = "IntersectionObserver";
        assert!(holds(api, entry(700.0), entry(700.0)));
        assert!(!holds(api, entry(700.0), entry(300.0)));
        assert!(!holds(
            api,
            entry(700.0),
            json!({"y": 0.0, "height": 700.0})
        ));
        assert_eq!(page_extent(&json!({PATH: entry(700.0)})), 700.0);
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
