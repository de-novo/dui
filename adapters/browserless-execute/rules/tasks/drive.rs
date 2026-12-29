//! Drain a bounded pass as a sequence of effects for the JS realm. No
//! borrow or native stack frame survives a callback or microtask checkpoint.
//! The host answers only whether a focus fixup moved focus.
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
    Focus,
    Detach,
    Picture,
    Run,
    Drain,
    Record,
    Offer,
    Release,
    Last,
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

    fn advance(&mut self, moved: bool) -> u32 {
        loop {
            match self.stage {
                Stage::Done => return DONE,
                Stage::Refresh => return self.emit(Stage::Choose, PRIORITIES),
                Stage::Choose => {
                    self.id = dui_task_next();
                    if self.id != 0 {
                        self.value = dui_task_due(self.id);
                        return self.emit(Stage::Focus, FOCUS);
                    }
                    if dui_task_count() != 0 {
                        return self.emit(Stage::Done, DONE);
                    }
                    // A final focus change can enqueue work. Do not mark
                    // the page settled before the host has reported it.
                    self.value = f64::INFINITY;
                    return self.emit(Stage::Last, FOCUS);
                }
                Stage::Focus => {
                    if moved {
                        dui_task_focus_fixup();
                        return self.emit(Stage::Refresh, CHECKPOINT);
                    }
                    // A focus listener may remove this callback without
                    // leaving focus on another element.
                    if !queued(self.id) {
                        self.stage = Stage::Refresh;
                        continue;
                    }
                    return self.emit(Stage::Detach, DETACH);
                }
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
                Stage::Last => {
                    let settle = dui_task_count() == 0 && moments::settlement().is_none();
                    return self.emit(Stage::Done, if settle { SETTLE } else { DONE });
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
pub extern "C" fn dui_task_resume(moved: bool) -> u32 {
    DRIVER.with_borrow_mut(|driver| driver.advance(moved))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_task_id() -> u32 {
    DRIVER.with_borrow(|d| d.id)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_task_value() -> f64 {
    DRIVER.with_borrow(|d| d.value)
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
            assert_eq!(dui_task_resume(false), step);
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
        let cancelled = queue("timer", 0., false, false);
        let next = queue("animation-frame", 1., false, false);
        assert_eq!(dui_task_begin(3, 3), CHECKPOINT);
        through(&[PRIORITIES, FOCUS]);
        assert_eq!(dui_task_id(), cancelled);
        dui_task_remove(cancelled);
        through(&[PRIORITIES, FOCUS, DETACH, CALL]);
        assert_eq!(dui_task_id(), next);
        assert!(dui_task_frame());
        assert!(!dui_task_wait());
        assert!(!dui_task_repeat());
        through(&[CHECKPOINT, OBSERVE, RELEASE, PRIORITIES, FOCUS]);
        assert!(dui_task_value().is_infinite());
        through(&[SETTLE, DONE]);
        let length = dui_task_report();
        let report = utf16::read(String::from_utf16_lossy);
        assert_eq!(report.len(), length);
        assert_eq!(
            report,
            r#"{"fired":1,"recurringFired":0,"remaining":0,"virtualNow":1}"#
        );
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
        let id = queue("timer", 0., false, false);
        assert_eq!(dui_task_begin(1, 3), CHECKPOINT);
        through(&[PRIORITIES, FOCUS]);
        assert_eq!(dui_task_resume(true), CHECKPOINT);
        through(&[PRIORITIES, DONE]);
        assert_eq!(dui_task_count(), 1);
        assert_eq!(dui_task_recurring(), 1);
        dui_task_remove(id);
        assert_eq!(dui_task_begin(1, 3), CHECKPOINT);
        through(&[PRIORITIES, FOCUS]);
        queue("message", 0., false, false);
        through(&[DONE]);
        assert_eq!(dui_task_count(), 1);
        assert!(moments::settlement().is_none());
    }

    #[test]
    fn take_precedes_the_snapshot_and_recurrence_precedes_the_callback() {
        let id = queue("timer", 501., true, true);
        assert_eq!(dui_task_begin(4, 4), CHECKPOINT);
        through(&[PRIORITIES, FOCUS, DETACH, SETTLE]);
        assert_eq!(dui_task_count(), 0);
        moments::dui_time_settle(0.);
        through(&[CALL]);
        assert_eq!(dui_task_id(), id);
        assert!(dui_task_wait());
        assert!(dui_task_repeat());
        assert!(dui_task_timed());
        assert_eq!(dui_task_count(), 1);
        assert!(dui_task_cancel(id, true, false));
        through(&[CHECKPOINT, OBSERVE, TIME]);
        assert_eq!(dui_task_value(), 501.);
        through(&[RELEASE, PRIORITIES, FOCUS, DONE]);
        assert!(!dui_task_timed());
    }

    #[test]
    fn an_aborted_snapshot_cannot_supply_a_callback_to_a_later_pass() {
        queue("timer", 12000., false, false);
        assert_eq!(dui_task_begin(3, 3), CHECKPOINT);
        through(&[PRIORITIES, FOCUS, DETACH, SETTLE]);
        moments::dui_time_settle(0.);
        through(&[REST]);
        dui_task_abort();
        assert_eq!(dui_task_count(), 0);
        assert!(!dui_task_start());
        assert_eq!(dui_task_begin(3, 3), CHECKPOINT);
        through(&[PRIORITIES, FOCUS, DONE]);
    }
}
