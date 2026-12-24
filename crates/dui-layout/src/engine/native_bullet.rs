//! The marker of an item of a native text list. A web page's markers come with the model as
//! computed by its style engine; a toolkit's bullet is a shape with a size and a gap of its own
//! (`listMarkerSize`, `listMarkerGap`; Compose `Bullet`), in the font of its paragraph.

use super::style_values::keyword;
use crate::style::ComputedStyle;
use dui_core::source_model as sm;
use sm::StyleProperty as P;

/// The shape of the bullet and the character it stands for.
fn shape(style: &ComputedStyle) -> Option<(&'static str, &'static str)> {
    if keyword(&style.values, P::Display) != Some("list-item") {
        return None;
    }
    let own = |property| {
        style
            .values
            .get(&property)
            .is_some_and(|value| matches!(value, sm::StyleValue::Length { .. }))
    };
    if !own(P::ListMarkerSize) && !own(P::ListMarkerGap) {
        return None;
    }
    match keyword(&style.values, P::ListStyleType)? {
        "disc" => Some(("disc", "\u{2022} ")),
        "circle" => Some(("circle", "\u{25e6} ")),
        "square" => Some(("square", "\u{25aa} ")),
        _ => None,
    }
}

fn word(value: &str) -> sm::StyleValue {
    sm::StyleValue::Keyword {
        value: value.to_owned(),
    }
}

/// The font of the paragraph, whose size is `font_size` pixels.
fn font(style: &ComputedStyle, font_size: f64) -> sm::ListMarkerFontResolved {
    let own = |property, otherwise: &str| {
        style
            .values
            .get(&property)
            .cloned()
            .unwrap_or_else(|| word(otherwise))
    };
    sm::ListMarkerFontResolved {
        family: own(P::FontFamily, "sans-serif"),
        size: sm::StyleValue::Length {
            value: font_size,
            unit: sm::LengthUnit::Px,
        },
        weight: own(P::FontWeight, "normal"),
        style: own(P::FontStyle, "normal"),
        letter_spacing: own(P::LetterSpacing, "normal"),
        line_height: own(P::LineHeight, "normal"),
        white_space: word("pre"),
        text_transform: word("none"),
        variant_numeric: word("normal"),
    }
}

/// The item with the marker of its bullet, without its content, or `None` when it has none.
pub(super) fn with_marker(
    element: &sm::Element,
    style: &ComputedStyle,
    font_size: f64,
) -> Option<sm::Element> {
    if element.marker.is_some() {
        return None;
    }
    let (kind, text) = shape(style)?;
    let inside = keyword(&style.values, P::ListStylePosition) == Some("inside");
    let mut item = sm::Element::plain(
        element.id.clone(),
        &element.tag,
        Vec::new(),
        element.location.clone(),
    );
    item.marker = Some(Box::new(sm::ListMarker {
        position: if inside {
            sm::ListMarkerPosition::Inside
        } else {
            sm::ListMarkerPosition::Outside
        },
        content: sm::ListMarkerContent::Text {
            text: text.to_owned(),
            counter_style: Some(kind.to_owned()),
        },
        font: sm::ListMarkerFont::Resolved(Box::new(font(style, font_size))),
        color: None,
        location: element.location.clone(),
    }));
    Some(item)
}
