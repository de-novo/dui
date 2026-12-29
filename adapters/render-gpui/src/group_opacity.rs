//! Opacity of an element whose own paint overlaps (CSS Color 4 §3.2: the element and its
//! content fade as one picture).
//!
//! A bounded image has an explicit CPU group. Its refusals are reported by
//! `effects::support` and by the painter after layout. Other fades can fall
//! back to drawing the parts separately.
use crate::{RValue, RenderIssue, effects, issue as note};
use serde_json::Value;
use std::collections::BTreeMap;

const REASON: &str = "overlapping paint may fade part by part if the CPU group raster cannot \
     draw the entire subtree";

pub(crate) fn issue(node: &Value, values: &BTreeMap<String, RValue>) -> Option<RenderIssue> {
    if effects::bounded_group(values)
        || matches!(values.get("opacityCompositing"), Some(RValue::Keyword(mode)) if mode == "per-draw")
    {
        return None;
    }
    let translucent = matches!(values.get("opacity"),
        Some(RValue::Number(opacity)) if *opacity > 0.0 && *opacity < 1.0);
    // A drawing in place of the element is one picture.
    let one = crate::shared::replaced_element::replaces(node);
    (translucent && !one && overlaps(node)).then(|| note("opacity", "opacity", REASON, false))
}

/// Whether some box of the subtree has paint of its own below its content.
fn overlaps(node: &Value) -> bool {
    let below = effects::box_paint(node) && effects::drawn_children(node).any(paints);
    below || effects::drawn_children(node).any(overlaps)
}

fn paints(node: &Value) -> bool {
    let is_text = node.get("kind").and_then(Value::as_str) == Some("text");
    is_text || effects::box_paint(node) || effects::drawn_children(node).any(paints)
}

#[cfg(test)]
mod tests {
    use super::issue;
    use crate::RValue;
    use serde_json::{Value, json};

    fn faded(opacity: f64, node: &Value) -> bool {
        let values = [("opacity".to_owned(), RValue::Number(opacity))];
        issue(node, &values.into()).is_some()
    }

    fn element(painted: bool, children: Value) -> Value {
        let paint =
            json!([{"property": "background", "value": {"kind": "color", "value": "#ff0000"}}]);
        let style = if painted { paint } else { json!([]) };
        json!({"kind": "element", "tag": "div", "style": style, "children": children})
    }

    #[test]
    fn per_draw_opacity_needs_no_group_even_with_overlap() {
        let node = element(true, json!([element(true, json!([]))]));
        let values = [
            ("opacity".to_owned(), RValue::Number(0.5)),
            (
                "opacityCompositing".to_owned(),
                RValue::Keyword("per-draw".into()),
            ),
        ];
        assert!(issue(&node, &values.into()).is_none());
        assert!(faded(0.5, &node));
    }

    #[test]
    fn only_overlapping_paint_needs_one_picture() {
        let leaf = element(true, json!([]));
        let text = json!({"kind": "text", "text": "a"});
        let nested = element(true, json!([leaf.clone()]));
        let beside = element(false, json!([leaf.clone(), leaf.clone()]));
        assert!(faded(0.5, &nested));
        assert!(faded(0.5, &element(true, json!([text.clone()]))));
        assert!(faded(0.5, &element(false, json!([nested.clone()]))));
        assert!(!faded(0.5, &leaf));
        assert!(!faded(0.5, &beside));
        assert!(!faded(0.5, &element(false, json!([text]))));
        assert!(!faded(1.0, &nested) && !faded(0.0, &nested));
        let mut replaced = nested;
        replaced["drawing"] = json!({"replacesElement": {}});
        assert!(!faded(0.5, &replaced));
    }
}
