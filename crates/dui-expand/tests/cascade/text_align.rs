//! Text alignment and its presentational hints.

use crate::support::cases::expand;
use crate::support::model::{class, direct_declaration, element, location, model, nested_target};
use crate::support::rules::{rule, width_rule};
use dui_core::source_model as sm;
use serde_json::{Value, json};

fn text_align_rule(id: &str, class_name: &str, order: u32, value: &str) -> Value {
    rule(
        id,
        "test",
        json!({"compounds":[class(&[class_name])]}),
        ([0, 1, 0], None, order, false),
        "text-align",
        vec![json!({"cssProperty":"text-align","value":{"kind":"keyword","value":value}})],
        json!(null),
    )
}

fn text_align_match_parent_case(rules: Vec<Value>, root_style: Vec<Value>) -> sm::Element {
    let child = element("child@0", "li", "child", vec![], vec![]);
    let mut root = element("root@0", "section", "shell", vec![child], vec![]);
    root["style"] = json!(root_style);
    let expanded = expand(&model(root, rules, vec![]), Some(800.0));
    nested_target(&expanded.model, &[0])
}

fn text_align_value(element: &sm::Element) -> Option<&sm::StyleValue> {
    element
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::TextAlign)
        .map(|declaration| &declaration.value)
}

#[test]
fn text_align_match_parent_uses_a_centered_parent_computed_value() {
    let child = text_align_match_parent_case(
        vec![
            text_align_rule("r1", "shell", 1, "center"),
            text_align_rule("r2", "child", 2, "match-parent"),
        ],
        vec![],
    );
    assert!(
        matches!(text_align_value(&child), Some(sm::StyleValue::Keyword { value }) if value == "center"),
        "{child:#?}"
    );
}

#[test]
fn text_align_match_parent_maps_start_through_ltr_direction_to_left() {
    let child = text_align_match_parent_case(
        vec![text_align_rule("r1", "child", 1, "match-parent")],
        vec![
            direct_declaration(
                "writingDirection",
                json!({"kind":"keyword","value":"ltr"}),
                "direction:ltr;",
            ),
            direct_declaration(
                "textAlign",
                json!({"kind":"keyword","value":"start"}),
                "text-align:start;",
            ),
        ],
    );
    assert!(
        matches!(text_align_value(&child), Some(sm::StyleValue::Keyword { value }) if value == "left"),
        "{child:#?}"
    );
}

fn ltr_start_root_style() -> Vec<Value> {
    vec![
        direct_declaration(
            "writingDirection",
            json!({"kind":"keyword","value":"ltr"}),
            "direction:ltr;",
        ),
        direct_declaration(
            "textAlign",
            json!({"kind":"keyword","value":"start"}),
            "text-align:start;",
        ),
    ]
}

#[test]
fn prefixed_match_parent_computes_like_match_parent() {
    let child = text_align_match_parent_case(
        vec![text_align_rule("r1", "child", 1, "-webkit-match-parent")],
        ltr_start_root_style(),
    );
    assert!(
        matches!(text_align_value(&child), Some(sm::StyleValue::Keyword { value }) if value == "left"),
        "{child:#?}"
    );
}

#[test]
fn an_unrepresentable_text_align_winner_never_falls_back_to_a_concrete_value() {
    let child = text_align_match_parent_case(
        vec![text_align_rule("r1", "child", 1, "-x-unmodeled-alignment")],
        ltr_start_root_style(),
    );
    let Some(sm::StyleValue::Unresolved { text, reason, .. }) = text_align_value(&child) else {
        panic!("the unrepresentable inherited winner must remain unresolved: {child:#?}")
    };
    assert_eq!(text.as_str(), "text-align:x");
    assert_eq!(
        reason.as_str(),
        "the winning built-CSS text-align keyword `-x-unmodeled-alignment` for `text-align` is outside the union model vocabulary of `textAlign`"
    );
}

#[test]
fn text_align_match_parent_maps_start_through_rtl_direction_to_right() {
    let child = text_align_match_parent_case(
        vec![text_align_rule("r1", "child", 1, "match-parent")],
        vec![
            direct_declaration(
                "writingDirection",
                json!({"kind":"keyword","value":"rtl"}),
                "direction:rtl;",
            ),
            direct_declaration(
                "textAlign",
                json!({"kind":"keyword","value":"start"}),
                "text-align:start;",
            ),
        ],
    );
    assert!(
        matches!(text_align_value(&child), Some(sm::StyleValue::Keyword { value }) if value == "right"),
        "{child:#?}"
    );
}

#[test]
fn text_align_match_parent_uses_static_document_initial_alignment() {
    let child = element("child@0", "li", "child", vec![], vec![]);
    let section = element("section@0", "section", "shell", vec![child], vec![]);
    let fragment =
        json!({"kind":"fragment","id":"fragment@0","children":[section],"location":location()});
    let mut source = model(
        fragment,
        vec![width_rule(
            "r1",
            json!({"compounds":[class(&["unused"])]}),
            1,
            1.0,
        )],
        vec![],
    );
    source.document_style = serde_json::from_value(json!({
        "mountAncestors":[
            {"tag":"html","closed":true,"classes":[],"attributes":{"dir":"ltr"},"location":location()},
            {"tag":"body","closed":true,"classes":[],"attributes":{},"location":location()}
        ]
    }))
    .expect("document style");
    let expanded = expand(&source, Some(800.0));
    let child = nested_target(&expanded.model, &[0]);
    assert!(
        matches!(text_align_value(&child), Some(sm::StyleValue::Keyword { value }) if value == "start"),
        "{child:#?}"
    );
}

#[test]
fn text_align_match_parent_is_unresolved_when_the_parent_direction_is_unproven() {
    let child = text_align_match_parent_case(
        vec![text_align_rule("r1", "child", 1, "match-parent")],
        vec![
            direct_declaration(
                "writingDirection",
                json!({"kind":"unresolved","text":"var(--direction)","reason":"test uncertainty"}),
                "direction:var(--direction);",
            ),
            direct_declaration(
                "textAlign",
                json!({"kind":"keyword","value":"start"}),
                "text-align:start;",
            ),
        ],
    );
    assert!(
        matches!(text_align_value(&child), Some(sm::StyleValue::Unresolved { reason, .. }) if reason == "Cannot prove the parent computed value for text-align: match-parent"),
        "{child:#?}"
    );
}

#[test]
fn text_align_match_parent_is_unresolved_when_the_parent_value_is_unproven() {
    let child = text_align_match_parent_case(
        vec![text_align_rule("r1", "child", 1, "match-parent")],
        vec![direct_declaration(
            "textAlign",
            json!({"kind":"unresolved","text":"var(--align)","reason":"test uncertainty"}),
            "text-align:var(--align);",
        )],
    );
    assert!(
        matches!(text_align_value(&child), Some(sm::StyleValue::Unresolved { reason, .. }) if reason == "Cannot prove the parent computed value for text-align: match-parent"),
        "{child:#?}"
    );
}

fn table_text_align_case(table_style: Vec<Value>) -> sm::Element {
    let th = element("th@0", "th", "cell", vec![], vec![]);
    let tr = element("tr@0", "tr", "row", vec![th], vec![]);
    let mut table = element("table@0", "table", "table", vec![tr], vec![]);
    table["style"] = json!(table_style);
    let mut source = model(
        table,
        vec![width_rule(
            "r1",
            json!({"compounds":[class(&["unused"])]}),
            1,
            1.0,
        )],
        vec![],
    );
    source.document_style = serde_json::from_value(json!({
        "mountAncestors":[
            {"tag":"html","closed":true,"classes":[],"attributes":{},"location":location()},
            {"tag":"body","closed":true,"classes":[],"attributes":{},"location":location()}
        ]
    }))
    .expect("document style");
    let expanded = expand(&source, Some(800.0));
    nested_target(&expanded.model, &[0, 0])
}

#[test]
fn th_user_agent_center_applies_only_when_the_parent_alignment_is_initial() {
    let th = table_text_align_case(vec![]);
    let values = th
        .style
        .iter()
        .filter(|declaration| declaration.property == sm::StyleProperty::TextAlign)
        .collect::<Vec<_>>();
    assert_eq!(values.len(), 1, "{th:#?}");
    assert!(
        matches!(values[0].value, sm::StyleValue::Keyword { ref value } if value == "center"),
        "{th:#?}"
    );

    let th = table_text_align_case(vec![direct_declaration(
        "textAlign",
        json!({"kind":"keyword","value":"left"}),
        "text-align:left;",
    )]);
    let values = th
        .style
        .iter()
        .filter(|declaration| declaration.property == sm::StyleProperty::TextAlign)
        .collect::<Vec<_>>();
    assert_eq!(values.len(), 1, "{th:#?}");
    assert!(
        matches!(values[0].value, sm::StyleValue::Keyword { ref value } if value == "left"),
        "{th:#?}"
    );
}

fn text_align_of(element: &sm::Element) -> Option<&sm::StyleValue> {
    element
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::TextAlign)
        .map(|declaration| &declaration.value)
}

fn align_hint_case(tag: &str, align: Value) -> sm::Element {
    let label = element("label@0", "span", "label", vec![], vec![]);
    let mut hinted = element("hinted@0", tag, "hinted", vec![label], vec![]);
    hinted["props"]["align"] = align;
    let root = element("root@0", "section", "shell", vec![hinted], vec![]);
    let rules = vec![width_rule(
        "r-unused",
        json!({"compounds":[class(&["unused"])]}),
        1,
        42.0,
    )];
    let expanded = expand(&model(root, rules, vec![]), Some(800.0));
    nested_target(&expanded.model, &[0])
}

#[test]
fn html_align_presentational_hint_maps_to_text_align_per_element_kind() {
    for (tag, raw, expected) in [
        ("x-pager", "center", "center"),
        ("x-pager", "End", "end"),
        ("h2", "middle", "center"),
        ("th", "justify", "justify"),
    ] {
        let hinted = align_hint_case(tag, json!({"kind":"literal","value":raw}));
        assert!(
            matches!(text_align_of(&hinted), Some(sm::StyleValue::Keyword { value }) if value == expected),
            "{tag} align={raw} must be text-align {expected}: {hinted:#?}"
        );
    }
    for (tag, raw, expected) in [
        ("div", "middle", "-webkit-center"),
        ("td", "left", "-webkit-left"),
        ("p", "right", "-webkit-right"),
    ] {
        let block = align_hint_case(tag, json!({"kind":"literal","value":raw}));
        assert!(
            matches!(text_align_of(&block), Some(sm::StyleValue::Keyword { value }) if value == expected),
            "{tag} align={raw} must be a concrete {expected}: {block:#?}"
        );
        let child = match block.children.first() {
            Some(sm::Node::Element(child)) => child,
            _ => panic!("hinted element keeps its child: {block:#?}"),
        };
        assert!(
            matches!(text_align_of(child), Some(sm::StyleValue::Keyword { value }) if value == expected),
            "{tag} align={raw} inherits as {expected}: {child:#?}"
        );
    }
    let button = align_hint_case("button", json!({"kind":"literal","value":"left"}));
    assert!(
        !matches!(text_align_of(&button), Some(sm::StyleValue::Keyword { value }) if value == "left"),
        "form controls ignore align: {button:#?}"
    );
    let unknown = align_hint_case("x-pager", json!({"kind":"opaque","text":"position"}));
    let child = match unknown.children.first() {
        Some(sm::Node::Element(child)) => child.clone(),
        _ => panic!("hinted element keeps its child: {unknown:#?}"),
    };
    for element in [&unknown, &child] {
        assert!(
            !matches!(text_align_of(element), Some(sm::StyleValue::Keyword { .. })),
            "an unknown align value never yields a concrete alignment, own or inherited: {element:#?}"
        );
    }
}
