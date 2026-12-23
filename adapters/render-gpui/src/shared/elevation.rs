//! Elevation shadows of the published levels (`elevation`, `elevationSpotColor`,
//! `elevationAmbientColor`).
//!
//! A raised surface casts two shadows: a key (spot) shadow from a directional light and an
//! ambient shadow from the light around it (Material's key and ambient shadows). Material
//! publishes a scale of six levels, each a pair of box shadows, kept here as data.
//!
//! - The levels' heights are the Material 3 elevation tokens `md.sys.elevation.level0` to
//!   `level5`: 0, 1, 3, 6, 8 and 12 dp (m3.material.io/styles/elevation/tokens).
//! - Each level's shadows are Material Web's (`@material/web` 2.4.1,
//!   `elevation/internal/_elevation.scss`): the key shadow at 30% of its color, the
//!   ambient shadow at 15%, with the offsets, blurs and spreads below.
//!
//! A height between two levels has no published shadow and is reported.
//!
//! This is the look of `elevationLight: levels`. The other lights cast the shadow
//! `light_shadow.rs` draws.

use super::style_values::Values;
use gpui::{point, px};

pub(super) const BETWEEN: &str = "an elevation between Material's published levels (0, 1, 3, 6, 8 and 12 dp) has no published shadow";

/// The height of each level in dp, which the model keeps as CSS px (Material 3 elevation
/// tokens).
const LEVELS: [f32; 6] = [0.0, 1.0, 3.0, 6.0, 8.0, 12.0];

/// The key shadow's opacity (Material Web `.shadow::before`).
const KEY_OPACITY: f32 = 0.3;
/// The ambient shadow's opacity (Material Web `.shadow::after`).
const AMBIENT_OPACITY: f32 = 0.15;

/// The key shadow of each level: y offset and blur in px (Material Web).
const KEY: [(f32, f32); 6] = [
    (0.0, 0.0),
    (1.0, 2.0),
    (1.0, 2.0),
    (1.0, 3.0),
    (2.0, 3.0),
    (4.0, 4.0),
];

/// The ambient shadow of each level: y offset, blur and spread in px (Material Web).
const AMBIENT: [(f32, f32, f32); 6] = [
    (0.0, 0.0, 0.0),
    (1.0, 3.0, 1.0),
    (2.0, 6.0, 2.0),
    (4.0, 8.0, 3.0),
    (6.0, 10.0, 4.0),
    (8.0, 12.0, 6.0),
];

/// The box's height above its surface in CSS px. `values` have the painted `scale`.
fn height(values: &Values, scale: f32) -> f32 {
    let elevation = values
        .get("elevation")
        .and_then(crate::px_length_value)
        .unwrap_or(0.0);
    if scale > 0.0 { elevation / scale } else { 0.0 }
}

/// The published level of a height, if it is one.
fn level(height: f32) -> Option<usize> {
    LEVELS
        .iter()
        .position(|level| (level - height).abs() < 1e-3)
}

/// Whether the painter draws the box's elevation, and why not.
pub(crate) fn support(values: &Values) -> Result<(), &'static str> {
    let height = height(values, 1.0);
    if super::light_shadow::lit(values) || height <= 0.0 || level(height).is_some() {
        Ok(())
    } else {
        Err(BETWEEN)
    }
}

/// The elevation's shadows, back to front: the key shadow under the ambient one, as
/// Material Web layers them. Empty on the surface or between levels.
pub(super) fn layers(values: &Values, scale: f32, opacity: f32) -> Vec<gpui::BoxShadow> {
    if super::light_shadow::lit(values) {
        return Vec::new();
    }
    let Some(level) = level(height(values, scale)).filter(|&level| level > 0) else {
        return Vec::new();
    };
    let color = |name, share: f32| {
        let color = super::style_values::color_value(values, name).unwrap_or(0x000000ff);
        let color = crate::hsla(color);
        color.opacity(color.a * share * opacity)
    };
    let (key_y, key_blur) = KEY[level];
    let (ambient_y, ambient_blur, spread) = AMBIENT[level];
    let shadow = |color, y: f32, blur: f32, spread: f32| gpui::BoxShadow {
        color,
        offset: point(px(0.0), px(y * scale)),
        blur_radius: px(blur * scale),
        spread_radius: px(spread * scale),
        inset: false,
    };
    vec![
        shadow(
            color("elevationSpotColor", KEY_OPACITY),
            key_y,
            key_blur,
            0.0,
        ),
        shadow(
            color("elevationAmbientColor", AMBIENT_OPACITY),
            ambient_y,
            ambient_blur,
            spread,
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{LengthValue, RValue};

    fn raised(height: f32) -> Values {
        Values::from([(
            "elevation".to_owned(),
            RValue::Length(LengthValue::Px(height)),
        )])
    }

    #[test]
    fn published_levels_are_drawn_and_heights_between_them_reported() {
        assert_eq!(support(&Values::new()), Ok(()));
        for height in LEVELS {
            assert_eq!(support(&raised(height)), Ok(()));
        }
        assert_eq!(support(&raised(4.0)), Err(BETWEEN));
        assert!(layers(&raised(4.0), 1.0, 1.0).is_empty());
        assert!(layers(&raised(0.0), 1.0, 1.0).is_empty());
    }

    #[test]
    fn a_level_is_material_webs_key_and_ambient_shadows() {
        // Level 3 (6dp): key 0 1px 3px at 30%, ambient 0 4px 8px 3px at 15%.
        let shadows = layers(&raised(12.0), 2.0, 1.0);
        let [key, ambient] = shadows.as_slice() else {
            panic!("two shadows");
        };
        assert_eq!(key.offset, point(px(0.0), px(2.0)));
        assert_eq!(key.blur_radius, px(6.0));
        assert_eq!(key.spread_radius, px(0.0));
        assert!((key.color.a - 0.3).abs() < 1e-6);
        assert_eq!(ambient.offset, point(px(0.0), px(8.0)));
        assert_eq!(ambient.blur_radius, px(16.0));
        assert_eq!(ambient.spread_radius, px(6.0));
        assert!((ambient.color.a - 0.15).abs() < 1e-6);
    }
}
