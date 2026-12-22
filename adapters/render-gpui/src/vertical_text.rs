//! Text in a vertical line that is turned a quarter (CSS Writing Modes 4 §5.1), or squeezed
//! into the cell of text combined upright (§9.1).
//!
//! `dui-layout` gives a turned fragment its turned rectangle, the x of its baseline and the
//! direction of the turn. It is painted as the horizontal text it was laid out as, under a
//! quarter turn about the corner where the line starts on its over side, so glyphs,
//! decorations and shadows all turn together. A squeezed fragment is painted at its natural
//! width under a horizontal scale about its left edge.

use dui_layout::transform::{self as t, BoxTransform, Matrix4};
use dui_layout::{BoxNode, GlyphTurn, TextLineFragment};

const CLOCKWISE: Matrix4 = [
    [0.0, -1.0, 0.0, 0.0],
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

const COUNTER_CLOCKWISE: Matrix4 = [
    [0.0, 1.0, 0.0, 0.0],
    [-1.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

/// The fragment as plain horizontal text, the point of the box it is transformed about and
/// the transform, when the fragment is turned or squeezed.
pub(crate) fn transformed(
    node: &BoxNode,
    fragment: &TextLineFragment,
) -> Option<(TextLineFragment, BoxNode, BoxTransform)> {
    match (fragment.turn, fragment.squeeze) {
        (Some(turn), _) => Some(unturned(node, fragment, turn)),
        (None, Some(squeeze)) if squeeze > 0.0 => Some(unsqueezed(node, fragment, squeeze)),
        (None, Some(_) | None) => None,
    }
}

/// The fragment at its natural width, scaled by `squeeze` about its left edge.
fn unsqueezed(
    node: &BoxNode,
    fragment: &TextLineFragment,
    squeeze: f64,
) -> (TextLineFragment, BoxNode, BoxTransform) {
    let mut flat = fragment.clone();
    flat.squeeze = None;
    flat.width = fragment.width / squeeze;
    let mut local = t::IDENTITY;
    local[0][0] = squeeze;
    about(node, (flat.x, flat.y), local, flat)
}

/// The fragment as horizontal text, and the point of the box it turns about with the
/// transform that turns it there.
fn unturned(
    node: &BoxNode,
    fragment: &TextLineFragment,
    turn: GlyphTurn,
) -> (TextLineFragment, BoxNode, BoxTransform) {
    let mut flat = fragment.clone();
    flat.turn = None;
    flat.width = fragment.height;
    flat.height = fragment.width;
    let local = match turn {
        GlyphTurn::Clockwise => {
            // The over side faces right: the line starts at the top right corner.
            flat.x = fragment.x + fragment.width;
            flat.y = fragment.y;
            flat.baseline = flat.y + (fragment.x + fragment.width - fragment.baseline);
            CLOCKWISE
        }
        GlyphTurn::CounterClockwise => {
            // The over side faces left: the line starts at the bottom left corner.
            flat.x = fragment.x;
            flat.y = fragment.y + fragment.height;
            flat.baseline = flat.y + (fragment.baseline - fragment.x);
            COUNTER_CLOCKWISE
        }
    };
    let at = (flat.x, flat.y);
    about(node, at, local, flat)
}

/// `local` about the point `(x, y)` of the box, with the flat fragment painted under it.
fn about(
    node: &BoxNode,
    (x, y): (f64, f64),
    local: Matrix4,
    flat: TextLineFragment,
) -> (TextLineFragment, BoxNode, BoxTransform) {
    let mut pivot = node.clone();
    pivot.x = node.x + x;
    pivot.y = node.y + y;
    pivot.children.clear();
    pivot.text_lines.clear();
    let transform = BoxTransform {
        local,
        shares_depth: false,
        back_face_hidden: false,
        page: t::plane(&local),
        page_depth: local,
        depth_order: Vec::new(),
        depth_clips: Vec::new(),
    };
    (flat, pivot, transform)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turned_fragment_is_its_horizontal_line_about_the_start_of_its_over_side() {
        let node: BoxNode = serde_json::from_value(serde_json::json!({
            "id": "b", "kind": "element", "x": 30.0, "y": 0.0, "width": 30.0, "height": 120.0
        }))
        .expect("box");
        let fragment = TextLineFragment {
            line: 0,
            text: "Ab".to_string(),
            node_id: None,
            list_marker: false,
            right_to_left: false,
            marker_symbol: None,
            turn: Some(GlyphTurn::Clockwise),
            squeeze: None,
            x: 10.0,
            y: 6.0,
            width: 20.0,
            height: 40.0,
            baseline: 14.0,
            style: dui_layout::TextStyle::default(),
        };
        let (flat, pivot, _) = unturned(&node, &fragment, GlyphTurn::Clockwise);
        assert_eq!(
            (flat.x, flat.y, flat.width, flat.height),
            (30.0, 6.0, 40.0, 20.0)
        );
        // The baseline is 16 from the right edge of the line.
        assert_eq!(flat.baseline, 22.0);
        assert_eq!((pivot.x, pivot.y), (60.0, 6.0));
    }

    #[test]
    fn a_squeezed_fragment_is_its_natural_width_scaled_about_its_left_edge() {
        let node: BoxNode = serde_json::from_value(serde_json::json!({
            "id": "c", "kind": "element", "x": 30.0, "y": 40.0, "width": 22.0, "height": 20.0
        }))
        .expect("box");
        let fragment = TextLineFragment {
            line: 0,
            text: "a b".to_string(),
            node_id: None,
            list_marker: false,
            right_to_left: false,
            marker_symbol: None,
            turn: None,
            squeeze: Some(0.5),
            x: 2.0,
            y: 3.0,
            width: 11.0,
            height: 20.0,
            baseline: 17.0,
            style: dui_layout::TextStyle::default(),
        };
        let (flat, pivot, transform) = transformed(&node, &fragment).expect("squeezed");
        assert_eq!((flat.x, flat.width, flat.squeeze), (2.0, 22.0, None));
        assert_eq!((pivot.x, pivot.y), (32.0, 43.0));
        assert_eq!(transform.local[0][0], 0.5);
    }
}
