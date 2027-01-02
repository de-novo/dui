//! Takes in what the page of the shown screen says while it is opened and stays open.

use super::{
    Condition, Inner, LiveState, Openness, Outcome, ended,
    kept::Restylable,
    missed::missed_answers,
    page::PageStep,
    repair::{Ended, is_overtaken},
    rest::differs,
};
use crate::{
    browserless_expand::Unconfirmed,
    served_changes::ServedChanges,
    served_inputs::{ServedFacts, ServedInput, ServedInputs},
    served_page::MissingPage,
};
use dui_ports::{FOLLOW_PATIENCE, FOLLOW_QUIET, FollowRevision, Words};
use serde_json::{Value, json};
use std::{
    cell::Cell,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Instant,
};

/// What was found out about a page until it ended.
#[derive(Default)]
pub(super) struct Found {
    /// A script of the last picture that the server refused to this page at its start.
    pub(super) lost: Option<ServedInput>,
    /// What it came to last.
    pub(super) last: Option<Ended>,
    /// A save that the page has not read and will not hear of.
    pub(super) missed: Option<ServedInputs>,
    /// What the page had loaded when it ended because the server had a newer version of some of it,
    /// with that version.
    pub(super) overtaken: Option<ServedInputs>,
    /// The page listened and had missed nothing.
    pub(super) is_whole: bool,
    /// It was open for good.
    pub(super) was_open: bool,
    /// Why it could not stay open.
    pub(super) refused: Option<String>,
    /// What does not fit in its last picture.
    pub(super) refuted: Option<String>,
    /// A later picture than the one that it opened with was shown.
    pub(super) drew_later: bool,
    /// The picture, when its sizes are the reason.
    pub(super) unconfirmed: Option<Unconfirmed>,
    /// The page that the server does not have, with this one in its place.
    pub(super) missing: Option<MissingPage>,
    /// It ended because the server has the real page or something new.
    pub(super) is_answered: bool,
    /// Nobody answered when the server was asked for it.
    pub(super) was_closed: bool,
}

/// Only the latest prepared result is retained. A later update that makes no
/// change can confirm the same picture without repeating layout or serialization.
enum Update {
    Picture(Box<Outcome>, Vec<Arc<str>>),
    Confirm(Option<Box<ServedFacts>>),
    Unchanged,
}

type Pending = Option<(FollowRevision, Update)>;

impl Update {
    /// A later picture replaces the outstanding one. A confirmation keeps it, but
    /// only within the same worker. The opening without a worker is always current.
    fn publish(
        self,
        revision: Option<FollowRevision>,
        pending: Pending,
        commit: impl FnOnce(Self),
    ) -> Pending {
        let Some(revision) = revision else {
            commit(self);
            return None;
        };
        let latest = match (self, pending) {
            (Self::Confirm(_) | Self::Unchanged, Some((earlier, previous)))
                if revision.covers(&earlier) =>
            {
                previous
            }
            (next, _) => next,
        };
        revision
            .publish(latest.shows(&revision), commit)
            .err()
            .map(|update| (revision, update))
    }

    /// The picture tells which updates of the server it shows.
    fn shows(mut self, revision: &FollowRevision) -> Self {
        if let Self::Picture(outcome, _) = &mut self
            && let Ok((_, times)) = &mut outcome.picture
        {
            tell(times, revision);
        }
        self
    }

    /// The picture, when all of it is of one save.
    fn whole(&self) -> Option<&(Arc<[u8]>, Value)> {
        match self {
            Self::Picture(outcome, _) if outcome.refused.is_empty() => {
                outcome.picture.as_ref().ok()
            }
            Self::Picture(..) | Self::Confirm(_) | Self::Unchanged => None,
        }
    }
}

fn tell(times: &mut Value, revision: &FollowRevision) {
    let [shown, newer] = revision.updates();
    times["updates"] = json!({ "shown": shown, "newer": newer });
}

/// Since when the pictures of a screen are refused, over all the pages that are opened for it.
#[derive(Default)]
pub(super) struct Refused(Cell<Option<Instant>>);

impl Refused {
    /// The picture that waits, when others waited for too long before it.
    fn late(&self, pending: &Pending, now: Instant) -> Option<(Arc<[u8]>, Value)> {
        let Some((revision, update)) = pending else {
            self.0.set(None);
            return None;
        };
        let here = revision.refused_since(now);
        let since = self.0.get().map_or(here, |since| since.min(here));
        self.0.set(Some(since));
        if now.duration_since(since) < FOLLOW_PATIENCE {
            return None;
        }
        let (model, mut times) = update.whole()?.clone();
        tell(&mut times, revision);
        Some((model, times))
    }

    fn shown(&self, pending: &Pending) {
        self.0.set(None);
        if let Some((revision, _)) = pending {
            revision.shown_late();
        }
    }
}

/// A page that listens, and that a save came for before it did. The server says nothing of that
/// save any more, but the next one of the same file brings the page all of it.
struct Behind {
    missed: ServedInputs,
    since: Instant,
}

impl Behind {
    /// Leaves out the files that a page which had `loaded` others has in another version by now.
    fn read(&mut self, loaded: &ServedInputs, now: &ServedInputs) {
        self.missed.retain(|file, _| {
            let versions = |of: &ServedInputs| -> Vec<Option<String>> {
                let versions = of.iter().filter(|(input, _)| input.is_version_of(file));
                versions.map(|(_, answer)| answer.clone()).collect()
            };
            let old = versions(loaded);
            !versions(now)
                .iter()
                .any(|answer| answer.is_some() && !old.contains(answer))
        });
    }
}

/// One opening of the page of `screen`.
pub(super) struct Follower<'a> {
    inner: &'a Inner,
    screen: &'a str,
    generation: &'a AtomicBool,
    cancel: &'a AtomicBool,
    /// Set as soon as the page is open.
    at_rest: &'a AtomicBool,
    started: Instant,
    /// How many saves were seen until then.
    saves: u64,
    /// It said something already.
    has_begun: bool,
    /// What the page that stays open loaded, also since it is open.
    loaded: ServedInputs,
    pending: Pending,
    refused: &'a Refused,
    /// The page hears each save, so what it shows is of one.
    listens: bool,
    /// What was known of the server's files when this began. Then it goes on beside newer saves:
    /// the page before it ended for one.
    start: Option<ServedInputs>,
    /// The server had another version of something when the page came to its last picture, so that
    /// was not accepted.
    is_behind: bool,
    /// What the open page still has to read before a picture of it is accepted.
    behind: Option<Behind>,
    /// It takes in something that the server said.
    hears: bool,
    /// Where the words of the server arrive while this is busy.
    words: Option<FollowRevision>,
    has_opened: bool,
    /// The last picture came after the one that it opened with.
    draws_later: bool,
    pub(super) found: Found,
}

impl<'a> Follower<'a> {
    pub(super) fn new(
        inner: &'a Inner,
        screen: &'a str,
        generation: &'a AtomicBool,
        cancel: &'a AtomicBool,
        at_rest: &'a AtomicBool,
        refused: &'a Refused,
    ) -> Self {
        Self {
            inner,
            screen,
            generation,
            cancel,
            at_rest,
            started: Instant::now(),
            saves: inner.save_count(),
            has_begun: false,
            loaded: ServedInputs::new(),
            pending: None,
            refused,
            listens: false,
            start: None,
            is_behind: false,
            behind: None,
            hears: false,
            words: None,
            has_opened: false,
            draws_later: false,
            found: Found::default(),
        }
    }

    /// Has the page come to its end beside newer saves. While they keep coming, each page would end
    /// for the next one, and none would ever be shown. The page `before` it ended like that.
    pub(super) fn run_to_the_end(&mut self, before: &ServedInputs) {
        let loaded = self
            .current()
            .map(|state| state.screens.loaded(self.screen));
        let mut start = loaded.unwrap_or_default();
        start.extend(before.clone());
        self.start = Some(start);
    }

    /// The kept page of the screen, which can be opened again as it is, and whether the picture
    /// was drawn from it.
    pub(super) fn kept(&self) -> Option<(Arc<dyn Restylable>, bool)> {
        self.current()?.screens.kept(self.screen)
    }

    /// False when the page has to end. A page for which `known` answers were missed before ends
    /// only for others: the server can answer it and dui differently.
    pub(super) fn take(&mut self, step: PageStep, known: &ServedInputs) -> bool {
        let mut heard_news = false;
        if matches!(step, PageStep::Settled(..) | PageStep::Unchanged(_)) {
            heard_news = std::mem::take(&mut self.hears);
        }
        if let PageStep::Settled(outcome, ..) = &step {
            self.inner.learn(&outcome.inputs);
            let picture = outcome.picture.as_ref().ok();
            let refuted = picture.and_then(|(_, times)| times["layoutRefutes"].as_str());
            self.found.refuted = refuted.map(str::to_owned);
            self.draws_later = self.has_opened;
        }
        if let PageStep::Settled(_, _, Some(revision))
        | PageStep::Opened(_, revision)
        | PageStep::Listens(revision) = &step
        {
            self.words = Some(revision.clone());
        }
        match step {
            PageStep::Refused {
                reason,
                unconfirmed,
            } => {
                self.found.refused = Some(reason);
                self.found.unconfirmed = unconfirmed;
                true
            }
            PageStep::Heard(words) => {
                if words == Words::Nothing {
                    return self.change(|state| state.server_heard(words, false));
                }
                self.hears |= words == Words::New;
                let said = self.words.as_ref().and_then(FollowRevision::last_word);
                let said = said.unwrap_or_else(Instant::now);
                self.inner.quiet.hear(said);
                let is_kept = self.inner.quiet.applies();
                let dui_asks = self.inner.common.asking.is_recent(said);
                let common = &self.inner.common;
                let heard = match (words == Words::New, dui_asks) {
                    (true, false) => &common.news,
                    (true, true) => &common.unsure,
                    (false, _) => &common.repeated,
                };
                heard.fetch_add(1, Ordering::SeqCst);
                self.change(|state| {
                    state.server_heard(words, dui_asks);
                    if is_kept && state.turns.asked().is_some() {
                        // The look that tells which of them changed has to wait.
                        state.screens.wait_for_look(&state.shown, state.revision);
                    }
                })
            }
            PageStep::Quiet => self.behind.is_none() || self.hears || self.gives_up(),
            PageStep::Unchanged(_) if self.behind.is_some() => self.stays_behind(),
            PageStep::Unchanged(_) if heard_news && self.may_have_lost_an_update() => {
                let screen = self.screen;
                self.change(|state| {
                    let revision = state.revision;
                    let loading = Condition::Loading;
                    state.screens.set_condition(screen, loading, revision);
                });
                // Only a fresh page proves what the server has.
                self.found.missed = Some(ServedInputs::new());
                false
            }
            PageStep::Unchanged(revision) => self.publish(Some(revision), Update::Unchanged),
            PageStep::Settled(outcome, sheets, revision) => {
                if let Some(behind) = &mut self.behind {
                    behind.read(&self.loaded, &outcome.inputs);
                    if outcome.picture.is_err() {
                        // A fresh page tells whether that is so with the missed save as well.
                        return self.gives_up();
                    }
                    if !behind.missed.is_empty() {
                        return self.stays_behind();
                    }
                    self.behind = None;
                    self.hears_all();
                }
                if !self.has_opened && self.is_overtaken_by_now(&outcome, known) {
                    return self.show_behind(outcome);
                }
                if self.has_opened && self.is_behind && outcome.picture.is_ok() {
                    // It took in a later save before it said that it listens.
                    self.is_behind = self.missed_of(&outcome.inputs, known).is_some();
                    if self.is_behind {
                        self.loaded.extend(outcome.inputs);
                        return true;
                    }
                }
                if self.listens
                    && outcome.picture.is_ok()
                    && let Some(missed) = self.missed_repair(&outcome.inputs)
                {
                    self.found.missed = Some(missed);
                    return false;
                }
                self.publish(revision, Update::Picture(Box::new(outcome), sheets))
            }
            PageStep::Early(model, times) => {
                let screen = self.screen;
                self.change(|state| {
                    let revision = state.revision;
                    state.screens.show_early(screen, model, times, revision);
                })
            }
            PageStep::Pending => true,
            PageStep::Closed => self.change(|state| {
                state.page_ended();
            }),
            PageStep::Computing { inputs, over } => {
                let screen = self.screen;
                self.change(|state| state.screens.set_computing(Some(screen), state.revision));
                let computes = || !ended(self.generation) && !ended(self.cancel) && !ended(&over);
                if self.start.is_none()
                    && let Some(newer) = is_overtaken(self.inner, screen, &inputs, &computes)
                {
                    let mut known = inputs;
                    known.extend(newer);
                    self.found.overtaken = Some(known);
                }
                self.found.overtaken.is_none()
            }
            PageStep::Opened(facts, revision) => {
                self.found.was_open = true;
                self.has_opened = true;
                // All that it heard before is in what it came to. A later word is heard after this.
                self.hears = false;
                // A later change that computes for long can be repaired again.
                self.start = None;
                if self.is_behind {
                    return self.open_behind(facts);
                }
                self.publish(Some(revision), Update::Confirm(facts))
            }
            PageStep::Listens(_) => {
                let is_doubted = self.doubts_until_quiet();
                let missed = self.missed_programs(known);
                if missed.is_none() && self.is_behind {
                    // The picture was not accepted, so another page has to come to it.
                    self.found.missed = Some(ServedInputs::new());
                    return false;
                }
                self.loaded = self.loaded_now().clone();
                let is_behind = missed.is_some();
                self.behind = missed.map(|missed| Behind {
                    missed,
                    since: Instant::now(),
                });
                if is_behind {
                    self.pending = None;
                } else {
                    self.hears_all();
                }
                self.change(|state| {
                    let revision = state.revision;
                    if is_behind {
                        let loading = Condition::Loading;
                        state.screens.set_condition(self.screen, loading, revision);
                    } else if is_doubted && self.pending.is_none() {
                        state.screens.confirm(self.screen, revision);
                    }
                    state.page = Openness::Listening;
                    state.listen_afresh();
                })
            }
        }
    }

    /// Whether the page can have stayed the same because the update was gone when it asked for it:
    /// the server answers such a question with nothing, and somebody else can have asked for a
    /// document in between.
    fn may_have_lost_an_update(&self) -> bool {
        self.listens && self.inner.quiet.told_of_save_since(self.started)
    }

    /// Says when a question to the server has to wait for a save. Until the answer is there, the
    /// picture can be old.
    fn doubts_until_quiet(&self) -> bool {
        let mut is_doubted = false;
        if !self.inner.quiet.may_ask() {
            self.change(|state| is_doubted = state.screens.doubt(self.screen, state.revision));
        }
        is_doubted
    }

    /// Waits before each document until the server may be asked. This holds up what the page says,
    /// so the words of the server are heard here.
    fn until_quiet(&self) -> impl Fn() -> bool + Sync + use<'a> {
        let (inner, cancel, words) = (self.inner, self.cancel, self.words.clone());
        move || {
            inner.wait_for_quiet(&|| {
                if let Some(said) = words.as_ref().and_then(FollowRevision::last_word) {
                    inner.quiet.hear(said);
                }
                !ended(cancel)
            })
        }
    }

    fn hears_all(&mut self) {
        self.listens = true;
        self.found.is_whole = true;
    }

    /// The page took in what the server said, and it was not all that it missed. It is not waited
    /// for long: nothing says that another save of the same file comes.
    fn stays_behind(&mut self) -> bool {
        if self
            .behind
            .as_ref()
            .is_some_and(|it| it.since.elapsed() >= FOLLOW_QUIET)
        {
            return self.gives_up();
        }
        self.change(LiveState::server_spoke)
    }

    /// Ends the page, and a fresh one reads what this one missed.
    fn gives_up(&mut self) -> bool {
        self.found.missed = self.behind.take().map(|behind| behind.missed);
        false
    }

    /// Whether a page that goes on beside newer saves came to a picture of an older one.
    fn is_overtaken_by_now(&mut self, outcome: &Outcome, known: &ServedInputs) -> bool {
        if self.start.is_none() {
            return false;
        }
        self.is_behind = self.missed_of(&outcome.inputs, known).is_some();
        self.is_behind
    }

    /// Shows the picture of a page that came to it after a newer save, as an old one. A failure is
    /// not worth it: the newer save can be the repair.
    fn show_behind(&mut self, outcome: Outcome) -> bool {
        self.found.last = Some(Ended::of(&outcome, self.saves));
        let start = self.start.take().unwrap_or_default();
        let origin = &self.inner.common.origin;
        let may_ask = self.until_quiet();
        let mut changes = ServedChanges::with(&self.inner.texts, &may_ask);
        let now = changes.now(origin, &outcome.inputs);
        let is_whole = outcome.refused.is_empty()
            && now.as_ref().is_some_and(|now| {
                changes.is_of_one_save(origin, &start, &outcome.inputs, now) == Some(true)
            });
        self.start = Some(now.unwrap_or(start));
        if is_whole && let Ok(picture) = outcome.picture {
            self.change(|state| {
                state
                    .screens
                    .show_late(self.screen, picture, state.revision);
                state.server_spoke();
            });
        }
        true
    }

    /// The page is open, and what it shows is old already.
    fn open_behind(&mut self, facts: Option<Box<ServedFacts>>) -> bool {
        self.at_rest.store(true, Ordering::SeqCst);
        if let Some(facts) = facts {
            self.loaded = facts.inputs;
        }
        self.change(|state| state.page = Openness::Open)
    }

    fn missed_repair(&self, inputs: &ServedInputs) -> Option<ServedInputs> {
        let scripts = self
            .inner
            .lock()?
            .screens
            .repair_scripts(self.screen, inputs)?;
        // Even an answer known to the background reader can be new to this page.
        self.missed_of(&scripts, &ServedInputs::new())
    }

    fn missed_programs(&self, known: &ServedInputs) -> Option<ServedInputs> {
        self.missed_of(self.loaded_now(), known)
    }

    fn loaded_now(&self) -> &ServedInputs {
        // A page may already be listening while its opening is awaiting confirmation.
        match &self.pending {
            Some((_, Update::Picture(outcome, _))) => &outcome.inputs,
            Some((_, Update::Confirm(Some(facts)))) => &facts.inputs,
            Some((_, Update::Confirm(None) | Update::Unchanged)) | None => &self.loaded,
        }
    }

    /// A file that only names others by newer addresses is what the page loaded.
    fn missed_of(&self, loaded: &ServedInputs, known: &ServedInputs) -> Option<ServedInputs> {
        let origin = &self.inner.common.origin;
        let may_ask = self.until_quiet();
        let missed = missed_answers(origin, loaded, known, &may_ask)?;
        let mut changes = ServedChanges::with(&self.inner.texts, &may_ask);
        // Without an answer nothing is proven, and the page is loaded again.
        let programs = changes.new_programs(origin, loaded, missed.clone());
        let missed = programs.unwrap_or(missed);
        (!missed.is_empty()).then_some(missed)
    }

    /// A repair has its own stop flag. It may not have observed removal
    /// yet, so guard every update with the original selection as well.
    fn current(&self) -> Option<std::sync::MutexGuard<'a, LiveState>> {
        let state = self.inner.lock()?;
        (!ended(self.generation) && !ended(self.cancel)).then_some(state)
    }

    fn change(&self, change: impl FnOnce(&mut LiveState)) -> bool {
        let Some(mut state) = self.current() else {
            return false;
        };
        self.inner.commit(&mut state, change);
        true
    }

    fn publish(&mut self, revision: Option<FollowRevision>, update: Update) -> bool {
        let inner = self.inner;
        let Some(mut state) = self.current() else {
            return false;
        };
        if matches!(update, Update::Confirm(_)) {
            // The connection is open even if its first picture is already old.
            self.at_rest.store(true, Ordering::SeqCst);
            state.page = Openness::Open;
        }
        // Check after preparation AND after waiting for the viewer lock. An old
        // picture cannot advance the public revision or any of the accepted inputs.
        self.pending = update.publish(revision, self.pending.take(), |value| {
            inner.commit(&mut state, |state| self.accept(state, value));
        });
        let late = self.refused.late(&self.pending, Instant::now());
        if self.listens
            && let Some(picture) = late
        {
            inner.commit(&mut state, |state| {
                state
                    .screens
                    .show_late(self.screen, picture, state.revision);
            });
            self.refused.shown(&self.pending);
        }
        self.found.lost.is_none()
    }

    fn accept(&mut self, state: &mut LiveState, update: Update) {
        // A server can write each document anew, which says nothing about the others.
        let is_newer = match &update {
            Update::Picture(outcome, _) => Some(&outcome.inputs),
            Update::Confirm(facts) => facts.as_ref().map(|facts| &facts.inputs),
            Update::Unchanged => None,
        }
        .is_some_and(|loaded| {
            let mut loaded = loaded.clone();
            loaded.retain(|input, _| !input.is_document());
            differs(&state.answers, &loaded)
        });
        match update {
            Update::Unchanged if state.turns.hears_only_repeats() => {
                state.server_repeated();
                return;
            }
            Update::Unchanged => {}
            Update::Confirm(facts) => {
                if let Some(facts) = facts {
                    self.inner.learn(&facts.inputs);
                    self.found
                        .last
                        .get_or_insert_with(|| Ended::drawn(facts.inputs.clone()));
                    self.loaded = facts.inputs;
                    state.read_after = Some(self.started);
                    state.sheets = facts.sheets;
                }
                state.screens.confirm(self.screen, state.revision);
            }
            Update::Picture(mut outcome, sheets) => {
                if let Some(document) = outcome.document.take() {
                    self.inner.texts.keep_loaded(document);
                }
                self.found.last = Some(Ended::of(&outcome, self.saves));
                self.loaded.extend(outcome.inputs.clone());
                if outcome.picture.is_ok() {
                    state.read_after = Some(self.started);
                }
                // A page that is open already takes in the repair by itself.
                let first = !std::mem::replace(&mut self.has_begun, true);
                state.screens.current_inputs(
                    self.screen,
                    first,
                    &mut outcome.inputs,
                    &state.answers,
                );
                let lost =
                    state.finish_selected(self.screen, *outcome, self.has_opened && self.listens);
                self.found.lost = lost.filter(|_| first);
                if self.found.lost.is_none() {
                    self.found.drew_later |= self.draws_later;
                    state.sheets = sheets;
                }
            }
        }
        if self.has_opened && !self.listens {
            state.opening_settled(is_newer);
        } else {
            state.page_settled(is_newer);
        }
    }
}

impl LiveState {
    pub(super) fn finish_selected(
        &mut self,
        screen: &str,
        outcome: Outcome,
        listening: bool,
    ) -> Option<ServedInput> {
        // A save can arrive while dui is asking for another screen.
        // The page has applied it, so neither older cards using a changed
        // sheet nor first loads using a replaced script can be confirmed yet.
        let could_be_save = listening
            && self.page == Openness::Listening
            && self.turns.waits_for_one_look()
            && !self.turns.hears_only_repeats()
            && outcome.picture.is_ok()
            && outcome.failed.is_empty()
            && outcome.refused.is_empty();
        let check_now = could_be_save
            && ((!self.turns.waits_for_files()
                && self
                    .screens
                    .wait_for_shared_sheet(screen, &outcome.inputs, self.revision))
                || (super::rest::others_load(self)
                    && self.screens.replaced_script(screen, &outcome.inputs)));
        let lost = self.screens.finish(screen, outcome, self.revision);
        if check_now && lost.is_none() {
            self.turns.confirm_load();
        }
        lost
    }
}

#[cfg(test)]
mod tests;
