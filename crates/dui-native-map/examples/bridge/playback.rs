//! Offline motion proof sampler. Preserve the toolkit comparison's arithmetic
//! separately from the production model sampler. Host keyframes stay live.
use std::f64::consts::PI;

#[cfg(target_arch = "wasm32")]
pub(super) fn sin_cos(t: f64) -> (f64, f64) {
    super::host_sin_cos(t)
}
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn sin_cos(t: f64) -> (f64, f64) {
    t.sin_cos()
}
#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "math")]
unsafe extern "C" {
    pub(super) safe fn platform_exp(x: f64) -> f64;
    safe fn platform_pow(x: f64, y: f64) -> f64;
}
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn platform_exp(t: f64) -> f64 {
    t.exp()
}
#[cfg(not(target_arch = "wasm32"))]
fn platform_pow(x: f64, y: f64) -> f64 {
    x.powf(y)
}

fn along(a: f64, b: f64, t: f64) -> f64 {
    3. * a * t * (1. - t).powi(2) + 3. * b * t.powi(2) * (1. - t) + platform_pow(t, 3.)
}

// The proof host takes the lower bound after forty bisections. Scrubbing
// uses a different precision and can invert the curve.
pub fn play_cubic(x1: f64, y1: f64, x2: f64, y2: f64, share: f64) -> f64 {
    let (mut low, mut high) = (0., 1.);
    for _ in 0..40 {
        let mid = (low + high) / 2.;
        if along(x1, x2, mid) < share {
            low = mid;
        } else {
            high = mid;
        }
    }
    along(y1, y2, low)
}
pub fn play_path(
    [x0, y0]: [f64; 2],
    [x1, y1]: [f64; 2],
    [x2, y2]: [f64; 2],
    [x, y]: [f64; 2],
    share: f64,
) -> f64 {
    let u = |a: f64| (a - x0) / (x - x0);
    let v = |a: f64| (a - y0) / (y - y0);
    y0 + (y - y0) * play_cubic(u(x1), v(y1), u(x2), v(y2), u(share))
}

pub fn play_mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

pub fn play_fraction(t: f64, start: f64, end: f64) -> f64 {
    (t - start) / (end - start)
}

pub fn play_interval(t: f64, start: f64, end: f64) -> f64 {
    let p = play_fraction(t, start, end);
    // Math.max(-0, 0) normalizes the sign. clamp alone retains -0.
    p.clamp(0., 1.) + 0.
}
pub fn play_split(t: f64, at: f64, first: bool) -> f64 {
    if first { at * t } else { at + (1. - at) * t }
}

pub fn play_flip(t: f64) -> f64 {
    1. - t
}
pub fn play_cosine(t: f64) -> f64 {
    (1. - sin_cos(PI * t).1) / 2.
}
pub fn play_power(t: f64, exponent: f64) -> f64 {
    platform_pow(t, exponent)
}
pub fn play_teeth(t: f64, count: f64) -> f64 {
    if t >= 1. { 1. } else { (t * count) % 1. }
}
pub fn play_cycle(t: f64, count: f64) -> f64 {
    sin_cos(2. * PI * count * t).0
}
pub fn play_elastic(t: f64, period: f64) -> f64 {
    if t <= 0. {
        0.
    } else if t >= 1. {
        1.
    } else {
        1. - platform_pow(2., -10. * t) * sin_cos(2. * PI * t / period).1
    }
}
pub fn play_spring(mass: f64, stiffness: f64, damping: f64, velocity: f64, time: f64) -> f64 {
    let seconds = time / 1000.;
    let frequency = (stiffness / mass).sqrt();
    let slowed = damping / (2. * mass);
    let turn = (frequency.powi(2) - slowed.powi(2)).max(0.).sqrt();
    let swing = if turn > 1e-6 {
        let (sin, cos) = sin_cos(turn * seconds);
        cos + (slowed - velocity) / turn * sin
    } else {
        1. + (slowed - velocity) * seconds
    };
    1. - platform_exp(-slowed * seconds) * swing
}
pub fn play_share(time: f64, duration: f64) -> f64 {
    let t = time / duration;
    if duration == 0. || t > 1. { 1. } else { t }
}
fn positive(t: f64) -> f64 {
    if t <= 0. { 0. } else { t }
}
pub fn play_progress(time: f64, delay: f64, duration: f64, paused: bool, back: bool) -> f64 {
    let passed = positive(if paused { 0. } else { time } - delay);
    if duration == 0. {
        return if back { 0. } else { 1. };
    }
    if back {
        positive(duration - passed)
    } else {
        passed
    }
}
pub fn play_repeat(time: f64, duration: f64) -> f64 {
    time % duration
}

pub fn play_tween(a: f64, b: f64, t: f64) -> f64 {
    dui_native_map::foundation::number::six_decimals(play_mix(a, b, t))
}
pub fn play_mean(a: f64, b: f64) -> f64 {
    dui_native_map::foundation::number::six_decimals((a + b) / 2.)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clamped_curves_preserve_endpoints() {
        assert_eq!(play_teeth(1., 4.), 1.);
        assert_eq!(play_interval(-0., 0., 1.).to_bits(), 0_u64);
        assert!(play_interval(0., 0., 0.).is_nan());
        assert_eq!(play_elastic(1.2, 0.3), 1.);
        assert_eq!(play_cubic(0., 0., 1., 1., 0.5), 0.49999999999863576);
    }
    #[test]
    fn a_delay_counts_back_from_the_end() {
        assert_eq!(play_progress(10., 20., 100., false, true), 100.);
    }
}
