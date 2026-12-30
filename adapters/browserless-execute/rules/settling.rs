//! Work between two observable page actions. The worker runs each
//! instruction against the current JS realm and reports progress only
//! after the operation has completed.
use super::protocol::protocol;
use std::cell::Cell;

protocol! {
    BOUNDARY = 1, DRAIN = 2, SWEEP = 3,
    READY = 4, ACTION = 5, STOP = 6, THREW = 7,
    DRIVE = 8, WAIT = 9, FINALIZE = 10, REPORT = 11,
    IMAGES = 12,
}

/// The pictures that still wait load last. The rounds after them deliver their events.
pub const FIRST: &[u32] = &[BOUNDARY, DRAIN, BOUNDARY, SWEEP, IMAGES];
pub const TIMERS: u32 = 512;
pub const ACTIONS: u32 = 128;

pub fn rounds(probe: bool) -> Vec<u32> {
    [BOUNDARY, DRAIN, BOUNDARY].repeat(if probe { 3 } else { 2 })
}

/// A successful drive must finish all three rounds before the next call,
/// including action 128. Even a probe without a driver may have a finalizer.
/// A thrown drive is reported separately before the finalizer is read.
#[unsafe(no_mangle)]
pub extern "C" fn dui_probe_next(completed: u32, event: u32) -> u32 {
    match event {
        READY if completed < ACTIONS => DRIVE,
        ACTION if completed < ACTIONS => WAIT,
        THREW => REPORT,
        _ => FINALIZE,
    }
}

thread_local! {
    // A chain of JS promises retains and delivers the actual results.
    // Work queued by a completion may extend the wait past the next turn.
    static PENDING: Cell<u32> = const { Cell::new(0) };
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_host_started() {
    PENDING.set(PENDING.get().saturating_add(1));
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_host_completed() {
    PENDING.set(PENDING.get().saturating_sub(1));
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_host_quiet() -> bool {
    PENDING.get() == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sweep_and_the_waiting_pictures_get_two_rounds_and_actions_three() {
        assert_eq!(FIRST, &[BOUNDARY, DRAIN, BOUNDARY, SWEEP, IMAGES]);
        assert_eq!(rounds(false), [BOUNDARY, DRAIN, BOUNDARY].repeat(2));
        assert_eq!(rounds(true), [BOUNDARY, DRAIN, BOUNDARY].repeat(3));
        assert_eq!((TIMERS, ACTIONS), (512, 128));
        assert_eq!(CODES.len(), 12);
    }

    #[test]
    fn finalization_follows_the_last_settled_action_even_at_the_limit() {
        for count in 0..ACTIONS {
            assert_eq!(dui_probe_next(count, READY), DRIVE);
            assert_eq!(dui_probe_next(count, ACTION), WAIT);
            assert_eq!(dui_probe_next(count, STOP), FINALIZE);
            assert_eq!(dui_probe_next(count, THREW), REPORT);
        }
        assert_eq!(dui_probe_next(ACTIONS, READY), FINALIZE);
        assert_eq!(dui_probe_next(u32::MAX, READY), FINALIZE);
    }

    #[test]
    fn a_completion_can_queue_another_task_before_the_boundary() {
        assert!(dui_host_quiet());
        dui_host_started();
        dui_host_started();
        dui_host_completed();
        dui_host_started();
        dui_host_completed();
        assert!(!dui_host_quiet());
        dui_host_completed();
        assert!(dui_host_quiet());
    }
}
