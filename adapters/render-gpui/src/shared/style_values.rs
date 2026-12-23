//! Reads keywords, numbers, colors and box edges for painting.

use dui_layout::{BoxNode, EdgeSizes};
use gpui::{Bounds, Edges, Hsla, Pixels, point, px, size};
use std::collections::BTreeMap;

pub(super) fn keyword<'a>(
    values: &'a BTreeMap<String, crate::RValue>,
    name: &str,
) -> Option<&'a str> {
    match values.get(name) {
        Some(crate::RValue::Keyword(value)) => Some(value.as_str()),
        _ => None,
    }
}

pub(super) fn number(values: &BTreeMap<String, crate::RValue>, name: &str) -> Option<f64> {
    match values.get(name) {
        Some(crate::RValue::Number(value)) => Some(*value),
        _ => None,
    }
}

pub(super) fn length_px_value(values: &BTreeMap<String, crate::RValue>, name: &str) -> Option<f32> {
    crate::px_length_value(values.get(name)?)
}

pub(super) fn color_value(values: &BTreeMap<String, crate::RValue>, name: &str) -> Option<u32> {
    match values.get(name) {
        Some(crate::RValue::Color(color)) => Some(*color),
        _ => None,
    }
}

pub(super) fn frame(node: &BoxNode) -> Bounds<Pixels> {
    Bounds {
        origin: point(px(node.x as f32), px(node.y as f32)),
        size: size(px(node.width as f32), px(node.height as f32)),
    }
}

pub(super) fn with_opacity(color: Hsla, opacity: f32) -> Hsla {
    if opacity >= 1.0 {
        color
    } else {
        color.opacity(opacity)
    }
}

pub(super) type Values = BTreeMap<String, crate::RValue>;
pub(super) type Rect = Bounds<Pixels>;

pub(super) fn edges(e: EdgeSizes) -> Edges<Pixels> {
    Edges {
        top: px(e.top as f32),
        right: px(e.right as f32),
        bottom: px(e.bottom as f32),
        left: px(e.left as f32),
    }
}
