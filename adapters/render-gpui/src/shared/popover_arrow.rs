//! The arrow of a popover (`popoverArrowEdge`). dui-layout decides its edge, where it sits
//! along that edge and its size ([`dui_layout::PopoverArrow`]); the painter fills the
//! triangle outside the box in the box's background color, after the background.

use super::{
    borders::fill_polygons,
    style_values::{Values, color_value, with_opacity},
};
use crate::hsla;
use dui_layout::{ArrowEdge, BoxNode, PopoverArrow};
use gpui::{Pixels, Point, Window, point, px};

/// The corners of the arrow: the two ends of its base on the edge, then its tip.
pub(super) fn triangle(node: &BoxNode, arrow: &PopoverArrow) -> [(f64, f64); 3] {
    let half = arrow.base / 2.0;
    let (left, top) = (node.x, node.y);
    let (right, bottom) = (node.x + node.width, node.y + node.height);
    match arrow.edge {
        ArrowEdge::Top => {
            let x = left + arrow.center;
            [(x - half, top), (x + half, top), (x, top - arrow.height)]
        }
        ArrowEdge::Bottom => {
            let x = left + arrow.center;
            [
                (x + half, bottom),
                (x - half, bottom),
                (x, bottom + arrow.height),
            ]
        }
        ArrowEdge::Left => {
            let y = top + arrow.center;
            [(left, y + half), (left, y - half), (left - arrow.height, y)]
        }
        ArrowEdge::Right => {
            let y = top + arrow.center;
            [
                (right, y - half),
                (right, y + half),
                (right + arrow.height, y),
            ]
        }
    }
}

/// Fill the arrow of `node`, if it has one and a background color.
pub(super) fn paint(node: &BoxNode, values: &Values, opacity: f32, window: &mut Window) {
    let Some(arrow) = node.popover_arrow.as_ref() else {
        return;
    };
    let Some(color) =
        color_value(values, "backgroundColor").or_else(|| color_value(values, "background"))
    else {
        return;
    };
    let points: Vec<Point<Pixels>> = triangle(node, arrow)
        .iter()
        .map(|&(x, y)| point(px(x as f32), px(y as f32)))
        .collect();
    fill_polygons(&[points], with_opacity(hsla(color), opacity), window);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tip_stands_out_from_its_edge() {
        let mut node = serde_json::from_value::<BoxNode>(serde_json::json!({
            "id": "p", "kind": "element", "x": 100.0, "y": 200.0, "width": 200.0, "height": 100.0,
        }))
        .expect("box");
        let arrow = PopoverArrow {
            edge: ArrowEdge::Top,
            center: 50.0,
            base: 24.0,
            height: 12.0,
        };
        node.popover_arrow = Some(arrow);
        assert_eq!(
            triangle(&node, &arrow),
            [(138.0, 200.0), (162.0, 200.0), (150.0, 188.0)]
        );
        let right = PopoverArrow {
            edge: ArrowEdge::Right,
            ..arrow
        };
        assert_eq!(triangle(&node, &right)[2], (312.0, 250.0));
    }
}
