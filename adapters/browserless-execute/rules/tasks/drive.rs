//! Drain a bounded pass as a sequence of effects for the JS realm. No
//! borrow or native stack frame survives a callback or microtask checkpoint.
//! The host receives one document or callback handle for each effect.
use super::super::{delivery, instants, moments, protocol::protocol};
use super::bindings::*;
use std::cell::RefCell;

protocol! {
    DONE=0, CHECKPOINT=1, PRIORITIES=2, FOCUS=3, DETACH=4, SETTLE=5,
    REST=6, CALL=7, OBSERVE=8, TIME=9, RELEASE=10,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Stage {
    #[default]
    Done,
    Refresh,
    Choose,
    Detach,
    Picture,
    Run,
    Drain,
    Record,
    Offer,
    Release,
}

#[derive(Default)]
struct Driver {
    stage: Stage,
    id: u32,
    value: f64,
    timed: bool,
}

thread_local! {
    static DRIVER: RefCell<Driver> = RefCell::default();
}

impl Driver {
    fn emit(&mut self, step: Stage, effect: u32) -> u32 {
        self.stage = step;
        effect
    }

    fn advance(&mut self) -> u32 {
        loop {
            match self.stage {
                Stage::Done => return DONE,
                Stage::Refresh => return self.emit(Stage::Choose, PRIORITIES),
                Stage::Choose => match next() {
                    Next::Blocked => return self.emit(Stage::Done, DONE),
                    Next::Empty => {
                        let effect = if moments::settlement().is_none() {
                            SETTLE
                        } else {
                            DONE
                        };
                        return self.emit(Stage::Done, effect);
                    }
                    Next::Focus(document) => {
                        self.id = document;
                        // The check itself does not advance the clock or
                        // invent a timer. Observe its listeners through the
                        // same checkpoint and release as a page callback.
                        self.timed =
                            moments::settlement().is_some_and(|at| instants::dui_clock_now() >= at);
                        return self.emit(Stage::Drain, FOCUS);
                    }
                    Next::Callback(id) => {
                        self.id = id;
                        return self.emit(Stage::Detach, DETACH);
                    }
                },
                Stage::Detach => {
                    if dui_task_take(self.id) {
                        return self.emit(Stage::Picture, SETTLE);
                    }
                    self.stage = Stage::Picture;
                }
                Stage::Picture => {
                    if dui_task_capture_rest() {
                        return self.emit(Stage::Run, REST);
                    }
                    self.stage = Stage::Run;
                }
                Stage::Run => {
                    self.timed = dui_task_start();
                    return self.emit(Stage::Drain, CALL);
                }
                Stage::Drain => return self.emit(Stage::Record, CHECKPOINT),
                Stage::Record => return self.emit(Stage::Offer, OBSERVE),
                Stage::Offer => {
                    let at = dui_task_observation();
                    if !at.is_nan() {
                        moments::dui_time_observe(at);
                        self.value = at;
                        return self.emit(Stage::Release, TIME);
                    }
                    self.stage = Stage::Release;
                }
                Stage::Release => {
                    dui_task_end();
                    self.timed = false;
                    return self.emit(Stage::Refresh, RELEASE);
                }
            }
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_task_begin(recurring: u32, limit: u32) -> u32 {
    dui_task_pass(recurring, limit);
    DRIVER.set(Driver {
        stage: Stage::Refresh,
        ..Driver::default()
    });
    CHECKPOINT
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_task_resume() -> u32 {
    DRIVER.with_borrow_mut(Driver::advance)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_task_id() -> u32 {
    DRIVER.with_borrow(|d| d.id)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_task_value() -> f64 {
    DRIVER.with_borrow(|d| d.value)
}

/// Both focus and scheduled callbacks can change the picture. Only
/// scheduled callbacks run with a page timer handle.
#[unsafe(no_mangle)]
pub extern "C" fn dui_task_observing() -> bool {
    DRIVER.with_borrow(|d| matches!(d.stage, Stage::Drain | Stage::Record | Stage::Offer))
}

/// The persistent shadow monitor can also deliver records from detached
/// subtrees, or from a task that preceded this one. Only live records
/// can move the quiet deadline. Never stamp an earlier change as current.
#[unsafe(no_mangle)]
pub extern "C" fn dui_task_mutation(live: bool, current: bool) -> bool {
    if !live {
        return false;
    }
    instants::dui_clock_changed();
    current && dui_task_observing()
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_task_timed() -> bool {
    DRIVER.with_borrow(|d| d.timed)
}

/// A host operation threw before the normal release. Never attribute a later
/// timer to the abandoned invocation.
#[unsafe(no_mangle)]
pub extern "C" fn dui_task_abort() {
    DRIVER.set(Driver::default());
    abandon();
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_task_report() -> usize {
    let now = instants::dui_clock_now();
    let clock = if now.is_finite() {
        now.to_string()
    } else {
        "null".to_owned()
    };
    let report = format!(
        r#"{{"fired":{},"recurringFired":{},"remaining":{},"virtualNow":{clock}}}"#,
        dui_task_fired(),
        dui_task_recurring(),
        dui_task_count()
    );
    delivery::transfer(&report).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::super::super::utf16;
    use super::*;

    fn queue(kind: &str, delay: f64, repeat: bool, completion: bool) -> u32 {
        utf16::write(kind);
        dui_task_add(
            true,
            delay,
            f64::NAN,
            true,
            repeat,
            false,
            true,
            false,
            completion,
            false,
        )
    }

    fn through(steps: &[u32]) {
        for &step in steps {
            assert_eq!(dui_task_resume(), step);
        }
    }

    #[test]
    fn each_host_effect_and_timer_kind_has_one_wire_value() {
        use super::super::kinds::{FRAME_MS, KINDS, PRIORITIES};
        use std::collections::BTreeSet;
        assert_eq!(
            CODES
                .iter()
                .map(|(_, code)| *code)
                .collect::<BTreeSet<_>>()
                .len(),
            CODES.len()
        );
        assert_eq!(
            CODES
                .iter()
                .map(|(name, _)| *name)
                .collect::<BTreeSet<_>>()
                .len(),
            CODES.len()
        );
        assert_eq!(
            KINDS
                .iter()
                .map(|(_, name)| *name)
                .collect::<BTreeSet<_>>()
                .len(),
            KINDS.len()
        );
        assert_eq!(
            PRIORITIES,
            [("BACKGROUND", 0), ("USER_VISIBLE", 2), ("USER_BLOCKING", 4)]
        );
        assert_eq!(FRAME_MS, 16);
    }

    #[test]
    fn a_cancelled_focus_candidate_is_not_invoked() {
        let cancelled = queue("timer", 16., false, false);
        let next = queue("animation-frame", 17., false, false);
        assert!(instants::dui_focus_schedule(42));
        assert_eq!(dui_task_begin(3, 3), CHECKPOINT);
        through(&[PRIORITIES, FOCUS]);
        assert_eq!(dui_task_id(), 42);
        dui_task_remove(cancelled);
        through(&[CHECKPOINT, OBSERVE, RELEASE, PRIORITIES, DETACH, CALL]);
        assert_eq!(dui_task_id(), next);
        assert!(dui_task_frame());
        assert!(!dui_task_wait());
        assert!(!dui_task_repeat());
        through(&[CHECKPOINT, OBSERVE, RELEASE, PRIORITIES, SETTLE, DONE]);
        let length = dui_task_report();
        let report = utf16::read(String::from_utf16_lossy);
        assert_eq!(report.len(), length);
        assert_eq!(
            report,
            r#"{"fired":2,"recurringFired":1,"remaining":0,"virtualNow":17}"#
        );
    }

    #[test]
    fn focus_handlers_can_cancel_the_next_timer_at_the_checkpoint() {
        let first = queue("timer", 16., false, false);
        let second = queue("timer", 17., false, false);
        assert!(instants::dui_focus_schedule(3));
        assert_eq!(dui_task_begin(3, 3), CHECKPOINT);
        through(&[PRIORITIES, FOCUS]);
        assert_eq!(dui_task_id(), 3);
        assert!(dui_task_cancel(first, true, false));
        through(&[CHECKPOINT]);
        assert!(dui_task_cancel(second, true, false));
        through(&[OBSERVE, RELEASE, PRIORITIES, SETTLE, DONE]);
        assert_eq!(dui_task_count(), 0);
        assert_eq!(instants::dui_clock_now(), 0.);
    }

    #[test]
    fn a_due_focus_check_yields_even_when_only_a_promise_cancels_the_timer() {
        let id = queue("timer", 16., false, false);
        assert!(instants::dui_focus_schedule(1));
        assert_eq!(dui_task_begin(3, 3), CHECKPOINT);
        through(&[PRIORITIES, FOCUS, CHECKPOINT]);
        assert!(dui_task_cancel(id, true, false));
        through(&[OBSERVE, RELEASE, PRIORITIES, SETTLE, DONE]);
        assert_eq!(dui_task_fired(), 1);
        assert_eq!(dui_task_recurring(), 1);
    }

    #[test]
    fn the_last_focus_check_waits_for_its_listeners_before_settling() {
        assert!(instants::dui_focus_schedule(1));
        assert_eq!(dui_task_begin(3, 3), CHECKPOINT);
        through(&[PRIORITIES, FOCUS, CHECKPOINT]);
        assert!(instants::dui_focus_schedule(1));
        through(&[OBSERVE, RELEASE, PRIORITIES, FOCUS, CHECKPOINT]);
        let id = queue("timer", 0., false, false);
        assert!(moments::settlement().is_none());
        through(&[OBSERVE, RELEASE, PRIORITIES, DETACH, CALL]);
        assert_eq!(dui_task_id(), id);
        through(&[CHECKPOINT, OBSERVE, RELEASE, PRIORITIES, SETTLE, DONE]);
    }

    #[test]
    fn a_focus_listener_cannot_exhaust_the_host_or_skip_the_next_document() {
        assert!(instants::dui_focus_schedule(7));
        assert!(instants::dui_focus_schedule(8));
        for (expected, recurring, limit) in [(7, 1, 3), (8, 3, 1), (7, 1, 1)] {
            assert_eq!(dui_task_begin(recurring, limit), CHECKPOINT);
            through(&[PRIORITIES, FOCUS]);
            assert_eq!(dui_task_id(), expected);
            // A synchronous request becomes a separate bounded operation.
            assert!(instants::dui_focus_schedule(expected));
            through(&[CHECKPOINT, OBSERVE, RELEASE, PRIORITIES, DONE]);
            assert_eq!(dui_task_count(), 2);
            assert_eq!(dui_task_fired(), 1);
            assert_eq!(dui_task_recurring(), 1);
            assert_eq!(dui_task_pending(), 16.);
            assert!(moments::settlement().is_none());
        }
    }

    #[test]
    fn a_focus_deadline_never_displaces_an_earlier_timer() {
        let earlier = queue("timer", 1., false, false);
        assert!(instants::dui_focus_schedule(9));
        assert_eq!(dui_task_begin(1, 1), CHECKPOINT);
        through(&[PRIORITIES, DETACH, CALL]);
        assert_eq!(dui_task_id(), earlier);
        through(&[CHECKPOINT, OBSERVE, RELEASE, PRIORITIES, DONE]);
        assert_eq!(dui_task_count(), 1);
        assert_eq!(dui_task_pending(), 16.);
        assert_eq!(dui_task_begin(1, 1), CHECKPOINT);
        through(&[
            PRIORITIES, FOCUS, CHECKPOINT, OBSERVE, RELEASE, PRIORITIES, SETTLE, DONE,
        ]);
    }

    #[test]
    fn an_aborted_capture_cannot_advertise_a_detached_timeout_as_pending() {
        dui_task_journal(true);
        utf16::write("timer");
        let id = dui_task_add(
            true,
            600.,
            f64::NAN,
            true,
            false,
            false,
            true,
            false,
            false,
            true,
        );
        assert_ne!(id, 0);
        assert!(delivery::dui_delivery_snapshot() > 0);
        assert_eq!(dui_task_begin(1, 1), CHECKPOINT);
        through(&[PRIORITIES, DETACH, SETTLE]);
        dui_task_abort();
        assert_eq!(dui_task_count(), 0);
        assert!(dui_task_pending().is_infinite());
        assert_eq!(delivery::dui_delivery_snapshot(), -1);
    }

    #[test]
    fn an_abort_outside_the_detached_interval_preserves_the_observed_queue() {
        dui_task_journal(true);
        utf16::write("timer");
        let id = dui_task_add(
            true,
            4.,
            f64::NAN,
            true,
            false,
            false,
            true,
            false,
            false,
            true,
        );
        assert_eq!(dui_task_begin(1, 1), CHECKPOINT);
        through(&[PRIORITIES]);
        dui_task_abort();
        assert!(queued(id));
        assert!(delivery::dui_delivery_snapshot() > 0);
        assert!(
            utf16::read(String::from_utf16_lossy).contains(r#""pending":[{"source":"timeout""#)
        );
        assert_eq!(dui_task_begin(1, 1), CHECKPOINT);
        through(&[PRIORITIES, DETACH, CALL]);
        dui_task_abort();
        assert!(!queued(id));
        assert!(delivery::dui_delivery_snapshot() > 0);
        let report = utf16::read(String::from_utf16_lossy);
        assert!(report.contains(r#""pending":[]"#));
        assert!(report.contains(r#""timeMs":4,"cancelled":false"#));
    }

    #[test]
    fn only_the_owner_can_cancel_the_right_kind_of_handle() {
        let id = queue("delivery", 0., false, true);
        assert!(!dui_task_cancel(id, false, false));
        utf16::write("timer");
        assert!(!dui_task_cancel(id, true, false));
        utf16::write("delivery");
        assert!(dui_task_cancel(id, true, false));
        assert!(!dui_task_cancel(id, true, false));
        let id = queue("custom-source", 0., false, false);
        assert!(!dui_task_cancel(id, true, false));
        assert!(dui_task_cancel(id, true, true));
        assert_eq!(dui_task_count(), 0);
    }

    #[test]
    fn a_focus_change_consumes_budget_and_pending_work_prevents_a_final_snapshot() {
        let id = queue("timer", 16., false, false);
        assert!(instants::dui_focus_schedule(21));
        assert_eq!(dui_task_begin(1, 3), CHECKPOINT);
        through(&[
            PRIORITIES, FOCUS, CHECKPOINT, OBSERVE, RELEASE, PRIORITIES, DONE,
        ]);
        assert_eq!(dui_task_count(), 1);
        assert_eq!(dui_task_recurring(), 1);
        assert!(queued(id));
        dui_task_remove(id);
        assert!(instants::dui_focus_schedule(21));
        assert_eq!(dui_task_begin(1, 3), CHECKPOINT);
        through(&[PRIORITIES, FOCUS]);
        queue("message", 0., false, false);
        through(&[CHECKPOINT, OBSERVE, RELEASE, PRIORITIES, DONE]);
        assert_eq!(dui_task_count(), 1);
        assert!(moments::settlement().is_none());
    }

    #[test]
    fn take_precedes_the_snapshot_and_recurrence_precedes_the_callback() {
        let id = queue("timer", 501., true, true);
        assert_eq!(dui_task_begin(4, 4), CHECKPOINT);
        through(&[PRIORITIES, DETACH, SETTLE]);
        assert_eq!(dui_task_count(), 0);
        moments::dui_time_settle(0.);
        through(&[CALL]);
        assert_eq!(dui_task_id(), id);
        assert!(dui_task_wait());
        assert!(dui_task_repeat());
        assert!(dui_task_timed());
        assert!(dui_task_defer_abort());
        assert_eq!(dui_task_count(), 1);
        assert!(dui_task_cancel(id, true, false));
        through(&[CHECKPOINT, OBSERVE, TIME]);
        assert_eq!(dui_task_value(), 501.);
        through(&[RELEASE, PRIORITIES, DONE]);
        assert!(!dui_task_timed());
    }

    #[test]
    fn disconnected_records_do_not_extend_the_quiet_window() {
        instants::dui_clock_advance(10.);
        assert!(!dui_task_mutation(true, false));
        instants::dui_clock_advance(250.);
        assert!(!dui_task_mutation(false, false));
        assert!(!dui_task_mutation(false, true));
        assert_eq!(instants::dui_clock_mutation(), 10.);
        assert!(!dui_task_mutation(true, true));
        assert_eq!(instants::dui_clock_mutation(), 250.);
    }

    #[test]
    fn delivery_can_cancel_a_request_without_impersonating_a_timeout() {
        queue("delivery", 600., false, false);
        assert_eq!(dui_task_begin(4, 4), CHECKPOINT);
        through(&[PRIORITIES, DETACH, SETTLE]);
        moments::dui_time_settle(0.);
        through(&[CALL]);
        assert!(dui_task_timed());
        assert!(!dui_task_defer_abort());
        assert!(dui_task_mutation(true, true));
        assert!(!dui_task_mutation(true, false));
        assert!(!dui_task_mutation(false, true));
        through(&[CHECKPOINT, OBSERVE, TIME, RELEASE, PRIORITIES, DONE]);
    }

    #[test]
    fn a_final_focus_checkpoint_refreshes_only_the_current_completed_picture() {
        queue("timer", 600., false, false);
        assert_eq!(dui_task_begin(4, 4), CHECKPOINT);
        through(&[PRIORITIES, DETACH, SETTLE]);
        moments::dui_time_settle(0.);
        through(&[CALL]);
        assert!(dui_task_observing());
        assert!(instants::dui_focus_schedule(1));
        through(&[CHECKPOINT, OBSERVE, TIME]);
        assert_eq!(dui_task_value(), 600.);
        assert!(!dui_task_observing());
        through(&[RELEASE, PRIORITIES, FOCUS]);
        assert!(dui_task_observing());
        assert!(dui_task_timed());
        assert!(instants::dui_focus_schedule(2));
        through(&[
            CHECKPOINT, OBSERVE, RELEASE, PRIORITIES, FOCUS, CHECKPOINT, OBSERVE, TIME,
        ]);
        assert_eq!(dui_task_value(), 600.);
        assert_eq!(moments::dui_time_count(f64::INFINITY), 1);
        through(&[RELEASE, PRIORITIES, DONE]);
        assert!(!dui_task_observing());
        assert_eq!(instants::dui_clock_now(), 600.);
        dui_task_sweep(true);
        assert!(instants::dui_focus_schedule(3));
        assert_eq!(dui_task_begin(1, 1), CHECKPOINT);
        through(&[
            PRIORITIES, FOCUS, CHECKPOINT, OBSERVE, RELEASE, PRIORITIES, DONE,
        ]);
        assert_eq!(moments::dui_time_count(f64::INFINITY), 1);
        assert!(moments::current_picture(600.).is_none());
        dui_task_sweep(false);
    }

    #[test]
    fn an_aborted_snapshot_cannot_supply_a_callback_to_a_later_pass() {
        queue("timer", 12000., false, false);
        assert_eq!(dui_task_begin(3, 3), CHECKPOINT);
        through(&[PRIORITIES, DETACH, SETTLE]);
        moments::dui_time_settle(0.);
        through(&[REST]);
        dui_task_abort();
        assert_eq!(dui_task_count(), 0);
        assert!(!dui_task_start());
        assert_eq!(dui_task_begin(3, 3), CHECKPOINT);
        through(&[PRIORITIES, DONE]);
    }
}
