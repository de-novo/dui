//! Owns one round: the layout of an execution, and whether another execution is needed.

use super::{
    super::{
        super::{
            action_replay::exploring,
            live_snapshots::{AnswerTools, SnapshotRoutes, measure_read_time},
            measurement_feedback::{
                MeasurementViewport, feedback_boxes, measurement_feedback, rectangle_request,
            },
            measurement_reads::{
                empty_measurement_input, measurement_box_lookups, measurement_read_evidence,
                replay_limit_evidence,
            },
            runtime_fonts,
            step_times::Step,
            time_diagnostics::forget_late_changes,
            unproven_size::unproven_size_diagnostic,
        },
        answers::{Refuted, refuted_answer, told_at_the_opening},
        bridge_report::round_evidence,
        first_run::ExecutedRun,
        kept_answers::{KeptAnswers, confirms, targets_are_measured},
        limits::MAX_ROUNDS,
        measurement_schedule::MeasuredRound,
        round_expansion::{
            RoundExpansion, RoundInput, has_pending_observer, layout_with_container_widths,
        },
    },
    GivenMeasurements, LayoutBridge, TakeEarly, give_early,
};
use dui_core::source_model::SourceModel;
use dui_expand::ExpandedModel;
use serde_json::{Value, json};
use std::{collections::BTreeSet, time::Instant};

pub(super) enum RoundEnd {
    Finished(Option<Box<ExpandedModel>>),
    Replay {
        feedback: Value,
        expansion: Box<RoundExpansion>,
        /// Paths a live rectangle reply may answer.
        reply_paths: BTreeSet<String>,
    },
}

/// One execution with the layout that was made for it.
struct LaidOut {
    executor_cpu_ms: Value,
    expansion: RoundExpansion,
    /// The round whose styles and layout these are, when this one came to the same page.
    taken_from: Option<u32>,
    reads: Value,
    lookups: Value,
    feedback: Value,
    boxes: Value,
    /// The first given answer that this layout does not confirm.
    refuted: Option<Refuted>,
}

enum Layout {
    Made(Box<LaidOut>),
    /// What there is to publish without a layout.
    Missing(Option<Box<ExpandedModel>>),
}

impl LayoutBridge<'_> {
    /// Measures an execution, and says whether another one is needed.
    pub(super) fn measure_round(
        &mut self,
        round: u32,
        run: &mut ExecutedRun,
        routes: &SnapshotRoutes<'_>,
        early: &mut Option<TakeEarly<'_>>,
    ) -> Result<RoundEnd, (u8, Value)> {
        let snapshot = take_field(&mut run.output, "readTimeSnapshot");
        let laid_out = match self.lay_out(round, run, early)? {
            Layout::Made(laid_out) => *laid_out,
            Layout::Missing(expanded) => return Ok(RoundEnd::Finished(expanded)),
        };
        self.known.refuted.clone_from(&laid_out.refuted);
        if self.stays_open {
            return self.end_open_document(round, laid_out, run);
        }
        let measured = MeasuredRound {
            reads: &laid_out.reads,
            boxes: &laid_out.boxes,
            lookups: &laid_out.lookups,
            settled: run.output["settled"] == true,
            first: round == 1 && self.start.is_none(),
            last: round == MAX_ROUNDS,
        };
        let viewport_scheduled = self.schedule.add_viewport_scroll(&measured);
        self.schedule.add_moved_rectangles(&measured);
        let width_only = self.schedule.width_only_paths(&measured);
        let text_probes = take_field(&mut run.output, "textProbes");
        let targets_scheduled = self.schedule.extend(&measured, text_probes);
        let expanded = &laid_out.expansion.fixed_point.expanded;
        let read_scheduled =
            self.sample_read_time(&measured, snapshot.as_ref(), &expanded.model, routes);
        self.schedule.note_unstable_reads(&laid_out.reads);
        let reply_paths = self.schedule.reply_paths(width_only);
        let fixed_point = !viewport_scheduled
            && !targets_scheduled
            && !read_scheduled
            && (self.reads_agree(&measured)
                || if round == 1 {
                    self.start_is_confirmed(&measured, run)
                } else {
                    self.given_is_confirmed(&measured, &reply_paths)
                });
        self.end_round(round, laid_out, fixed_point, reply_paths, run)
    }

    /// Expands and measures an execution.
    fn lay_out(
        &mut self,
        round: u32,
        run: &mut ExecutedRun,
        early: &mut Option<TakeEarly<'_>>,
    ) -> Result<Layout, (u8, Value)> {
        let executor_cpu_ms = run
            .output
            .pointer("/metrics/cpuMs")
            .cloned()
            .unwrap_or(Value::Null);
        let mut reads = measurement_read_evidence(&run.output);
        let input = RoundInput {
            model: &run.model,
            model_path: self.model_path,
            options: &self.options,
        };
        let same_page = self.last.take().and_then(|last| {
            last.of_same_page(&run.model, &self.loaded_fonts, has_pending_observer(&reads))
        });
        let taken_from = same_page.as_ref().map(|(round, _)| *round);
        let expansion = match same_page {
            Some((_, expansion)) => Ok(expansion),
            None => RoundExpansion::of(
                &mut self.fonts,
                &input,
                &reads,
                &self.known.containers,
                &mut self.bar_search,
                |expanded, tree| give_early(early, run, expanded, Some(tree)),
            ),
        };
        let mut expansion = match expansion {
            Ok(expansion) => expansion,
            Err(error) => {
                let reason = format!("expansion-unavailable: {error}");
                self.stop_without_layout(round, executor_cpu_ms, reads, reason);
                return Ok(Layout::Missing(None));
            }
        };
        self.times
            .take_in(std::mem::take(&mut expansion.fixed_point.times));
        self.known
            .containers
            .clone_from(&expansion.fixed_point.sizes_by_place);
        let known = expansion.fixed_point.layout.take();
        let step = match known {
            Some(_) => Step::Reads,
            None => Step::ReadsWithLayout,
        };
        let since = Instant::now();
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
        self.times.add(step, since);
        let measured = match measured {
            Ok(measured) => measured,
            Err(error) => {
                let expanded = self.publish(expansion, run)?;
                self.stop_without_layout(round, executor_cpu_ms, reads, error);
                return Ok(Layout::Missing(Some(Box::new(expanded))));
            }
        };
        self.canvas_sizes = measured.canvas_sizes;
        expansion.fixed_point.layout = measured.layout;
        let feedback = measured.answers;
        let boxes = feedback_boxes(&feedback);
        let lookups = measurement_box_lookups(&run.output);
        let given = self.known.given.as_ref();
        let refuted = if self.stays_open {
            let told = told_at_the_opening(given, &reads, &lookups);
            refuted_answer(given, &told, &lookups, &boxes)
        } else {
            refuted_answer(given, &reads, &lookups, &boxes)
        };
        Ok(Layout::Made(Box::new(LaidOut {
            refuted,
            executor_cpu_ms,
            expansion,
            taken_from,
            reads,
            lookups,
            feedback,
            boxes,
        })))
    }

    /// Ends the layout of a document that stays open: it cannot be asked again.
    fn end_open_document(
        &mut self,
        round: u32,
        laid_out: LaidOut,
        run: &mut ExecutedRun,
    ) -> Result<RoundEnd, (u8, Value)> {
        self.report.converged = laid_out.refuted.is_none();
        self.report.stop_reason = laid_out.refuted.map(|it| it.reason);
        self.report.rounds.push(round_evidence(
            json!({
                "round": round,
                "executorCpuMs": laid_out.executor_cpu_ms,
                "measurementReads": laid_out.reads,
            }),
            &laid_out.feedback,
            &laid_out.expansion.fixed_point,
            self.report.converged,
        ));
        self.finish(laid_out.expansion, run)
    }

    /// Publishes a round that agrees or is the last one, and gives any other to the next run.
    fn end_round(
        &mut self,
        round: u32,
        laid_out: LaidOut,
        fixed_point: bool,
        reply_paths: BTreeSet<String>,
        run: &mut ExecutedRun,
    ) -> Result<RoundEnd, (u8, Value)> {
        let LaidOut {
            executor_cpu_ms,
            expansion,
            taken_from,
            reads,
            lookups,
            mut feedback,
            boxes,
            refuted,
        } = laid_out;
        self.report.rounds.push(round_evidence(
            json!({
                "round": round,
                "measurementInputRound": self.given.round,
                "executorCpuMs": executor_cpu_ms,
                "layoutOfRound": taken_from,
                "measurementReads": reads,
            }),
            &feedback,
            &expansion.fixed_point,
            fixed_point,
        ));
        if round == 1 && self.start.is_some() {
            self.report.start = Some(match &refuted {
                _ if fixed_point => "confirmed".to_owned(),
                Some(refuted) => refuted.reason.clone(),
                None => "the page asked for something else".to_owned(),
            });
        }
        self.schedule
            .describe(&mut feedback, self.replies.compact_documents);
        feedback["round"] = json!(round);
        feedback["lookups"] = lookups.clone();
        self.report.converged = fixed_point;
        if fixed_point {
            self.kept = KeptAnswers::of(feedback, reply_paths, &reads);
            return self.finish(expansion, run);
        }
        if round == MAX_ROUNDS {
            self.report.stop_reason = Some("round-limit".to_owned());
            let mut evidence = replay_limit_evidence(
                self.given.boxes.as_ref() != Some(&boxes),
                &self.given.lookups,
                &lookups,
            );
            evidence["refutedAnswer"] = json!(refuted.map(|it| it.reason));
            self.report.limit_evidence = Some(evidence);
            return self.finish(expansion, run);
        }
        self.given = GivenMeasurements {
            round,
            boxes: Some(boxes),
            lookups,
        };
        Ok(RoundEnd::Replay {
            feedback,
            expansion: Box::new(expansion),
            reply_paths,
        })
    }

    fn finish(
        &mut self,
        mut expansion: RoundExpansion,
        run: &mut ExecutedRun,
    ) -> Result<RoundEnd, (u8, Value)> {
        let since = Instant::now();
        let layout = expansion.fixed_point.layout.take();
        self.finished = layout.map(|layout| layout.tree);
        let expanded = self.publish(expansion, run)?;
        self.times.add(Step::Publish, since);
        Ok(RoundEnd::Finished(Some(Box::new(expanded))))
    }

    /// Publishes the last round without the marks that only the measuring needed.
    fn publish(
        &self,
        expansion: RoundExpansion,
        run: &mut ExecutedRun,
    ) -> Result<ExpandedModel, (u8, Value)> {
        let late = forget_late_changes(&run.output, &mut run.model);
        let input = RoundInput {
            model: &run.model,
            model_path: self.model_path,
            options: &self.options,
        };
        let proven = expansion.fixed_point.proven_container_inline_sizes.clone();
        let mut expanded = expansion.publish(&input, late)?;
        let shown = self.finished.as_ref();
        let note = unproven_size_diagnostic(&expanded, self.component, shown, |widths| {
            layout_with_container_widths(&input, &proven, widths)
        });
        expanded.model.diagnostics.extend(note);
        Ok(expanded)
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
                    &mut AnswerTools {
                        fonts: &mut self.fonts,
                        pages: &mut self.answered,
                    },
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
            && self.start.as_ref().is_some_and(|start| {
                if exploring(&self.context.state) {
                    targets_are_measured(round.reads, round.boxes)
                } else {
                    start.are_confirmed(round.reads, round.lookups, round.boxes)
                }
            })
    }

    /// Whether another run would be told to do the same, and would read the same.
    fn given_is_confirmed(
        &self,
        round: &MeasuredRound<'_>,
        reply_paths: &BTreeSet<String>,
    ) -> bool {
        self.fonts_stayed
            && self.given_paths == *reply_paths
            && self.known.given.as_ref().is_some_and(|given| {
                self.schedule
                    .is_described_in(given, self.replies.compact_documents)
                    && confirms(given, round.reads, round.lookups, round.boxes)
            })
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

fn take_field(output: &mut Value, name: &str) -> Option<Value> {
    output
        .as_object_mut()
        .and_then(|fields| fields.remove(name))
}
