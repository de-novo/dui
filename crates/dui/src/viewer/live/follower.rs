//! Takes in what the page of the shown screen says while it is opened and stays open.

use super::{
    Inner, LiveState, Openness, Outcome, ended,
    kept::Restylable,
    missed::missed_answers,
    page::PageStep,
    repair::{Ended, is_overtaken},
};
use crate::{
    served_changes::ServedChanges,
    served_inputs::{ServedFacts, ServedInput, ServedInputs},
};
use dui_ports::FollowRevision;
use std::{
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
    /// The server has a newer version of what the page computes with.
    pub(super) is_overtaken: bool,
    /// It was open for good.
    pub(super) was_open: bool,
    /// Why it could not stay open.
    pub(super) refused: Option<String>,
}

/// Only the latest prepared result is retained. A later update that makes no
/// change can confirm the same picture without repeating layout or serialization.
enum Update {
    Picture(Outcome, Vec<Arc<str>>),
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
            .publish(latest, commit)
            .err()
            .map(|update| (revision, update))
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
    /// It said something already.
    has_begun: bool,
    /// What the page that stays open loaded, also since it is open.
    loaded: ServedInputs,
    pending: Pending,
    pub(super) found: Found,
}

impl<'a> Follower<'a> {
    pub(super) fn new(
        inner: &'a Inner,
        screen: &'a str,
        generation: &'a AtomicBool,
        cancel: &'a AtomicBool,
        at_rest: &'a AtomicBool,
    ) -> Self {
        Self {
            inner,
            screen,
            generation,
            cancel,
            at_rest,
            started: Instant::now(),
            has_begun: false,
            loaded: ServedInputs::new(),
            pending: None,
            found: Found::default(),
        }
    }

    /// The kept page of the screen, which can be opened again as it is, and whether the picture
    /// was drawn from it.
    pub(super) fn kept(&self) -> Option<(Arc<dyn Restylable>, bool)> {
        self.current()?.screens.kept(self.screen)
    }

    /// False when the page has to end. A page for which `known` answers were missed before ends
    /// only for others: the server can answer it and dui differently.
    pub(super) fn take(&mut self, step: PageStep, known: &ServedInputs) -> bool {
        match step {
            PageStep::Heard => self.change(LiveState::server_heard),
            PageStep::Refused(reason) => {
                self.found.refused = Some(reason);
                true
            }
            PageStep::Unchanged(revision) => self.publish(Some(revision), Update::Unchanged),
            PageStep::Settled(outcome, sheets, revision) => {
                self.publish(revision, Update::Picture(outcome, sheets))
            }
            PageStep::Early(model, times) => {
                let screen = self.screen;
                self.change(|state| {
                    let revision = state.revision;
                    state.screens.show_early(screen, model, times, revision);
                })
            }
            PageStep::Pending => true,
            PageStep::Computing { inputs, over } => {
                let screen = self.screen;
                self.change(|state| state.screens.set_computing(Some(screen), state.revision));
                let computes = || !ended(self.generation) && !ended(self.cancel) && !ended(&over);
                self.found.is_overtaken = is_overtaken(self.inner, self.screen, &inputs, &computes);
                !self.found.is_overtaken
            }
            PageStep::Opened(facts, revision) => {
                self.found.was_open = true;
                self.publish(Some(revision), Update::Confirm(facts))
            }
            PageStep::Listens => {
                self.found.missed = self.missed_programs(known);
                self.found.missed.is_none()
                    && self.change(|state| {
                        state.page = Openness::Listening;
                        state.listen_afresh();
                    })
            }
        }
    }

    /// A file that only names others by newer addresses is what the page loaded.
    fn missed_programs(&self, known: &ServedInputs) -> Option<ServedInputs> {
        let origin = &self.inner.common.origin;
        // A page may already be listening while its opening is awaiting confirmation.
        let loaded = match &self.pending {
            Some((_, Update::Picture(outcome, _))) => &outcome.inputs,
            Some((_, Update::Confirm(Some(facts)))) => &facts.inputs,
            Some((_, Update::Confirm(None) | Update::Unchanged)) | None => &self.loaded,
        };
        let missed = missed_answers(origin, loaded, known)?;
        let mut changes = ServedChanges::with(&self.inner.texts);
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
        self.found.lost.is_none()
    }

    fn accept(&mut self, state: &mut LiveState, update: Update) {
        match update {
            Update::Unchanged => {}
            Update::Confirm(facts) => {
                if let Some(facts) = facts {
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
                self.found.last = Some(Ended::of(&outcome));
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
                let lost = state.screens.finish(self.screen, outcome, state.revision);
                self.found.lost = lost.filter(|_| first);
                if self.found.lost.is_none() {
                    state.sheets = sheets;
                }
            }
        }
        state.server_spoke();
    }
}

#[cfg(test)]
mod tests;
