//! Border widths, border styles and border spacing.

use crate::support::cases::{
    border_logical_case, custom_length_substitution_case, custom_width_case_with_registrations,
    expand,
};
use crate::support::model::{
    class, close_static_document, declaration, direct_declaration, element, location, model,
};
use crate::support::rules::{
    border_reset_rule, border_width_value, custom_rule, grid_rule, logical_length_rule,
    parsed_class_css_rule, parsed_css_rule, registered_property, rule, width_rule,
};
use crate::support::values::{assert_border_width_px, style_value, target};
use dui_core::source_model as sm;
use serde_json::{Value, json};

fn border_computation_case(rules: Vec<Value>, style: Vec<Value>) -> sm::Element {
    let target_node = element("target@0", "div", "card", vec![], style);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(root, rules, vec![]);
    close_static_document(&mut source);
    target(&expand(&source, Some(800.0)).model)
}

#[test]
fn uniform_border_width_shorthand_sees_logical_longhand_competitors() {
    let logical = logical_length_rule(
        "r2-logical",
        "border-inline-end-width",
        2,
        false,
        Some("utilities"),
        1.0,
    );
    let shorthand_candidate = rule(
        "r0-unused",
        "test",
        json!({"compounds":[class(&["unused"])]}),
        ([0, 1, 0], Some("utilities"), 0, false),
        "border-width",
        vec![],
        json!({"kind":"length","value":1,"unit":"px"}),
    );
    let (_, target) = border_logical_case(vec![shorthand_candidate, border_reset_rule(), logical]);
    assert!(
        matches!(border_width_value(&target, sm::StyleProperty::BorderRightWidth), Some(sm::StyleValue::Length { value, .. }) if *value == 1.0),
        "{target:#?}"
    );
    assert!(
        border_width_value(&target, sm::StyleProperty::BorderWidth).is_none(),
        "a non-uniform shorthand must not mask a logical longhand with the physical reset value: {target:#?}"
    );
}

#[test]
fn border_none_computes_uniform_and_side_widths_to_zero() {
    let target = border_computation_case(
        vec![parsed_css_rule("r-border", 1, "border", "none")],
        vec![declaration("borderWidth", "border-width")],
    );
    for property in [
        sm::StyleProperty::BorderWidth,
        sm::StyleProperty::BorderTopWidth,
        sm::StyleProperty::BorderRightWidth,
        sm::StyleProperty::BorderBottomWidth,
        sm::StyleProperty::BorderLeftWidth,
    ] {
        assert_border_width_px(&target, property, 0.0);
    }
}

#[test]
fn border_one_px_solid_keeps_uniform_and_side_widths() {
    let target = border_computation_case(
        vec![parsed_css_rule("r-border", 1, "border", "1px solid")],
        vec![declaration("borderWidth", "border-width")],
    );
    for property in [
        sm::StyleProperty::BorderWidth,
        sm::StyleProperty::BorderTopWidth,
        sm::StyleProperty::BorderRightWidth,
        sm::StyleProperty::BorderBottomWidth,
        sm::StyleProperty::BorderLeftWidth,
    ] {
        assert_border_width_px(&target, property, 1.0);
    }
}

#[test]
fn custom_property_border_width_keyword_computes_with_the_border_style() {
    let custom = custom_rule(
        "r1-custom",
        "shell",
        1,
        false,
        None,
        "--border-width",
        json!({"kind":"keyword","value":"medium"}),
    );
    let target = border_computation_case(
        vec![
            custom,
            parsed_css_rule("r2-style", 2, "border-style", "solid"),
            parsed_css_rule("r3-width", 3, "border-width", "var(--border-width)"),
        ],
        vec![],
    );
    for property in [
        sm::StyleProperty::BorderWidth,
        sm::StyleProperty::BorderTopWidth,
        sm::StyleProperty::BorderRightWidth,
        sm::StyleProperty::BorderBottomWidth,
        sm::StyleProperty::BorderLeftWidth,
    ] {
        assert_border_width_px(&target, property, 3.0);
    }
}

#[test]
fn thick_border_width_computes_to_zero_when_border_style_is_none_or_hidden() {
    for border_style in ["none", "hidden"] {
        let target = border_computation_case(
            vec![
                parsed_css_rule("r-style", 1, "border-style", border_style),
                parsed_css_rule("r-width", 2, "border-width", "thick"),
            ],
            vec![declaration("borderWidth", "border-width")],
        );
        for property in [
            sm::StyleProperty::BorderWidth,
            sm::StyleProperty::BorderTopWidth,
            sm::StyleProperty::BorderRightWidth,
            sm::StyleProperty::BorderBottomWidth,
            sm::StyleProperty::BorderLeftWidth,
        ] {
            assert_border_width_px(&target, property, 0.0);
        }
    }
}

#[test]
fn border_medium_solid_computes_the_shorthand_keyword_width() {
    let target = border_computation_case(
        vec![parsed_css_rule("r-border", 1, "border", "medium solid")],
        vec![declaration("borderWidth", "border-width")],
    );
    for property in [
        sm::StyleProperty::BorderWidth,
        sm::StyleProperty::BorderTopWidth,
        sm::StyleProperty::BorderRightWidth,
        sm::StyleProperty::BorderBottomWidth,
        sm::StyleProperty::BorderLeftWidth,
    ] {
        assert_border_width_px(&target, property, 3.0);
    }
}

#[test]
fn extracted_inline_border_width_keyword_computes_with_the_winning_style() {
    let mut inline_style = Vec::new();
    for property in [
        "borderStyle",
        "borderTopStyle",
        "borderRightStyle",
        "borderBottomStyle",
        "borderLeftStyle",
    ] {
        inline_style.push(json!({
            "property":property,
            "value":{"kind":"keyword","value":"solid"},
            "from":{"syntax":"inline","text":"border-style: solid;","location":location()},
        }));
    }
    for property in [
        "borderWidth",
        "borderTopWidth",
        "borderRightWidth",
        "borderBottomWidth",
        "borderLeftWidth",
    ] {
        inline_style.push(json!({
            "property":property,
            "value":{"kind":"unresolved","text":"medium","reason":"CSS value has no neutral typed representation for this property"},
            "from":{"syntax":"inline","text":"border-width: medium;","location":location()},
        }));
    }
    let target_node = element("target@0", "span", "", vec![], inline_style);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let width = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let expanded = expand(&model(root, vec![width], vec![]), Some(800.0));
    let target = target(&expanded.model);
    for property in [
        sm::StyleProperty::BorderWidth,
        sm::StyleProperty::BorderTopWidth,
        sm::StyleProperty::BorderRightWidth,
        sm::StyleProperty::BorderBottomWidth,
        sm::StyleProperty::BorderLeftWidth,
    ] {
        assert_border_width_px(&target, property, 3.0);
    }
}

#[test]
fn border_width_keywords_compute_per_side_when_the_style_is_visible() {
    let target = border_computation_case(
        vec![
            parsed_css_rule("r-style", 1, "border-style", "solid"),
            parsed_css_rule("r-width", 2, "border-width", "thin medium thick 1px"),
        ],
        vec![],
    );
    for (property, expected) in [
        (sm::StyleProperty::BorderTopWidth, 1.0),
        (sm::StyleProperty::BorderRightWidth, 3.0),
        (sm::StyleProperty::BorderBottomWidth, 5.0),
        (sm::StyleProperty::BorderLeftWidth, 1.0),
    ] {
        assert_border_width_px(&target, property, expected);
    }
}

#[test]
fn border_width_computation_uses_each_side_style() {
    let target = border_computation_case(
        vec![
            parsed_css_rule("r-style", 2, "border-style", "none solid none solid"),
            parsed_css_rule("r-width", 1, "border-width", "medium"),
        ],
        vec![],
    );
    for (property, expected) in [
        (sm::StyleProperty::BorderTopWidth, 0.0),
        (sm::StyleProperty::BorderRightWidth, 3.0),
        (sm::StyleProperty::BorderBottomWidth, 0.0),
        (sm::StyleProperty::BorderLeftWidth, 3.0),
    ] {
        assert_border_width_px(&target, property, expected);
    }
    assert!(
        matches!(border_width_value(&target, sm::StyleProperty::BorderWidth), Some(sm::StyleValue::Unresolved { reason, .. }) if reason == "constituent border widths do not compute to one uniform value"),
        "the uniform shorthand must not invent one width when computed side widths differ: {target:#?}"
    );
}

#[test]
fn unresolved_border_style_keeps_keyword_width_unresolved() {
    let mut style_rule = parsed_css_rule("r-style", 1, "border-style", "solid");
    for longhand in style_rule["declarations"][0]["longhands"]
        .as_array_mut()
        .expect("longhands")
    {
        longhand["value"] = json!({
            "kind":"unresolved",
            "text":"border-style:unsupported",
            "reason":"Cannot determine style value locally from built CSS"
        });
    }
    let target = border_computation_case(
        vec![
            style_rule,
            parsed_css_rule("r-width", 2, "border-width", "medium"),
        ],
        vec![],
    );
    for property in [
        sm::StyleProperty::BorderTopWidth,
        sm::StyleProperty::BorderRightWidth,
        sm::StyleProperty::BorderBottomWidth,
        sm::StyleProperty::BorderLeftWidth,
    ] {
        assert!(
            matches!(border_width_value(&target, property), Some(sm::StyleValue::Unresolved { reason, .. }) if reason == "Cannot prove the border style needed to compute the border width"),
            "expected {property:?} to stay unresolved for an unknown style: {target:#?}"
        );
    }
}

#[test]
fn opaque_border_shorthand_keeps_width_unresolved_when_its_style_is_unknown() {
    let mut target_node = element("target@0", "div", "card maybe", vec![], vec![]);
    target_node["classEvidence"] = json!({
        "closed":true,
        "classes":[
            {"name":"card","presence":"present","sources":[]},
            {"name":"maybe","presence":"maybe","sources":[]}
        ],
    });
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let custom = custom_rule(
        "r0-custom",
        "maybe",
        0,
        false,
        None,
        "--border",
        json!({"kind":"keyword","value":"solid"}),
    );
    let mut source = model(
        root,
        vec![
            parsed_css_rule("r-border", 1, "border", "var(--border)"),
            parsed_css_rule("r-width", 2, "border-width", "medium"),
            custom,
        ],
        vec![],
    );
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    for property in [
        sm::StyleProperty::BorderTopWidth,
        sm::StyleProperty::BorderRightWidth,
        sm::StyleProperty::BorderBottomWidth,
        sm::StyleProperty::BorderLeftWidth,
    ] {
        assert!(
            matches!(border_width_value(&target, property), Some(sm::StyleValue::Unresolved { reason, .. }) if reason == "Cannot prove the border style needed to compute the border width"),
            "expected {property:?} to stay unresolved when an opaque border shorthand can control the style: {target:#?}"
        );
    }
}

#[test]
fn border_width_computes_to_zero_when_the_same_side_style_is_none() {
    let target_node = element(
        "target@0",
        "div",
        "card",
        vec![],
        vec![
            direct_declaration(
                "borderRightWidth",
                json!({"kind":"length","value":1.0,"unit":"px"}),
                "border-right-width:1px;",
            ),
            direct_declaration(
                "borderRightStyle",
                json!({"kind":"keyword","value":"none"}),
                "border-right-style:none;",
            ),
        ],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let expanded = expand(
        &model(
            root,
            vec![width_rule(
                "r-unused",
                json!({"compounds":[class(&["unused"])]}),
                1,
                42.0,
            )],
            vec![],
        ),
        Some(800.0),
    );
    let target = target(&expanded.model);
    let width = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::BorderRightWidth)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(width, Some(sm::StyleValue::Length { value, unit: sm::LengthUnit::Px }) if *value == 0.0),
        "{target:#?}"
    );
}

fn assert_border_spacing_dimensions(
    target: &sm::Element,
    horizontal: (f64, sm::LengthUnit),
    vertical: (f64, sm::LengthUnit),
) {
    let value = style_value(target, sm::StyleProperty::BorderSpacing);
    let Some(sm::StyleValue::BorderSpacing {
        horizontal: x,
        vertical: y,
    }) = value
    else {
        panic!("borderSpacing must be a typed pair: {target:#?}");
    };
    for (node, (expected, unit), axis) in [(x, horizontal, "horizontal"), (y, vertical, "vertical")]
    {
        assert!(
            matches!(
                node,
                sm::LengthExpressionNode::Dimension { value, unit: actual }
                    if (value - expected).abs() < 0.000001 && *actual == unit
            ),
            "{axis}: {node:?}"
        );
    }
}

fn table_target_with_rules(rules: Vec<Value>) -> sm::Element {
    let target_node = element("target@0", "table", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(root, rules, vec![]);
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    target(&expanded.model)
}

#[test]
fn table_layout_and_border_spacing_reach_the_expanded_model() {
    let target = table_target_with_rules(vec![
        grid_rule("r1-table-layout", 1, "table-layout", "fixed"),
        grid_rule(
            "r2-border-spacing",
            2,
            "border-spacing",
            "calc(.25rem * .5) 4px",
        ),
    ]);
    assert!(
        matches!(
            style_value(&target, sm::StyleProperty::TableLayout),
            Some(sm::StyleValue::Keyword { value }) if value == "fixed"
        ),
        "{target:#?}"
    );
    // CSS 2.1 §17.6.1: the computed value is two absolute lengths. The root
    // font-size is the proven initial 16px here, so 0.125rem computes to 2px.
    assert_border_spacing_dimensions(
        &target,
        (2.0, sm::LengthUnit::Px),
        (4.0, sm::LengthUnit::Px),
    );
    assert!(
        !target.unmodeled_style.iter().any(|declaration| matches!(
            declaration.css_property.as_str(),
            "table-layout" | "border-spacing"
        )),
        "modeled table properties must not remain unmodeled: {target:#?}"
    );
}

#[test]
fn substituted_multi_component_border_spacing_becomes_typed() {
    let target = custom_length_substitution_case(
        "borderSpacing",
        "border-spacing",
        "var(--s) 4px",
        vec![("--s", "calc(.25rem * .5)")],
    );
    // CSS 2.1 §17.6.1: the computed value is two absolute lengths. The root
    // font-size is the proven initial 16px here, so 0.125rem computes to 2px.
    assert_border_spacing_dimensions(
        &target,
        (2.0, sm::LengthUnit::Px),
        (4.0, sm::LengthUnit::Px),
    );
}

#[test]
fn one_component_border_spacing_calc_supplies_both_axes() {
    let target = custom_length_substitution_case(
        "borderSpacing",
        "border-spacing",
        "var(--missing, calc(1em + 2px))",
        vec![],
    );
    let value = style_value(&target, sm::StyleProperty::BorderSpacing);
    let Some(sm::StyleValue::BorderSpacing {
        horizontal,
        vertical,
    }) = value
    else {
        panic!("borderSpacing must be a typed pair: {target:#?}");
    };
    assert_eq!(horizontal, vertical);
    // CSS 2.1 §17.6.1: the computed value is two absolute lengths. The element
    // font-size is the proven initial 16px here, so calc(1em + 2px) is 18px.
    assert!(
        matches!(
            horizontal,
            sm::LengthExpressionNode::Dimension { value, unit: sm::LengthUnit::Px }
                if (value - 18.0).abs() < 0.000001
        ),
        "{horizontal:?}"
    );
}

#[test]
fn border_spacing_computes_to_absolute_lengths_before_inheritance() {
    let inner = element("inner@0", "table", "inner", vec![], vec![]);
    let outer = element("outer@0", "table", "outer", vec![inner], vec![]);
    let root = element("root@0", "section", "shell", vec![outer], vec![]);
    let mut source = model(
        root,
        vec![
            parsed_class_css_rule("r1-font", 1, "outer", "font-size", "20px"),
            parsed_class_css_rule(
                "r2-spacing",
                2,
                "outer",
                "border-spacing",
                "calc(.5em + 2px) 4px",
            ),
            parsed_class_css_rule("r3-inherit", 3, "inner", "border-spacing", "inherit"),
        ],
        vec![],
    );
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("root")
    };
    let sm::Node::Element(outer) = &root.children[0] else {
        panic!("outer")
    };
    assert_border_spacing_dimensions(outer, (12.0, sm::LengthUnit::Px), (4.0, sm::LengthUnit::Px));
    let sm::Node::Element(inner) = &outer.children[0] else {
        panic!("inner")
    };
    assert_border_spacing_dimensions(inner, (12.0, sm::LengthUnit::Px), (4.0, sm::LengthUnit::Px));
}

#[test]
fn negative_border_spacing_calculation_clamps_to_zero() {
    let target = table_target_with_rules(vec![grid_rule(
        "r1-spacing",
        1,
        "border-spacing",
        "calc(2px - 5px) 4px",
    )]);
    assert_border_spacing_dimensions(
        &target,
        (0.0, sm::LengthUnit::Px),
        (4.0, sm::LengthUnit::Px),
    );
}

#[test]
fn conditional_border_style_requires_proven_equal_substitution() {
    for (initial, equal) in [
        (Some("solid"), true),
        (Some("dashed"), false),
        (Some("solid dashed"), false),
        (None, false),
    ] {
        let mut conditional = parsed_css_rule("r2", 2, "border-style", "var(--edge)");
        conditional["matchLimits"] = json!(["@supports"]);
        let (_, target) = custom_width_case_with_registrations(
            vec![parsed_css_rule("r1", 1, "border", "0 solid"), conditional],
            initial
                .map(|value| registered_property("--edge", "*", false, Some(value)))
                .into_iter()
                .collect(),
        );
        let style = style_value(&target, sm::StyleProperty::BorderStyle);
        if equal {
            assert!(
                matches!(style, Some(sm::StyleValue::Keyword { value }) if value=="solid"),
                "{initial:?}: {style:?}"
            );
        } else {
            assert!(
                matches!(style, Some(sm::StyleValue::Unresolved { .. })),
                "{initial:?}: {style:?}"
            );
        }
    }
}
