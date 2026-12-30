//! Box shadows and their single parts.

use crate::support::cases::expand;
use crate::support::model::{class, declaration, element, model};
use crate::support::rules::{registered_property, rule};
use crate::support::values::target;
use dui_core::source_model as sm;
use serde_json::json;

#[test]
fn registered_shadow_parts_canonicalize_a_simple_box_shadow_list() {
    let target_decl = declaration("boxShadow", "box-shadow");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let shadow_rule = rule(
        "r-shadow",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 1, false),
        "box-shadow",
        vec![
            json!({"cssProperty":"box-shadow","value":{"kind":"unresolved","text":"var(--shadow-a), var(--shadow-b)","reason":"CSS custom property depends on the element cascade environment"}}),
        ],
        json!(null),
    );
    let mut source = model(root, vec![shadow_rule], vec![]);
    source
        .built_css_cascade
        .as_mut()
        .expect("cascade")
        .registered_properties = vec![
        registered_property("--shadow-a", "*", false, Some("0 0 #0000")),
        registered_property("--shadow-b", "*", false, Some("1px 2px 3px 4px #336699")),
    ];
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    let shadow = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::BoxShadow);
    assert!(
        matches!(shadow.map(|declaration| &declaration.value), Some(sm::StyleValue::Keyword { value }) if value == "0px 0px #00000000, 1px 2px 3px 4px #336699"),
        "{target:#?}"
    );
}

#[test]
fn compiled_box_shadow_rule_computes_the_canonical_box_shadow_winner() {
    // `.card` from a compiled Astro stylesheet: two outer layers with 8-digit hex colors.
    let raw = "0px 10px 15px -3px #0f172a1f,0px 4px 6px -4px #0f172a1a";
    let typed = serde_json::to_value(dui_css::cascade::typed_value("box-shadow", raw))
        .expect("typed box-shadow serializes");
    let target_node = element(
        "target@0",
        "div",
        "card",
        vec![],
        vec![declaration("boxShadow", "box-shadow")],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let shadow_rule = rule(
        "r-shadow",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 1, false),
        "box-shadow",
        vec![json!({"cssProperty":"box-shadow","value":typed})],
        json!(null),
    );
    let expanded = expand(&model(root, vec![shadow_rule], vec![]), Some(1440.0));
    let target = target(&expanded.model);
    let shadow = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::BoxShadow);
    assert!(
        matches!(
            shadow.map(|declaration| &declaration.value),
            Some(sm::StyleValue::Keyword { value })
                if value == "0px 10px 15px -3px #0f172a1f, 0px 4px 6px -4px #0f172a1a"
        ),
        "{target:#?}"
    );
    assert!(
        !target
            .unresolved_style
            .iter()
            .any(|entry| entry.text.contains("box-shadow")),
        "{target:#?}"
    );
}

#[test]
fn substituted_single_shadow_projects_legacy_scalar_parts() {
    let target_node = element(
        "target@0",
        "div",
        "card",
        vec![],
        vec![
            declaration("boxShadow", "box-shadow"),
            declaration("shadowX", "box-shadow"),
            declaration("shadowY", "box-shadow"),
            declaration("shadowBlur", "box-shadow"),
            declaration("shadowSpread", "box-shadow"),
            declaration("shadowColor", "box-shadow"),
        ],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let shadow_rule = rule(
        "r-shadow",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 1, false),
        "box-shadow",
        vec![
            json!({"cssProperty":"box-shadow","value":{"kind":"unresolved","text":"var(--shadow)","reason":"CSS custom property depends on the element cascade environment"}}),
        ],
        json!(null),
    );
    let mut source = model(root, vec![shadow_rule], vec![]);
    source
        .built_css_cascade
        .as_mut()
        .expect("cascade")
        .registered_properties = vec![registered_property(
        "--shadow",
        "*",
        false,
        Some("0 18px 48px rgba(0, 0, 0, 0.45)"),
    )];
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    let value_of = |property| {
        target
            .style
            .iter()
            .find(|declaration| declaration.property == property)
            .map(|declaration| &declaration.value)
    };
    for (property, expected) in [
        (sm::StyleProperty::ShadowX, 0.0),
        (sm::StyleProperty::ShadowY, 18.0),
        (sm::StyleProperty::ShadowBlur, 48.0),
        (sm::StyleProperty::ShadowSpread, 0.0),
    ] {
        assert!(
            matches!(value_of(property), Some(sm::StyleValue::Length { value, .. }) if (*value - expected).abs() < 0.001),
            "{property:?} did not project: {target:#?}"
        );
    }
    assert!(
        matches!(
            value_of(sm::StyleProperty::ShadowColor),
            Some(sm::StyleValue::Color { value, .. }) if value == "#00000073"
        ),
        "shadow color did not project: {target:#?}"
    );
}

/// The `box-shadow` of `.card`, a ring as Tailwind CSS 4 builds it, after `registered` gives the
/// ring offset its syntax and its initial value.
fn ring_shadow(registered: (&str, &str)) -> sm::StyleValue {
    let (syntax, initial) = registered;
    let target_node = element(
        "target@0",
        "div",
        "card",
        vec![],
        vec![declaration("boxShadow", "box-shadow")],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let shadow_rule = rule(
        "r-shadow",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 1, false),
        "box-shadow",
        vec![
            json!({"cssProperty":"box-shadow","value":{"kind":"unresolved","text":"var(--none), 0 0 0 calc(4px + var(--offset)) #336699","reason":"CSS custom property depends on the element cascade environment"}}),
        ],
        json!(null),
    );
    let mut source = model(root, vec![shadow_rule], vec![]);
    source
        .built_css_cascade
        .as_mut()
        .expect("cascade")
        .registered_properties = vec![
        registered_property("--none", "*", false, Some("0 0 #0000")),
        registered_property("--offset", syntax, false, Some(initial)),
    ];
    let expanded = expand(&source, Some(800.0));
    target(&expanded.model)
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::BoxShadow)
        .expect("box shadow")
        .value
        .clone()
}

/// A CSS minifier writes the initial value `0px` as `0`. Chrome 159 computes both to
/// `rgba(0, 0, 0, 0) 0px 0px 0px 0px, rgb(51, 102, 153) 0px 0px 0px 4px`.
#[test]
fn a_ring_counts_a_registered_length_of_zero_with_its_unit() {
    for initial in ["0px", "0"] {
        let shadow = ring_shadow(("<length>", initial));
        assert!(
            matches!(&shadow, sm::StyleValue::Keyword { value } if value == "0px 0px #00000000, 0px 0px 0px 4px #336699"),
            "{initial}: {shadow:?}"
        );
    }
}

/// Without a type the zero stays the number that was written, and a length plus a number is no
/// length. Chrome 159 computes `none`.
#[test]
fn a_ring_does_not_give_a_unit_to_a_zero_of_no_type() {
    let shadow = ring_shadow(("*", "0"));
    assert!(
        !matches!(&shadow, sm::StyleValue::Keyword { value } if value != "none"),
        "{shadow:?}"
    );
}
