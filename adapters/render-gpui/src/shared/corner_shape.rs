//! Corner curves (CSS Borders 4 §corner-shape).
//!
//! A corner shape is the superellipse `|x|ⁿ + |y|ⁿ = 1` inside the corner's radius box, with
//! `n = 2ᴷ` for `superellipse(K)`: `round` is K = 1, `squircle` 2, `bevel` 0, `scoop` -1,
//! and `square` and `notch` are the limits K = ∞ and K = -∞. The same curve shapes the
//! background, the border's outer edge, the outline, clipping and shadows. The inner edge
//! of a border and the clip of an inset box use the same curve on the inset radii.
//!
//! A negative K is concave: `superellipse(-K)` is the curve of `superellipse(K)` mirrored
//! inside the corner box, so `scoop` is the quarter circle around the outer corner. The
//! inner edge of a border on a notch keeps the notch's radius, which moves its vertex by the
//! border width. On another concave curve the inner edge is the same curve, still anchored
//! at the outer corner, with each radius grown by the width of the side the curve meets
//! along it (measured in Chrome: a 4px scoop of 30px has its inner edge on the circle of
//! 34px; `superellipse(-2)` at 80px with a 10px top and 20px left border on the curve of
//! 90px × 100px), and cut by the padding box.
//!
//! An outline grows a convex corner's radii by its distance from the box. Around a concave
//! curve its outer edge is the box's curve moved out by that distance instead: the radius
//! box stays, and the curve keeps its anchor at the box's own corner, so it meets each side
//! in a straight step (measured in Chrome: a 10px outline around a 60px scoop has its outer
//! edge on the circle of 50px; a 20px outline around a 10px scoop steps at the corner of its
//! radius box; `superellipse(-2)` of 60px × 40px under an 8px outline 6px out crosses
//! y = 117.5 at 57px and y = 123.5 at 48px from the outer edge).
//!
//! `continuous` is no superellipse; its curve is in [`super::continuous_corner`].

use super::{
    continuous_corner::{self, Reach},
    radii::EllipticalRadius,
    style_values::Values,
};
use crate::RValue;

pub(super) const PROPERTIES: [&str; 4] = [
    "cornerTopLeftShape",
    "cornerTopRightShape",
    "cornerBottomRightShape",
    "cornerBottomLeftShape",
];

/// A corner that is not round.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Curve {
    /// The superellipse with this exponent `n`.
    Power(f32),
    /// Apple's continuous corner, and how far it reaches.
    Continuous(Reach),
}

impl Curve {
    /// Numbers that differ for curves that differ.
    pub(super) fn key(self) -> [u32; 2] {
        match self {
            Self::Power(n) => [n.to_bits(), 0],
            Self::Continuous(reach) => [reach.across, reach.down].map(f32::to_bits),
        }
    }
}

/// The curve a corner shape asks for; `None` is the round one.
pub(super) fn curve(values: &Values, property: &str) -> Option<Curve> {
    match values.get(property) {
        Some(RValue::Number(k)) if *k != 1.0 && k.is_finite() => {
            Some(Curve::Power(2f32.powf(*k as f32)))
        }
        Some(RValue::Keyword(name)) if name == "square" => Some(Curve::Power(f32::INFINITY)),
        Some(RValue::Keyword(name)) if name == "notch" => Some(Curve::Power(0.0)),
        Some(RValue::Keyword(name)) if name == "continuous" => {
            Some(Curve::Continuous(Reach::PLAIN))
        }
        _ => None,
    }
}

pub(super) fn round(radius: EllipticalRadius) -> bool {
    radius.curve.is_none() || radius.horizontal <= 0.0 || radius.vertical <= 0.0
}

/// The point of the curve at the angle `a` of the unit circle around the corner's center.
/// The round curve keeps the circle's point.
fn point_at(a: f32, curve: Option<Curve>) -> (f32, f32) {
    let (x, y) = (a.cos(), a.sin());
    let n = match curve {
        None => return (x, y),
        Some(Curve::Power(n)) => n,
        Some(Curve::Continuous(reach)) => {
            let (sx, sy) = quadrant(a);
            let (across, down) = reach.at(a);
            return (sx * across, sy * down);
        }
    };
    if n > 0.0 && n < 1.0 {
        // The mirror of the convex curve with exponent 1/n, around the outer corner. The
        // corner's quadrant gives the signs; an end of the arc is exact on its axis.
        let (sx, sy) = quadrant(a);
        let power = 2.0 * n;
        let (bx, by) = (x.abs().powf(power), y.abs().powf(power));
        return (sx * (1.0 - by), sy * (1.0 - bx));
    }
    let power = 2.0 / n;
    let bend = |c: f32| c.signum() * c.abs().powf(power);
    (bend(x), bend(y))
}

/// The corner's curve offset from its center, in px: the point at the angle `a` scaled
/// by the radii. The inner edge of a concave corner is anchored beyond its radius box.
pub(super) fn offset(a: f32, radius: EllipticalRadius) -> (f32, f32) {
    let (x, y) = point_at(a, radius.curve);
    let (h, v) = (radius.horizontal, radius.vertical);
    let (bx, by) = radius.beyond;
    if !concave(radius.curve) || (bx == 0.0 && by == 0.0) {
        return (x * h, y * v);
    }
    let (sx, sy) = quadrant(a);
    // The curve's distances from its anchor, then from the box's own corner inside the box.
    // An anchor inside the box (an outline) keeps the curve inside its radius box.
    let along = ((h + bx) * (1.0 - sx * x) - bx).clamp(0.0, h);
    let across = ((v + by) * (1.0 - sy * y) - by).clamp(0.0, v);
    (sx * (h - along), sy * (v - across))
}

/// The signs of the corner quadrant of the angle `a`.
fn quadrant(a: f32) -> (f32, f32) {
    let middle = (a / std::f32::consts::FRAC_PI_2).floor() * std::f32::consts::FRAC_PI_2
        + std::f32::consts::FRAC_PI_4;
    (middle.cos().signum(), middle.sin().signum())
}

/// The radius of the inner edge of a border whose sides at this corner are `x` wide
/// across the vertical side and `y` wide across the horizontal side.
pub(super) fn inset(radius: EllipticalRadius, x: f32, y: f32) -> EllipticalRadius {
    // A notch's edges are straight lines through the radius box, so its inset contour keeps
    // the radius and its vertex moves by the widths.
    if notch(radius.curve) {
        return radius;
    }
    if concave(radius.curve) && radius.horizontal > 0.0 && radius.vertical > 0.0 {
        // Anchored at the outer corner: the curve grows by the width of the side it meets.
        let (bx, by) = (radius.beyond.0 + x, radius.beyond.1 + y);
        return EllipticalRadius {
            horizontal: (radius.horizontal + radius.beyond.0 + y - bx).max(0.0),
            vertical: (radius.vertical + radius.beyond.1 + x - by).max(0.0),
            curve: radius.curve,
            beyond: (bx, by),
        };
    }
    let radius = continuous_corner::plain(radius);
    EllipticalRadius {
        horizontal: (radius.horizontal - x).max(0.0),
        vertical: (radius.vertical - y).max(0.0),
        ..radius
    }
}

/// How far the curve lies inside the vertical side at `distance` from the horizontal side,
/// in px; 0 past the radius box. A concave curve is measured from its anchor.
pub(super) fn inset_at(radius: EllipticalRadius, distance: f32) -> f32 {
    if distance >= radius.vertical || radius.vertical <= 0. {
        return 0.;
    }
    let (bx, by) = radius.beyond;
    let (h, v) = (radius.horizontal + bx, radius.vertical + by);
    if v <= 0. {
        // The anchor lies past the radius box: the curve has shrunk to its corner.
        return radius.horizontal;
    }
    let t = (1. - (distance.max(0.) + by) / v).clamp(0., 1.);
    (h * (1. - span(t, radius.curve)) - bx).clamp(0., radius.horizontal)
}

/// The radius of an outline's outer edge `expansion` px outside a box corner of `radius`.
pub(super) fn grown(radius: EllipticalRadius, expansion: f32) -> EllipticalRadius {
    if radius.horizontal <= 0. || radius.vertical <= 0. || notch(radius.curve) {
        return radius;
    }
    if concave(radius.curve) {
        let (bx, by) = radius.beyond;
        return EllipticalRadius {
            beyond: (bx - expansion, by - expansion),
            ..radius
        };
    }
    let radius = continuous_corner::plain(radius);
    EllipticalRadius {
        horizontal: (radius.horizontal + expansion).max(0.),
        vertical: (radius.vertical + expansion).max(0.),
        ..radius
    }
}

/// Whether a curve bends toward the box's inside.
pub(super) fn concave(curve: Option<Curve>) -> bool {
    matches!(curve, Some(Curve::Power(n)) if n < 1.0)
}

/// Whether a curve is the notch, whose insets keep the radius.
pub(super) fn notch(curve: Option<Curve>) -> bool {
    curve == Some(Curve::Power(0.0))
}

/// The extent of the curve along one axis where the other axis is at `t` (0 at the corner's
/// center, 1 at its edge), as a fraction of the radius.
fn span(t: f32, curve: Option<Curve>) -> f32 {
    let n = match curve {
        None => 2.0,
        Some(Curve::Power(n)) => n,
        Some(Curve::Continuous(reach)) => return reach.span(t),
    };
    if n == 2.0 {
        return (1.0 - t * t).max(0.0).sqrt();
    }
    let t = t.clamp(0.0, 1.0);
    if n > 0.0 && n < 1.0 {
        let m = 1.0 / n;
        return 1.0 - (1.0 - (1.0 - t).powf(m)).max(0.0).powf(1.0 / m);
    }
    (1.0 - t.powf(n)).max(0.0).powf(1.0 / n)
}

/// Whether the painter draws a corner shape property as its value asks.
pub(super) fn paints(values: &Values, property: &str) -> bool {
    match values.get(property) {
        Some(RValue::Number(k)) => k.is_finite(),
        Some(RValue::Keyword(name)) => {
            matches!(name.as_str(), "square" | "notch" | "continuous")
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn shape(value: RValue) -> Values {
        BTreeMap::from([("cornerTopLeftShape".to_owned(), value)])
    }

    #[test]
    fn keywords_and_numbers_become_superellipse_exponents() {
        let of = |value| curve(&shape(value), "cornerTopLeftShape");
        assert_eq!(of(RValue::Number(1.0)), None);
        assert_eq!(of(RValue::Number(2.0)), Some(Curve::Power(4.0)));
        assert_eq!(of(RValue::Number(0.0)), Some(Curve::Power(1.0)));
        assert_eq!(of(RValue::Number(-1.0)), Some(Curve::Power(0.5)));
        assert_eq!(
            of(RValue::Keyword("square".into())),
            Some(Curve::Power(f32::INFINITY))
        );
        assert_eq!(of(RValue::Keyword("notch".into())), Some(Curve::Power(0.0)));
        assert_eq!(
            of(RValue::Keyword("continuous".into())),
            Some(Curve::Continuous(Reach::PLAIN))
        );
    }

    #[test]
    fn spans_follow_each_curve() {
        // Round: the quarter circle.
        assert!((span(0.6, None) - 0.8).abs() < 1e-6);
        // Bevel: a straight line.
        assert!((span(0.25, Some(Curve::Power(1.0))) - 0.75).abs() < 1e-6);
        // Scoop curves inward: less than the bevel, on the circle around the outer corner.
        assert!(span(0.25, Some(Curve::Power(0.5))) < 0.75);
        let scoop = span(0.25, Some(Curve::Power(0.5)));
        assert!(((1.0 - scoop).powi(2) + 0.75f32.powi(2) - 1.0).abs() < 1e-5);
        // Square fills the radius box; notch removes it.
        assert_eq!(span(0.5, Some(Curve::Power(f32::INFINITY))), 1.0);
        assert_eq!(span(0.5, Some(Curve::Power(0.0))), 0.0);
    }

    #[test]
    fn points_bend_toward_the_corner_or_the_center() {
        let diagonal = std::f32::consts::FRAC_PI_4;
        let (x, y) = point_at(diagonal, Some(Curve::Power(1.0)));
        assert!((x - 0.5).abs() < 1e-6 && (y - 0.5).abs() < 1e-6);
        let (x, _) = point_at(diagonal, Some(Curve::Power(f32::INFINITY)));
        assert_eq!(x, 1.0);
        let (x, _) = point_at(diagonal, Some(Curve::Power(0.0)));
        assert_eq!(x, 0.0);
        // Scoop: the quarter circle around the outer corner (regression: it was flatter).
        let (x, y) = point_at(std::f32::consts::PI * 1.25, Some(Curve::Power(0.5)));
        assert!(
            ((x + 1.0).powi(2) + (y + 1.0).powi(2) - 1.0).abs() < 1e-5,
            "{x} {y}"
        );
        let (x, y) = point_at(std::f32::consts::PI, Some(Curve::Power(0.5)));
        assert!((x + 1.0).abs() < 1e-6 && y.abs() < 1e-6);
        let (x, y) = point_at(diagonal, None);
        assert!((x - diagonal.cos()).abs() < 1e-6 && (y - diagonal.sin()).abs() < 1e-6);
    }

    #[test]
    fn every_curve_is_drawn() {
        let mut values = shape(RValue::Number(0.0));
        assert!(paints(&values, "cornerTopLeftShape"));
        // A blurred shadow follows the corner shape too.
        values.insert(
            "boxShadow".into(),
            RValue::Keyword("0px 0px 4px #000000".into()),
        );
        assert!(paints(&values, "cornerTopLeftShape"));
        assert!(paints(
            &shape(RValue::Keyword("continuous".into())),
            "cornerTopLeftShape"
        ));
        // A bordered scoop has an inner edge, and an outline an outer one.
        let mut scoop = shape(RValue::Number(-1.0));
        scoop.insert("borderStyle".into(), RValue::Keyword("solid".into()));
        scoop.insert(
            "borderWidth".into(),
            RValue::Length(crate::LengthValue::Px(4.0)),
        );
        assert!(paints(&scoop, "cornerTopLeftShape"));
        scoop.insert("outlineStyle".into(), RValue::Keyword("solid".into()));
        assert!(paints(&scoop, "cornerTopLeftShape"));
        scoop.insert("cornerTopLeftShape".into(), RValue::Keyword("notch".into()));
        assert!(paints(&scoop, "cornerTopLeftShape"));
    }

    /// The inner edge's points of the top-left corner, from the outer corner.
    fn inner_edge(radius: f32, curve: f32, (left, top): (f32, f32)) -> Vec<(f32, f32)> {
        let outer = EllipticalRadius {
            horizontal: radius,
            vertical: radius,
            curve: Some(Curve::Power(curve)),
            beyond: (0.0, 0.0),
        };
        let inner = inset(outer, left, top);
        let center = (left + inner.horizontal, top + inner.vertical);
        (0..=64)
            .map(|step| {
                let a = std::f32::consts::PI * (1.0 + 0.5 * step as f32 / 64.0);
                let (x, y) = offset(a, inner);
                (center.0 + x, center.1 + y)
            })
            .collect()
    }

    #[test]
    fn a_bordered_concave_corner_keeps_its_anchor_as_chrome_draws() {
        // Chrome: a 30px scoop with a 4px border meets the corner's diagonal at 24px.
        let scoop = inner_edge(30.0, 0.5, (4.0, 4.0));
        assert!(scoop.iter().all(|&(x, y)| x >= 4.0 && y >= 4.0));
        let (x, y) = scoop[32];
        assert!((x - 34.0 * 0.5f32.sqrt()).abs() < 0.01 && (x - y).abs() < 0.01);
        // Chrome: superellipse(-2) of 80px, 20px left and 10px top border. The inner edge
        // crosses y = 60 at x = 87 and y = 90 at x = 68, on the curve of 90px × 100px.
        let deep = inner_edge(80.0, 0.25, (20.0, 10.0));
        for &(x, y) in &deep {
            if x > 20.0 && y > 10.0 {
                let on = (x / 90.0).powi(4) + (y / 100.0).powi(4);
                assert!((on - 1.0).abs() < 1e-3, "{x} {y}");
            }
        }
        let at = |row: f32| {
            deep.windows(2)
                .find(|pair| (pair[0].1 - row) * (pair[1].1 - row) <= 0.0)
                .map(|pair| pair[0].0)
        };
        assert!(at(60.0).is_some_and(|x| (x - 87.0).abs() < 1.0));
        assert!(at(90.0).is_some_and(|x| (x - 68.5).abs() < 1.5));
    }

    /// The outer edge of an outline `expansion` px out, from the expanded corner: the
    /// horizontal inset at each distance from the expanded top side.
    fn outline_edge(radius: (f32, f32), curve: f32, expansion: f32, distance: f32) -> f32 {
        let corner = EllipticalRadius {
            horizontal: radius.0,
            vertical: radius.1,
            curve: Some(Curve::Power(curve)),
            beyond: (0.0, 0.0),
        };
        inset_at(grown(corner, expansion), distance)
    }

    #[test]
    fn an_outline_around_a_concave_corner_keeps_its_anchor_as_chrome_draws() {
        // Chrome: a 10px outline around a 60px scoop: a step down to y = 10, then the
        // circle of 50px around the box corner, then a step out at y = 60.
        assert_eq!(outline_edge((60.0, 60.0), 0.5, 10.0, 5.0), 60.0);
        let circle = |row: f32| 10.0 + (2500.0 - (row - 10.0).powi(2)).sqrt();
        for row in [22.5, 34.5, 49.5] {
            let inset = outline_edge((60.0, 60.0), 0.5, 10.0, row);
            assert!((inset - circle(row)).abs() < 0.01, "{row} {inset}");
        }
        assert_eq!(outline_edge((60.0, 60.0), 0.5, 10.0, 60.0), 0.0);
        // Chrome: a 20px outline around a 10px scoop steps at its radius box's corner.
        assert_eq!(outline_edge((10.0, 10.0), 0.5, 20.0, 9.0), 10.0);
        assert_eq!(outline_edge((10.0, 10.0), 0.5, 20.0, 10.0), 0.0);
        // Chrome: superellipse(-2) of 60px × 40px, outline 8px wide and 6px out.
        let deep = |row: f32| outline_edge((60.0, 40.0), 0.25, 14.0, row);
        assert!((deep(31.5) - 57.0).abs() < 1.0, "{}", deep(31.5));
        assert!((deep(37.5) - 48.0).abs() < 1.0, "{}", deep(37.5));
    }

    #[test]
    fn the_outline_polygon_follows_the_same_edge() {
        let grown = grown(
            EllipticalRadius {
                horizontal: 60.0,
                vertical: 60.0,
                curve: Some(Curve::Power(0.5)),
                beyond: (0.0, 0.0),
            },
            10.0,
        );
        // Points from the corner's center (60, 60) of the expanded box.
        let (x, y) = offset(std::f32::consts::PI * 1.25, grown);
        let (x, y) = (60.0 + x, 60.0 + y);
        assert!(((x - 10.0).hypot(y - 10.0) - 50.0).abs() < 0.01, "{x} {y}");
        let (x, y) = offset(std::f32::consts::PI, grown);
        assert!((60.0 + x - 10.0).abs() < 0.01 && y.abs() < 0.01);
    }
}
