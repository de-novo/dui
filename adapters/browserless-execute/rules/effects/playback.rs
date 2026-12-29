//! The virtual clock determines the actual deadline. Live tasks and
//! promises are driven only after a successful transition.
use super::{
    CANCEL, COMPLETE, DISCARD, ELAPSED, FILLS, FINISH, FINISHED, IDLE, IGNORE, LIMIT, NO_END,
    RETAIN, RUNNING, UNSUPPORTED, moments,
};

/// Negative values denote an invalid duration or count. A NaN end is a
/// different case (for example, zero duration times infinite iterations).
#[unsafe(no_mangle)]
pub extern "C" fn dui_animation_end(
    duration: f64,
    iterations: f64,
    delay: f64,
    end_delay: f64,
) -> f64 {
    if !duration.is_finite() || duration < 0. || iterations.is_nan() || iterations < 0. {
        return -1.;
    }
    let end = delay + duration * iterations + end_delay;
    if end <= 0. { 0. } else { end }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_animation_retention(end: f64, fill: i32) -> u32 {
    if end != f64::INFINITY && !(0. ..=f64::from(moments::HORIZON_MS)).contains(&end) {
        return UNSUPPORTED;
    }
    match FILLS.get(fill as usize) {
        Some(&"both" | &"forwards") => RETAIN,
        Some(_) => COMPLETE,
        None => UNSUPPORTED,
    }
}

thread_local! {
    // Per worker. A followed update renews the budget and keeps unique names.
    static STARTED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    static BEFORE: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_animation_reset() {
    BEFORE.set(STARTED.get());
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_animation_started() -> u32 {
    let total = STARTED.get().saturating_add(1);
    STARTED.set(total);
    total
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_animation_allowed() -> bool {
    STARTED.get().saturating_sub(BEFORE.get()) < LIMIT
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_animation_time(phase: u32, now: f64, start: f64, end: f64) -> f64 {
    match phase {
        RUNNING => now - start,
        FINISHED => end,
        _ => f64::NAN,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_animation_step(phase: u32, operation: u32, retention: u32, end: f64) -> u32 {
    match operation {
        CANCEL if phase != IDLE => DISCARD,
        FINISH if end == f64::INFINITY => NO_END,
        FINISH if phase != FINISHED => retention,
        ELAPSED if phase == RUNNING && end.is_finite() => retention,
        _ => IGNORE,
    }
}

#[cfg(test)]
mod tests {
    use super::super::{CODES, PLAY_STATES};
    use super::*;

    #[test]
    fn finite_end_and_horizon_are_distinct_from_invalid_durations() {
        assert_eq!(dui_animation_end(20., 2., 10., -5.), 45.);
        assert_eq!(dui_animation_end(10., 4., -50., 0.), 0.);
        assert!(dui_animation_end(-1., 1., 0., 0.) < 0.);
        assert!(dui_animation_end(1., f64::NAN, 0., 0.) < 0.);
        assert_eq!(dui_animation_retention(10_000., 0), COMPLETE);
        assert_eq!(dui_animation_retention(10_001., 0), UNSUPPORTED);
        assert_eq!(dui_animation_retention(1., -1), UNSUPPORTED);
        let empty = dui_animation_end(0., f64::INFINITY, 0., 0.);
        assert_eq!(dui_animation_retention(empty, 2), UNSUPPORTED);
        assert_eq!(dui_animation_retention(f64::INFINITY, 2), RETAIN);
    }

    #[test]
    fn each_followed_update_gets_its_own_budget() {
        for update in 0..2 {
            dui_animation_reset();
            for next in 1..=LIMIT {
                assert!(dui_animation_allowed());
                assert_eq!(dui_animation_started(), update * LIMIT + next);
            }
            assert!(!dui_animation_allowed());
        }
    }

    #[test]
    fn completion_and_cancellation_cannot_fire_twice() {
        let codes: std::collections::BTreeMap<_, _> = CODES.iter().copied().collect();
        assert_eq!(codes.len(), CODES.len());
        assert_eq!(PLAY_STATES[codes["IDLE"] as usize], "idle");
        assert_eq!(dui_animation_step(RUNNING, ELAPSED, RETAIN, 10.), RETAIN);
        assert_eq!(dui_animation_step(FINISHED, FINISH, RETAIN, 10.), IGNORE);
        assert_eq!(dui_animation_step(FINISHED, CANCEL, RETAIN, 10.), DISCARD);
        assert_eq!(dui_animation_step(IDLE, CANCEL, RETAIN, 10.), IGNORE);
        assert_eq!(dui_animation_step(IDLE, ELAPSED, RETAIN, 10.), IGNORE);
        assert_eq!(
            dui_animation_step(RUNNING, FINISH, RETAIN, f64::INFINITY),
            NO_END
        );
        assert_eq!(
            dui_animation_step(RUNNING, ELAPSED, RETAIN, f64::INFINITY),
            IGNORE
        );
        assert!(dui_animation_time(IDLE, 7., 2., 10.).is_nan());
        assert_eq!(dui_animation_time(RUNNING, 7., 2., 10.), 5.);
        assert_eq!(dui_animation_time(FINISHED, 7., 2., 10.), 10.);
    }
}
