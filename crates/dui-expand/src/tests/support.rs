//! Models, rules and lookups shared by the expansion tests.

use crate::expand_model;
use crate::options::{ExpandError, ExpandOptions, ExpandedModel, InputValues};
use dui_core::source_model as sm;
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub(crate) fn location() -> Value {
    json!({"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1})
}

pub(crate) fn slot(component: &str, name: &str, kind: &str) -> Value {
    json!({
        "id": format!("{component}.{name}"),
        "name": name,
        "kind": kind,
        "type": {"kind":"unknown"},
        "source": name,
        "origin": "syntax",
        "location": location(),
    })
}

pub(crate) fn component(id: &str, root: Value, slots: Vec<Value>) -> Value {
    let mut component = json!({
        "id": id,
        "name": id.rsplit('#').next().unwrap_or(id),
        "location": location(),
        "root": root,
    });
    if !slots.is_empty() {
        component["slots"] = Value::Array(slots);
    }
    component
}

pub(crate) fn element(id: &str, tag: &str, children: Vec<Value>) -> Value {
    json!({
        "kind":"element",
        "id":id,
        "tag":tag,
        "children":children,
        "location":location(),
    })
}

pub(super) fn text(id: &str, parts: Vec<Value>) -> Value {
    json!({"kind":"text","id":id,"parts":parts,"location":location()})
}

pub(crate) fn slot_expr(component: &str, name: &str) -> Value {
    json!({"kind":"slot","slot":format!("{component}.{name}")})
}

pub(crate) fn model(components: Vec<Value>) -> sm::SourceModel {
    serde_json::from_value(json!({
        "schemaVersion":1,
        "extractor":{"name":"test","version":"0"},
        "files":[{"path":"src/test.tsx","language":"typescript","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}],
        "components":components,
    }))
    .expect("test model must deserialize")
}

pub(crate) fn expand(
    model: &sm::SourceModel,
    slots: BTreeMap<String, Value>,
) -> Result<ExpandedModel, ExpandError> {
    expand_model(
        model,
        &ExpandOptions {
            component: "root".to_owned(),
            values: InputValues {
                slots,
                ..InputValues::default()
            },
            viewport: None,
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
}

pub(crate) fn root_component(model: &sm::SourceModel) -> &sm::Component {
    model
        .components
        .iter()
        .find(|component| component.id == "root")
        .expect("root component")
}

pub(crate) fn registry_class(helper: &str, arguments: Vec<Value>, config: Value) -> Value {
    let mut registry = json!({
        "rule":"test-0",
        "package":"test@1.0.0",
        "helper":helper,
        "arguments":arguments,
    });
    if !config.is_null() {
        registry["config"] = config;
    }
    json!({"kind":"registryClass","registryClass":registry})
}

pub(crate) fn class_evidence(expanded: &ExpandedModel) -> &sm::ElementClassEvidence {
    let sm::Node::Element(root) = &root_component(&expanded.model).root else {
        panic!("root must be an element")
    };
    root.class_evidence.as_ref().expect("class evidence")
}

pub(crate) fn expand_class_expr(expr: Value, slots: BTreeMap<String, Value>) -> ExpandedModel {
    let mut root_element = element("root@0", "div", vec![]);
    root_element["props"] = json!({"className":expr});
    let root = component(
        "root",
        root_element,
        vec![
            slot("root", "flag", "external"),
            slot("root", "className", "external"),
            slot("root", "tone", "external"),
        ],
    );
    let source = model(vec![root]);
    expand(&source, slots).expect("registry helper expansion")
}

pub(super) fn style_declaration(property: &str, value: Value) -> Value {
    json!({
        "property": property,
        "value": value,
        "from": {
            "syntax": "inline",
            "text": format!("{property}: fixture"),
            "location": location(),
        },
    })
}

pub(super) fn program_text_model(program: sm::Expr) -> sm::SourceModel {
    let program = serde_json::to_value(program).expect("program json");
    model(vec![component(
        "root",
        text("root@0", vec![program]),
        vec![slot("root", "items", "external")],
    )])
}

pub(super) fn expanded_text(expanded: &ExpandedModel) -> String {
    serde_json::to_string(&root_component(&expanded.model).root).expect("root json")
}

pub(super) fn binding(name: &str) -> sm::Expr {
    sm::Expr::Binding {
        name: name.into(),
        path: vec![],
    }
}

pub(super) fn number(value: f64) -> sm::Expr {
    sm::Expr::Literal {
        value: serde_json::Number::from_f64(value).expect("finite").into(),
    }
}

pub(super) fn text_literal(value: &str) -> sm::Expr {
    sm::Expr::Literal {
        value: value.into(),
    }
}

pub(super) fn builtin(name: &str, arguments: Vec<sm::Expr>) -> sm::Expr {
    sm::Expr::Builtin {
        name: name.into(),
        arguments,
    }
}

pub(super) fn empty_built_css_cascade() -> sm::BuiltCssCascade {
    sm::BuiltCssCascade {
        version: 1,
        support_baseline: None,
        layers: Vec::new(),
        rules: Vec::new(),
        registered_properties: Vec::new(),
        keyframes: Vec::new(),
        candidate_sets: Vec::new(),
        match_limits: Vec::new(),
        unknown_sheets: Vec::new(),
    }
}

pub(super) fn find_element<'a>(node: &'a sm::Node, tag: &str) -> Option<&'a sm::Element> {
    match node {
        sm::Node::Element(element) => {
            if element.tag == tag {
                return Some(element);
            }
            element
                .children
                .iter()
                .find_map(|child| find_element(child, tag))
        }
        sm::Node::Layer(layer) => layer
            .children
            .iter()
            .find_map(|child| find_element(child, tag)),
        sm::Node::Fragment(fragment) => fragment
            .children
            .iter()
            .find_map(|child| find_element(child, tag)),
        sm::Node::Instance(instance) => instance
            .children
            .iter()
            .find_map(|child| find_element(child, tag)),
        sm::Node::Branch(branch) => branch
            .arms
            .iter()
            .flat_map(|arm| arm.children.iter())
            .find_map(|child| find_element(child, tag)),
        sm::Node::List(list) => list
            .children
            .iter()
            .find_map(|child| find_element(child, tag)),
        sm::Node::RenderFunction(function) => function
            .children
            .iter()
            .find_map(|child| find_element(child, tag)),
        sm::Node::CreateElement(create) => create
            .children
            .iter()
            .find_map(|child| find_element(child, tag)),
        sm::Node::Text(_)
        | sm::Node::Outlet(_)
        | sm::Node::Invoke(_)
        | sm::Node::Placeholder(_) => None,
    }
}

pub(super) fn style_value(element: &sm::Element, property: sm::StyleProperty) -> &sm::StyleValue {
    &element
        .style
        .iter()
        .find(|declaration| declaration.property == property)
        .unwrap_or_else(|| panic!("missing {property:?} on {}", element.tag))
        .value
}

pub(super) fn built_css_source(text: &str) -> sm::StyleSource {
    sm::StyleSource {
        syntax: sm::StyleSyntax::Stylesheet,
        text: text.into(),
        location: serde_json::from_value(location()).expect("location"),
    }
}

pub(super) fn built_css_rule_with_declarations(
    id: &str,
    order: u32,
    declarations: &[(&str, &str)],
) -> sm::BuiltCssRule {
    let (selector_ast, specificity, match_limits) = dui_css::parse_selector("div");
    sm::BuiltCssRule {
        id: id.into(),
        selector: "div".into(),
        selector_ast,
        specificity,
        layer: None,
        source_order: order,
        important: false,
        when: Vec::new(),
        containers: Vec::new(),
        match_limits: match_limits.into_iter().collect(),
        declarations: declarations
            .iter()
            .map(|(name, value)| {
                dui_css::expand_declaration(
                    name,
                    value,
                    false,
                    built_css_source(&format!("{name}: {value}")),
                )
            })
            .collect(),
    }
}

pub(super) fn built_css_rule(id: &str, order: u32, name: &str, value: &str) -> sm::BuiltCssRule {
    built_css_rule_with_declarations(id, order, &[(name, value)])
}

pub(super) fn custom_property_rule(
    id: &str,
    order: u32,
    name: &str,
    value: &str,
) -> sm::BuiltCssRule {
    built_css_rule(id, order, name, value)
}

pub(super) fn expand_with_built_css_rules(rules: Vec<sm::BuiltCssRule>) -> ExpandedModel {
    let mut source = model(vec![component(
        "root",
        element("root@0", "div", vec![]),
        vec![],
    )]);
    source.extractor.name = "dui-lang-html".into();
    source.built_css_cascade = Some(sm::BuiltCssCascade {
        version: 1,
        support_baseline: None,
        layers: Vec::new(),
        candidate_sets: vec![sm::BuiltCssCandidateSet {
            id: "expanded-element-candidates".into(),
            rule_ids: rules.iter().map(|rule| rule.id.clone()).collect(),
        }],
        registered_properties: Vec::new(),
        keyframes: Vec::new(),
        rules,
        match_limits: Vec::new(),
        unknown_sheets: Vec::new(),
    });
    expand(&source, BTreeMap::new()).expect("expansion")
}

pub(super) fn length_parts(value: &sm::StyleValue) -> (f64, sm::LengthUnit) {
    let sm::StyleValue::Length { value, unit } = value else {
        panic!("expected length: {value:?}")
    };
    (*value, *unit)
}

pub(super) fn expand_inline_style_object(properties: serde_json::Value) -> sm::Element {
    let mut inline_element = element("root@0", "div", vec![]);
    inline_element["props"] = json!({
        "style":{"kind":"object","properties":properties}
    });
    let inline_source = model(vec![component("root", inline_element, vec![])]);
    let inline_expanded = expand(&inline_source, BTreeMap::new()).expect("expansion");
    let sm::Node::Element(root) = &root_component(&inline_expanded.model).root else {
        panic!("inline root must be an element")
    };
    root.clone()
}
