//! Owns which geometry the next execution is asked to report or is given an answer for.

use super::{
    super::measurement_reads::{
        answers_no_read, repeated_transient_sizes, schedule_lost_intersections,
        schedule_moved_intersections, schedule_moved_metrics,
    },
    first_run::RecoveredReads,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

const DOCUMENT_ELEMENT: &str = "/html[1]";
const SCHEDULE_LIMIT: usize = 256;
/// The parts of the feedback that `describe` writes.
const SCHEDULED: [&str; 7] = [
    "compactFeedback",
    "readTime",
    "rectanglePaths",
    "movedMetrics",
    "movedIntersections",
    "probeTexts",
    "probePaths",
];

/// One round's reads with the boxes layout answered for them.
pub(super) struct MeasuredRound<'a> {
    pub(super) reads: &'a Value,
    pub(super) boxes: &'a Value,
    pub(super) lookups: &'a Value,
    pub(super) settled: bool,
    pub(super) first: bool,
    pub(super) last: bool,
}

pub(super) struct MeasurementSchedule {
    rectangles: BTreeSet<String>,
    moved_metrics: BTreeSet<String>,
    moved_intersections: BTreeSet<String>,
    probe_texts: BTreeSet<String>,
    probe_paths: BTreeSet<String>,
    /// The rectangle of one read, first as a request and then with its measured box.
    pub(super) read_time: Option<Value>,
    pub(super) compact_retry: bool,
}

impl MeasurementSchedule {
    pub(super) fn new(recovered: &RecoveredReads) -> Self {
        let moved_metrics: BTreeSet<String> = recovered
            .sizes
            .iter()
            .map(|(path, _)| path.clone())
            .collect();
        let mut rectangles = recovered.rectangles.clone();
        rectangles.extend(moved_metrics.iter().cloned());
        Self {
            rectangles,
            moved_metrics,
            moved_intersections: BTreeSet::new(),
            probe_texts: BTreeSet::new(),
            probe_paths: BTreeSet::new(),
            read_time: None,
            compact_retry: false,
        }
    }

    /// The schedule as `describe` wrote it into the measurements of an earlier execution.
    pub(super) fn resuming(measurements: &Value) -> Self {
        let paths = |name: &str| {
            let mut paths = BTreeSet::new();
            collect_samples(&mut paths, &measurements[name]);
            paths
        };
        Self {
            rectangles: paths("rectanglePaths"),
            moved_metrics: paths("movedMetrics"),
            moved_intersections: paths("movedIntersections"),
            probe_texts: paths("probeTexts"),
            probe_paths: paths("probePaths"),
            read_time: measurements.get("readTime").cloned(),
            compact_retry: measurements["compactFeedback"] == true,
        }
    }

    pub(super) fn has_rectangles(&self) -> bool {
        !self.rectangles.is_empty()
    }

    pub(super) fn wants_read_time_sample(&self) -> bool {
        self.read_time
            .as_ref()
            .is_some_and(|request| request.get("box").is_none())
    }

    /// The paths a live rectangle reply may answer.
    pub(super) fn reply_paths(&self, width_only: BTreeSet<String>) -> BTreeSet<String> {
        let mut paths = self.rectangles.clone();
        paths.extend(width_only);
        paths
    }

    /// Adds every target this round shows to be missing, and says whether another execution
    /// can therefore report something new. `text_probes` are the samples of this execution.
    pub(super) fn extend(&mut self, round: &MeasuredRound<'_>, text_probes: Option<Value>) -> bool {
        let scheduled_before = self.moved_metrics.len() + self.moved_intersections.len();
        if round.settled && !round.last {
            self.add_moved_targets(round);
        }
        let probes_before = (self.probe_paths.len(), self.probe_texts.len());
        if let Some(samples) = text_probes {
            collect_samples(&mut self.probe_texts, &samples["texts"]);
            collect_samples(&mut self.probe_paths, &samples["paths"]);
        }
        (round.first && !self.rectangles.is_empty())
            || scheduled_before != self.moved_metrics.len() + self.moved_intersections.len()
            || (self.probe_paths.len(), self.probe_texts.len()) != probes_before
    }

    /// Root scroll reads need a current document even when the root stays at the same path.
    /// The sample can fill before the first read.
    pub(super) fn add_viewport_scroll(&mut self, round: &MeasuredRound<'_>) -> bool {
        let reads = &round.reads["viewportScrollReads"];
        round.settled
            && [
                ("width", "viewportScrollWidth"),
                ("height", "viewportScrollHeight"),
            ]
            .iter()
            .any(|&(axis, field)| {
                reads[axis].as_u64().is_some_and(|count| count > 0)
                    && round.boxes[DOCUMENT_ELEMENT][field].is_number()
            })
            && self.rectangles.insert(DOCUMENT_ELEMENT.to_owned())
    }

    /// Schedules missing geometry only for actual rectangle reads whose targets moved or
    /// vanished. A settled sibling is never evidence.
    pub(super) fn add_moved_rectangles(&mut self, round: &MeasuredRound<'_>) {
        if !round.first || !round.settled {
            return;
        }
        for read in round.reads["reads"].as_array().into_iter().flatten() {
            if matches!(
                read["api"].as_str(),
                Some("getBoundingClientRect" | "getClientRects")
            ) && read["status"] == "unknown"
                && let Some(path) = read["xpath"].as_str()
                && let Some(settled) = read.get("settledXpath")
                && settled != path
                && settled
                    .as_str()
                    .is_none_or(|path| answers_no_read(round.boxes.get(path)))
            {
                self.rectangles.insert(path.to_owned());
            }
        }
    }

    /// Paths with width-only evidence. That cannot answer rectangle reads, so they stay in
    /// the live reply without scheduling unrelated rectangle captures.
    pub(super) fn width_only_paths(&mut self, round: &MeasuredRound<'_>) -> BTreeSet<String> {
        let mut paths = BTreeSet::new();
        let mut reads = 0;
        for read in round.reads["reads"].as_array().into_iter().flatten() {
            if paths.len() + self.rectangles.len() >= SCHEDULE_LIMIT {
                break;
            }
            if read["api"] == "clientWidth"
                && read["status"] == "unknown"
                && let Some(path) = read["xpath"].as_str()
                && path.len() <= 512
                && round.boxes[path]["sizeOnly"] == true
                && round.boxes[path]["clientWidth"].is_number()
            {
                paths.insert(path.to_owned());
                reads += 1;
            }
        }
        // Live DOM mutations can exceed the ordinary six frames. Only
        // compact documents qualify for the existing bounded retry.
        self.compact_retry |= reads > 6;
        paths
    }

    fn add_moved_targets(&mut self, round: &MeasuredRound<'_>) {
        schedule_moved_metrics(&mut self.moved_metrics, round.reads, round.boxes);
        self.rectangles.extend(self.moved_metrics.iter().cloned());
        schedule_moved_intersections(&mut self.moved_intersections, round.lookups, round.boxes);
        schedule_lost_intersections(&mut self.moved_intersections, round.reads, round.boxes);
        if !self.moved_intersections.is_empty() {
            self.rectangles.insert(DOCUMENT_ELEMENT.to_owned());
            self.rectangles
                .extend(self.moved_intersections.iter().cloned());
        }
    }

    /// A non-finite write can invalidate every later measurement. It schedules more work
    /// only. Answers still require live layout.
    pub(super) fn note_unstable_reads(&mut self, reads: &Value) {
        self.compact_retry |= repeated_transient_sizes(reads, &self.moved_metrics)
            || reads
                .pointer("/nonFiniteDimensions/writes")
                .and_then(Value::as_array)
                .is_some_and(|writes| {
                    writes.iter().any(|write| {
                        write["precedingNonFiniteRead"]
                            .as_u64()
                            .is_some_and(|index| index > 0)
                    })
                });
    }

    /// Whether an execution that got `measurements` already followed this very schedule.
    pub(super) fn is_described_in(&self, measurements: &Value, compact_documents: bool) -> bool {
        let mut schedule = json!({});
        self.describe(&mut schedule, compact_documents);
        SCHEDULED
            .iter()
            .all(|part| schedule[*part] == measurements[*part])
    }

    /// Writes the schedule into the feedback the next execution receives.
    pub(super) fn describe(&self, feedback: &mut Value, compact_documents: bool) {
        if self.compact_retry && compact_documents {
            feedback["compactFeedback"] = json!(true);
        }
        if let Some(request) = &self.read_time {
            feedback["readTime"] = request.clone();
        }
        if !self.rectangles.is_empty() {
            feedback["rectanglePaths"] = json!(self.rectangles);
        }
        if !self.moved_metrics.is_empty() {
            feedback["movedMetrics"] = json!(self.moved_metrics);
        }
        if !self.moved_intersections.is_empty() {
            feedback["movedIntersections"] = json!(self.moved_intersections);
        }
        if !self.probe_paths.is_empty() {
            feedback["probeTexts"] = json!(self.probe_texts);
            feedback["probePaths"] = json!(self.probe_paths);
        }
    }
}

fn collect_samples(samples: &mut BTreeSet<String>, values: &Value) {
    for value in values
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        if samples.len() >= SCHEDULE_LIMIT {
            break;
        }
        samples.insert(value.to_owned());
    }
}
