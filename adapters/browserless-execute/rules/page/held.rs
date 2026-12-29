//! How long a changed page is kept back for the rest of its change. A page that cannot take an
//! update in alone tells its server so, and the server sends a wider one. Between the two the page
//! can stand broken, and no picture of that is worth showing. The host sends the messages, waits
//! and measures.
use super::super::instants::dui_clock_now;
use std::cell::RefCell;

/// How long the server may take to answer. One on the same computer that has something to say
/// says it in a few milliseconds.
const REPLY_MS: u32 = 150;
/// What a page says about a change it says at once. What its own clock makes it say later, such as
/// a sign of life twice a minute, is about something else.
const ABOUT_THE_CHANGE_MS: f64 = 1000.;
/// A page and its server that go on answering each other get their picture all the same.
const MOST_REPLIES: u32 = 8;
/// A page that reports each change and never gets an answer waits so often, and then no more.
const MOST_SILENCES: u32 = 2;

/// Why a picture was published when it was. A change starts with the first one.
pub const REASONS: &[&str] = &[
    "nothing-sent",
    "answered",
    "no-answer",
    "answers-without-end",
    "never-answered",
];
const ANSWERED: u32 = 1;
const NO_ANSWER: u32 = 2;
const WITHOUT_END: u32 = 3;
const NEVER_ANSWERED: u32 = 4;

#[derive(Default)]
struct Held {
    /// When the page took the last messages in, on its own clock.
    taken: f64,
    sent: bool,
    replies: u32,
    waited: f64,
    reason: u32,
    /// How many changes in a row got no answer.
    silences: u32,
}

thread_local! {
    static HELD: RefCell<Held> = RefCell::default();
}

/// The page takes in what the server sent: the `first` messages of a change, or an answer.
#[unsafe(no_mangle)]
pub extern "C" fn dui_held_takes(first: bool) {
    HELD.with_borrow_mut(|held| {
        if first {
            *held = Held {
                silences: held.silences,
                ..Held::default()
            };
        }
        held.sent = false;
        held.taken = dui_clock_now();
    });
}

/// The page sends its server a message.
#[unsafe(no_mangle)]
pub extern "C" fn dui_held_sends() {
    HELD.with_borrow_mut(|held| {
        held.sent |= dui_clock_now() - held.taken < ABOUT_THE_CHANGE_MS;
    });
}

/// How many milliseconds to wait for an answer before the settled page is published. A page that
/// looks the same has no picture to keep back.
#[unsafe(no_mangle)]
pub extern "C" fn dui_held_wait(changed: bool) -> u32 {
    HELD.with_borrow_mut(|held| {
        if !held.sent || !changed {
            0
        } else if held.replies == MOST_REPLIES {
            held.reason = WITHOUT_END;
            0
        } else if held.silences == MOST_SILENCES {
            held.reason = NEVER_ANSWERED;
            0
        } else {
            REPLY_MS
        }
    })
}

/// The wait is over after `ms`, with a message of the server or without one.
#[unsafe(no_mangle)]
pub extern "C" fn dui_held_waited(answered: bool, ms: f64) {
    HELD.with_borrow_mut(|held| {
        held.waited += ms;
        if answered {
            held.replies += 1;
            held.silences = 0;
            held.reason = ANSWERED;
        } else {
            held.silences += 1;
            held.reason = NO_ANSWER;
        }
    });
}

/// The picture is written. A message that came right behind it can be the answer that nobody
/// waited for, so the next change waits again.
#[unsafe(no_mangle)]
pub extern "C" fn dui_held_published(followed: bool) {
    HELD.with_borrow_mut(|held| {
        if followed && held.reason == NEVER_ANSWERED {
            held.silences = 0;
        }
    });
}

/// An index into [`REASONS`].
#[unsafe(no_mangle)]
pub extern "C" fn dui_held_reason() -> u32 {
    HELD.with_borrow(|held| held.reason)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_held_ms() -> f64 {
    HELD.with_borrow(|held| held.waited)
}

#[cfg(test)]
mod tests {
    use super::super::super::instants::dui_clock_advance;
    use super::*;

    fn reason() -> &'static str {
        REASONS[dui_held_reason() as usize]
    }

    /// A change about which the page sends something. How long it waits then.
    fn change() -> u32 {
        dui_held_takes(true);
        dui_held_sends();
        dui_held_wait(true)
    }

    #[test]
    fn only_a_changed_page_that_sent_something_waits() {
        dui_held_takes(true);
        assert_eq!(dui_held_wait(true), 0);
        assert_eq!((reason(), dui_held_ms()), ("nothing-sent", 0.));
        dui_held_sends();
        assert_eq!(dui_held_wait(false), 0);
        assert_eq!(dui_held_wait(true), REPLY_MS);
        // The next change starts afresh.
        dui_held_takes(true);
        assert_eq!(dui_held_wait(true), 0);
    }

    #[test]
    fn a_sign_of_life_on_the_page_s_own_clock_is_no_part_of_the_change() {
        dui_held_takes(true);
        dui_clock_advance(dui_clock_now() + ABOUT_THE_CHANGE_MS);
        dui_held_sends();
        assert_eq!(dui_held_wait(true), 0);
    }

    #[test]
    fn the_answer_ends_the_wait_unless_the_page_asks_on() {
        assert_eq!(change(), REPLY_MS);
        dui_held_waited(true, 4.);
        dui_held_takes(false);
        assert_eq!(dui_held_wait(true), 0);
        assert_eq!((reason(), dui_held_ms()), ("answered", 4.));

        assert_eq!(change(), REPLY_MS);
        for _ in 0..MOST_REPLIES {
            assert_eq!(dui_held_wait(true), REPLY_MS);
            dui_held_waited(true, 1.);
            dui_held_takes(false);
            dui_held_sends();
        }
        assert_eq!(dui_held_wait(true), 0);
        assert_eq!(
            (reason(), dui_held_ms()),
            ("answers-without-end", f64::from(MOST_REPLIES))
        );
    }

    #[test]
    fn a_page_that_never_gets_an_answer_stops_waiting_until_one_comes() {
        for _ in 0..MOST_SILENCES {
            assert_eq!(change(), REPLY_MS);
            dui_held_waited(false, 150.);
            assert_eq!(reason(), "no-answer");
            dui_held_published(true);
        }
        for _ in 0..3 {
            assert_eq!(change(), 0);
            assert_eq!((reason(), dui_held_ms()), ("never-answered", 0.));
            dui_held_published(false);
        }
        assert_eq!(change(), 0);
        dui_held_published(true);
        assert_eq!(change(), REPLY_MS);
        dui_held_waited(true, 3.);
        // One silence between answers is not the habit of a page.
        assert_eq!(change(), REPLY_MS);
        dui_held_waited(false, 150.);
        assert_eq!(change(), REPLY_MS);
        dui_held_waited(true, 3.);
        assert_eq!(change(), REPLY_MS);
    }
}
