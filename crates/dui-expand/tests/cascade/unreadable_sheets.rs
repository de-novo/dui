//! Winners beside a stylesheet whose rules could not be read.

use crate::support::cases::expand;
use crate::support::model::{class, declaration, element, location, model};
use crate::support::rules::{rule, unbounded_unknown_sheet, width_rule, with_unknown_sheets};
use crate::support::values::{display_of, opacity, target, width};
use dui_core::source_model as sm;
use serde_json::{Value, json};

const UNREADABLE_STYLESHEET: &str = "unreadable stylesheet: an author stylesheet whose rules could not be read may override this value";

fn narrow_media_unknown_sheet() -> Value {
    json!([{"position":0,"reason":"no CSSOM sheet",
        "when":[{"query":"(max-width: 600px)","maxWidth":{"value":600,"unit":"px"}}]}])
}

fn unreadable_reason(value: Option<&sm::StyleValue>) -> Option<&str> {
    match value {
        Some(sm::StyleValue::Unresolved { reason, .. }) => Some(reason.as_str()),
        _ => None,
    }
}

fn card_width_case(
    rules: Vec<Value>,
    layers: Vec<Value>,
    sheets: Value,
    width_px: f64,
) -> (dui_expand::ExpandedModel, sm::Element) {
    let target_node = element(
        "target@0",
        "div",
        "card",
        vec![],
        vec![declaration("width", "width")],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = with_unknown_sheets(model(root, rules, layers), sheets);
    let expanded = expand(&source, Some(width_px));
    let target = target(&expanded.model);
    (expanded, target)
}

#[test]
fn unreadable_sheet_keeps_an_overridable_winner_unresolved_with_its_reason() {
    let readable = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let (expanded, target) =
        card_width_case(vec![readable], vec![], unbounded_unknown_sheet(), 800.0);
    assert_eq!(
        unreadable_reason(width(&target)),
        Some(UNREADABLE_STYLESHEET)
    );
    let report = &expanded.report.built_css_cascade;
    assert_eq!(
        report.still_unresolved_by_reason.get(UNREADABLE_STYLESHEET),
        Some(&1)
    );
    let row = report
        .rows
        .iter()
        .find(|row| row.property == sm::StyleProperty::Width && row.outcome == "unresolved")
        .expect("width row");
    assert!(
        row.reasons.iter().any(|reason| reason
            .starts_with("unreadable stylesheet: document position 0")
            && reason.contains("remote.css")),
        "the row names the unread sheet: {:?}",
        row.reasons
    );
}

fn inherited_line_height_case(sheets: Value) -> Option<sm::StyleValue> {
    let target_node = element(
        "target@0",
        "div",
        "card",
        vec![],
        vec![declaration("lineHeight", "line-height")],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    // The only known rule matches no element, so no known rule declares line-height.
    let unmatched = width_rule("r1", json!({"compounds":[class(&["other"])]}), 1, 42.0);
    let source = with_unknown_sheets(model(root, vec![unmatched], vec![]), sheets);
    let expanded = expand(&source, Some(800.0));
    target(&expanded.model)
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::LineHeight)
        .map(|declaration| declaration.value.clone())
}

#[test]
fn unreadable_sheet_leaves_the_inherited_initial_value_unproven() {
    assert!(
        matches!(inherited_line_height_case(json!([])), Some(sm::StyleValue::Keyword { ref value }) if value == "normal"),
        "without an unknown sheet the initial value is inherited"
    );
    // An unknown sheet may declare the inherited property on any ancestor.
    assert_eq!(
        unreadable_reason(inherited_line_height_case(unbounded_unknown_sheet()).as_ref()),
        Some(UNREADABLE_STYLESHEET)
    );
    // A sheet whose media bound is proven false does not unprove it.
    assert!(matches!(
        inherited_line_height_case(narrow_media_unknown_sheet()),
        Some(sm::StyleValue::Keyword { ref value }) if value == "normal"
    ));
}

#[test]
fn readable_winner_resolves_where_the_unreadable_sheet_media_is_proven_false() {
    let readable = || width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let (a, wide) = card_width_case(
        vec![readable()],
        vec![],
        narrow_media_unknown_sheet(),
        800.0,
    );
    assert_eq!(a.report.built_css_cascade.unknown_sheet_count, Some(0));
    assert!(
        matches!(width(&wide), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "the unread sheet cannot apply at 800px: {:?}",
        width(&wide)
    );
    let (b, narrow) = card_width_case(
        vec![readable()],
        vec![],
        narrow_media_unknown_sheet(),
        390.0,
    );
    assert_eq!(b.report.built_css_cascade.unknown_sheet_count, Some(1));
    assert_eq!(
        unreadable_reason(width(&narrow)),
        Some(UNREADABLE_STYLESHEET)
    );
}

#[test]
fn unknown_media_does_not_bound_an_unreadable_sheet() {
    let readable = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let sheets = json!([{"position":0,"reason":"no CSSOM sheet",
        "when":[{"query":"(unknown-feature: fast)","unsupported":["media-feature:unknown-feature: fast"]}]}]);
    let (c, target) = card_width_case(vec![readable], vec![], sheets, 800.0);
    assert_eq!(c.report.built_css_cascade.unknown_sheet_count, Some(1));
    assert_eq!(
        unreadable_reason(width(&target)),
        Some(UNREADABLE_STYLESHEET)
    );
}

#[test]
fn print_media_is_proven_false_on_the_screen_medium() {
    let readable = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let sheets = json!([{"position":0,"reason":"no CSSOM sheet",
        "when":[{"query":"print","unsupported":["media-feature:print"]}]}]);
    let (_, target) = card_width_case(vec![readable], vec![], sheets, 800.0);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "a print-only unknown sheet cannot apply on screen: {:?}",
        width(&target)
    );
}

#[test]
fn a_print_only_later_winner_does_not_conflict_with_the_screen_winner() {
    let screen = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let mut print = width_rule("r2", json!({"compounds":[class(&["card"])]}), 2, 10.0);
    print["when"] = json!([{"query":"print","unsupported":["media-feature:print"]}]);
    let (_, target) = card_width_case(vec![screen, print], vec![], json!([]), 800.0);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "the print-only rule cannot override on screen: {:?}",
        width(&target)
    );
}

#[test]
fn author_important_and_earliest_layer_winners_stay_unresolved_beside_an_unreadable_sheet() {
    // The unread sheet precedes the readable rule in document order. Position does not
    // bound it: its rules may be more specific, important, or in an earlier layer.
    let mut layered_important = rule(
        "r1",
        ".card",
        json!({"compounds":[class(&["card"])]}),
        ([1, 0, 0], Some("base"), 9, true),
        "width",
        vec![json!({"cssProperty":"width","value":{"kind":"length","value":42,"unit":"px"}})],
        json!(null),
    );
    layered_important["declarations"][0]["important"] = json!(true);
    let unlayered_important = rule(
        "r2",
        ".card",
        json!({"compounds":[class(&["card"])]}),
        ([1, 0, 0], None, 10, true),
        "width",
        vec![json!({"cssProperty":"width","value":{"kind":"length","value":7,"unit":"px"}})],
        json!(null),
    );
    let layers = vec![json!({"name":"base","order":0})];
    let (_, without_unknown) = card_width_case(
        vec![layered_important.clone(), unlayered_important.clone()],
        layers.clone(),
        json!([]),
        800.0,
    );
    assert!(
        matches!(width(&without_unknown), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "readable-only cascade proves the earliest important layer: {:?}",
        width(&without_unknown)
    );
    let (_, target) = card_width_case(
        vec![layered_important, unlayered_important],
        layers,
        unbounded_unknown_sheet(),
        800.0,
    );
    assert_eq!(
        unreadable_reason(width(&target)),
        Some(UNREADABLE_STYLESHEET)
    );
}

#[test]
fn user_agent_important_winner_is_proven_beside_an_unreadable_sheet() {
    let mut ua_important = rule(
        "ua-r1",
        "div",
        json!({"compounds":[{"tag":"div"}]}),
        ([0, 0, 1], None, 1, true),
        "width",
        vec![json!({"cssProperty":"width","value":{"kind":"length","value":42,"unit":"px"}})],
        json!(null),
    );
    ua_important["declarations"][0]["from"]["syntax"] = json!("userAgent");
    let author = width_rule("r2", json!({"compounds":[class(&["card"])]}), 2, 7.0);
    let (_, target) = card_width_case(
        vec![author, ua_important],
        vec![],
        unbounded_unknown_sheet(),
        800.0,
    );
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "no author rule outranks user-agent !important: {:?}",
        width(&target)
    );
}

#[test]
fn element_attached_declarations_follow_the_unreadable_sheet_bound() {
    let inline = json!({
        "property":"opacity","value":{"kind":"number","value":0.5},
        "from":{"syntax":"inline","text":"opacity: 0.5","location":location()},
    });
    let readable = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let case_at = |sheets: Value, width_px: f64| {
        let target_node = element("target@0", "div", "card", vec![], vec![inline.clone()]);
        let root = element("root@0", "section", "shell", vec![target_node], vec![]);
        let source = with_unknown_sheets(model(root, vec![readable.clone()], vec![]), sheets);
        target(&expand(&source, Some(width_px)).model)
    };
    let bounded_out = case_at(narrow_media_unknown_sheet(), 800.0);
    assert!(
        matches!(opacity(&bounded_out), Some(sm::StyleValue::Number { value }) if *value == 0.5),
        "{:?}",
        opacity(&bounded_out)
    );
    let applies = case_at(narrow_media_unknown_sheet(), 390.0);
    assert_eq!(
        unreadable_reason(opacity(&applies)),
        Some(UNREADABLE_STYLESHEET)
    );
}

fn display_rule(id: &str, order: u32, important: bool, value: &str) -> Value {
    rule(
        id,
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, order, important),
        "display",
        vec![json!({"cssProperty":"display","value":{"kind":"keyword","value":value}})],
        json!(null),
    )
}

fn inline_display_case(inline_important: bool, display_rule_value: Value) -> sm::Element {
    let inline_display = json!({
        "property":"display","value":{"kind":"keyword","value":"contents"},
        "important":inline_important,
        "from":{"syntax":"inline","text":"display: contents","location":location()},
    });
    let target_node = element("target@0", "div", "card", vec![], vec![inline_display]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model(root, vec![display_rule_value], vec![]);
    target(&expand(&source, Some(390.0)).model)
}

#[test]
fn author_important_outranks_inline_normal_but_not_inline_important() {
    let normal_target = inline_display_case(false, display_rule("r1", 1, false, "none"));
    assert!(
        matches!(
            display_of(&normal_target),
            Some(sm::StyleValue::Keyword { value }) if value == "contents"
        ),
        "author normal rules lose to inline normal declarations: {normal_target:#?}"
    );

    let important_target = inline_display_case(false, display_rule("r1", 1, true, "none"));
    assert!(
        matches!(
            display_of(&important_target),
            Some(sm::StyleValue::Keyword { value }) if value == "none"
        ),
        "author important rules outrank inline normal declarations: {important_target:#?}"
    );

    let inline_important_target = inline_display_case(true, display_rule("r1", 1, true, "none"));
    assert!(
        matches!(
            display_of(&inline_important_target),
            Some(sm::StyleValue::Keyword { value }) if value == "contents"
        ),
        "inline important declarations outrank author important rules: {inline_important_target:#?}"
    );
}

#[test]
fn inline_important_is_proven_beside_an_unreadable_sheet_while_inline_normal_is_not() {
    let inline_color = json!({
        "property":"color","value":{"kind":"color","value":"#ff0000"},"important":true,
        "from":{"syntax":"inline","text":"color: red","location":location()},
    });
    let inline_width = json!({
        "property":"width","value":{"kind":"length","value":10,"unit":"px"},"important":false,
        "from":{"syntax":"inline","text":"width: 10px","location":location()},
    });
    let target_node = element(
        "target@0",
        "div",
        "card",
        vec![],
        vec![inline_color, inline_width],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let unmatched = width_rule("r1", json!({"compounds":[class(&["other"])]}), 1, 42.0);
    let mut source = with_unknown_sheets(
        model(root, vec![unmatched], vec![]),
        unbounded_unknown_sheet(),
    );
    source.extractor.name = "dui-lang-html".into();
    let target = target(&expand(&source, Some(800.0)).model);
    let color = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::Color)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(color, Some(sm::StyleValue::Color { value, .. }) if value == "#ff0000"),
        "author rules cannot outrank inline !important: {color:?}"
    );
    assert_eq!(
        unreadable_reason(width(&target)),
        Some(UNREADABLE_STYLESHEET)
    );
}

#[test]
fn user_agent_important_outranks_inline_important_even_beside_an_unreadable_sheet() {
    let inline_display = json!({
        "property":"display","value":{"kind":"keyword","value":"block"},"important":true,
        "from":{"syntax":"inline","text":"display: block","location":location()},
    });
    let mut target_node = element("target@0", "input", "card", vec![], vec![inline_display]);
    target_node["props"]["type"] = json!({"kind":"literal","value":"hidden"});
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let unmatched = width_rule("r1", json!({"compounds":[class(&["other"])]}), 1, 42.0);
    let mut source = with_unknown_sheets(
        model(root, vec![unmatched], vec![]),
        unbounded_unknown_sheet(),
    );
    source.extractor.name = "dui-lang-html".into();
    let target = target(&expand(&source, Some(800.0)).model);
    assert!(
        matches!(
            display_of(&target),
            Some(sm::StyleValue::Keyword { value }) if value == "none"
        ),
        "the hidden-input user-agent !important rule wins regardless of unknown author sheets: {target:#?}"
    );
}
