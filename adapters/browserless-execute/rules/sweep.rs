//! A viewport sweep uses the extent from before scroll callbacks run.
use super::protocol::protocol;

protocol! { SKIP = 4, EXTENT = 5, LIVE = 6, VISIT = 7, RETURN = 8, INVALID = 9, }

pub const SCROLL_TIMERS: u32 = 64;
const MINIMUM_STEP: f64 = 200.;

#[unsafe(no_mangle)]
pub extern "C" fn dui_sweep_source(observed: bool, live: bool, moved: bool, root: bool) -> u32 {
    if !observed {
        SKIP
    } else if live && (moved || super::readback::retention::is_open()) && root {
        LIVE
    } else {
        EXTENT
    }
}

/// Start at zero, visit the bottom exactly once, and avoid allocating a
/// list proportional to the document height. A negative position ends
/// the sweep. The host returns to the top after the last stop.
#[unsafe(no_mangle)]
pub extern "C" fn dui_sweep_next(height: f64, extent: f64, previous: f64) -> f64 {
    let bottom = extent - height;
    if !bottom.is_finite() || !height.is_finite() || !previous.is_finite() {
        return f64::NAN;
    }
    if bottom <= 0. || previous >= bottom {
        return -1.;
    }
    if previous < 0. {
        return 0.;
    }
    let step = MINIMUM_STEP.max((height / 2.).floor());
    let next = (previous + step).min(bottom);
    if next > previous { next } else { f64::NAN }
}

/// A return to the origin has its own timer and task boundary but does
/// not add a second visit to the count. A short page has neither.
#[unsafe(no_mangle)]
pub extern "C" fn dui_sweep_action(previous: f64, next: f64) -> u32 {
    if !next.is_finite() {
        INVALID
    } else if next >= 0. {
        VISIT
    } else if previous >= 0. {
        RETURN
    } else {
        SKIP
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_step_keeps_the_original_timer_limit_and_distinct_return_action() {
        let codes: std::collections::BTreeMap<_, _> = CODES.iter().copied().collect();
        assert_eq!(codes.len(), CODES.len());
        assert_eq!(codes["RETURN"], dui_sweep_action(0., -1.));
        assert_ne!(codes["RETURN"], codes["SKIP"]);
        assert_eq!(SCROLL_TIMERS, 64);
    }

    #[test]
    fn only_a_live_moved_intersection_requests_an_extent() {
        for bits in 0..16 {
            let yes = |mask| bits & mask != 0;
            let expected = if !yes(1) {
                SKIP
            } else if bits == 15 {
                LIVE
            } else {
                EXTENT
            };
            assert_eq!(dui_sweep_source(yes(1), yes(2), yes(4), yes(8)), expected);
        }
    }

    #[test]
    fn steps_respect_small_windows_fractional_bottoms_and_equal_endpoints() {
        for (height, extent, positions) in [
            (390., 310., &[][..]),
            (600., 600., &[]),
            (390., 391., &[0., 1.]),
            (390., 840.5, &[0., 200., 400., 450.5]),
            (601., 1501., &[0., 300., 600., 900.]),
            (844., 1689., &[0., 422., 844., 845.]),
            (920., 1840., &[0., 460., 920.]),
        ] {
            let mut previous = -1.;
            for &expected in positions {
                let next = dui_sweep_next(height, extent, previous);
                assert_eq!(dui_sweep_action(previous, next), VISIT);
                previous = next;
                assert_eq!(previous, expected);
            }
            assert_eq!(dui_sweep_next(height, extent, previous), -1.);
            assert_eq!(
                dui_sweep_action(previous, -1.),
                if positions.is_empty() { SKIP } else { RETURN }
            );
        }
        assert!(dui_sweep_next(100., f64::INFINITY, 0.).is_nan());
        assert!(dui_sweep_next(100., 1e30, 1e29).is_nan());
        assert_eq!(dui_sweep_action(0., f64::NAN), INVALID);
    }
}
