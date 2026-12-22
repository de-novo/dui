//! Corner curves (CSS Borders 4 §corner-shape).
//!
//! A corner shape is the superellipse `|x|ⁿ + |y|ⁿ = 1` inside the corner's radius box, with
//! `n = 2ᴷ` for `superellipse(K)`: `round` is K = 1, `squircle` 2, `bevel` 0, `scoop` -1,
//! and `square` and `notch` are the limits K = ∞ and K = -∞. The same curve shapes the
//! background, the border's outer edge, the outline, clipping and shadows without blur. The
//! inner edge of a border and the clip of an inset box use the same curve on the inset
//! radii. GPUI's blurred shadow has only round corners, so a blurred shadow with any other
//! corner shape is reported instead of drawn round.
//!
//! A negative K is concave: `superellipse(-K)` is the curve of `superellipse(K)` mirrored
//! inside the corner box, so `scoop` is the quarter circle around the outer corner. The
//! inner edge of a border on a notch keeps the notch's radius, which moves its vertex by the
//! border width. The inner edge on another concave curve is not a plain inset of the outer
//! one, so a concave corner with a border or an outline stays unsupported.
//!
//! The Apple continuous curve has no published equation; `continuous` stays unsupported.

use super::{EllipticalRadius, Values, keyword};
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
        let quadrant = (a / std::f32::consts::FRAC_PI_2).floor() * std::f32::consts::FRAC_PI_2
            + std::f32::consts::FRAC_PI_4;
        let (sx, sy) = (quadrant.cos().signum(), quadrant.sin().signum());
        let power = 2.0 * n;
        let (bx, by) = (x.abs().powf(power), y.abs().powf(power));
        return (sx * (1.0 - by), sy * (1.0 - bx));
    }
    let power = 2.0 / n;
    let bend = |c: f32| c.signum() * c.abs().powf(power);
    (bend(x), bend(y))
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
    // A concave inner edge is not an inset of the outer curve, except for the notch.
    let curve = exponent(values, property);
    if concave(curve) && !notch(curve) && (super::has_border(values) || super::has_outline(values))
    {
        return false;
    }
    // A blurred shadow has only round corners.
    curve.is_none()
        || keyword(values, "boxShadow").is_none_or(|list| {
            crate::parse_box_shadow(list, 1., 1.)
                .0
                .iter()
                .all(|shadow| shadow.blur_radius <= gpui::px(0.0))
        })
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
    fn a_blurred_shadow_keeps_a_curved_corner_unsupported() {
        let mut values = shape(RValue::Number(0.0));
        assert!(paints(&values, "cornerTopLeftShape"));
        values.insert(
            "boxShadow".into(),
            RValue::Keyword("0px 0px 4px #000000".into()),
        );
        assert!(!paints(&values, "cornerTopLeftShape"));
        values.insert(
            "boxShadow".into(),
            RValue::Keyword("2px 2px #000000".into()),
        );
        assert!(paints(&values, "cornerTopLeftShape"));
        assert!(!paints(
            &shape(RValue::Keyword("continuous".into())),
            "cornerTopLeftShape"
        ));
        // A bordered scoop has no exact inner edge yet; a bordered notch has.
        let mut scoop = shape(RValue::Number(-1.0));
        scoop.insert("borderStyle".into(), RValue::Keyword("solid".into()));
        scoop.insert(
            "borderWidth".into(),
            RValue::Length(crate::LengthValue::Px(4.0)),
        );
        assert!(!paints(&scoop, "cornerTopLeftShape"));
        scoop.insert("cornerTopLeftShape".into(), RValue::Keyword("notch".into()));
        assert!(paints(&scoop, "cornerTopLeftShape"));
    }
}
