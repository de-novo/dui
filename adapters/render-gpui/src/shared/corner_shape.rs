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
//! 90px × 100px), and cut by the padding box. The outline's outer edge of a concave corner
//! is not measured yet, so a concave corner with an outline stays unsupported.
//!
//! The Apple continuous curve has no published equation; `continuous` stays unsupported.

use super::{EllipticalRadius, Values};
use crate::RValue;

pub(super) const PROPERTIES: [&str; 4] = [
    "cornerTopLeftShape",
    "cornerTopRightShape",
    "cornerBottomRightShape",
    "cornerBottomLeftShape",
];

/// The superellipse exponent `n` a corner shape asks for; `None` is the round curve.
pub(super) fn exponent(values: &Values, property: &str) -> Option<f32> {
    match values.get(property) {
        Some(RValue::Number(k)) if *k != 1.0 && k.is_finite() => Some(2f32.powf(*k as f32)),
        Some(RValue::Keyword(name)) if name == "square" => Some(f32::INFINITY),
        Some(RValue::Keyword(name)) if name == "notch" => Some(0.0),
        _ => None,
    }
}

pub(super) fn round(radius: EllipticalRadius) -> bool {
    radius.curve.is_none() || radius.horizontal <= 0.0 || radius.vertical <= 0.0
}

/// The point of the curve at the angle `a` of the unit circle around the corner's center.
/// The round curve keeps the circle's point.
pub(super) fn point_at(a: f32, curve: Option<f32>) -> (f32, f32) {
    let (x, y) = (a.cos(), a.sin());
    let Some(n) = curve else {
        return (x, y);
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
    let along = ((h + bx) * (1.0 - sx * x) - bx).max(0.0);
    let across = ((v + by) * (1.0 - sy * y) - by).max(0.0);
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
    EllipticalRadius {
        horizontal: (radius.horizontal - x).max(0.0),
        vertical: (radius.vertical - y).max(0.0),
        ..radius
    }
}

/// Whether a curve bends toward the box's inside.
pub(super) fn concave(curve: Option<f32>) -> bool {
    curve.is_some_and(|n| n < 1.0)
}

/// Whether a curve is the notch, whose insets keep the radius.
pub(super) fn notch(curve: Option<f32>) -> bool {
    curve == Some(0.0)
}

/// The extent of the curve along one axis where the other axis is at `t` (0 at the corner's
/// center, 1 at its edge), as a fraction of the radius.
pub(super) fn span(t: f32, curve: Option<f32>) -> f32 {
    let n = curve.unwrap_or(2.0);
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
        Some(RValue::Number(k)) if k.is_finite() => {}
        Some(RValue::Keyword(name)) if matches!(name.as_str(), "square" | "notch") => {}
        _ => return false,
    }
    // The outer edge of an outline around a concave curve is not measured yet.
    let curve = exponent(values, property);
    !concave(curve) || notch(curve) || !super::has_outline(values)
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
        let of = |value| exponent(&shape(value), "cornerTopLeftShape");
        assert_eq!(of(RValue::Number(1.0)), None);
        assert_eq!(of(RValue::Number(2.0)), Some(4.0));
        assert_eq!(of(RValue::Number(0.0)), Some(1.0));
        assert_eq!(of(RValue::Number(-1.0)), Some(0.5));
        assert_eq!(of(RValue::Keyword("square".into())), Some(f32::INFINITY));
        assert_eq!(of(RValue::Keyword("notch".into())), Some(0.0));
        assert_eq!(of(RValue::Keyword("continuous".into())), None);
    }

    #[test]
    fn spans_follow_each_curve() {
        // Round: the quarter circle.
        assert!((span(0.6, None) - 0.8).abs() < 1e-6);
        // Bevel: a straight line.
        assert!((span(0.25, Some(1.0)) - 0.75).abs() < 1e-6);
        // Scoop curves inward: less than the bevel, on the circle around the outer corner.
        assert!(span(0.25, Some(0.5)) < 0.75);
        let scoop = span(0.25, Some(0.5));
        assert!(((1.0 - scoop).powi(2) + 0.75f32.powi(2) - 1.0).abs() < 1e-5);
        // Square fills the radius box; notch removes it.
        assert_eq!(span(0.5, Some(f32::INFINITY)), 1.0);
        assert_eq!(span(0.5, Some(0.0)), 0.0);
    }

    #[test]
    fn points_bend_toward_the_corner_or_the_center() {
        let diagonal = std::f32::consts::FRAC_PI_4;
        let (x, y) = point_at(diagonal, Some(1.0));
        assert!((x - 0.5).abs() < 1e-6 && (y - 0.5).abs() < 1e-6);
        let (x, _) = point_at(diagonal, Some(f32::INFINITY));
        assert_eq!(x, 1.0);
        let (x, _) = point_at(diagonal, Some(0.0));
        assert_eq!(x, 0.0);
        // Scoop: the quarter circle around the outer corner (regression: it was flatter).
        let (x, y) = point_at(std::f32::consts::PI * 1.25, Some(0.5));
        assert!(
            ((x + 1.0).powi(2) + (y + 1.0).powi(2) - 1.0).abs() < 1e-5,
            "{x} {y}"
        );
        let (x, y) = point_at(std::f32::consts::PI, Some(0.5));
        assert!((x + 1.0).abs() < 1e-6 && y.abs() < 1e-6);
        let (x, y) = point_at(diagonal, None);
        assert!((x - diagonal.cos()).abs() < 1e-6 && (y - diagonal.sin()).abs() < 1e-6);
    }

    #[test]
    fn only_curves_without_an_equation_or_an_inner_edge_are_unsupported() {
        let mut values = shape(RValue::Number(0.0));
        assert!(paints(&values, "cornerTopLeftShape"));
        // A blurred shadow follows the corner shape too.
        values.insert(
            "boxShadow".into(),
            RValue::Keyword("0px 0px 4px #000000".into()),
        );
        assert!(paints(&values, "cornerTopLeftShape"));
        assert!(!paints(
            &shape(RValue::Keyword("continuous".into())),
            "cornerTopLeftShape"
        ));
        // A bordered scoop has an inner edge; an outline around it is not measured yet.
        let mut scoop = shape(RValue::Number(-1.0));
        scoop.insert("borderStyle".into(), RValue::Keyword("solid".into()));
        scoop.insert(
            "borderWidth".into(),
            RValue::Length(crate::LengthValue::Px(4.0)),
        );
        assert!(paints(&scoop, "cornerTopLeftShape"));
        scoop.insert("outlineStyle".into(), RValue::Keyword("solid".into()));
        assert!(!paints(&scoop, "cornerTopLeftShape"));
        scoop.insert("cornerTopLeftShape".into(), RValue::Keyword("notch".into()));
        assert!(paints(&scoop, "cornerTopLeftShape"));
    }

    /// The inner edge's points of the top-left corner, from the outer corner.
    fn inner_edge(radius: f32, curve: f32, (left, top): (f32, f32)) -> Vec<(f32, f32)> {
        let outer = EllipticalRadius {
            horizontal: radius,
            vertical: radius,
            curve: Some(curve),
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
}
