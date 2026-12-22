//! Fill and stroke of vector content.

use dui_core::source_model::{StyleProperty as P, StyleValue as V};

pub(super) fn declaration(name: &str, raw: &str) -> Option<(P, Option<V>)> {
    Some(match name {
        "fill" => (P::FillPaint, Some(crate::paint::paint_value(raw))),
        "stroke" => (P::StrokePaint, Some(crate::paint::paint_value(raw))),
        "fill-opacity" => (P::FillOpacity, Some(crate::paint::paint_opacity_value(raw))),
        "stroke-opacity" => (
            P::StrokeOpacity,
            Some(crate::paint::paint_opacity_value(raw)),
        ),
        "stroke-width" => (
            P::StrokeWidth,
            Some(crate::paint::stroke_width_or_offset_value(raw, true)),
        ),
        "stroke-dashoffset" => (
            P::StrokeDashOffset,
            Some(crate::paint::stroke_width_or_offset_value(raw, false)),
        ),
        "stroke-linecap" => (
            P::StrokeLineCap,
            Some(crate::paint::stroke_linecap_value(raw)),
        ),
        "stroke-linejoin" => (
            P::StrokeLineJoin,
            Some(crate::paint::stroke_linejoin_value(raw)),
        ),
        "stroke-miterlimit" => (
            P::StrokeMiterlimit,
            Some(crate::paint::stroke_miterlimit_value(raw)),
        ),
        "stroke-dasharray" => (
            P::StrokeDashArray,
            Some(crate::paint::stroke_dasharray_value(raw)),
        ),
        _ => return None,
    })
}
