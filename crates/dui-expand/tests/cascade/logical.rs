//! Logical properties in proven and unproven writing modes.

use crate::support::cases::{border_logical_case, expand, expand_stylesheet};
use crate::support::model::{
    class, close_static_document, declaration, element, model, model_with_keyframes,
};
use crate::support::rules::{
    border_reset_rule, border_width_value, keyframes, logical_length_rule, rule,
};
use crate::support::values::{style_of, target};
use dui_core::source_model as sm;
use serde_json::{Value, json};

fn logical_case(rules: Vec<Value>) -> (dui_expand::ExpandedModel, sm::Element) {
    let target_decl = declaration("paddingStart", "padding-inline-start");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(
        root,
        rules,
        vec![
            json!({"name":"base","order":0}),
            json!({"name":"utilities","order":1}),
        ],
    );
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    (expanded, target)
}

fn padding_start(target: &sm::Element) -> Option<&sm::StyleValue> {
    target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::PaddingStart)
        .map(|declaration| &declaration.value)
}

#[test]
fn custom_property_lexical_zero_feeds_nested_calculation() {
    let mut custom = rule(
        "r2-custom",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], Some("utilities"), 1, false),
        "--x",
        vec![json!({"cssProperty":"--x","value":{"kind":"length","value":0,"unit":"px"}})],
        json!(null),
    );
    custom["declarations"][0]["from"]["text"] = json!("--x:0;");
    let mut start = rule(
        "r3-start",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], Some("utilities"), 2, false),
        "border-inline-start-width",
        vec![
            json!({"cssProperty":"border-inline-start-width","value":{"kind":"unresolved","text":"calc(1px * var(--x))","reason":"CSS custom property depends on the element cascade environment"}}),
        ],
        json!(null),
    );
    start["declarations"][0]["from"]["text"] =
        json!("border-inline-start-width:calc(1px * var(--x));");
    let mut end = rule(
        "r4-end",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], Some("utilities"), 3, false),
        "border-inline-end-width",
        vec![
            json!({"cssProperty":"border-inline-end-width","value":{"kind":"unresolved","text":"calc(1px * calc(1 - var(--x)))","reason":"CSS custom property depends on the element cascade environment"}}),
        ],
        json!(null),
    );
    end["declarations"][0]["from"]["text"] =
        json!("border-inline-end-width:calc(1px * calc(1 - var(--x))); ");
    let (_, target) = border_logical_case(vec![border_reset_rule(), custom, start, end]);
    assert!(
        matches!(border_width_value(&target, sm::StyleProperty::BorderLeftWidth), Some(sm::StyleValue::Length { value, .. }) if *value == 0.0),
        "{target:#?}"
    );
    assert!(
        matches!(border_width_value(&target, sm::StyleProperty::BorderRightWidth), Some(sm::StyleValue::Length { value, .. }) if *value == 1.0),
        "{target:#?}"
    );
}

#[test]
fn logical_and_physical_padding_compete_in_one_ltr_cascade() {
    let physical = logical_length_rule("r1", "padding-left", 1, false, None, 4.0);
    let logical = logical_length_rule("r2", "padding-inline-start", 2, false, None, 20.0);
    let (_, target) = logical_case(vec![physical, logical]);
    assert!(
        matches!(padding_start(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 20.0),
        "{target:#?}"
    );
}

#[test]
fn important_logical_layer_wins_in_reverse_layer_order() {
    let important_base = logical_length_rule("r1", "padding-left", 1, true, Some("base"), 10.0);
    let normal_utilities = logical_length_rule(
        "r2",
        "padding-inline-start",
        2,
        false,
        Some("utilities"),
        20.0,
    );
    let (_, target) = logical_case(vec![important_base, normal_utilities]);
    assert!(
        matches!(padding_start(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 10.0),
        "{target:#?}"
    );
}

#[test]
fn rtl_maps_logical_rows_and_unproven_direction_keeps_them_residual() {
    let physical = logical_length_rule("r1", "padding-left", 1, false, None, 4.0);
    let logical = logical_length_rule("r2", "padding-inline-start", 2, false, None, 20.0);
    let mut rtl = rule(
        "r3",
        "test",
        json!({"compounds":[class(&["shell"])]}),
        ([0, 1, 0], None, 3, false),
        "direction",
        vec![json!({"cssProperty":"direction","value":{"kind":"keyword","value":"rtl"}})],
        json!(null),
    );
    // CSS Logical 1 §4: in rtl the inline start is the right side, so padding-left
    // competes with padding-inline-end and the logical start wins alone. Chrome 158
    // computes padding-right 20px and padding-left 4px for this cascade.
    let (_, target_rtl) = logical_case(vec![physical.clone(), logical.clone(), rtl.clone()]);
    assert!(
        matches!(padding_start(&target_rtl), Some(sm::StyleValue::Length { value, .. }) if *value == 20.0),
        "{target_rtl:#?}"
    );
    assert!(
        matches!(
            target_rtl
                .style
                .iter()
                .find(|d| d.property == sm::StyleProperty::PaddingEnd)
                .map(|d| &d.value),
            Some(sm::StyleValue::Length { value, .. }) if *value == 4.0
        ),
        "{target_rtl:#?}"
    );

    rtl["declarations"][0]["longhands"] = json!([{
        "cssProperty":"direction",
        "value":{"kind":"unresolved","text":"var(--direction)","reason":"unknown"}
    }]);
    let (expanded_unknown, target_unknown) = logical_case(vec![physical, logical, rtl]);
    assert!(matches!(
        padding_start(&target_unknown),
        Some(sm::StyleValue::Unresolved { .. })
    ));
    assert_eq!(
        expanded_unknown
            .report
            .built_css_cascade
            .rows
            .iter()
            .filter(|row| row.node_id == target_unknown.id
                && row.property == sm::StyleProperty::PaddingStart
                && row.outcome == "unresolved")
            .count(),
        1,
        "{:#?}",
        expanded_unknown.report.built_css_cascade.rows
    );
}

#[test]
fn physical_overflow_only_bypasses_axis_mapping_without_a_possible_competitor() {
    for (direction, challenger, proven) in [
        ("rtl", "overflow-block", true),
        ("auto", "", true),
        ("rtl", "", true),
        ("auto", "unrelated", true),
        ("", "vertical", true),
        ("auto", "overflow-inline", false),
        // A proven rtl writing mode maps overflow-block onto overflow-y; the
        // writing-direction tests cover that winner.
        ("vertical-unknown", "overflow-block", false),
        ("auto", "all", false),
        ("auto", "inline", false),
        ("auto", "animation-name", false),
        ("auto", "unreadable", false),
    ] {
        let mut child = element("target@0", "div", "card", vec![], vec![]);
        if challenger == "inline" {
            child["props"]["style"] = json!({"kind":"literal","value":{"overflowBlock":"hidden"}});
        }
        let mut root = element("root@0", "section", "shell", vec![child], vec![]);
        // `auto` stands for a `dir` attribute whose value is not static: a static
        // `dir=auto` over text without a strong character is ltr (HTML §3.2.6.4).
        if direction == "auto" || direction == "vertical-unknown" {
            root["props"]["dir"] = json!({"kind":"opaque","text":"dir","reads":[]});
        } else if !direction.is_empty() {
            root["props"]["dir"] = json!({"kind":"literal","value":direction});
        }
        let make_rule = |id: &str, selector: &str, name: &str, keyword: &str| {
            rule(
                id,
                selector,
                json!({"compounds":[class(&[selector])]}),
                ([0, 1, 0], None, 2, false),
                name,
                vec![],
                json!({"kind":"keyword","value":keyword}),
            )
        };
        let mut rules = vec![rule(
            "r1",
            ".card",
            json!({"compounds":[class(&["card"])]}),
            ([0, 1, 0], None, 1, false),
            "overflow",
            vec![
                json!({"cssProperty":"overflow-x","value":{"kind":"keyword","value":"auto"}}),
                json!({"cssProperty":"overflow-y","value":{"kind":"keyword","value":"hidden"}}),
            ],
            json!(null),
        )];
        match challenger {
            "unrelated" => rules.push(make_rule("r2", "other", "overflow-block", "hidden")),
            "vertical" => rules.push(make_rule("r2", "shell", "writing-mode", "vertical-rl")),
            "animation-name" => rules.push(make_rule("r2", "card", "animation-name", "shift")),
            "all" => rules.push(make_rule("r2", "card", "all", "initial")),
            "overflow-inline" | "overflow-block" => {
                rules.push(make_rule("r2", "card", challenger, "scroll"))
            }
            _ => {}
        }
        let mut source = model_with_keyframes(
            root,
            rules,
            vec![],
            vec![keyframes("shift", &["overflow-block"])],
        );
        if challenger == "unreadable" {
            source
                .built_css_cascade
                .as_mut()
                .expect("table")
                .unknown_sheets
                .push(sm::BuiltCssUnknownSheet {
                    position: 1,
                    href: None,
                    reason: "pending".into(),
                    when: vec![],
                });
        }
        let got = target(&expand(&source, Some(800.0)).model);
        for (property, expected) in [
            (sm::StyleProperty::OverflowX, "auto"),
            (
                sm::StyleProperty::OverflowY,
                if challenger == "overflow-block" {
                    "scroll"
                } else {
                    "hidden"
                },
            ),
        ] {
            let value = got
                .style
                .iter()
                .find(|d| d.property == property)
                .map(|d| &d.value);
            if proven {
                assert!(
                    matches!(value, Some(sm::StyleValue::Keyword { value }) if value == expected),
                    "{direction} {challenger} {property:?} {value:?}"
                );
            } else {
                assert!(
                    matches!(value, Some(sm::StyleValue::Unresolved { .. })),
                    "{direction} {challenger} {property:?} {value:?}"
                );
            }
        }
    }
}

#[test]
fn physical_overflow_cache_separates_inline_competitors_in_both_orders() {
    let overflow = rule(
        "r1",
        ".card",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 1, false),
        "overflow-x",
        vec![],
        json!({"kind":"keyword","value":"auto"}),
    );
    for inline_at in [0, 1] {
        let mut children = vec![
            element("first", "div", "card", vec![], vec![]),
            element("second", "div", "card", vec![], vec![]),
        ];
        children[inline_at]["props"]["style"] =
            json!({"kind":"literal","value":{"overflowInline":"clip"}});
        let mut root = element("root@0", "section", "shell", children, vec![]);
        root["props"]["dir"] = json!({"kind":"opaque","text":"dir","reads":[]});
        let expanded = expand(&model(root, vec![overflow.clone()], vec![]), Some(390.0));
        for (index, node) in expanded.model.components[0]
            .root
            .children()
            .iter()
            .enumerate()
        {
            let sm::Node::Element(child) = node else {
                panic!("element")
            };
            let column = child
                .style
                .iter()
                .find(|d| d.property == sm::StyleProperty::OverflowX)
                .expect("overflow");
            assert_eq!(
                matches!(&column.value, sm::StyleValue::Unresolved { .. }),
                index == inline_at
            );
        }
    }
}

#[test]
fn a_border_side_named_by_the_text_direction_takes_a_colour_variable() {
    let css = ".quote { --line: oklch(92.8% .006 264.531); border: 0 solid;
        border-inline-start-width: 4px; border-inline-start-color: var(--line) }";
    let elements = expand_stylesheet(css, &["quote"]);
    let color = style_of(&elements[0], sm::StyleProperty::BorderLeftColor);
    assert!(
        matches!(color, Some(sm::StyleValue::Color { value, .. }) if value == "#e5e7eb"),
        "{color:?}"
    );
}
