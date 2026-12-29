//! Scheduler and idle rules for one virtual document queue. Signals, promises
//! and callbacks are host objects. Only priorities and timer handles cross.
use super::{instants, tasks::kinds, utf16};
use std::{cell::RefCell, collections::BTreeMap};

#[cfg(test)]
#[path = "scheduler/tests.rs"]
mod tests;

pub const PRIORITIES: [&str; 3] = ["background", "user-visible", "user-blocking"];
pub const BACKGROUND: u32 = 0;
pub const VISIBLE: u32 = 1;

#[unsafe(no_mangle)]
pub extern "C" fn dui_priority_label() -> i32 {
    utf16::read(|text| {
        PRIORITIES
            .iter()
            .position(|label| label.encode_utf16().eq(text.iter().copied()))
            .map_or(-1, |i| i as i32)
    })
}

/// A negative result retains a live TaskSignal as the priority source.
#[unsafe(no_mangle)]
pub extern "C" fn dui_priority_source(explicit: i32, live: bool) -> i32 {
    if explicit < 0 && !live {
        VISIBLE as i32
    } else {
        explicit
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_priority_rank(priority: u32, continuation: bool) -> u32 {
    // The timer queue defines the bands. A continuation can only move
    // ahead of posted work in its own band.
    let base = kinds::PRIORITIES
        .get(priority as usize)
        .map_or(kinds::DEFAULT_PRIORITY as u32, |&(_, rank)| rank);
    base + u32::from(continuation)
}

#[repr(u32)]
pub enum Change {
    Same,
    InProgress,
    SourceFirst,
    DependentsFirst,
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_priority_change(old: u32, next: u32, busy: bool, dependent: bool) -> u32 {
    let change = if busy && !dependent {
        Change::InProgress
    } else if old == next {
        Change::Same
    } else if dependent {
        Change::DependentsFirst
    } else {
        Change::SourceFirst
    };
    change as u32
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_scheduler_delay_valid(delay: f64) -> bool {
    (0.0..=9_007_199_254_740_991.0).contains(&delay) && delay.fract() == 0.
}

#[repr(u32)]
pub enum Stage {
    New,
    Delay,
    Ready,
    Started,
    Aborted,
}

/// The delay is an ordinary timer. Only its successor competes by scheduler
/// priority. An abort can cancel either pending task, never a running one.
#[unsafe(no_mangle)]
pub extern "C" fn dui_scheduler_step(stage: u32, delay: f64, abort: bool) -> u32 {
    let next = if stage == Stage::Started as u32 || stage == Stage::Aborted as u32 {
        return stage;
    } else if abort || stage > Stage::Aborted as u32 {
        Stage::Aborted
    } else if stage == Stage::New as u32 && delay > 0. {
        Stage::Delay
    } else if stage == Stage::Ready as u32 {
        Stage::Started
    } else {
        Stage::Ready
    };
    next as u32
}

thread_local! {
    // A single claim consumes both registrations. This includes cancellation
    // while a selected task is waiting for the preceding snapshot to finish.
    static IDLE: RefCell<BTreeMap<u32,u32>> = const { RefCell::new(BTreeMap::new()) };
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_idle_timeout(delay: f64) -> i32 {
    if !delay.is_finite() || delay < 0. {
        -1
    } else {
        i32::from(delay > 0.)
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_idle_register(id: u32, timeout: u32) {
    if id != 0 {
        IDLE.with_borrow_mut(|book| book.insert(id, timeout));
    }
}

/// Return the timeout handle, zero for an idle callback without a timeout,
/// or -1 for a missing, consumed or nonintegral handle. Check the JS number
/// before integer conversion so cancellation cannot alias another handle.
#[unsafe(no_mangle)]
pub extern "C" fn dui_idle_claim(id: f64) -> f64 {
    if id <= 0. || f64::from(id as u32) != id {
        return -1.;
    }
    IDLE.with_borrow_mut(|book| book.remove(&(id as u32)).map_or(-1., f64::from))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_idle_remaining(deadline: f64) -> f64 {
    let remaining = deadline - instants::dui_clock_now();
    if remaining <= 0. { 0. } else { remaining }
}
