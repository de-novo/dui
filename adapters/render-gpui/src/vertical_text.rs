//! Text in a vertical line that is turned a quarter (CSS Writing Modes 4 §5.1), or squeezed
//! into the cell of text combined upright (§9.1).
//!
//! `dui-layout` gives a turned fragment its turned rectangle, the x of its baseline and the
//! direction of the turn. It is painted as the horizontal text it was laid out as, under a
//! quarter turn about the corner where the line starts on its over side, so glyphs,
//! decorations and shadows all turn together. Scaled and leaning glyphs are painted in
//! [`crate::squeezed`].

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
/// the transform, when the fragment is turned, or its glyphs are scaled or lean.
pub(crate) fn transformed(
    node: &BoxNode,
    fragment: &TextLineFragment,
    device: f32,
) -> Option<(TextLineFragment, BoxNode, BoxTransform)> {
    match fragment.turn {
        Some(turn) => {
            let (mut flat, mut pivot, transform) = unturned(node, fragment, turn);
            let down = onto_row(node, fragment, turn, device);
            pivot.y += down;
            flat.y += down;
            flat.baseline += down;
            Some((flat, pivot, transform))
        }
        None => crate::squeezed::flattened(node, fragment),
    }
}

/// How far a turned fragment moves down to where Chrome paints it, before the transforms
/// around it apply. A line that reads downwards moves with the start of its box to a whole
/// device row, and the runs after the first keep their distance to it. A run that reads
/// upwards has its own top on a whole row, so it starts at that row plus its length. The
/// glyphs then stand at quarters of a pixel along the line (measured with positions, sizes and
/// `letter-spacing` in steps of a sixteenth of a pixel).
fn onto_row(node: &BoxNode, fragment: &TextLineFragment, turn: GlyphTurn, device: f32) -> f64 {
    let at = match turn {
        GlyphTurn::Clockwise => node.y + node.border.top + node.padding.top,
        GlyphTurn::CounterClockwise => node.y + fragment.y,
    };
    f64::from(crate::shared::on_device_row(at as f32, device)) - at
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
pub(crate) fn about(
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
            glyphs: Vec::new(),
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

    /// Chrome: a block 0.3px lower keeps its line, and a run after another keeps its distance;
    /// a run that reads upwards starts at its rounded top plus its length.
    #[test]
    fn a_turned_line_starts_on_a_whole_row() {
        let node: BoxNode = serde_json::from_value(serde_json::json!({
            "id": "b", "kind": "element", "x": 0.0, "y": 0.3, "width": 30.0, "height": 120.0,
            "padding": {"left": 0.0, "top": 5.0, "right": 0.0, "bottom": 0.0}
        }))
        .expect("box");
        let run: TextLineFragment = serde_json::from_value(serde_json::json!({
            "line": 0, "text": "Ab", "x": 0.0, "y": 15.25, "width": 20.0, "height": 20.4,
            "baseline": 14.0, "style": dui_layout::TextStyle::default()
        }))
        .expect("run");
        let down = |turn, device| onto_row(&node, &run, turn, device);
        assert!((down(GlyphTurn::Clockwise, 1.0) + 0.3).abs() < 1e-6);
        assert!((down(GlyphTurn::Clockwise, 2.0) - 0.2).abs() < 1e-6);
        assert!((down(GlyphTurn::CounterClockwise, 1.0) - 0.45).abs() < 1e-6);
    }
}
