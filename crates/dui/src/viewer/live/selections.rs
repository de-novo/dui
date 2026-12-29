//! Which of several viewers of one size decides whose screen stays open.

use std::time::{Duration, Instant};

/// A viewer that is open asks again before this, also while it draws.
const IN_USE: Duration = Duration::from_secs(20);

/// What each viewer selected. Only one page of a size stays open: that of the last selection.
/// The screen of another viewer is drawn like all others.
#[derive(Default)]
pub(super) struct Selections {
    known: Vec<Selection>,
    /// The viewer whose screen stays open.
    decides: String,
}

struct Selection {
    viewer: String,
    screen: String,
    asked: Instant,
}

impl Selections {
    /// An identified window asked for another size. Anonymous requests
    /// can be from different windows so they never evict one another.
    pub(super) fn leave(&mut self, viewer: &str) -> bool {
        if viewer.is_empty() {
            return false;
        }
        let before = self.known.len();
        self.known.retain(|other| other.viewer != viewer);
        before > 0 && self.known.is_empty()
    }

    pub(super) fn has_viewer(&self) -> bool {
        !self.known.is_empty()
    }

    /// Whether `screen` is to stay open from `now` on, because `viewer` selected it just now or
    /// nobody uses the viewer that selected the last one.
    pub(super) fn ask(&mut self, viewer: &str, screen: &str, now: Instant) -> bool {
        self.known
            .retain(|other| other.viewer == viewer || now.duration_since(other.asked) < IN_USE);
        let before = self.known.iter().position(|known| known.viewer == viewer);
        let before = before.map(|index| self.known.remove(index).screen);
        self.known.push(Selection {
            viewer: viewer.to_owned(),
            screen: screen.to_owned(),
            asked: now,
        });
        let is_new = before.is_none_or(|before| before != screen);
        let is_alone = !self.known.iter().any(|known| known.viewer == self.decides);
        if is_new || is_alone {
            viewer.clone_into(&mut self.decides);
        }
        self.decides == viewer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moving_a_window_only_pauses_the_size_it_leaves_empty() {
        let mut selections = Selections::default();
        let now = Instant::now();
        assert!(selections.ask("first", "/", now));
        assert!(selections.ask("second", "/tasks", now));
        assert!(!selections.leave("second"));
        assert!(selections.ask("first", "/", now));
        assert!(selections.leave("first"));
        assert!(!selections.has_viewer());
        assert!(!selections.leave("first"));
        assert!(selections.ask("first", "/", now));
        assert!(selections.has_viewer());
        assert!(selections.ask("", "/settings", now));
        assert!(!selections.leave("first"));
        assert!(!selections.leave(""));
        assert!(selections.has_viewer());
    }

    #[test]
    fn two_viewers_that_ask_in_turn_do_not_take_the_page_from_each_other() {
        let start = Instant::now();
        let mut selections = Selections::default();
        assert!(selections.ask("a", "/", start));
        assert!(selections.ask("b", "/tasks", start));
        for second in 1..60 {
            let now = start + Duration::from_secs(second);
            assert!(!selections.ask("a", "/", now), "after {second} s");
            assert!(selections.ask("b", "/tasks", now), "after {second} s");
        }
        // The one that selects something has it from then on.
        let now = start + Duration::from_secs(60);
        assert!(selections.ask("a", "/users", now));
        assert!(!selections.ask("b", "/tasks", now));
    }

    #[test]
    fn the_screen_of_the_viewer_that_stays_opens_when_the_other_one_is_gone() {
        let start = Instant::now();
        let mut selections = Selections::default();
        selections.ask("a", "/", start);
        selections.ask("b", "/tasks", start);
        assert!(!selections.ask("a", "/", start + IN_USE / 2));
        assert!(selections.ask("a", "/", start + IN_USE));
    }
}
