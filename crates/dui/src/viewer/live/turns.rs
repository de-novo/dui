//! Whose turn it is when the server changed something: first the page that somebody looks at takes
//! the change in, then all screens are looked at, and only then others load.

use crate::silent_save::Saved;
use std::time::{Duration, Instant};

/// How long the others wait for the shown page. One that takes longer hangs, or waits itself for a
/// server that is busy with something else.
const PATIENCE: Duration = Duration::from_secs(10);
/// When all screens are looked at after what is most likely an echo: a question for a file that does
/// not compile makes a server speak to every open page, and a look at all screens is such a question.
/// A word about something else can hide behind it.
const ECHO_WAIT: Duration = Duration::from_secs(5);
/// How long the look for answers to dui waits for other screens to load. A map can take minutes to
/// fill, and a change that no saved file tells of can hide behind an answer all that time.
const FILL_WAIT: Duration = Duration::from_secs(30);
/// How long after a saved file new words can be about it, also while dui asks. A build can take long.
const SAVE_WAIT: Duration = Duration::from_secs(10);

/// How many times longer the look after so many `rounds` waits. A single word that comes during a
/// look happens with any server, and what it is about is not to wait for long. No wait is longer than
/// about ten minutes: until the look, a card can be current with an old picture.
fn confirmed_waits(rounds: u32) -> u32 {
    2_u32.saturating_pow(rounds.saturating_sub(2).min(7))
}

#[derive(Default)]
pub(super) struct Turns {
    /// Counts what asks for a look at all screens: words of the server and ends of loading.
    words: u64,
    /// Counts what can come from outside: words of the server that are none of its answers to dui, and
    /// saved files. Only these give a screen that failed another turn.
    news: u64,
    /// The words that were there when all screens were looked at last.
    looked: u64,
    /// The latest request to confirm a load that finished during a save.
    confirm_after: u64,
    /// When the first and the last echo came that nobody looked at all screens after.
    echoed: Option<[Instant; 2]>,
    /// Since when the shown page takes something in.
    taking_in: Option<Instant>,
    /// The start of one uninterrupted wait, even when no server word arrives.
    busy_since: Option<Instant>,
    /// Whether that can be an echo.
    is_unclear: bool,
    /// Whether the server had said all of it before.
    is_repeated: bool,
    /// Whether no server said anything: the page only learned that it cannot connect.
    is_nothing: bool,
    /// Whether it is only an answer to dui's own questions.
    is_own: bool,
    /// When the server said something new last that was taken for such an answer.
    answered: Option<Instant>,
    /// How often it did.
    answers: u64,
    /// When a file was saved last.
    saved: Option<Instant>,
    /// Whether all of it came while dui asked the server something. New words count as well here,
    /// other than for `is_own`.
    is_answer: bool,
    /// When the last echo came that is no such answer.
    outside: Option<Instant>,
    /// Whether the last look was only for such answers, and nothing loaded since. What the server
    /// repeats then asks for no look any more, or this would never end.
    is_confirming: bool,
    /// How many looks in a row were only for answers and got new words again. After two of them
    /// each waits twice as long as the one before: a server can say something else to every question.
    rounds: u32,
    /// Whether saved files are noticed. Without that a save can only be known by a word, which can
    /// hide behind an answer.
    sees_saves: bool,
    /// A check of an opening picture waiting for the next scan of the project.
    opening: Option<Instant>,
    /// A switch interrupted an earlier comparison. The new page can still
    /// add its first message and opening inputs to the next one.
    selecting: Option<Instant>,
}

impl Turns {
    pub(super) fn sees_saves(&self) -> bool {
        self.sees_saves
    }

    /// From now on each saved file is told as well.
    pub(super) fn see_saves(&mut self) {
        self.sees_saves = true;
    }

    /// Preserve the first deadline across successive selections. A page
    /// that never opens must not stop comparisons on the other screens.
    pub(super) fn select(&mut self, now: Instant, reading: bool) {
        self.ask();
        if reading && self.sees_saves {
            self.selecting.get_or_insert(now);
        }
    }

    pub(super) fn end_selection(&mut self) {
        self.selecting = None;
    }

    pub(super) fn waits_for_selection(&self, now: Instant) -> bool {
        self.selecting
            .is_some_and(|started| now.duration_since(started) < PATIENCE)
    }

    /// A build output can reach an opening page before the file watcher sees it.
    /// Give that pending check one ordinary scan to take the save in as well.
    pub(super) fn wait_for_files(&mut self, now: Instant) {
        if self.sees_saves && (self.asked().is_some() || self.echoed.is_some()) {
            self.opening = Some(now);
        }
    }

    /// An opening can overtake a check between its selection and its read.
    pub(super) fn waits_for_files(&self) -> bool {
        self.opening.is_some()
    }

    /// A scan already in progress may have passed the changed file.
    pub(super) fn checked_files(&mut self, since: Instant) -> bool {
        self.opening.take_if(|opening| since > *opening).is_some()
    }

    pub(super) fn last_save(&self) -> Option<Instant> {
        self.saved
    }

    /// The shown page heard something from the server and takes it in from now on. When that can be
    /// an echo, it is known only then what was said. What the server says while dui itself asks is
    /// most likely an answer: `next dev` names each page that somebody opens. One more look is enough
    /// for all answers: see `end_echo`. That holds only where a save is seen by itself, and new words
    /// shortly after one count.
    pub(super) fn hear(
        &mut self,
        now: Instant,
        can_be_echo: bool,
        is_repeated: bool,
        dui_asks: bool,
    ) {
        self.busy_since.get_or_insert(now);
        // What follows nothing is the first word.
        let is_first = self.taking_in.is_none() || self.is_nothing;
        self.is_nothing = false;
        self.is_repeated = is_repeated && (self.is_repeated || is_first);
        self.is_answer = dui_asks && (self.is_answer || is_first);
        let follows_a_save = |saved: Instant| now.duration_since(saved) < SAVE_WAIT;
        let can_be_save = !is_repeated && self.saved.is_some_and(follows_a_save);
        let is_own = dui_asks && self.sees_saves && !can_be_save;
        self.is_own = is_own && (self.is_own || is_first);
        if is_own {
            if !is_repeated {
                self.answered = Some(now);
                self.answers += 1;
            }
            self.answer(now, !is_repeated);
        } else if can_be_echo {
            self.echo(now);
        } else {
            self.ask();
        }
        self.taking_in = Some(now);
        self.is_unclear = can_be_echo;
    }

    /// The shown page learned that it cannot connect, and takes that in. No other screen changes for
    /// that, however often the page tries.
    pub(super) fn hear_nothing(&mut self, now: Instant) {
        if self.taking_in.is_none() {
            self.is_nothing = true;
            self.is_repeated = true;
            self.is_unclear = false;
            self.is_own = false;
            self.is_answer = false;
        }
        self.taking_in = Some(now);
    }

    pub(super) fn hears_nothing(&self) -> bool {
        self.taking_in.is_some() && self.is_nothing
    }

    /// Whether the shown page takes in something that can be an echo, and can be news as well. An
    /// answer to dui is none: a save beside it is seen by itself.
    pub(super) fn hears_a_possible_echo(&self) -> bool {
        self.taking_in.is_some() && self.is_unclear && !self.is_own
    }

    /// Whether the shown page takes in nothing that the server had not said before.
    pub(super) fn hears_only_repeats(&self) -> bool {
        self.taking_in.is_some() && self.is_repeated
    }

    /// The open page came to something without a word of the server: a clock of its own, or the rest
    /// of what it took in before. False when a save can only be known by that. A change can be behind
    /// it whenever it comes, so it always asks for a look, for a page with a clock more and more
    /// rarely.
    pub(super) fn drew_by_itself(&mut self, now: Instant) -> bool {
        let is_unasked = self.taking_in.is_none() && self.sees_saves;
        if is_unasked {
            self.answer(now, true);
        }
        is_unasked
    }

    /// Whether the shown page takes in only answers to dui that one later look is enough for. A new
    /// word right after a save is none, and there is none where nobody sees saves.
    pub(super) fn waits_for_one_look(&self) -> bool {
        self.taking_in.is_some() && self.is_own
    }

    /// A file was `saved`. The server `is_heard` if it spoke since the previous scan. Otherwise
    /// what was taken for an answer to dui can have been about it. This gives when that came.
    pub(super) fn save(&mut self, saved: Saved, is_heard: bool) -> Option<Instant> {
        self.saved = Some(saved.before);
        let answered = self
            .answered
            .filter(|time| !is_heard && *time >= saved.after);
        // A file save can arrive without a server word while the check for a
        // first picture is reading its inputs. Those answers predate the save.
        if self.awaits_confirmation() {
            // Keep the first deadline across saves. An opening still needs a
            // complete scan, even if a previous comparison already started.
            self.busy_since.get_or_insert(saved.before);
            self.request_comparison();
        } else if answered.is_some() && self.opening.is_none() {
            self.ask();
        } else {
            // Even an earlier word can have caused a check before the edit. A
            // pending opening check can cover it, but only after its own scan.
            self.echo(saved.before);
        }
        answered
    }

    /// Whether the shown page takes in only what the server said while dui asked it something.
    pub(super) fn hears_only_answers(&self) -> bool {
        self.taking_in.is_some() && self.is_answer
    }

    /// The shown page took in an echo, and has all of it.
    pub(super) fn end_echo(&mut self, now: Instant) {
        let is_own = std::mem::take(&mut self.is_own);
        self.rest();
        if is_own {
            self.answer(now, false);
        } else {
            self.echo(now);
        }
    }

    /// The server said something that is most likely an answer to dui. A save can hide behind it,
    /// so all screens are looked at once more, and what is repeated during that look counts as nothing.
    /// Something new counts: a change that is no saved file of the project can come in between.
    fn answer(&mut self, now: Instant, is_new: bool) {
        if self.is_confirming && !is_new {
            return;
        }
        if std::mem::take(&mut self.is_confirming) {
            self.rounds += 1;
        } else if self.echoed.is_none() {
            self.rounds = 0;
        }
        self.wait_to_look(now);
    }

    fn wait_to_look(&mut self, now: Instant) {
        let [first, _] = self.echoed.unwrap_or([now; 2]);
        self.echoed = Some([first, now]);
    }

    /// The server said again what it had said before, or a file was saved that it said nothing new
    /// about.
    pub(super) fn echo(&mut self, now: Instant) {
        self.news += 1;
        self.rounds = 0;
        self.outside = Some(now);
        self.wait_to_look(now);
    }

    /// The shown page is at rest again, or no longer there. Whether it was taking something in.
    pub(super) fn rest(&mut self) -> bool {
        let took_in = self.taking_in.take().is_some();
        self.end_wait_if_idle();
        took_in
    }

    fn end_wait_if_idle(&mut self) {
        if self.taking_in.is_none() && self.asked().is_none() {
            self.busy_since = None;
        }
    }

    /// All screens have to be looked at again: something came from outside.
    pub(super) fn ask(&mut self) {
        self.opening = None;
        self.request_comparison();
    }

    fn request_comparison(&mut self) {
        self.news += 1;
        self.words += 1;
        // A check that was already reading the earlier save must not
        // certify a provisional picture after a newer one arrived.
        if self.awaits_confirmation() {
            self.confirm_after = self.words;
        }
    }

    /// The same because of what dui did itself.
    pub(super) fn look_again(&mut self) {
        self.opening = None;
        self.words += 1;
    }

    pub(super) fn news(&self) -> u64 {
        self.news
    }

    pub(super) fn answers(&self) -> u64 {
        self.answers
    }

    /// A check already in flight may never have asked for this page's inputs.
    pub(super) fn confirm_load(&mut self) {
        self.look_again();
        self.confirm_after = self.words;
    }

    /// The shown page may replace a script or stylesheet before the save notification.
    /// A picture that relied on it needs a comparison that includes that change.
    pub(super) fn awaits_confirmation(&self) -> bool {
        self.looked < self.confirm_after
    }

    pub(super) fn covers_loads(&self, words: u64) -> bool {
        words >= self.confirm_after
    }

    /// The words that nobody looked at all screens for.
    pub(super) fn asked(&self) -> Option<u64> {
        (self.words > self.looked).then_some(self.words)
    }

    /// The same, or all words when an echo is old enough. While `others_load`, the server answers
    /// each load, and few looks are enough for these answers.
    pub(super) fn due(&self, now: Instant, others_load: bool) -> Option<u64> {
        // Elapsed time says nothing about which files the watcher has seen.
        // A new request supersedes this one in look_again.
        if self.waits_for_files() {
            return None;
        }
        let is_due = |echoed: &[Instant; 2]| {
            let [first, _] = *echoed;
            let waited = now.duration_since(first);
            if self.are_answers(first) {
                let wait = match others_load {
                    true => FILL_WAIT,
                    false => ECHO_WAIT * confirmed_waits(self.rounds),
                };
                waited >= wait
            } else {
                waited >= ECHO_WAIT
            }
        };
        let echo = self.echoed.filter(is_due);
        self.asked().or(echo.map(|_| self.words))
    }

    /// Whether all echoes since the `first` one are answers to dui.
    fn are_answers(&self, first: Instant) -> bool {
        self.outside.is_none_or(|it| it < first)
    }

    /// All screens are looked at from now on.
    pub(super) fn begin_look(&mut self) {
        let are_answers = |[first, _]: [Instant; 2]| self.are_answers(first);
        self.is_confirming = self.asked().is_none() && self.echoed.is_some_and(are_answers);
    }

    /// Whether this look is only the later one after what dui did itself.
    pub(super) fn is_confirming(&self) -> bool {
        self.is_confirming
    }

    /// Another screen loads, which can make the server speak as well.
    pub(super) fn begin_load(&mut self) {
        self.is_confirming = false;
    }

    /// All screens were looked at for so many `words`, from `started` on.
    pub(super) fn look(&mut self, words: u64, started: Instant) {
        self.looked = words;
        self.end_wait_if_idle();
        // The inputs may have been copied before the page opened. Only a
        // fresh scan or a new request can release that wait.
        let later = self.echoed.filter(|[_, last]| *last >= started);
        // What came from outside waits no longer because an answer came after it.
        let outside = self.outside.filter(|outside| *outside >= started);
        self.echoed = later.map(|[_, last]| [outside.map_or(last, |it| it.min(last)), last]);
    }

    /// Whether a screen may load that nobody waits for: what the server says now can make another
    /// one more important, or this one needless.
    pub(super) fn are_free(&self, now: Instant) -> bool {
        // A slow scan must not hold up unrelated loads or route analysis.
        let waited = self
            .opening
            .is_some_and(|since| now.duration_since(since) >= PATIENCE);
        (self.asked().is_none() || waited) && !self.takes_in(now)
    }

    pub(super) fn are_kept_waiting(&self, now: Instant) -> bool {
        self.busy_since
            .is_some_and(|since| now.duration_since(since) >= PATIENCE)
    }

    /// Whether the shown page takes something in, and not for too long.
    pub(super) fn takes_in(&self, now: Instant) -> bool {
        self.taking_in
            .is_some_and(|since| now.duration_since(since) < PATIENCE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::silent_save::LOOK;

    #[test]
    fn a_switch_never_restarts_the_wait_for_a_stuck_page() {
        let mut turns = Turns::default();
        let start = Instant::now();
        turns.select(start, true);
        assert!(!turns.waits_for_selection(start), "no watcher");
        turns.see_saves();
        turns.select(start, false);
        assert!(!turns.waits_for_selection(start), "no active read");
        turns.select(start, true);
        let next = start + PATIENCE / 2;
        turns.select(next, true);
        assert!(turns.waits_for_selection(next));
        assert!(!turns.waits_for_selection(start + PATIENCE));
        turns.wait_for_files(next);
        assert_eq!(turns.due(start + PATIENCE, false), None, "no scan yet");
        assert!(turns.checked_files(start + PATIENCE));
        assert_eq!(turns.due(start + PATIENCE, false), Some(4));
    }

    #[test]
    fn others_load_after_the_shown_page_and_a_look_at_all_screens() {
        let start = Instant::now();
        let mut turns = Turns::default();
        assert!(turns.are_free(start));
        turns.hear(start, false, false, false);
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
            turns.hear(start, is_repeated, is_repeated, false);
            turns.hears_only_repeats()
        };
        assert!(hear(true));
        assert!(hear(true));
        assert!(!hear(false));
        assert!(!hear(true), "the page takes the new word in still");
        turns.rest();
        assert!(!turns.hears_only_repeats());
        turns.hear(start, true, true, false);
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
    fn a_shown_page_that_hangs_holds_nobody_back_for_long() {
        let start = Instant::now();
        let mut turns = Turns::default();
        turns.hear(start, false, false, false);
        turns.look(1, start);
        assert!(!turns.are_free(start + PATIENCE / 2));
        assert!(turns.are_free(start + PATIENCE));
    }

    #[test]
    fn an_echo_asks_for_a_look_later_and_holds_nobody_back() {
        let start = Instant::now();
        let mut turns = Turns::default();
        turns.hear(start, true, false, false);
        turns.rest();
        assert!(turns.are_free(start));
        assert_eq!(turns.due(start + ECHO_WAIT / 2, false), None);
        assert_eq!(turns.due(start + ECHO_WAIT, false), Some(0));
        // The look itself makes the server speak again.
        let look = start + ECHO_WAIT;
        turns.look(0, look);
        assert_eq!(turns.due(look + ECHO_WAIT, false), None, "it is over");
        turns.echo(start);
        turns.echo(look);
        turns.look(0, look);
        assert_eq!(turns.due(look + ECHO_WAIT / 2, false), None);
        assert_eq!(turns.due(look + ECHO_WAIT, false), Some(0));
        turns.ask();
        assert_eq!(turns.due(look, false), Some(1), "news does not wait");
    }

    #[test]
    fn what_the_server_repeats_to_dui_asks_for_one_look() {
        let start = Instant::now();
        let mut turns = Turns::default();
        turns.see_saves();
        turns.hear(start, true, true, true);
        assert!(!turns.are_free(start), "the shown page takes it in");
        turns.end_echo(start);
        assert_eq!(turns.news(), 0, "no screen that failed gets a turn");
        let look = start + ECHO_WAIT;
        assert!(
            turns.due(look, false).is_some(),
            "a save can hide behind it"
        );
        turns.begin_look();
        turns.hear(look, true, true, true);
        turns.end_echo(look);
        turns.look(0, look);
        assert_eq!(
            turns.due(look + ECHO_WAIT * 100, false),
            None,
            "that was enough"
        );
        // What changed loads, and a save can hide behind the answers to that.
        turns.begin_load();
        turns.hear(look, true, true, true);
        turns.end_echo(look);
        assert!(turns.due(look + ECHO_WAIT, false).is_some());
        // Something else at the same time can be a save.
        for is_repeated in [true, false] {
            let mut turns = Turns::default();
            turns.see_saves();
            turns.hear(start, true, true, true);
            turns.hear(start, is_repeated, is_repeated, false);
            turns.end_echo(start);
            assert!(turns.due(start + ECHO_WAIT, false).is_some());
            assert!(turns.news() > 0);
            turns.begin_look();
            assert!(!turns.is_confirming);
        }
    }

    #[test]
    fn a_new_word_while_dui_asks_waits_for_the_other_screens_and_not_for_ever() {
        let start = Instant::now();
        let hears_new = || {
            let mut turns = Turns::default();
            turns.see_saves();
            turns.hear(start, false, false, true);
            assert!(turns.waits_for_one_look());
            turns.end_echo(start);
            turns
        };
        let later = start + ECHO_WAIT;
        let turns = hears_new();
        assert_eq!(turns.news(), 0);
        assert!(turns.are_free(start), "the others go on");
        assert_eq!(turns.due(later, true), None);
        assert!(turns.due(later, false).is_some());
        // However long the map takes to fill.
        assert!(turns.due(start + FILL_WAIT, true).is_some());
        // A save that was seen after the word about it asks for a look at once.
        let saved = |after| Saved {
            after,
            before: start + Duration::from_secs(1),
        };
        let mut turns = hears_new();
        assert_eq!(turns.save(saved(start), false), Some(start));
        assert!(turns.asked().is_some());
        // Without such a word the save does not wait for the other screens either.
        let mut turns = hears_new();
        let after = start + Duration::from_millis(1);
        assert_eq!(turns.save(saved(after), false), None);
        assert_eq!(turns.asked(), None);
        assert!(turns.due(later, true).is_some());
        // The word can still come.
        turns.hear(start + SAVE_WAIT, false, false, true);
        assert!(turns.asked().is_some());
        // Much later another one is an answer again.
        let mut turns = hears_new();
        turns.save(saved(after), false);
        turns.hear(start + SAVE_WAIT * 2, false, false, true);
        assert_eq!(turns.asked(), None);
    }

    #[test]
    fn a_save_during_a_look_does_not_wait_like_the_answers_after_it() {
        let start = Instant::now();
        let after = |seconds| start + Duration::from_secs(seconds);
        let mut turns = Turns::default();
        turns.see_saves();
        turns.ask();
        let words = turns.asked().expect("a look");
        turns.begin_look();
        let saved = Saved {
            after: after(1),
            before: after(1),
        };
        assert_eq!(turns.save(saved, false), None);
        turns.hear(after(2), true, true, true);
        turns.end_echo(after(2));
        turns.look(words, start);
        assert!(turns.due(after(1) + ECHO_WAIT, true).is_some());
    }

    #[test]
    fn a_server_with_a_new_word_for_each_question_is_asked_more_and_more_rarely() {
        let start = Instant::now();
        let mut turns = Turns::default();
        turns.see_saves();
        turns.hear(start, false, false, true);
        turns.end_echo(start);
        let mut now = start;
        for round in 0..6_u32 {
            let wait = ECHO_WAIT * [1, 1, 1, 2, 4, 8][round as usize];
            assert_eq!(turns.due(now + wait / 2, false), None, "{round}");
            now += wait;
            assert!(turns.due(now, false).is_some(), "{round}");
            turns.begin_look();
            turns.hear(now, false, false, true);
            turns.end_echo(now);
            turns.look(0, now);
        }
        assert_eq!(ECHO_WAIT * confirmed_waits(9), Duration::from_secs(640));
        assert_eq!(confirmed_waits(u32::MAX), confirmed_waits(9), "the limit");
        // Something from outside waits no longer than ever.
        turns.echo(now);
        assert!(turns.due(now + ECHO_WAIT, false).is_some());
    }

    #[test]
    fn a_page_that_cannot_connect_asks_for_nothing() {
        let start = Instant::now();
        let mut turns = Turns::default();
        turns.hear_nothing(start);
        assert!(turns.hears_nothing());
        assert!(turns.takes_in(start));
        turns.rest();
        assert_eq!(turns.due(start + ECHO_WAIT * 100, false), None);
        assert_eq!(turns.news(), 0);
        // A word beside it counts, whichever comes first.
        for is_first in [true, false] {
            let mut turns = Turns::default();
            if is_first {
                turns.hear_nothing(start);
            }
            turns.hear(start, false, false, false);
            turns.hear_nothing(start);
            assert!(!turns.hears_nothing());
            assert!(!turns.hears_only_repeats());
            assert!(turns.asked().is_some());
        }
    }
    /// A scan already in progress passed the font before it changed, but found a
    /// different edit. Neither that edit nor an older message completes the scan
    /// needed by the opening page.
    #[test]
    fn a_report_from_an_older_scan_does_not_release_the_opening_check() {
        let start = Instant::now();
        let opened = start + LOOK / 2;
        let first = opened + LOOK / 4;
        let second = first + LOOK;
        for (heard, answered) in [(false, false), (true, false), (false, true)] {
            let mut turns = Turns::default();
            turns.see_saves();
            if answered {
                turns.hear(start, false, false, true);
                turns.end_echo(start);
            }
            turns.ask();
            turns.wait_for_files(opened);
            turns.save(
                Saved {
                    after: start - LOOK,
                    before: first,
                },
                heard,
            );
            assert!(!turns.checked_files(start));
            assert_eq!(
                turns.due(first, false),
                None,
                "the font may still be unseen"
            );
            turns.save(
                Saved {
                    after: start,
                    before: second,
                },
                false,
            );
            assert!(turns.checked_files(first + LOOK / 2));
            let words = turns.due(second, false).expect("one opening check");
            turns.begin_look();
            turns.look(words, second + Duration::from_millis(1));
            assert_eq!(turns.due(second + ECHO_WAIT * 2, false), None);
        }
    }

    #[test]
    fn one_scan_can_cover_the_request_from_opening_and_the_save() {
        let start = Instant::now();
        let mut turns = Turns::default();
        turns.see_saves();
        turns.ask();
        turns.wait_for_files(start);
        let asking = start + LOOK / 3;
        assert_eq!(turns.asked(), Some(1), "other screens still wait");
        assert_eq!(turns.due(asking, false), None);
        assert!(!turns.checked_files(start - LOOK));
        assert!(!turns.checked_files(start));
        assert_eq!(turns.due(asking, false), None);
        let before = start + LOOK;
        turns.save(
            Saved {
                after: start - LOOK,
                before,
            },
            false,
        );
        // Only the completed scan can say that it saw every file after opening.
        assert_eq!(turns.due(before, false), None);
        assert!(turns.checked_files(asking));
        assert!(!turns.checked_files(before));
        let words = turns
            .due(before, false)
            .expect("the opening and save together");
        assert_eq!(words, 1);
        turns.begin_look();
        turns.look(words, before + Duration::from_millis(1));
        assert_eq!(turns.due(before + ECHO_WAIT * 2, false), None);
        assert_eq!(turns.news(), 2);
    }

    #[test]
    fn only_the_request_left_by_the_opening_can_wait_for_files() {
        let start = Instant::now();
        let mut turns = Turns::default();
        turns.ask();
        turns.wait_for_files(start);
        assert_eq!(turns.due(start, true), Some(1), "no watcher");
        turns.see_saves();
        turns.wait_for_files(start);
        assert_eq!(turns.due(start, true), None);
        turns.wait_for_files(start + LOOK);
        assert_eq!(turns.due(start + LOOK * 2, true), None, "no scan yet");
        let later = start + LOOK + PATIENCE;
        assert!(turns.are_free(later), "other work can continue");
        assert_eq!(turns.due(later, true), None, "time alone is not a scan");
        turns.ask();
        assert_eq!(turns.due(start, true), Some(2), "a new selection");
        turns.wait_for_files(start);
        turns.confirm_load();
        assert_eq!(turns.due(start, false), Some(3), "a new load");
        turns.wait_for_files(start);
        turns.hear(start, false, false, false);
        assert_eq!(turns.due(start, false), Some(4), "a new word");
    }

    #[test]
    fn the_opening_does_not_claim_a_save_during_or_after_its_check() {
        let start = Instant::now();
        for during in [true, false] {
            let mut turns = Turns::default();
            turns.see_saves();
            turns.ask();
            turns.wait_for_files(start);
            let checked = start + LOOK;
            assert!(turns.checked_files(checked));
            let words = turns.due(checked, false).expect("the opening");
            turns.begin_look();
            if !during {
                turns.look(words, checked);
            }
            for step in 1..=2 {
                let after = checked + LOOK * (step - 1);
                let before = after + LOOK;
                turns.save(Saved { after, before }, false);
                assert!(!turns.checked_files(before));
            }
            if during {
                turns.look(words, checked);
            }
            assert!(turns.due(checked + LOOK * 2 + ECHO_WAIT, true).is_some());
            assert_eq!(turns.news(), 3);
        }
    }
}
