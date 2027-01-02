//! Owns the open document of a running local server. The page applies server
//! messages to itself. An action sequence starts again from the chosen state
//! whenever its observations can no longer be reused.

use super::{
    super::{
        action_replay,
        backend_requests::{MOCKED_ANSWERS, REQUEST_STATES, offered_states},
        evidence_values::record_evidence,
        loaded_fonts::{drawn_fonts, has_font_sheets, has_other_fonts},
        page_errors::{has_failed, page_error_first, threw},
        probe::{converted_output, execute_probe_detailed, execution_job},
        probe_context::{ProbeContext, ProbeFailure, clock_of},
        replay_departure,
        request::{ExecutionPreparation, PrepareModelRequest},
        runtime_fonts,
        shown_state::{blank_picture, is_empty_page, note_empty_page, note_unmounted_page},
    },
    BridgeStop, ExecutedRun, LayoutBridge, PreparedExpansion,
    answers::Refuted,
    document_files,
    first_run::{FirstRun, RecoveredReads, layout_options},
    layout_bridge::{KnownGeometry, TakeEarly, snapshot_routes},
    open_layout::{LoadedFonts, OpenDocument, Work},
    opening,
    plan::{ExecutionPlan, plan_execution},
    stop::Stop,
};
use crate::served_inputs::{
    ServedFacts, ServedInput, ServedInputs, are_as_loaded, loaded_by_words, lost, refusal,
};
use crate::served_words::{Variation, compare};
use dui_core::source_model::SourceModel;
use dui_expand::ExpandedModel;
use dui_layout::BoxTree;
use dui_ports::{
    BrowserlessExecutionJob, BrowserlessExecutionOutput, FollowEnd, FollowRevision, FollowStep,
    Renderer as _, Words,
};
use serde_json::{Value, json};
use std::{
    borrow::Cow,
    cell::Cell,
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError, atomic::AtomicBool},
    time::Instant,
};

/// A picture whose sizes the page that was to stay open does not have.
#[derive(Clone, Copy)]
pub struct Unconfirmed {
    /// The time at which its clock stood.
    pub(crate) at: i64,
    pub(crate) had_errors: bool,
}

/// What a served document came to.
pub enum ServedStep<'a> {
    /// The server said something, which the page takes in now.
    Heard(Words),
    /// A settled document, or why it has none, and how long its steps took.
    Settled(Box<ExecutionPreparation<'a>>, Value, Option<FollowRevision>),
    /// A document that runs again, because its scripts asked for sizes that were not known. What
    /// it comes to with them follows.
    Early(Box<ExecutionPreparation<'a>>, Value),
    /// The server said something that changed nothing in the document.
    Unchanged(FollowRevision),
    /// The page that stays open is open, and what it loaded, when it says so. What it came to is
    /// the last settled document.
    Opened(Option<Box<ServedFacts>>, FollowRevision),
    /// The page that was opened to stay open is no such page, for this reason, or what it came to
    /// later lacks something that it asked for. Another one follows.
    Refused {
        reason: String,
        /// The picture, when its sizes are the reason.
        unconfirmed: Option<Unconfirmed>,
    },
    /// The open page hears the server from now on. What the server said before is lost.
    Listens(FollowRevision),
    /// The page has loaded `inputs`, computes for long already and takes in nothing more until
    /// `over` is set.
    Computing {
        inputs: ServedInputs,
        over: Arc<AtomicBool>,
    },
    /// The page has said nothing for a while.
    Quiet,
}

impl ServedStep<'_> {
    /// Only the live worker has a queue. A one-shot opening has no receipt.
    fn through(mut self, revision: FollowRevision) -> Self {
        if let Self::Settled(_, _, stamp) = &mut self {
            *stamp = Some(revision);
        }
        self
    }
}

pub(super) type Take<'t> = &'t mut dyn FnMut(ServedStep<'_>) -> bool;

/// Executes the served document and gives what it comes to, also every later state, until `take`
/// answers false.
pub(super) fn follow_page(
    model: &SourceModel,
    request: &PrepareModelRequest<'_>,
    take: Take<'_>,
) -> Result<FollowEnd, String> {
    let mut plan = plan_execution(model, request).map_err(reason_of)?;
    let started = Instant::now();
    // This run also answers the page's own requests: remote styles, fonts and mocked data.
    let Some(result) = watched_opening(model, request, &mut plan, take) else {
        return Ok(FollowEnd::Stopped);
    };
    let chosen = match result {
        Ok(chosen) => chosen,
        Err(failure) => {
            take(failed(model, request, failure));
            return Ok(FollowEnd::Closed);
        }
    };
    let state = chosen.state_name(request.state).map(str::to_owned);
    let FirstRun {
        mut active,
        output,
        model: executed,
        recovered,
    } = chosen.run;
    active.known_stylesheets = Some(Arc::default());
    let known = Mutex::default();
    let document = ServedDocument {
        model,
        request,
        state: state.as_deref(),
        plan: &plan,
        active: &active,
        recovered: &recovered,
        known: &known,
    };
    let times = json!({ "loadMs": milliseconds(started) });
    let (first, output) = document.settled(output, executed, times, Some(&mut *take));
    if !take(first) {
        return Ok(FollowEnd::Stopped);
    }
    document.follow(Some(output), take)
}

/// Keep the initial probe bounded while the follower checks its inputs for repairs.
/// Only this attempt is cancelled when a newer save overtakes it.
fn watched_opening(
    model: &SourceModel,
    request: &PrepareModelRequest<'_>,
    plan: &mut ExecutionPlan,
    take: Take<'_>,
) -> Option<Result<super::session_search::Chosen, ProbeFailure>> {
    use std::{
        sync::{atomic::Ordering, mpsc},
        thread,
        time::Duration,
    };
    let Some(cancel) = plan.context.cancellation.clone() else {
        return Some(opening::open(model, request, plan));
    };
    let attempt = Arc::new(AtomicBool::new(cancel.load(Ordering::SeqCst)));
    let (send, receive) = mpsc::channel();
    let send = Arc::new(send);
    // Cloned probe contexts must not keep the receiver waiting after open returns.
    plan.context.opening_watch = Some(Arc::downgrade(&send));
    plan.context.cancellation = Some(attempt.clone());
    let result = thread::scope(|scope| {
        let plan = &*plan;
        let running = scope.spawn(move || {
            let _until_done = send;
            opening::open(model, request, plan)
        });
        loop {
            match receive.recv_timeout(Duration::from_millis(25)) {
                Ok((output, over)) => {
                    let inputs = ServedFacts::of(&output).inputs;
                    if !take(ServedStep::Computing { inputs, over }) {
                        attempt.store(true, Ordering::SeqCst);
                        return None;
                    }
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
            if cancel.load(Ordering::SeqCst) {
                attempt.store(true, Ordering::SeqCst);
                return None;
            }
        }
        Some(running.join().expect("opening worker"))
    });
    plan.context.opening_watch = None;
    plan.context.cancellation = Some(cancel);
    let mut result = result?;
    if let Ok(chosen) = &mut result {
        chosen.run.active.opening_watch = None;
        chosen.run.active.cancellation = plan.context.cancellation.clone();
    }
    Some(result)
}

pub(super) struct ServedDocument<'a> {
    pub(super) model: &'a SourceModel,
    pub(super) request: &'a PrepareModelRequest<'a>,
    /// The state that the page is in, with a session that was found for it.
    pub(super) state: Option<&'a str>,
    pub(super) plan: &'a ExecutionPlan,
    pub(super) active: &'a ProbeContext,
    pub(super) recovered: &'a RecoveredReads,
    pub(super) known: &'a Mutex<KnownGeometry>,
}

impl<'a> ServedDocument<'a> {
    /// Opens the document again and keeps it open. It is told the sizes that are known, and begins
    /// as the one with the report `drawn`, unless the server has something else by now.
    pub(super) fn follow(&self, drawn: Option<Value>, take: Take<'_>) -> Result<FollowEnd, String> {
        let opened_well = drawn.as_ref().is_none_or(|output| !has_failed(output));
        let fonts = LoadedFonts::default();
        if let Some(output) = &drawn {
            fonts.take_in(runtime_fonts::blobs(output));
        }
        let shown_replay = drawn.as_ref().and_then(|o| o.get("replay")).cloned();
        let shown = drawn;
        let drawn = shown.as_ref().map(document_text);
        let unconfirmed = shown.as_ref().and_then(|output| {
            Some(Unconfirmed {
                at: clock_of(output)?,
                had_errors: has_failed(output),
            })
        });
        let folder = tempfile::tempdir().map_err(|error| error.to_string())?;
        let given = self.given(folder.path())?;
        let mut is_opening = true;
        // What the page last came to while it does not hear the server yet, when that has fonts.
        let mut unheard = None;
        let mut refuted = false;
        let mut replay_again = false;
        let mut observation = None;
        let mut clock = None;
        let replaying = self.active.state.get(action_replay::BINDING).is_some();
        // The page that stays open is the screen, so it takes no step that leaves it.
        let earlier = shown_replay
            .as_ref()
            .and_then(|replay| replay_departure::context_of_drawn(self.active, replay));
        let active = earlier.as_ref().unwrap_or(self.active);
        let mut layout = self.layout(active, shown.as_ref().unwrap_or(&Value::Null), &fonts);
        // The page stays open for long, and the report is large.
        drop(shown);
        let job = execution_job(active, given);
        let end = dui_render_browserless::BrowserlessRenderer::new()
            .follow_browserless(&job, layout.as_mut().map(|it| it as _), &mut |step| {
                let opening = is_opening || matches!(step, FollowStep::Listens(_));
                let mut settled = |result: BrowserlessExecutionOutput, revision: FollowRevision| {
                    // A page that failed takes in the repair only while it stays open. What it
                    // draws until then has other sizes.
                    let waits_for_repair = opened_well && has_failed(&result.output);
                    let same_fonts = fonts.take_in(runtime_fonts::blobs(&result.output));
                    let step = self.changed(active, result).through(revision);
                    if !same_fonts {
                        let reason = "the page loaded a font after it measured itself";
                        self.known().refuted.get_or_insert_with(|| Refuted {
                            reason: reason.to_owned(),
                            is_unanswered: false,
                        });
                    }
                    let why = self.known().refuted.clone().filter(|_| !waits_for_repair);
                    refuted = why.is_some();
                    // A save can reach the opening page before it listens. If the sizes it
                    // reused no longer fit, only the fresh execution can confirm the picture.
                    // Later, a picture with other sizes shows at once, but not one that lacks what
                    // the page got no answer for.
                    if let Some(why) = why
                        && (opening || why.is_unanswered)
                        && matches!(&step, ServedStep::Settled(page, _, _) if page.failure.is_none())
                    {
                        take(ServedStep::Refused {
                            reason: why.reason,
                            unconfirmed,
                        });
                        return false;
                    }
                    take(step) && !refuted
                };
                match step {
                    FollowStep::Settled(result, _)
                        if action_replay::needs_fresh_page(&active.state, &result.output)
                            || self.leaves_unseen(active, &result.output) =>
                    {
                        if opening {
                            let reason = "the steps that lead to the screen came to something else";
                            take(ServedStep::Refused {
                                reason: reason.to_owned(),
                                unconfirmed: None,
                            });
                        }
                        replay_again = true;
                        false
                    }
                    FollowStep::Settled(result, revision) if std::mem::take(&mut is_opening) => {
                        if replaying {
                            observation = replay_observation(&result.output);
                            clock = clock_of(&result.output);
                        }
                        let is_drawn = drawn.as_ref() == Some(&document_text(&result.output))
                            && action_replay::matches_opening(
                                &active.state,
                                shown_replay.as_ref(),
                                &result.output,
                            );
                        let facts = ServedFacts::of(&result.output);
                        unheard = has_font_sheets(&result.output).then(|| result.clone());
                        (is_drawn || settled(result, revision.clone()))
                            && take(ServedStep::Opened(Some(Box::new(facts)), revision))
                    }
                    FollowStep::Settled(result, revision) => {
                        if unheard.is_some() {
                            unheard = Some(result.clone());
                        }
                        settled(result, revision)
                    }
                    FollowStep::Heard(words) => take(ServedStep::Heard(words)),
                    FollowStep::Listens(revision) => {
                        // The page does not ask the server for these fonts, so nothing else tells
                        // of one that came before this.
                        let other = unheard.take().filter(|result| {
                            has_other_fonts(
                                self.model,
                                &result.output,
                                &active.app_root,
                                active.known_stylesheets.as_deref(),
                                &self.known().fonts,
                            )
                        });
                        other.is_none_or(|result| settled(result, revision.clone()))
                            && take(ServedStep::Listens(revision))
                    }
                    FollowStep::Quiet => take(ServedStep::Quiet),
                    FollowStep::Unchanged(revision) => {
                        // It is told what the opening page was told.
                        let told = self.known().replies.clone();
                        let mut answer = |page: &Value| told.as_ref()?.known(page);
                        // This only asks whether the picture still holds, at the time that it has.
                        let job = BrowserlessExecutionJob {
                            fixed_now: clock,
                            ..job.clone()
                        };
                        if replaying
                            && (!confirms_replay(observation.as_ref(), || {
                                dui_render_browserless::BrowserlessRenderer::new()
                                    .execute_browserless_with_resize(
                                        &job,
                                        told.is_some().then_some(&mut answer),
                                    )
                                    .ok()
                                    .map(|fresh| fresh.output)
                            }, are_as_loaded) || earlier.is_some()
                                && !self.leaves_again(clock, shown_replay.as_ref()))
                        {
                            replay_again = true;
                            return false;
                        }
                        take(ServedStep::Unchanged(revision))
                    }
                    FollowStep::Broken { reason, revision } => {
                        take(
                            refused(self.model, reason, None, &Value::Null)
                                .through(revision.clone()),
                        ) && (!std::mem::take(&mut is_opening)
                            || take(ServedStep::Opened(None, revision)))
                    }
                    FollowStep::Computing { output, over } => {
                        let inputs = ServedFacts::of(&output).inputs;
                        take(ServedStep::Computing { inputs, over })
                    }
                    FollowStep::Stuck { reason, output } => {
                        let reason =
                            format!("{reason}; the page did not come to rest after a change");
                        take(refused(self.model, reason, None, &output))
                    }
                }
            })
            .map_err(|error| error.to_string())?;
        if replay_again {
            return Ok(FollowEnd::Reload);
        }
        // Only a page that opens afresh asks for its sizes again.
        Ok(if refuted { FollowEnd::Renewed } else { end })
    }

    /// Answers what the page measures while it stays open. `output` is what it came to before.
    fn layout<'l>(
        &'l self,
        active: &'l ProbeContext,
        output: &Value,
        loaded: &'l LoadedFonts,
    ) -> Option<OpenDocument<'l>> {
        let options = self.request.expand_options?;
        let (model_path, component) = (self.request.model_path, self.request.component);
        let known = self.known();
        let given = &known.given;
        Some(OpenDocument {
            context: active,
            source: self.model,
            routes: snapshot_routes(self.model, component, active, output),
            options: layout_options(options, active, self.plan.color_scheme),
            model_path,
            loaded,
            repeated: Cell::new(known.replies.clone()),
            has_heard: false,
            compact: (given.as_ref()).is_some_and(|given| given["compactFeedback"] == true),
            work: Work::new(model_path),
        })
    }

    /// Whether the steps of a page that was opened without a picture left its screen. A fresh
    /// opening then runs the steps that stay.
    fn leaves_unseen(&self, active: &ProbeContext, output: &Value) -> bool {
        let has_moves = output["replayMoves"]
            .as_array()
            .is_some_and(|moves| !moves.is_empty());
        has_moves
            && replay_departure::steps_before(
                active,
                self.model,
                self.request.component,
                &mut output.clone(),
            )
            .is_ok_and(|earlier| earlier.is_some())
    }

    /// Whether all steps still lead to the same place. The open page stops before the last one.
    fn leaves_again(&self, clock: Option<i64>, shown: Option<&Value>) -> bool {
        let active = ProbeContext {
            fixed_now: clock,
            ..self.active.clone()
        };
        execute_probe_detailed(
            &active,
            self.model,
            self.request.component,
            None,
            self.plan.input_provenance,
            None,
        )
        .is_ok_and(|(output, _)| output.get("replay") == shown)
    }

    fn changed(&self, active: &ProbeContext, result: BrowserlessExecutionOutput) -> ServedStep<'a> {
        // Neither is a picture, whatever else the document came to.
        let facts = ServedFacts::of(&result.output);
        let refused_script =
            || lost(&facts.refused, &facts.inputs).map(|script| refusal(&script.url));
        if let Some(reason) = facts.message.clone().or_else(refused_script) {
            return refused(self.model, reason, None, &result.output);
        }
        let received = Instant::now();
        let worker = result.output["metrics"]["follow"].clone();
        let converted = converted_output(
            active,
            self.model,
            self.request.component,
            result.output,
            self.plan.input_provenance,
        );
        match converted {
            Ok((output, executed)) => {
                let times = json!({ "worker": worker, "convertMs": milliseconds(received) });
                self.resumed(output, executed, times)
            }
            Err(failure) => failed(self.model, self.request, failure),
        }
    }

    /// Draws a document that was just loaded. It loads again until the sizes that it is told are
    /// those of its layout, and `early` gets what it comes to without them. Also gives the report
    /// of the last execution.
    pub(super) fn settled(
        &self,
        output: Value,
        executed: SourceModel,
        times: Value,
        early: Option<Take<'_>>,
    ) -> (ServedStep<'a>, Value) {
        let run = ExecutedRun::new(output, executed, document_files(self.active));
        self.drawn(run, times, |bridge| bridge, early)
    }

    /// Draws a later state of a document that stays as it is.
    pub(super) fn resumed(
        &self,
        output: Value,
        executed: SourceModel,
        times: Value,
    ) -> ServedStep<'a> {
        let run = ExecutedRun::new(output, executed, document_files(self.active));
        // An error message instead of the page leaves what is known of the page.
        let resuming =
            |bridge: LayoutBridge<'a>| bridge.resuming(std::mem::take(&mut *self.known()));
        self.drawn(run, times, resuming, None).0
    }

    pub(super) fn known(&self) -> MutexGuard<'a, KnownGeometry> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Writes the measurements that the last execution was given into `folder`.
    fn given(&self, folder: &Path) -> Result<Option<PathBuf>, String> {
        let known = self.known();
        let Some(given) = &known.given else {
            return Ok(None);
        };
        let file = folder.join("measurements.json");
        let mut given = given.clone();
        // It repeats the last execution, so it can ask only for what that one could.
        given["asksForLayouts"] = json!(known.replies.is_some());
        let bytes = serde_json::to_vec(&given).map_err(|error| error.to_string())?;
        fs::write(&file, bytes).map_err(|error| error.to_string())?;
        Ok(Some(file))
    }

    /// What the server's own client shows over the page is a reason, not a picture.
    fn drawn(
        &self,
        mut run: ExecutedRun,
        mut times: Value,
        prepared: impl FnOnce(LayoutBridge<'a>) -> LayoutBridge<'a>,
        early: Option<Take<'_>>,
    ) -> (ServedStep<'a>, Value) {
        if let Some(message) = ServedFacts::of(&run.output).message {
            let step = refused(self.model, message, None, &run.output);
            return (step, run.output);
        }
        let started = Instant::now();
        let mut layout = None;
        let expanded = self.request.expand_options.map(|options| {
            let mut bridge = prepared(LayoutBridge::new(
                self.model,
                self.request,
                self.plan,
                self.active,
                options,
                self.recovered,
            ));
            let loaded = times.clone();
            let mut early = early.map(|take| {
                move |run: &ExecutedRun, expanded: ExpandedModel, layout: Option<&BoxTree>| {
                    if !threw(&run.output)
                        && !is_empty_page(&run.output, &expanded.model, options, layout)
                    {
                        // An opening that is over ends at its next step as well.
                        take(early_picture(run, expanded, loaded.clone()));
                    }
                }
            });
            let early = early.as_mut().map(|early| early as TakeEarly<'_>);
            let expanded = bridge.settle(&mut run, self.recovered, early);
            layout = bridge.take_layout();
            let (mut known, steps) = bridge.into_known();
            known.fonts = drawn_fonts(&run.model);
            *self.known() = known;
            times["steps"] = json!(steps);
            expanded
        });
        times["expandMs"] = json!(milliseconds(started));
        let agrees = run.output["layoutBridge"]["converged"].clone();
        // A size that was asked for before the page changed it differs from the last layout, and
        // is no reason against a picture whose runs agreed.
        let known = self.known();
        let refuted = known.refuted.as_ref().filter(|_| agrees != true);
        times["layoutRefutes"] = json!(refuted.map(|it| &it.reason));
        drop(known);
        times["layoutAgrees"] = agrees;
        let expanded = match expanded.transpose() {
            Ok(expanded) => expanded.flatten(),
            Err(stop) => {
                let step = refused(self.model, bridge_reason(stop), None, &run.output);
                return (step, run.output);
            }
        };
        let blank = self.note_requests(&mut run.output, expanded.as_ref(), layout.as_ref());
        if let Some(reason) = blank {
            let evidence = run.output.get("metrics").cloned();
            let step = refused(self.model, reason, evidence, &run.output);
            return (step, run.output);
        }
        // The last execution is the one that the picture shows.
        let served = ServedFacts::of(&run.output);
        let preparation = ExecutionPreparation {
            dependencies: Default::default(),
            cache_reads: Default::default(),
            evidence: run.output.get("metrics").cloned(),
            failure: None,
            expanded: expanded.map(|expanded| PreparedExpansion::Expanded(Box::new(expanded))),
            runtime_fonts: runtime_fonts::blobs(&run.output),
            model: Cow::Owned(run.model),
            served,
        };
        let step = ServedStep::Settled(Box::new(preparation), times, None);
        (step, run.output)
    }

    /// Notes which states the page has beside this one, and gives the reason when there is
    /// nothing to see.
    fn note_requests(
        &self,
        output: &mut Value,
        expanded: Option<&ExpandedModel>,
        layout: Option<&BoxTree>,
    ) -> Option<String> {
        let context = &self.plan.context;
        if let Some(states) = offered_states(self.state, &context.state, output) {
            record_evidence(output, REQUEST_STATES, states);
        }
        if let Some(address) = self.plan.made_up_address() {
            record_evidence(output, MOCKED_ANSWERS, json!([address]));
        }
        let (expanded, options) = expanded.zip(self.request.expand_options)?;
        note_empty_page(output, &expanded.model, options, layout);
        blank_picture(output, self.request)
    }
}

fn early_picture(run: &ExecutedRun, expanded: ExpandedModel, times: Value) -> ServedStep<'_> {
    let preparation = ExecutionPreparation {
        dependencies: Default::default(),
        cache_reads: Default::default(),
        evidence: run.output.get("metrics").cloned(),
        failure: None,
        expanded: Some(PreparedExpansion::Expanded(Box::new(expanded))),
        runtime_fonts: runtime_fonts::blobs(&run.output),
        model: Cow::Borrowed(&run.model),
        served: ServedFacts::of(&run.output),
    };
    ServedStep::Early(Box::new(preparation), times)
}

pub(super) fn milliseconds(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * 1000.0
}

/// What decides whether two executions of a document came to the same picture.
fn document_text(output: &Value) -> (Value, ServedInputs) {
    (output["html"].clone(), ServedFacts::of(output).inputs)
}

/// A server message can replace only an event handler. Its document can
/// still look identical while the same action now has a different effect.
/// Recheck the bounded case in a one-shot worker, keeping the subscription
/// open on a heartbeat. A failed recheck also requires a fresh opening.
///
/// Some servers write a new id into each document. When the document of the fresh page differs,
/// another page tells which words belong to the request. No other word may differ.
fn confirms_replay(
    original: Option<&ReplayObservation>,
    mut rerun: impl FnMut() -> Option<Value>,
    are_as_loaded: impl FnOnce(&ServedInputs) -> bool,
) -> bool {
    let mut observe = || rerun().as_ref().and_then(replay_observation);
    let Some((original, fresh)) = original.zip(observe()) else {
        return false;
    };
    // The page can have heard a word while it opened, and loaded a file for it. A fresh one does
    // not hear that again. Such a file counts only when the server has something else by now.
    let mut inputs = original.inputs.clone();
    let of_words = inputs
        .extract_if(.., |input, _| {
            original.of_words.contains(input) && !fresh.inputs.contains_key(input)
        })
        .collect::<ServedInputs>();
    let is_same = original.facts == fresh.facts && inputs == fresh.inputs
        || !documents(&inputs).eq(documents(&fresh.inputs))
            && observe().is_some_and(|again| {
                let [now, again] = [&fresh, &again].map(|it| observed_text(&it.facts, &it.inputs));
                let compared = compare(&observed_text(&original.facts, &inputs), &now, &again);
                compared == Variation::Request.into()
            });
    is_same && (of_words.is_empty() || are_as_loaded(&of_words))
}

fn documents(inputs: &ServedInputs) -> impl Iterator<Item = (&ServedInput, &Option<String>)> {
    inputs.iter().filter(|(input, _)| input.is_document())
}

/// All that was observed as one text, to compare it word for word.
fn observed_text(facts: &Value, inputs: &ServedInputs) -> String {
    let inputs = inputs
        .iter()
        .map(|(input, digest)| json!([input.url, input.destination, digest]))
        .collect::<Vec<_>>();
    json!([facts, inputs]).to_string()
}

struct ReplayObservation {
    inputs: ServedInputs,
    /// Those that it loaded only for a word of the opening.
    of_words: BTreeSet<ServedInput>,
    facts: Value,
}

fn replay_observation(output: &Value) -> Option<ReplayObservation> {
    let facts = output.get("replayFacts")?.as_array()?;
    if facts.is_empty() || output["completedWithoutFatalError"] != true {
        return None;
    }
    Some(ReplayObservation {
        inputs: ServedFacts::of(output).inputs,
        of_words: loaded_by_words(output),
        facts: json!({
            "steps":facts,
            "tree":output["tree"],
            "url":output["settledUrl"],
            "time":output["timeStates"]["selection"],
            "network":output["network"],
            "stylesheets":output["stylesheets"],
        }),
    })
}

/// The step of an execution that gave no document.
pub(super) fn failed<'a>(
    model: &'a SourceModel,
    request: &PrepareModelRequest<'_>,
    mut failure: ProbeFailure,
) -> ServedStep<'a> {
    note_unmounted_page(&mut failure, request.state);
    let output = failure.output.unwrap_or_default();
    let reason = page_error_first(failure.reason, &output);
    refused(model, reason, failure.evidence, &output)
}

fn refused<'a>(
    model: &'a SourceModel,
    reason: String,
    evidence: Option<Value>,
    output: &Value,
) -> ServedStep<'a> {
    let preparation = ExecutionPreparation {
        dependencies: Default::default(),
        cache_reads: Default::default(),
        model: Cow::Borrowed(model),
        evidence,
        failure: Some(reason),
        expanded: None,
        runtime_fonts: Default::default(),
        served: ServedFacts::of(output),
    };
    ServedStep::Settled(Box::new(preparation), Value::Null, None)
}

pub(super) fn reason_of(stop: Stop) -> String {
    match stop {
        Stop::Fallback { reason, .. } => reason,
        Stop::Failure((_, error)) => error["reason"].as_str().unwrap_or("failed").to_owned(),
    }
}

fn bridge_reason(stop: BridgeStop) -> String {
    match stop {
        BridgeStop::Probe(failure) => failure.reason,
        BridgeStop::Unproven { reason, .. } => reason,
        BridgeStop::Failure((_, error)) => error["reason"].as_str().unwrap_or("failed").to_owned(),
    }
}

#[cfg(test)]
mod replay_tests {
    use super::*;

    fn nothing_more(_: &ServedInputs) -> bool {
        panic!("nobody has to ask the server")
    }

    #[test]
    fn an_unchanged_message_cannot_keep_a_different_handler_or_observation() {
        let page = json!({
            "tree":{"text":"Busy"},
            "completedWithoutFatalError":true,
            "replayFacts":[{"index":0,"result":"dispatched"}],
            "served":{"inputs":[{"url":"http://127.0.0.1/app.js","destination":"script","sha256":"one"}]}
        });
        let before = replay_observation(&page);
        assert!(confirms_replay(
            before.as_ref(),
            || Some(page.clone()),
            nothing_more
        ));
        let mut updated = page.clone();
        updated["served"]["inputs"][0]["sha256"] = json!("two");
        assert!(!confirms_replay(
            before.as_ref(),
            || Some(updated.clone()),
            nothing_more
        ));
        let mut different = page.clone();
        different["replayFacts"][0]["result"] = json!("disabled");
        assert!(!confirms_replay(
            before.as_ref(),
            || Some(different.clone()),
            nothing_more
        ));
        assert!(!confirms_replay(before.as_ref(), || None, nothing_more));
        assert!(!confirms_replay(None, || Some(page.clone()), nothing_more));
    }

    #[test]
    fn only_words_that_differ_with_each_request_leave_a_replayed_page_open() {
        let page = |id: &str, digest: &str, label: &str| {
            json!({
                "tree":{"script":format!("self.request = '{id}'"),"text":label},
                "completedWithoutFatalError":true,
                "replayFacts":[{"index":0,"result":"dispatched"}],
                "served":{"inputs":[{"url":"http://127.0.0.1/","destination":"document","sha256":digest}]}
            })
        };
        let before = replay_observation(&page("k3x9f0aa", "11aa", "Count 1"));
        let confirms = |label: &str| {
            let mut fresh = [
                page("p0a1z7bb", "22bb", label),
                page("z8q7w1cc", "33cc", label),
            ]
            .into_iter();
            confirms_replay(before.as_ref(), || fresh.next(), nothing_more)
        };
        assert!(confirms("Count 1"));
        assert!(!confirms("Count 2"), "the click does something else now");
        assert!(!confirms("Sum 1"));
        // A handler within the document can be all that was edited.
        let fresh = [("p0a1z7bb", "22bb"), ("z8q7w1cc", "33cc")].map(|(id, digest)| {
            let mut page = page(id, digest, "Count 1");
            page["tree"]["script"] = json!(format!("self.request = '{id}'; add(2)"));
            page
        });
        let mut edited = fresh.into_iter();
        let mut before = page("k3x9f0aa", "11aa", "Count 1");
        before["tree"]["script"] = json!("self.request = 'k3x9f0aa'; add(1)");
        let before = replay_observation(&before);
        assert!(!confirms_replay(
            before.as_ref(),
            || edited.next(),
            nothing_more
        ));
    }

    #[test]
    fn a_file_of_an_opening_word_counts_only_when_the_server_has_another_one_now() {
        let input = |name: &str| json!({"url":format!("http://127.0.0.1/{name}"),"destination":"script","sha256":"one"});
        let fresh = json!({
            "completedWithoutFatalError":true,
            "replayFacts":[{"index":0,"result":"dispatched"}],
            "served":{"inputs":[input("app.js")]}
        });
        let mut page = fresh.clone();
        page["served"]["inputs"] = json!([input("app.js"), input("hello.js")]);
        page["served"]["inputsBeforeWords"] = json!([input("app.js")]);
        let before = replay_observation(&page);
        for is_same in [true, false] {
            let confirmed = confirms_replay(
                before.as_ref(),
                || Some(fresh.clone()),
                |asked| {
                    let urls: Vec<_> = asked.keys().map(|input| input.url.as_str()).collect();
                    assert_eq!(urls, ["http://127.0.0.1/hello.js"]);
                    is_same
                },
            );
            assert_eq!(confirmed, is_same);
        }
        // The page loaded it by itself, so the fresh one is another page.
        page["served"]["inputsBeforeWords"] = page["served"]["inputs"].clone();
        let before = replay_observation(&page);
        assert!(!confirms_replay(
            before.as_ref(),
            || Some(fresh.clone()),
            nothing_more
        ));
    }
}
