//! Layout evidence that proves or blocks the width of a container.

use crate::support::cases::{
    container_query_width_clamp_case, container_query_width_clamp_case_with_values, expand,
    expand_with_container_sizes,
};
use crate::support::model::{
    class, close_static_document, declaration, element, model, nested_target,
};
use crate::support::rules::{container_clamp_rule, generated_source, rule, width_rule};
use crate::support::values::{style_value, target, width};
use dui_core::source_model as sm;
use dui_expand::InputValues;
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[test]
fn container_query_unmodeled_layout_evidence_blocks_compile_width_proof() {
    let mut rules = vec![
        width_rule(
            "r-width",
            json!({"compounds":[class(&["container"])]}),
            1,
            200.0,
        ),
        rule(
            "r-display",
            ".container",
            json!({"compounds":[class(&["container"])]}),
            ([0, 1, 0], None, 2, false),
            "display",
            vec![json!({"cssProperty":"display","value":{"kind":"keyword","value":"block"}})],
            json!(null),
        ),
        rule(
            "r-type",
            ".container",
            json!({"compounds":[class(&["container"])]}),
            ([0, 1, 0], None, 3, false),
            "container-type",
            vec![
                json!({"cssProperty":"container-type","value":{"kind":"keyword","value":"inline-size"}}),
            ],
            json!(null),
        ),
        rule(
            "r-content-visibility",
            ".container",
            json!({"compounds":[class(&["container"])]}),
            ([0, 1, 0], None, 4, false),
            "content-visibility",
            vec![
                json!({"cssProperty":"content-visibility","value":{"kind":"keyword","value":"auto"}}),
            ],
            json!(null),
        ),
    ];
    let mut queried = width_rule(
        "r-queried",
        json!({"compounds":[class(&["card"])]}),
        5,
        42.0,
    );
    queried["containers"] =
        json!([{"query":"(min-width: 150px)","minWidth":{"value":150.0,"unit":"px"}}]);
    rules.push(queried);
    rules.sort_by_key(|rule| rule["id"].as_str().map(str::to_owned));
    let target_decl = declaration("width", "width");
    let card = element("card@0", "div", "card", vec![], vec![target_decl]);
    let container = element("container@0", "div", "container", vec![card], vec![]);
    let root = element("root@0", "section", "shell", vec![container], vec![]);
    let mut source = model(root, rules, vec![]);
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let card = nested_target(&expanded.model, &[0, 0]);
    assert!(
        !matches!(width(&card), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "an unmodeled layout-affecting winner on the container must not be ignored by compile-time width proof: {card:#?}"
    );
}

#[test]
fn container_query_svg_child_boxes_cannot_supply_width_evidence() {
    let mut queried = width_rule(
        "r-queried",
        json!({"compounds":[class(&["card"])]}),
        4,
        42.0,
    );
    queried["containers"] =
        json!([{"query":"(min-width: 150px)","minWidth":{"value":150.0,"unit":"px"}}]);
    let mut rules = vec![
        width_rule(
            "r-width",
            json!({"compounds":[class(&["container"])]}),
            1,
            200.0,
        ),
        rule(
            "r-display",
            ".container",
            json!({"compounds":[class(&["container"])]}),
            ([0, 1, 0], None, 2, false),
            "display",
            vec![json!({"cssProperty":"display","value":{"kind":"keyword","value":"block"}})],
            json!(null),
        ),
        rule(
            "r-type",
            ".container",
            json!({"compounds":[class(&["container"])]}),
            ([0, 1, 0], None, 3, false),
            "container-type",
            vec![
                json!({"cssProperty":"container-type","value":{"kind":"keyword","value":"inline-size"}}),
            ],
            json!(null),
        ),
        queried,
    ];
    rules.sort_by_key(|rule| rule["id"].as_str().map(str::to_owned));
    let target_decl = declaration("width", "width");
    let card = element("card@0", "div", "card", vec![], vec![target_decl]);
    let group = element("g@0", "g", "container", vec![card], vec![]);
    let svg = element("svg@0", "svg", "", vec![group], vec![]);
    let root = element("root@0", "section", "shell", vec![svg], vec![]);
    let mut source = model(root, rules, vec![]);
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let card = nested_target(&expanded.model, &[0, 0, 0]);
    assert!(
        !matches!(width(&card), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "an SVG child box has no CSS layout principal box whose width can prove the query: {card:#?}"
    );
}

#[test]
fn container_query_container_without_size_containment_stays_unknown() {
    for (display, expected_reason, uncertain_display) in [
        (Some("contents"), "no principal box", false),
        (
            Some("inline"),
            "inline-size containment cannot apply",
            false,
        ),
        (Some("table"), "inline-size containment cannot apply", false),
        (None, "display is unproven", true),
    ] {
        let class_rule = |id, order, property, value| {
            rule(
                id,
                ".container",
                json!({"compounds":[class(&["container"])]}),
                ([0, 1, 0], None, order, false),
                property,
                vec![json!({"cssProperty":property,"value":value})],
                json!(null),
            )
        };
        let mut rules = vec![
            width_rule(
                "r-width",
                json!({"compounds":[class(&["container"])]}),
                1,
                200.0,
            ),
            class_rule(
                "r-type",
                2,
                "container-type",
                json!({"kind":"keyword","value":"inline-size"}),
            ),
        ];
        if let Some(display) = display {
            rules.push(class_rule(
                "r-display",
                3,
                "display",
                json!({"kind":"keyword","value":display}),
            ));
        } else if uncertain_display {
            let mut uncertain = class_rule(
                "r-display",
                3,
                "display",
                json!({"kind":"keyword","value":"contents"}),
            );
            uncertain["when"] =
                json!([{"query":"(unknown)","unsupported":["media-feature:unknown"]}]);
            rules.push(uncertain);
        }
        let mut queried = width_rule(
            "r-queried",
            json!({"compounds":[class(&["card"])]}),
            4,
            42.0,
        );
        queried["containers"] =
            json!([{"query":"(min-width: 150px)","minWidth":{"value":150.0,"unit":"px"}}]);
        rules.push(queried);
        rules.sort_by_key(|rule| rule["id"].as_str().map(str::to_owned));

        let target_decl = declaration("width", "width");
        let card = element("card@0", "div", "card", vec![], vec![target_decl]);
        let container = element("container@0", "div", "container", vec![card], vec![]);
        let root = element("root@0", "section", "shell", vec![container], vec![]);
        let mut source = model(root, rules, vec![]);
        close_static_document(&mut source);
        let expanded = expand(&source, Some(800.0));
        let card = nested_target(&expanded.model, &[0, 0]);
        assert!(
            matches!(
                width(&card),
                Some(sm::StyleValue::Unresolved { reason, .. })
                    if reason.contains(expected_reason)
            ),
            "display:{display:?} cannot supply a contained size-query box: {card:#?}"
        );
    }
}

fn assert_container_query_flex_input_blocks_the_width_compile_time_proof(
    property: &str,
    value: Value,
    parent_display: &str,
) {
    let class_rule = |id, order, property, value| {
        rule(
            id,
            ".container",
            json!({"compounds":[class(&["container"])]}),
            ([0, 1, 0], None, order, false),
            property,
            vec![json!({"cssProperty":property,"value":value})],
            json!(null),
        )
    };
    let mut rules = vec![
        rule(
            "r-display",
            ".shell",
            json!({"compounds":[class(&["shell"])]}),
            ([0, 1, 0], None, 1, false),
            "display",
            vec![
                json!({"cssProperty":"display","value":{"kind":"keyword","value":parent_display}}),
            ],
            json!(null),
        ),
        width_rule(
            "r-width",
            json!({"compounds":[class(&["container"])]}),
            2,
            200.0,
        ),
        class_rule(
            "r-container-display",
            3,
            "display",
            json!({"kind":"keyword","value":"block"}),
        ),
        class_rule(
            "r-shrink",
            4,
            "flex-shrink",
            json!({"kind":"number","value":0.0}),
        ),
        class_rule("r-obstruction", 4, property, value),
        class_rule(
            "r-type",
            5,
            "container-type",
            json!({"kind":"keyword","value":"inline-size"}),
        ),
    ];
    let mut queried = width_rule(
        "r-queried",
        json!({"compounds":[class(&["card"])]}),
        6,
        42.0,
    );
    queried["containers"] =
        json!([{"query":"(min-width: 150px)","minWidth":{"value":150.0,"unit":"px"}}]);
    rules.push(queried);
    rules.sort_by_key(|rule| rule["id"].as_str().map(str::to_owned));

    let target_decl = declaration("width", "width");
    let card = element("card@0", "div", "card", vec![], vec![target_decl]);
    let container = element("container@0", "div", "container", vec![card], vec![]);
    let root = element("root@0", "section", "shell", vec![container], vec![]);
    let mut source = model(root, rules, vec![]);
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let card = nested_target(&expanded.model, &[0, 0]);
    assert!(
        matches!(
            width(&card),
            Some(sm::StyleValue::Unresolved { reason, .. })
                if reason.contains("content-box inline size")
        ),
        "{property} must keep width:200px from proving a 200px flex item: {card:#?}"
    );
}

#[test]
fn container_query_width_stays_unproven_in_a_vertical_writing_mode() {
    let class_rule = |id, order, selector, property, value| {
        rule(
            id,
            selector,
            json!({"compounds":[class(&[selector.strip_prefix('.').unwrap_or(selector)])]}),
            ([0, 1, 0], None, order, false),
            property,
            vec![json!({"cssProperty":property,"value":value})],
            json!(null),
        )
    };
    let mut rules = vec![
        width_rule(
            "r-width",
            json!({"compounds":[class(&["container"])]}),
            1,
            200.0,
        ),
        class_rule(
            "r-type",
            2,
            ".container",
            "container-type",
            json!({"kind":"keyword","value":"inline-size"}),
        ),
        class_rule(
            "r-writing-mode",
            3,
            ".shell",
            "writing-mode",
            json!({"kind":"keyword","value":"vertical-rl"}),
        ),
    ];
    let mut queried = width_rule(
        "r-queried",
        json!({"compounds":[class(&["card"])]}),
        4,
        42.0,
    );
    queried["containers"] =
        json!([{"query":"(min-width: 150px)","minWidth":{"value":150.0,"unit":"px"}}]);
    rules.push(queried);
    rules.sort_by_key(|rule| rule["id"].as_str().map(str::to_owned));

    let target_decl = declaration("width", "width");
    let card = element("card@0", "div", "card", vec![], vec![target_decl]);
    let container = element("container@0", "div", "container", vec![card], vec![]);
    let root = element("root@0", "section", "shell", vec![container], vec![]);
    let expanded = expand(&model(root, rules, vec![]), Some(800.0));
    let card = nested_target(&expanded.model, &[0, 0]);
    assert!(
        matches!(width(&card), Some(sm::StyleValue::Unresolved { .. })),
        "an inline-size container does not expose physical width in vertical writing mode: {card:#?}"
    );
}

#[test]
fn container_query_unknown_display_keyword_stays_compile_time_unproven() {
    let mut bogus_display =
        container_clamp_rule(4, "display", json!({"kind":"keyword","value":"bogus"}));
    bogus_display["id"] = json!("r-display-bogus");
    let unproven = container_query_width_clamp_case(vec![bogus_display], 150.0);
    assert!(
        matches!(
            width(&unproven),
            Some(sm::StyleValue::Unresolved { reason, .. })
                if reason.contains("inline-size containment cannot apply")
        ),
        "an unrecognized display keyword is not proof of a block-like principal box: {unproven:#?}"
    );

    let mut uppercase_display =
        container_clamp_rule(4, "display", json!({"kind":"keyword","value":"BLOCK"}));
    uppercase_display["id"] = json!("r-display-uppercase");
    let uppercase = container_query_width_clamp_case(vec![uppercase_display], 150.0);
    assert!(
        matches!(width(&uppercase), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "display keywords remain ASCII case-insensitive: {uppercase:#?}"
    );
}

#[test]
fn container_query_border_box_uses_medium_initial_border_width_when_style_is_visible() {
    let expanded = container_query_width_clamp_case(
        vec![
            container_clamp_rule(
                4,
                "box-sizing",
                json!({"kind":"keyword","value":"border-box"}),
            ),
            container_clamp_rule(
                5,
                "border-left-style",
                json!({"kind":"keyword","value":"solid"}),
            ),
            container_clamp_rule(
                6,
                "border-right-style",
                json!({"kind":"keyword","value":"solid"}),
            ),
        ],
        195.0,
    );
    assert!(
        !matches!(
            width(&expanded),
            Some(sm::StyleValue::Length { value, .. }) if *value == 42.0
        ),
        "the 200px border-box width loses 3px of initial medium border on each side, so min-width:195px cannot match: {expanded:#?}"
    );

    for style in ["initial", "bogus"] {
        let unproven = container_query_width_clamp_case(
            vec![
                container_clamp_rule(
                    4,
                    "box-sizing",
                    json!({"kind":"keyword","value":"border-box"}),
                ),
                container_clamp_rule(
                    5,
                    "border-left-style",
                    json!({"kind":"keyword","value":style}),
                ),
                container_clamp_rule(
                    6,
                    "border-right-style",
                    json!({"kind":"keyword","value":style}),
                ),
            ],
            150.0,
        );
        assert!(
            matches!(
                width(&unproven),
                Some(sm::StyleValue::Unresolved { reason, .. })
                    if reason.contains("content-box inline size")
            ),
            "border-left/right-style:{style} is not proof of a visible border: {unproven:#?}"
        );
    }
}

#[test]
fn container_query_border_box_deducts_logical_padding_in_horizontal_ltr() {
    let logical_rules = || {
        vec![
            container_clamp_rule(
                4,
                "box-sizing",
                json!({"kind":"keyword","value":"border-box"}),
            ),
            container_clamp_rule(
                5,
                "padding-inline-start",
                json!({"kind":"length","value":10.0,"unit":"px"}),
            ),
            container_clamp_rule(
                6,
                "padding-inline-end",
                json!({"kind":"length","value":10.0,"unit":"px"}),
            ),
        ]
    };
    let above = container_query_width_clamp_case(logical_rules(), 190.0);
    assert!(
        !matches!(
            width(&above),
            Some(sm::StyleValue::Length { value, .. }) if *value == 42.0
        ),
        "logical inline padding is horizontal padding in LTR, so the content width is 180 rather than 200: {above:#?}"
    );
    let exact = container_query_width_clamp_case(logical_rules(), 180.0);
    assert!(
        matches!(
            width(&exact),
            Some(sm::StyleValue::Length { value, .. }) if *value == 42.0
        ),
        "the exact 180px content width satisfies the inclusive bound: {exact:#?}"
    );
}

#[test]
fn container_query_scrollbar_affecting_overflow_stays_compile_time_unproven() {
    let overflow_rule = |order: u32, property: &str, keyword: &str| {
        container_clamp_rule(order, property, json!({"kind":"keyword","value":keyword}))
    };
    for (label, rules, applies) in [
        (
            "a vertical scroll bar can consume inline space",
            vec![overflow_rule(4, "overflow-y", "scroll")],
            false,
        ),
        (
            "overlay is a legacy alias of auto, not proof of overlay scrollbars",
            vec![overflow_rule(4, "overflow-y", "overlay")],
            false,
        ),
        (
            "horizontal auto computes vertical visible to auto",
            vec![
                overflow_rule(4, "overflow-x", "auto"),
                overflow_rule(5, "overflow-y", "visible"),
            ],
            false,
        ),
        (
            "clip in both axes cannot create a scrollbar gutter",
            vec![
                overflow_rule(4, "overflow-x", "clip"),
                overflow_rule(5, "overflow-y", "visible"),
            ],
            true,
        ),
        (
            "a stable gutter with hidden block overflow reserves space for classic scrollbars",
            vec![
                overflow_rule(4, "overflow-y", "hidden"),
                overflow_rule(5, "scrollbar-gutter", "stable"),
            ],
            false,
        ),
        (
            "hidden block overflow with the automatic gutter reserves no scrollbar space",
            vec![
                overflow_rule(4, "overflow-y", "hidden"),
                overflow_rule(5, "scrollbar-gutter", "auto"),
            ],
            true,
        ),
        (
            "overflow-block aliases overflow-y in the proven horizontal writing mode",
            vec![overflow_rule(4, "overflow-block", "scroll")],
            false,
        ),
        (
            "scrollbar-width:none proves that even overflow:scroll has no gutter",
            vec![
                overflow_rule(4, "overflow-y", "scroll"),
                overflow_rule(5, "scrollbar-width", "none"),
            ],
            true,
        ),
        (
            "a stable gutter does not apply when both computed axes are non-scrollable",
            vec![
                overflow_rule(4, "overflow-x", "clip"),
                overflow_rule(5, "overflow-y", "visible"),
                overflow_rule(6, "scrollbar-gutter", "stable"),
            ],
            true,
        ),
    ] {
        let card = container_query_width_clamp_case(rules, 150.0);
        assert_eq!(
            matches!(width(&card), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
            applies,
            "{label}: {card:#?}"
        );
    }
}

#[test]
fn overlay_scrollbar_environment_proves_container_query_width_input() {
    let overflow_rule = |order: u32, property: &str, keyword: &str| {
        container_clamp_rule(order, property, json!({"kind":"keyword","value":keyword}))
    };
    let rules = || {
        vec![
            overflow_rule(4, "overflow-y", "scroll"),
            overflow_rule(5, "scrollbar-gutter", "stable"),
        ]
    };
    let mut overlay_values = InputValues::default();
    overlay_values.environment.scrollbar = Some(sm::ScrollbarEnvironment {
        kind: sm::ScrollbarType::Overlay,
        auto_thickness: None,
        thin_thickness: None,
    });
    let overlay = container_query_width_clamp_case_with_values(rules(), 150.0, overlay_values);
    assert!(
        matches!(width(&overlay), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "overlay scrollbars reserve no gutter even with overflow:scroll and stable: {overlay:#?}"
    );

    let mut classic_values = InputValues::default();
    classic_values.environment.scrollbar = Some(sm::ScrollbarEnvironment {
        kind: sm::ScrollbarType::Classic,
        auto_thickness: Some(15.0),
        thin_thickness: Some(11.0),
    });
    let classic = container_query_width_clamp_case_with_values(rules(), 150.0, classic_values);
    assert!(
        !matches!(width(&classic), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "a classic stable gutter consumes inline space even when its thickness is proven: {classic:#?}"
    );
}

#[test]
fn container_query_flex_item_width_requires_a_definite_minimum() {
    let shell_flex = || {
        rule(
            "r-shell-flex",
            ".shell",
            json!({"compounds":[class(&["shell"])]}),
            ([0, 1, 0], None, 1, false),
            "display",
            vec![json!({"cssProperty":"display","value":{"kind":"keyword","value":"flex"}})],
            json!(null),
        )
    };
    let shrink_zero =
        || container_clamp_rule(5, "flex-shrink", json!({"kind":"number","value":0.0}));

    let automatic_minimum =
        container_query_width_clamp_case(vec![shell_flex(), shrink_zero()], 150.0);
    assert!(
        !matches!(
            width(&automatic_minimum),
            Some(sm::StyleValue::Length { value, .. }) if *value == 42.0
        ),
        "min-width:auto can enlarge a flex item from its contents, even with flex-shrink:0: {automatic_minimum:#?}"
    );

    let definite_minimum = container_query_width_clamp_case(
        vec![
            shell_flex(),
            shrink_zero(),
            container_clamp_rule(
                6,
                "min-width",
                json!({"kind":"length","value":0.0,"unit":"px"}),
            ),
        ],
        150.0,
    );
    assert!(
        matches!(
            width(&definite_minimum),
            Some(sm::StyleValue::Length { value, .. }) if *value == 42.0
        ),
        "min-width:0 removes the content-based automatic minimum: {definite_minimum:#?}"
    );
}

#[test]
fn container_query_flex_basis_blocks_the_width_compile_time_proof() {
    assert_container_query_flex_input_blocks_the_width_compile_time_proof(
        "flex-basis",
        json!({"kind":"length","value":50.0,"unit":"px"}),
        "flex",
    );
}

#[test]
fn container_query_flex_growth_blocks_the_width_compile_time_proof() {
    assert_container_query_flex_input_blocks_the_width_compile_time_proof(
        "flex-grow",
        json!({"kind":"number","value":1.0}),
        "flex",
    );
}

#[test]
fn container_query_multi_keyword_flex_display_blocks_the_width_compile_time_proof() {
    assert_container_query_flex_input_blocks_the_width_compile_time_proof(
        "flex-grow",
        json!({"kind":"number","value":1.0}),
        "inline flex",
    );
}

#[test]
fn container_name_does_not_block_compile_time_container_width_proof() {
    // CSS Containment 3 §4.1: `container-name` assigns query container names and has no
    // layout effect of its own, so it must not invalidate compile-time width proofs for
    // named query containers.
    let css = r#"
        .panel { container-type: inline-size; container-name: panel; width: 400px; }
        @container panel (width > 200px) { .glyph { width: 120px; } }
    "#;
    let mut source = generated_source(css);
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let glyph = target(&expanded.model);
    assert!(
        matches!(
            style_value(&glyph, sm::StyleProperty::Width),
            Some(sm::StyleValue::Length {
                value,
                unit: sm::LengthUnit::Px
            }) if (*value - 120.0).abs() < 0.000001
        ),
        "container-name must not block compile-time named container width proof: {glyph:#?}"
    );
}

#[test]
fn unknown_ancestor_animation_cannot_change_container_writing_axes() {
    for (axis, proven) in [("", true), ("writing-mode: vertical-rl;", false)] {
        let mut source = generated_source(&format!(
            "
            body {{ animation: var(--effect); {axis} }}
            .panel {{ container-type: inline-size; container-name: outer; }}
            @container outer (width >= 540px) {{ .glyph {{ display: block; }} }}
        "
        ));
        close_static_document(&mut source);
        let expanded = expand_with_container_sizes(
            &source,
            Some(900.),
            BTreeMap::from([("dui-expand/root/0".into(), 540.)]),
        );
        let glyph = target(&expanded.model);
        let display = style_value(&glyph, sm::StyleProperty::Display);
        if proven {
            assert!(
                matches!(display, Some(sm::StyleValue::Keyword {value}) if value == "block"),
                "{display:?}"
            );
        } else {
            assert!(
                matches!(display, Some(sm::StyleValue::Unresolved { .. })),
                "{display:?}"
            );
        }
    }
}
