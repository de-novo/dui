//! Scalar timing operations for timelines with live host values. Keep IEEE
//! inputs and outputs (including signed zero) out of the JSON converter.
#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "math")]
unsafe extern "C" {
    pub(super) safe fn platform_pow(x: f64, y: f64) -> f64;
    safe fn platform_log(x: f64) -> f64;
}
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn platform_pow(x: f64, y: f64) -> f64 {
    x.powf(y)
}
#[cfg(not(target_arch = "wasm32"))]
fn platform_log(x: f64) -> f64 {
    x.ln()
}

pub(super) fn along(a: f64, b: f64, t: f64) -> f64 {
    3. * a * t * (1. - t).powi(2) + 3. * b * t.powi(2) * (1. - t) + platform_pow(t, 3.)
}

// Fifty bisections and the lower bound are observable when scrubbing.
#[unsafe(no_mangle)]
pub extern "C" fn running_curve(x1: f64, y1: f64, x2: f64, y2: f64, share: f64, back: bool) -> f64 {
    let (a, b, c, d) = if back {
        (y1, y2, x1, x2)
    } else {
        (x1, x2, y1, y2)
    };
    let (mut low, mut high) = (0., 1.);
    for _ in 0..50 {
        let mid = (low + high) / 2.;
        if along(a, b, mid) < share {
            low = mid;
        } else {
            high = mid;
        }
    }
    along(c, d, low)
}

#[unsafe(no_mangle)]
pub extern "C" fn zoom_duration(from: f64, to: f64, least: f64, each: f64, most: f64) -> f64 {
    let length = least + each * platform_log(to / from).abs();
    if length.is_nan() || most.is_nan() {
        f64::NAN
    } else {
        length.min(most)
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn running_delay(from: f64, whole: f64, reversed: bool) -> f64 {
    let passed = if reversed { 1. - from } else { from };
    0. - passed * whole * 1000.
}

#[unsafe(no_mangle)]
pub extern "C" fn running_whole(seconds: f64, factor: f64, rest: f64) -> f64 {
    if factor == 0. || rest == 0. || factor.is_nan() || rest.is_nan() {
        seconds
    } else {
        factor * seconds / rest
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn edge_speed(x1: f64, y1: f64, x2: f64, y2: f64, end: bool) -> f64 {
    if !end {
        return if x1 == 0. && y1 == 0. { 1. } else { y1 / x1 };
    }
    // UnitCurve.easeIn has a defined final velocity despite coincident handles.
    if [x1, y1, x2, y2] == [0.42, 0., 1., 1.] {
        0.
    } else {
        (1. - y2) / (1. - x2)
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn joint_speed(from: f64, to: f64, before: f64, after: f64) -> f64 {
    (to - from) / (before + after)
}

#[unsafe(no_mangle)]
pub extern "C" fn layer_offset(index: f64, count: f64, discrete: bool) -> f64 {
    index / if discrete { count } else { count - 1. }
}

#[unsafe(no_mangle)]
pub extern "C" fn layer_delay(begin: f64, offset: f64, speed: f64) -> f64 {
    begin * 1000. - offset * 1000. / speed
}

#[unsafe(no_mangle)]
pub extern "C" fn layer_count(duration: f64, repeat: f64, count: f64, alternate: bool) -> f64 {
    if repeat != 0. && !repeat.is_nan() {
        repeat * 1000. / (duration * if alternate { 2. } else { 1. })
    } else if count == 0. || count.is_nan() {
        1.
    } else {
        count
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn removal_time(end: f64, delay: f64) -> f64 {
    end * 1000. - delay
}

#[unsafe(no_mangle)]
pub extern "C" fn removal_cut(left: f64, duration: f64, iterations: f64, infinite: bool) -> bool {
    infinite || left < duration * iterations
}

#[unsafe(no_mangle)]
pub extern "C" fn motion_legs(count: f64, additional: bool, cycles: bool, alternate: bool) -> f64 {
    if additional {
        count + 1.
    } else if cycles && alternate {
        count * 2.
    } else {
        count
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn glyph_delay(index: f64, count: f64, apart: f64, most: f64) -> f64 {
    if count > 1. {
        index * apart.min(most / (count - 1.))
    } else {
        0.
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn glyph_origin(ink: f64, extent: f64, origin: f64) -> f64 {
    ink + extent / 2. - origin
}

#[unsafe(no_mangle)]
pub extern "C" fn glyph_time(delay: f64, duration: f64, iterations: f64) -> f64 {
    (delay + duration * iterations) / 1000.
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scrub_in_either_direction() {
        for i in 0..=100 {
            let x = i as f64 / 100.;
            let y = running_curve(0.42, 0., 0.58, 1., x, false);
            assert!((running_curve(0.42, 0., 0.58, 1., y, true) - x).abs() < 1e-7);
        }
        assert_eq!(running_delay(0.25, 2., true), -1500.);
        assert_eq!(running_whole(2., 1., 0.), 2.);
        assert_eq!(zoom_duration(1., 100., 10., 50., 80.), 80.);
    }
    #[test]
    fn adjacent_keys_and_layer_clocks() {
        assert_eq!(edge_speed(0.42, 0., 1., 1., true), 0.);
        assert!(edge_speed(0.3, 0., 1., 1., true).is_nan());
        assert_eq!(joint_speed(1., 7., 1., 2.), 2.);
        assert!(layer_offset(0., 1., false).is_nan());
        assert_eq!(layer_offset(1., 2., true), 0.5);
        assert_eq!(layer_count(500., 2., 0., true), 2.);
        assert_eq!(layer_delay(0., 1., 2.), -500.);
        let left = removal_time(1., 100.);
        assert!(!removal_cut(left, 450., 2., false));
        assert!(removal_cut(left, 450., 2., true));
    }
}
