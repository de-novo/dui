//! Order, alignment, size and visibility of boxes.

use super::display::display_value;
use super::keyword::keyword_value;
use super::list_style_image::list_style_image_value;
use super::object_position::object_position_value;
use super::zoom::zoom_value;
use dui_core::source_model::{StyleProperty as P, StyleValue as V};

pub(super) fn declaration(name: &str, raw: &str) -> Option<(P, Option<V>)> {
    Some(match name {
        "order" => (
            P::Order,
            raw.trim().parse::<i32>().ok().map(|n| V::Number {
                value: f64::from(n),
            }),
        ),
        // A plain `0` is an integer here, not a length.
        "z-index" if raw.trim().parse::<i32>().is_ok() => (
            P::ZIndex,
            raw.trim().parse::<i32>().ok().map(|n| V::Number {
                value: f64::from(n),
            }),
        ),
        "isolation" => (
            P::Isolation,
            keyword_value(raw, &[("auto", "auto"), ("isolate", "isolate")]),
        ),
        "gap" => (P::Gap, crate::value::uniform_gap(raw)),
        "flex-grow" => (P::Grow, crate::value::grow_factor(raw)),
        "flex-shrink" => (P::Shrink, crate::value::grow_factor(raw)),
        "aspect-ratio" => (P::AspectRatio, crate::value::aspect_ratio(raw)),
        "field-sizing" => (
            P::FieldSizing,
            keyword_value(raw, &[("fixed", "fixed"), ("content", "content")]),
        ),
        "zoom" => (P::Zoom, Some(zoom_value(raw))),
        "object-fit" => (
            P::ReplacedContentFit,
            keyword_value(
                raw,
                &[
                    ("fill", "fill"),
                    ("contain", "contain"),
                    ("cover", "cover"),
                    ("none", "none"),
                    ("scale-down", "scale-down"),
                ],
            ),
        ),
        "object-position" => (P::ReplacedContentPosition, Some(object_position_value(raw))),
        "appearance" | "-webkit-appearance" => (
            P::Appearance,
            matches!(raw, "none" | "auto" | "textfield" | "menulist" | "button")
                .then(|| V::Keyword { value: raw.into() }),
        ),
        "display" => (P::Display, Some(display_value(raw))),
        "list-style-image" => (P::ListStyleImage, Some(list_style_image_value(raw))),
        "list-style-position" => (
            P::ListStylePosition,
            keyword_value(raw, &[("inside", "inside"), ("outside", "outside")]),
        ),
        "visibility" => {
            let lower = raw.trim().to_ascii_lowercase();
            (
                P::Visibility,
                matches!(lower.as_str(), "visible" | "hidden" | "collapse")
                    .then(|| V::Keyword { value: lower }),
            )
        }
        "table-layout" => (
            P::TableLayout,
            keyword_value(raw, &[("auto", "auto"), ("fixed", "fixed")]),
        ),
        "border-spacing" => (P::BorderSpacing, crate::value::border_spacing(raw)),
        "opacity" => (
            P::Opacity,
            raw.parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
                .map(|value| V::Number { value }),
        ),
        _ => return None,
    })
}
