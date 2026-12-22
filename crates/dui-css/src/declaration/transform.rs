//! Transform properties.

use super::grid::numeric_or_calc_length;
use dui_core::source_model::{StyleProperty as P, StyleValue as V};

pub(super) fn declaration(name: &str, raw: &str) -> Option<(P, Option<V>)> {
    Some(match name {
        "translate" => (
            P::Transform,
            crate::value::translate_value(raw, numeric_or_calc_length),
        ),
        "rotate" => (P::Transform, crate::value::rotate_value(raw)),
        "scale" => (P::Transform, crate::value::scale_value(raw)),
        "transform" => (
            P::Transform,
            crate::value::transform_value(raw, numeric_or_calc_length),
        ),
        _ => return None,
    })
}
