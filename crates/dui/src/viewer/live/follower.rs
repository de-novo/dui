//! Takes in what the page of the shown screen says while it is opened and stays open.

use super::{
    Inner, LiveState, Openness, Outcome, kept::Restylable, missed::missed_answers, page::PageStep,
};
use crate::{
    served_changes::ServedChanges,
    served_inputs::{ServedInput, ServedInputs, replaced},
};
use std::{
    sync::{Arc, atomic::AtomicBool},
    time::Instant,
};

/// What a page loaded that ended without a picture, and the scripts that broke it.
pub(super) type Broken = (ServedInputs, Vec<ServedInput>);

/// One opening of the page of `screen`.
pub(super) struct Follower<'a> {
    inner: &'a Inner,
    screen: &'a str,
    cancel: &'a AtomicBool,
    started: Instant,
    /// It said something already.
    has_begun: bool,
    /// What the page that stays open loaded, also since it is open.
    loaded: ServedInputs,
    /// Older versions of what it loaded, which its worker goes on naming.
    replaced: ServedInputs,
    /// A script of the last picture that the server refused to this page at its start.
    pub(super) lost: Option<ServedInput>,
    pub(super) broken: Option<Broken>,
    /// A save that the page has not read and will not hear of.
    pub(super) missed: Option<ServedInputs>,
}

impl<'a> Follower<'a> {
    pub(super) fn new(inner: &'a Inner, screen: &'a str, cancel: &'a AtomicBool) -> Self {
        Self {
            inner,
            screen,
            cancel,
            started: Instant::now(),
            has_begun: false,
            loaded: ServedInputs::new(),
            replaced: ServedInputs::new(),
            lost: None,
            broken: None,
            missed: None,
        }
    }

    /// The kept page of the screen, which can be opened again as it is, and whether the picture
    /// was drawn from it.
    pub(super) fn kept(&self) -> Option<(Arc<dyn Restylable>, bool)> {
        self.inner.lock()?.screens.kept(self.screen)
    }

    /// False when the page has to end. A page for which `known` answers were missed before ends
    /// only for others: the server can answer it and dui differently.
    pub(super) fn take(&mut self, step: PageStep, known: &ServedInputs) -> bool {
        match step {
            PageStep::Heard => self.change(LiveState::server_heard),
            PageStep::Unchanged => self.change(LiveState::server_spoke),
            PageStep::Settled(outcome, sheets) => self.settled(outcome, sheets),
            PageStep::Opened(facts) => {
                let screen = self.screen;
                let sheets = facts.map(|facts| {
                    self.loaded = facts.inputs;
                    facts.sheets
                });
                let started = self.started;
                self.change(|state| {
                    if let Some(sheets) = sheets {
                        state.read_after = Some(started);
                        state.sheets = sheets;
                    }
                    state.page = Openness::Open;
                    state.screens.confirm(screen, state.revision);
                    state.server_spoke();
                })
            }
            PageStep::Listens => {
                self.missed = self.missed_programs(known);
                self.missed.is_none()
                    && self.change(|state| {
                        state.page = Openness::Listening;
                        state.last_word = Some(Instant::now());
                    })
            }
        }
    }

    /// A file that only names others by newer addresses is what the page loaded.
    fn missed_programs(&self, known: &ServedInputs) -> Option<ServedInputs> {
        let origin = &self.inner.common.origin;
        let missed = missed_answers(origin, &self.loaded, known)?;
        let mut changes = ServedChanges::with(&self.inner.texts);
        // Without an answer nothing is proven, and the page is loaded again.
        let programs = changes.new_programs(origin, &self.loaded, missed.clone());
        let missed = programs.unwrap_or(missed);
        (!missed.is_empty()).then_some(missed)
    }

    fn change(&self, change: impl FnOnce(&mut LiveState)) -> bool {
        self.inner.change(self.cancel, change)
    }

    fn settled(&mut self, mut outcome: Outcome, sheets: Vec<Arc<str>>) -> bool {
        // A save can break the page between its first picture and the one that stays.
        let is_broken = outcome.picture.is_err();
        self.broken = is_broken.then(|| (outcome.inputs.clone(), outcome.failed.clone()));
        self.loaded.extend(outcome.inputs.clone());
        self.leave_replaced_out(&mut outcome.inputs);
        // A page that is open already takes in the repair by itself.
        let is_first = !std::mem::replace(&mut self.has_begun, true);
        let mut lost = None;
        let screen = self.screen;
        let started = self.started;
        let goes_on = self.change(|state| {
            if !is_broken {
                state.read_after = Some(started);
            }
            let revision = state.revision;
            let missing = state.screens.finish(screen, outcome, revision);
            lost = missing.filter(|_| is_first);
            if lost.is_none() {
                state.sheets = sheets;
            }
            state.server_spoke();
        });
        self.lost = lost;
        goes_on && self.lost.is_none()
    }

    /// Each save gives a file one more address. Without this, all of them would be asked for after
    /// each later save.
    fn leave_replaced_out(&mut self, inputs: &mut ServedInputs) {
        if let Some(state) = self.inner.lock() {
            self.replaced.extend(replaced(inputs, &state.answers));
        }
        inputs.retain(|input, answer| self.replaced.get(input) != Some(answer));
    }
}
