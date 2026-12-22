//! The parts of a box that layout broke into fragments: an inline box over lines
//! (`inlineFragments`) and a block box over columns (`blockFragments`).
//!
//! CSS Fragmentation 3 §5.4 `box-decoration-break`: a cloned fragment is drawn as a whole
//! box of its own size. A sliced box is drawn as if it were not broken and then cut: its
//! fragments are laid end to end along the breaking axis, so a background or a gradient
//! runs on from one fragment into the next and only the box's real ends show their edges
//! and corners. Each part is that whole box, shifted so that its own piece lands on the
//! fragment, and clipped to the fragment.

use super::{Rect, frame};
use dui_layout::BoxNode;

/// The axis a box breaks along.
#[derive(Clone, Copy)]
enum Axis {
    /// Inline fragments, laid end to end horizontally.
    Inline,
    /// Block fragments, laid end to end vertically.
    Block,
}

/// The rectangles of the fragments relative to the box: x, y, width and height.
fn fragments(node: &BoxNode, axis: Axis) -> Vec<[f64; 4]> {
    match axis {
        Axis::Inline => node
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

/// The part of `node` drawn in fragment `index`, and the fragment it is clipped to.
fn part(node: &BoxNode, index: usize, axis: Axis, clone: bool) -> (BoxNode, Rect) {
    let mut part = BoxNode {
        children: Vec::new(),
        text_lines: Vec::new(),
        block_fragments: Vec::new(),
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
        Axis::Block => rect[3],
    };
    let before: f64 = rects[..index].iter().map(length).sum();
    let total: f64 = rects.iter().map(length).sum();
    match axis {
        Axis::Inline => (part.x, part.width) = (part.x - before, total),
        Axis::Block => (part.y, part.height) = (part.y - before, total),
    }
    (part, visible)
}

/// The part of an inline box on its `index`th line.
pub(super) fn inline_part(node: &BoxNode, index: usize, clone: bool) -> (BoxNode, Rect) {
    part(node, index, Axis::Inline, clone)
}

/// The part of a block box in its `index`th column.
pub(super) fn block_part(node: &BoxNode, index: usize, clone: bool) -> (BoxNode, Rect) {
    part(node, index, Axis::Block, clone)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::px;

    fn boxed(json: serde_json::Value) -> BoxNode {
        serde_json::from_value(json).expect("box")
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
                {"line": 0, "x": 50.0, "y": 0.0, "width": 40.0, "height": 20.0},
                {"line": 1, "x": 0.0, "y": 24.0, "width": 30.0, "height": 20.0}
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
}
