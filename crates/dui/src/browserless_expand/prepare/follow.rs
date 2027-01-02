//! Owns the open document of a running local server. The page applies server
//! messages to itself. An action sequence starts again from the chosen state
//! whenever its observations can no longer be reused.

mod replay;

use super::{
    super::{
        action_replay,
        backend_requests::{MOCKED_ANSWERS, REQUEST_STATES, offered_states},
        evidence_values::record_evidence,
        live_snapshots,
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
    live_replies::LiveReplies,
    open_layout::{LoadedFonts, OpenDocument, Work},
    opening,
    plan::{ExecutionPlan, plan_execution},
    stop::Stop,
};
use crate::served_inputs::{ServedFacts, ServedInputs, are_as_loaded, lost, refusal};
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

/// A progress notice can wait behind a replay of the previous batch.
/// Check its own worker flag again just before telling the viewer.
fn report_computing(output: &Value, over: Arc<AtomicBool>, take: Take<'_>) -> bool {
    let inputs = ServedFacts::of(output).inputs;
    over.load(std::sync::atomic::Ordering::SeqCst) || take(ServedStep::Computing { inputs, over })
}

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
                    if !report_computing(&output, over, take) {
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
        let check_sizes = opened_well && drawn.as_ref().is_some_and(replay_needs_layout);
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
        let mut observation: Option<replay::ReplayObservation> = None;
        let mut clock = None;
        let mut hidden_at_open = false;
        let mut rechecks = replay::Rechecks::default();
        let replaying = self.active.state.get(action_replay::BINDING).is_some();
        // The page that stays open is the screen, so it takes no step that leaves it.
        let earlier = shown_replay
            .as_ref()
            .and_then(|replay| replay_departure::context_of_drawn(self.active, replay));
        let active = earlier.as_ref().unwrap_or(self.active);
        let mut layout = self.layout(active, shown.as_ref().unwrap_or(&Value::Null), &fonts);
        let mut handoff = {
            let mut known = self.known();
            known.drawn_document.take().and_then(|document| {
                replay::Drawn::of(
                    shown.as_ref()?,
                    |url| (active.base_url == url).then(|| Arc::unwrap_or_clone(document)),
                    &known.hidden_scripts,
                )
            })
        };
        // The page stays open for long, and the report is large.
        drop(shown);
        let job = execution_job(active, given);
        let observe = |report: &Value| {
            replay::replay_observation(
                report,
                |url| {
                    (job.served && job.base_url == url)
                        .then(|| fs::read(&job.html).ok())
                        .flatten()
                },
                |page, path| self.script_hidden_at_move(page, path, active) == Some(true),
            )
        };
        let repeat = |clock, told: Option<&LiveReplies>| {
            let job = BrowserlessExecutionJob {
                fixed_now: clock,
                ..job.clone()
            };
            let mut answer = |page: &Value| told?.known(page);
            dui_render_browserless::BrowserlessRenderer::new()
                .execute_browserless_with_resize(&job, told.is_some().then_some(&mut answer))
                .ok()
                .and_then(|fresh| observe(&fresh.output))
        };
        let end = dui_render_browserless::BrowserlessRenderer::new()
            .follow_browserless(&job, layout.as_mut().map(|it| it as _), &mut |step| {
                let opening = is_opening || matches!(step, FollowStep::Listens(_));
                let mut settled = |result: BrowserlessExecutionOutput, revision: FollowRevision, checking: bool| {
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
                    // A matching replay already has a picture. If its sizes still disagree,
                    // keep that picture partial and the connection open for the next save.
                    if checking && same_fonts
                        && let ServedStep::Settled(page, times, _) = &step
                        && page.failure.is_none()
                        && (why.is_some() || times["layoutAgrees"] != true)
                    {
                        return true;
                    }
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
                let step = if !opening && opened_well && earlier.is_none() {
                    replay::after_message(step, observation.as_ref())
                } else {
                    step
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
                            observation = observe(&result.output);
                            clock = clock_of(&result.output);
                        }
                        let is_drawn = if !action_replay::matches_opening(
                            &active.state,
                            shown_replay.as_ref(),
                            &result.output,
                        ) {
                            false
                        } else if drawn.as_ref() == Some(&document_text(&result.output)) {
                            true
                        } else if opened_well && earlier.is_none()
                            && let Some(first) = handoff.take()
                            && let Some(seen) = &observation
                        {
                            let told = self.known().replies.clone();
                            let unchanged = || {
                                told.as_ref().is_none_or(|reply| reply.files_are_unchanged())
                            };
                            unchanged()
                                && first.confirms(seen, || repeat(clock, told.as_deref()))
                                && unchanged()
                        } else {
                            false
                        };
                        let facts = ServedFacts::of(&result.output);
                        unheard = has_font_sheets(&result.output).then(|| result.clone());
                        let ready = opening_ready(is_drawn, check_sizes, &facts, |checking| {
                            settled(result, revision.clone(), checking)
                        });
                        if let Some(seen) = &observation {
                            // Use the layout of this opening, never a later picture at the same path.
                            hidden_at_open = seen.name_is_hidden(&self.known().hidden_scripts);
                        }
                        ready && take(ServedStep::Opened(Some(Box::new(facts)), revision))
                    }
                    FollowStep::Settled(result, revision) => {
                        if unheard.is_some() {
                            unheard = Some(result.clone());
                        }
                        settled(result, revision, false)
                    }
                    FollowStep::Heard(words) => take(ServedStep::Heard(words)),
                    FollowStep::Listens(revision) => {
                        // The page does not ask the server for these fonts, so nothing else tells
                        // of one that came before this.
                        let other = unheard.take().filter(|result| {
                            has_other_fonts(
                                self.model,
                                &result.output,
                                active,
                                &self.known().fonts,
                            )
                        });
                        other.is_none_or(|result| settled(result, revision.clone(), false))
                            && take(ServedStep::Listens(revision))
                    }
                    FollowStep::Quiet => take(ServedStep::Quiet),
                    FollowStep::Unchanged(revision) => {
                        if replaying {
                            let told = self.known().replies.clone();
                            let inputs_still_match = || {
                                told.as_ref().is_none_or(|reply| reply.files_are_unchanged())
                            };
                            // Compare at the time of the displayed picture on both runs.
                            let rerun = || repeat(clock, told.as_deref());
                            let decision = if inputs_still_match() {
                                rechecks.check(
                                    &revision,
                                    observation.as_ref(),
                                    hidden_at_open,
                                    rerun,
                                    are_as_loaded,
                                )
                            } else {
                                replay::Decision::Reopen
                            };
                            // Keep the pending picture and the news for the next batch.
                            // An unfinished comparison cannot confirm either one.
                            let confirmed = match decision {
                                replay::Decision::Superseded => return true,
                                replay::Decision::Reopen => false,
                                replay::Decision::Confirmed => inputs_still_match()
                                    && (earlier.is_none()
                                        || self.leaves_again(clock, shown_replay.as_ref())),
                            };
                            if !confirmed {
                                replay_again = true;
                                return false;
                            }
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
                        report_computing(&output, over, take)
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

    /// A script hidden after the last click may have been visible at a previous
    /// step. Resolve that page in its own document and cascade. A missing report
    /// or failed conversion is never proof that a literal was hidden.
    fn script_hidden_at_move(
        &self,
        page: &Value,
        path: &str,
        active: &ProbeContext,
    ) -> Option<bool> {
        if active.is_cancelled() || !page["stylesheets"].is_array() {
            return None;
        }
        let options = layout_options(self.request.expand_options?, active, self.plan.color_scheme);
        let mut fonts = crate::archive_text::FontSession::executing(self.request.model_path);
        live_snapshots::script_hidden_on_page(
            self.model,
            self.request.component,
            active,
            page,
            &options,
            &mut fonts,
            path,
        )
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
            if self.active.state.get(action_replay::BINDING).is_some() {
                known.hidden_scripts = expanded
                    .as_ref()
                    .ok()
                    .and_then(Option::as_ref)
                    .and_then(|page| {
                        super::super::live_snapshots::hidden_scripts(
                            &page.model,
                            self.request.component,
                        )
                    })
                    .unwrap_or_default();
            }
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

/// Matching a replay proves what the click did, not that the first layout agreed.
fn replay_needs_layout(output: &Value) -> bool {
    output["layoutBridge"]["converged"] == false
        && output["replay"]["steps"]
            .as_array()
            .is_some_and(|steps| !steps.is_empty())
}

fn opening_ready(
    matched: bool,
    check_sizes: bool,
    facts: &ServedFacts,
    settle: impl FnOnce(bool) -> bool,
) -> bool {
    if matched && (!check_sizes || facts.has_errors) {
        return true;
    }
    settle(matched)
}

/// What decides whether two executions of a document came to the same picture.
fn document_text(output: &Value) -> (Value, ServedInputs) {
    (output["html"].clone(), ServedFacts::of(output).inputs)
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

#[test]
fn a_delayed_notice_only_reports_work_that_is_still_running() {
    let output = json!({"served":{"inputs":[
        {"url":"http://127.0.0.1/app.js","destination":"script","sha256":"abc"}
    ]}});
    let finished = Arc::new(AtomicBool::new(true));
    assert!(report_computing(&output, finished, &mut |_| {
        panic!("a finished batch marked the picture as computing")
    }));

    let active = Arc::new(AtomicBool::new(false));
    let mut notified = false;
    let mut stop = |step: ServedStep<'_>| {
        let ServedStep::Computing { inputs, over } = step else {
            panic!("expected a progress notice");
        };
        assert!(Arc::ptr_eq(&active, &over));
        assert_eq!(inputs.len(), 1);
        notified = true;
        false
    };
    assert!(!report_computing(&output, Arc::clone(&active), &mut stop));
    assert!(notified);
}
