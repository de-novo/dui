//! Apply one transform at a time in homogeneous coordinates. Divide by w
//! only after all tracks have been applied. The host supplies Math.hypot
//! for the same normalized axis used in recorded comparisons.
use super::playback::{play_mix, sin_cos};
use std::cell::Cell;
use std::f64::consts::PI;
thread_local! {static POINT:Cell<[f64;4]>=const{Cell::new([0.;4])};}

#[cfg(target_arch = "wasm32")]
pub(crate) fn current_point() -> [f64; 4] {
    POINT.get()
}

fn point(v: [f64; 4]) -> *const f64 {
    POINT.with(|output| {
        output.set(v);
        output.as_ptr().cast()
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn play_length(value: f64, size: f64, percent: bool) -> f64 {
    if percent { value / 100. * size } else { value }
}
#[unsafe(no_mangle)]
pub extern "C" fn play_blend(a: f64, b: f64, from: bool, to: bool, t: f64) -> f64 {
    a * ((if from { 1. } else { 0. }) * (1. - t)) + b * ((if to { 1. } else { 0. }) * t)
}
#[unsafe(no_mangle)]
pub extern "C" fn play_scale(
    px: f64,
    py: f64,
    pz: f64,
    w: f64,
    x: f64,
    y: f64,
    u: f64,
    v: f64,
    t: f64,
) -> *const f64 {
    point([px * play_mix(x, u, t), py * play_mix(y, v, t), pz, w])
}
#[unsafe(no_mangle)]
pub extern "C" fn play_translate(
    px: f64,
    py: f64,
    pz: f64,
    w: f64,
    x: f64,
    y: f64,
    z: f64,
) -> *const f64 {
    point([px + x, py + y, pz + z, w])
}
#[unsafe(no_mangle)]
pub extern "C" fn play_rotate(px: f64, py: f64, pz: f64, w: f64, degrees: f64) -> *const f64 {
    let (sin, cos) = sin_cos(degrees * (PI / 180.));
    point([px * cos - py * sin, px * sin + py * cos, pz, w])
}
#[unsafe(no_mangle)]
pub extern "C" fn play_axis(
    px: f64,
    py: f64,
    pz: f64,
    w: f64,
    degrees: f64,
    x: f64,
    y: f64,
    z: f64,
    length: f64,
) -> *const f64 {
    let (sin, cos) = sin_cos(degrees * (PI / 180.));
    let (ax, ay, az) = (x / length, y / length, z / length);
    let along = (ax * px + ay * py + az * pz) * (1. - cos);
    point([
        px * cos + (ay * pz - az * py) * sin + ax * along,
        py * cos + (az * px - ax * pz) * sin + ay * along,
        pz * cos + (ax * py - ay * px) * sin + az * along,
        w,
    ])
}
#[unsafe(no_mangle)]
pub extern "C" fn play_depth(
    px: f64,
    py: f64,
    pz: f64,
    w: f64,
    distance: f64,
    longer: f64,
    width: f64,
    height: f64,
) -> *const f64 {
    let depth = if longer != 0. {
        longer * width.max(height)
    } else {
        distance
    };
    point([px, py, pz, w - pz / depth])
}
#[unsafe(no_mangle)]
pub extern "C" fn play_project(px: f64, py: f64, w: f64) -> *const f64 {
    point([px / w, py / w, 0., 1.])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn projection_follows_translation() {
        play_translate(1., 2., 0., 1., 3., 4., 5.);
        let [x, y, z, w] = POINT.get();
        play_depth(x, y, z, w, 0., 1., 10., 8.);
        let [x, y, _, w] = POINT.get();
        play_project(x, y, w);
        assert_eq!(POINT.get(), [8., 12., 0., 1.]);
    }
    #[test]
    fn axis_direction_and_neutral_scale() {
        play_axis(1., 0., 0., 1., 90., 0., 0., 2., 2.);
        assert_eq!(POINT.get()[1], 1.);
        play_scale(2., 4., 0., 1., 1., 1., 3., 2., 0.5);
        assert_eq!(POINT.get(), [4., 6., 0., 1.]);
    }
}
