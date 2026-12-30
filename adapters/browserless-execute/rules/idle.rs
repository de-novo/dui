//! Idle callbacks of the document. Callbacks are host objects. Only timer handles cross.
use super::instants;
use std::{cell::RefCell, collections::BTreeMap};

#[cfg(test)]
#[path = "idle/tests.rs"]
mod tests;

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
