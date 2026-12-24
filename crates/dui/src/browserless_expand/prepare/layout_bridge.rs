//! Owns the rounds in which dui layout answers an execution's geometry reads until both agree.

use super::{
    super::{
        canvas_sizes::attach_canvas_layout_evidence,
        container_fixed_point::{
            ContainerFixedPointExpansion, expand_container_query_fixed_point_with,
        },
        grid_preview::preview_grid_slots,
        live_snapshots::{SnapshotRoutes, measure_read_time},
        measurement_feedback::{
            MeasurementViewport, feedback_boxes, measurement_feedback, rectangle_request,
        },
        measurement_reads::{
            empty_measurement_input, measurement_box_lookups, measurement_read_evidence,
            replay_limit_evidence,
        },
        navigation::navigation_destination,
        probe::execute_probe_detailed,
        probe_context::{ProbeContext, ProbeFailure},
        request::PrepareModelRequest,
        runtime_fonts,
        verification::non_finite_layout_answers,
    },
    answers::refuted_answer,
    bridge_report::{BridgeReport, MAX_ROUNDS, round_evidence},
    first_run::{ExecutedRun, RecoveredReads, layout_options},
    kept_answers::{self, KeptAnswers, StartingAnswers},
    live_replies::{LiveLayout, LiveReplies},
    measurement_schedule::{MeasuredRound, MeasurementSchedule},
    plan::ExecutionPlan,
};
use crate::{archive_text::FontSession, failure};
use dui_core::source_model::{Component, SourceModel};
use dui_expand::{ExpandOptions, ExpandedModel};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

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

enum RoundEnd {
    Finished(Option<Box<ExpandedModel>>),
    Replay {
        feedback: Value,
        /// Paths a live rectangle reply may answer.
        reply_paths: BTreeSet<String>,
    },
}

/// One round's expansion, kept apart from the component props that image measurement changes.
struct RoundExpansion {
    fixed_point: ContainerFixedPointExpansion,
    /// The components to publish. `None` when a pending observer forces a new expansion.
    published: Option<Vec<Component>>,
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
    given: GivenMeasurements,
    report: BridgeReport,
    canvas_sizes: BTreeMap<String, (f64, f64, f64)>,
    known: KnownGeometry,
    /// A document that stays open cannot run again.
    stays_open: bool,
    /// What the first execution was given, when it did not start with nothing.
    start: Option<Arc<StartingAnswers>>,
    kept: Option<KeptAnswers>,
    kept_place: Option<PathBuf>,
}

/// What the last layout of a document found, for its next state.
#[derive(Default)]
pub(super) struct KnownGeometry {
    /// The sizes of the query containers.
    containers: BTreeMap<String, f64>,
    /// The measurements that the execution was given, unless it needed none.
    pub(super) given: Option<Value>,
    /// The first of them that the layout does not confirm.
    pub(super) refuted: Option<String>,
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
            schedule: told.map_or_else(
                || MeasurementSchedule::new(recovered),
                MeasurementSchedule::resuming,
            ),
            replies: LiveReplies::new(),
            given: told.map(GivenMeasurements::of).unwrap_or_default(),
            report: BridgeReport::default(),
            canvas_sizes: BTreeMap::new(),
            known: KnownGeometry {
                given: told.cloned(),
                ..KnownGeometry::default()
            },
            stays_open: false,
            kept: None,
            kept_place: kept_answers::place(request, plan),
            start,
        }
    }

    /// Lays out a later state of a document that got the measurements of `known`.
    pub(super) fn resuming(mut self, known: KnownGeometry) -> Self {
        self.known = known;
        self.stays_open = true;
        // Only the first execution of the document started with them.
        self.start = None;
        self
    }

    pub(super) fn into_known(self) -> KnownGeometry {
        self.known
    }

    /// Repeats `run` until its reads agree with layout, and returns the expansion to publish.
    pub(super) fn settle(
        &mut self,
        run: &mut ExecutedRun,
        recovered: &RecoveredReads,
    ) -> Result<Option<ExpandedModel>, BridgeStop> {
        let directory = tempfile::tempdir().map_err(internal)?;
        let feedback_path = directory.path().join("measurements.json");
        let mut settled = self.rounds(run, &feedback_path);
        // Answers that lead nowhere may not decide what the page comes to.
        if self.start.is_some() && !(settled.is_ok() && self.report.converged) {
            self.begin_again(run, recovered)?;
            settled = self.rounds(run, &feedback_path);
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
        check_result(&run.output, recovered)?;
        attach_canvas_layout_evidence(&mut run.output, expanded.as_mut(), &self.canvas_sizes);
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
        self.replies = LiveReplies::new();
        self.given = GivenMeasurements::default();
        self.report = BridgeReport::default();
        self.known = KnownGeometry::default();
        self.kept = None;
        let (output, model) = execute_probe_detailed(
            self.context,
            self.source,
            self.component,
            None,
            self.input_provenance,
            None,
        )
        .map_err(BridgeStop::Probe)?;
        run.replace(output, model);
        Ok(())
    }

    /// The rounds of `run` from what it was given.
    fn rounds(
        &mut self,
        run: &mut ExecutedRun,
        feedback_path: &Path,
    ) -> Result<Option<ExpandedModel>, BridgeStop> {
        self.fonts
            .set_runtime_fonts(runtime_fonts::blobs(&run.output));
        for round in 1..=MAX_ROUNDS {
            let routes = self.snapshot_routes(run);
            match self.measure_round(round, run, &routes)? {
                RoundEnd::Finished(result) => return Ok(result.map(|model| *model)),
                RoundEnd::Replay {
                    feedback,
                    reply_paths,
                } => {
                    let bytes = serde_json::to_vec(&feedback).map_err(internal)?;
                    fs::write(feedback_path, bytes).map_err(internal)?;
                    let (output, model) = self
                        .replay(&routes, feedback_path.to_owned(), &reply_paths)
                        .map_err(BridgeStop::Probe)?;
                    run.replace(output, model);
                    self.known.given = Some(feedback);
                    self.fonts
                        .set_runtime_fonts(runtime_fonts::blobs(&run.output));
                }
            }
        }
        Ok(None)
    }

    fn snapshot_routes(&self, run: &ExecutedRun) -> SnapshotRoutes<'a> {
        SnapshotRoutes {
            request: &self.context.base_url,
            source: (self.component, self.context.proof_url()),
            destination: navigation_destination(
                self.source,
                self.component,
                self.context,
                &run.output,
            )
            .and_then(|destination| {
                Some((
                    run.output["settledUrl"].as_str()?.to_owned(),
                    destination
                        .screen
                        .map_or(self.component, |screen| screen.component.as_str()),
                    destination.url,
                ))
            }),
        }
    }

    fn measure_round(
        &mut self,
        round: u32,
        run: &mut ExecutedRun,
        routes: &SnapshotRoutes<'_>,
    ) -> Result<RoundEnd, (u8, Value)> {
        let snapshot = take_field(&mut run.output, "readTimeSnapshot");
        let executor_cpu_ms = run
            .output
            .pointer("/metrics/cpuMs")
            .cloned()
            .unwrap_or(Value::Null);
        let mut reads = measurement_read_evidence(&run.output);
        let mut expansion = match self.expand_round(&run.model, &reads) {
            Ok(expansion) => expansion,
            Err(error) => {
                let reason = format!("expansion-unavailable: {error}");
                self.stop_without_layout(round, executor_cpu_ms, reads, reason);
                return Ok(RoundEnd::Finished(None));
            }
        };
        let known = expansion.fixed_point.layout.take();
        let expanded = &expansion.fixed_point.expanded;
        let measured = measurement_feedback(
            &mut self.fonts,
            &mut reads,
            &expanded.model,
            self.component,
            MeasurementViewport {
                width: self.width,
                height: self.height,
                root_font_size: self.options.root_font_size,
                empty_cascade_complete: false,
            },
            Some(&expanded.report.built_css_cascade),
            known,
        );
        let mut feedback = match measured {
            Ok((feedback, canvas_sizes)) => {
                self.canvas_sizes = canvas_sizes;
                feedback
            }
            Err(error) => {
                self.stop_without_layout(round, executor_cpu_ms, reads, error);
                return Ok(RoundEnd::Finished(Some(Box::new(
                    self.publish(expansion, &run.model)?,
                ))));
            }
        };
        let boxes = feedback_boxes(&feedback);
        let lookups = measurement_box_lookups(&run.output);
        let refuted = refuted_answer(self.known.given.as_ref(), &reads, &lookups, &boxes);
        self.known.refuted.clone_from(&refuted);
        if self.stays_open {
            self.report.converged = refuted.is_none();
            self.report.stop_reason = refuted;
            self.report.rounds.push(round_evidence(
                json!({
                    "round": round,
                    "executorCpuMs": executor_cpu_ms,
                    "measurementReads": reads,
                }),
                &feedback,
                &expansion.fixed_point,
                self.report.converged,
            ));
            return Ok(RoundEnd::Finished(Some(Box::new(
                self.publish(expansion, &run.model)?,
            ))));
        }
        let measured = MeasuredRound {
            reads: &reads,
            boxes: &boxes,
            lookups: &lookups,
            settled: run.output["settled"] == true,
            first: round == 1 && self.start.is_none(),
            last: round == MAX_ROUNDS,
        };
        let viewport_scheduled = self.schedule.add_viewport_scroll(&measured);
        self.schedule.add_moved_rectangles(&measured);
        let width_only = self.schedule.width_only_paths(&measured);
        let text_probes = take_field(&mut run.output, "textProbes");
        let targets_scheduled = self.schedule.extend(&measured, text_probes);
        let read_scheduled =
            self.sample_read_time(&measured, snapshot.as_ref(), &expanded.model, routes);
        let fixed_point = !viewport_scheduled
            && !targets_scheduled
            && !read_scheduled
            && (self.reads_agree(&measured)
                || (round == 1 && self.start_is_confirmed(&measured, run)));
        self.schedule.note_unstable_reads(&reads);
        self.report.rounds.push(round_evidence(
            json!({
                "round": round,
                "measurementInputRound": self.given.round,
                "executorCpuMs": executor_cpu_ms,
                "measurementReads": reads,
            }),
            &feedback,
            &expansion.fixed_point,
            fixed_point,
        ));
        let reply_paths = self.schedule.reply_paths(width_only);
        self.schedule
            .describe(&mut feedback, self.replies.compact_documents);
        feedback["round"] = json!(round);
        feedback["lookups"] = lookups.clone();
        if round == 1 && self.start.is_some() {
            self.report.start = Some(match &refuted {
                _ if fixed_point => "confirmed".to_owned(),
                Some(refuted) => refuted.clone(),
                None => "the page asked for something else".to_owned(),
            });
        }
        if fixed_point || round == MAX_ROUNDS {
            self.report.converged = fixed_point;
            if fixed_point {
                self.kept = KeptAnswers::of(feedback, reply_paths, &reads);
            }
            if !fixed_point {
                self.report.stop_reason = Some("round-limit".to_owned());
                let mut evidence = replay_limit_evidence(
                    self.given.boxes.as_ref() != Some(&boxes),
                    &self.given.lookups,
                    &lookups,
                );
                evidence["refutedAnswer"] = json!(refuted);
                self.report.limit_evidence = Some(evidence);
            }
            return Ok(RoundEnd::Finished(Some(Box::new(
                self.publish(expansion, &run.model)?,
            ))));
        }
        self.given = GivenMeasurements {
            round,
            boxes: Some(boxes),
            lookups,
        };
        Ok(RoundEnd::Replay {
            feedback,
            reply_paths,
        })
    }

    fn expand_round(
        &mut self,
        model: &SourceModel,
        reads: &Value,
    ) -> Result<RoundExpansion, dui_expand::ExpandError> {
        // A pending callback cannot have changed the attributes used to
        // calculate its own first entry. Measure this snapshot, then expand
        // only the final round with the public observer uncertainty guard.
        let pending_observer = reads["reads"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|read| read["api"] == "IntersectionObserver" && read["status"] == "unknown");
        let mut fixed_point = expand_container_query_fixed_point_with(
            &mut self.fonts,
            model,
            &self.options,
            if pending_observer {
                dui_expand::expand_for_layout_feedback
            } else {
                dui_expand::expand_model
            },
            &self.known.containers,
        )?;
        self.known
            .containers
            .clone_from(&fixed_point.proven_container_inline_sizes);
        // Only component props can change during image measurement. Keep
        // the public tree separate without copying the CSS or other metadata.
        // Pending observers always re-expand before publishing.
        let published = (!pending_observer).then(|| fixed_point.expanded.model.components.clone());
        crate::expand_image_assets::annotate_intrinsic_dimensions(
            &mut fixed_point.expanded.model,
            self.model_path,
        );
        // Sizes of images that became known change the layout.
        if published.as_ref() != Some(&fixed_point.expanded.model.components) {
            fixed_point.layout = None;
        }
        Ok(RoundExpansion {
            fixed_point,
            published,
        })
    }

    fn publish(
        &self,
        expansion: RoundExpansion,
        model: &SourceModel,
    ) -> Result<ExpandedModel, (u8, Value)> {
        let mut expanded = expansion.fixed_point.expanded;
        if let Some(components) = expansion.published {
            expanded.model.components = components;
            return Ok(expanded);
        }
        drop(expanded);
        let mut fonts = FontSession::executing(self.model_path);
        expand_container_query_fixed_point_with(
            &mut fonts,
            model,
            &self.options,
            dui_expand::expand_model,
            &self.known.containers,
        )
        .map(|fixed_point| fixed_point.expanded)
        .map_err(internal)
    }

    /// Requests or measures the rectangle of one read. True when the next run can use it.
    fn sample_read_time(
        &mut self,
        round: &MeasuredRound<'_>,
        snapshot: Option<&Value>,
        model: &SourceModel,
        routes: &SnapshotRoutes<'_>,
    ) -> bool {
        if round.first && round.settled {
            self.schedule.read_time =
                rectangle_request(round.reads, round.boxes, model, self.component);
        } else if self.schedule.wants_read_time_sample() {
            self.schedule.read_time = self.schedule.read_time.take().and_then(|request| {
                let document = snapshot?;
                let current = rectangle_request(round.reads, round.boxes, model, self.component)?;
                if current != request {
                    return None;
                }
                measure_read_time(
                    document,
                    &request,
                    self.context,
                    self.source,
                    routes,
                    &mut self.fonts,
                    &self.options,
                )
            });
        } else {
            return false;
        }
        self.schedule.read_time.is_some()
    }

    /// Whether this execution read exactly the boxes it was given.
    fn reads_agree(&self, round: &MeasuredRound<'_>) -> bool {
        let read_count = round.reads["count"].as_u64().unwrap_or_default();
        read_count == 0
            || match &self.given.boxes {
                Some(boxes) => boxes == round.boxes && self.given.lookups == *round.lookups,
                None => empty_measurement_input(Some(round.boxes)),
            }
    }

    /// Whether the page that started with answers read none that its layout contradicts.
    fn start_is_confirmed(&self, round: &MeasuredRound<'_>, run: &ExecutedRun) -> bool {
        // Its live layouts did not have the fonts that it loads itself.
        runtime_fonts::blobs(&run.output).is_empty()
            && self
                .start
                .as_ref()
                .is_some_and(|start| start.are_confirmed(round.reads, round.lookups, round.boxes))
    }

    fn replay(
        &mut self,
        routes: &SnapshotRoutes<'_>,
        feedback_path: PathBuf,
        reply_paths: &BTreeSet<String>,
    ) -> Result<(Value, SourceModel), ProbeFailure> {
        // A sampling pass needs the pipe only if independent live
        // rectangles can also change the execution sequence.
        let live = !self.schedule.wants_read_time_sample() || self.schedule.has_rectangles();
        let mut layout = LiveLayout {
            context: self.context,
            source: self.source,
            routes,
            options: &self.options,
            fonts: &mut self.fonts,
            replies: &mut self.replies,
            compact_retry: self.schedule.compact_retry,
            reply_paths,
        };
        let mut measure = |snapshot: &Value| layout.answer(snapshot);
        execute_probe_detailed(
            self.context,
            self.source,
            self.component,
            Some(feedback_path),
            self.input_provenance,
            if live { Some(&mut measure) } else { None },
        )
    }

    fn stop_without_layout(
        &mut self,
        round: u32,
        executor_cpu_ms: Value,
        reads: Value,
        reason: String,
    ) {
        self.report.rounds.push(json!({
            "round": round,
            "measurementInputRound": self.given.round,
            "executorCpuMs": executor_cpu_ms,
            "measurementReads": reads,
            "layoutError": reason,
        }));
        self.report.stop_reason = Some(reason);
    }
}

/// Rejects a run whose selected time state failed or whose boot geometry stayed unconfirmed.
fn check_result(output: &Value, recovered: &RecoveredReads) -> Result<(), BridgeStop> {
    if let Some(selection_error) = output
        .pointer("/timeStates/selectionError")
        .and_then(Value::as_str)
    {
        return Err(BridgeStop::Unproven {
            reason: format!("execution-time-state-unavailable: {selection_error}"),
            evidence: output.get("timeStates").cloned(),
        });
    }
    if !recovered.confirmed_by(output) {
        return Err(BridgeStop::Unproven {
            reason: "execution-proof-missing: live rectangle retry could not be confirmed".into(),
            evidence: None,
        });
    }
    Ok(())
}

fn take_field(output: &mut Value, name: &str) -> Option<Value> {
    output
        .as_object_mut()
        .and_then(|fields| fields.remove(name))
}

fn internal(error: impl std::fmt::Display) -> (u8, Value) {
    failure(3, &error.to_string())
}
