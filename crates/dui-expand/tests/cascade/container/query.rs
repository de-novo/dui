//! Conditions of container queries and the container they select.

use crate::support::cases::{expand, expand_with_container_sizes};
use crate::support::model::{
    class, close_static_document, declaration, element, model, nested_target,
};
use crate::support::rules::{generated_source, rule, width_rule};
use crate::support::values::{style_value, target, width};
use dui_core::source_model as sm;
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn container_query_case(
    query: Value,
    container_width: Value,
    with_container_type: bool,
) -> dui_expand::ExpandedModel {
    container_query_case_with_sizes(query, container_width, with_container_type, BTreeMap::new())
}

fn container_query_case_with_sizes(
    query: Value,
    container_width: Value,
    with_container_type: bool,
    proven_container_inline_sizes: BTreeMap<String, f64>,
) -> dui_expand::ExpandedModel {
    container_query_case_with_type(
        query,
        container_width,
        with_container_type.then_some("inline-size"),
        proven_container_inline_sizes,
    )
}

fn container_query_case_with_type(
    query: Value,
    container_width: Value,
    container_type: Option<&str>,
    proven_container_inline_sizes: BTreeMap<String, f64>,
) -> dui_expand::ExpandedModel {
    let mut rules = vec![width_rule(
        "r-width",
        json!({"compounds":[class(&["container"])]}),
        1,
        200.0,
    )];
    if !container_width.is_null() {
        rules[0]["declarations"][0]["longhands"][0]["value"] = container_width;
    }
    rules.push(rule(
        "r-display",
        ".container",
        json!({"compounds":[class(&["container"])]}),
        ([0, 1, 0], None, 2, false),
        "display",
        vec![json!({"cssProperty":"display","value":{"kind":"keyword","value":"block"}})],
        json!(null),
    ));
    if let Some(container_type) = container_type {
        rules.push(rule(
            "r-type",
            ".container",
            json!({"compounds":[class(&["container"])]}),
            ([0, 1, 0],
            None,
            3,
            false),
            "container-type",
            vec![json!({"cssProperty":"container-type","value":{"kind":"keyword","value":container_type}})],
            json!(null),
        ));
    }
    let mut queried = width_rule(
        "r-queried",
        json!({"compounds":[class(&["card"])]}),
        3,
        42.0,
    );
    queried["containers"] = json!([query]);
    rules.push(queried);
    rules.sort_by_key(|rule| rule["id"].as_str().map(str::to_owned));
    let target_decl = declaration("width", "width");
    let card = element("card@0", "div", "card", vec![], vec![target_decl]);
    let container = element("container@0", "div", "container", vec![card], vec![]);
    let root = element("root@0", "section", "shell", vec![container], vec![]);
    let mut source = model(root, rules, vec![]);
    close_static_document(&mut source);
    expand_with_container_sizes(&source, Some(800.0), proven_container_inline_sizes)
}

fn card_element(model: &sm::SourceModel) -> sm::Element {
    nested_target(model, &[0, 0])
}

#[test]
fn container_query_width_applies_when_the_container_size_proves_it() {
    let query = json!({"query":"(min-width: 150px)","minWidth":{"value":150.0,"unit":"px"}});
    let expanded = container_query_case(query, json!(null), true);
    let card = card_element(&expanded.model);
    assert!(
        matches!(width(&card), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "200px container satisfies min-width 150px, so the rule applies: {card:#?}"
    );
}

#[test]
fn container_query_width_does_not_apply_above_the_proven_container_size() {
    let query = json!({"query":"(min-width: 250px)","minWidth":{"value":250.0,"unit":"px"}});
    let expanded = container_query_case(query, json!(null), true);
    let card = card_element(&expanded.model);
    assert!(
        width(&card).is_none(),
        "200px container can never satisfy min-width 250px: {card:#?}"
    );
}

#[test]
fn container_query_never_matches_without_an_eligible_query_container() {
    let query = json!({"query":"(min-width: 150px)","minWidth":{"value":150.0,"unit":"px"}});
    let expanded = container_query_case(query, json!(null), false);
    let card = card_element(&expanded.model);
    assert!(
        width(&card).is_none(),
        "without container-type no ancestor is a query container, so the rule never applies: {card:#?}"
    );
}

#[test]
fn container_query_uncertain_nearest_container_blocks_an_outer_match() {
    let mut rules = vec![
        width_rule(
            "r-outer-width",
            json!({"compounds":[class(&["outer"])]}),
            1,
            200.0,
        ),
        width_rule(
            "r-inner-width",
            json!({"compounds":[class(&["inner"])]}),
            2,
            100.0,
        ),
        rule(
            "r-outer-type",
            ".outer",
            json!({"compounds":[class(&["outer"])]}),
            ([0, 1, 0], None, 3, false),
            "container-type",
            vec![
                json!({"cssProperty":"container-type","value":{"kind":"keyword","value":"inline-size"}}),
            ],
            json!(null),
        ),
    ];
    let mut uncertain_inner_type = rule(
        "r-inner-type",
        ".inner",
        json!({"compounds":[class(&["inner"])]}),
        ([0, 1, 0], None, 4, false),
        "container-type",
        vec![
            json!({"cssProperty":"container-type","value":{"kind":"keyword","value":"inline-size"}}),
        ],
        json!(null),
    );
    uncertain_inner_type["when"] =
        json!([{"query":"(unknown)","unsupported":["media-feature:unknown"]}]);
    rules.push(uncertain_inner_type);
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
    let inner = element("inner@0", "div", "inner", vec![card], vec![]);
    let outer = element("outer@0", "div", "outer", vec![inner], vec![]);
    let root = element("root@0", "section", "shell", vec![outer], vec![]);
    let mut source = model(root, rules, vec![]);
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let card = nested_target(&expanded.model, &[0, 0, 0]);
    assert!(
        matches!(
            width(&card),
            Some(sm::StyleValue::Unresolved { reason, .. })
                if reason.contains("eligibility of an ancestor as query container is unproven")
        ),
        "an uncertain nearer ancestor cannot be skipped in favor of the outer container: {card:#?}"
    );
}

#[test]
fn container_query_stays_unresolved_with_named_evidence_when_size_is_unproven() {
    let query = json!({"query":"(min-width: 150px)","minWidth":{"value":150.0,"unit":"px"}});
    let expanded = container_query_case(
        query,
        json!({"kind":"length","value":50.0,"unit":"percent"}),
        true,
    );
    let card = card_element(&expanded.model);
    assert!(
        matches!(
            width(&card),
            Some(sm::StyleValue::Unresolved { reason, .. })
                if reason.contains("content-box inline size")
        ),
        "a percentage container width is not compile-time proof, so the named evidence must surface: {card:#?}"
    );
}

#[test]
fn container_query_uses_layout_proven_input_width() {
    let query = json!({"query":"(min-width: 150px)","minWidth":{"value":150.0,"unit":"px"}});
    let expanded = container_query_case_with_sizes(
        query,
        json!({"kind":"length","value":50.0,"unit":"percent"}),
        true,
        BTreeMap::from([("dui-expand/root/1".to_owned(), 200.0)]),
    );
    let card = card_element(&expanded.model);
    assert!(
        matches!(width(&card), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "the shell-proven 200px input must decide the query even though compile-time width is unproven: {card:#?}"
    );
}

#[test]
fn container_query_range_comparison_keeps_strict_edges() {
    let query = json!({
        "query":"(width > 200px)",
        "logic":{
            "type":"width",
            "minWidth":{"value":200.0,"unit":"px"},
            "minWidthExclusive":true
        }
    });
    let at_edge = container_query_case_with_sizes(
        query.clone(),
        json!({"kind":"length","value":50.0,"unit":"percent"}),
        true,
        BTreeMap::from([("dui-expand/root/1".to_owned(), 200.0)]),
    );
    assert!(
        width(&card_element(&at_edge.model)).is_none(),
        "200px does not satisfy a strict width > 200px query: {at_edge:#?}"
    );
    let above_edge = container_query_case_with_sizes(
        query,
        json!({"kind":"length","value":50.0,"unit":"percent"}),
        true,
        BTreeMap::from([("dui-expand/root/1".to_owned(), 200.5)]),
    );
    assert!(
        matches!(
            width(&card_element(&above_edge.model)),
            Some(sm::StyleValue::Length { value, .. }) if *value == 42.0
        ),
        "200.5px satisfies the strict query: {above_edge:#?}"
    );
}

#[test]
fn container_query_not_and_or_use_tri_state_width_leaves() {
    let width_leaf = |min: f64| json!({"type":"width","minWidth":{"value":min,"unit":"px"}});
    for (logic, applies, label) in [
        (
            json!({"type":"not","query":width_leaf(250.0)}),
            true,
            "not false is true",
        ),
        (
            json!({"type":"not","query":width_leaf(150.0)}),
            false,
            "not true is false",
        ),
        (
            json!({"type":"or","queries":[width_leaf(250.0),width_leaf(150.0)]}),
            true,
            "one true disjunct is enough",
        ),
        (
            json!({"type":"and","queries":[width_leaf(150.0),width_leaf(250.0)]}),
            false,
            "one false conjunct is enough",
        ),
    ] {
        let query = json!({"query":"boolean fixture","logic":logic});
        let expanded = container_query_case(query, json!(null), true);
        let card = card_element(&expanded.model);
        assert_eq!(
            matches!(width(&card), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
            applies,
            "{label}: {card:#?}"
        );
    }
}

#[test]
fn container_query_negative_width_bounds_follow_range_semantics() {
    for (logic, applies, label) in [
        (
            json!({"type":"width","minWidth":{"value":-100.0,"unit":"px"}}),
            true,
            "every nonnegative width is greater than or equal to a negative bound",
        ),
        (
            json!({"type":"width","maxWidth":{"value":-100.0,"unit":"px"}}),
            false,
            "a nonnegative width is never less than or equal to a negative bound",
        ),
    ] {
        let query = json!({"query":"negative range fixture","logic":logic});
        let expanded = container_query_case(query, json!(null), true);
        let card = card_element(&expanded.model);
        assert_eq!(
            matches!(width(&card), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
            applies,
            "{label}: {card:#?}"
        );
    }
}

#[test]
fn container_query_block_axis_features_select_only_size_containers() {
    let query = || {
        json!({"query":"(min-width: 150px) or (height > 10px)","logic":{
            "type":"or","queries":[
                {"type":"width","minWidth":{"value":150.0,"unit":"px"}},
                {"type":"unsupported","reason":"container-feature:height > 10px"}
            ]
        },"unsupported":["container-feature:height > 10px"]})
    };
    let inline = container_query_case(query(), json!(null), true);
    assert!(
        !matches!(
            width(&card_element(&inline.model)),
            Some(sm::StyleValue::Length { value, .. }) if *value == 42.0
        ),
        "an inline-size container is not eligible for a height feature, even in a true width disjunct: {inline:#?}"
    );
    let full = container_query_case_with_type(query(), json!(null), Some("size"), BTreeMap::new());
    assert!(
        matches!(
            width(&card_element(&full.model)),
            Some(sm::StyleValue::Length { value, .. }) if *value == 42.0
        ),
        "a size container is eligible for both features, so the true width disjunct decides: {full:#?}"
    );

    let value_first_height = json!({"query":"(min-width: 150px) or (100px < height < 200px)","logic":{
        "type":"or","queries":[
            {"type":"width","minWidth":{"value":150.0,"unit":"px"}},
            {"type":"unsupported","reason":"container-feature:100px < height < 200px"}
        ]
    },"unsupported":["container-feature:100px < height < 200px"]});
    let inline = container_query_case(value_first_height, json!(null), true);
    assert!(
        !matches!(
            width(&card_element(&inline.model)),
            Some(sm::StyleValue::Length { value, .. }) if *value == 42.0
        ),
        "value-first range syntax still names a block-axis height feature: {inline:#?}"
    );

    let escaped_height = json!({"query":"(min-width: 150px) or (\\68 eight > 10px)","logic":{
        "type":"or","queries":[
            {"type":"width","minWidth":{"value":150.0,"unit":"px"}},
            {"type":"unsupported","reason":"container-feature:\\68 eight > 10px"}
        ]
    },"unsupported":["container-feature:\\68 eight > 10px"]});
    let inline = container_query_case(escaped_height.clone(), json!(null), true);
    assert!(
        !matches!(
            width(&card_element(&inline.model)),
            Some(sm::StyleValue::Length { value, .. }) if *value == 42.0
        ),
        "the escaped identifier \\68 eight decodes to the block-axis height feature: {inline:#?}"
    );
    let full =
        container_query_case_with_type(escaped_height, json!(null), Some("size"), BTreeMap::new());
    assert!(
        matches!(
            width(&card_element(&full.model)),
            Some(sm::StyleValue::Length { value, .. }) if *value == 42.0
        ),
        "a size container remains eligible for the escaped height feature: {full:#?}"
    );
}

#[test]
fn named_container_uses_evaluated_spread_evidence() {
    for (spread, closed) in [
        (json!({"kind":"literal","value":{"title":"example"}}), true),
        (
            json!({"kind":"literal","value":{"style":{"--gap":"2px"}}}),
            true,
        ),
        (
            json!({"kind":"literal","value":{"style":{"writingMode":"vertical-rl"}}}),
            false,
        ),
        (
            json!({"kind":"object","properties":{"style":{"kind":"object","properties":{"direction":{"kind":"opaque","text":"unknown"}}}}}),
            false,
        ),
        (json!({"kind":"opaque","text":"unknown"}), false),
        (
            json!({"kind":"literal","value":{"style":{"containerType":"normal"}}}),
            false,
        ),
    ] {
        let mut source = generated_source(
            "
            .panel { container-type: inline-size; container-name: outer; }
            .glyph { display: none; }
            @container outer (width >= 540px) { .glyph { display: block; } }
        ",
        );
        close_static_document(&mut source);
        let sm::Node::Element(panel) = &mut source.components[0].root else {
            panic!("panel")
        };
        panel.prop_sources = vec![serde_json::from_value(spread).expect("spread")];
        for (size, expected) in [(539., "none"), (540., "block")] {
            let expanded = expand_with_container_sizes(
                &source,
                Some(900.),
                BTreeMap::from([("dui-expand/root/0".into(), size)]),
            );
            let glyph = target(&expanded.model);
            let display = style_value(&glyph, sm::StyleProperty::Display);
            if closed {
                assert!(
                    matches!(display, Some(sm::StyleValue::Keyword { value }) if value == expected),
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
}
