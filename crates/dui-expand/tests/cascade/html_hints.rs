//! HTML content attributes can supply presentation even without a matching IDL accessor.
use crate::support::{
    cases::expand,
    model::{element, model, nested_target},
    rules::unused_width_rule,
    values::{assert_length_px, style_value},
};
use dui_core::source_model::{Element, StyleProperty as P, StyleValue};
use serde_json::json;

fn hinted(tag: &str, attrs: &[(&str, &str)]) -> Element {
    let mut node = element("item@0", tag, "item", vec![], vec![]);
    for (name, value) in attrs {
        node["props"][name] = json!({"kind":"literal","value":value});
    }
    let root = element("root@0", "section", "root", vec![node], vec![]);
    let source = model(root, vec![unused_width_rule()], vec![]);
    nested_target(&expand(&source, Some(800.0)).model, &[0])
}

#[test]
fn embedded_spacing_uses_both_sides_of_each_axis() {
    for tag in ["embed", "img", "marquee", "object", "input"] {
        let mut attrs = vec![("hspace", "12px"), ("vspace", "7")];
        if tag == "input" {
            attrs.push(("type", "image"));
        }
        let item = hinted(tag, &attrs);
        for side in [P::MarginStart, P::MarginEnd] {
            assert_length_px(&item, side, 12.);
        }
        for side in [P::MarginTop, P::MarginBottom] {
            assert_length_px(&item, side, 7.);
        }
    }
}

#[test]
fn invalid_spacing_and_text_input_spacing_leave_margins_unchanged() {
    for (tag, raw) in [("img", "bad"), ("object", "-1"), ("input", "12")] {
        let baseline = hinted(tag, &[]);
        let item = hinted(tag, &[("hspace", raw), ("vspace", raw)]);
        for side in [P::MarginStart, P::MarginEnd, P::MarginTop, P::MarginBottom] {
            assert_eq!(
                style_value(&item, side),
                style_value(&baseline, side),
                "{tag} {raw}"
            );
        }
    }
}

#[test]
fn font_face_sets_family() {
    let font = hinted("font", &[("face", "serif")]);
    assert!(
        matches!(style_value(&font, P::FontFamily), Some(StyleValue::Keyword { value }) if value == "serif")
    );
}

#[test]
fn pre_width_does_not_set_css_width() {
    let pre = hinted("pre", &[("width", "12")]);
    assert_eq!(
        style_value(&pre, P::Width),
        style_value(&hinted("pre", &[]), P::Width)
    );
}
