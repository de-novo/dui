//! One transform at a time in homogeneous coordinates. The division by w comes after all of them.
use crate::playback::sin_cos;
use std::f64::consts::PI;

/// `x`, `y`, `z` and `w`.
pub(super) type Point = [f64; 4];

pub(super) fn scale([x, y, z, w]: Point, [u, v]: [f64; 2]) -> Point {
    [x * u, y * v, z, w]
}
pub(super) fn translate([x, y, z, w]: Point, by: [f64; 3]) -> Point {
    [x + by[0], y + by[1], z + by[2], w]
}
pub(super) fn rotate([x, y, z, w]: Point, degrees: f64) -> Point {
    let (sin, cos) = sin_cos(degrees * (PI / 180.));
    [x * cos - y * sin, x * sin + y * cos, z, w]
}
/// Turn around an axis of any length.
pub(super) fn rotate_about([x, y, z, w]: Point, degrees: f64, axis: [f64; 3]) -> Point {
    let (sin, cos) = sin_cos(degrees * (PI / 180.));
    let length = axis.iter().map(|part| part * part).sum::<f64>().sqrt();
    let [u, v, r] = axis.map(|part| part / length);
    let along = (u * x + v * y + r * z) * (1. - cos);
    [
        x * cos + (v * z - r * y) * sin + u * along,
        y * cos + (r * x - u * z) * sin + v * along,
        z * cos + (u * y - v * x) * sin + r * along,
        w,
    ]
}
/// See the point from this distance.
pub(super) fn depth([x, y, z, w]: Point, distance: f64) -> Point {
    [x, y, z, w - z / distance]
}
pub(super) fn flat([x, y, _, w]: Point) -> [f64; 2] {
    [x / w, y / w]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn projection_follows_translation() {
        let moved = translate([1., 2., 0., 1.], [3., 4., 5.]);
        assert_eq!(flat(depth(moved, 10.)), [8., 12.]);
    }
    #[test]
    fn axis_direction_and_neutral_scale() {
        let turned = rotate_about([1., 0., 0., 1.], 90., [0., 0., 2.]);
        assert!((turned[1] - 1.).abs() < 1e-15, "{turned:?}");
        assert_eq!(scale([2., 4., 0., 1.], [2., 1.5]), [4., 6., 0., 1.]);
    }
}
