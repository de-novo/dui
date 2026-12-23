//! Blending ripples: their place, size and light change, and their noise moves on.

use super::length::{mix, sum};
use super::paint::{blend_color, blend_position};
use crate::source_model::animation::ColorBlend;
use crate::source_model::{Ripple, RippleGlitter};

/// `None` when only one of them has a circle or glitter.
pub(super) fn blend(a: &Ripple, b: &Ripple, p: f64, how: Option<ColorBlend>) -> Option<Ripple> {
    let color = match (&a.color, &b.color) {
        (Some(a), Some(b)) => Some(blend_color(a, b, p, how)?),
        (None, None) => None,
        (Some(_), None) | (None, Some(_)) => return None,
    };
    let glitter = match (&a.glitter, &b.glitter) {
        (Some(a), Some(b)) => Some(blend_glitter(a, b, p, how)?),
        (None, None) => None,
        (Some(_), None) | (None, Some(_)) => return None,
    };
    Some(Ripple {
        center: blend_position(&a.center, &b.center, p),
        radius: sum(&a.radius, &b.radius, p),
        softness: mix(a.softness, b.softness, p),
        color,
        glitter,
    })
}

fn blend_glitter(
    a: &RippleGlitter,
    b: &RippleGlitter,
    p: f64,
    how: Option<ColorBlend>,
) -> Option<RippleGlitter> {
    (a.scattered == b.scattered).then_some(())?;
    Some(RippleGlitter {
        color: blend_color(&a.color, &b.color, p, how)?,
        strength: mix(a.strength, b.strength, p),
        thickness: sum(&a.thickness, &b.thickness, p),
        grain: sum(&a.grain, &b.grain, p),
        scattered: a.scattered,
        density: mix(a.density, b.density, p),
        phase: mix(a.phase, b.phase, p),
    })
}

/// The ripple with its light multiplied.
pub(super) fn faded(
    ripple: &Ripple,
    opacity: f64,
    fade: impl Fn(&str) -> Option<String>,
) -> Option<Ripple> {
    let mut ripple = ripple.clone();
    if let Some(color) = &mut ripple.color {
        *color = fade(color)?;
    }
    if let Some(glitter) = &mut ripple.glitter {
        glitter.strength *= opacity;
    }
    Some(ripple)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn ripple(value: Value) -> Ripple {
        serde_json::from_value(value).expect("a ripple")
    }

    #[test]
    fn a_ripple_grows_and_moves_and_its_noise_goes_on() {
        let at = |alignment: f64, radius: f64, phase: f64| {
            ripple(json!({
                "center": {"x": {"alignment": alignment}, "y": {"alignment": 0.5}},
                "radius": {"value": radius, "unit": "percent"}, "softness": 1,
                "glitter": {"color": "#ffffff", "strength": 0.55, "density": 0.05, "phase": phase,
                    "thickness": {"value": 8, "unit": "percent"}, "grain": {"value": 2, "unit": "px"}}
            }))
        };
        let half = blend(&at(0.0, 10.0, 4.0), &at(1.0, 30.0, 5.0), 0.5, None);
        assert_eq!(half, Some(at(0.5, 20.0, 4.5)));
    }

    #[test]
    fn a_circle_and_its_glitter_alone_do_not_blend() {
        let bare = json!({"center": {"x": {"alignment": 0}, "y": {"alignment": 0}},
            "radius": {"value": 1, "unit": "px"}, "softness": 1});
        let mut colored = bare.clone();
        colored["color"] = json!("#ff0000");
        assert_eq!(blend(&ripple(bare), &ripple(colored), 0.5, None), None);
    }
}
