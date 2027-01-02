//! Owns the rounds in which dui layout answers an execution's geometry reads until both agree.

use super::{
    super::{
        action_replay::{exploring, measures_targets},
        canvas_sizes::attach_canvas_layout_evidence,
        container_fixed_point::BarSearch,
        grid_preview::preview_grid_slots,
        live_snapshots::{AnswerTools, AnsweredPages, SnapshotRoutes},
        measurement_feedback::feedback_boxes,
        navigation::navigation_destination,
        probe::execute_probe_detailed,
        probe_context::{ProbeContext, ProbeFailure},
        request::PrepareModelRequest,
        runtime_fonts,
        scroll_places::place_scrolled_elements,
        step_times::{Step, StepTimes},
        verification::non_finite_layout_answers,
    },
    answers::Refuted,
    bridge_report::BridgeReport,
    first_run::{ExecutedRun, RecoveredReads, layout_options},
    kept_answers::{self, KeptAnswers, StartingAnswers},
    kept_containers::KeptContainers,
    last_layout::LastLayout,
    limits::MAX_ROUNDS,
    live_replies::{LiveLayout, LiveReplies},
    measurement_schedule::MeasurementSchedule,
    plan::ExecutionPlan,
};
use crate::{archive_text::FontSession, failure};
use dui_core::source_model::SourceModel;
use dui_expand::{ExpandOptions, ExpandedModel};
use dui_layout::BoxTree;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::Instant,
};

mod repetition;
mod round;
use round::RoundEnd;

/// Why the rounds stopped without an expansion to publish.
pub(super) enum BridgeStop {
    Probe(ProbeFailure),
    /// The run's output disproves the result.
    Unproven {
        reason: String,
        evidence: Option<Value>,
    },
    Failure((u8, Value)),
}

impl From<(u8, Value)> for BridgeStop {
    fn from(failure: (u8, Value)) -> Self {
        Self::Failure(failure)
    }
}

/// Takes the page of the first run, with its layout, when another run has to follow: some of the
/// sizes that its scripts asked for were not known yet. It takes the page before a search for the
/// widths of query containers, when there is one.
pub(super) type TakeEarly<'t> = &'t mut dyn FnMut(&ExecutedRun, ExpandedModel, Option<&BoxTree>);

/// Gives the page to `early`, unless it has one.
fn give_early(
    early: &mut Option<TakeEarly<'_>>,
    run: &ExecutedRun,
    mut expanded: ExpandedModel,
    layout: Option<&BoxTree>,
) {
    if let Some(early) = early.take() {
        place_scrolled_elements(&mut expanded.model, layout);
        early(run, expanded, layout);
    }
}

/// The measurements the current execution was given.
#[derive(Default)]
struct GivenMeasurements {
    round: u32,
    boxes: Option<Value>,
    lookups: Value,
}

impl GivenMeasurements {
    fn of(told: &Value) -> Self {
        Self {
            round: 0,
            boxes: Some(feedback_boxes(told)),
            lookups: told["lookups"].clone(),
        }
    }
}

pub(super) struct LayoutBridge<'a> {
    source: &'a SourceModel,
    component: &'a str,
    model_path: &'a Path,
    context: &'a ProbeContext,
    input_provenance: &'static str,
    options: ExpandOptions,
    width: f64,
    height: f64,
    fonts: FontSession<'a>,
    schedule: MeasurementSchedule,
    replies: LiveReplies,
    /// Whether the last execution could ask for layouts.
    has_live_answers: bool,
    given: GivenMeasurements,
    /// The paths that the live replies of the current execution could answer.
    given_paths: BTreeSet<String>,
    report: BridgeReport,
    canvas_sizes: BTreeMap<String, (f64, f64, f64)>,
    known: KnownGeometry,
    /// One search serves all runs of a document: the next one starts with what it found.
    bar_search: BarSearch,
    /// The digests of the font files that the current run loaded.
    loaded_fonts: BTreeSet<String>,
    /// Whether the run before had the same ones. The live layouts of the current run used those.
    fonts_stayed: bool,
    last: Option<LastLayout>,
    /// A document that stays open cannot run again.
    stays_open: bool,
    /// What the first execution was given, when it did not start with nothing.
    start: Option<Arc<StartingAnswers>>,
    kept: Option<KeptAnswers>,
    kept_place: Option<PathBuf>,
    kept_containers: KeptContainers,
    answered: AnsweredPages,
    /// The layout of the expansion that was published.
    finished: Option<BoxTree>,
    times: StepTimes,
}

/// What the last layout of a document found, for its next state.
#[derive(Clone, Default)]
pub(super) struct KnownGeometry {
    /// The sizes of the query containers, by their place.
    containers: BTreeMap<String, f64>,
    /// The measurements that the execution was given, unless it needed none.
    pub(super) given: Option<Value>,
    /// The first of them that the layout does not confirm.
    pub(super) refuted: Option<Refuted>,
    /// What live layouts answered while the document ran; none when it could not ask for any.
    pub(super) replies: Option<Arc<LiveReplies>>,
    /// The font files of the project that the picture is drawn in, with their digests.
    pub(super) fonts: BTreeSet<(String, String)>,
    /// Paths for which the last expanded page resolved display to none.
    pub(super) hidden_scripts: BTreeSet<String>,
    /// The served response that produced the picture, before the repeat replaced the job file.
    pub(super) drawn_document: Option<Arc<Vec<u8>>>,
}

impl<'a> LayoutBridge<'a> {
    pub(super) fn new(
        source: &'a SourceModel,
        request: &PrepareModelRequest<'a>,
        plan: &ExecutionPlan,
        context: &'a ProbeContext,
        expand_options: &ExpandOptions,
        recovered: &RecoveredReads,
    ) -> Self {
        let viewport = expand_options.viewport;
        // A boot that needed rectangles was answered by its own document only.
        let start = context.starting_answers.clone();
        let start = start.filter(|_| recovered.rectangles.is_empty());
        let told = start.as_ref().map(|start| start.measurements());
        let replies = start.as_ref().and_then(|start| start.take_replies());
        let kept_containers = KeptContainers::read(request, plan);
        let mut schedule = told.map_or_else(
            || MeasurementSchedule::new(recovered),
            MeasurementSchedule::resuming,
        );
        // Each visit has a document of its own.
        schedule.compact_retry |= measures_targets(&context.state);
        Self {
            source,
            component: request.component,
            model_path: request.model_path,
            context,
            input_provenance: plan.input_provenance,
            options: layout_options(expand_options, context, plan.color_scheme),
            width: viewport.map_or_else(
                || request.width.unwrap_or(1440.0),
                |viewport| viewport.width,
            ),
            height: viewport
                .and_then(|viewport| viewport.height)
                .unwrap_or_else(|| request.height.unwrap_or(920.0)),
            fonts: FontSession::executing(request.model_path),
            schedule,
            has_live_answers: replies.is_some(),
            replies: replies.unwrap_or_else(LiveReplies::new),
            given: told.map(GivenMeasurements::of).unwrap_or_default(),
            given_paths: start
                .as_ref()
                .map(|start| start.reply_paths().clone())
                .unwrap_or_default(),
            report: BridgeReport::default(),
            canvas_sizes: BTreeMap::new(),
            known: KnownGeometry {
                containers: kept_containers.sizes().clone(),
                given: told.cloned(),
                refuted: None,
                replies: None,
                fonts: BTreeSet::new(),
                hidden_scripts: BTreeSet::new(),
                drawn_document: None,
            },
            bar_search: BarSearch::Allowed,
            loaded_fonts: BTreeSet::new(),
            fonts_stayed: false,
            last: None,
            stays_open: false,
            kept: None,
            kept_place: kept_answers::place(request, plan),
            kept_containers,
            answered: AnsweredPages::default(),
            start,
            finished: None,
            times: StepTimes::default(),
        }
    }

    /// Lays out a later state of a document that got the measurements of `known`.
    pub(super) fn resuming(mut self, known: KnownGeometry) -> Self {
        self.known = known;
        self.stays_open = true;
        self.bar_search = BarSearch::Over;
        // Only the first execution of the document started with them.
        self.start = None;
        self
    }

    pub(super) fn into_known(mut self) -> (KnownGeometry, StepTimes) {
        // A document that stays open keeps those of the execution before it.
        if !self.stays_open {
            self.known.replies = self.has_live_answers.then(|| Arc::new(self.replies));
        }
        (self.known, self.times)
    }

    /// The layout of the expansion that [`settle`](Self::settle) returned.
    pub(super) fn take_layout(&mut self) -> Option<BoxTree> {
        self.finished.take()
    }

    /// Repeats `run` until its reads agree with layout, and returns the expansion to publish.
    /// `early` gets the page as it is before the first repetition.
    pub(super) fn settle(
        &mut self,
        run: &mut ExecutedRun,
        recovered: &RecoveredReads,
        early: Option<TakeEarly<'_>>,
    ) -> Result<Option<ExpandedModel>, BridgeStop> {
        let directory = tempfile::tempdir().map_err(internal)?;
        let feedback_path = directory.path().join("measurements.json");
        // A document that asks for no sizes can run a second time during layout. A
        // measured one can change across rounds. Keep only the response of the
        // displayed run. The receiver must verify it against the reported digest.
        let keep = !self.stays_open
            && self.context.served
            && self.context.known_stylesheets.is_some()
            && run.output["replay"]["steps"]
                .as_array()
                .is_some_and(|steps| steps.len() == 1);
        let context = self.context;
        let read = || fs::read(&context.html).ok().map(Arc::new);
        let mut document = if keep
            && run.output["measurementReads"]["count"]
                .as_u64()
                .unwrap_or(0)
                == 0
        {
            read()
        } else {
            None
        };
        let (mut settled, second) = self.rounds_and_second_run(run, &feedback_path, early);
        // Answers that lead nowhere may not decide what the page comes to.
        if self.start.is_some() && !(settled.is_ok() && self.report.converged) {
            self.begin_again(run, recovered)?;
            settled = self.rounds(run, &feedback_path, None);
        }
        let mut expanded = settled?;
        if !self.stays_open
            && let Some(place) = &self.kept_place
        {
            let has_fonts = !runtime_fonts::blobs(&run.output).is_empty();
            // The first layout of an execution does not have the fonts that the page loads.
            let kept = self.kept.as_ref();
            kept_answers::keep(place, kept.filter(|_| !has_fonts));
        }
        self.kept_containers.keep(&self.known.containers);
        check_result(&run.output, recovered, self.stays_open)?;
        if keep {
            if second.is_none() {
                document = read();
            }
            self.known.drawn_document = document;
        }
        if let Some(difference) = self.check_repetition(run, second, &feedback_path)? {
            if let Some(expanded) = &mut expanded {
                expanded.model.diagnostics.push(difference.clone());
            }
            run.model.diagnostics.push(difference);
        }
        attach_canvas_layout_evidence(&mut run.output, expanded.as_mut(), &self.canvas_sizes);
        if let Some(expanded) = expanded.as_mut() {
            place_scrolled_elements(&mut expanded.model, self.finished.as_ref());
        }
        if non_finite_layout_answers(&run.output).is_some()
            && let Some(expanded) = expanded.as_mut()
        {
            for component in &mut expanded.model.components {
                preview_grid_slots(&mut component.root, &mut expanded.model.diagnostics);
            }
        }
        std::mem::take(&mut self.report).attach(&mut run.output, recovered);
        Ok(expanded)
    }

    /// Runs the document once more as if nothing were known of it.
    fn begin_again(
        &mut self,
        run: &mut ExecutedRun,
        recovered: &RecoveredReads,
    ) -> Result<(), BridgeStop> {
        self.start = None;
        self.schedule = MeasurementSchedule::new(recovered);
        self.answered = AnsweredPages::default();
        self.replies = LiveReplies::new();
        self.has_live_answers = false;
        self.given = GivenMeasurements::default();
        self.given_paths.clear();
        self.report = BridgeReport::default();
        self.known = KnownGeometry::default();
        self.bar_search = BarSearch::Allowed;
        self.kept = None;
        self.last = None;
        let since = Instant::now();
        let (output, model) = execute_probe_detailed(
            self.context,
            self.source,
            self.component,
            None,
            self.input_provenance,
            None,
        )
        .map_err(BridgeStop::Probe)?;
        self.times.add(Step::Run, since);
        run.replace(output, model);
        Ok(())
    }

    /// The rounds of `run` from what it was given.
    fn rounds(
        &mut self,
        run: &mut ExecutedRun,
        feedback_path: &Path,
        mut early: Option<TakeEarly<'_>>,
    ) -> Result<Option<ExpandedModel>, BridgeStop> {
        self.take_fonts(run);
        for round in 1..=MAX_ROUNDS {
            let routes = self.snapshot_routes(run);
            match self.measure_round(round, run, &routes, &mut early)? {
                RoundEnd::Finished(result) => return Ok(result.map(|model| *model)),
                RoundEnd::Replay {
                    feedback,
                    expansion,
                    reply_paths,
                } => {
                    if early.is_some()
                        && let Some(expanded) = expansion.so_far()
                    {
                        let layout = expansion.fixed_point.layout.as_ref();
                        let tree = layout.map(|layout| &layout.tree);
                        give_early(&mut early, run, expanded, tree);
                    }
                    early = None;
                    if exploring(&self.context.state) {
                        // The next run measures its targets too. It gets these answers for the
                        // ones that have none of their own moment.
                        self.start = None;
                    }
                    let bytes = serde_json::to_vec(&feedback).map_err(internal)?;
                    fs::write(feedback_path, bytes).map_err(internal)?;
                    let since = Instant::now();
                    let (output, model) = self
                        .replay(
                            self.context,
                            &routes,
                            feedback_path.to_owned(),
                            &reply_paths,
                        )
                        .map_err(BridgeStop::Probe)?;
                    self.times.add(Step::Run, since);
                    let before = run.replace(output, model);
                    let fonts = std::mem::take(&mut self.loaded_fonts);
                    self.known.given = Some(feedback);
                    self.given_paths = reply_paths;
                    self.take_fonts(run);
                    self.fonts_stayed = self.loaded_fonts == fonts;
                    self.last = Some(LastLayout::new(round, before, fonts, *expansion));
                }
            }
        }
        Ok(None)
    }

    /// Measures from now on with the fonts that `run` loaded itself.
    fn take_fonts(&mut self, run: &ExecutedRun) {
        let fonts = runtime_fonts::blobs(&run.output);
        self.loaded_fonts = fonts.keys().cloned().collect();
        self.fonts.set_runtime_fonts(fonts);
    }

    fn snapshot_routes(&self, run: &ExecutedRun) -> SnapshotRoutes<'a> {
        snapshot_routes(self.source, self.component, self.context, &run.output)
    }

    fn replay(
        &mut self,
        context: &ProbeContext,
        routes: &SnapshotRoutes<'_>,
        feedback_path: PathBuf,
        reply_paths: &BTreeSet<String>,
    ) -> Result<(Value, SourceModel), ProbeFailure> {
        // A sampling pass needs the pipe only if independent live
        // rectangles can also change the execution sequence.
        let live = !self.schedule.wants_read_time_sample() || self.schedule.has_rectangles();
        self.has_live_answers = live;
        self.answered.containers.note(&self.known.containers);
        self.replies.round = Default::default();
        let mut layout = LiveLayout {
            context: self.context,
            source: self.source,
            routes,
            options: &self.options,
            tools: AnswerTools {
                fonts: &mut self.fonts,
                pages: &mut self.answered,
            },
            replies: &mut self.replies,
            compact_retry: self.schedule.compact_retry,
            reply_paths,
        };
        let times = &mut self.times;
        let mut measure = |snapshot: &Value| times.time(Step::Answers, || layout.answer(snapshot));
        let result = execute_probe_detailed(
            context,
            self.source,
            self.component,
            Some(feedback_path),
            self.input_provenance,
            if live { Some(&mut measure) } else { None },
        );
        self.times.take_in(std::mem::take(&mut self.answered.times));
        result
    }
}

/// The addresses that a live layout may answer for: the requested one, and the one that the
/// execution with `output` proved.
pub(super) fn snapshot_routes<'a>(
    source: &'a SourceModel,
    component: &'a str,
    context: &'a ProbeContext,
    output: &Value,
) -> SnapshotRoutes<'a> {
    SnapshotRoutes {
        request: &context.base_url,
        source: (component, context.proof_url()),
        destination: navigation_destination(source, component, context, output).and_then(
            |destination| {
                Some((
                    output["settledUrl"].as_str()?.to_owned(),
                    destination
                        .screen
                        .map_or(component, |screen| screen.component.as_str()),
                    destination.url,
                ))
            },
        ),
    }
}

/// Rejects a run whose selected time state failed or whose boot geometry stayed unconfirmed.
fn check_result(
    output: &Value,
    recovered: &RecoveredReads,
    stays_open: bool,
) -> Result<(), BridgeStop> {
    if let Some(selection_error) = output
        .pointer("/timeStates/selectionError")
        .and_then(Value::as_str)
    {
        return Err(BridgeStop::Unproven {
            reason: format!("execution-time-state-unavailable: {selection_error}"),
            evidence: output.get("timeStates").cloned(),
        });
    }
    if !recovered.confirmed_by(output, stays_open) {
        return Err(BridgeStop::Unproven {
            reason: "execution-proof-missing: live rectangle retry could not be confirmed".into(),
            evidence: None,
        });
    }
    Ok(())
}

fn internal(error: impl std::fmt::Display) -> (u8, Value) {
    failure(3, &error.to_string())
}
