//! Where a fill layer lies in its box: its lengths, positions, insets and painting area.

use crate::{RValue, RenderEnv, px_length_value};
use gpui::{Bounds, Pixels, point, px, size};
use serde_json::Value;
use std::collections::BTreeMap;

pub(crate) fn fill_length_px(value: Option<&Value>, axis: f32, env: &RenderEnv) -> f32 {
    value.map_or(0.0, |length| {
        crate::length_sum::terms(length)
            .iter()
            .map(|term| fill_term_px(term, axis, env))
            .sum()
    })
}

fn fill_term_px(value: &Value, axis: f32, env: &RenderEnv) -> f32 {
    let number = value.get("value").and_then(Value::as_f64).unwrap_or(0.0) as f32;
    match value.get("unit").and_then(Value::as_str).unwrap_or("px") {
        "px" | "dp" | "sp" => number,
        "percent" => number * axis / 100.0,
        "rem" => number * env.root_font_size,
        "em" => number * env.root_font_size,
        "vw" | "svw" | "lvw" | "dvw" => number * env.width / 100.0,
        "vh" | "svh" | "lvh" | "dvh" => number * env.height / 100.0,
        "vmin" => number * env.width.min(env.height) / 100.0,
        "vmax" => number * env.width.max(env.height) / 100.0,
        "pt" => number * 4.0 / 3.0,
        _ => number,
    }
}

pub(crate) fn fill_axis_position(
    axis: Option<&Value>,
    free: f32,
    axis_size: f32,
    env: &RenderEnv,
) -> f32 {
    let alignment = axis
        .and_then(|axis| axis.get("alignment"))
        .and_then(Value::as_f64)
        .unwrap_or(0.0) as f32;
    let offset = fill_length_px(axis.and_then(|axis| axis.get("offset")), axis_size, env);
    // A tile larger than its area overflows by the same fraction.
    free * alignment + offset
}

pub(crate) fn fill_insets_for_box(
    values: &BTreeMap<String, RValue>,
    box_kind: &str,
    horizontal: bool,
) -> (f32, f32) {
    let length_px = |name: &str| values.get(name).and_then(px_length_value).unwrap_or(0.0);
    // A side without a width of its own has the width of all four.
    let border = |name: &str| {
        if values.contains_key(name) {
            length_px(name)
        } else {
            length_px("borderWidth")
        }
    };
    let border_start = border(if horizontal {
        "borderLeftWidth"
    } else {
        "borderTopWidth"
    });
    let border_end = border(if horizontal {
        "borderRightWidth"
    } else {
        "borderBottomWidth"
    });
    let padding_start = length_px(if horizontal {
        "paddingStart"
    } else {
        "paddingTop"
    });
    let padding_end = length_px(if horizontal {
        "paddingEnd"
    } else {
        "paddingBottom"
    });

    match box_kind {
        "paddingBox" => (border_start, border_end),
        "contentBox" => (border_start + padding_start, border_end + padding_end),
        _ => (0.0, 0.0),
    }
}

pub(crate) fn fill_area(
    bounds: Bounds<Pixels>,
    values: &BTreeMap<String, RValue>,
    box_kind: Option<&Value>,
    fallback: &str,
) -> Bounds<Pixels> {
    let kind = box_kind.and_then(Value::as_str).unwrap_or(fallback);
    let (left, right) = fill_insets_for_box(values, kind, true);
    let (top, bottom) = fill_insets_for_box(values, kind, false);
    Bounds {
        origin: point(bounds.origin.x + px(left), bounds.origin.y + px(top)),
        size: size(
            (bounds.size.width - px(left + right)).max(px(0.0)),
            (bounds.size.height - px(top + bottom)).max(px(0.0)),
        ),
    }
}
