//! Chromium baseline: a select with native appearance computes `line-height: normal`.

use dui_core::source_model as sm;
use dui_expand::{ExpandOptions, InputValues, MediaEnvironment, Viewport, expand_model};
use serde_json::{Value, json};

fn location() -> Value {
    json!({"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1})
}

fn declaration(property: &str, value: Value, text: &str) -> Value {
    json!({"property":property,"value":value,"from":{"syntax":"stylesheet","text":text,"location":location()}})
}

fn select(id: &str, style: Vec<Value>) -> Value {
    json!({"kind":"element","id":id,"tag":"select","props":{},"style":style,"children":[],"location":location()})
}

fn expand_selects(children: Vec<Value>) -> Vec<sm::Element> {
    let source: sm::SourceModel = serde_json::from_value(json!({
        "schemaVersion":1,"extractor":{"name":"dui-lang-typescript","version":"0"},
        "files":[{"path":"src/test.tsx","language":"typescript","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}],
        "components":[{"id":"root","name":"root","location":location(),
            "root":{"kind":"element","id":"root@0","tag":"div","props":{},"style":[],"children":children,"location":location()}}],
    }))
    .expect("test model");
    let expanded = expand_model(
        &source,
        &ExpandOptions {
            component: "root".into(),
            values: InputValues::default(),
            viewport: Some(Viewport {
                width: 800.0,
                height: Some(600.0),
                initial_font_size: 16.0,
                color_scheme: None,
                media: MediaEnvironment::default(),
            }),
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("expansion");
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("root")
    };
    root.children
        .iter()
        .filter_map(|child| match child {
            sm::Node::Element(element) => Some(element.clone()),
            _ => None,
        })
        .collect()
}

fn line_heights(element: &sm::Element) -> Vec<&sm::StyleValue> {
    element
        .style
        .iter()
        .filter(|declaration| declaration.property == sm::StyleProperty::LineHeight)
        .map(|declaration| &declaration.value)
        .collect()
}

#[test]
fn native_select_ignores_author_line_height_and_appearance_none_keeps_it() {
    let author_line_height = || {
        declaration(
            "lineHeight",
            json!({"kind":"number","value":1.45}),
            "line-height:1.45",
        )
    };
    let selects = expand_selects(vec![
        select("native", vec![author_line_height()]),
        select(
            "flat",
            vec![
                declaration(
                    "appearance",
                    json!({"kind":"keyword","value":"none"}),
                    "appearance:none",
                ),
                author_line_height(),
            ],
        ),
        select(
            "unknown",
            vec![
                declaration(
                    "appearance",
                    json!({"kind":"unresolved","text":"appearance:var(--a)","reason":"test"}),
                    "appearance:var(--a)",
                ),
                author_line_height(),
            ],
        ),
    ]);
    assert_eq!(selects.len(), 3, "{selects:#?}");

    let native = line_heights(&selects[0]);
    assert!(
        matches!(native.as_slice(), [sm::StyleValue::Keyword { value }] if value == "normal"),
        "native select: {native:?}"
    );
    let native_from = selects[0]
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::LineHeight)
        .map(|declaration| declaration.from.syntax);
    assert_eq!(native_from, Some(sm::StyleSyntax::UserAgent));

    let flat = line_heights(&selects[1]);
    assert!(
        matches!(flat.as_slice(), [sm::StyleValue::Number { value }] if (*value - 1.45).abs() < 1e-9),
        "appearance:none select keeps the author value: {flat:?}"
    );

    let unknown = line_heights(&selects[2]);
    assert!(
        !unknown.is_empty()
            && unknown
                .iter()
                .all(|value| matches!(value, sm::StyleValue::Unresolved { .. })),
        "unproven appearance leaves line-height unresolved: {unknown:?}"
    );
}

#[test]
fn native_overflow_drops_inline_priority_while_a_list_box_keeps_it() {
    let mut overflow = declaration(
        "overflowX",
        json!({"kind":"keyword","value":"hidden"}),
        "overflow-x:hidden !important",
    );
    overflow["from"]["syntax"] = json!("inline");
    overflow["important"] = json!(true);
    let control = |id: &str, multiple: Value| {
        let mut node = select(id, vec![overflow.clone()]);
        node["props"]["multiple"] = json!({"kind":"literal", "value":multiple});
        node
    };
    let controls = expand_selects(vec![
        control("native", json!(false)),
        control("multiple", json!(true)),
    ]);
    assert_eq!(controls.len(), 2);
    for (index, node) in controls.iter().enumerate() {
        let x = node
            .style
            .iter()
            .find(|d| d.property == sm::StyleProperty::OverflowX)
            .expect("overflow");
        if index == 0 {
            assert_eq!(x.from.syntax, sm::StyleSyntax::UserAgent);
            assert_eq!(x.important, None);
            assert!(matches!(&x.value,sm::StyleValue::Keyword{value} if value=="clip"));
        } else {
            assert_eq!(x.from.syntax, sm::StyleSyntax::Inline);
            assert_eq!(x.important, Some(true));
            assert!(matches!(&x.value,sm::StyleValue::Keyword{value} if value=="hidden"));
        }
    }
}
