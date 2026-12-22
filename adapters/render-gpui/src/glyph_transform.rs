//! Glyphs drawn at a horizontal scale or leaning about their baseline: text squeezed into the
//! cell of text combined upright (CSS Writing Modes 4 §9.1), and the horizontal text scale and
//! skew of native text (`glyphScaleX`, `glyphSkewX`).
//!
//! `dui-layout` gives a scaled fragment its scaled rectangle and puts the scale in `squeeze`,
//! and keeps the lean in the fragment's font. The fragment is painted as the text at its
//! natural width under the scale and lean about the start of its baseline, so glyphs,
//! decorations and shadows transform together.

use dui_layout::transform::{self as t, BoxTransform};
use dui_layout::{BoxNode, TextLineFragment};

/// The fragment at its natural width, the point of the box on its baseline it is drawn about
/// and the transform, when its glyphs are scaled or lean.
pub(crate) fn flattened(
    node: &BoxNode,
    fragment: &TextLineFragment,
) -> Option<(TextLineFragment, BoxNode, BoxTransform)> {
    let scale = fragment
        .squeeze
        .filter(|scale| *scale > 0.0 && *scale != 1.0);
    let skew = fragment
        .style
        .font
        .glyph_transform
        .map(|glyphs| glyphs.skew)
        .filter(|skew| skew.is_finite() && *skew != 0.0);
    if scale.is_none() && skew.is_none() {
        return None;
    }
    let mut flat = fragment.clone();
    flat.squeeze = None;
    flat.style.font.glyph_transform = None;
    let scale = scale.unwrap_or(1.0);
    flat.width = fragment.width / scale;
    let mut local = t::IDENTITY;
    local[0][0] = scale;
    // Above the baseline y is negative, so a positive lean moves the top toward the end.
    local[0][1] = -skew.unwrap_or(0.0);
    Some(crate::vertical_text::about(
        node,
        (flat.x, flat.baseline),
        local,
        flat,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fragment(squeeze: Option<f64>, skew: Option<f64>) -> TextLineFragment {
        let mut style = dui_layout::TextStyle::default();
        style.font.glyph_transform = skew.map(|skew| dui_layout::GlyphTransform {
            scale: squeeze.unwrap_or(1.0),
            skew,
        });
        TextLineFragment {
            line: 0,
            text: "a b".to_string(),
            node_id: None,
            list_marker: false,
            right_to_left: false,
            marker_symbol: None,
            turn: None,
            squeeze,
            x: 2.0,
            y: 3.0,
            width: 11.0,
            height: 20.0,
            baseline: 17.0,
            style,
        }
    }

    fn node() -> BoxNode {
        serde_json::from_value(serde_json::json!({
            "id": "c", "kind": "element", "x": 30.0, "y": 40.0, "width": 22.0, "height": 20.0
        }))
        .expect("box")
    }

    #[test]
    fn a_scaled_fragment_is_its_natural_width_scaled_about_the_start_of_its_baseline() {
        let (flat, pivot, transform) =
            flattened(&node(), &fragment(Some(0.5), None)).expect("scaled");
        assert_eq!((flat.x, flat.width, flat.squeeze), (2.0, 22.0, None));
        assert_eq!((pivot.x, pivot.y), (32.0, 57.0));
        assert_eq!((transform.local[0][0], transform.local[0][1]), (0.5, 0.0));
    }

    #[test]
    fn a_leaning_fragment_keeps_its_width_and_leans_toward_the_line_end() {
        let (flat, _, transform) =
            flattened(&node(), &fragment(None, Some(0.25))).expect("leaning");
        assert_eq!(flat.width, 11.0);
        assert!(flat.style.font.glyph_transform.is_none());
        assert_eq!((transform.local[0][0], transform.local[0][1]), (1.0, -0.25));
        assert!(flattened(&node(), &fragment(None, None)).is_none());
    }
}
