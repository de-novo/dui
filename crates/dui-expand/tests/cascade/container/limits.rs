//! Width limits and padding of query containers.

use crate::support::cases::{container_query_width_clamp_case, expand};
use crate::support::model::{
    class, close_static_document, declaration, element, model, nested_target,
};
use crate::support::rules::{container_clamp_rule, rule, width_rule};
use crate::support::values::width;
use dui_core::source_model as sm;
use serde_json::json;

#[test]
fn container_query_width_limits_apply_max_before_min_and_none_has_no_limit() {
    let conflicted = container_query_width_clamp_case(
        vec![
            container_clamp_rule(
                3,
                "max-width",
                json!({"kind":"length","value":180.0,"unit":"px"}),
            ),
            container_clamp_rule(
                4,
                "min-width",
                json!({"kind":"length","value":190.0,"unit":"px"}),
            ),
        ],
        185.0,
    );
    assert!(
        matches!(width(&conflicted), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "width 200 clamps to max 180, then min 190 wins the conflict: {conflicted:#?}"
    );

    let unlimited = container_query_width_clamp_case(
        vec![container_clamp_rule(
            3,
            "max-width",
            json!({"kind":"keyword","value":"none"}),
        )],
        150.0,
    );
    assert!(
        matches!(width(&unlimited), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "max-width:none imposes no limit on the 200px width: {unlimited:#?}"
    );
}

#[test]
fn container_query_border_box_min_width_clamps_before_padding_is_subtracted() {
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
            "r-sizing",
            2,
            "box-sizing",
            json!({"kind":"keyword","value":"border-box"}),
        ),
        class_rule(
            "r-padding-left",
            3,
            "padding-left",
            json!({"kind":"length","value":10.0,"unit":"px"}),
        ),
        class_rule(
            "r-padding-right",
            4,
            "padding-right",
            json!({"kind":"length","value":10.0,"unit":"px"}),
        ),
        class_rule(
            "r-min-width",
            5,
            "min-width",
            json!({"kind":"length","value":190.0,"unit":"px"}),
        ),
        class_rule(
            "r-type",
            6,
            "container-type",
            json!({"kind":"keyword","value":"inline-size"}),
        ),
        class_rule(
            "r-display",
            7,
            "display",
            json!({"kind":"keyword","value":"block"}),
        ),
    ];
    let mut queried = width_rule(
        "r-queried",
        json!({"compounds":[class(&["card"])]}),
        8,
        42.0,
    );
    queried["containers"] =
        json!([{"query":"(min-width: 185px)","minWidth":{"value":185.0,"unit":"px"}}]);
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
        width(&card).is_none(),
        "border-box width 200 clamped at 190 leaves only 180px of content, below 185px: {card:#?}"
    );
}
