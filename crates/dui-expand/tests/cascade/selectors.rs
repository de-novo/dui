//! Selector matching against the expanded tree.

use crate::support::cases::{case, custom_width_case, expand};
use crate::support::model::{class, declaration, element, location, model};
use crate::support::rules::{rule, var_width_rule, width_rule};
use crate::support::values::{target, width};
use dui_core::source_model as sm;
use serde_json::{Value, json};

#[test]
fn cached_ancestor_contexts_follow_sibling_branches_and_changed_selectors() {
    for combinator in ["child", "descendant"] {
        let rules = vec![
            width_rule("default", json!({"compounds":[class(&["card"])]}), 1, 40.0),
            width_rule(
                "nested",
                json!({"compounds":[class(&["wide"]),class(&["card"])],"combinators":[combinator]}),
                2,
                80.0,
            ),
        ];
        for first_wide in [true, false, false, true] {
            let branches = [first_wide, !first_wide]
                .into_iter()
                .enumerate()
                .map(|(i, wide)| {
                    let cards = (0..2)
                        .map(|j| element(&format!("card-{i}-{j}"), "div", "card", vec![], vec![]))
                        .collect();
                    element(
                        &format!("group-{i}"),
                        "section",
                        if wide { "wide" } else { "narrow" },
                        cards,
                        vec![],
                    )
                })
                .collect();
            let source = model(
                element("root@0", "main", "shell", branches, vec![]),
                rules.clone(),
                vec![],
            );
            let result = expand(&source, Some(800.0));
            let sm::Node::Element(root) = &result.model.components[0].root else {
                panic!("root")
            };
            assert_eq!(root.children.len(), 2);
            for (index, branch) in root.children.iter().enumerate() {
                let sm::Node::Element(group) = branch else {
                    panic!("group")
                };
                assert_eq!(group.children.len(), 2);
                let wide = first_wide == (index == 0);
                for node in &group.children {
                    let sm::Node::Element(card) = node else {
                        panic!("card")
                    };
                    if !wide && combinator == "descendant" {
                        // The component can still be mounted below an unknown .wide.
                        assert!(
                            matches!(width(card), Some(sm::StyleValue::Unresolved { .. })),
                            "{card:#?}"
                        );
                    } else {
                        let expected = if wide { 80.0 } else { 40.0 };
                        assert!(
                            matches!(width(card), Some(sm::StyleValue::Length {value, ..}) if *value == expected),
                            "{card:#?}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn descendant_child_attribute_escaped_and_logical_selectors_match() {
    for ast in [
        json!({"compounds":[class(&["shell"]),class(&["card"])],"combinators":["descendant"]}),
        json!({"compounds":[class(&["shell"]),class(&["card"])],"combinators":["child"]}),
        json!({"compounds":[{"classes":["card"],"attributes":[{"name":"data-kind","operator":"equals","value":"main"}]}]}),
        json!({"compounds":[class(&["w-[700px]"])]}),
        json!({"compounds":[{"pseudoClasses":[{"name":"is","selectors":[{"compounds":[class(&["card"])]}]}]}]}),
        json!({"compounds":[{"pseudoClasses":[{"name":"where","selectors":[{"compounds":[class(&["shell"])]}]}]},class(&["card"])],"combinators":["descendant"]}),
        json!({"compounds":[{"classes":["card"],"pseudoClasses":[{"name":"not","selectors":[{"compounds":[class(&["other"])]}]}]}]}),
    ] {
        let (_, target) = case(ast);
        assert!(
            matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
            "{target:#?}"
        );
    }
}

#[test]
fn same_valued_uncertain_challenger_does_not_change_the_proven_value() {
    let mut uncertain = width_rule("r2", json!({"compounds":[class(&["card"])]}), 2, 10.0);
    uncertain["matchLimits"] = json!(["@supports"]);
    let target_decl = declaration("width", "width");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model(
        root,
        vec![
            width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 10.0),
            uncertain,
        ],
        vec![],
    );
    let expanded = expand(&source, Some(800.0));
    assert!(
        matches!(width(&target(&expanded.model)), Some(sm::StyleValue::Length { value, .. }) if *value == 10.0)
    );
}

#[test]
fn host_selectors_do_not_match_the_original_document_tree() {
    let root_custom = rule(
        "r1",
        ":root",
        json!({"compounds":[{"pseudoClasses":[{"name":"root"}]}]}),
        ([0, 0, 1], None, 1, false),
        "--x",
        vec![json!({"cssProperty":"--x","value":{"kind":"length","value":12.0,"unit":"px"}})],
        json!(null),
    );
    let host_custom = rule(
        "r2",
        ":host",
        json!({"compounds":[{"pseudoClasses":[{"name":"host"}]}]}),
        ([0, 0, 1], None, 2, false),
        "--x",
        vec![json!({"cssProperty":"--x","value":{"kind":"length","value":20.0,"unit":"px"}})],
        json!(null),
    );
    let width_rule = var_width_rule("r3", 3, "var(--x)");
    let (_, target) = custom_width_case(vec![root_custom, host_custom, width_rule]);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 12.0),
        "{target:#?}"
    );
}

#[test]
fn unfocused_initial_state_rejects_a_focus_challenger() {
    let base_rule = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 10.0);
    let focus_rule = rule(
        "r2",
        ".card:focus",
        json!({"compounds":[{"classes":["card"],"pseudoClasses":[{"name":"focus"}]}]}),
        ([0, 2, 0], None, 2, false),
        "width",
        vec![json!({"cssProperty":"width","value":{"kind":"length","value":42.0,"unit":"px"}})],
        json!(null),
    );
    let target_decl = declaration("width", "width");
    let target_node = element("target@0", "input", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let expanded = expand(
        &model(root, vec![base_rule, focus_rule], vec![]),
        Some(800.0),
    );
    let target = target(&expanded.model);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 10.0),
        "the initial unfocused state keeps the normal winner: {target:#?}"
    );
}

#[test]
fn autofocus_proves_a_unique_rendered_focus_target() {
    let focus_rule = rule(
        "r1",
        ".card:focus",
        json!({"compounds":[{"classes":["card"],"pseudoClasses":[{"name":"focus"}]}]}),
        ([0, 2, 0], None, 1, false),
        "width",
        vec![json!({"cssProperty":"width","value":{"kind":"length","value":42.0,"unit":"px"}})],
        json!(null),
    );
    let make = |autofocus: bool| {
        let target_decl = declaration("width", "width");
        let mut target_node = element("target@0", "input", "card", vec![], vec![target_decl]);
        if autofocus {
            target_node["props"]["autoFocus"] = json!({"kind":"literal","value":true});
        }
        element("root@0", "section", "shell", vec![target_node], vec![])
    };
    let without = expand(
        &model(make(false), vec![focus_rule.clone()], vec![]),
        Some(800.0),
    );
    assert!(
        !matches!(
            width(&target(&without.model)),
            Some(sm::StyleValue::Length { value, .. }) if *value == 42.0
        ),
        "without autofocus, focus remains an unproven runtime state"
    );
    let mut source = model(make(true), vec![focus_rule], vec![]);
    let mut body_node = element("body@0", "body", "", vec![], vec![]);
    body_node["location"] = json!({"file":"src/test.tsx","line":3,"column":1,"start":20,"end":30});
    let mut html_node = element("html@0", "html", "", vec![body_node], vec![]);
    html_node["location"] = json!({"file":"src/test.tsx","line":2,"column":1,"start":10,"end":40});
    let document: sm::Component = serde_json::from_value(json!({
        "id":"document","name":"document","location":location(),
        "root":html_node,
    }))
    .expect("document component");
    source.components.push(document);
    let with = expand(&source, Some(800.0));
    let with_target = target(&with.model);
    assert!(
        matches!(
            width(&with_target),
            Some(sm::StyleValue::Length { value, .. }) if *value == 42.0
        ),
        "{with_target:#?}"
    );
}

#[test]
fn boolean_and_nullish_react_props_follow_dom_attribute_presence() {
    let base = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 10.0);
    let disabled_rule = rule(
        "r2",
        ".card[disabled]",
        json!({"compounds":[{"classes":["card"],"attributes":[{"name":"disabled"}]}]}),
        ([0, 2, 0], None, 2, false),
        "width",
        vec![json!({"cssProperty":"width","value":{"kind":"length","value":42.0,"unit":"px"}})],
        json!(null),
    );
    let target_decl = declaration("width", "width");
    let mut target_node = element("target@0", "button", "card", vec![], vec![target_decl]);
    target_node["props"]["disabled"] = json!({"kind":"literal","value":false});
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let expanded = expand(&model(root, vec![base, disabled_rule], vec![]), Some(800.0));
    assert!(
        matches!(width(&target(&expanded.model)), Some(sm::StyleValue::Length { value, .. }) if *value == 10.0),
        "false is absence for the HTML boolean disabled attribute"
    );

    let base = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 10.0);
    let aria_presence_rule = rule(
        "r2",
        ".card[aria-disabled]",
        json!({"compounds":[{"classes":["card"],"attributes":[{"name":"aria-disabled"}]}]}),
        ([0, 2, 0], None, 2, false),
        "width",
        vec![json!({"cssProperty":"width","value":{"kind":"length","value":42.0,"unit":"px"}})],
        json!(null),
    );
    let target_decl = declaration("width", "width");
    let mut target_node = element("target@0", "button", "card", vec![], vec![target_decl]);
    target_node["props"]["aria-disabled"] = json!({"kind":"literal","value":false});
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let expanded = expand(
        &model(root, vec![base, aria_presence_rule], vec![]),
        Some(800.0),
    );
    assert!(
        matches!(width(&target(&expanded.model)), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "aria false is the rendered string false, not an absent attribute"
    );
}

#[test]
fn unproven_boolean_props_keep_disabled_pseudo_uncertain() {
    let base = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 10.0);
    let disabled_rule = rule(
        "r2",
        ".card:disabled",
        json!({"compounds":[{"classes":["card"],"pseudoClasses":[{"name":"disabled"}]}]}),
        ([0, 2, 0], None, 2, false),
        "width",
        vec![json!({"cssProperty":"width","value":{"kind":"length","value":42.0,"unit":"px"}})],
        json!(null),
    );
    let target_decl = declaration("width", "width");
    let mut target_node = element("target@0", "button", "card", vec![], vec![target_decl]);
    target_node["props"]["disabled"] = json!({"kind":"opaque","text":"unproven runtime value"});
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let expanded = expand(&model(root, vec![base, disabled_rule], vec![]), Some(800.0));
    assert!(
        matches!(
            width(&target(&expanded.model)),
            Some(sm::StyleValue::Unresolved { .. })
        ),
        "an unproven disabled state must not prove either pseudo-class outcome: {:#?}",
        width(&target(&expanded.model))
    );
}

#[test]
fn initial_user_interaction_pseudo_classes_are_false() {
    let base = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 10.0);
    for pseudo in [
        "user-invalid",
        "user-valid",
        "-moz-ui-invalid",
        "-moz-ui-valid",
    ] {
        let challenger = rule(
            "r2",
            "interaction",
            json!({"compounds":[{"classes":["card"],"pseudoClasses":[{"name":pseudo}]}]}),
            ([0, 2, 0], None, 2, false),
            "width",
            vec![json!({"cssProperty":"width","value":{"kind":"length","value":42.0,"unit":"px"}})],
            json!(null),
        );
        let target_decl = declaration("width", "width");
        let target_node = element("target@0", "input", "card", vec![], vec![target_decl]);
        let root = element("root@0", "section", "shell", vec![target_node], vec![]);
        let expanded = expand(
            &model(root, vec![base.clone(), challenger], vec![]),
            Some(800.0),
        );
        assert!(
            matches!(width(&target(&expanded.model)), Some(sm::StyleValue::Length { value, .. }) if *value == 10.0),
            "{pseudo} needs user interaction and is false on the initial static render"
        );
    }
}

#[test]
fn has_evaluates_closed_descendant_evidence_in_both_directions() {
    let base = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 10.0);
    let make_has_rule = |present: bool| {
        let ast = json!({"compounds":[{"classes":["card"],"pseudoClasses":[{"name":"has","selectors":[{"compounds":[class(&[if present { "inside" } else { "missing" }])]}]}]}]});
        let mut challenger = rule(
            "r2",
            "has",
            ast,
            ([0, 3, 0], None, 2, false),
            "width",
            vec![json!({"cssProperty":"width","value":{"kind":"length","value":42.0,"unit":"px"}})],
            json!(null),
        );
        challenger["matchLimits"] = json!([":has()"]);
        challenger
    };
    let make_model = |child_class: &str, present: bool| {
        let target_decl = declaration("width", "width");
        let child = element("target@1", "span", child_class, vec![], vec![]);
        let target_node = element("target@0", "div", "card", vec![child], vec![target_decl]);
        let root = element("root@0", "section", "shell", vec![target_node], vec![]);
        model(root, vec![base.clone(), make_has_rule(present)], vec![])
    };
    let absent = expand(&make_model("inside", false), Some(800.0));
    assert!(
        matches!(width(&target(&absent.model)), Some(sm::StyleValue::Length { value, .. }) if *value == 10.0),
        "a closed tree without the requested descendant proves :has false"
    );
    let present = expand(&make_model("inside", true), Some(800.0));
    assert!(
        matches!(width(&target(&present.model)), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "a matching descendant in a closed tree proves :has true"
    );
}

#[test]
fn display_none_blocks_the_autofocus_focus_proof() {
    let focus_rule = rule(
        "r1",
        ".card:focus",
        json!({"compounds":[{"classes":["card"],"pseudoClasses":[{"name":"focus"}]}]}),
        ([0, 2, 0], None, 1, false),
        "width",
        vec![json!({"cssProperty":"width","value":{"kind":"length","value":42.0,"unit":"px"}})],
        json!(null),
    );
    let mut display_rule = width_rule("r2", json!({"compounds":[class(&["card"])]}), 2, 0.0);
    display_rule["declarations"] = json!([{
        "cssProperty":"display","important":false,
        "longhands":[{"cssProperty":"display","value":{"kind":"keyword","value":"none"}}],
        "from":{"syntax":"stylesheet","text":"display:none","location":location()}
    }]);
    let target_decl = declaration("width", "width");
    let mut target_node = element("target@0", "input", "card", vec![], vec![target_decl]);
    target_node["props"]["autoFocus"] = json!({"kind":"literal","value":true});
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let expanded = expand(
        &model(root, vec![focus_rule, display_rule], vec![]),
        Some(800.0),
    );
    assert!(
        width(&target(&expanded.model)).is_none(),
        "a display:none element is not rendered and cannot receive autofocus"
    );
}

#[test]
fn sibling_combinators_use_closed_tree_order() {
    for combinator in ["adjacent-sibling", "general-sibling"] {
        let mut sibling_rule = rule(
            "r1",
            "sibling",
            json!({"compounds":[class(&["before"]),class(&["card"])],"combinators":[combinator]}),
            ([0, 2, 0], None, 1, false),
            "width",
            vec![json!({"cssProperty":"width","value":{"kind":"length","value":42.0,"unit":"px"}})],
            json!(null),
        );
        sibling_rule["matchLimits"] = json!([format!("{combinator}-combinator")]);
        let target_decl = declaration("width", "width");
        let before = element("before@0", "span", "before", vec![], vec![]);
        let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
        let root = element(
            "root@0",
            "section",
            "shell",
            vec![before, target_node],
            vec![],
        );
        let expanded = expand(&model(root, vec![sibling_rule], vec![]), Some(800.0));
        let sm::Node::Element(root) = &expanded.model.components[0].root else {
            panic!("root")
        };
        let sm::Node::Element(target) = &root.children[1] else {
            panic!("target")
        };
        assert!(
            matches!(width(target), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
            "{combinator} must match the closed preceding sibling order: {target:#?}"
        );
    }
}

#[test]
fn uncertain_child_order_keeps_sibling_combinators_unresolved() {
    let base = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 10.0);
    let mut sibling_rule = rule(
        "r2",
        "sibling",
        json!({"compounds":[class(&["before"]),class(&["card"])],"combinators":["adjacent-sibling"]}),
        ([0, 2, 0], None, 2, false),
        "width",
        vec![json!({"cssProperty":"width","value":{"kind":"length","value":42.0,"unit":"px"}})],
        json!(null),
    );
    sibling_rule["matchLimits"] = json!(["adjacent-sibling-combinator"]);
    let before = element("before@0", "span", "before", vec![], vec![]);
    let placeholder = json!({
        "kind":"placeholder","id":"placeholder@0","reason":"runtime child",
        "location":location(),
    });
    let target_decl = declaration("width", "width");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element(
        "root@0",
        "section",
        "shell",
        vec![before, placeholder, target_node],
        vec![],
    );
    let expanded = expand(&model(root, vec![base, sibling_rule], vec![]), Some(800.0));
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("root")
    };
    let sm::Node::Element(target) = &root.children[2] else {
        panic!("target")
    };
    assert!(
        matches!(width(target), Some(sm::StyleValue::Unresolved { .. })),
        "an uncertain child position must not prove or disprove the adjacent sibling: {target:#?}"
    );
}

#[test]
fn autofocus_focusability_uses_contenteditable_and_inert_evidence() {
    let make_focus_rule = || {
        rule(
            "r1",
            ".card:focus",
            json!({"compounds":[{"classes":["card"],"pseudoClasses":[{"name":"focus"}]}]}),
            ([0, 2, 0], None, 1, false),
            "width",
            vec![json!({"cssProperty":"width","value":{"kind":"length","value":42.0,"unit":"px"}})],
            json!(null),
        )
    };
    let make = |editable: Value, inert: Option<Value>| {
        let target_decl = declaration("width", "width");
        let mut target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
        target_node["props"]["autoFocus"] = json!({"kind":"literal","value":true});
        target_node["props"]["contentEditable"] = json!({"kind":"literal","value":editable});
        if let Some(inert) = inert {
            target_node["props"]["inert"] = json!({"kind":"literal","value":inert});
        }
        element("root@0", "section", "shell", vec![target_node], vec![])
    };
    let with_document = |root: Value, focus_rule: Value| {
        let mut source = model(root, vec![focus_rule], vec![]);
        let mut body_node = element("body@0", "body", "", vec![], vec![]);
        body_node["location"] =
            json!({"file":"src/test.tsx","line":3,"column":1,"start":20,"end":30});
        let mut html_node = element("html@0", "html", "", vec![body_node], vec![]);
        html_node["location"] =
            json!({"file":"src/test.tsx","line":2,"column":1,"start":10,"end":40});
        let document: sm::Component = serde_json::from_value(json!({
            "id":"document","name":"document","location":location(),
            "root":html_node,
        }))
        .expect("document component");
        source.components.push(document);
        source
    };
    let editable = expand(
        &with_document(make(Value::Bool(true), None), make_focus_rule()),
        Some(800.0),
    );
    assert!(
        matches!(width(&target(&editable.model)), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "a rendered contenteditable autofocus target is focusable"
    );
    for (editable, inert) in [
        (Value::Bool(false), None),
        (Value::Bool(true), Some(Value::Bool(true))),
    ] {
        let expanded = expand(
            &with_document(make(editable, inert), make_focus_rule()),
            Some(800.0),
        );
        assert!(
            width(&target(&expanded.model)).is_none(),
            "contenteditable=false or an inert target cannot be the autofocus target"
        );
    }
}

#[test]
fn pseudo_element_subject_rules_never_style_the_originating_element() {
    let pseudo_ast = json!({"compounds":[{"classes":["card"],"pseudoClasses":[{"name":"before","element":true}]}]});
    let mut pseudo_rule = width_rule("r2", pseudo_ast, 2, 42.0);
    pseudo_rule["matchLimits"] = json!(["pseudo-element:before"]);
    let target_decl = declaration("width", "width");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model(
        root,
        vec![
            width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 10.0),
            pseudo_rule,
        ],
        vec![],
    );
    let expanded = expand(&source, Some(800.0));
    assert!(
        matches!(width(&target(&expanded.model)), Some(sm::StyleValue::Length { value, .. }) if *value == 10.0),
        "the pseudo-element rule must be excluded even when it is later in source order"
    );
}

#[test]
fn a_definite_mismatch_disproves_a_partially_opaque_selector() {
    let base = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 10.0);
    let mut opaque_challenger = rule(
        "r2",
        ".card.missing:broken(",
        json!({"compounds":[{"classes":["card","missing"]}],"parseError":true}),
        ([0, 2, 0], None, 2, false),
        "width",
        vec![json!({"cssProperty":"width","value":{"kind":"length","value":42.0,"unit":"px"}})],
        json!(null),
    );
    opaque_challenger["matchLimits"] = json!(["selector-parse-error"]);
    let target_decl = declaration("width", "width");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let expanded = expand(
        &model(root, vec![base, opaque_challenger], vec![]),
        Some(800.0),
    );
    assert!(
        matches!(width(&target(&expanded.model)), Some(sm::StyleValue::Length { value, .. }) if *value == 10.0),
        "the parsed required class is absent, so the partially opaque challenger cannot match"
    );
}
