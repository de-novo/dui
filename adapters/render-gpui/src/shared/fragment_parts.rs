//! The parts of a box that layout broke into fragments: an inline box over lines
//! (`inlineFragments`) and a block box over columns (`blockFragments`).
//!
//! CSS Fragmentation 3 §5.4 `box-decoration-break`: a cloned fragment is drawn as a whole
//! box of its own size. A sliced box is drawn as if it were not broken and then cut: its
//! fragments are laid end to end along the breaking axis, so a background or a gradient
//! runs on from one fragment into the next and only the box's real ends show their edges
//! and corners. Each part is that whole box, shifted so that its own piece lands on the
//! fragment, and clipped to the fragment.

use super::style_values::{Rect, frame};
use dui_layout::{BoxNode, InlineBoxFragment};
use gpui::{Bounds, point};
use std::borrow::Cow;

/// The axis a box breaks along.
#[derive(Clone, Copy)]
enum Axis {
    /// Inline fragments, laid end to end horizontally.
    Inline,
    /// The inline fragments of a vertical line, laid end to end vertically.
    InlineDown,
    /// Block fragments, laid end to end vertically.
    Block,
}

/// The rectangles of the fragments relative to the box: x, y, width and height.
fn fragments(node: &BoxNode, axis: Axis) -> Vec<[f64; 4]> {
    match axis {
        Axis::Inline | Axis::InlineDown => node
            .inline_fragments
            .iter()
            .map(|f| [f.x, f.y, f.width, f.height])
            .collect(),
        Axis::Block => node
            .block_fragments
            .iter()
            .map(|f| [f.x, f.y, f.width, f.height])
            .collect(),
    }
}

/// The box an outline goes around. Chrome 159 draws none around the parts of an inline box
/// that have no size, which stand on lines without content.
pub(super) fn outlined(node: &BoxNode) -> Option<Cow<'_, BoxNode>> {
    let empty = |part: &&InlineBoxFragment| part.width <= 0.0 && part.height <= 0.0;
    if !node.inline_fragments.iter().any(|part| empty(&part)) {
        return Some(Cow::Borrowed(node));
    }
    let [left, top, right, bottom] = node
        .inline_fragments
        .iter()
        .filter(|part| !empty(part))
        .map(|part| [part.x, part.y, part.x + part.width, part.y + part.height])
        .reduce(|a, b| {
            [
                a[0].min(b[0]),
                a[1].min(b[1]),
                a[2].max(b[2]),
                a[3].max(b[3]),
            ]
        })?;
    let mut around = node.clone();
    (around.x, around.y) = (node.x + left, node.y + top);
    (around.width, around.height) = (right - left, bottom - top);
    Some(Cow::Owned(around))
}

/// Whether the fragment `other` is laid before the fragment `index`. The lines of an inline
/// box that reads from right to left follow each other to the left, and those of a line that
/// reads upwards to the top; the parts of one line always go from left to right.
fn comes_before(node: &BoxNode, axis: Axis, other: usize, index: usize) -> bool {
    let parts = &node.inline_fragments;
    let cut = |part: &InlineBoxFragment| match axis {
        Axis::Inline => part.cut_left,
        Axis::InlineDown => part.cut_top,
        Axis::Block => true,
    };
    match (parts.first(), parts.last()) {
        (Some(first), Some(last))
            if parts[other].line != parts[index].line
                // The start edge is on the first line, at its right end.
                && parts
                    .iter()
                    .any(|part| part.line == last.line && last.line != first.line && !cut(part)) =>
        {
            other > index
        }
        _ => other < index,
    }
}

/// The part of `node` drawn in fragment `index`, and the fragment it is clipped to.
fn part(node: &BoxNode, index: usize, axis: Axis, clone: bool) -> (BoxNode, Rect) {
    let mut part = BoxNode {
        children: Vec::new(),
        text_lines: Vec::new(),
        block_fragments: Vec::new(),
        edge_fade: None,
        edge_cutout: None,
        ..node.clone()
    };
    let rects = fragments(node, axis);
    let Some(&[x, y, width, height]) = rects.get(index) else {
        let visible = frame(&part);
        return (part, visible);
    };
    (part.x, part.y, part.width, part.height) = (node.x + x, node.y + y, width, height);
    let visible = frame(&part);
    if clone {
        return (part, visible);
    }
    let length = |rect: &[f64; 4]| match axis {
        Axis::Inline => rect[2],
        Axis::InlineDown | Axis::Block => rect[3],
    };
    let before: f64 = rects
        .iter()
        .enumerate()
        .filter(|&(other, _)| comes_before(node, axis, other, index))
        .map(|(_, rect)| length(rect))
        .sum();
    let total: f64 = rects.iter().map(length).sum();
    match axis {
        Axis::Inline => (part.x, part.width) = (part.x - before, total),
        Axis::InlineDown | Axis::Block => (part.y, part.height) = (part.y - before, total),
    }
    (part, visible)
}

/// The part of an inline box on its `index`th line.
pub(super) fn inline_part(node: &BoxNode, index: usize, clone: bool) -> (BoxNode, Rect) {
    let down = |part: &InlineBoxFragment| part.cut_top || part.cut_bottom;
    let axis = if node.inline_fragments.iter().any(down) {
        Axis::InlineDown
    } else {
        Axis::Inline
    };
    part(node, index, axis, clone)
}

/// The clip of one part of a sliced inline box: only the ends where the box goes on in
/// another part are cut, at the edges of the part that is `visible`. Like Chrome, a cut
/// lands on the nearest device pixel (`device` pixels per CSS px), so the next part's edge
/// does not show in a pixel the fragment only touches.
pub(super) fn inline_clip(
    fragment: &InlineBoxFragment,
    visible: Rect,
    mask: Rect,
    device: f32,
) -> Rect {
    let snap = |at: gpui::Pixels| gpui::px((f32::from(at) * device).round() / device);
    let side = |cut: bool, at: gpui::Pixels, open: gpui::Pixels| if cut { snap(at) } else { open };
    let left = side(fragment.cut_left, visible.left(), mask.left());
    let right = side(fragment.cut_right, visible.right(), mask.right());
    let top = side(fragment.cut_top, visible.top(), mask.top());
    let bottom = side(fragment.cut_bottom, visible.bottom(), mask.bottom());
    Bounds::from_corners(point(left, top), point(right.max(left), bottom.max(top)))
}

/// The part of a block box in its `index`th column.
pub(super) fn block_part(node: &BoxNode, index: usize, clone: bool) -> (BoxNode, Rect) {
    part(node, index, Axis::Block, clone)
}

/// Where the background of a block box is drawn: per column fragment, the fragment and the
/// area of the part drawn in it; the box's frame when it is not split.
pub(super) fn background_areas(
    node: &BoxNode,
    values: &super::style_values::Values,
) -> Vec<(Rect, Rect)> {
    if node.block_fragments.is_empty() {
        return vec![(frame(node), frame(node))];
    }
    let clone = super::style_values::keyword(values, "boxDecorationBreak") == Some("clone");
    (0..node.block_fragments.len())
        .map(|index| {
            let (part, visible) = block_part(node, index, clone);
            (visible, frame(&part))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::px;

    fn boxed(json: serde_json::Value) -> BoxNode {
        serde_json::from_value(json).expect("box")
    }

    /// Chrome 159: `<span style="outline: 4px solid">` around a block has no outline, and with
    /// text before the block one around the text alone.
    #[test]
    fn an_outline_leaves_out_parts_without_a_size() {
        let around = |parts: serde_json::Value| {
            let node = boxed(serde_json::json!({
                "id": "s", "kind": "element", "x": 20.0, "y": 10.0, "width": 60.0,
                "height": 40.0, "children": [], "inlineFragments": parts
            }));
            super::outlined(&node).map(|node| (node.x, node.y, node.width, node.height))
        };
        let part = |line: usize, y: f64, width: f64, height: f64| serde_json::json!({"line": line, "x": 0.0, "y": y, "width": width, "height": height});
        let empty = part(1, 40.0, 0.0, 0.0);
        assert_eq!(around(serde_json::json!([empty])), None);
        assert_eq!(
            around(serde_json::json!([part(0, 0.0, 9.0, 20.0), empty])),
            Some((20.0, 10.0, 9.0, 20.0))
        );
        assert_eq!(
            around(serde_json::json!([
                part(0, 0.0, 9.0, 20.0),
                part(1, 20.0, 60.0, 20.0)
            ])),
            Some((20.0, 10.0, 60.0, 40.0))
        );
    }

    #[test]
    fn a_sliced_inline_box_runs_on_from_line_to_line() {
        // Chrome 160 paints the gradient of a sliced span over its fragments laid end to
        // end: 255 to 201 red on the first line, 199 to 136 on the second
        // (picture style.boxDecorationBreak--slice-gradient).
        let node = boxed(serde_json::json!({
            "id": "a", "kind": "element", "x": 10.0, "y": 20.0, "width": 90.0, "height": 44.0,
            "border": {"left": 1.0, "top": 1.0, "right": 1.0, "bottom": 1.0}, "children": [],
            "inlineFragments": [
                {"line": 0, "x": 50.0, "y": 0.0, "width": 40.0, "height": 20.0, "cutRight": true},
                {"line": 1, "x": 0.0, "y": 24.0, "width": 30.0, "height": 20.0, "cutLeft": true}
            ]
        }));
        let (first, visible) = inline_part(&node, 0, false);
        assert_eq!((first.x, first.width), (60.0, 70.0));
        assert_eq!((visible.left(), visible.right()), (px(60.0), px(100.0)));
        let (second, visible) = inline_part(&node, 1, false);
        assert_eq!((second.x, second.width), (-30.0, 70.0));
        assert_eq!((visible.left(), visible.right()), (px(10.0), px(40.0)));
        let (second, _) = inline_part(&node, 1, true);
        assert_eq!((second.x, second.y, second.width), (10.0, 44.0, 30.0));
    }

    #[test]
    fn a_right_to_left_inline_box_runs_on_to_the_left() {
        let node = boxed(serde_json::json!({
            "id": "a", "kind": "element", "x": 10.0, "y": 20.0, "width": 90.0, "height": 44.0,
            "children": [],
            "inlineFragments": [
                {"line": 0, "x": 0.0, "y": 0.0, "width": 40.0, "height": 20.0, "cutLeft": true},
                {"line": 1, "x": 60.0, "y": 24.0, "width": 30.0, "height": 20.0, "cutRight": true}
            ]
        }));
        // The first line holds the right 40px of the 70px, the second the left 30px.
        let (first, _) = inline_part(&node, 0, false);
        assert_eq!((first.x, first.width), (-20.0, 70.0));
        let (second, visible) = inline_part(&node, 1, false);
        assert_eq!((second.x, second.width), (70.0, 70.0));
        let mask = gpui::Bounds::from_corners(point(px(0.0), px(0.0)), point(px(200.0), px(99.0)));
        let clip = inline_clip(&node.inline_fragments[1], visible, mask, 1.0);
        assert_eq!((clip.left(), clip.right()), (px(0.0), px(100.0)));
    }

    #[test]
    fn an_inline_box_of_vertical_lines_runs_on_down_or_up() {
        let node = |first: &str, second: &str| {
            boxed(serde_json::json!({
                "id": "a", "kind": "element", "x": 10.0, "y": 20.0, "width": 80.0,
                "height": 90.0, "children": [],
                "inlineFragments": [
                    {"line": 0, "x": 40.0, "y": 50.0, "width": 20.0, "height": 40.0, first: true},
                    {"line": 1, "x": 0.0, "y": 0.0, "width": 20.0, "height": 30.0, second: true}
                ]
            }))
        };
        let down = node("cutBottom", "cutTop");
        let place = |node: &BoxNode, index| {
            let (part, _) = inline_part(node, index, false);
            (part.x, part.y, part.width, part.height)
        };
        assert_eq!(place(&down, 0), (50.0, 70.0, 20.0, 70.0));
        assert_eq!(place(&down, 1), (10.0, -20.0, 20.0, 70.0));
        let (_, visible) = inline_part(&down, 1, false);
        let mask = gpui::Bounds::from_corners(point(px(0.0), px(0.0)), point(px(200.0), px(200.0)));
        let clip = inline_clip(&down.inline_fragments[1], visible, mask, 1.0);
        assert_eq!((clip.top(), clip.bottom()), (px(20.0), px(200.0)));
        // A line that reads upwards has the start of the box at the bottom.
        let up = node("cutTop", "cutBottom");
        assert_eq!(place(&up, 0), (50.0, 40.0, 20.0, 70.0));
        assert_eq!(place(&up, 1), (10.0, 20.0, 20.0, 70.0));
    }

    #[test]
    fn a_block_split_over_columns_is_sliced_or_cloned_per_fragment() {
        let node = boxed(serde_json::json!({
            "id": "p", "kind": "element", "x": 0.0, "y": 0.0, "width": 210.0, "height": 60.0,
            "border": {"left": 2.0, "top": 2.0, "right": 2.0, "bottom": 2.0}, "children": [],
            "blockFragments": [
                {"x": 0.0, "y": 0.0, "width": 100.0, "height": 60.0},
                {"x": 110.0, "y": 0.0, "width": 100.0, "height": 47.0}
            ]
        }));
        // Sliced: the first part runs on past the column end, the second starts above it.
        let (first, visible) = block_part(&node, 0, false);
        assert_eq!((first.y, first.height), (0.0, 107.0));
        assert_eq!((visible.top(), visible.bottom()), (px(0.0), px(60.0)));
        let (second, visible) = block_part(&node, 1, false);
        assert_eq!((second.x, second.y, second.height), (110.0, -60.0, 107.0));
        assert_eq!((visible.top(), visible.bottom()), (px(0.0), px(47.0)));
        // Cloned: every part is a whole box.
        let (second, _) = block_part(&node, 1, true);
        assert_eq!((second.x, second.y, second.height), (110.0, 0.0, 47.0));
    }

    #[test]
    fn text_clipped_backgrounds_take_the_area_of_the_column_their_line_is_in() {
        let node = boxed(serde_json::json!({
            "id": "p", "kind": "element", "x": 0.0, "y": 0.0, "width": 210.0, "height": 60.0,
            "children": [],
            "blockFragments": [
                {"x": 0.0, "y": 0.0, "width": 100.0, "height": 60.0},
                {"x": 110.0, "y": 0.0, "width": 100.0, "height": 40.0}
            ]
        }));
        let areas = background_areas(&node, &crate::shared::style_values::Values::new());
        let spans: Vec<_> = areas
            .iter()
            .map(|(fragment, area)| (fragment.left(), area.top(), area.size.height))
            .collect();
        // The gradient of a sliced box runs on into the second column, 60px down its 100px.
        assert_eq!(
            spans,
            [
                (px(0.0), px(0.0), px(100.0)),
                (px(110.0), px(-60.0), px(100.0))
            ]
        );
        let whole = boxed(serde_json::json!({
            "id": "q", "kind": "element", "x": 5.0, "y": 6.0, "width": 7.0, "height": 8.0,
            "children": []
        }));
        let areas = background_areas(&whole, &crate::shared::style_values::Values::new());
        assert_eq!(areas.len(), 1);
        assert_eq!(areas[0].0, areas[0].1);
    }
}
