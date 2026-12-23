//! Class and attribute evidence of dynamic values and component instances.

mod instances;

use crate::support::cases::{case, expand};
use crate::support::model::{class, declaration, element, location, model, model_components};
use crate::support::rules::{rule, var_width_rule, width_rule};
use crate::support::values::{target, width};
use dui_core::source_model as sm;
use serde_json::{Value, json};

#[test]
fn viewport_conditional_stylesheet_declarations_are_redecided_at_the_expansion_width() {
    let conditional = json!({"maxWidth":{"value":600,"unit":"px"}});
    let target_decl = json!({
        "property":"width",
        "value":{"kind":"length","value":21,"unit":"px"},
        "when":conditional,
        "from":{"syntax":"stylesheet","text":"width:21px","location":location()},
    });
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut media_rule = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    media_rule["when"] = json!([{"query":"(width<=600px)","maxWidth":{"value":600,"unit":"px"}}]);

    let wide_source = model(root.clone(), vec![media_rule.clone()], vec![]);
    let wide = expand(&wide_source, Some(800.0));
    assert!(width(&target(&wide.model)).is_none());

    let narrow_source = model(root, vec![media_rule], vec![]);
    let narrow = expand(&narrow_source, Some(500.0));
    let narrow_target = target(&narrow.model);
    assert!(
        matches!(width(&narrow_target), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0)
    );
    assert!(
        narrow_target
            .style
            .iter()
            .all(|declaration| declaration.when.is_none())
    );
}

#[test]
fn absence_removes_the_declaration_and_is_deterministic() {
    let ast = json!({"compounds":[class(&["other"])]});
    let (expanded, target) = case(ast);
    assert!(width(&target).is_none());
    assert_eq!(expanded.report.built_css_cascade.decided_absent, 1);
    let repeat_ast = json!({"compounds":[class(&["other"])]});
    let (_, repeat_target) = case(repeat_ast.clone());
    let (_, second_target) = case(repeat_ast);
    assert_eq!(
        serde_json::to_value(&repeat_target).expect("serialize"),
        serde_json::to_value(&second_target).expect("serialize")
    );
}

#[test]
fn closed_dynamic_class_expressions_add_matching_missing_declarations() {
    let tones = json!({"kind":"object","properties":{
        "calm":{"kind":"literal","value":"tone-calm"},
        "alert":{"kind":"literal","value":"tone-alert"},
    }});
    let class_name = json!({"kind":"array","items":[
        {"kind":"literal","value":"card"},
        {"kind":"index","object":tones,"key":{"kind":"literal","value":"alert"}},
        {"kind":"binary","operator":"&&","left":{"kind":"literal","value":false},"right":{"kind":"literal","value":"tone-pulse"}},
    ]});
    let mut target_node = element("target@0", "div", "", vec![], vec![]);
    target_node["props"]["className"] = class_name;
    target_node["location"] = json!({"file":"src/test.tsx","line":2,"column":1,"start":2,"end":3});
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let color_rule = rule(
        "r1",
        ".tone-alert",
        json!({"compounds":[class(&["tone-alert"])]}),
        ([0, 1, 0], None, 1, false),
        "color",
        vec![json!({"cssProperty":"color","value":{"kind":"color","value":"#123456"}})],
        json!(null),
    );
    let width_rule_value = width_rule("r2", json!({"compounds":[class(&["card"])]}), 2, 42.0);
    let source = model(root, vec![color_rule, width_rule_value], vec![]);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    let color = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::Color)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(color, Some(sm::StyleValue::Color { value, .. }) if value == "#123456"),
        "the selected finite lookup class must add its proven color: {target:#?}"
    );
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "the closed class list must add the matching width winner: {target:#?}"
    );
    assert!(
        !target.style.iter().any(|declaration| matches!(&declaration.value, sm::StyleValue::Unresolved { text, .. } if text.contains("tone-pulse"))),
        "the proven-false && input must not contribute a class: {target:#?}"
    );
}

#[test]
fn closed_static_classes_add_every_matching_shorthand_longhand() {
    let target_node = element("target@0", "svg", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let overflow = rule(
        "r1",
        ".card",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 1, false),
        "overflow",
        vec![
            json!({"cssProperty":"overflow-x","value":{"kind":"keyword","value":"visible"}}),
            json!({"cssProperty":"overflow-y","value":{"kind":"keyword","value":"visible"}}),
        ],
        json!(null),
    );
    let expanded = expand(&model(root, vec![overflow], vec![]), Some(800.0));
    let target = target(&expanded.model);
    for property in [sm::StyleProperty::OverflowX, sm::StyleProperty::OverflowY] {
        assert!(
            target.style.iter().any(|declaration| {
                declaration.property == property
                    && matches!(&declaration.value, sm::StyleValue::Keyword { value } if value == "visible")
            }),
            "{property:?}: {target:#?}"
        );
    }
}

#[test]
fn cascade_completion_applies_type_rules_without_a_local_declaration() {
    let target_node = element("target@0", "svg", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let display = rule(
        "r1",
        "svg",
        json!({"compounds":[{"tag":"svg"}]}),
        ([0, 0, 1], None, 1, false),
        "display",
        vec![json!({"cssProperty":"display","value":{"kind":"keyword","value":"block"}})],
        json!(null),
    );
    let expanded = expand(&model(root, vec![display], vec![]), Some(800.0));
    let target = target(&expanded.model);
    assert!(
        target.style.iter().any(|declaration| {
            declaration.property == sm::StyleProperty::Display
                && matches!(&declaration.value, sm::StyleValue::Keyword { value } if value == "block")
        }),
        "the per-instance cascade must not depend on extraction attaching a local row: {target:#?}"
    );
}

#[test]
fn cascade_completion_projects_grid_tracks_without_a_local_declaration() {
    let target_node = element("target@0", "div", "grid-2", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let grid = rule(
        "r1",
        ".grid-2",
        json!({"compounds":[class(&["grid-2"])]}),
        ([0, 1, 0], None, 1, false),
        "grid-template-columns",
        vec![
            json!({"cssProperty":"grid-template-columns","value":{"kind":"length","unit":"px","value":300.0}}),
        ],
        json!(null),
    );
    let expanded = expand(&model(root, vec![grid], vec![]), Some(800.0));
    let target = target(&expanded.model);
    assert!(
        target.style.iter().any(|declaration| {
            declaration.property == sm::StyleProperty::GridColumnMinimum
                && matches!(&declaration.value, sm::StyleValue::Length { value, .. } if *value == 300.0)
        }),
        "grid track evidence must be completed from the shared cascade: {target:#?}"
    );
}

#[test]
fn cascade_completion_keeps_an_unproven_winner_unresolved() {
    let mut target_node = element("target@0", "div", "card", vec![], vec![]);
    target_node["classEvidence"] = json!({
        "closed":true,
        "classes":[{"name":"card","presence":"maybe","sources":[]}],
    });
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let width_rule = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let expanded = expand(&model(root, vec![width_rule], vec![]), Some(800.0));
    let target = target(&expanded.model);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Unresolved { .. })),
        "an unproven completion winner must stay visible as unresolved, not disappear: {target:#?}"
    );
    assert!(
        expanded
            .report
            .built_css_cascade
            .rows
            .iter()
            .any(|row| row.property == sm::StyleProperty::Width && row.outcome == "unresolved"),
        "{:#?}",
        expanded.report.built_css_cascade.rows
    );
}

#[test]
fn cascade_completion_writes_an_unrepresentable_non_inherited_winner_as_unresolved() {
    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut width_rule = rule(
        "r1",
        ".card",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 1, false),
        "width",
        // `stretch` is a valid CSS Sizing 4 width keyword the union model does
        // not represent, so it exercises the unrepresentable-winner path.
        vec![json!({"cssProperty":"width","value":{"kind":"keyword","value":"stretch"}})],
        json!(null),
    );
    width_rule["declarations"][0]["from"]["text"] = json!("width:stretch;");
    let expanded = expand(&model(root, vec![width_rule], vec![]), Some(800.0));
    let target = target(&expanded.model);
    let Some(sm::StyleValue::Unresolved { text, reason, .. }) = width(&target) else {
        panic!(
            "the unrepresentable width winner must remain as an unresolved declaration: {target:#?}"
        )
    };
    assert_eq!(text.as_str(), "width:stretch;");
    assert_eq!(
        reason.as_str(),
        "the winning built-CSS intrinsic sizing keyword `stretch` for `width` is outside the union model vocabulary of `width`"
    );
    assert!(
        expanded
            .report
            .built_css_cascade
            .rows
            .iter()
            .any(|row| row.property == sm::StyleProperty::Width && row.outcome == "unresolved"),
        "{:#?}",
        expanded.report.built_css_cascade.rows
    );
}

fn class_case(class_expr: Value, ast: Value) -> (dui_expand::ExpandedModel, sm::Element) {
    let target_decl = declaration("width", "width");
    let mut target_node = element("target@0", "div", "", vec![], vec![target_decl]);
    target_node["props"]["className"] = class_expr;
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model(root, vec![width_rule("r1", ast, 1, 42.0)], vec![]);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    (expanded, target)
}

#[test]
fn finite_conditionals_concatenation_and_join_keep_tri_state_classes() {
    let conditional = json!({
        "kind":"conditional",
        "condition":{"kind":"slot","slot":"root.flag","path":[]},
        "consequent":{"kind":"literal","value":"card active"},
        "alternate":{"kind":"literal","value":"card"},
    });
    let (expanded, target) = class_case(conditional, json!({"compounds":[class(&["other"])]}));
    assert!(
        width(&target).is_none(),
        "a class in neither finite arm is proven absent"
    );
    assert_eq!(expanded.report.built_css_cascade.decided_absent, 1);
    let evidence = target.class_evidence.expect("class evidence");
    assert!(evidence.closed);
    let presence = |name: &str| {
        evidence
            .classes
            .iter()
            .find(|fact| fact.name == name)
            .map(|fact| fact.presence)
    };
    assert_eq!(presence("card"), Some(sm::ElementClassPresence::Present));
    assert_eq!(presence("active"), Some(sm::ElementClassPresence::Maybe));

    let concatenation = json!({
        "kind":"binary","operator":"+",
        "left":{"kind":"literal","value":"card"},
        "right":{"kind":"conditional","condition":{"kind":"literal","value":true},"consequent":{"kind":"literal","value":" active"},"alternate":{"kind":"literal","value":""}},
    });
    let (_, target) = class_case(concatenation, json!({"compounds":[class(&["active"])]}));
    assert!(matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0));

    let join = json!({
        "kind":"opaque","text":"[\"card\", flag && \"active\"].join(\" \")",
        "reads":[{"kind":"slot","slot":"root.flag","path":[]}]
    });
    let (_, target) = class_case(join, json!({"compounds":[class(&["card"])]}));
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "{target:#?}"
    );
}

#[test]
fn opaque_class_strings_keep_the_class_set_open() {
    let opaque = json!({"kind":"opaque","text":"runtimeClassName","reads":[]});
    let (expanded, target) = class_case(opaque, json!({"compounds":[class(&["other"])]}));
    assert!(
        width(&target).is_some(),
        "opaque class evidence must not prove absence"
    );
    assert_eq!(expanded.report.built_css_cascade.decided_absent, 0);
    assert!(!target.class_evidence.expect("class evidence").closed);
}

#[test]
fn cascade_incomplete_declarations_recheck_expanded_class_matches() {
    let target_decl = declaration("width", "width");
    let mut target_node = element("target@0", "div", "", vec![], vec![target_decl]);
    target_node["props"]["className"] = json!({
        "kind":"conditional",
        "condition":{"kind":"literal","value":true},
        "consequent":{"kind":"literal","value":"card"},
        "alternate":{"kind":"literal","value":""},
    });
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(
        root,
        vec![
            width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0),
            width_rule("r2", json!({"compounds":[class(&["other"])]}), 2, 7.0),
        ],
        vec![],
    );
    source
        .built_css_cascade
        .as_mut()
        .expect("cascade")
        .candidate_sets[0]
        .rule_ids = vec!["r2".into()];
    let expanded = expand(&source, Some(800.0));
    assert!(
        matches!(width(&target(&expanded.model)), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "expansion must reconsider rules omitted by the source-local candidate proof: {:#?}",
        target(&expanded.model)
    );
}

#[test]
fn lucide_package_class_array_stays_open_with_static_evidence() {
    let array = json!({
        "kind":"array",
        "items":[
            {"kind":"literal","value":"lucide"},
            {"kind":"opaque","text":"lucide-react package icon classes","reads":[]},
        ],
    });
    let (expanded, target) = class_case(array, json!({"compounds":[class(&["lucide"])]}));
    let evidence = target.class_evidence.expect("lucide class evidence");
    assert!(!evidence.closed, "package-controlled classes stay open");
    assert!(
        evidence.classes.iter().any(|fact| fact.name == "lucide"
            && fact.presence == sm::ElementClassPresence::Present),
        "the documented static lucide class is a proven array item: {evidence:#?}"
    );
    assert_eq!(
        expanded.report.built_css_cascade.decided_absent, 0,
        "an open package class set cannot prove a lucide rule absent"
    );
}

#[test]
fn closed_static_html_attributes_eliminate_dark_theme_custom_property() {
    let light = rule(
        "r1",
        "test",
        json!({"compounds":[{"pseudoClasses":[{"name":"root"}]}]}),
        ([0, 1, 0], None, 1, false),
        "--x",
        vec![json!({"cssProperty":"--x","value":{"kind":"length","value":12.0,"unit":"px"}})],
        json!(null),
    );
    let dark = rule(
        "r2",
        "test",
        json!({"compounds":[{"pseudoClasses":[{"name":"root"}],"attributes":[{"name":"data-theme","operator":"equals","value":"dark"}]}]}),
        ([0, 2, 0], None, 2, false),
        "--x",
        vec![json!({"cssProperty":"--x","value":{"kind":"length","value":20.0,"unit":"px"}})],
        json!(null),
    );
    let width_rule = var_width_rule("r3", 3, "var(--x)");
    let target_decl = declaration("width", "width");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(root, vec![light, dark, width_rule], vec![]);
    source.document_style = Some(sm::DocumentStyle {
        mount_ancestors: vec![
            sm::DocumentElementFacts {
                tag: "html".into(),
                closed: true,
                classes: vec![],
                attributes: std::collections::BTreeMap::from([("lang".into(), "en".into())]),
                location: serde_json::from_value(location()).expect("location"),
            },
            sm::DocumentElementFacts {
                tag: "body".into(),
                closed: true,
                classes: vec![],
                attributes: Default::default(),
                location: serde_json::from_value(location()).expect("location"),
            },
        ],
        ..Default::default()
    });
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 12.0),
        "{target:#?}"
    );
}

#[test]
fn open_static_script_class_evidence_degrades_class_dependent_cascade_values() {
    let width_rule = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let target_decl = declaration("width", "width");
    let mut target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    target_node["classEvidence"] = json!({
        "closed":false,
        "classes":[{"name":"card","presence":"maybe"}],
    });
    target_node["propSources"] = json!([{
        "kind":"opaque",
        "text":"document client script attribute mutation",
    }]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model(root, vec![width_rule], vec![]);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Unresolved { .. })),
        "open script evidence must not prove a class-selected value: {target:#?}"
    );
    assert!(
        expanded
            .report
            .built_css_cascade
            .rows
            .iter()
            .any(|row| row.property == sm::StyleProperty::Width && row.outcome == "unresolved"),
        "{:#?}",
        expanded.report.built_css_cascade.rows
    );
}

#[test]
fn closed_static_class_evidence_still_proves_class_dependent_cascade_values() {
    let width_rule = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let target_decl = declaration("width", "width");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model(root, vec![width_rule], vec![]);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "{target:#?}"
    );
}

#[test]
fn closed_finite_class_evidence_preserves_maybe_alternatives() {
    fn slot(component: &str, name: &str) -> Value {
        json!({
            "id":format!("{component}.{name}"),"name":name,"kind":"prop",
            "type":{"kind":"unknown"},"source":name,"origin":"syntax","location":location(),
        })
    }
    let mut child_root = element(
        "child@0",
        "div",
        "",
        vec![],
        vec![declaration("width", "width")],
    );
    child_root["props"]["className"] = json!({
        "kind":"conditional",
        "condition":{"kind":"slot","slot":"child.capture","path":[]},
        "consequent":{"kind":"literal","value":"capture-frame"},
        "alternate":{"kind":"literal","value":"model-frame-shell"},
    });
    let child = json!({
        "id":"child","name":"child","location":location(),
        "slots":[slot("child","capture")],"root":child_root,
    });
    let instance = json!({
        "kind":"instance","id":"instance@0","component":"child","props":{},"location":location(),
    });
    let root = element("root@0", "section", "shell", vec![instance], vec![]);
    let root_component = json!({"id":"root","name":"root","location":location(),"root":root});
    let source = model_components(
        vec![child, root_component],
        vec![width_rule(
            "r1",
            json!({"compounds":[class(&["capture-frame"])]}),
            1,
            42.0,
        )],
        vec![],
    );
    let expanded = expand(&source, Some(800.0));
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("root")
    };
    let sm::Node::Element(child) = &root.children[0] else {
        panic!("expanded child")
    };
    assert!(
        matches!(width(child), Some(sm::StyleValue::Unresolved { .. })),
        "a closed finite maybe class is uncertain, not proven absent: {child:#?}"
    );
}

#[test]
fn shared_jsx_branch_location_still_finds_the_source_element_for_dynamic_classes() {
    let class_name = json!({
        "kind":"conditional",
        "condition":{"kind":"slot","slot":"root.flag","path":[]},
        "consequent":{"kind":"literal","value":"card tone-alert"},
        "alternate":{"kind":"literal","value":"card tone-alert"},
    });
    let shared_location = json!({"file":"src/test.tsx","line":2,"column":1,"start":2,"end":3});
    let mut target_node = element(
        "target@0",
        "div",
        "",
        vec![],
        vec![json!({
            "property":"color",
            "value":{"kind":"color","value":"#ff0000"},
            "from":{"syntax":"stylesheet","text":"color:#ff0000","location":shared_location},
        })],
    );
    target_node["props"]["className"] = class_name;
    target_node["location"] = shared_location.clone();
    let branch = json!({
        "kind":"branch","id":"branch@0",
        "on":{"kind":"literal","value":false},
        "arms":[
            {"when":{"truthy":true},"children":[{"kind":"placeholder","id":"placeholder@0","reason":"branch not taken","location":shared_location}]},
            {"when":"otherwise","children":[target_node]},
        ],
        "location":shared_location,
    });
    let root = element("root@0", "section", "shell", vec![branch], vec![]);
    let base = rule(
        "r1",
        ".card",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 1, false),
        "color",
        vec![json!({"cssProperty":"color","value":{"kind":"color","value":"#ff0000"}})],
        json!(null),
    );
    let selected = rule(
        "r2",
        ".tone-alert",
        json!({"compounds":[class(&["tone-alert"])]}),
        ([0, 1, 0], None, 2, false),
        "color",
        vec![json!({"cssProperty":"color","value":{"kind":"color","value":"#123456"}})],
        json!(null),
    );
    let expanded = expand(&model(root, vec![base, selected], vec![]), Some(800.0));
    let target = target(&expanded.model);
    let color = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::Color)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(color, Some(sm::StyleValue::Color { value, .. }) if value == "#123456"),
        "the source element must be found even when its JSX branch shares the location: {target:#?}"
    );
}
