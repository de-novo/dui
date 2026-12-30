//! Whose turn it is when the server changed something: first the page that somebody looks at takes
//! the change in, then all screens are looked at, and only then others load.

use std::time::{Duration, Instant};

/// How long the others wait for the shown page. One that takes longer hangs, or waits itself for a
/// server that is busy with something else.
const PATIENCE: Duration = Duration::from_secs(10);
/// When all screens are looked at after what is most likely an echo: a question for a file that does
/// not compile makes a server speak to every open page, and a look at all screens is such a question.
/// A word about something else can hide behind it.
const ECHO_WAIT: Duration = Duration::from_secs(5);

#[derive(Default)]
pub(super) struct Turns {
    /// Counts what asks for a look at all screens: words of the server and ends of loading.
    words: u64,
    /// The words that were there when all screens were looked at last.
    looked: u64,
    /// The latest request to confirm a load that finished during a save.
    confirm_after: u64,
    /// When the first and the last echo came that nobody looked at all screens after.
    echoed: Option<[Instant; 2]>,
    /// Since when the shown page takes something in.
    taking_in: Option<Instant>,
    /// Whether that can be an echo.
    is_unclear: bool,
    /// Whether the server had said all of it before.
    is_repeated: bool,
}

impl Turns {
    /// The shown page heard something from the server and takes it in from now on. When that can be
    /// an echo, it is known only then what was said.
    pub(super) fn hear(&mut self, now: Instant, can_be_echo: bool, is_repeated: bool) {
        self.is_repeated = is_repeated && (self.is_repeated || self.taking_in.is_none());
        if can_be_echo {
            self.echo(now);
        } else {
            self.ask();
        }
        self.taking_in = Some(now);
        self.is_unclear = can_be_echo;
    }

    /// Whether the shown page takes in something that can be an echo, and can be news as well.
    pub(super) fn hears_a_possible_echo(&self) -> bool {
        self.taking_in.is_some() && self.is_unclear
    }

    /// Whether the shown page takes in nothing that the server had not said before.
    pub(super) fn hears_only_repeats(&self) -> bool {
        self.taking_in.is_some() && self.is_repeated
    }

    /// The server said again what it had said before.
    pub(super) fn echo(&mut self, now: Instant) {
        let [first, _] = self.echoed.unwrap_or([now; 2]);
        self.echoed = Some([first, now]);
    }

    /// The shown page is at rest again, or no longer there. Whether it was taking something in.
    pub(super) fn rest(&mut self) -> bool {
        self.taking_in.take().is_some()
    }

    /// All screens have to be looked at again.
    pub(super) fn ask(&mut self) {
        self.words += 1;
    }

    /// A check already in flight may never have asked for this page's inputs.
    pub(super) fn confirm_load(&mut self) {
        self.ask();
        self.confirm_after = self.words;
    }

    pub(super) fn covers_loads(&self, words: u64) -> bool {
        words >= self.confirm_after
    }

    /// The words that nobody looked at all screens for.
    pub(super) fn asked(&self) -> Option<u64> {
        (self.words > self.looked).then_some(self.words)
    }

    /// The same, or all words when an echo is old enough. Not while the shown page takes something
    /// in: a server can keep an update only until somebody asks for a document, and the look asks
    /// for all of them. The page would get nothing for it and stay as it was.
    pub(super) fn due(&self, now: Instant) -> Option<u64> {
        if self.takes_in(now) {
            return None;
        }
        let is_old = |[first, _]: &[Instant; 2]| now.duration_since(*first) >= ECHO_WAIT;
        let echo = self.echoed.filter(is_old);
        self.asked().or(echo.map(|_| self.words))
    }

    /// All screens were looked at for so many `words`, from `started` on.
    pub(super) fn look(&mut self, words: u64, started: Instant) {
        self.looked = words;
        let later = self.echoed.filter(|[_, last]| *last >= started);
        self.echoed = later.map(|[_, last]| [last; 2]);
    }

    /// Whether a screen may load that nobody waits for: what the server says now can make another
    /// one more important, or this one needless.
    pub(super) fn are_free(&self, now: Instant) -> bool {
        self.asked().is_none() && !self.takes_in(now)
    }

    /// Whether the shown page takes something in, and not for too long.
    fn takes_in(&self, now: Instant) -> bool {
        self.taking_in
            .is_some_and(|since| now.duration_since(since) < PATIENCE)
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
        turns.hear(start, false, false);
        assert_eq!(turns.asked(), Some(1));
        turns.look(1, start);
        assert_eq!(turns.asked(), None);
        assert!(!turns.are_free(start), "the shown page takes it in");
        turns.ask();
        turns.rest();
        assert!(!turns.are_free(start), "nobody knows which ones changed");
        turns.look(2, start);
        assert!(turns.are_free(start));
    }

    #[test]
    fn a_page_hears_only_repeats_until_the_server_says_something_new() {
        let start = Instant::now();
        let mut turns = Turns::default();
        let mut hear = |is_repeated| {
            turns.hear(start, is_repeated, is_repeated);
            turns.hears_only_repeats()
        };
        assert!(hear(true));
        assert!(hear(true));
        assert!(!hear(false));
        assert!(!hear(true), "the page takes the new word in still");
        turns.rest();
        assert!(!turns.hears_only_repeats());
        turns.hear(start, true, true);
        assert!(turns.hears_only_repeats());
    }

    #[test]
    fn a_word_during_a_look_asks_for_another_one() {
        let start = Instant::now();
        let mut turns = Turns::default();
        turns.ask();
        let words = turns.asked().expect("a look");
        turns.ask();
        turns.look(words, start);
        assert_eq!(turns.asked(), Some(2));
    }

    #[test]
    fn a_check_started_before_a_new_load_cannot_confirm_it() {
        let mut turns = Turns::default();
        turns.ask();
        let earlier = turns.asked().expect("checking other pages");
        turns.confirm_load();
        assert!(!turns.covers_loads(earlier));
        turns.look(earlier, Instant::now());
        let after = turns.asked().expect("new inputs need their own check");
        assert!(turns.covers_loads(after));
        turns.confirm_load();
        assert!(!turns.covers_loads(after));
    }

    #[test]
    fn a_look_waits_until_the_shown_page_took_the_word_in() {
        let start = Instant::now();
        let mut turns = Turns::default();
        turns.hear(start, false, false);
        assert_eq!(turns.asked(), Some(1));
        assert_eq!(turns.due(start), None);
        assert_eq!(turns.due(start + PATIENCE), Some(1), "it hangs");
        turns.rest();
        assert_eq!(turns.due(start), Some(1));
    }

    #[test]
    fn a_shown_page_that_hangs_holds_nobody_back_for_long() {
        let start = Instant::now();
        let mut turns = Turns::default();
        turns.hear(start, false, false);
        turns.look(1, start);
        assert!(!turns.are_free(start + PATIENCE / 2));
        assert!(turns.are_free(start + PATIENCE));
    }

    #[test]
    fn an_echo_asks_for_a_look_later_and_holds_nobody_back() {
        let start = Instant::now();
        let mut turns = Turns::default();
        turns.hear(start, true, false);
        turns.rest();
        assert!(turns.are_free(start));
        assert_eq!(turns.due(start + ECHO_WAIT / 2), None);
        assert_eq!(turns.due(start + ECHO_WAIT), Some(0));
        // The look itself makes the server speak again.
        let look = start + ECHO_WAIT;
        turns.look(0, look);
        assert_eq!(turns.due(look + ECHO_WAIT), None, "it is over");
        turns.echo(start);
        turns.echo(look);
        turns.look(0, look);
        assert_eq!(turns.due(look + ECHO_WAIT / 2), None);
        assert_eq!(turns.due(look + ECHO_WAIT), Some(0));
        turns.ask();
        assert_eq!(turns.due(look), Some(1), "news does not wait");
    }
}
