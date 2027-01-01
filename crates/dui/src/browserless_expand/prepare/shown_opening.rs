//! Owns which state of a served page is opened: the first other one that draws, when the default
//! draws nothing. It is the rule of `shown_state`, for pages of a running server.

use super::{
    super::{
        request::PrepareModelRequest,
        runtime_stylesheets::KnownStylesheets,
        shown_state::{EmptyPage, draws, in_state, label},
    },
    follow::{self, ServedStep, Take},
    kept::{self, KeptDocument, StaysOpen},
};
use dui_core::source_model::{ShownState, SourceModel};
use dui_ports::FollowEnd;
use std::sync::Arc;

/// Executes the served document and gives what it comes to, also every later state, until `take`
/// answers false.
pub fn served_model(
    model: &SourceModel,
    request: &PrepareModelRequest<'_>,
    take: Take<'_>,
) -> Result<FollowEnd, String> {
    let shown = run_shown(request, take, |request, take| {
        follow::follow_page(model, request, take)
    })?;
    // The default may draw something by now, which only another page of its own can tell.
    Ok(match shown.is_outdated {
        true => FollowEnd::Renewed,
        false => shown.end,
    })
}

/// Executes the served document once and gives what it comes to.
pub(crate) fn load_served_model(
    model: &SourceModel,
    request: &PrepareModelRequest<'_>,
    sheets: &Arc<KnownStylesheets>,
    take: impl FnOnce(ServedStep<'_>),
) -> Result<Option<KeptDocument>, String> {
    let mut take = Some(take);
    let mut take_once = |step: ServedStep<'_>| {
        if let Some(take) = take.take() {
            take(step);
        }
        true
    };
    let shown = run_shown(request, &mut take_once, |request, take| {
        kept::load_page(model, request, sheets, |step| {
            take(step);
        })
    })?;
    Ok(shown.end.map(|document| document.showing(shown.state)))
}

impl KeptDocument {
    /// Follows the document as [`served_model`] follows one that it opens. A picture that
    /// `is_drawn` of it needs no other one while the server has nothing else.
    pub(crate) fn follow(
        &self,
        model: &SourceModel,
        request: &PrepareModelRequest<'_>,
        page: StaysOpen,
        is_drawn: bool,
        take: Take<'_>,
    ) -> Result<FollowEnd, String> {
        let mut is_outdated = false;
        let end = match self.shown() {
            Some(state) => {
                let mut other = OtherState::default();
                let end = in_state(request, &state.name, |request| {
                    self.reopen(model, request, page, is_drawn, &mut |step| {
                        other.goes_on_after(step, request, state, take)
                    })
                });
                is_outdated = other.is_outdated || !other.is_chosen;
                end
            }
            None => self.reopen(model, request, page, is_drawn, &mut |step| {
                if let ServedStep::Settled(own, ..) = &step {
                    is_outdated = request.state.is_none() && EmptyPage::of(own).is_some();
                }
                !is_outdated && take(step)
            }),
        };
        // Which state draws now is found out from the default, which has a page of its own.
        end.map(|end| match is_outdated {
            true => FollowEnd::Renewed,
            false => end,
        })
    }
}

/// The end of a page, and which state it was in.
struct Shown<T> {
    end: T,
    /// Nothing when it is the one that was asked for.
    state: Option<ShownState>,
    /// Whether the page changed since another state was chosen.
    is_outdated: bool,
}

/// Runs the page of `request` with `run`, which gives every step to its second argument until
/// that answers false. As soon as the default draws nothing, the page of another state that draws
/// takes its place, with the name of the state on every picture.
fn run_shown<T>(
    request: &PrepareModelRequest<'_>,
    take: Take<'_>,
    run: impl Fn(&PrepareModelRequest<'_>, Take<'_>) -> Result<T, String>,
) -> Result<Shown<T>, String> {
    let as_asked = |end| Shown {
        end,
        state: None,
        is_outdated: false,
    };
    if request.state.is_some() {
        return run(request, take).map(as_asked);
    }
    let mut empty = None;
    let own = run(request, &mut |step| {
        if let ServedStep::Settled(own, ..) = &step {
            empty = EmptyPage::of(own);
        }
        empty.is_none() && take(step)
    });
    let Some(empty) = empty else {
        return own.map(as_asked);
    };
    for state in empty.others() {
        let mut other = OtherState::default();
        let end = in_state(request, &state.name, |request| {
            run(request, &mut |step| {
                other.goes_on_after(step, request, &state, take)
            })
        });
        if other.is_chosen {
            return end.map(|end| Shown {
                end,
                state: Some(state),
                is_outdated: other.is_outdated,
            });
        }
    }
    // No other state says more than the default and its reason.
    run(request, take).map(as_asked)
}

/// What is known of the page of another state.
#[derive(Default)]
struct OtherState {
    /// Whether its end is that of the whole run: `take` had a step of it, and it drew something
    /// if it came to anything.
    is_chosen: bool,
    /// Whether a picture of it is there. One that was kept is, as soon as the page is open.
    is_shown: bool,
    is_outdated: bool,
}

impl OtherState {
    /// Gives a step with a picture its label. The first one decides whether the page is shown, and
    /// a later picture ends it, after `take` has it. A step without a picture decides nothing: how
    /// many of them come first depends on the speed of the computer.
    fn goes_on_after(
        &mut self,
        mut step: ServedStep<'_>,
        request: &PrepareModelRequest<'_>,
        state: &ShownState,
        take: Take<'_>,
    ) -> bool {
        // It would have no label, and what follows decides whether this page is shown at all.
        if matches!(step, ServedStep::Early(..)) {
            return true;
        }
        let mut has_picture = false;
        if let ServedStep::Settled(page, ..) = &mut step {
            has_picture = page.failure.is_none();
            if !self.is_shown && !draws(page) {
                self.is_chosen = false;
                return false;
            }
            label(page, request, state);
        }
        let is_later = has_picture && self.is_shown;
        self.is_shown |= has_picture || matches!(step, ServedStep::Opened(..));
        self.is_chosen = true;
        let goes_on = take(step);
        self.is_outdated = goes_on && is_later;
        goes_on && !self.is_outdated
    }
}

#[cfg(test)]
mod tests;
