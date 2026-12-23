//! Shadows of drawing commands, as the HTML Standard draws Canvas 2D shadows
//! (<https://html.spec.whatwg.org/multipage/canvas.html#shadows>): a shape's shadow is the
//! shape's alpha in the shadow color, blurred with a Gaussian of the shadow's standard
//! deviation and moved by its offset in the drawing's own space, which the current
//! transform does not affect. It is composited under the shape, clipped by the same clip.
//! A shadow is drawn only when its color is not transparent and its blur or offset is not
//! zero.
//!
//! The shadow is an SVG filter on a group that holds the shape: the group has no transform
//! of its own, so the filter's offset and blur are in the drawing's units however the
//! shape inside is transformed.

use dui_core::source_model as sm;
use std::fmt::Write as _;

/// How far a filter region reaches past the drawing, in standard deviations of its blur,
/// so the blurred edge of a shape near the border is not cut.
const REACH: f64 = 3.0;

/// `content` (one shape) with its shadow under it, or `content` alone when the shadow
/// draws nothing. `id` is the id the filter takes in `defs`; `blend` is the shape's blend
/// style, which the shadow is composited with too.
pub(super) fn shadowed(
    defs: &mut String,
    (id, blend): (&str, &str),
    shadow: &sm::DrawShadow,
    (width, height): (f64, f64),
    content: &str,
) -> String {
    let Some((color, alpha)) = color(&shadow.color) else {
        return content.to_owned();
    };
    if alpha == 0.0 || (shadow.blur == 0.0 && shadow.offset_x == 0.0 && shadow.offset_y == 0.0) {
        return content.to_owned();
    }
    let margin = REACH * shadow.blur.max(0.0) + shadow.offset_x.abs().max(shadow.offset_y.abs());
    let _ = write!(
        defs,
        "<filter id=\"{id}\" filterUnits=\"userSpaceOnUse\" primitiveUnits=\"userSpaceOnUse\" \
         x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" color-interpolation-filters=\"sRGB\">\
         <feFlood flood-color=\"{color}\" flood-opacity=\"{alpha}\"/>\
         <feComposite in2=\"SourceAlpha\" operator=\"in\"/>\
         <feGaussianBlur stdDeviation=\"{}\"/>\
         <feOffset dx=\"{}\" dy=\"{}\"/></filter>",
        -margin,
        -margin,
        width + 2.0 * margin,
        height + 2.0 * margin,
        shadow.blur.max(0.0),
        shadow.offset_x,
        shadow.offset_y,
    );
    format!("<g filter=\"url(#{id})\"{blend}>{content}</g>{content}")
}

/// `#rrggbb` and the alpha of a `#rrggbbaa` color.
fn color(text: &str) -> Option<(String, f64)> {
    let hex = text.strip_prefix('#')?;
    if hex.len() != 8 || !hex.is_ascii() {
        return None;
    }
    let alpha = u8::from_str_radix(&hex[6..8], 16).ok()?;
    Some((format!("#{}", &hex[..6]), f64::from(alpha) / 255.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shadow(color: &str, blur: f64, x: f64, y: f64) -> sm::DrawShadow {
        sm::DrawShadow {
            color: color.into(),
            blur,
            offset_x: x,
            offset_y: y,
        }
    }

    #[test]
    fn a_shadow_is_the_shape_blurred_and_moved_under_it() {
        let mut defs = String::new();
        let out = shadowed(
            &mut defs,
            ("s", ""),
            &shadow("#00000080", 4.0, 3.0, 5.0),
            (100.0, 50.0),
            "<rect/>",
        );
        assert_eq!(out, "<g filter=\"url(#s)\"><rect/></g><rect/>");
        assert!(defs.contains("flood-color=\"#000000\" flood-opacity=\"0.5019607843137255\""));
        assert!(defs.contains("stdDeviation=\"4\""));
        assert!(defs.contains("dx=\"3\" dy=\"5\""));
    }

    #[test]
    fn a_transparent_or_unmoved_sharp_shadow_draws_nothing() {
        let mut defs = String::new();
        for shadow in [
            shadow("#00000000", 4.0, 3.0, 5.0),
            shadow("#000000ff", 0.0, 0.0, 0.0),
        ] {
            let out = shadowed(&mut defs, ("s", ""), &shadow, (10.0, 10.0), "<rect/>");
            assert_eq!(out, "<rect/>");
        }
        assert!(defs.is_empty());
    }
}
