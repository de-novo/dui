//! `:has()` over descendants and siblings.

use crate::support::cases::expand;
use crate::support::model::{class, declaration, element, location, model, model_components};
use crate::support::rules::{rule, width_rule};
use crate::support::values::{target, width};
use dui_core::source_model as sm;
use serde_json::{Value, json};

fn has_relative_width(before: Vec<Value>, after: Vec<Value>, nested: Value) -> sm::StyleValue {
    has_relative_width_with_anchor_children(vec![], before, after, nested)
}

fn has_relative_width_with_anchor_children(
    anchor_extra_children: Vec<Value>,
    before: Vec<Value>,
    after: Vec<Value>,
    nested: Value,
) -> sm::StyleValue {
    let target_decl = declaration("width", "width");
    let probe = element("probe@0", "span", "probe", vec![], vec![target_decl]);
    let mut anchor_children = vec![probe];
    anchor_children.extend(anchor_extra_children);
    let anchor = element("anchor@0", "div", "anchor", anchor_children, vec![]);
    let anchor_index = before.len();
    let mut children = before;
    children.push(anchor);
    children.extend(after);
    let root = element("root@0", "section", "shell", children, vec![]);
    let mut challenger = rule(
        "r2",
        ".anchor:has(rel) .probe",
        json!({"compounds":[
            {"classes":["anchor"],"pseudoClasses":[{"name":"has","selectors":[nested]}]},
            class(&["probe"]),
        ],"combinators":["descendant"]}),
        ([0, 3, 0], None, 2, false),
        "width",
        vec![json!({"cssProperty":"width","value":{"kind":"length","value":17.0,"unit":"px"}})],
        json!(null),
    );
    challenger["matchLimits"] = json!([":has()"]);
    let base = width_rule("r1", json!({"compounds":[class(&["probe"])]}), 1, 10.0);
    let expanded = expand(&model(root, vec![base, challenger], vec![]), Some(800.0));
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("root")
    };
    let sm::Node::Element(anchor) = &root.children[anchor_index] else {
        panic!("anchor")
    };
    let sm::Node::Element(probe) = &anchor.children[0] else {
        panic!("probe")
    };
    width(probe).cloned().expect("probe width")
}

fn sibling_element(id: &str, class_name: &str, children: Vec<Value>) -> Value {
    element(id, "div", class_name, children, vec![])
}

fn proven_width(value: &sm::StyleValue, expected: f64, label: &str) {
    assert!(
        matches!(value, sm::StyleValue::Length { value, .. } if *value == expected),
        "{label}: expected width {expected}, got {value:?}"
    );
}

#[test]
fn has_relative_sibling_combinators_use_following_closed_tree_order() {
    let x = || sibling_element("x@0", "x", vec![]);
    let other = || sibling_element("other@0", "other", vec![]);
    let adjacent = json!({
        "compounds":[class(&["x"])],
        "relativeCombinator":"adjacent-sibling",
    });
    let general = json!({
        "compounds":[class(&["x"])],
        "relativeCombinator":"general-sibling",
    });

    proven_width(
        &has_relative_width(vec![], vec![x()], adjacent.clone()),
        17.0,
        "adjacent hit",
    );
    proven_width(
        &has_relative_width(vec![], vec![other(), x()], adjacent),
        10.0,
        "adjacent sibling skips a later non-adjacent match",
    );
    proven_width(
        &has_relative_width(vec![], vec![other(), x()], general.clone()),
        17.0,
        "general sibling hit",
    );
    proven_width(
        &has_relative_width(vec![x()], vec![other()], general),
        10.0,
        "general sibling ignores preceding siblings",
    );
}

#[test]
fn has_relative_sibling_combinators_continue_mixed_chains() {
    let a_with_b = || sibling_element("a@0", "a", vec![sibling_element("b@0", "b", vec![])]);
    let a_with_c = || sibling_element("a@0", "a", vec![sibling_element("c@0", "c", vec![])]);
    let other = || sibling_element("other@0", "other", vec![]);
    let adjacent_child = json!({
        "compounds":[class(&["a"]),class(&["b"])],
        "combinators":["child"],
        "relativeCombinator":"adjacent-sibling",
    });
    let general_descendant = json!({
        "compounds":[class(&["a"]),class(&["b"])],
        "combinators":["descendant"],
        "relativeCombinator":"general-sibling",
    });

    proven_width(
        &has_relative_width(vec![], vec![a_with_b()], adjacent_child.clone()),
        17.0,
        "adjacent mixed-chain hit",
    );
    proven_width(
        &has_relative_width(vec![], vec![a_with_c()], adjacent_child),
        10.0,
        "adjacent mixed-chain child miss",
    );
    proven_width(
        &has_relative_width(
            vec![],
            vec![other(), a_with_b()],
            general_descendant.clone(),
        ),
        17.0,
        "general mixed-chain hit",
    );
    proven_width(
        &has_relative_width(vec![], vec![other(), a_with_c()], general_descendant),
        10.0,
        "general mixed-chain descendant miss",
    );

    let child_descendant = json!({
        "compounds":[class(&["a"]),class(&["b"])],
        "combinators":["descendant"],
        "relativeCombinator":"child",
    });
    proven_width(
        &has_relative_width_with_anchor_children(
            vec![a_with_b()],
            vec![],
            vec![],
            child_descendant,
        ),
        17.0,
        "child relative mixed-chain hit",
    );
}

#[test]
fn has_relative_sibling_popover_state_is_proven_open_or_closed() {
    let popover = |open: Option<bool>| {
        let mut node = sibling_element("pop@0", "pop", vec![]);
        node["props"]["popover"] = json!({"kind":"literal","value":""});
        if let Some(open) = open {
            node["props"]["data-dui-popover-open"] =
                json!({"kind":"literal","value":if open { "true" } else { "false" }});
        }
        node
    };
    let nested = json!({
        "compounds":[{"classes":["pop"],"pseudoClasses":[{"name":"popover-open"}]}],
        "relativeCombinator":"adjacent-sibling",
    });

    proven_width(
        &has_relative_width(vec![], vec![popover(None)], nested.clone()),
        10.0,
        "a statically closed popover does not match :popover-open",
    );
    proven_width(
        &has_relative_width(vec![], vec![popover(Some(true))], nested),
        17.0,
        "an observed open popover matches :popover-open",
    );
}

#[test]
fn opaque_component_sibling_keeps_has_relative_sibling_unresolved() {
    let opaque = json!({
        "kind":"element","id":"opaque@0","tag":"RuntimeIcon","module":"runtime-icon-package",
        "props":{},"style":[],"children":[],"location":location(),
    });
    let nested = json!({
        "compounds":[{"tag":"svg"}],
        "relativeCombinator":"adjacent-sibling",
    });
    let value = has_relative_width(vec![], vec![opaque], nested);
    assert!(
        matches!(value, sm::StyleValue::Unresolved { .. }),
        "an opaque sibling must not prove or disprove the relative selector: {value:?}"
    );
}

#[test]
fn uncertain_child_order_keeps_has_relative_sibling_unresolved() {
    let placeholder = json!({
        "kind":"placeholder","id":"placeholder@0","reason":"runtime child",
        "location":location(),
    });
    let x = sibling_element("x@0", "x", vec![]);
    let nested = json!({
        "compounds":[class(&["x"])],
        "relativeCombinator":"adjacent-sibling",
    });
    let value = has_relative_width(vec![], vec![placeholder, x], nested);
    assert!(
        matches!(value, sm::StyleValue::Unresolved { .. }),
        "an uncertain following sibling position must keep the cascade unresolved: {value:?}"
    );
}

#[test]
fn has_uses_the_concrete_expanded_render_tree_for_placeholders() {
    let mut has_rule = rule(
        "r2",
        ".card:has(.inside)",
        json!({"compounds":[{"classes":["card"],"pseudoClasses":[{"name":"has","selectors":[{"compounds":[class(&["inside"])]}]}]}]}),
        ([0, 3, 0], None, 2, false),
        "width",
        vec![json!({"cssProperty":"width","value":{"kind":"length","value":42.0,"unit":"px"}})],
        json!(null),
    );
    has_rule["matchLimits"] = json!([":has()"]);
    let placeholder = json!({
        "kind":"placeholder","id":"placeholder@0","reason":"runtime child","location":location(),
    });
    let target_decl = declaration("width", "width");
    let target_node = element(
        "target@0",
        "div",
        "card",
        vec![placeholder],
        vec![target_decl],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model(
        root,
        vec![
            width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 10.0),
            has_rule,
        ],
        vec![],
    );
    let expanded = expand(&source, Some(800.0));
    assert!(
        matches!(
            width(&target(&expanded.model)),
            Some(sm::StyleValue::Length { value, .. }) if *value == 10.0
        ),
        "the placeholder is concrete replacement UI in the expanded render tree rather than proof of a matching descendant"
    );
}

#[test]
fn is_certain_branch_survives_a_cross_component_has_branch() {
    let declaration = json!({
        "property":"direction",
        "value":{"kind":"keyword","value":"row"},
        "when":{"maxWidth":{"value":768,"unit":"px"}},
        "from":{"syntax":"stylesheet","text":"flex-direction:row","location":location()},
    });
    let instance = json!({
        "kind":"instance","id":"child@0","component":"child","props":{},"children":[],"location":location(),
    });
    let root = element("root@0", "main", "a", vec![instance], vec![declaration]);
    let child_root = element("child-root@0", "span", "b", vec![], vec![]);
    let ast = json!({"compounds":[{"pseudoClasses":[{"name":"is","selectors":[
        {"compounds":[class(&["a"])]},
        {"compounds":[{"classes":["a"],"pseudoClasses":[{"name":"has","selectors":[{"compounds":[class(&["b"])]}]}]}]},
    ]}]}]});
    let mut media_rule = rule(
        "r1",
        ":is(.a,.a:has(.b))",
        ast,
        ([0, 2, 0], None, 1, false),
        "flex-direction",
        vec![json!({"cssProperty":"flex-direction","value":{"kind":"keyword","value":"column"}})],
        json!(null),
    );
    media_rule["when"] = json!([{"query":"(width<=768px)","maxWidth":{"value":768,"unit":"px"}}]);
    let source = model_components(
        vec![
            json!({"id":"root","name":"root","location":location(),"root":root}),
            json!({"id":"child","name":"child","location":location(),"root":child_root}),
        ],
        vec![media_rule],
        vec![],
    );

    let narrow = expand(&source, Some(390.0));
    let sm::Node::Element(narrow_root) = &narrow.model.components[0].root else {
        panic!("root")
    };
    let direction = narrow_root
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::Direction)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(direction, Some(sm::StyleValue::Keyword { value }) if value == "column"),
        "{narrow_root:#?}"
    );
}

#[test]
fn undescribed_component_children_do_not_disprove_has_svg() {
    let icon = json!({
        "kind":"element","id":"icon@0","tag":"SearchIcon","module":"icon-package",
        "props":{"className":{"kind":"literal","value":"icon"}},
        "children":[],"location":location(),
    });
    let target_node = element("target@0", "button", "card later", vec![icon], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let plain = rule(
        "r1",
        ".later",
        json!({"compounds":[class(&["later"])]}),
        ([0, 1, 0], None, 1, false),
        "padding-inline-end",
        vec![
            json!({"cssProperty":"padding-inline-end","value":{"kind":"length","value":48,"unit":"px"}}),
        ],
        json!(null),
    );
    let has_svg = rule(
        "r2",
        ".card:has(>svg)",
        json!({"compounds":[{"classes":["card"],"pseudoClasses":[{"name":"has","argument":">svg","selectors":[{"compounds":[{"tag":"svg"}],"relativeCombinator":"child"}]}]}]}),
        ([0, 1, 1], None, 2, false),
        "padding-inline-end",
        vec![
            json!({"cssProperty":"padding-inline-end","value":{"kind":"length","value":12,"unit":"px"}}),
        ],
        json!(null),
    );
    let expanded = expand(&model(root, vec![plain, has_svg], vec![]), Some(800.0));
    let target = target(&expanded.model);
    assert!(
        !target.style.iter().any(|declaration| {
            declaration.property == sm::StyleProperty::PaddingEnd
                && matches!(&declaration.value, sm::StyleValue::Length { value, .. } if *value == 48.0)
        }),
        "an opaque component child must not prove that :has(>svg) is false: {target:#?}"
    );
}
