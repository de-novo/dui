//! Shared by the server and document workers. Each invocation keeps its
//! remaining turns locally, even if an awaited task starts another check.
use std::sync::atomic::{AtomicBool, Ordering};

// Use before a collection is never below live memory, so a sample within
// the cap needs none. A page sees its garbage go through `WeakRef`,
// `FinalizationRegistry` or the signal of a `Request`, which follows its
// source weakly. From the first of these on, collect at fixed points.
static OBSERVED: AtomicBool = AtomicBool::new(false);

#[unsafe(no_mangle)]
pub extern "C" fn dui_memory_observed() {
    OBSERVED.store(true, Ordering::Relaxed);
}

// Page renewal compares the reports of a live session, so their samples may
// not include garbage.
#[unsafe(no_mangle)]
pub extern "C" fn dui_memory_fixed(live_report: bool) -> bool {
    live_report || OBSERVED.load(Ordering::Relaxed)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_memory_turns(cap: f64) -> u32 {
    if cap == 0.0 || cap.is_nan() { 0 } else { 3 }
}

// Once under pressure keep collecting. A fixed checkpoint also collects on
// its last turn. Without a probe the turn collects.
#[unsafe(no_mangle)]
pub extern "C" fn dui_memory_probe(remaining: u32, pressure: bool, fixed: bool) -> bool {
    !pressure && (remaining > 1 || !fixed)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_memory_pressure(heap: f64, external: f64, cap: f64) -> bool {
    dui_memory_measured(heap, external) >= cap
}

// Collections between the last turn and the verdict. V8 can account for
// discarded backing stores one collection late, so one is not enough.
// Another turn could change the order of the page's own events.
#[unsafe(no_mangle)]
pub extern "C" fn dui_memory_recollections(measured: f64, cap: f64, fixed: bool) -> u32 {
    if !fixed && dui_memory_exceeded(measured, cap) {
        2
    } else {
        0
    }
}

// Only the final sample can fail the checkpoint.
#[unsafe(no_mangle)]
pub extern "C" fn dui_memory_exceeded(measured: f64, cap: f64) -> bool {
    measured > cap
}

// Keep the first checkpoint at the high-water mark, including the initial
// zero-byte sentinel when no sample exceeds it.
#[unsafe(no_mangle)]
pub extern "C" fn dui_memory_new_peak(measured: f64, previous: f64) -> bool {
    measured > previous
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_memory_measured(heap: f64, external: f64) -> f64 {
    heap + external
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn external_bytes_can_set_the_peak_but_an_equal_sample_never_replaces_it() {
        let measured = dui_memory_measured(10., 20.);
        assert!(dui_memory_new_peak(measured, 29.));
        assert!(!dui_memory_new_peak(measured, 30.));
        assert!(!dui_memory_new_peak(measured, 31.));
        assert!(!dui_memory_new_peak(0., 0.));
    }

    fn collections(cap: f64, fixed: bool, samples: &[(f64, f64)]) -> Vec<bool> {
        let mut readings = samples.iter();
        let mut pressure = false;
        let mut turns = Vec::new();
        for remaining in (1..=dui_memory_turns(cap)).rev() {
            pressure = if dui_memory_probe(remaining, pressure, fixed) {
                let &(heap, external) = readings.next().expect("expected a pressure check");
                dui_memory_pressure(heap, external, cap)
            } else {
                true
            };
            turns.push(pressure);
        }
        assert_eq!(readings.next(), None);
        turns
    }

    #[test]
    fn no_cap_skips_every_turn_and_sample() {
        for fixed in [false, true] {
            assert!(collections(0., fixed, &[]).is_empty());
            assert!(collections(f64::NAN, fixed, &[]).is_empty());
        }
    }

    #[test]
    fn only_a_fixed_checkpoint_collects_under_budget_and_only_on_its_last_turn() {
        assert_eq!(
            collections(10., true, &[(1., 2.), (3., 4.)]),
            [false, false, true]
        );
        assert_eq!(
            collections(10., false, &[(1., 2.), (3., 4.), (5., 4.)]),
            [false; 3]
        );
    }

    #[test]
    fn intermediate_pressure_does_not_fail_a_recovered_checkpoint() {
        for fixed in [false, true] {
            assert_eq!(collections(10., fixed, &[(9., 3.)]), [true; 3]);
        }
        assert!(!dui_memory_exceeded(9., 10.));
    }

    #[test]
    fn external_allocation_during_a_turn_keeps_every_later_collection() {
        for fixed in [false, true] {
            assert_eq!(
                collections(10., fixed, &[(2., 0.), (2., 10.)]),
                [false, true, true]
            );
        }
        assert_eq!(
            collections(10., false, &[(2., 0.), (2., 0.), (2., 10.)]),
            [false, false, true]
        );
        assert!(dui_memory_exceeded(12., 10.));
    }

    #[test]
    fn equality_triggers_collection_but_permits_the_final_sample() {
        for fixed in [false, true] {
            assert_eq!(collections(10., fixed, &[(6., 4.)]), [true; 3]);
            assert_eq!(dui_memory_recollections(10., 10., fixed), 0);
        }
        assert!(!dui_memory_exceeded(10., 10.));
    }

    #[test]
    fn garbage_of_the_last_turn_is_collected_before_the_verdict_unless_fixed() {
        assert_eq!(dui_memory_recollections(11., 10., false), 2);
        assert_eq!(dui_memory_recollections(11., 10., true), 0);
    }

    #[test]
    fn the_first_observer_fixes_every_later_checkpoint() {
        assert!(!dui_memory_fixed(false));
        assert!(dui_memory_fixed(true));
        assert!(!dui_memory_fixed(false));
        dui_memory_observed();
        assert!(dui_memory_fixed(false));
    }
}
