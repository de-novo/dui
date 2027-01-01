//! When the server is asked again for the page of the open screen that it did not give. Each question
//! can cost it a page, a line in its log and a message to the developer's own tab, so there has to be
//! a reason for each: no clock asks on and on.

use super::{Inner, News, ended};
use crate::served_page::server_at;
use std::{
    sync::atomic::AtomicBool,
    thread,
    time::{Duration, Instant},
};

const CHECK: Duration = Duration::from_millis(50);
/// How long after a save the server may still answer as before.
const SETTLES: Duration = Duration::from_secs(10);
/// The pauses, in seconds, between the questions after a save, and those where nobody sees saves.
const AFTER_A_SAVE: [u64; 3] = [1, 2, 4];
const WITHOUT_SAVES: [u64; 5] = [1, 2, 4, 8, 16];
/// How soon the port of the server is looked at first, and how often at last.
const PORT_CHECKS: [Duration; 2] = [Duration::from_secs(1), Duration::from_secs(5)];

const NO_SAVES: &str = "dui sees no saved files in this folder, because it is in no git repository. After a repair, select \"Try again\".";

/// The questions for one page since there was a reason for them.
#[derive(Default)]
pub(super) struct Questions {
    /// The last save, word of the server or start of the server.
    reason: Option<Instant>,
    asked: usize,
}

impl Questions {
    /// Waits after a question that failed `because` of something until it makes sense to ask again.
    /// `known` were the news before that question, and nobody answered it when the server
    /// `was_closed`. `say` gets what stands on the card once no other question follows by itself.
    pub(super) fn wait(
        &mut self,
        inner: &Inner,
        because: &str,
        (known, was_closed): (News, bool),
        say: impl Fn(String),
        cancel: &AtomicBool,
    ) {
        let failed = Instant::now();
        let mut port = Port::new(failed, was_closed);
        let mut is_told = false;
        while !ended(cancel) {
            let Some((news, reason, sees_saves)) = inner.lock().map(|state| {
                let reason = state.turns.last_save().max(state.unasked_news);
                (state.news(), reason, state.turns.sees_saves())
            }) else {
                return;
            };
            self.hear(reason);
            if news != known {
                self.asked = 0;
                return;
            }
            let now = Instant::now();
            match self.next(failed, sees_saves) {
                Some(due) if now >= due => {
                    self.asked += 1;
                    return;
                }
                None if !sees_saves && !is_told => {
                    is_told = true;
                    say(format!("{because}\n{NO_SAVES}"));
                }
                Some(_) | None => {}
            }
            let listens = || {
                let server = server_at(&inner.common.origin);
                server.is_some_and(dui_loopback::Server::listens)
            };
            if port.is_open_again(now, listens) {
                self.hear(Some(now));
                return;
            }
            thread::sleep(CHECK);
        }
    }

    fn hear(&mut self, reason: Option<Instant>) {
        if reason > self.reason {
            *self = Self { reason, asked: 0 };
        }
    }

    /// When to ask again after a question that `failed`; nothing when only news is a reason.
    fn next(&self, failed: Instant, sees_saves: bool) -> Option<Instant> {
        let pauses = if sees_saves {
            &AFTER_A_SAVE[..]
        } else {
            &WITHOUT_SAVES[..]
        };
        let due = failed + Duration::from_secs(*pauses.get(self.asked)?);
        let is_late = sees_saves && self.reason.is_none_or(|reason| due > reason + SETTLES);
        (!is_late).then_some(due)
    }
}

/// Whether the server was closed. A connection without a request costs it nothing.
struct Port {
    was_closed: bool,
    due: Instant,
    pause: Duration,
}

impl Port {
    fn new(now: Instant, was_closed: bool) -> Self {
        let [pause, _] = PORT_CHECKS;
        Self {
            was_closed,
            // One that was closed can be open already.
            due: if was_closed { now } else { now + pause },
            pause,
        }
    }

    fn is_open_again(&mut self, now: Instant, listens: impl FnOnce() -> bool) -> bool {
        if now < self.due {
            return false;
        }
        let [_, longest] = PORT_CHECKS;
        self.pause = (self.pause * 2).min(longest);
        self.due = now + self.pause;
        let is_open = listens();
        let is_again = is_open && self.was_closed;
        self.was_closed = !is_open;
        is_again
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// After how many seconds a server that always refuses is asked, when the first question at 0
    /// comes `since` seconds after the last save.
    fn asked(since: Option<u64>, sees_saves: bool) -> Vec<u64> {
        let start = Instant::now() + Duration::from_secs(100);
        let mut questions = Questions::default();
        questions.hear(since.map(|since| start - Duration::from_secs(since)));
        let mut last = start;
        std::iter::from_fn(|| {
            last = questions.next(last, sees_saves)?;
            questions.asked += 1;
            Some(last.duration_since(start).as_secs())
        })
        .collect()
    }

    #[test]
    fn a_refused_page_is_asked_for_only_while_a_save_can_still_be_built() {
        assert!(asked(None, true).is_empty());
        assert_eq!(asked(Some(0), true), [1, 3, 7]);
        assert_eq!(asked(Some(8), true), [1]);
        assert!(asked(Some(3600), true).is_empty());
        assert_eq!(asked(None, false), [1, 3, 7, 15, 31]);
    }

    #[test]
    fn another_save_starts_the_questions_anew() {
        let start = Instant::now();
        let mut questions = Questions {
            reason: Some(start),
            asked: 3,
        };
        questions.hear(Some(start));
        assert_eq!(questions.next(start, true), None);
        questions.hear(Some(start + Duration::from_secs(1)));
        assert!(questions.next(start, true).is_some());
    }

    #[test]
    fn only_a_server_that_was_closed_is_open_again() {
        let start = Instant::now();
        let mut port = Port::new(start, false);
        let mut looks = Vec::new();
        for second in 0..30 {
            let now = start + Duration::from_secs(second);
            assert!(!port.is_open_again(now, || {
                looks.push(second);
                second < 20
            }));
        }
        assert_eq!(looks, [1, 3, 7, 12, 17, 22, 27]);
        assert!(port.is_open_again(start + Duration::from_secs(40), || true));
        assert!(!port.is_open_again(start + Duration::from_secs(50), || true));
        assert!(Port::new(start, true).is_open_again(start, || true));
    }
}
