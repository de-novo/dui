//! Deadline choices for the currently executed document. Keep the first
//! extra time as proof of truncation and the last time for a completed run.
//! A pending callback at T invalidates T and every later observation.
use super::clock;
use std::cell::RefCell;

pub const QUIET_MS: u32 = 500;
pub const MAX_STATES: usize = 8;
pub const HORIZON_MS: u32 = 10_000;
const FIRST_PICTURE_MS: u32 = 3_000;
const LIMIT: usize = MAX_STATES - 1; // Settle occupies the first choice.

#[derive(Default)]
struct Moments {
    /// Starting instant of this picture, shared by every drain and scroll pass.
    shown_from: Option<f64>,
    settled: Option<f64>,
    first: Vec<f64>,
    last: f64,
    // A focus checkpoint can finish the current picture. It cannot
    // turn sweep work or a new replay step into an offered time.
    refreshable: bool,
    beyond: bool,
}

impl Moments {
    fn distant(&self, time: f64) -> bool {
        self.settled
            .is_some_and(|t| time - t > f64::from(HORIZON_MS))
    }

    fn note(&mut self, time: f64) {
        if !self.settled.is_some_and(|t| time > t) {
            return;
        }
        if self.distant(time) {
            self.beyond = true;
            return;
        }
        self.last = self.last.max(time);
        self.refreshable = true;
        if let Err(i) = self.first.binary_search_by(|x| x.total_cmp(&time))
            && i < MAX_STATES
        {
            if self.first.len() == MAX_STATES {
                self.first.pop();
            }
            self.first.insert(i, time);
        }
    }

    fn completed(&self, unfinished: f64) -> usize {
        self.first.partition_point(|t| *t < unfinished)
    }

    fn offered(&self, i: usize, unfinished: f64) -> Option<f64> {
        let count = self.completed(unfinished);
        if i >= LIMIT.min(count) {
            return None;
        }
        // A capped complete run reserves the last slot for its final
        // observation. An incomplete one retains the chronological prefix.
        if i + 1 == LIMIT
            && clock::last(count as u32, LIMIT as u32, self.beyond, unfinished)
                .is_some_and(|end| end as usize > i)
        {
            return Some(self.last);
        }
        Some(self.first[i])
    }

    fn selection(&self, settle: bool, time: f64, captured: bool, unfinished: f64) -> Status {
        if !settle && time.is_nan() {
            return Status::None;
        }
        let Some(at) = self.settled else {
            return Status::Never;
        };
        if settle {
            return if captured {
                Status::None
            } else {
                Status::NoSettle
            };
        }
        if time < at {
            return Status::Early;
        }
        if self.distant(time) {
            return Status::Distant;
        }
        if time > at && !(0..LIMIT).any(|i| self.offered(i, unfinished) == Some(time)) {
            return Status::NotOffered;
        }
        if captured {
            Status::None
        } else {
            Status::NoTime
        }
    }

    fn incomplete(&self, time: f64) -> bool {
        self.settled.is_some() && time.is_finite() && !self.distant(time)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum Status {
    None,
    Never,
    NoSettle,
    Early,
    Distant,
    NotOffered,
    NoTime,
    Limited,
    Unfinished,
    Complete,
    Rest,
    Settled,
}

/// Numeric discriminants are internal. The adapter publishes only the
/// existing report strings, emitted from this table with the worker.
pub fn labels() -> std::collections::BTreeMap<u32, &'static str> {
    use Status::*;
    [
        (Never, "screen-never-settled"),
        (NoSettle, "settled-state-not-captured"),
        (Early, "time-before-settle"),
        (Distant, "beyond-virtual-horizon"),
        (NotOffered, "not-an-offered-due-time"),
        (NoTime, "time-state-not-captured"),
        (
            Limited,
            "time-states-beyond-the-count-or-horizon-bound-are-unknown",
        ),
        (Unfinished, "unfinished-timer-deadlines-are-unknown"),
        (Complete, "last-change"),
        (Rest, "rest"),
        (Settled, "settled"),
    ]
    .map(|(code, text)| (code as u32, text))
    .into()
}

thread_local! {
    static TIMES: RefCell<Moments> = RefCell::new(Moments::default());
}

pub(crate) fn end_picture() {
    TIMES.with_borrow_mut(|s| s.refreshable = false);
}

pub(crate) fn current_picture(now: f64) -> Option<f64> {
    TIMES.with_borrow(|s| (s.refreshable && s.last == now).then_some(now))
}

pub(crate) fn settlement() -> Option<f64> {
    TIMES.with_borrow(|s| s.settled)
}

/// Explicit combined execution still drains late callbacks. A shown picture
/// needs only work that can contribute to its selected state.
#[unsafe(no_mangle)]
pub extern "C" fn dui_time_picture(shown: bool) {
    TIMES.with_borrow_mut(|s| s.shown_from = shown.then(|| super::instants::dui_clock_now()));
}

pub(super) fn picture_deadline() -> f64 {
    TIMES.with_borrow(|s| {
        s.shown_from.map_or(f64::INFINITY, |start| match s.settled {
            Some(at) => at + f64::from(HORIZON_MS),
            None => start + f64::from(FIRST_PICTURE_MS),
        })
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_time_reset(opening: bool) {
    TIMES.with_borrow_mut(|s| {
        *s = Moments {
            // The initial server greetings belong to the picture in progress.
            shown_from: if opening {
                s.shown_from
            } else {
                s.shown_from.map(|_| super::instants::dui_clock_now())
            },
            ..Moments::default()
        };
    });
    // The bounds hold for what one message of the server sets off.
    if super::readback::retention::is_open() {
        super::rectangles::history::renew();
        super::resize::renew();
        super::measurement::glyphs::renew();
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_time_settle(mutation: f64) -> f64 {
    let time = mutation + f64::from(QUIET_MS);
    TIMES.with_borrow_mut(|s| s.settled = Some(time));
    time
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_time_request(time: f64) -> f64 {
    if time.is_finite() && time >= 0. {
        time.round()
    } else {
        f64::NAN
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_time_distant(time: f64) -> bool {
    TIMES.with_borrow(|s| s.distant(time))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_time_exceeded() {
    TIMES.with_borrow_mut(|s| s.beyond = true);
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_time_beyond() -> bool {
    TIMES.with_borrow(|s| s.beyond)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_time_observe(time: f64) {
    TIMES.with_borrow_mut(|s| s.note(time));
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_time_pending(earliest: f64, task: f64) -> f64 {
    if dui_time_distant(task) {
        dui_time_exceeded();
    }
    if earliest.is_nan() || task.is_nan() {
        f64::NAN
    } else {
        earliest.min(task)
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_time_unfinished(time: f64) -> f64 {
    if TIMES.with_borrow(|s| s.incomplete(time)) {
        time
    } else {
        f64::NAN
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_time_count(unfinished: f64) -> usize {
    TIMES.with_borrow(|s| s.completed(unfinished).min(LIMIT))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_time_capped(unfinished: f64) -> bool {
    TIMES.with_borrow(|s| s.completed(unfinished) > LIMIT)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_time_choice(index: usize, unfinished: f64) -> f64 {
    TIMES.with_borrow(|s| s.offered(index, unfinished).unwrap_or(f64::NAN))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_time_selection_error(
    settle: bool,
    time: f64,
    captured: bool,
    unfinished: f64,
) -> u32 {
    TIMES.with_borrow(|s| s.selection(settle, time, captured, unfinished) as u32)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_time_unknown(unfinished: f64) -> u32 {
    let status = if dui_time_capped(unfinished) || dui_time_beyond() {
        Status::Limited
    } else if TIMES.with_borrow(|s| s.incomplete(unfinished)) {
        Status::Unfinished
    } else {
        Status::None
    };
    status as u32
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_time_shown(requested: bool, rest: bool, unfinished: f64) -> u32 {
    TIMES.with_borrow(|s| {
        let status = if !requested || s.settled.is_none() {
            Status::None
        } else if clock::complete(s.beyond, unfinished) {
            Status::Complete
        } else if rest {
            Status::Rest
        } else {
            Status::Settled
        };
        status as u32
    })
}

#[cfg(test)]
#[path = "moments/tests.rs"]
mod tests;
