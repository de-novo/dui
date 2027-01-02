//! Executes the page that the server has for a screen, once or as long as the screen is shown.

use super::{
    Condition, Inner, LiveState, News, Openness, Outcome,
    dev_elements::leave_dev_elements_out,
    ended,
    follower::{Follower, Found, Refused},
    kept::Restylable,
    refused::Questions,
    repair::{Ended, has_changed, unless_repaired, wait_for_repair},
    same_end::{SameEnd, cannot_stay_open},
    same_time::SameTime,
};
use crate::{
    browserless_expand::{
        self, ExecuteOptions, ExecutionPreparation, KeptDocument, PrepareModelRequest,
        PreparedExpansion, ServedStep, StaysOpen, Unconfirmed,
    },
    restyle::{Restyle, SheetSwaps},
    served_inputs::{ServedFacts, ServedInputs, digest, keeps_updates},
    served_page::{MissingPage, ServedPage},
    served_texts::PackedText,
    viewer::{
        executed_card::{executed_card, expansion_request},
        execution::ExecutionWork,
    },
};
use dui_core::source_model::{SourceModel, share_styles};
use dui_expand::ExpandOptions;
use dui_loopback::Failure;
use dui_ports::{FollowEnd, FollowRevision, Words};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard, OnceLock, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant, SystemTime},
};

const RETRY: Duration = Duration::from_secs(1);
/// How long a server is asked for a page that it did not have. It can still be starting. After that
/// it is asked again only for news: each question costs it a page and a line in its log.
const RETRIES_END: Duration = Duration::from_secs(60);
const CANCEL_CHECK: Duration = Duration::from_millis(50);
/// What the page of a screen says while it is opened and stays open.
pub(super) enum PageStep {
    Heard(Words),
    /// It cannot stay open, and what it came to is no picture.
    Refused {
        reason: String,
        unconfirmed: Option<Unconfirmed>,
    },
    Unchanged(FollowRevision),
    /// The end of an execution and the stylesheets of the document.
    Settled(Outcome, Vec<Arc<str>>, Option<FollowRevision>),
    /// The page before its scripts know all sizes that they ask for. The final one follows.
    Early(Arc<[u8]>, Value),
    Opened(Option<Box<ServedFacts>>, FollowRevision),
    Listens(FollowRevision),
    /// A missing page stopped listening while its address is still being checked.
    Closed,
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
    // The open page before this one, when it could not stay open.
    let mut same_end: Option<SameEnd> = None;
    let mut questions = Questions::default();
    let mut again: Option<SameTime> = None;
    while !ended(cancel) {
        inner.change(cancel, |state| state.page = Openness::Opening);
        let mut news = inner.news();
        let before = stuck.take();
        let last_end = same_end.take();
        let same_time = again.take().filter(|it| it.still_holds(inner));
        let opening = Opening {
            generation: cancel,
            opened_with,
            is_kept_right,
            known: &missed,
            refused: &refused,
            overtaken: overtaken.as_ref(),
            same_time: same_time.as_ref(),
        };
        let run = |attempt: &Arc<AtomicBool>, at_rest: &AtomicBool| {
            open(inner, screen, opening, attempt, at_rest)
        };
        let end = unless_repaired(inner, screen, before.as_ref(), cancel, run);
        is_kept_right = false;
        // A page that ended takes nothing in any more.
        let mut took_in = false;
        inner.change(cancel, |state| took_in = state.page_ended());
        let Some((mut found, end)) = end else {
            continue;
        };
        if end.is_ok() {
            questions = Questions::default();
        }
        if found.was_open {
            // Its end can have been news itself.
            news = inner.news();
        }
        let is_overtaken = found.overtaken.is_some();
        if is_overtaken || found.is_whole {
            overtaken = found.overtaken.take();
        }
        if let Some(script) = found.lost.take() {
            wait_for_repair(origin, &script, cancel);
            continue;
        }
        if is_overtaken {
            // In this order the old picture is at no time called current.
            say(Condition::Loading);
            inner.change(cancel, |state| state.server_spoke());
            continue;
        }
        if let Some(newly_missed) = found.missed.take() {
            is_kept_right = true;
            missed.extend(newly_missed);
            say(Condition::Loading);
            continue;
        }
        let refused = SameTime::after(inner, &found, news);
        if same_time.is_some() && found.unconfirmed.is_some() && !found.was_open {
            if let Some(refused) = refused {
                say(Condition::Failed(cannot_stay_open(&refused.reason)));
                refused.wait_for_change(inner, screen, &found, cancel);
                inner.change(cancel, LiveState::server_spoke);
            }
            say(Condition::Loading);
            refusals = Refusals::default();
            continue;
        }
        again = refused;
        if is_refusal(&found, &end) {
            let page = found.last.clone().unwrap_or_else(|| {
                let pictured = inner.lock().map(|state| state.screens.loaded(screen));
                Ended::drawn(pictured.unwrap_or_default())
            });
            if refusals.are_enough(&page.loaded) {
                let reason = found
                    .refused
                    .as_deref()
                    .unwrap_or_else(|| ended_early(&end));
                say(Condition::Failed(cannot_stay_open(reason)));
                match &found.missing {
                    Some(missing) => wait_for_page(inner, missing, cancel),
                    None => {
                        while !ended(cancel)
                            && !has_changed(inner, screen, &page, &|| !ended(cancel))
                        {
                        }
                    }
                }
                say(Condition::Loading);
                inner.change(cancel, LiveState::server_spoke);
                refusals = Refusals::default();
                continue;
            }
        }
        same_end = SameEnd::of(inner, screen, &found, &end);
        if let Some(end) = &same_end
            && end.stops(inner, screen, last_end, cancel)
        {
            same_end = None;
            continue;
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
                let same = |page: &Ended| {
                    before.is_some_and(|it| {
                        it.is_at_the_limit() && page.is_at_the_limit() || it.loaded == page.loaded
                    })
                };
                stuck = found.last.filter(|page| {
                    !same(page) || !has_changed(inner, screen, page, &|| !ended(cancel))
                });
            }
            Err(_) if ended(cancel) => return,
            Err(reason) => {
                let say = |reason: String| {
                    inner.change(cancel, |state| {
                        let revision = state.revision;
                        state.screens.refuse(screen, reason, revision);
                    });
                };
                say(reason.clone());
                questions.wait(inner, &reason, (news, found.was_closed), say, cancel);
            }
        }
    }
}

/// Whether the page ended by itself before it was open.
fn is_refusal(found: &Found, end: &Result<FollowEnd, String>) -> bool {
    !found.was_open
        && !found.is_answered
        && matches!(end, Ok(FollowEnd::Renewed | FollowEnd::Reload))
}

/// Why a page that says nothing about it is given up. It went to another address or was to be
/// loaded again, which are one to its worker, or something else ended it.
fn ended_early(end: &Result<FollowEnd, String>) -> &'static str {
    match end {
        Ok(FollowEnd::Reload) => "it asks for a new page load before it is open",
        _ => "it ended each time before it was open",
    }
}

/// Waits until the server has the page or there is news.
fn wait_for_page(inner: &Inner, missing: &MissingPage, cancel: &AtomicBool) {
    let known = inner.news();
    let mut retries = Retries::new(Instant::now(), known);
    while !ended(cancel) && inner.news() == known && !retries.find(inner, missing, cancel) {
        thread::sleep(CANCEL_CHECK);
    }
}

/// When a server is asked again for a page that it did not have.
pub(super) struct Retries {
    /// Since the page was opened, or since the last news.
    since: Instant,
    asked: Instant,
    news: News,
}

impl Retries {
    pub(super) fn new(now: Instant, news: News) -> Self {
        Self {
            since: now,
            asked: now,
            news,
        }
    }

    /// Asks when it is time to, and says whether the server has the page now.
    pub(super) fn find(
        &mut self,
        inner: &Inner,
        missing: &MissingPage,
        cancel: &AtomicBool,
    ) -> bool {
        let now = Instant::now();
        self.hear(now, inner.news());
        // What the server says to this question is no news, or the questions would never end.
        self.are_due(now)
            && inner.wait_for_quiet(&|| !ended(cancel))
            && inner.common.asking.during(|| missing.is_there(cancel))
    }

    /// The questions begin again when there is other `news`.
    fn hear(&mut self, now: Instant, news: News) {
        if self.news != news {
            *self = Self::new(now, news);
        }
    }

    fn are_due(&mut self, now: Instant) -> bool {
        let waited = now.duration_since(self.since);
        let is_due =
            waited <= RETRIES_END && now.duration_since(self.asked) >= RETRY.max(waited / 4);
        if is_due {
            self.asked = now;
        }
        is_due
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

pub(super) fn say(inner: &Inner, screen: &str, condition: Condition, cancel: &AtomicBool) {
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
    /// It runs at the time of the picture that is there, and not at the one of its document.
    same_time: Option<&'a SameTime>,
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
    let (mut missing, mut is_answered, mut was_closed) = (None, false, false);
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
        None => inner.source.work(screen, &inner.frame).and_then(|work| {
            let mut page = Page::open(inner, work, cancel).map_err(|failure| {
                was_closed = matches!(failure, Failure::Unreachable(_));
                failure.to_string()
            })?;
            page.run_at_the_time_of(opening.same_time);
            missing = page.served.missing();
            page.follow(inner, stays, &mut take, &mut is_answered)
        }),
    };
    follower.found.missing = missing;
    follower.found.is_answered = is_answered;
    follower.found.was_closed = was_closed;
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
        let page = Page::open(inner, work, cancel).map_err(|failure| failure.to_string())?;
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
        // A page in place of another one is asked for again when it is shown.
        let document = document.filter(|_| page.served.missing().is_none());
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
    linked: Option<super::linked::Linked>,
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
    /// Why it runs at the time of an earlier picture, and what is known of that one.
    same_time: Option<(String, Unconfirmed)>,
}

impl Page {
    fn run_at_the_time_of(&mut self, earlier: Option<&SameTime>) {
        self.execute.fixed_now = earlier.map(|earlier| earlier.picture.at);
        self.same_time = earlier.map(|earlier| (earlier.reason.clone(), earlier.picture));
    }

    /// Why a page at the time of an earlier picture cannot take its place: only this one has an
    /// error. A client that compares the time with the one that its server wrote finds another.
    fn is_worse(&self, step: &ServedStep<'_>) -> Option<PageStep> {
        let (reason, picture) = self.same_time.as_ref()?;
        let ServedStep::Settled(page, ..) = step else {
            return None;
        };
        let has_errors = page.failure.is_some() || page.served.has_errors;
        (has_errors && !picture.had_errors).then(|| PageStep::Refused {
            reason: reason.clone(),
            unconfirmed: Some(*picture),
        })
    }

    fn open(inner: &Inner, work: ExecutionWork, cancel: &Arc<AtomicBool>) -> Result<Self, Failure> {
        let (inputs, expand) =
            expansion_request(&work).map_err(|reason| Failure::Refused(reason.to_owned()))?;
        let screens = &work.model.source().screens;
        let screen = screens
            .iter()
            .find(|known| work.screen.as_ref() == Some(&known.id))
            .ok_or_else(|| Failure::Refused("screen-not-found".to_owned()))?;
        let known = browserless_expand::served_address(
            screen,
            screens,
            inputs.as_ref(),
            work.state.as_deref(),
            crate::astro_map::unread_addresses(work.model.source(), screen),
        );
        let linked = match &known {
            Ok((_, false)) => None,
            _ => super::linked::find(inner, screen, screens),
        };
        let (address, is_made_up) = match &linked {
            Some(link) => (link.address.clone(), false),
            None => known.map_err(Failure::Refused)?,
        };
        // Right before the question: a save can come at any time.
        inner.wait_for_quiet(&|| !ended(cancel));
        let began = Instant::now();
        let served = ServedPage::open(&inner.common.origin, &address, cancel)?;
        if inner.quiet.applies() {
            served.give().map_err(Failure::Refused)?;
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
            linked,
            model_path: work.archive_root.join("source-model.json"),
            work,
            inputs,
            expand,
            execute,
            document: Mutex::default(),
            began: Mutex::new(began),
            served,
            same_time: None,
        })
    }

    /// Opens the page, draws it, and keeps it open. One that says that the server has no such page
    /// ends as soon as the server has it, which sets `is_answered`: nothing tells such a page so.
    fn follow(
        mut self,
        inner: &Inner,
        stays: StaysOpen,
        take: TakeStep<'_>,
        is_answered: &mut bool,
    ) -> Result<FollowEnd, String> {
        self.execute.opened_with = stays.opened_with;
        let Some(missing) = self.served.missing() else {
            return self.run(take);
        };
        let cancel = stays.cancellation;
        let attempt = Arc::<AtomicBool>::default();
        self.execute.cancellation = Some(Arc::clone(&attempt));
        let [is_old, over] = <[AtomicBool; 2]>::default();
        // What was known when the page closed.
        let closed_with = OnceLock::<News>::new();
        let end = thread::scope(|scope| {
            scope.spawn(|| {
                while !ended(&cancel) && !ended(&over) && !ended(&is_old) {
                    thread::sleep(CANCEL_CHECK);
                }
                attempt.store(true, Ordering::SeqCst);
            });
            scope.spawn(|| {
                let mut retries = Retries::new(Instant::now(), inner.news());
                while !ended(&attempt) && !ended(&is_old) {
                    thread::sleep(CANCEL_CHECK);
                    let news = inner.news();
                    // Nobody tells a page that is closed what a save changed.
                    let is_stale = closed_with.get().is_some_and(|known| *known != news);
                    if is_stale || retries.find(inner, &missing, &attempt) {
                        is_old.store(true, Ordering::SeqCst);
                    }
                }
            });
            let end = self.run(&mut |step| !ended(&is_old) && take(step));
            if matches!(end, Ok(FollowEnd::Closed)) && take(PageStep::Closed) {
                closed_with.get_or_init(|| inner.news());
                while !ended(&attempt) {
                    thread::sleep(CANCEL_CHECK);
                }
            }
            over.store(true, Ordering::SeqCst);
            end
        });
        if ended(&is_old) && !ended(&cancel) {
            *is_answered = true;
            return Ok(FollowEnd::Reload);
        }
        end
    }

    fn run(&self, take: TakeStep<'_>) -> Result<FollowEnd, String> {
        let mut not_given = None;
        let mut retrying = self.same_time.is_some();
        let mut take = |step: ServedStep<'_>| {
            // Only the opening must match the earlier picture. Once open, the page can
            // draw an error of its own and take in the next save that repairs it.
            if retrying {
                if let Some(refused) = self.is_worse(&step) {
                    take(refused);
                    return false;
                }
                if matches!(step, ServedStep::Early(..)) {
                    return true;
                }
                retrying = !matches!(step, ServedStep::Opened(..));
            }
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
            ServedStep::Refused {
                reason,
                unconfirmed,
            } => PageStep::Refused {
                reason,
                unconfirmed,
            },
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
                leave_out(&mut prepared);
                executed_card(
                    *prepared,
                    &self.model_path,
                    &self.work.asset_root,
                    &self.expand,
                )
                .and_then(|mut card| {
                    if let Some(link) = &self.linked {
                        let note = json!({
                            "code": "linked-route-address",
                            "message": format!("{} from a link on {}", link.address, link.from),
                        });
                        if let Some(notes) = card.model["diagnostics"].as_array_mut() {
                            notes.push(note);
                        } else {
                            card.model["diagnostics"] = json!([note]);
                        }
                    }
                    sent_model(card.model)
                })
                .map(|model| {
                    if times["layoutAgrees"] == false {
                        times["partial"] = json!(true);
                    }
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
/// And it shows the app, not the tools of its server.
fn leave_out(prepared: &mut ExecutionPreparation<'_>) {
    if let Some(PreparedExpansion::Expanded(expanded)) = &mut prepared.expanded {
        expanded.model.built_css_cascade = None;
        leave_dev_elements_out(&mut expanded.model);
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
    use super::{
        super::{Openness, asking::Asking},
        LiveState, Refusals, Retries, ended_early, is_refusal,
    };
    use crate::{
        served_inputs::{ServedInput, ServedInputs},
        viewer::live::follower::Found,
    };
    use dui_ports::{FollowEnd, Words};
    use std::time::{Duration, Instant};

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

    #[test]
    fn a_page_that_ends_because_the_server_has_the_real_one_is_no_refusal() {
        let mut found = Found::default();
        assert!(is_refusal(&found, &Ok(FollowEnd::Reload)));
        assert!(!is_refusal(&found, &Ok(FollowEnd::Closed)));
        found.is_answered = true;
        assert!(!is_refusal(&found, &Ok(FollowEnd::Reload)));
    }

    #[test]
    fn only_a_page_that_asks_for_a_load_is_said_to() {
        assert!(ended_early(&Ok(FollowEnd::Reload)).contains("a new page load"));
        assert!(ended_early(&Ok(FollowEnd::Renewed)).starts_with("it ended each time"));
    }

    #[test]
    fn a_page_that_stays_missing_is_asked_for_only_after_news_once_a_minute_is_over() {
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs(seconds);
        let mut retries = Retries::new(start, (None, 0));
        let mut asked = |from: u64, news| -> Vec<u64> {
            let mut due = Vec::new();
            for second in from..from + 3600 {
                retries.hear(at(second), news);
                if retries.are_due(at(second)) {
                    due.push(second - from);
                }
            }
            due
        };
        let first = asked(0, (None, 0));
        assert_eq!(first, [1, 2, 3, 4, 6, 8, 11, 15, 20, 27, 36, 48]);
        assert!(asked(3600, (None, 0)).is_empty());
        // A save, then a word of the server.
        assert_eq!(asked(7200, (None, 1)), first);
        assert_eq!(asked(10800, (Some(start), 1)), first);
        assert!(asked(14400, (Some(start), 1)).is_empty());
    }

    /// The questions in an hour to a server that says `words` to all open pages for each of them.
    fn questions_to_a_server_that_speaks_of_each(words: Words, is_marked: bool) -> usize {
        let mut state = LiveState::new(vec!["shown".to_owned()], 1);
        state.page = Openness::Listening;
        let asking = Asking::default();
        let start = Instant::now();
        let mut retries = Retries::new(start, state.news());
        let mut questions = 0;
        for second in 0..3600 {
            let now = start + Duration::from_secs(second);
            retries.hear(now, state.news());
            if !retries.are_due(now) {
                continue;
            }
            questions += 1;
            let mut speak = || {
                state.server_heard(words, asking.is_recent(Instant::now()));
                state.server_spoke();
            };
            if is_marked {
                asking.during(speak);
            } else {
                speak();
            }
        }
        questions
    }

    #[test]
    fn a_server_that_speaks_of_each_question_for_a_missing_page_gets_those_of_one_minute() {
        for words in [Words::New, Words::Repeated] {
            assert_eq!(questions_to_a_server_that_speaks_of_each(words, true), 12);
        }
        // Without the mark each answer is news, and the minute begins again.
        assert!(questions_to_a_server_that_speaks_of_each(Words::New, false) > 1000);
    }

    #[test]
    fn a_word_between_two_questions_for_a_missing_page_is_news() {
        let mut state = LiveState::new(vec!["shown".to_owned()], 1);
        state.page = Openness::Listening;
        let before = state.news();
        state.server_heard(Words::New, true);
        state.server_spoke();
        assert_eq!(state.news(), before, "an answer");
        // The page takes both in at once.
        state.server_heard(Words::New, true);
        state.server_heard(Words::New, false);
        state.server_spoke();
        assert_ne!(state.news(), before);
    }
}
