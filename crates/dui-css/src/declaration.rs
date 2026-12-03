//! CSS declaration-to-model mapping shared by stylesheet parsers.

use crate::value::{color, length, spacing, spacing_value};
use dui_core::source_model::{self as m, StyleProperty as P, StyleValue as V};

pub fn declaration(name: &str, raw: &str) -> Option<(Vec<P>, V)> {
    if let Some(mapped) = crate::value::flex_keyword(name, Some(raw), raw) {
        return Some(mapped);
    }
    let (props, value) = if let Some(prop) = crate::value::size_property(name) {
        (vec![prop], crate::value::size_value(prop, raw))
    } else if let Some(props) = spacing(name) {
        (props.to_vec(), spacing_value(name, raw))
    } else {
        match name {
            "font-weight" => (
                vec![P::FontWeight],
                raw.parse::<f64>()
                    .ok()
                    .filter(|v| (1.0..=1000.0).contains(v))
                    .map(|value| V::Number { value }),
            ),
            "order" => (
                vec![P::Order],
                raw.trim().parse::<i32>().ok().map(|n| V::Number {
                    value: f64::from(n),
                }),
            ),
            "letter-spacing" => (vec![P::LetterSpacing], crate::value::letter_spacing(raw)),
            "line-height" => (vec![P::LineHeight], crate::value::line_height(raw)),
            "gap" => (vec![P::Gap], crate::value::uniform_gap(raw)),
            "grid-column-start" => (
                vec![P::GridColumnStart],
                crate::value::grid_line_value(raw, false),
            ),
            "grid-column-end" => (
                vec![P::GridColumnEnd],
                crate::value::grid_line_value(raw, true),
            ),
            "grid-row-start" => (
                vec![P::GridRowStart],
                crate::value::grid_line_value(raw, false),
            ),
            "grid-row-end" => (
                vec![P::GridRowEnd],
                crate::value::grid_line_value(raw, true),
            ),
            "grid-template-rows" => (vec![P::GridTemplateRows], crate::value::grid_tracks(raw)),
            "color" => (vec![P::Color], color(raw)),
            "background-image" => (
                vec![P::FillLayers],
                crate::fill::parse_layers(raw).map(|layers| m::StyleValue::FillLayers { layers }),
            ),
            "background" => (
                vec![P::FillLayers],
                crate::fill::parse_shorthand(raw)
                    .map(|layers| m::StyleValue::FillLayers { layers }),
            ),
            "background-color" => (vec![P::Background], color(raw)),
            "border-color" => (vec![P::BorderColor], color(raw)),
            "flex-grow" => (vec![P::Grow], crate::value::grow_factor(raw)),
            "flex-shrink" => (vec![P::Shrink], crate::value::grow_factor(raw)),
            "translate" => (
                vec![P::Transform],
                crate::value::translate_value(raw, crate::value::numeric_length),
            ),
            "appearance" => (
                vec![P::Appearance],
                matches!(raw, "none" | "auto" | "textfield" | "menulist" | "button")
                    .then(|| V::Keyword { value: raw.into() }),
            ),
            "opacity" => (
                vec![P::Opacity],
                raw.parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite())
                    .map(|value| V::Number { value }),
            ),
            _ => {
                let props = match name {
                    "font-size" => vec![P::FontSize],
                    "border-radius" => vec![P::BorderRadius],
                    _ => return None,
                };
                let value = if raw == "0" {
                    Some(V::Length {
                        value: 0.,
                        unit: m::LengthUnit::Px,
                    })
                } else {
                    length(raw)
                };
                (props, value)
            }
        }
    };
    Some((
        props,
        value.unwrap_or_else(|| V::Unresolved {
            text: raw.into(),
            reason: "Unsupported CSS value".into(),
            refinement: None,
        }),
    ))
}
