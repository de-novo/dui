//! What an open page makes of a save shows at once. Its state is older than the save, so it can
//! lack something that a load of the saved files has. When the saves pause, one fresh load of the
//! shown screen decides what the card says.

use super::{Cancel, Inner, LiveState, Openness, page, screens::Verdict};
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
    /// The page takes in a word that can be another save.
    is_held: bool,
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
            is_held: false,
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
        check.is_held = true;
        if !check.goes_on {
            check.was_ended |= self.taken.remove(&self.shown).is_some();
        }
    }

    /// What the server said was nothing for the open page.
    pub(super) fn release_check(&mut self, now: Instant) {
        if let Some(check) = &mut self.check
            && std::mem::take(&mut check.is_held)
        {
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

    /// Opens the fresh page beside the open one.
    pub(super) fn start_check(&mut self, inner: &Arc<Inner>) {
        let mine = Cancel::new();
        let (inner, screen, flag) = (Arc::clone(inner), self.shown.clone(), Arc::clone(&mine.0));
        self.taken.insert(self.shown.clone(), mine);
        thread::spawn(move || page::follow_afresh(&inner, &screen, &flag));
    }

    /// The fresh page is open and takes the place of the other one, also when both show the same.
    /// False when nobody waits for it any more.
    pub(super) fn take_place(&mut self) -> bool {
        let Some(open) = self.check.take().and_then(|_| self.foreground.upgrade()) else {
            return false;
        };
        let Some(mine) = self.taken.remove(&self.shown) else {
            return false;
        };
        self.stop_hearing();
        open.replace(mine);
        true
    }

    /// The fresh page has no picture, so the one of the open page stays.
    pub(super) fn fail_check(&mut self, reason: &str) {
        if self.check.take().is_some() {
            self.taken.remove(&self.shown);
            let verdict =
                Verdict::Unchecked(format!("Updated in place. A fresh load failed: {reason}"));
            let revision = self.revision;
            self.screens.set_verdict(&self.shown, verdict, revision);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{silent_save::Saved, viewer::live::OpenPage};
    use dui_ports::Words;
    use std::sync::{Weak, atomic::Ordering};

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

    /// Without this no fresh load begins while a map fills.
    #[test]
    fn words_that_follow_a_question_of_dui_do_not_hold_the_fresh_load() {
        let now = Instant::now();
        for (dui_asks, goes_on) in [(true, true), (false, false)] {
            let mut state = open_page(now);
            state.server_heard(Words::New, dui_asks);
            assert_eq!(state.is_check_due(now + PAUSE), goes_on);
            state.release_check(Instant::now());
            assert_eq!(state.is_check_due(now + PAUSE), goes_on);
            load(&mut state);
            state.server_heard(Words::New, dui_asks);
            assert_eq!(state.taken.contains_key("shown"), goes_on);
        }
        // A save among them ends the load.
        let mut state = open_page(now);
        load(&mut state);
        state.server_heard(Words::New, true);
        state.took_in_place(Instant::now());
        assert!(state.taken.is_empty() && !state.is_check_due(now + PAUSE));
    }

    /// The page has a check that began now, and saves are seen.
    fn loading(began: Instant) -> LiveState {
        let mut state = open_page(began);
        state.turns.see_saves();
        load(&mut state);
        state.foreground = Weak::new();
        state
    }

    /// The word is taken for an answer to dui, and the open page makes nothing of it.
    #[test]
    fn a_save_that_no_page_takes_in_starts_the_fresh_load_again() {
        let now = Instant::now();
        let mut state = loading(now);
        state.server_heard(Words::New, true);
        state.release_check(Instant::now());
        assert!(state.taken.contains_key("shown"), "nobody knows of a save");
        state.file_saved(Saved {
            after: now,
            before: Instant::now(),
        });
        assert!(state.taken.is_empty() && state.check.is_some());
        // The build of that save ends later. Each word can be about it, however many come.
        for _ in 0..3 {
            load(&mut state);
            state.server_heard(Words::New, true);
            state.release_check(Instant::now());
            assert!(state.taken.is_empty() && state.check.is_some());
        }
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
    fn a_fresh_page_ends_the_open_one_and_only_when_it_is_still_waited_for() {
        let now = Instant::now();
        let mut state = open_page(now);
        let open = OpenPage::new();
        let before = open.renew();
        state.foreground = Arc::downgrade(&open);
        load(&mut state);
        let mine = Arc::clone(&state.taken["shown"].0);
        assert!(state.take_place());
        assert!(before.load(Ordering::SeqCst) && !mine.load(Ordering::SeqCst));
        assert!(!state.is_check_due(now + PAUSE));
        assert!(!state.take_place());
        // One without a picture ends itself.
        state.took_in_place(now);
        load(&mut state);
        let failed = Arc::clone(&state.taken["shown"].0);
        state.fail_check("no session");
        assert!(failed.load(Ordering::SeqCst) && !mine.load(Ordering::SeqCst));
        assert!(!state.is_check_due(now + PAUSE));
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
