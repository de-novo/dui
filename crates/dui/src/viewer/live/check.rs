//! What an open page makes of a save shows at once. Its state is older than the save, so it can
//! lack something that a load of the saved files has. When the saves pause, one fresh load of the
//! shown screen decides what the card says.

use super::{Inner, LiveState, Openness, Outcome, page, screens::Verdict};
use crate::served_inputs::ServedInputs;
use std::{
    env,
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

const PAUSE: Duration = Duration::from_secs(1);
/// Another pause in milliseconds, for tests that look at a page which stays open.
const PAUSE_VARIABLE: &str = "DUI_FRESH_LOAD_PAUSE_MS";

/// The fresh load that the shown screen waits for.
pub(super) struct Check {
    /// When its page took something in last.
    since: Instant,
    pause: Duration,
    /// A word of the server ended a load.
    was_ended: bool,
    /// That word changed nothing. The load itself can make the server speak, so the next one goes
    /// on until the page has another picture.
    goes_on: bool,
}

impl Check {
    fn after(now: Instant) -> Self {
        let pause = env::var(PAUSE_VARIABLE).ok().and_then(|it| it.parse().ok());
        Self {
            since: now,
            pause: pause.map_or(PAUSE, Duration::from_millis),
            was_ended: false,
            goes_on: false,
        }
    }

    fn is_due(&self, now: Instant) -> bool {
        now.duration_since(self.since) >= self.pause
    }
}

impl LiveState {
    /// The open page took a save in, with another picture or without one.
    pub(super) fn took_in_place(&mut self, now: Instant) {
        self.taken.remove(&self.shown);
        self.check = Some(Check::after(now));
        let revision = self.revision;
        self.screens
            .set_verdict(&self.shown, Verdict::Checking, revision);
    }

    /// The server says something new, which can be another save. The page has the computer for
    /// itself then.
    pub(super) fn hold_check(&mut self) {
        let Some(check) = &mut self.check else {
            return;
        };
        check.since = Instant::now();
        if !check.goes_on {
            check.was_ended |= self.taken.remove(&self.shown).is_some();
        }
    }

    /// What the server said was nothing for the open page.
    pub(super) fn release_check(&mut self, now: Instant) {
        if let Some(check) = &mut self.check {
            check.since = now;
            check.goes_on |= std::mem::take(&mut check.was_ended);
        }
    }

    /// A page that opens now is the fresh load.
    pub(super) fn drop_check(&mut self) {
        if self.check.take().is_some() {
            self.taken.remove(&self.shown);
        }
    }

    pub(super) fn is_check_due(&self, now: Instant) -> bool {
        self.page != Openness::Opening
            && !self.taken.contains_key(&self.shown)
            && self.check.as_ref().is_some_and(|check| check.is_due(now))
    }
}

/// The fresh load that began at `started` came to `outcome`. Its page takes the place of the open
/// one, also when both show the same. Without a picture the open one stays.
pub(super) fn decide(
    inner: &Arc<Inner>,
    state: &mut LiveState,
    outcome: Outcome,
    started: Instant,
) {
    if state.check.take().is_none() {
        return;
    }
    let screen = state.shown.clone();
    let revision = state.revision;
    if let Err(reason) = &outcome.picture {
        let verdict =
            Verdict::Unchecked(format!("Updated in place. A fresh load failed: {reason}"));
        state.screens.set_verdict(&screen, verdict, revision);
        return;
    }
    let is_newer = is_other(&state.answers, &outcome.inputs);
    if state.screens.finish(&screen, outcome, revision).is_some() {
        return;
    }
    if is_newer {
        state.turns.ask();
    }
    state.stop_hearing();
    state.page = Openness::Opening;
    state.read_after = Some(started);
    let Some(open) = state.foreground.upgrade() else {
        return;
    };
    let cancel = open.renew();
    let inner = Arc::clone(inner);
    thread::spawn(move || page::follow(&inner, &screen, &cancel));
}

fn is_other(known: &ServedInputs, loaded: &ServedInputs) -> bool {
    super::rest::differs(known, loaded)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::viewer::live::Cancel;

    /// A page that is open and took a save in at `now`.
    fn open_page(now: Instant) -> LiveState {
        let mut state = LiveState::new(vec!["shown".to_owned()], 1);
        "shown".clone_into(&mut state.shown);
        state.page = Openness::Open;
        state.took_in_place(now);
        state
    }

    fn load(state: &mut LiveState) {
        state.taken.insert("shown".to_owned(), Cancel::new());
    }

    #[test]
    fn the_fresh_load_waits_until_the_saves_pause_and_there_is_one_at_a_time() {
        let now = Instant::now();
        let mut state = open_page(now);
        assert!(!state.is_check_due(now + PAUSE / 2));
        assert!(state.is_check_due(now + PAUSE));
        load(&mut state);
        assert!(!state.is_check_due(now + PAUSE));
        // The next save ends it, and the pause begins again.
        state.took_in_place(now + PAUSE);
        assert!(state.taken.is_empty());
        assert!(!state.is_check_due(now + PAUSE + PAUSE / 2));
        assert!(state.is_check_due(now + PAUSE * 2));
        state.page = Openness::Opening;
        assert!(!state.is_check_due(now + PAUSE * 2));
    }

    #[test]
    fn a_load_that_makes_the_server_speak_is_ended_once_only() {
        let mut state = open_page(Instant::now());
        load(&mut state);
        state.hold_check();
        assert!(state.taken.is_empty());
        state.release_check(Instant::now());
        load(&mut state);
        state.hold_check();
        assert!(!state.taken.is_empty());
        // A save that changes the page ends it all the same.
        state.took_in_place(Instant::now());
        assert!(state.taken.is_empty());
    }

    #[test]
    fn a_page_that_opens_needs_no_fresh_load() {
        let now = Instant::now();
        let mut state = open_page(now);
        load(&mut state);
        state.drop_check();
        assert!(state.taken.is_empty() && !state.is_check_due(now + PAUSE));
    }
}
