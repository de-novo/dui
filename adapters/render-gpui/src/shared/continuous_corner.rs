//! The continuous corner of Apple's platforms (SwiftUI `RoundedCornerStyle.continuous`, Core
//! Animation `CALayerCornerCurve.continuous`): three cubic curves whose bend grows from the
//! straight side on, instead of starting at once as a circle's does.
//!
//! SwiftUI gives the curves of any box with `Path(roundedRect:cornerRadius:style:)`
//! (`fixtures/native-corners/continuous.json`):
//!
//! - The corner starts [`FULL`] radii from the corner of the box, which is also Core Animation's
//!   `cornerCurveExpansionFactor(_:)`. The curve in the middle never changes.
//! - Two corners that do not both fit on a side share it in the ratio of their radii. The first
//!   and last curve then get shorter, down to one radius, and the two axes are independent.
//! - A box inset by `d` has the corners of a box that size with radii smaller by `d`.

use super::{
    corner_shape::Curve,
    radii::{EllipticalRadii, EllipticalRadius},
};

/// How far a corner with enough room reaches, in radii.
const FULL: f32 = 1.528_665;
/// The points in the middle, in radii from the corner of the box, up to the diagonal.
const JOINT: (f32, f32) = (0.074_911, 0.631_494);
const HANDLE: (f32, f32) = (0.169_06, 0.372_824);

/// How far a corner reaches along the horizontal and the vertical side, in radii.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Reach {
    pub(super) across: f32,
    pub(super) down: f32,
}

impl Reach {
    /// A corner whose extents are still its radii.
    pub(super) const PLAIN: Self = Self {
        across: 1.0,
        down: 1.0,
    };

    /// The point at `u` of 3 on the curve, in radii from the corner of the box: from the
    /// vertical side at 0 to the horizontal one at 3.
    fn point(self, u: f32) -> (f32, f32) {
        let ends = |reach: f32| {
            let room = (reach - 1.0) / (FULL - 1.0);
            [reach, 0.96 + 0.128_49 * room, 0.82 + 0.048_407 * room]
        };
        let curve = match u {
            u if u < 1.0 => {
                let [end, first, second] = ends(self.down);
                [(0.0, end), (0.0, first), (0.0, second), JOINT]
            }
            u if u < 2.0 => [JOINT, HANDLE, swap(HANDLE), swap(JOINT)],
            _ => {
                let [end, first, second] = ends(self.across);
                [swap(JOINT), (second, 0.0), (first, 0.0), (end, 0.0)]
            }
        };
        let t = (u - u.floor().min(2.0)).clamp(0.0, 1.0);
        let rest = 1.0 - t;
        let shares = [
            rest * rest * rest,
            3.0 * rest * rest * t,
            3.0 * rest * t * t,
            t * t * t,
        ];
        let mixed = |of: fn((f32, f32)) -> f32| -> f32 {
            curve
                .iter()
                .zip(shares)
                .map(|(at, share)| of(*at) * share)
                .sum()
        };
        (mixed(|at| at.0), mixed(|at| at.1))
    }

    /// The point of the curve at the angle `a` around the centre of the box the corner takes,
    /// in the parts of that box: `(1, 0)` on the vertical side and `(0, 1)` on the horizontal
    /// one. The quadrant of the angle gives the signs to the caller.
    pub(super) fn at(self, a: f32) -> (f32, f32) {
        let turned = a.sin().abs().atan2(a.cos().abs()) / std::f32::consts::FRAC_PI_2;
        let (x, y) = self.point(3.0 * turned);
        (1.0 - x / self.across, 1.0 - y / self.down)
    }

    /// The extent of the curve across where it is at `t` down, both 0 at the centre and 1 at the
    /// edge of the box the corner takes.
    pub(super) fn span(self, t: f32) -> f32 {
        let wanted = (1.0 - t.clamp(0.0, 1.0)) * self.down;
        let (mut low, mut high) = (0.0, 3.0);
        for _ in 0..20 {
            let middle = (low + high) / 2.0;
            if self.point(middle).1 > wanted {
                low = middle;
            } else {
                high = middle;
            }
        }
        1.0 - self.point((low + high) / 2.0).0 / self.across
    }

    /// The distance of a point to the curve and the direction out of it, all in radii from the
    /// corner of the box. Negative inside. Both follow the ray from the centre of the box the
    /// corner takes, as those of a circle do: glass of macOS that joins across a gap shows
    /// that, while the nearest point of the curve would join it up to 4 points higher.
    pub(super) fn distance(self, (x, y): (f32, f32)) -> (f32, [f32; 2]) {
        let from = |(x, y): (f32, f32)| (self.across - x, self.down - y);
        let ray = from((x, y));
        let length = ray.0.hypot(ray.1);
        if length < 1e-6 {
            return (-self.across.min(self.down), [0.0, 0.0]);
        }
        // The curve starts level with the centre and turns up from there.
        let (mut low, mut high) = (0.0, 3.0);
        for _ in 0..16 {
            let middle = (low + high) / 2.0;
            let on = from(self.point(middle));
            if on.1 * ray.0 < on.0 * ray.1 {
                low = middle;
            } else {
                high = middle;
            }
        }
        let on = from(self.point((low + high) / 2.0));
        (
            length - on.0.hypot(on.1),
            [-ray.0 / length, -ray.1 / length],
        )
    }
}

fn swap((x, y): (f32, f32)) -> (f32, f32) {
    (y, x)
}

fn reach(radius: EllipticalRadius) -> Option<Reach> {
    match radius.curve {
        Some(Curve::Continuous(reach)) => Some(reach),
        Some(Curve::Power(_)) | None => None,
    }
}

/// The corner with its extents as large as its radii.
pub(super) fn plain(radius: EllipticalRadius) -> EllipticalRadius {
    match reach(radius) {
        Some(reach) => EllipticalRadius {
            horizontal: radius.horizontal / reach.across,
            vertical: radius.vertical / reach.down,
            curve: Some(Curve::Continuous(Reach::PLAIN)),
            ..radius
        },
        None => radius,
    }
}

/// How far the corners reach that are continuous, from the top left one on, clockwise.
pub(super) fn reaches(radii: EllipticalRadii) -> [Option<Reach>; 4] {
    radii.all().map(reach)
}

/// Lets the continuous corners of a box of this size reach as far as they have room for.
pub(super) fn fit(radii: EllipticalRadii, width: f32, height: f32) -> EllipticalRadii {
    let plain = radii.all().map(plain);
    let fitted = |own: usize, beside: usize, below: usize| {
        let corner = plain[own];
        if reach(corner).is_none() || corner.horizontal <= 0.0 || corner.vertical <= 0.0 {
            return corner;
        }
        let share = |side: f32, own: f32, other: f32| (side / (own + other)).clamp(1.0, FULL);
        let across = share(width, corner.horizontal, plain[beside].horizontal);
        let down = share(height, corner.vertical, plain[below].vertical);
        EllipticalRadius {
            horizontal: corner.horizontal * across,
            vertical: corner.vertical * down,
            curve: Some(Curve::Continuous(Reach { across, down })),
            ..corner
        }
    };
    EllipticalRadii {
        top_left: fitted(0, 1, 3),
        top_right: fitted(1, 0, 2),
        bottom_right: fitted(2, 3, 1),
        bottom_left: fitted(3, 2, 0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::radii::scale_radii;

    /// The corners SwiftUI draws: size, radii from the top left on, and the outline of the top
    /// left and top right corner as cubic curves from the bottom of the first on.
    #[test]
    fn corners_are_the_curves_of_swiftui() {
        const HOST: &str = include_str!("../../../../fixtures/native-corners/continuous.json");
        let recorded: serde_json::Value = serde_json::from_str(HOST).expect("fixture");
        let read = |value: &serde_json::Value| -> Vec<f32> {
            let list = value.as_array().expect("numbers").iter();
            list.map(|part| part.as_f64().expect("number") as f32)
                .collect()
        };
        let cases = recorded["cases"].as_array().expect("cases");
        assert!(cases.len() >= 12);
        for case in cases {
            let (size, radii) = (read(&case["size"]), read(&case["radii"]));
            let corner = |at: usize| EllipticalRadius {
                horizontal: radii[2 * at],
                vertical: radii[2 * at + 1],
                curve: Some(Curve::Continuous(Reach::PLAIN)),
                beyond: (0.0, 0.0),
            };
            let all = EllipticalRadii {
                top_left: corner(0),
                top_right: corner(1),
                bottom_right: corner(2),
                bottom_left: corner(3),
            };
            let fitted = scale_radii(all, size[0], size[1]);
            for (name, corner, mirrored) in [
                ("topLeft", fitted.top_left, false),
                ("topRight", fitted.top_right, true),
            ] {
                let curves: Vec<Vec<f32>> = case[name]
                    .as_array()
                    .expect("curves")
                    .iter()
                    .map(read)
                    .collect();
                if curves.is_empty() {
                    assert!(corner.horizontal <= 0.0);
                    continue;
                }
                let radius = plain(corner);
                let reach = reach(corner).expect("continuous");
                for (index, curve) in curves.iter().enumerate() {
                    for step in 0..=4 {
                        let t = step as f32 / 4.0;
                        let shares = [
                            (1.0 - t).powi(3),
                            3.0 * (1.0 - t).powi(2) * t,
                            3.0 * (1.0 - t) * t * t,
                            t.powi(3),
                        ];
                        let on = |axis: usize| -> f32 {
                            (0..4).map(|at| shares[at] * curve[2 * at + axis]).sum()
                        };
                        let x = if mirrored { size[0] - on(0) } else { on(0) };
                        let u = (index as f32 + t).min(3.0);
                        let (across, down) = reach.point(u);
                        let got = (across * radius.horizontal, down * radius.vertical);
                        assert!(
                            (got.0 - x).abs() < 0.01 && (got.1 - on(1)).abs() < 0.01,
                            "{size:?} {radii:?} {name} {u}: {got:?}, not {:?}",
                            (x, on(1))
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn the_curve_is_measured_as_it_is_drawn() {
        let reach = Reach {
            across: FULL,
            down: 1.2,
        };
        for step in 1..12 {
            let (x, y) = reach.point(step as f32 / 4.0);
            let span = reach.span(1.0 - y / reach.down);
            assert!((1.0 - span - x / reach.across).abs() < 1e-3, "{step}");
            assert!(reach.distance((x, y)).0.abs() < 2e-3);
            assert!(reach.distance((x + 0.1, y + 0.1)).0 < 0.0);
            let (far, out) = reach.distance((x - 0.1, y - 0.1));
            assert!(far > 0.0 && out[0] <= 0.0 && out[1] <= 0.0);
        }
    }

    #[test]
    fn a_smaller_radius_reaches_farther_when_there_is_room() {
        let corner = EllipticalRadius {
            horizontal: 40.0,
            vertical: 40.0,
            curve: Some(Curve::Continuous(Reach::PLAIN)),
            beyond: (0.0, 0.0),
        };
        let all = EllipticalRadii {
            top_left: corner,
            top_right: corner,
            bottom_right: corner,
            bottom_left: corner,
        };
        let capsule = fit(all, 200.0, 80.0).top_left;
        assert_eq!((capsule.horizontal, capsule.vertical), (40.0 * FULL, 40.0));
        assert_eq!(fit(fit(all, 200.0, 80.0), 200.0, 80.0).top_left, capsule);
    }
}
