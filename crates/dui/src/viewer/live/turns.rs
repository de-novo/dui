//! Whose turn it is when the server changed something: first the page that somebody looks at takes
//! the change in, then all screens are looked at, and only then others load.

use std::time::{Duration, Instant};

/// How long the others wait for the shown page. One that takes longer hangs, or waits itself for a
/// server that is busy with something else.
const PATIENCE: Duration = Duration::from_secs(10);

#[derive(Default)]
pub(super) struct Turns {
    /// Counts what asks for a look at all screens: words of the server and ends of loading.
    words: u64,
    /// The words that were there when all screens were looked at last.
    looked: u64,
    /// Since when the shown page takes something in.
    taking_in: Option<Instant>,
}

impl Turns {
    /// The shown page heard something from the server and takes it in from now on.
    pub(super) fn hear(&mut self, now: Instant) {
        self.words += 1;
        self.taking_in = Some(now);
    }

    /// The shown page is at rest again, or no longer there.
    pub(super) fn rest(&mut self) {
        self.taking_in = None;
    }

    /// All screens have to be looked at again.
    pub(super) fn ask(&mut self) {
        self.words += 1;
    }

    /// The words that nobody looked at all screens for.
    pub(super) fn asked(&self) -> Option<u64> {
        (self.words > self.looked).then_some(self.words)
    }

    /// All screens were looked at for so many `words`.
    pub(super) fn look(&mut self, words: u64) {
        self.looked = words;
    }

    /// Whether a screen may load that nobody waits for: what the server says now can make another
    /// one more important, or this one needless.
    pub(super) fn are_free(&self, now: Instant) -> bool {
        let waits = |since: Instant| now.duration_since(since) < PATIENCE;
        self.asked().is_none() && !self.taking_in.is_some_and(waits)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn others_load_after_the_shown_page_and_a_look_at_all_screens() {
        let start = Instant::now();
        let mut turns = Turns::default();
        assert!(turns.are_free(start));
        turns.hear(start);
        assert_eq!(turns.asked(), Some(1));
        turns.look(1);
        assert_eq!(turns.asked(), None);
        assert!(!turns.are_free(start), "the shown page takes it in");
        turns.ask();
        turns.rest();
        assert!(!turns.are_free(start), "nobody knows which ones changed");
        turns.look(2);
        assert!(turns.are_free(start));
    }

    #[test]
    fn a_word_during_a_look_asks_for_another_one() {
        let mut turns = Turns::default();
        turns.ask();
        let words = turns.asked().expect("a look");
        turns.ask();
        turns.look(words);
        assert_eq!(turns.asked(), Some(2));
    }

    #[test]
    fn a_shown_page_that_hangs_holds_nobody_back_for_long() {
        let start = Instant::now();
        let mut turns = Turns::default();
        turns.hear(start);
        turns.look(1);
        assert!(!turns.are_free(start + PATIENCE / 2));
        assert!(turns.are_free(start + PATIENCE));
    }
}
