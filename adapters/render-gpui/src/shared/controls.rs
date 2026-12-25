//! The parts of form controls that the box painter leaves to the control painter.

use super::style_values::{Values, color_value, keyword};
use crate::literal_prop;
use serde_json::Value;

pub(super) const CONTROL_BOX_PROPERTIES: &[&str] = &[
    "background",
    "backgroundColor",
    "fillLayers",
    "borderColor",
    "borderStyle",
    "borderWidth",
    "borderTopColor",
    "borderTopStyle",
    "borderTopWidth",
    "borderRightColor",
    "borderRightStyle",
    "borderRightWidth",
    "borderBottomColor",
    "borderBottomStyle",
    "borderBottomWidth",
    "borderLeftColor",
    "borderLeftStyle",
    "borderLeftWidth",
    "borderRadius",
    "borderTopLeftRadius",
    "borderTopRightRadius",
    "borderBottomLeftRadius",
    "borderBottomRightRadius",
    "boxShadow",
];

pub(super) fn is_control_tag(tag: &str) -> bool {
    matches!(
        tag,
        "button" | "input" | "select" | "textarea" | "meter" | "progress" | "datalist"
    )
}

/// Whether a control draws its text itself. The content of a button is made of boxes.
pub(super) fn is_field_tag(tag: &str) -> bool {
    is_control_tag(tag) && tag != "button"
}

pub(super) fn select_is_closed(node: &Value) -> bool {
    if node.get("tag").and_then(Value::as_str) != Some("select") {
        return false;
    }
    let multiple = matches!(literal_prop(node, "multiple"), Some(Value::Bool(true)));
    let size = literal_prop(node, "size")
        .and_then(|value| match value {
            Value::Number(number) => number.as_f64(),
            Value::String(text) => text.parse::<f64>().ok(),
            Value::Null | Value::Bool(_) | Value::Array(_) | Value::Object(_) => None,
        })
        .unwrap_or(1.0);
    !multiple && size <= 1.0
}

/// A control part colour, or `None` for `auto`, which keeps the painter's own chrome colour
/// (CSS Basic User Interface 4 §6.1 `accent-color`).
pub(super) fn control_part_color(values: &Values, name: &str) -> Option<u32> {
    if keyword(values, name) == Some("currentcolor") {
        return color_value(values, "color");
    }
    color_value(values, name)
}
