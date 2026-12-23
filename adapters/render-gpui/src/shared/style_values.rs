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

/// The border box of a laid-out box. Chrome keeps lengths in whole 1/64 px, rounded down,
/// and an edge halfway between two device pixels goes to the farther one; GPUI rounds such
/// an edge toward zero. An edge between pixels lies a hair further along, so that both choose
/// the same.
pub(super) fn frame(node: &BoxNode) -> Bounds<Pixels> {
    const HAIR: f64 = 1.0 / 1024.0;
    // The noise of sums and of `f32` lengths must not take a whole unit away.
    let units = |length: f64| ((length + HAIR / 4.0) * 64.0).floor() / 64.0;
    let placed = |at: f64| if at == at.floor() { at } else { at + HAIR };
    let side = |at: f64, length: f64| {
        let (at, length) = (units(at), units(length));
        let moved = placed(at);
        // The far edge of a box that starts on a whole pixel may lie between two.
        let length = if moved == at && length > 0.0 {
            placed(at + length) - at
        } else {
            length
        };
        (px(moved as f32), px(length as f32))
    };
    let (left, width) = side(node.x, node.width);
    let (top, height) = side(node.y, node.height);
    Bounds {
        origin: point(left, top),
        size: size(width, height),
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

#[cfg(test)]
mod tests {
    use super::frame;
    use dui_layout::BoxNode;

    #[test]
    fn an_edge_between_two_pixels_goes_where_chrome_puts_it() {
        let edges = |x: f64, width: f64| {
            let node: BoxNode = serde_json::from_value(serde_json::json!({
                "id": "b", "kind": "element", "x": x, "y": 0.0, "width": width, "height": 1.0,
            }))
            .expect("box");
            let frame = frame(&node);
            // As GPUI rounds: halves toward zero.
            [frame.left(), frame.right()].map(|edge| (f32::from(edge) - 0.5).ceil())
        };
        assert_eq!(edges(5.0, 10.0), [5.0, 15.0]);
        // Chrome draws a box at 5.5 from the pixel 6 on.
        assert_eq!(edges(5.5, 10.0), [6.0, 16.0]);
        // 5.2 and 20.3 are 5.1875 and 20.296875 in units of 1/64 px: together under 25.5.
        assert_eq!(edges(5.2, 20.3), [5.0, 25.0]);
    }
}
