//! Parses one declaration of a style block into its model value.

use super::grid::{grid_template_value, grid_tracks};
use super::{
    background, columns, font_shaping, grid, layout, outline, scrollbar, shape, text,
    text_decoration, transform, vector_paint,
};
use crate::value::{length, spacing, spacing_value};
use dui_core::source_model::{LengthUnit, StyleProperty as P, StyleValue as V};

pub fn declaration(name: &str, raw: &str) -> Option<(Vec<P>, V)> {
    if let Some((property, value)) = crate::simple::declaration(name, raw) {
        return Some((vec![property], value));
    }
    if let Some(mapped) = crate::value::flex_keyword(name, Some(raw), raw) {
        return Some(mapped);
    }
    match name {
        "grid-template-columns" => return grid_template_value(raw),
        "grid-template-rows" => {
            return grid_tracks(raw).map(|value| (vec![P::GridTemplateRows], value));
        }
        _ => {}
    }
    let (props, value) = if let Some(prop) = crate::value::size_property(name) {
        (vec![prop], crate::value::size_value(prop, raw))
    } else if let Some(props) = spacing(name) {
        (props.to_vec(), spacing_value(name, raw))
    } else {
        let (property, value) = longhand(name, raw)?;
        (vec![property], value)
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

fn longhand(name: &str, raw: &str) -> Option<(P, Option<V>)> {
    grid::declaration(name, raw)
        .or_else(|| font_shaping::declaration(name, raw))
        .or_else(|| shape::declaration(name, raw))
        .or_else(|| vector_paint::declaration(name, raw))
        .or_else(|| text::declaration(name, raw))
        .or_else(|| columns::declaration(name, raw))
        .or_else(|| text_decoration::declaration(name, raw))
        .or_else(|| background::declaration(name, raw))
        .or_else(|| outline::declaration(name, raw))
        .or_else(|| transform::declaration(name, raw))
        .or_else(|| scrollbar::declaration(name, raw))
        .or_else(|| layout::declaration(name, raw))
        .or_else(|| {
            let property = match name {
                "font-size" => P::FontSize,
                "border-radius" => P::BorderRadius,
                _ => return None,
            };
            let value = if raw == "0" {
                Some(V::Length {
                    value: 0.,
                    unit: LengthUnit::Px,
                })
            } else {
                length(raw)
            };
            Some((property, value))
        })
}
