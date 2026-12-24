//! JSON of source models, elements and their declarations.

use crate::support::cases::expand;
use crate::support::rules::grid_rule;
use crate::support::values::target;
use dui_core::source_model as sm;
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub(crate) fn location() -> Value {
    json!({"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1})
}

pub(crate) fn element(
    id: &str,
    tag: &str,
    class: &str,
    children: Vec<Value>,
    style: Vec<Value>,
) -> Value {
    json!({
        "kind":"element","id":id,"tag":tag,
        "props":{"className":{"kind":"literal","value":class},"data-kind":{"kind":"literal","value":"main"}},
        "style":style,"children":children,"location":location(),
    })
}

pub(crate) fn declaration(property: &str, css_property: &str) -> Value {
    json!({
        "property":property,
        "value":{"kind":"unresolved","text":format!("{css_property}:test"),"reason":"Cannot prove the winning built CSS cascade"},
        "cascade":{"candidateSetId":"c000001","cssProperty":css_property,"proof":"definition-local-incomplete"},
        "from":{"syntax":"stylesheet","text":format!("{css_property}:test"),"location":location()},
    })
}

pub(crate) fn model(root: Value, rules: Vec<Value>, layers: Vec<Value>) -> sm::SourceModel {
    model_with_keyframes(root, rules, layers, vec![])
}

pub(crate) fn model_with_keyframes(
    root: Value,
    rules: Vec<Value>,
    layers: Vec<Value>,
    keyframes: Vec<Value>,
) -> sm::SourceModel {
    model_components_with_keyframes(
        vec![json!({"id":"root","name":"root","location":location(),"root":root})],
        rules,
        layers,
        keyframes,
    )
}

pub(crate) fn model_components(
    components: Vec<Value>,
    rules: Vec<Value>,
    layers: Vec<Value>,
) -> sm::SourceModel {
    model_components_with_keyframes(components, rules, layers, vec![])
}

fn model_components_with_keyframes(
    components: Vec<Value>,
    rules: Vec<Value>,
    layers: Vec<Value>,
    keyframes: Vec<Value>,
) -> sm::SourceModel {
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
        "components":components,
        "builtCssCascade":{"version":1,"layers":layers,"rules":rules,"keyframes":keyframes,
            "candidateSets":[{"id":"c000001","ruleIds":rule_ids}],
            "matchLimits":match_limits,},
    }))
    .expect("test model")
}

pub(crate) fn class(classes: &[&str]) -> Value {
    json!({"classes":classes})
}

pub(crate) fn grid_target(css_property: &str, raw: &str) -> sm::Element {
    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(root, vec![grid_rule("r1", 1, css_property, raw)], vec![]);
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    target(&expanded.model)
}

pub(crate) fn nested_target(model: &sm::SourceModel, path: &[usize]) -> sm::Element {
    let mut node = &model.components[0].root;
    for index in path {
        node = node.children()[*index];
    }
    let sm::Node::Element(element) = node else {
        panic!("target element")
    };
    element.clone()
}

pub(crate) fn keyframe_var_panel(source: &sm::SourceModel) -> sm::Element {
    let expanded = expand(source, Some(800.0));
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("root");
    };
    let sm::Node::Element(panel) = &root.children[0] else {
        panic!("panel");
    };
    panel.clone()
}

pub(crate) fn border_target_style() -> Vec<Value> {
    vec![
        declaration("borderTopWidth", "border-top-width"),
        declaration("borderTopStyle", "border-top-style"),
        declaration("borderTopColor", "border-top-color"),
    ]
}

pub(crate) fn direct_declaration(property: &str, value: Value, text: &str) -> Value {
    json!({
        "property":property,
        "value":value,
        "from":{"syntax":"stylesheet","text":text,"location":location()},
    })
}

pub(crate) fn style_object_custom(target: &mut Value, name: &str, value: &str) {
    target["props"]["style"] = json!({"kind":"literal","value":{name:value}});
}

pub(crate) fn element_with_props(id: &str, tag: &str, props: Value, children: Vec<Value>) -> Value {
    json!({
        "kind":"element","id":id,"tag":tag,"props":props,
        "style":[],"children":children,"location":location(),
    })
}

// --- #895: container queries, root inherit seeding, list-style-type, SVG transform ---

pub(crate) fn close_static_document(source: &mut sm::SourceModel) {
    let mount_ancestors: Vec<sm::DocumentElementFacts> = serde_json::from_value(json!([
        {"tag":"html","closed":true,"classes":[],"attributes":{},"location":location()},
        {"tag":"body","closed":true,"classes":[],"attributes":{},"location":location()}
    ]))
    .expect("mount ancestors");
    let document = source.document_style.get_or_insert_with(Default::default);
    if document.mount_ancestors.is_empty() {
        document.mount_ancestors = mount_ancestors;
    }
}
