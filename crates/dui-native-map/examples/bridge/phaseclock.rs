//! Phase and playhead clocks. The host keeps property values and the handles
//! used to query application timings, even when those values are cyclic.
use std::cell::Cell;
thread_local! {static STATE:Cell<[f64;2]>=const{Cell::new([0.;2])};}
fn pair(a: f64, b: f64) -> *const f64 {
    STATE.with(|result| {
        result.set([a, b]);
        result.as_ptr().cast()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn phase_step(
    mut place: f64,
    mut speed: f64,
    seconds: f64,
    ms: f64,
    stiffness: f64,
    damping: f64,
    mass: f64,
) -> *const f64 {
    let step = ms / 1000.;
    let mut left = seconds + step * 1e-3;
    // A positive host step can underflow in seconds. Never report a
    // partially integrated state if subtraction cannot advance the clock.
    if !step.is_finite() || step <= 0. || !left.is_finite() {
        return std::ptr::null();
    }
    while left >= step {
        speed -= ((stiffness * place + damping * speed) / mass) * step;
        place += speed * step;
        let next = left - step;
        if next == left {
            return std::ptr::null();
        }
        left = next;
    }
    pair(place, speed)
}

#[unsafe(no_mangle)]
pub extern "C" fn phase_length(
    delay: f64,
    duration: f64,
    count: f64,
    spring: bool,
    mass: f64,
    stiffness: f64,
) -> f64 {
    delay
        + if spring {
            2000. * std::f64::consts::PI * (mass / stiffness).sqrt()
        } else {
            duration * count
        }
}

#[unsafe(no_mangle)]
pub extern "C" fn page_motion(
    from: f64,
    to: f64,
    visible: f64,
    jump: f64,
    size: f64,
    fraction: f64,
) -> *const f64 {
    let first = from.floor();
    let last = first + visible - 1.;
    let forward = to > first;
    let away = (if forward { to > last } else { to < first }) && (to - first).abs() >= jump;
    let start = if !away {
        from
    } else if forward {
        (to - visible).max(first)
    } else {
        (to + visible).min(first)
    };
    pair(start * size, (to + fraction) * size)
}

#[unsafe(no_mangle)]
pub extern "C" fn stopped(at: f64, delay: f64, duration: f64) -> f64 {
    let share = (at - delay) / duration;
    if share <= 0. { 0. } else { share }
}
#[unsafe(no_mangle)]
pub extern "C" fn seek_time(share: f64, duration: f64) -> f64 {
    -share * duration
}
#[unsafe(no_mangle)]
pub extern "C" fn seek_value(from: f64, to: f64, share: f64) -> f64 {
    from + (to - from) * share
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pages_jump_only_outside_the_visible_window() {
        page_motion(0.5, 3., 4., 3., 20., 0.25);
        assert_eq!(STATE.get(), [10., 65.]);
        page_motion(5., 1., 2., 3., 20., -0.25);
        assert_eq!(STATE.get(), [60., 15.]);
    }
    #[test]
    fn a_non_advancing_phase_has_no_sample() {
        for (time, ms) in [(1., f64::from_bits(1)), (1., -1.), (f64::MAX, 1.)] {
            assert!(phase_step(2., 0., time, ms, 100., 1., 1.).is_null());
        }
    }
    #[test]
    fn a_phase_hands_off_both_place_and_velocity() {
        phase_step(2., 0., 0.01, 10., 100., 1., 1.);
        assert_eq!(STATE.get(), [1.98, -2.]);
        assert_eq!(phase_length(5., 30., 2., false, 0., 0.), 65.);
    }
    #[test]
    fn seeking_keeps_signed_zero_and_a_stop_clamps_it() {
        assert_eq!(seek_time(0., 100.).to_bits(), (-0_f64).to_bits());
        assert_eq!(stopped(-1., 0., 100.).to_bits(), 0_f64.to_bits());
        assert!(stopped(0., 0., 0.).is_nan());
        assert_eq!(seek_value(3., 9., 0.5), 6.);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn group_seconds(ms: f64) -> f64 {
    ms / 1000.
}
#[unsafe(no_mangle)]
pub extern "C" fn group_path(delay: bool, repeated: bool, same_duration: bool) -> bool {
    !delay && !repeated && same_duration
}
#[unsafe(no_mangle)]
pub extern "C" fn group_offset(parent: f64, child: f64) -> f64 {
    parent + child
}

#[cfg(test)]
#[test]
fn paths_need_the_whole_clock() {
    assert!(group_path(false, false, true));
    assert!(!group_path(false, true, true));
    assert!(!group_path(true, false, true));
    assert!(!group_path(false, false, false));
    assert_eq!(group_seconds(group_offset(100., 150.)), 0.25);
}
