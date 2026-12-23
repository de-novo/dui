//! Text squeezed into the cell of text combined upright (CSS Writing Modes 4 §9.1).
//!
//! `dui-layout` gives the fragment its squeezed rectangle and puts the scale in `squeeze`.
//! The fragment is painted as the text at its natural width under the scale about the start
//! of its baseline, so glyphs, decorations and shadows are squeezed together.

use dui_layout::transform::{self as t, BoxTransform};
use dui_layout::{BoxNode, TextLineFragment};

/// The fragment at its natural width, the point of the box on its baseline it is drawn about
/// and the transform, when it is squeezed.
pub(crate) fn flattened(
    node: &BoxNode,
    fragment: &TextLineFragment,
) -> Option<(TextLineFragment, BoxNode, BoxTransform)> {
    let scale = fragment
        .squeeze
        .filter(|scale| *scale > 0.0 && *scale != 1.0)?;
    let mut flat = fragment.clone();
    flat.squeeze = None;
    flat.width = fragment.width / scale;
    let mut local = t::IDENTITY;
    local[0][0] = scale;
    let at = (flat.x, flat.baseline);
    Some(crate::vertical_text::about(node, at, local, flat))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_squeezed_fragment_is_its_natural_width_scaled_about_the_start_of_its_baseline() {
        let fragment = |squeeze| TextLineFragment {
            line: 0,
            text: "a b".to_string(),
            node_id: None,
            list_marker: false,
            right_to_left: false,
            marker_symbol: None,
            turn: None,
            squeeze,
            glyphs: Vec::new(),
            x: 2.0,
            y: 3.0,
            width: 11.0,
            height: 20.0,
            baseline: 17.0,
            style: dui_layout::TextStyle::default(),
        };
        let node: BoxNode = serde_json::from_value(serde_json::json!({
            "id": "c", "kind": "element", "x": 30.0, "y": 40.0, "width": 22.0, "height": 20.0
        }))
        .expect("box");
        let (flat, pivot, transform) = flattened(&node, &fragment(Some(0.5))).expect("squeezed");
        assert_eq!((flat.x, flat.width, flat.squeeze), (2.0, 22.0, None));
        assert_eq!((pivot.x, pivot.y), (32.0, 57.0));
        assert_eq!(transform.local[0][0], 0.5);
        assert!(flattened(&node, &fragment(None)).is_none());
        assert!(flattened(&node, &fragment(Some(1.0))).is_none());
    }
}
