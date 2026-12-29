//! Trees, tables and lookups shared by the cascade tests.

use crate::cascade::element_tree::{ElementRecord, ElementTree};
use crate::cascade::evidence::{ClassEvidence, Tri};
use crate::cascade::identity::next_evaluation_scope;
use crate::cascade::inline_evidence::literal;
use crate::options::Viewport;
use dui_core::source_model as sm;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn location() -> serde_json::Value {
    json!({"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1})
}

pub(super) fn animation_table() -> sm::BuiltCssCascade {
    serde_json::from_value(json!({
        "version": 1,
        "rules": [{
            "id": "rule-animation",
            "selector": "[data-open]",
            "selectorAst": {
                "compounds": [{"attributes": [{"name": "data-open"}]}]
            },
            "specificity": [0, 1, 0],
            "sourceOrder": 1,
            "important": false,
            "declarations": [{
                "cssProperty": "animation-name",
                "important": false,
                "longhands": [{
                    "cssProperty": "animation-name",
                    "value": {"kind":"keyword","value":"spin"}
                }],
                "from": {"syntax":"stylesheet","text":"animation-name:spin","location":location()}
            }]
        }],
        "keyframes": [{
            "name": "spin",
            "sourceOrder": 1,
            "properties": ["opacity"],
            "location": location()
        }],
        "candidateSets": [],
        "matchLimits": []
    }))
    .expect("animation cascade table")
}

pub(super) fn measured_tree(table_identity: usize) -> ElementTree {
    let attrs = BTreeMap::from([
        ("data-dui-measurement".to_owned(), "unresolved".to_owned()),
        (
            "data-dui-measurement-reads".to_owned(),
            "IntersectionObserver".to_owned(),
        ),
    ]);
    ElementTree {
        subject_index: None,
        autofocus: Default::default(),
        environments: Default::default(),
        elements: vec![ElementRecord {
            tag: "div".into(),
            opaque_component: false,
            classes: ClassEvidence::Closed(BTreeSet::new()),
            attrs,
            unknown_attrs: BTreeSet::new(),
            attrs_open: false,
            dynamic_class: false,
            parent: None,
            children: Vec::new(),
            positional_unknown: false,
            children_unknown: false,
            rendered: Tri::Yes,
            inline_display: false,
            inline_possible: crate::cascade::inline_evidence::InlinePossible::all(true),
            inline_custom_properties: BTreeMap::new(),
            inline_transform: Default::default(),
            inline_font_size: None,
            inline_animation_declarations: Vec::new(),
            empty: Tri::Yes,
            strong_text: None,
            inline_direction: crate::cascade::directionality::InlineAxis::Absent,
            inline_writing_mode: crate::cascade::directionality::InlineAxis::Absent,
            namespace: Default::default(),
            location: None,
            presentation_rule: None,
        }],
        by_id: BTreeMap::from([("target".to_owned(), 0)]),
        table_identity,
        evaluation_scope: next_evaluation_scope(),
        container_inline_sizes: std::collections::BTreeMap::new(),
        font_minimums: None,
        root_font_size: None,
        scrollbar: None,
        viewport_gutter: crate::cascade::PageGutter::NONE,
        execution_quiet_ms: None,
        scroll_markers: Default::default(),
    }
}

pub(super) fn expansion_model(round: usize) -> sm::SourceModel {
    let rule_id = format!("rule-{round}");
    serde_json::from_value(json!({
        "schemaVersion":1,
        "extractor":{"name":"test","version":"0"},
        "files":[{"path":"src/test.tsx","language":"typescript","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}],
        "components":[{
            "id":"root","name":"root","location":location(),
            "root":{
                "kind":"element","id":"target@0","tag":"div",
                "props":{"className":{"kind":"literal","value":"card"}},
                "style":[{
                    "property":"width",
                    "value":{"kind":"unresolved","text":"width:test","reason":"Cannot prove the winning built CSS cascade"},
                    "cascade":{"candidateSetId":"candidates","cssProperty":"width","proof":"definition-local-incomplete"},
                    "from":{"syntax":"stylesheet","text":"width:test","location":location()}
                }],
                "children":[],
                "location":location()
            }
        }],
        "builtCssCascade":{
            "version":1,
            "rules":[{
                "id":rule_id,
                "selector":".card",
                "selectorAst":{"compounds":[{"classes":["card"]}]},
                "specificity":[0,1,0],
                "sourceOrder":round + 1,
                "important":false,
                "declarations":[{
                    "cssProperty":"width",
                    "important":false,
                    "longhands":[{"cssProperty":"width","value":{"kind":"length","value":round as u32 + 1,"unit":"px"}}],
                    "from":{"syntax":"stylesheet","text":"width:x","location":location()}
                }]
            }],
            "keyframes":[],
            "candidateSets":[{"id":"candidates","ruleIds":[format!("rule-{round}")]}],
            "matchLimits":[]
        }
    }))
    .expect("source model")
}

fn test_location() -> serde_json::Value {
    json!({"file":"src/test.html","line":1,"column":1,"start":0,"end":1})
}

pub(super) fn style_decl(
    property: &str,
    value: serde_json::Value,
    text: &str,
) -> serde_json::Value {
    json!({
        "property": property,
        "value": value,
        "from": {"syntax": "inline", "text": text, "location": test_location()}
    })
}

pub(super) fn elem(
    id: &str,
    tag: &str,
    style: Vec<serde_json::Value>,
    children: Vec<serde_json::Value>,
) -> serde_json::Value {
    json!({
        "kind": "element",
        "id": id,
        "tag": tag,
        "props": {"id": {"kind": "literal", "value": id}},
        "style": style,
        "children": children,
        "location": test_location()
    })
}

pub(super) fn expand_tree(root: serde_json::Value) -> sm::Node {
    expand_tree_with_minimums(root, None)
}

pub(super) fn expand_tree_with_minimums(
    root: serde_json::Value,
    font_minimums: Option<sm::FontSizeMinimums>,
) -> sm::Node {
    let source: sm::SourceModel = serde_json::from_value(json!({
        "schemaVersion": 1,
        "extractor": {"name": "dui-lang-html", "version": "0"},
        "files": [{"path": "src/test.html", "language": "html", "sha256": "0000000000000000000000000000000000000000000000000000000000000000"}],
        "components": [{
            "id": "root",
            "name": "root",
            "location": test_location(),
            "root": root
        }],
        "builtCssCascade": {
            "version": 1,
            "rules": [],
            "keyframes": [],
            "candidateSets": [],
            "matchLimits": []
        }
    }))
    .expect("source model");
    let mut values = crate::options::InputValues::default();
    values.environment.font_minimums = font_minimums;
    let expanded = crate::expand_model(
        &source,
        &crate::options::ExpandOptions {
            component: "root".into(),
            values,
            viewport: Some(Viewport {
                width: 1440.0,
                height: Some(900.0),
                initial_font_size: 16.0,
                color_scheme: None,
                media: crate::options::MediaEnvironment::default(),
            }),
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("expansion");
    expanded
        .model
        .components
        .into_iter()
        .find(|component| component.id == "root")
        .expect("root component")
        .root
}

/// Expansion renumbers node ids, so fixtures carry their name in a literal `id` prop.
fn has_fixture_id(element: &sm::Element, name: &str) -> bool {
    element
        .props
        .get("id")
        .and_then(literal)
        .is_some_and(|value| value.as_str() == Some(name))
}

pub(super) fn find_by_id<'a>(node: &'a sm::Node, suffix: &str) -> &'a sm::Element {
    if let sm::Node::Element(element) = node
        && has_fixture_id(element, suffix)
    {
        return element;
    }
    for child in node.children() {
        if let Some(found) = try_find_by_id(child, suffix) {
            return found;
        }
    }
    panic!("missing element {suffix}");
}

fn try_find_by_id<'a>(node: &'a sm::Node, suffix: &str) -> Option<&'a sm::Element> {
    if let sm::Node::Element(element) = node
        && has_fixture_id(element, suffix)
    {
        return Some(element);
    }
    for child in node.children() {
        if let Some(found) = try_find_by_id(child, suffix) {
            return Some(found);
        }
    }
    None
}

pub(super) fn effective_value(
    element: &sm::Element,
    property: sm::StyleProperty,
) -> &sm::StyleValue {
    element
        .style
        .iter()
        .rev()
        .find(|decl| decl.property == property)
        .map(|decl| &decl.value)
        .unwrap_or_else(|| panic!("missing {property:?} on {}", element.id))
}

fn font_evidence(element: &sm::Element) -> sm::FontSizeEvidence {
    element
        .style
        .iter()
        .rev()
        .find(|decl| decl.property == sm::StyleProperty::FontSize)
        .and_then(|decl| decl.font_size_evidence)
        .unwrap_or_else(|| panic!("missing fontSizeEvidence on {}", element.id))
}

pub(super) fn assert_font(
    element: &sm::Element,
    specified: f64,
    computed: f64,
    absolutely_sized: bool,
) {
    let evidence = font_evidence(element);
    assert!(
        (evidence.specified_px - specified).abs() < 1e-6,
        "specified font size: {evidence:?}"
    );
    assert!(
        (evidence.computed_px - computed).abs() < 1e-6,
        "computed font size: {evidence:?}"
    );
    assert_eq!(evidence.absolutely_sized, absolutely_sized);
}

pub(super) fn floor6() -> Option<sm::FontSizeMinimums> {
    Some(sm::FontSizeMinimums {
        hard_px: 0,
        logical_px: 6,
    })
}

pub(super) fn model_with_css(root: serde_json::Value, css: &str) -> sm::SourceModel {
    let file = dui_css::StylesheetFile::parse("test.css", css.to_owned()).expect("CSS");
    let table = dui_css::parse_file(&file).model;
    let mut source: sm::SourceModel = serde_json::from_value(json!({
        "schemaVersion": 1,
        "extractor": {"name": "dui-lang-html", "version": "0"},
        "files": [
            {"path": "src/test.html", "language": "html", "sha256": "0000000000000000000000000000000000000000000000000000000000000000"},
            {"path": "test.css", "language": "css", "sha256": "0000000000000000000000000000000000000000000000000000000000000000"}
        ],
        "components": [{
            "id": "root",
            "name": "root",
            "location": test_location(),
            "root": root
        }]
    }))
    .expect("source model");
    source.built_css_cascade = Some(table);
    source
}

pub(super) fn expand_tree_with_css(root: serde_json::Value, css: &str) -> sm::Node {
    let source = model_with_css(root, css);
    let expanded = crate::expand_model(
        &source,
        &crate::options::ExpandOptions {
            component: "root".into(),
            values: crate::options::InputValues::default(),
            viewport: Some(Viewport {
                width: 1440.0,
                height: Some(900.0),
                initial_font_size: 16.0,
                color_scheme: None,
                media: crate::options::MediaEnvironment::default(),
            }),
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("expansion");
    expanded
        .model
        .components
        .into_iter()
        .find(|component| component.id == "root")
        .expect("root component")
        .root
}

pub(super) fn class_elem(id: &str, class_name: &str) -> serde_json::Value {
    let mut value = elem(id, "div", vec![], vec![]);
    value["props"]["className"] = json!({"kind": "literal", "value": class_name});
    value
}
