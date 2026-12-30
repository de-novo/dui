//! Executes the page that the server has for a screen, once or as long as the screen is shown.

use super::{
    Condition, Inner, LiveState, Openness, Outcome, ended,
    follower::{Follower, Found, Refused},
    kept::Restylable,
    repair::{Ended, has_changed, unless_repaired, wait_for_repair},
};
use crate::{
    browserless_expand::{
        self, ExecuteOptions, ExecutionPreparation, KeptDocument, PrepareModelRequest,
        PreparedExpansion, ServedStep, StaysOpen,
    },
    restyle::{Restyle, SheetSwaps},
    served_inputs::{ServedFacts, ServedInputs, digest, keeps_updates},
    served_page::ServedPage,
    served_texts::PackedText,
    viewer::{
        executed_card::{executed_card, expansion_request},
        execution::ExecutionWork,
    },
};
use dui_core::source_model::{SourceModel, share_styles};
use dui_expand::ExpandOptions;
use dui_ports::{FollowEnd, FollowRevision, Words};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError, atomic::AtomicBool},
    thread,
    time::{Duration, Instant, SystemTime},
};

const RETRY: Duration = Duration::from_secs(1);
/// What the page of a screen says while it is opened and stays open.
pub(super) enum PageStep {
    Heard(Words),
    /// It cannot stay open, and what it came to is no picture.
    Refused(String),
    Unchanged(FollowRevision),
    /// The end of an execution and the stylesheets of the document.
    Settled(Outcome, Vec<Arc<str>>, Option<FollowRevision>),
    /// The page before its scripts know all sizes that they ask for. The final one follows.
    Early(Arc<[u8]>, Value),
    Opened(Option<Box<ServedFacts>>, FollowRevision),
    Listens(FollowRevision),
    /// Nothing to show or to say yet.
    Pending,
    /// It has loaded `inputs`, computes for long already and takes in nothing more until `over` is
    /// set. It has come to nothing yet.
    Computing {
        inputs: ServedInputs,
        over: Arc<AtomicBool>,
    },
    /// It has said nothing for a while.
    Quiet,
}

pub(super) type TakeStep<'t> = &'t mut dyn FnMut(PageStep) -> bool;

/// Follows the page of `screen` until `cancel`, over reloads and restarts of the server.
pub(super) fn follow(inner: &Inner, screen: &str, cancel: &Arc<AtomicBool>) {
    let origin = &inner.common.origin;
    let say = |condition: Condition| say(inner, screen, condition, cancel);
    let folder = tempfile::tempdir().ok();
    let opened_with = folder.map(|folder| (folder.path().join("opened-with"), folder));
    let opened_with = opened_with.as_ref().map(|(file, _)| file.as_path());
    // A page that was kept for the picture saves the first one of two executions.
    let mut is_kept_right = true;
    let mut missed = ServedInputs::new();
    let refused = Refused::default();
    // The page that did not come to rest before this one.
    let mut stuck: Option<Ended> = None;
    // What the last page had loaded that ended for a newer save. The next one is not to: see
    // `run_to_the_end`.
    let mut overtaken: Option<ServedInputs> = None;
    let mut refusals = Refusals::default();
    while !ended(cancel) {
        inner.change(cancel, |state| state.page = Openness::Opening);
        let before = stuck.take();
        let opening = Opening {
            generation: cancel,
            opened_with,
            is_kept_right,
            known: &missed,
            refused: &refused,
            overtaken: overtaken.as_ref(),
        };
        let run = |attempt: &Arc<AtomicBool>, at_rest: &AtomicBool| {
            open(inner, screen, opening, attempt, at_rest)
        };
        let end = unless_repaired(inner, screen, before.as_ref(), cancel, run);
        is_kept_right = false;
        // A page that ended takes nothing in any more.
        let mut took_in = false;
        inner.change(cancel, |state| took_in = state.page_ended());
        let Some((found, end)) = end else {
            continue;
        };
        let is_overtaken = found.overtaken.is_some();
        if is_overtaken || found.is_whole {
            overtaken = found.overtaken;
        }
        if let Some(script) = found.lost {
            wait_for_repair(origin, &script, cancel);
            continue;
        }
        if is_overtaken {
            // In this order the old picture is at no time called current.
            say(Condition::Loading);
            inner.change(cancel, |state| state.server_spoke());
            continue;
        }
        if let Some(newly_missed) = found.missed {
            is_kept_right = true;
            missed.extend(newly_missed);
            say(Condition::Loading);
            continue;
        }
        if !found.was_open && matches!(end, Ok(FollowEnd::Renewed | FollowEnd::Reload)) {
            let page = found.last.clone().unwrap_or_else(|| {
                let pictured = inner.lock().map(|state| state.screens.loaded(screen));
                Ended::drawn(pictured.unwrap_or_default())
            });
            if refusals.are_enough(&page.loaded) {
                let reason = found
                    .refused
                    .as_deref()
                    .unwrap_or("it came to another page");
                say(Condition::Failed(format!(
                    "the page cannot be kept open: {reason}; it is opened again after a change"
                )));
                while !ended(cancel) && !has_changed(inner, screen, &page, &|| !ended(cancel)) {}
                say(Condition::Loading);
                inner.change(cancel, LiveState::server_spoke);
                refusals = Refusals::default();
                continue;
            }
        }
        match end {
            Ok(FollowEnd::Stopped) => return,
            // The server asked for the whole page again.
            Ok(FollowEnd::Reload) => {
                inner.change(cancel, LiveState::listen_afresh);
                say(Condition::Loading);
            }
            // What the page came to lacks something, so the picture is still the one before it.
            Ok(FollowEnd::Renewed) if found.was_open && found.refused.is_some() => {
                say(Condition::Loading)
            }
            // The picture is right while a fresh page opens, but not what was wrong before.
            Ok(FollowEnd::Renewed) => {
                inner.change(cancel, |state| {
                    let revision = state.revision;
                    state.screens.forget_failure(screen, revision);
                });
            }
            Ok(FollowEnd::Closed) => {
                let last = found.last.filter(|_| !took_in);
                after_the_end(inner, screen, last, cancel);
            }
            // A new page may do better, but not twice with the same files.
            Ok(FollowEnd::Stuck) => {
                let same = |page: &Ended| before.is_some_and(|it| it.loaded == page.loaded);
                stuck = found.last.filter(|page| {
                    !same(page) || !has_changed(inner, screen, page, &|| !ended(cancel))
                });
            }
            Err(_) if ended(cancel) => return,
            Err(reason) => {
                say(Condition::Failed(reason));
                thread::sleep(RETRY);
            }
        }
    }
}

/// The pages in a row that ended before they were open, all of the same files.
#[derive(Default)]
struct Refusals {
    loaded: ServedInputs,
    count: usize,
}

impl Refusals {
    /// A busy machine or a save can be the reason once or twice.
    const LIMIT: usize = 3;

    /// Counts a page that `loaded` these. True when the next one would only do the same.
    fn are_enough(&mut self, loaded: &ServedInputs) -> bool {
        if self.count == 0 || self.loaded != *loaded {
            self.loaded.clone_from(loaded);
            self.count = 0;
        }
        self.count += 1;
        self.count >= Self::LIMIT
    }
}

fn say(inner: &Inner, screen: &str, condition: Condition, cancel: &AtomicBool) {
    inner.change(cancel, |state| {
        let revision = state.revision;
        state.screens.set_condition(screen, condition, revision);
    });
}

/// What the page of a screen is opened with.
#[derive(Clone, Copy)]
struct Opening<'a> {
    /// Shared across retries, cancelled on removal or reselection.
    generation: &'a AtomicBool,
    /// Where it writes what it had at its start, for a later page in its place.
    opened_with: Option<&'a Path>,
    /// The page that was kept for the picture can be opened again.
    is_kept_right: bool,
    /// The answers that pages before it missed.
    known: &'a ServedInputs,
    /// Since when no picture was shown because newer saves came.
    refused: &'a Refused,
    /// What the page before it had loaded, which ended for a newer save. This one goes on then.
    overtaken: Option<&'a ServedInputs>,
}

/// Opens the page of `screen` and keeps it open until `cancel` or until it ends. Sets `at_rest` as
/// soon as it is open.
fn open(
    inner: &Inner,
    screen: &str,
    opening: Opening<'_>,
    cancel: &Arc<AtomicBool>,
    at_rest: &AtomicBool,
) -> (Found, Result<FollowEnd, String>) {
    let mut follower = Follower::new(
        inner,
        screen,
        opening.generation,
        cancel,
        at_rest,
        opening.refused,
    );
    if let Some(before) = opening.overtaken {
        follower.run_to_the_end(before);
    }
    let stays = StaysOpen {
        cancellation: Arc::clone(cancel),
        opened_with: opening.opened_with.map(Path::to_owned),
    };
    let kept = opening.is_kept_right.then(|| follower.kept()).flatten();
    let mut take = |step: PageStep| follower.take(step, opening.known);
    let end = match kept {
        Some((page, is_drawn)) => {
            let is_ready = if inner.quiet.applies() {
                inner.wait_for_quiet(&|| !ended(cancel));
                page.renew(cancel)
            } else {
                Ok(())
            };
            is_ready.and_then(|()| page.follow(stays, is_drawn, &mut take))
        }
        None => inner
            .source
            .work(screen, &inner.frame)
            .and_then(|work| Page::open(inner, work, cancel)?.follow(stays, &mut take)),
    };
    (follower.found, end)
}

/// Waits after a page that ended by itself until it makes sense to open it again.
fn after_the_end(inner: &Inner, screen: &str, last: Option<Ended>, cancel: &AtomicBool) {
    match last {
        // The card has the reason already, or the picture of a page that nothing keeps open: a
        // server of built files tells it nothing.
        Some(page) => {
            if has_changed(inner, screen, &page, &|| !ended(cancel)) {
                // What comes next is about the new version, also when that is refused.
                inner.change(cancel, |state| state.server_spoke());
                say(inner, screen, Condition::Loading, cancel);
            }
        }
        None => {
            // Its process ended by itself. An error of the page has an outcome.
            let reason = "the process that runs the page ended before the page was at rest";
            let reason = Condition::Failed(format!("{reason}; it is started again"));
            say(inner, screen, reason, cancel);
            thread::sleep(RETRY);
        }
    }
}

/// Loads the page of `screen` once.
pub(super) fn load(inner: &Inner, screen: &str, cancel: &Arc<AtomicBool>) -> Outcome {
    let mut end = None;
    let began = Instant::now();
    let loaded = inner.source.work(screen, &inner.frame).and_then(|work| {
        let page = Page::open(inner, work, cancel)?;
        let request = page.request();
        let document = browserless_expand::load_served_model(
            page.model(),
            &request,
            &inner.common.stylesheets,
            |step| {
                if let ServedStep::Settled(prepared, times, _) = step {
                    end = Some(page.outcome(prepared, times));
                }
            },
        )?;
        Ok(document.map(|document| KeptPage { page, document }))
    });
    let (kept, reason) = match loaded {
        Ok(kept) => (kept, "no picture".to_owned()),
        Err(reason) => (None, reason),
    };
    let mut outcome = end.map_or_else(
        || Outcome {
            picture: Err(reason),
            inputs: ServedInputs::default(),
            refused: Vec::new(),
            failed: Vec::new(),
            document: None,
            began,
            kept: None,
        },
        |(outcome, _)| outcome,
    );
    outcome.kept = kept.map(|page| Arc::new(page) as Arc<dyn Restylable>);
    outcome
}

/// A page that was loaded once, to be drawn again with other stylesheets.
struct KeptPage {
    page: Page,
    document: KeptDocument,
}

impl Restylable for KeptPage {
    fn renew(&self, cancel: &AtomicBool) -> Result<(), String> {
        let began = Instant::now();
        self.page.served.renew(cancel)?;
        *self.page.began() = began;
        Ok(())
    }

    fn reached_by(&self, restyle: &Restyle) -> bool {
        restyle.change.may_reach(self.document.elements())
    }

    fn is_refuted(&self) -> bool {
        self.document.is_refuted()
    }

    fn follow(
        &self,
        stays: StaysOpen,
        is_drawn: bool,
        take: TakeStep<'_>,
    ) -> Result<FollowEnd, String> {
        let page = &self.page;
        let mut take = |step: ServedStep<'_>| take(page.step(step));
        let document = &self.document;
        document.follow(page.model(), &page.request(), stays, is_drawn, &mut take)
    }

    fn restyled(&self, swaps: &SheetSwaps) -> Result<(Arc<[u8]>, Value), String> {
        let request = self.page.request();
        let step = self.document.restyled(self.page.model(), &request, swaps)?;
        let ServedStep::Settled(prepared, times, _) = step else {
            return Err("no picture".to_owned());
        };
        let (outcome, _) = self.page.outcome(prepared, times);
        outcome.picture
    }
}

/// The page that the server has for a screen, with everything that its execution needs.
struct Page {
    work: ExecutionWork,
    model_path: PathBuf,
    inputs: Option<Value>,
    expand: ExpandOptions,
    execute: ExecuteOptions,
    /// The document that ran last, by its digest.
    document: Mutex<Option<(String, PackedText)>>,
    /// When the server was asked for the document.
    began: Mutex<Instant>,
    /// The results name files in the folder of the page.
    served: ServedPage,
}

impl Page {
    fn open(inner: &Inner, work: ExecutionWork, cancel: &Arc<AtomicBool>) -> Result<Self, String> {
        let (inputs, expand) = expansion_request(&work)?;
        let screens = &work.model.source().screens;
        let screen = screens
            .iter()
            .find(|known| work.screen.as_ref() == Some(&known.id));
        let (address, is_made_up) = browserless_expand::served_address(
            screen.ok_or("screen-not-found")?,
            inputs.as_ref(),
            work.state.as_deref(),
        )?;
        // Right before the question: a save can come at any time.
        inner.wait_for_quiet(&|| !ended(cancel));
        let began = Instant::now();
        let served = ServedPage::open(&inner.common.origin, &address, cancel)?;
        if inner.quiet.applies() {
            served.give()?;
        }
        let mut execute = ExecuteOptions {
            archive_navigation: true,
            needs_picture: true,
            route: work.route.clone(),
            made_up_address: is_made_up,
            language: expand.values.environment.language.clone(),
            cancellation: Some(Arc::clone(cancel)),
            ..ExecuteOptions::default()
        };
        served.select(&mut execute);
        Ok(Self {
            model_path: work.archive_root.join("source-model.json"),
            work,
            inputs,
            expand,
            execute,
            document: Mutex::default(),
            began: Mutex::new(began),
            served,
        })
    }

    /// Opens the page, draws it, and keeps it open.
    fn follow(mut self, stays: StaysOpen, take: TakeStep<'_>) -> Result<FollowEnd, String> {
        self.execute.opened_with = stays.opened_with;
        let mut not_given = None;
        let mut take = |step: ServedStep<'_>| {
            let step = self.step(step);
            // The first page of all began before that was known. It runs again to stay open, and
            // its process is not to ask the server for the document.
            if let PageStep::Settled(outcome, ..) = &step
                && keeps_updates(&outcome.inputs)
                && let Err(reason) = self.served.give()
            {
                not_given = Some(reason);
                return false;
            }
            take(step)
        };
        let end = browserless_expand::served_model(self.model(), &self.request(), &mut take);
        not_given.map_or(end, Err)
    }

    fn model(&self) -> &SourceModel {
        self.work.model.source()
    }

    fn request(&self) -> PrepareModelRequest<'_> {
        PrepareModelRequest {
            model_path: &self.model_path,
            component: &self.work.component,
            inputs: self.inputs.as_ref(),
            state: self.work.state.as_deref(),
            width: Some(self.work.width),
            height: self.work.height,
            model_sha256: None,
            options: &self.execute,
            expand_options: Some(&self.expand),
        }
    }

    fn step(&self, step: ServedStep<'_>) -> PageStep {
        match step {
            ServedStep::Heard(words) => PageStep::Heard(words),
            ServedStep::Refused(reason) => PageStep::Refused(reason),
            ServedStep::Listens(revision) => PageStep::Listens(revision),
            ServedStep::Quiet => PageStep::Quiet,
            ServedStep::Opened(facts, revision) => PageStep::Opened(facts, revision),
            ServedStep::Unchanged(revision) => PageStep::Unchanged(revision),
            ServedStep::Computing { inputs, over } => PageStep::Computing { inputs, over },
            ServedStep::Early(prepared, mut times) => {
                times["partial"] = json!(true);
                match self.outcome(prepared, times).0.picture {
                    Ok((model, times)) => PageStep::Early(model, times),
                    // The final picture says what is wrong.
                    Err(_) => PageStep::Pending,
                }
            }
            ServedStep::Settled(prepared, times, revision) => {
                let (outcome, sheets) = self.outcome(prepared, times);
                PageStep::Settled(outcome, sheets, revision)
            }
        }
    }

    fn began(&self) -> MutexGuard<'_, Instant> {
        self.began.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The document that the page is made of. Its process asks the server for it itself, so it is
    /// known only once the page ran.
    fn document(&self) -> Option<(String, PackedText)> {
        let text = self.served.text()?;
        let digest = digest(&text);
        let mut last = self.document.lock().ok()?;
        if last.as_ref().is_none_or(|(known, _)| *known != digest) {
            *last = Some((digest, PackedText::new(&text)?));
        }
        last.clone()
    }

    /// Finish conversion and serialization before checking whether this result is current.
    fn outcome(
        &self,
        mut prepared: Box<ExecutionPreparation<'_>>,
        mut times: Value,
    ) -> (Outcome, Vec<Arc<str>>) {
        let served = std::mem::take(&mut prepared.served);
        let picture = match prepared.failure.take() {
            Some(reason) => Err(reason),
            None => {
                let started = Instant::now();
                leave_rules_out(&mut prepared);
                executed_card(
                    *prepared,
                    &self.model_path,
                    &self.work.asset_root,
                    &self.expand,
                )
                .and_then(|card| sent_model(card.model))
                .map(|model| {
                    times["fileMs"] = json!(started.elapsed().as_secs_f64() * 1000.0);
                    times["atMs"] = json!(epoch_ms());
                    times["asked"] = json!(served.asked);
                    (model.into(), times)
                })
            }
        };
        let outcome = Outcome {
            picture,
            inputs: served.inputs,
            refused: served.refused,
            failed: served.failed,
            document: self.document(),
            began: *self.began(),
            kept: None,
        };
        (outcome, served.sheets)
    }
}

/// The rules of all sheets are what the styles were made of; a picture needs only the styles.
fn leave_rules_out(prepared: &mut ExecutionPreparation<'_>) {
    if let Some(PreparedExpansion::Expanded(expanded)) = &mut prepared.expanded {
        expanded.model.built_css_cascade = None;
    }
}

/// The model as the viewers get it and as it is kept here for each screen.
pub(in crate::viewer) fn sent_model(mut model: Value) -> Result<Vec<u8>, String> {
    if let Some(fields) = model.as_object_mut() {
        // A model from the cache still has them.
        fields.remove("builtCssCascade");
    }
    serde_json::to_vec(&share_styles(model)).map_err(|error| error.to_string())
}

fn epoch_ms() -> f64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0.0, |time| time.as_secs_f64() * 1000.0)
}

#[cfg(test)]
mod tests {
    use super::Refusals;
    use crate::served_inputs::{ServedInput, ServedInputs};

    fn loaded(answer: &str) -> ServedInputs {
        let script = ServedInput {
            url: "http://localhost/main.js".to_owned(),
            destination: "script".to_owned(),
        };
        [(script, Some(answer.to_owned()))].into()
    }

    #[test]
    fn a_page_that_never_opens_is_tried_three_times_with_the_same_files() {
        let mut refusals = Refusals::default();
        let mut tries = |answer| refusals.are_enough(&loaded(answer));
        assert_eq!(["a", "a", "a"].map(&mut tries), [false, false, true]);
        // A save is another page.
        assert_eq!(["b", "b", "c"].map(&mut tries), [false, false, false]);
        assert_eq!(["c", "c"].map(&mut tries), [false, true]);
    }
}
