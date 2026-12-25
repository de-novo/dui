//! Reads keywords, numbers, colors and box edges for painting.

use dui_layout::{BoxNode, EdgeSizes, PixelSnapping};
use gpui::{Bounds, Edges, Hsla, Pixels, point, px, size};
use std::collections::BTreeMap;

/// `values` with every pixel length at the painted `scale`.
pub(super) fn at_scale(values: &Values, scale: f32) -> std::borrow::Cow<'_, Values> {
    if scale == 1.0 {
        return std::borrow::Cow::Borrowed(values);
    }
    let mut scaled = values.clone();
    for value in scaled.values_mut() {
        value.scale_pixels(scale);
    }
    std::borrow::Cow::Owned(scaled)
}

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

/// Less of a pixel than a color can show, and more than the noise of `f32` lengths.
pub(super) const HAIR: f64 = 1.0 / 1024.0;

/// The border box of a laid-out box. With `pixelSnapping: auto` its edges are Chrome's: Chrome
/// keeps lengths in whole 1/64 px, rounded down, and an edge halfway between two device pixels
/// goes to the farther one; GPUI rounds such an edge toward zero, as `half-down` asks. So a
/// box between pixels lies a hair further along, and both choose the same.
pub(super) fn frame(node: &BoxNode) -> Bounds<Pixels> {
    let chrome = match node.pixel_snapping {
        PixelSnapping::Auto
        | PixelSnapping::Round
        | PixelSnapping::RoundHalfDown
        | PixelSnapping::TextPoint
        | PixelSnapping::TextNearestPoint
        | PixelSnapping::TextPixel => true,
        PixelSnapping::HalfDown | PixelSnapping::None => false,
    };
    // The noise of sums and of `f32` lengths must not take a whole unit away.
    let units = |length: f64| ((length + HAIR / 4.0) * 64.0).floor() / 64.0;
    let placed = |at: f64| if at == at.floor() { at } else { at + HAIR };
    let side = |at: f64, length: f64| {
        if !chrome {
            return (px(at as f32), px(length as f32));
        }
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
    use dui_layout::{BoxNode, PixelSnapping};

    /// The device pixels at scale 1 on which the edges of a box go, as GPUI rounds: halves
    /// toward zero.
    fn edges(x: f64, width: f64, snapping: PixelSnapping) -> [f32; 2] {
        let mut node: BoxNode = serde_json::from_value(serde_json::json!({
            "id": "b", "kind": "element", "x": x, "y": 0.0, "width": width, "height": 1.0,
        }))
        .expect("box");
        node.pixel_snapping = snapping;
        let frame = frame(&node);
        [frame.left(), frame.right()].map(|edge| (f32::from(edge) - 0.5).ceil())
    }

    #[test]
    fn an_edge_between_two_pixels_goes_where_chrome_puts_it() {
        let edges = |x, width| edges(x, width, PixelSnapping::Auto);
        assert_eq!(edges(5.0, 10.0), [5.0, 15.0]);
        // Chrome draws a box at 5.5 from the pixel 6 on.
        assert_eq!(edges(5.5, 10.0), [6.0, 16.0]);
        // 5.2 and 20.3 are 5.1875 and 20.296875 in units of 1/64 px: together under 25.5.
        assert_eq!(edges(5.2, 20.3), [5.0, 25.0]);
    }

    #[test]
    fn a_half_goes_down_with_half_down() {
        let edges = |x, width| edges(x, width, PixelSnapping::HalfDown);
        assert_eq!(edges(5.0, 10.0), [5.0, 15.0]);
        assert_eq!(edges(5.5, 10.0), [5.0, 15.0]);
        assert_eq!(edges(5.5, 0.5), [5.0, 6.0]);
        // Only halves differ from the nearest pixel.
        assert_eq!(edges(5.6, 10.0), [6.0, 16.0]);
    }
}
