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
    let power = 2.0 / n;
    let bend = |c: f32| c.signum() * c.abs().powf(power);
    (bend(x), bend(y))
}

/// The extent of the curve along one axis where the other axis is at `t` (0 at the corner's
/// center, 1 at its edge), as a fraction of the radius.
pub(super) fn span(t: f32, curve: Option<f32>) -> f32 {
    let n = curve.unwrap_or(2.0);
    if n == 2.0 {
        return (1.0 - t * t).max(0.0).sqrt();
    }
    (1.0 - t.clamp(0.0, 1.0).powf(n)).max(0.0).powf(1.0 / n)
}

/// Whether the painter draws a corner shape property as its value asks.
pub(super) fn paints(values: &Values, property: &str) -> bool {
    match values.get(property) {
        Some(RValue::Number(k)) if k.is_finite() => {}
        Some(RValue::Keyword(name)) if matches!(name.as_str(), "square" | "notch") => {}
        _ => return false,
    }
    // A blurred shadow has only round corners.
    exponent(values, property).is_none()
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
        // Scoop curves inward: less than the bevel.
        assert!(span(0.25, Some(0.5)) < 0.75);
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
    }
}
