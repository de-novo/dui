use dui_core::source_model as sm;
use dui_expand::{ExpandOptions, InputValues, Viewport, expand_model};
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn location() -> Value {
    json!({"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1})
}

fn element(id: &str, tag: &str, class: &str, children: Vec<Value>, style: Vec<Value>) -> Value {
    json!({
        "kind":"element","id":id,"tag":tag,
        "props":{"className":{"kind":"literal","value":class},"data-kind":{"kind":"literal","value":"main"}},
        "style":style,"children":children,"location":location(),
    })
}

fn declaration(property: &str, css_property: &str) -> Value {
    json!({
        "property":property,
        "value":{"kind":"unresolved","text":format!("{css_property}:test"),"reason":"Cannot prove the winning built CSS cascade"},
        "cascade":{"candidateSetId":"c000001","cssProperty":css_property,"proof":"definition-local-incomplete"},
        "from":{"syntax":"stylesheet","text":format!("{css_property}:test"),"location":location()},
    })
}

fn rule(
    id: &str,
    selector: &str,
    ast: Value,
    specificity: [u32; 3],
    layer: Option<&str>,
    order: u32,
    important: bool,
    css_property: &str,
    longhands: Vec<Value>,
    value: Value,
) -> Value {
    let mut rule = json!({
        "id":id,"selector":selector,"selectorAst":ast,"specificity":specificity,
        "sourceOrder":order,"important":important,
        "declarations":[{"cssProperty":css_property,"important":important,"longhands":longhands,
            "from":{"syntax":"stylesheet","text":format!("{css_property}:x"),"location":location()}}],
    });
    if let Some(layer) = layer {
        rule["layer"] = json!(layer);
    }
    if longhands.is_empty() {
        rule["declarations"][0]["longhands"] = json!([{"cssProperty":css_property,"value":value}]);
    }
    rule
}

fn width_rule(id: &str, ast: Value, order: u32, width: f64) -> Value {
    rule(
        id,
        "test",
        ast,
        [0, 1, 0],
        None,
        order,
        false,
        "width",
        vec![json!({"cssProperty":"width","value":{"kind":"length","value":width,"unit":"px"}})],
        json!(null),
    )
}

fn model(root: Value, rules: Vec<Value>, layers: Vec<Value>) -> sm::SourceModel {
    let rule_ids: Vec<Value> = rules.iter().map(|rule| rule["id"].clone()).collect();
    let match_limits: Vec<String> = rules
        .iter()
        .flat_map(|rule| {
            rule.get("matchLimits")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .filter_map(|value| value.as_str().map(str::to_owned))
                .collect::<Vec<_>>()
        })
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    serde_json::from_value(json!({
        "schemaVersion":1,"extractor":{"name":"test","version":"0"},
        "files":[{"path":"src/test.tsx","language":"typescript","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}],
        "components":[{"id":"root","name":"root","location":location(),"root":root}],
        "builtCssCascade":{"version":1,"layers":layers,"rules":rules,
            "candidateSets":[{"id":"c000001","ruleIds":rule_ids}],
            "matchLimits":match_limits,},
    }))
    .expect("test model")
}

fn class(classes: &[&str]) -> Value {
    json!({"classes":classes})
}

fn expand(source: &sm::SourceModel, width: Option<f64>) -> dui_expand::ExpandedModel {
    expand_model(
        source,
        &ExpandOptions {
            component: "root".into(),
            values: InputValues::default(),
            viewport: width.map(|width| Viewport {
                width,
                height: Some(844.0),
                initial_font_size: 16.0,
                color_scheme: None,
            }),
            root_font_size: None,
        },
    )
    .expect("expansion")
}

fn target(model: &sm::SourceModel) -> sm::Element {
    let sm::Node::Element(root) = &model.components[0].root else {
        panic!("root")
    };
    let sm::Node::Element(target) = &root.children[0] else {
        panic!("target")
    };
    target.clone()
}

fn case(ast: Value) -> (dui_expand::ExpandedModel, sm::Element) {
    let target_decl = declaration("width", "width");
    let target_node = element(
        "target@0",
        "div",
        "card w-[700px]",
        vec![],
        vec![target_decl],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model(root, vec![width_rule("r1", ast, 1, 42.0)], vec![]);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    (expanded, target)
}

fn width(target: &sm::Element) -> Option<&sm::StyleValue> {
    target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::Width)
        .map(|declaration| &declaration.value)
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
fn match_limits_make_otherwise_matching_rules_uncertain() {
    let ast = json!({"compounds":[class(&["card"])]});
    let mut candidate = width_rule("r1", ast, 1, 42.0);
    candidate["matchLimits"] = json!([":has()"]);
    let target_decl = declaration("width", "width");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model(root, vec![candidate], vec![]);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    assert!(matches!(
        width(&target),
        Some(sm::StyleValue::Unresolved { .. })
    ));
    assert_eq!(expanded.report.built_css_cascade.still_unresolved, 1);
}

#[test]
fn media_width_negation_and_colour_scheme_are_evaluated() {
    let mut media_rule = width_rule("r2", json!({"compounds":[class(&["card"])]}), 2, 20.0);
    media_rule["specificity"] = json!([0, 2, 0]);
    media_rule["when"] = json!([{"query":"not all and (width>=40rem)","unsupported":["media-logic:not all and (width>=40rem)"]}]);
    let target_decl = declaration("width", "width");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model(
        root,
        vec![
            width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 10.0),
            media_rule,
        ],
        vec![],
    );
    let narrow = expand(&source, Some(390.0));
    assert!(
        matches!(width(&target(&narrow.model)), Some(sm::StyleValue::Length { value, .. }) if *value == 20.0)
    );
    let wide = expand(&source, Some(800.0));
    assert!(
        matches!(width(&target(&wide.model)), Some(sm::StyleValue::Length { value, .. }) if *value == 10.0)
    );
}

#[test]
fn important_layer_order_is_reversed_and_shorthand_resets_participate() {
    let layers = vec![
        json!({"name":"base","order":0}),
        json!({"name":"utilities","order":1}),
    ];
    let ast = json!({"compounds":[class(&["card"])]});
    let value = |width: f64| {
        vec![json!({"cssProperty":"width","value":{"kind":"length","value":width,"unit":"px"}})]
    };
    let rules = vec![
        rule(
            "a-base-normal",
            "x",
            ast.clone(),
            [0, 1, 0],
            Some("base"),
            1,
            false,
            "width",
            value(1.0),
            json!(null),
        ),
        rule(
            "b-utility-normal",
            "x",
            ast.clone(),
            [0, 1, 0],
            Some("utilities"),
            2,
            false,
            "width",
            value(2.0),
            json!(null),
        ),
        rule(
            "c-base-important",
            "x",
            ast.clone(),
            [0, 1, 0],
            Some("base"),
            3,
            true,
            "width",
            value(3.0),
            json!(null),
        ),
        rule(
            "d-utility-important",
            "x",
            ast.clone(),
            [0, 1, 0],
            Some("utilities"),
            4,
            true,
            "width",
            value(4.0),
            json!(null),
        ),
    ];
    let target_decl = declaration("width", "width");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let expanded = expand(&model(root, rules, layers), Some(800.0));
    assert!(
        matches!(width(&target(&expanded.model)), Some(sm::StyleValue::Length { value, .. }) if *value == 3.0),
        "important layered order must reverse"
    );

    let reset = json!({"cssProperty":"border","important":false,"longhands":[{"cssProperty":"border-top-width","value":{"kind":"length","value":1,"unit":"px"}}],
        "omittedLonghandResets":[
            {"cssProperty":"border-top-style","value":{"kind":"keyword","value":"none"}},
            {"cssProperty":"border-right-style","value":{"kind":"keyword","value":"none"}},
            {"cssProperty":"border-bottom-style","value":{"kind":"keyword","value":"none"}},
            {"cssProperty":"border-left-style","value":{"kind":"keyword","value":"none"}}],
        "from":{"syntax":"stylesheet","text":"border:1px","location":location()}});
    let mut reset_rule = width_rule("reset", json!({"compounds":[class(&["card"])]}), 1, 0.0);
    reset_rule["declarations"] = json!([reset]);
    let target_decl = declaration("borderStyle", "border-style");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let expanded = expand(&model(root, vec![reset_rule], vec![]), Some(800.0));
    let target = target(&expanded.model);
    assert!(target.style.iter().any(|declaration| {
        declaration.property == sm::StyleProperty::BorderStyle
            && matches!(&declaration.value, sm::StyleValue::Keyword { value } if value == "none")
    }));
}

#[test]
fn document_root_dark_class_and_colour_scheme_media_participate() {
    let target_decl = declaration("width", "width");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut dark_rule = width_rule(
        "r1",
        json!({"compounds":[class(&["dark"]),class(&["card"])],"combinators":["descendant"]}),
        1,
        44.0,
    );
    dark_rule["when"] = json!([{"query":"(prefers-color-scheme: dark)","colorScheme":"dark"}]);
    let mut source = model(root, vec![dark_rule], vec![]);
    source.document_style = serde_json::from_value(json!({
        "root":{"style":[{
            "property":"colorScheme","value":{"kind":"keyword","value":"dark"},
            "from":{"syntax":"stylesheet","text":"color-scheme:dark","location":location()}
        }]}
    }))
    .expect("document style");
    let expanded = expand(&source, Some(800.0));
    assert!(
        matches!(width(&target(&expanded.model)), Some(sm::StyleValue::Length { value, .. }) if *value == 44.0),
        "proven document dark evidence must complete the html ancestor and media condition"
    );
}

#[test]
fn opaque_background_shorthand_still_resets_background_color() {
    let target_decl = declaration("background", "background-color");
    let target_node = element("target@0", "button", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut background_rule = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 0.0);
    background_rule["declarations"] = json!([{
        "cssProperty":"background","important":false,
        "longhands":[{"cssProperty":"background","value":{"kind":"unresolved","text":"0 0","reason":"Cannot decompose CSS shorthand locally"}}],
        "omittedLonghandResets":[],
        "from":{"syntax":"stylesheet","text":"background:0 0","location":location()}
    }]);
    let expanded = expand(&model(root, vec![background_rule], vec![]), Some(800.0));
    let target = target(&expanded.model);
    assert!(target.style.iter().any(|declaration| {
        declaration.property == sm::StyleProperty::Background
            && matches!(&declaration.value, sm::StyleValue::Unresolved { reason, .. } if reason == "Cannot decompose CSS shorthand locally")
    }));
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
        evidence.classes.iter().any(|fact| fact.name == "lucide"),
        "the documented static lucide class stays visible: {evidence:#?}"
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
