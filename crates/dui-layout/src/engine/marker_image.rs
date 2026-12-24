//! The geometry of a list marker image (CSS Lists 3 `list-style-image`).
//!
//! The image's concrete size follows the CSS Images 3 default sizing algorithm, with the
//! intrinsic dimensions and ratio the model proves. Measured in Chrome: the default object
//! size of a marker image is a square of half the first available font's ascent, as line
//! layout rounds it (9px for Arial at 20px, 7px at 16px); the image's bottom edge sits on
//! the baseline; and 7px, scaled by zoom, separate it from the list item's text. An
//! outside marker ends 7px before the item's content edge; an inside marker's image
//! starts at it and the text follows the gap. A `::marker` `content` image has no gap,
//! like marker text.

use super::{
    list_marker::{MarkerMetrics, PreparedListMarker},
    output::ListMarkerSymbol,
    zoom::positive_zoom,
};
use crate::{
    measure::{TextMeasurer, TextStyle},
    style::LayoutEnvironment,
};
use dui_core::source_model as sm;

/// The space between a marker image and the list item's text, in CSS px.
const GAP: f64 = 7.0;

/// The marker run of an image: one space for the line's font metrics, whose glyph a
/// renderer replaces with the image in the symbol's rectangle.
pub(super) fn prepare(
    element: &sm::Element,
    (image, from_content): (&sm::StyleValue, bool),
    style: TextStyle,
    (outside, right_to_left): (bool, bool),
    env: LayoutEnvironment,
    leading_share: super::text_rules::Share,
    measurer: &mut dyn TextMeasurer,
) -> Result<PreparedListMarker, String> {
    let sm::StyleValue::Image {
        paint,
        intrinsic_width,
        intrinsic_height,
        intrinsic_ratio,
    } = image
    else {
        return Err("list marker image is not a modeled image".to_owned());
    };
    let text = " ".to_owned();
    let metrics = MarkerMetrics::of(&text, &style, leading_share, measurer);
    metrics.check()?;
    let natural = Natural {
        width: *intrinsic_width,
        height: *intrinsic_height,
        ratio: *intrinsic_ratio,
    };
    let (image_width, image_height) = concrete_size(paint, natural, metrics.content_ascent / 2.0)?;
    // An image taller than the font's ascent raises the line like any atomic inline box
    // whose bottom sits on the baseline (CSS 2 §10.8.1).
    let raise = |ascent: f64| ascent.max(image_height);
    let gap = if from_content { 0.0 } else { GAP };
    let width = image_width + gap * positive_zoom(env.zoom);
    let box_ascent = if outside {
        raise(metrics.line_ascent)
    } else {
        raise(metrics.content_ascent)
    };
    Ok(PreparedListMarker {
        owner_id: element.id.clone(),
        outside,
        right_to_left,
        text,
        style,
        width,
        margin_start: if outside { -width } else { 0.0 },
        margin_end: 0.0,
        line_height: metrics.line_height + raise(metrics.line_ascent) - metrics.line_ascent,
        line_ascent: raise(metrics.line_ascent),
        line_descent: metrics.line_descent,
        content_ascent: raise(metrics.content_ascent),
        content_descent: metrics.content_descent,
        symbol: Some(ListMarkerSymbol {
            kind: "image".to_owned(),
            // The gap is on the side of the item's text.
            x: if right_to_left {
                width - image_width
            } else {
                0.0
            },
            y: box_ascent - image_height,
            width: image_width,
            height: image_height,
            paint: Some(paint.clone()),
        }),
    })
}

/// The intrinsic dimensions and ratio (width over height) the model proves.
#[derive(Clone, Copy, Debug, Default)]
struct Natural {
    width: Option<f64>,
    height: Option<f64>,
    ratio: Option<f64>,
}

/// The CSS Images 3 default sizing algorithm with an `auto` specified size: what the image
/// lacks comes from its ratio, else from the square default object size `default`.
fn concrete_size(
    paint: &sm::FillPaint,
    natural: Natural,
    default: f64,
) -> Result<(f64, f64), String> {
    let usable = |value: Option<f64>| value.filter(|value| value.is_finite() && *value >= 0.0);
    let ratio = natural
        .ratio
        .filter(|ratio| ratio.is_finite() && *ratio > 0.0);
    let size = match (usable(natural.width), usable(natural.height), ratio) {
        (Some(width), Some(height), _) => (width, height),
        (Some(width), None, Some(ratio)) => (width, width / ratio),
        (None, Some(height), Some(ratio)) => (height * ratio, height),
        (Some(width), None, None) => (width, default),
        (None, Some(height), None) => (default, height),
        (None, None, Some(ratio)) if ratio >= 1.0 => (default, default / ratio),
        (None, None, Some(ratio)) => (default * ratio, default),
        (None, None, None) => {
            // A gradient has no intrinsic size; for a picture the absence is unproven.
            if !matches!(
                paint,
                sm::FillPaint::LinearGradient { .. }
                    | sm::FillPaint::RadialGradient { .. }
                    | sm::FillPaint::ConicGradient { .. }
                    | sm::FillPaint::MeshGradient { .. }
            ) {
                return Err("list marker image size is not proven".to_owned());
            }
            (default, default)
        }
    };
    Ok(size)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gradient() -> sm::FillPaint {
        sm::FillPaint::LinearGradient {
            angle: 90.0,
            corner: None,
            stops: Vec::new(),
            repeating: false,
            interpolation: None,
        }
    }

    #[test]
    fn a_gradient_takes_the_default_square_and_a_picture_its_own_size() {
        // Chrome: a gradient marker at Arial 20px (ascent 18) is 9px square.
        assert_eq!(
            concrete_size(&gradient(), Natural::default(), 9.0),
            Ok((9.0, 9.0))
        );
        let sized = Natural {
            width: Some(5.0),
            height: Some(4.0),
            ratio: None,
        };
        assert_eq!(concrete_size(&gradient(), sized, 9.0), Ok((5.0, 4.0)));
        let wide = Natural {
            ratio: Some(2.0),
            ..Natural::default()
        };
        assert_eq!(concrete_size(&gradient(), wide, 9.0), Ok((9.0, 4.5)));
        let picture = sm::FillPaint::Solid {
            color: "#000000".to_owned(),
        };
        assert!(concrete_size(&picture, Natural::default(), 9.0).is_err());
    }
}
