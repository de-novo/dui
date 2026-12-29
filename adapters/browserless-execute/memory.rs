//! Shared by the server and document workers. Each invocation keeps its
//! remaining turns locally, even if an awaited task starts another check.
#[unsafe(no_mangle)]
pub extern "C" fn dui_memory_turns(cap: f64) -> u32 {
    if cap == 0.0 || cap.is_nan() { 0 } else { 3 }
}

// Once under pressure keep collecting. V8 can account for discarded
// backing stores one collection late. Always collect on the last turn.
#[unsafe(no_mangle)]
pub extern "C" fn dui_memory_probe(remaining: u32, pressure: bool) -> bool {
    !pressure && remaining > 1
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_memory_pressure(heap: f64, external: f64, cap: f64) -> bool {
    heap + external >= cap
}

// Only the final sample after collection can fail the checkpoint.
#[unsafe(no_mangle)]
pub extern "C" fn dui_memory_exceeded(measured: f64, cap: f64) -> bool {
    measured > cap
}

#[cfg(test)]
mod tests {
    use super::*;

    fn collections(cap: f64, samples: &[(f64, f64)]) -> Vec<bool> {
        let mut readings = samples.iter();
        let mut pressure = false;
        let mut turns = Vec::new();
        for remaining in (1..=dui_memory_turns(cap)).rev() {
            pressure = if dui_memory_probe(remaining, pressure) {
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
        assert!(collections(0., &[]).is_empty());
        assert!(collections(f64::NAN, &[]).is_empty());
    }

    #[test]
    fn under_budget_collects_only_on_the_last_turn() {
        assert_eq!(
            collections(10., &[(1., 2.), (3., 4.)]),
            [false, false, true]
        );
    }

    #[test]
    fn intermediate_pressure_does_not_fail_a_recovered_checkpoint() {
        assert_eq!(collections(10., &[(9., 3.)]), [true; 3]);
        assert!(!dui_memory_exceeded(9., 10.));
    }

    #[test]
    fn external_allocation_during_the_first_turn_keeps_both_collections() {
        assert_eq!(
            collections(10., &[(2., 0.), (2., 10.)]),
            [false, true, true]
        );
        assert!(dui_memory_exceeded(12., 10.));
    }

    #[test]
    fn equality_triggers_collection_but_permits_the_final_sample() {
        assert_eq!(collections(10., &[(6., 4.)]), [true; 3]);
        assert!(!dui_memory_exceeded(10., 10.));
    }
}
