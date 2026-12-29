//! A worker owns a single virtual timeline shared by its document realms.
//! The host retains only opaque document handles and reads live focus.
use std::{
    cell::RefCell,
    collections::{BTreeSet, VecDeque},
};

const FRAME_MS: f64 = 16.0;

#[derive(Default)]
struct Timeline {
    now: f64,
    mutation: f64,
    reads: u64,
    // Time never decreases. First request order is also deadline order.
    checks: VecDeque<(u32, f64)>,
    pending: BTreeSet<u32>,
}

impl Timeline {
    fn instant(&mut self, epoch: f64, running: bool, application: bool) -> f64 {
        if application {
            self.reads = self.reads.saturating_add(1);
        }
        if running { epoch + self.now } else { epoch }
    }

    fn schedule(&mut self, document: u32) -> bool {
        if document == 0 || !self.pending.insert(document) {
            return false;
        }
        self.checks.push_back((document, self.now + FRAME_MS));
        true
    }

    fn due(&mut self, through: f64) -> u32 {
        let Some(&(document, deadline)) = self.checks.front() else {
            return 0;
        };
        if through.is_nan() || deadline > through {
            return 0;
        }
        self.checks.pop_front();
        self.pending.remove(&document);
        document
    }
}

thread_local! {
    static TIME: RefCell<Timeline> = RefCell::default();
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_clock_now() -> f64 {
    TIME.with_borrow(|time| time.now)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_clock_reads() -> f64 {
    TIME.with_borrow(|time| time.reads as f64)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_clock_instant(epoch: f64, running: bool, application: bool) -> f64 {
    TIME.with_borrow_mut(|time| time.instant(epoch, running, application))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_clock_advance(deadline: f64) {
    TIME.with_borrow_mut(|time| time.now = time.now.max(deadline));
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_clock_changed() {
    TIME.with_borrow_mut(|time| time.mutation = time.now);
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_clock_mutation() -> f64 {
    TIME.with_borrow(|time| time.mutation)
}

pub(super) fn pending_focus() -> usize {
    TIME.with_borrow(|time| time.checks.len())
}

/// Requests are in deadline order. Reporting needs both the earliest
/// unfinished check and evidence that another could be past the horizon.
pub(super) fn focus_deadlines() -> Option<(f64, f64)> {
    TIME.with_borrow(|time| Some((time.checks.front()?.1, time.checks.back()?.1)))
}

/// Repeated requests in one frame do not postpone the first deadline.
#[unsafe(no_mangle)]
pub extern "C" fn dui_focus_schedule(document: u32) -> bool {
    TIME.with_borrow_mut(|time| time.schedule(document))
}

/// Release each entry before the host calls focusFixup. Its event handlers
/// can request a new check, including for the same document.
pub(super) fn take_focus(through: f64) -> u32 {
    TIME.with_borrow_mut(|time| time.due(through))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_application_reads_are_counted_and_only_changes_restart_quiet_time() {
        TIME.with_borrow_mut(|time| *time = Timeline::default());
        assert_eq!(dui_clock_now(), 0.);
        dui_clock_advance(12.5);
        dui_clock_changed();
        dui_clock_advance(4.);
        assert_eq!(dui_clock_instant(1000., true, false), 1012.5);
        assert_eq!(dui_clock_reads(), 0.);
        assert_eq!(dui_clock_instant(1000., false, true), 1000.);
        dui_clock_advance(33.);
        assert_eq!(dui_clock_mutation(), 12.5);
        assert_eq!(dui_clock_instant(1000., true, true), 1033.);
        assert_eq!(dui_clock_reads(), 2.);
    }

    #[test]
    fn one_check_per_document_in_request_order_with_no_clock_advance() {
        let mut time = Timeline::default();
        assert!(!time.schedule(0));
        assert!(time.schedule(9));
        assert!(time.schedule(4));
        time.now = 13.;
        assert!(!time.schedule(9));
        assert!(time.schedule(8));
        assert_eq!(time.due(15.99), 0);
        assert_eq!(time.due(16.), 9);
        assert!(time.schedule(9));
        assert_eq!(time.due(16.), 4);
        assert_eq!(time.due(28.), 0);
        assert_eq!(time.due(29.), 8);
        assert_eq!(time.due(f64::INFINITY), 9);
        assert_eq!(time.due(f64::INFINITY), 0);
        assert_eq!(time.now, 13.);
        assert!(time.pending.is_empty());
    }
}
