//! Keyframe clocks for symbols, ink and sequences of host-owned images.
use std::cell::Cell;
thread_local! {
    static CURVE:Cell<[f64;9]>=const{Cell::new([0.;9])};
}
#[unsafe(no_mangle)]
pub extern "C" fn ink_round(value: f64) -> f64 {
    let scaled = value * 1e12;
    let low = scaled.floor();
    let rounded = if scaled - low >= 0.5 {
        (low + 1.).copysign(scaled)
    } else {
        low
    };
    rounded / 1e12
}

// Split at the half-grown radius. The paint uses a normalized easing
// either side of the split and the unsnapped x coordinate as its time.
#[unsafe(no_mangle)]
pub extern "C" fn ink_curve(x1: f64, y1: f64, x2: f64, y2: f64) -> *const f64 {
    let (mut low, mut high) = (0_f64, 1_f64);
    for _ in 0..50 {
        let t = (low + high) / 2.;
        let y = 3. * (1. - t).powi(2) * t * y1
            + 3. * (1. - t) * t * t * y2
            + super::clock::platform_pow(t, 3.);
        if y < 0.5 {
            low = t;
        } else {
            high = t;
        }
    }
    let axis = |a, b| {
        let mix = |x: f64, y: f64| x + (y - x) * low;
        let start = mix(0., a);
        let inner = mix(a, b);
        let end = mix(b, 1.);
        let left = mix(start, inner);
        let right = mix(inner, end);
        let point = mix(left, right);
        [
            point,
            ink_round(start / point),
            ink_round(left / point),
            ink_round((right - point) / (1. - point)),
            ink_round((end - point) / (1. - point)),
        ]
    };
    let x = axis(x1, x2);
    let y = axis(y1, y2);
    CURVE.with(|out| {
        out.set([x[0], x[1], y[1], x[2], y[2], x[3], y[3], x[4], y[4]]);
        out.as_ptr().cast()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn ink_radius(
    radius: f64,
    beyond: f64,
    start: f64,
    at: f64,
    free: bool,
    automatic: bool,
) -> f64 {
    if free {
        let initial = start * radius;
        let full = radius + beyond;
        return (initial + (full - initial) * at) / full;
    }
    let reach = start + (1. - start) * at;
    if automatic {
        100. * std::f64::consts::FRAC_1_SQRT_2 * reach
    } else {
        radius * reach + at * beyond
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn symbol_offset(
    order: u32,
    at: f64,
    end: f64,
    last: f64,
    final_point: bool,
    index: f64,
    count: f64,
    step: f64,
) -> f64 {
    let earlier = (count - 1. - index) * step;
    let frame = match order {
        1 if !final_point => at + index * step,
        2 if !final_point => at + earlier,
        3 if final_point => at - earlier,
        4 => at * (1. - ((count - 1.) * step) / last) + index * step,
        _ => at,
    };
    let offset = frame / end;
    if offset > 1. { 1. } else { offset }
}
#[unsafe(no_mangle)]
pub extern "C" fn symbol_time(frame: f64, speed: f64) -> f64 {
    frame * (1000. / 60.) / speed
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_delayed_layer_holds_the_last_point() {
        assert_eq!(symbol_offset(1, 0., 20., 20., false, 2., 3., 3.), 0.3);
        assert_eq!(symbol_offset(1, 20., 20., 20., true, 2., 3., 3.), 1.);
        assert_eq!(symbol_time(3., 2.), 25.);
    }
    #[test]
    fn ink_split_and_negative_half() {
        ink_curve(0.25, 0.25, 0.75, 0.75);
        let curve = CURVE.get();
        assert!((curve[0] - 0.5).abs() < 1e-12);
        assert_eq!(curve[1], curve[2]);
        assert_eq!(ink_round(-0.5e-12).to_bits(), (-0_f64).to_bits());
        assert_eq!(ink_radius(40., 10., 0.5, 0., true, false), 0.4);
    }
}

/// The title moves to the label's leading edge. For the label use its
/// destination as origin. Keep the height adjustment until the last frame.
#[unsafe(no_mangle)]
pub extern "C" fn bar_flight(
    rtl: bool,
    label: bool,
    arrives: f64,
    below: f64,
    above: f64,
    x: f64,
    width: f64,
    to: f64,
    target: f64,
    top: f64,
    high: f64,
    end: f64,
    low: f64,
) -> *const f64 {
    let start = |bar: f64, left: f64, size: f64| if rtl { bar - left - size } else { left };
    let across = (if rtl { -1. } else { 1. }) * (start(above, to, target) - start(below, x, width));
    let shrinks = (high - low) / 2.;
    let down = end - top - shrinks;
    let mut points = [
        0.,
        0.,
        0.,
        arrives,
        across,
        down + arrives * shrinks,
        1.,
        across,
        down + shrinks,
    ];
    if label {
        let (dx, dy) = (points[7], points[8]);
        for point in points.as_chunks_mut::<3>().0 {
            point[1] -= dx;
            point[2] -= dy;
        }
    }
    CURVE.with(|out| {
        out.set(points);
        out.as_ptr().cast()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn bar_middle(rtl: bool, bar: f64, x: f64, width: f64) -> f64 {
    let start = if rtl { bar - x - width } else { x };
    (if rtl { -1. } else { 1. }) * (bar - width / 2. - start)
}

#[cfg(test)]
#[test]
fn mirrored_flight_has_label_origin() {
    bar_flight(
        true, true, 0.7, 320., 320., 40., 80., 30., 50., 15., 20., 35., 10.,
    );
    assert_eq!(CURVE.get(), [0., 40., -20., 0.7, 0., -1.5, 1., 0., 0.]);
    assert_eq!(bar_middle(true, 320., 40., 80.), -80.);
}
