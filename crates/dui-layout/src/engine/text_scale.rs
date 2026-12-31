//! `textScale`: a factor multiplies the size of the font and all that follows from it, and
//! leaves the `em` of other lengths (Flutter `Text.textScaler`).
//!
//! `textScale: secondary`: the smaller text the system font chooses beside the main one
//! (SwiftUI `Text.textScale(.secondary)`).
//!
//! Measured on macOS 26 by drawing a capital I of the system font in nine weights at twelve
//! sizes. The line and the baseline stay, the glyphs are smaller by the shares below, and they
//! have the strokes of the next heavier weight. The share is the same up to 17 pixels and
//! from 80 pixels on. Fonts other than the system's do not change. Every letter has the same
//! room after it besides, measured in lines of 400 of `n`, `i`, `W` and `o`.

use crate::{
    measure::{GlyphShape, TextFont},
    style::ComputedStyle,
};
use dui_core::source_model as sm;

/// The font sizes that were measured.
const SIZES: [f64; 9] = [17.0, 20.0, 24.0, 28.0, 34.0, 40.0, 48.0, 60.0, 80.0];

/// A font weight and the size of its secondary text at each of `SIZES`, as a share.
const SHARES: [(f64, [f64; 9]); 6] = [
    (
        400.0,
        [
            0.800, 0.781, 0.755, 0.729, 0.691, 0.652, 0.601, 0.524, 0.460,
        ],
    ),
    (
        500.0,
        [
            0.800, 0.782, 0.758, 0.734, 0.697, 0.661, 0.613, 0.540, 0.480,
        ],
    ),
    (
        600.0,
        [
            0.840, 0.820, 0.794, 0.767, 0.728, 0.688, 0.635, 0.556, 0.490,
        ],
    ),
    (
        700.0,
        [
            0.850, 0.830, 0.804, 0.777, 0.738, 0.698, 0.645, 0.566, 0.500,
        ],
    ),
    (
        800.0,
        [
            0.850, 0.831, 0.806, 0.782, 0.744, 0.707, 0.657, 0.582, 0.520,
        ],
    ),
    (
        900.0,
        [
            0.870, 0.852, 0.828, 0.804, 0.767, 0.731, 0.683, 0.610, 0.550,
        ],
    ),
];

/// A font weight and the pixels after each letter of secondary text at each of `SIZES`.
const SPACES: [(f64, [f64; 9]); 6] = [
    (
        400.0,
        [
            0.251, 0.231, 0.218, 0.209, 0.198, 0.222, 0.269, 0.419, 0.676,
        ],
    ),
    (
        500.0,
        [
            0.414, 0.391, 0.364, 0.333, 0.340, 0.343, 0.376, 0.527, 0.774,
        ],
    ),
    (
        600.0,
        [
            0.001, -0.005, -0.016, -0.011, -0.007, 0.041, 0.148, 0.401, 0.806,
        ],
    ),
    (
        700.0,
        [
            -0.050, -0.054, -0.066, -0.064, -0.084, -0.041, 0.031, 0.210, 0.502,
        ],
    ),
    (
        800.0,
        [
            0.135, 0.112, 0.073, 0.023, -0.020, -0.069, -0.095, -0.075, -0.033,
        ],
    ),
    (
        900.0,
        [
            0.350, 0.322, 0.282, 0.237, 0.182, 0.104, -0.014, -0.183, -0.374,
        ],
    ),
];

/// The factor on the size of the font, 1 without one.
pub(super) fn factor(style: &ComputedStyle) -> f64 {
    super::style_values::number(&style.values, sm::StyleProperty::TextScale).unwrap_or(1.0)
}

/// Makes the glyphs of secondary text smaller, heavier and a little wider apart.
pub(super) fn apply(style: &ComputedStyle, font: &mut TextFont) {
    let scale = super::style_values::keyword(&style.values, sm::StyleProperty::TextScale);
    if scale != Some("secondary") || !is_system_font(&font.family) {
        return;
    }
    let glyphs = font.glyphs.unwrap_or_default();
    font.glyphs = Some(GlyphShape {
        size: glyphs.size * measured(&SHARES, font.size, font.weight),
        ..glyphs
    });
    font.letter_spacing += measured(&SPACES, font.size, font.weight);
    font.weight = (font.weight + 100.0).min(900.0);
}

/// The first family is the font of the platform's interface.
pub(super) fn is_system_font(family: &str) -> bool {
    let first = family.split(',').next().unwrap_or_default();
    let first = first.trim().trim_matches(['"', '\'']);
    [
        "system-ui",
        "-apple-system",
        #[cfg(not(target_os = "linux"))]
        "BlinkMacSystemFont",
        "ui-sans-serif",
    ]
    .iter()
    .any(|name| name.eq_ignore_ascii_case(first))
}

/// The value of `table` at a font size and weight, between the measured ones by proportion.
fn measured(table: &[(f64, [f64; 9]); 6], size: f64, weight: f64) -> f64 {
    let weights = table.map(|(weight, _)| weight);
    let values = table.map(|(_, values)| between(&SIZES, &values, size));
    between(&weights, &values, weight)
}

/// The value at `x` of the line through the points (`xs`, `ys`), level outside them.
fn between(xs: &[f64], ys: &[f64], x: f64) -> f64 {
    let points = || xs.iter().copied().zip(ys.iter().copied());
    let above = points().find(|(place, _)| *place >= x);
    let below = points().take_while(|(place, _)| *place <= x).last();
    match (below, above) {
        (Some((low, from)), Some((high, to))) if high > low => {
            from + (to - from) * (x - low) / (high - low)
        }
        (Some((_, value)), _) | (None, Some((_, value))) => value,
        (None, None) => 1.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_share_follows_the_measured_sizes_and_weights() {
        let share = |size, weight| measured(&SHARES, size, weight);
        assert_eq!(share(13.0, 400.0), 0.8);
        assert_eq!(share(34.0, 700.0), 0.738);
        assert_eq!(share(120.0, 300.0), 0.46);
        assert!((share(18.5, 400.0) - 0.7905).abs() < 1e-9);
    }

    #[test]
    fn only_the_system_font_has_secondary_text() {
        assert!(is_system_font("system-ui"));
        assert_eq!(
            is_system_font("BlinkMacSystemFont, Arial"),
            !cfg!(target_os = "linux")
        );
        assert!(is_system_font("'-apple-system', serif"));
        assert!(!is_system_font("Georgia, system-ui"));
    }
}
