//! Class and attribute evidence of dynamic values and component instances.

use crate::support::cases::{case, expand};
use crate::support::model::{
    class, close_static_document, declaration, element, location, model, model_components,
};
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
fn caller_class_provenance_survives_component_inlining() {
    let child_root = json!({
        "kind":"element","id":"child@0","tag":"div",
        "props":{"className":{"kind":"slot","slot":"child.className","path":[]}},
        "style":[],"children":[],"location":location(),
    });
    let child = json!({"id":"child","name":"child","location":location(),"root":child_root,
        "slots":[{"id":"child.className","name":"className","kind":"prop","optional":true,"type":{"kind":"unknown"},"source":"className","origin":"syntax","location":location()}]});
    let instance = json!({"kind":"instance","id":"root@instance","component":"child",
        "props":{"className":{"kind":"literal","value":"caller-class"}},"location":location()});
    let root = json!({"kind":"element","id":"root@0","tag":"section","props":{},"style":[],"children":[instance],"location":location()});
    let source: sm::SourceModel = serde_json::from_value(json!({
        "schemaVersion":1,"extractor":{"name":"test","version":"0"},
        "files":[{"path":"src/test.tsx","language":"typescript","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}],
        "components":[child,{"id":"root","name":"root","location":location(),"root":root}]
    })).expect("model");
    let expanded = expand(&source, None);
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("root")
    };
    let sm::Node::Element(child) = &root.children[0] else {
        panic!("child")
    };
    let evidence = child
        .class_evidence
        .as_ref()
        .expect("caller class evidence");
    let fact = evidence
        .classes
        .iter()
        .find(|fact| fact.name == "caller-class")
        .expect("caller class");
    assert_eq!(fact.presence, sm::ElementClassPresence::Present);
    assert!(
        fact.sources
            .iter()
            .any(|source| source.instance == "root@instance" && source.prop == "className"),
        "{fact:#?}"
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
fn exact_instance_class_closure_proves_unpassed_caller_classes_absent() {
    fn slot(component: &str, name: &str) -> Value {
        json!({
            "id":format!("{component}.{name}"),"name":name,"kind":"prop",
            "type":{"kind":"unknown"},"source":name,"origin":"syntax","location":location(),
        })
    }
    let mut child_root = element(
        "child@0",
        "div",
        "base",
        vec![],
        vec![declaration("width", "width")],
    );
    child_root["props"]["className"] = json!({"kind":"array","items":[
        {"kind":"literal","value":"base"},
        {"kind":"slot","slot":"child.className"},
    ]});
    let child = json!({
        "id":"child","name":"child","location":location(),
        "slots":[slot("child","className")],"root":child_root,
    });
    let instance = json!({
        "kind":"instance","id":"instance@0","component":"child","props":{},"location":location(),
    });
    let root = element("root@0", "section", "shell", vec![instance], vec![]);
    let root_component = json!({"id":"root","name":"root","location":location(),"root":root});
    let source = model_components(
        vec![child, root_component],
        vec![
            width_rule("r1", json!({"compounds":[class(&["base"])]}), 1, 10.0),
            width_rule("r2", json!({"compounds":[class(&["caller"])]}), 2, 42.0),
        ],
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
        matches!(width(child), Some(sm::StyleValue::Length { value, .. }) if *value == 10.0),
        "an omitted className prop closes the exact-instance class list: {child:#?}"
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

fn dynamic_class_template_model(instance_props: Value) -> sm::SourceModel {
    fn prop_slot(component: &str, name: &str) -> Value {
        json!({
            "id":format!("{component}.{name}"),"name":name,"kind":"prop","optional":true,
            "type":{"kind":"unknown"},"source":name,"origin":"syntax","location":location(),
        })
    }
    let child_location = json!({"file":"src/test.tsx","line":10,"column":1,"start":100,"end":200});
    let mut child_root = element(
        "child@0",
        "div",
        "",
        vec![],
        vec![json!({
            "property":"width",
            "value":{"kind":"length","value":42,"unit":"px"},
            "from":{"syntax":"stylesheet","text":"width:42px","location":child_location},
        })],
    );
    child_root["location"] = child_location;
    child_root["props"]["className"] = json!({
        "kind":"binary","operator":"+",
        "left":{"kind":"literal","value":"base"},
        "right":{"kind":"conditional",
            "condition":{"kind":"slot","slot":"child.className","path":[]},
            "consequent":{"kind":"binary","operator":"+",
                "left":{"kind":"literal","value":" "},
                "right":{"kind":"slot","slot":"child.className","path":[]}},
            "alternate":{"kind":"literal","value":""}},
    });
    let child = json!({
        "id":"child","name":"child","location":location(),
        "slots":[prop_slot("child","className")],"root":child_root,
    });
    let instance = json!({
        "kind":"instance","id":"instance@0","component":"child","props":instance_props,
        "location":{"file":"src/test.tsx","line":20,"column":1,"start":300,"end":400},
    });
    let root = element("root@0", "section", "shell", vec![instance], vec![]);
    let root_component = json!({"id":"root","name":"root","location":location(),"root":root});
    model_components(
        vec![child, root_component],
        vec![
            width_rule("r1", json!({"compounds":[class(&["base"])]}), 1, 10.0),
            width_rule("r2", json!({"compounds":[class(&["caller"])]}), 2, 42.0),
        ],
        vec![],
    )
}

fn expanded_instance_child(expanded: &dui_expand::ExpandedModel) -> sm::Element {
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("root")
    };
    let sm::Node::Element(child) = &root.children[0] else {
        panic!("expanded child")
    };
    child.clone()
}

#[test]
fn absent_optional_class_prop_reproves_a_dynamic_template_to_the_concrete_winner() {
    let expanded = expand(&dynamic_class_template_model(json!({})), Some(800.0));
    let child = expanded_instance_child(&expanded);
    assert!(
        child
            .class_evidence
            .as_ref()
            .is_some_and(|evidence| evidence.closed),
        "the omitted optional class prop closes this instance's class evidence: {child:#?}"
    );
    assert!(
        matches!(width(&child), Some(sm::StyleValue::Length { value, .. }) if *value == 10.0),
        "the proven instance class list must disprove the caller-only challenger: {child:#?}"
    );
}

#[test]
fn unknown_optional_class_prop_still_degrades_a_dynamic_template_to_unresolved() {
    let expanded = expand(
        &dynamic_class_template_model(json!({
            "className":{"kind":"opaque","text":"runtimeClassName","reads":[]}
        })),
        Some(800.0),
    );
    let child = expanded_instance_child(&expanded);
    assert!(
        child
            .class_evidence
            .as_ref()
            .is_some_and(|evidence| !evidence.closed),
        "an opaque caller class must keep the instance class set open: {child:#?}"
    );
    assert!(
        matches!(width(&child), Some(sm::StyleValue::Unresolved { .. })),
        "the unproven caller class keeps an equally or higher ranked candidate uncertain: {child:#?}"
    );
}

#[test]
fn evaluated_absent_source_props_prove_attributes_absent_for_the_instance() {
    fn prop_slot(component: &str, name: &str) -> Value {
        json!({
            "id":format!("{component}.{name}"),"name":name,"kind":"prop","optional":true,
            "type":{"kind":"unknown"},"source":name,"origin":"syntax","location":location(),
        })
    }
    let child_location = json!({"file":"src/test.tsx","line":30,"column":1,"start":500,"end":600});
    let mut child_root = element(
        "child@0",
        "button",
        "base",
        vec![],
        vec![declaration("width", "width")],
    );
    child_root["location"] = child_location;
    child_root["props"]["aria-pressed"] = json!({"kind":"slot","slot":"child.pressed","path":[]});
    let child = json!({
        "id":"child","name":"child","location":location(),
        "slots":[prop_slot("child","pressed")],"root":child_root,
    });
    let instance = json!({
        "kind":"instance","id":"instance@0","component":"child","props":{},
        "location":{"file":"src/test.tsx","line":40,"column":1,"start":700,"end":800},
    });
    let root = element("root@0", "section", "shell", vec![instance], vec![]);
    let root_component = json!({"id":"root","name":"root","location":location(),"root":root});
    let base = width_rule("r1", json!({"compounds":[class(&["base"])]}), 1, 10.0);
    let pressed = rule(
        "r2",
        ".base[aria-pressed=true]",
        json!({"compounds":[{"classes":["base"],"attributes":[{"name":"aria-pressed","operator":"equals","value":"true"}]}]}),
        ([0, 2, 0], None, 2, false),
        "width",
        vec![json!({"cssProperty":"width","value":{"kind":"length","value":42.0,"unit":"px"}})],
        json!(null),
    );
    let expanded = expand(
        &model_components(vec![child, root_component], vec![base, pressed], vec![]),
        Some(800.0),
    );
    let child = expanded_instance_child(&expanded);
    assert!(
        matches!(width(&child), Some(sm::StyleValue::Length { value, .. }) if *value == 10.0),
        "the omitted prop evaluates to no rendered aria attribute, so the pressed challenger is absent: {child:#?}"
    );
}

#[test]
fn open_dynamic_class_evidence_does_not_keep_guessed_stylesheet_values() {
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
    target_node["propSources"] = json!([
        {"kind":"object","properties":{"className":{"kind":"opaque","text":"runtimeClassName","reads":[]}}},
    ]);
    target_node["location"] = shared_location.clone();
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let red = rule(
        "r1",
        ".card",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 1, false),
        "color",
        vec![json!({"cssProperty":"color","value":{"kind":"color","value":"#ff0000"}})],
        json!(null),
    );
    let expanded = expand(&model(root, vec![red], vec![]), Some(800.0));
    let target = target(&expanded.model);
    assert!(
        !target.style.iter().any(|declaration| {
            declaration.property == sm::StyleProperty::Color
                && matches!(&declaration.value, sm::StyleValue::Color { value, .. } if value == "#ff0000")
        }),
        "a dynamic class that cannot be proven closed must not preserve a guessed concrete cascade value: {target:#?}"
    );
}

#[test]
fn repeated_component_instances_each_keep_closed_dom_attribute_proof() {
    let base_color = rule(
        "r1",
        ".ctrl",
        json!({"compounds":[class(&["ctrl"])]}),
        ([0, 1, 0], None, 1, false),
        "color",
        vec![json!({"cssProperty":"color","value":{"kind":"color","value":"#191919"}})],
        json!(null),
    );
    let pressed_color = rule(
        "r2",
        ".ctrl[aria-pressed=true]",
        json!({"compounds":[{"classes":["ctrl"],"attributes":[{"name":"aria-pressed","operator":"equals","value":"true"}]}]}),
        ([0, 2, 0], None, 2, false),
        "color",
        vec![json!({"cssProperty":"color","value":{"kind":"color","value":"#ffffff"}})],
        json!(null),
    );
    let icon_border = rule(
        "r3",
        "svg",
        json!({"compounds":[{"tag":"svg"}]}),
        ([0, 0, 1], None, 3, false),
        "border-top-color",
        vec![
            json!({"cssProperty":"border-top-color","value":{"kind":"keyword","value":"currentcolor"}}),
        ],
        json!(null),
    );
    let btn_loc = json!({"file":"src/test.tsx","line":10,"column":1,"start":100,"end":120});
    let svg_loc = json!({"file":"src/test.tsx","line":11,"column":1,"start":121,"end":140});
    let button_component = json!({
        "id": "src/test.tsx#Ctrl",
        "name": "Ctrl",
        "location": btn_loc,
        "slots": [{
            "id": "src/test.tsx#Ctrl.pressed",
            "name": "pressed",
            "kind": "prop",
            "type": {"kind": "boolean"},
            "optional": true,
            "origin": "syntax",
            "location": btn_loc,
        }],
        "root": {
            "kind": "element",
            "id": "src/test.tsx#Ctrl@0",
            "tag": "button",
            "props": {
                "className": {"kind": "literal", "value": "ctrl"},
                "aria-pressed": {"kind": "slot", "slot": "src/test.tsx#Ctrl.pressed"},
            },
            "style": [],
            "children": [{
                "kind": "element",
                "id": "src/test.tsx#Ctrl@0.0",
                "tag": "svg",
                "props": {},
                "style": [],
                "children": [],
                "location": svg_loc,
            }],
            "location": btn_loc,
        },
    });
    let root_component = json!({
        "id": "root",
        "name": "root",
        "location": location(),
        "root": {
            "kind": "element",
            "id": "root@0",
            "tag": "div",
            "props": {},
            "style": [],
            "children": [
                {"kind": "instance", "id": "inst@0", "component": "src/test.tsx#Ctrl", "props": {}, "children": [], "location": location()},
                {"kind": "instance", "id": "inst@1", "component": "src/test.tsx#Ctrl", "props": {}, "children": [], "location": location()},
                {"kind": "instance", "id": "inst@2", "component": "src/test.tsx#Ctrl", "props": {"pressed": {"kind": "literal", "value": true}}, "children": [], "location": location()},
            ],
            "location": location(),
        },
    });
    let mut source = model_components(
        vec![root_component, button_component],
        vec![base_color, pressed_color, icon_border],
        vec![],
    );
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let sm::Node::Element(root) = &expanded
        .model
        .components
        .iter()
        .find(|component| component.id == "root")
        .expect("root component")
        .root
    else {
        panic!("expected root element");
    };
    let expected = ["#191919", "#191919", "#ffffff"];
    assert_eq!(root.children.len(), expected.len());
    for (index, expected_color) in expected.iter().enumerate() {
        let sm::Node::Element(button) = &root.children[index] else {
            panic!("expected button at index {index}");
        };
        assert!(
            button.style.iter().any(|declaration| {
                declaration.property == sm::StyleProperty::Color
                    && matches!(&declaration.value, sm::StyleValue::Color { value, .. } if value == expected_color)
            }),
            "button {index} should resolve color {expected_color}: {button:#?}"
        );
        let sm::Node::Element(svg) = &button.children[0] else {
            panic!("expected svg child at index {index}");
        };
        assert!(
            svg.style.iter().any(|declaration| {
                declaration.property == sm::StyleProperty::BorderTopColor
                    && matches!(&declaration.value, sm::StyleValue::Color { value, .. } if value == expected_color)
            }),
            "svg {index} should resolve currentcolor border-top-color {expected_color}: {svg:#?}"
        );
    }
}

#[test]
fn repeated_component_instances_do_not_clobber_open_spread_across_siblings() {
    let base_color = rule(
        "r1",
        ".ctrl",
        json!({"compounds":[class(&["ctrl"])]}),
        ([0, 1, 0], None, 1, false),
        "color",
        vec![json!({"cssProperty":"color","value":{"kind":"color","value":"#191919"}})],
        json!(null),
    );
    let pressed_color = rule(
        "r2",
        ".ctrl[aria-pressed=true]",
        json!({"compounds":[{"classes":["ctrl"],"attributes":[{"name":"aria-pressed","operator":"equals","value":"true"}]}]}),
        ([0, 2, 0], None, 2, false),
        "color",
        vec![json!({"cssProperty":"color","value":{"kind":"color","value":"#ffffff"}})],
        json!(null),
    );
    let btn_loc = json!({"file":"src/test.tsx","line":10,"column":1,"start":100,"end":120});
    let button_component = json!({
        "id": "src/test.tsx#Ctrl",
        "name": "Ctrl",
        "location": btn_loc,
        "slots": [{
            "id": "src/test.tsx#Ctrl....rest",
            "name": "...rest",
            "kind": "prop",
            "type": {"kind": "unknown"},
            "origin": "syntax",
            "location": btn_loc,
        }],
        "root": {
            "kind": "element",
            "id": "src/test.tsx#Ctrl@0",
            "tag": "button",
            "propSources": [{"kind": "slot", "slot": "src/test.tsx#Ctrl....rest"}],
            "props": {
                "className": {"kind": "literal", "value": "ctrl"},
            },
            "style": [],
            "children": [],
            "location": btn_loc,
        },
    });
    let root_component = json!({
        "id": "root",
        "name": "root",
        "location": location(),
        "root": {
            "kind": "element",
            "id": "root@0",
            "tag": "div",
            "props": {},
            "style": [],
            "children": [
                {
                    "kind": "instance",
                    "id": "inst@0",
                    "component": "src/test.tsx#Ctrl",
                    "propSources": [{"kind": "opaque", "text": "dynamicProps"}],
                    "props": {},
                    "children": [],
                    "location": location(),
                },
                {
                    "kind": "instance",
                    "id": "inst@1",
                    "component": "src/test.tsx#Ctrl",
                    "props": {},
                    "children": [],
                    "location": location(),
                },
            ],
            "location": location(),
        },
    });
    let source = model_components(
        vec![root_component, button_component],
        vec![base_color, pressed_color],
        vec![],
    );
    let expanded = expand(&source, Some(800.0));
    let sm::Node::Element(root) = &expanded
        .model
        .components
        .iter()
        .find(|component| component.id == "root")
        .expect("root component")
        .root
    else {
        panic!("expected root element");
    };
    let sm::Node::Element(open_button) = &root.children[0] else {
        panic!("expected first button");
    };
    assert!(
        open_button.style.iter().any(|declaration| {
            declaration.property == sm::StyleProperty::Color
                && matches!(declaration.value, sm::StyleValue::Unresolved { .. })
        }),
        "an instance with an unproven spread must stay unresolved even when a sibling is closed: {open_button:#?}"
    );
    let sm::Node::Element(closed_button) = &root.children[1] else {
        panic!("expected second button");
    };
    assert!(
        closed_button.style.iter().any(|declaration| {
            declaration.property == sm::StyleProperty::Color
                && matches!(&declaration.value, sm::StyleValue::Color { value, .. } if value == "#191919")
        }),
        "a closed sibling instance still proves color #191919: {closed_button:#?}"
    );
}

#[test]
fn unproven_prop_with_undefined_placeholder_is_not_treated_as_absent() {
    let base_color = rule(
        "r1",
        ".ctrl",
        json!({"compounds":[class(&["ctrl"])]}),
        ([0, 1, 0], None, 1, false),
        "color",
        vec![json!({"cssProperty":"color","value":{"kind":"color","value":"#191919"}})],
        json!(null),
    );
    let pressed_color = rule(
        "r2",
        ".ctrl[aria-pressed=true]",
        json!({"compounds":[{"classes":["ctrl"],"attributes":[{"name":"aria-pressed","operator":"equals","value":"true"}]}]}),
        ([0, 2, 0], None, 2, false),
        "color",
        vec![json!({"cssProperty":"color","value":{"kind":"color","value":"#ffffff"}})],
        json!(null),
    );
    let root_component = json!({
        "id": "root",
        "name": "root",
        "location": location(),
        "slots": [{
            "id": "root.pressed",
            "name": "pressed",
            "kind": "prop",
            "type": {"kind": "boolean"},
            "optional": true,
            "origin": "syntax",
            "location": location(),
        }],
        "root": {
            "kind": "element",
            "id": "root@0",
            "tag": "button",
            "props": {
                "className": {"kind": "literal", "value": "ctrl"},
                "aria-pressed": {"kind": "slot", "slot": "root.pressed"},
            },
            "style": [],
            "children": [],
            "location": location(),
        },
    });
    let source = model_components(
        vec![root_component],
        vec![base_color, pressed_color],
        vec![],
    );
    let expanded = expand(&source, Some(800.0));
    let sm::Node::Element(button) = &expanded
        .model
        .components
        .iter()
        .find(|component| component.id == "root")
        .expect("root component")
        .root
    else {
        panic!("expected root button");
    };
    assert!(
        button.style.iter().any(|declaration| {
            declaration.property == sm::StyleProperty::Color
                && matches!(declaration.value, sm::StyleValue::Unresolved { .. })
        }),
        "an unproven root prop must keep [aria-pressed=true] uncertain: {button:#?}"
    );
}
