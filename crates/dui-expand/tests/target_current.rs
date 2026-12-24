//! `:target-current` against Chrome 161 at rest (nothing scrolled).
//!
//! Each link takes `width: 10px` from `a` and `width: 42px` from `a:target-current`, so the
//! expanded width shows whether the pseudo-class matched (42), did not (10), or stayed unknown.

use dui_core::source_model as sm;
use dui_expand::{ExpandOptions, InputValues, MediaEnvironment, Viewport, expand_model};
use serde_json::{Value, json};

fn location() -> Value {
    json!({"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1})
}

fn props(pairs: &[(&str, &str)]) -> Value {
    // A literal class list closes the class evidence, as built markup gives it.
    let mut props = serde_json::Map::new();
    props.insert("className".into(), json!({"kind":"literal","value":""}));
    for (name, value) in pairs {
        props.insert((*name).into(), json!({"kind":"literal","value":value}));
    }
    Value::Object(props)
}

fn node(id: &str, tag: &str, pairs: &[(&str, &str)], children: Vec<Value>) -> Value {
    let style = if tag == "a" {
        vec![json!({
            "property":"width",
            "value":{"kind":"unresolved","text":"width:test","reason":"Cannot prove the winning built CSS cascade"},
            "cascade":{"candidateSetId":"c000001","cssProperty":"width","proof":"definition-local-incomplete"},
            "from":{"syntax":"stylesheet","text":"width:test","location":location()},
        })]
    } else {
        vec![]
    };
    json!({
        "kind":"element","id":id,"tag":tag,"props":props(pairs),
        "style":style,"children":children,"location":location(),
    })
}

fn link(id: &str, href: &str) -> Value {
    node(id, "a", &[("href", href)], vec![])
}

fn group(id: &str, children: Vec<Value>) -> Value {
    node(id, "div", &[("className", "g")], children)
}

fn target(id: &str) -> Value {
    node(&format!("{id}@0"), "div", &[("id", id)], vec![])
}

fn rule(
    id: &str,
    ast: Value,
    specificity: [u32; 3],
    order: u32,
    property: &str,
    value: Value,
) -> Value {
    json!({
        "id":id,"selector":"test","selectorAst":ast,"specificity":specificity,
        "sourceOrder":order,"important":false,
        "declarations":[{"cssProperty":property,"important":false,
            "longhands":[{"cssProperty":property,"value":value}],
            "from":{"syntax":"stylesheet","text":format!("{property}:x"),"location":location()}}],
    })
}

fn px(value: f64) -> Value {
    json!({"kind":"length","value":value,"unit":"px"})
}

fn expand(children: Vec<Value>, group_value: Value) -> sm::SourceModel {
    let rules = vec![
        rule(
            "r1",
            json!({"compounds":[{"tag":"a"}]}),
            [0, 0, 1],
            1,
            "width",
            px(10.0),
        ),
        rule(
            "r2",
            json!({"compounds":[{"tag":"a","pseudoClasses":[{"name":"target-current"}]}]}),
            [0, 1, 1],
            2,
            "width",
            px(42.0),
        ),
        rule(
            "r3",
            json!({"compounds":[{"classes":["g"]}]}),
            [0, 1, 0],
            3,
            "scroll-target-group",
            group_value,
        ),
    ];
    let root = node("root@0", "section", &[], children);
    let source: sm::SourceModel = serde_json::from_value(json!({
        "schemaVersion":1,"extractor":{"name":"test","version":"0"},
        "files":[{"path":"src/test.tsx","language":"typescript","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}],
        "components":[
            {"id":"root","name":"root","location":location(),"root":root},
            {"id":"document","name":"document","location":location(),"root":document()},
        ],
        "builtCssCascade":{"version":1,"layers":[],"rules":rules,"keyframes":[],
            "candidateSets":[{"id":"c000001","ruleIds":["r1","r2","r3"]}],"matchLimits":[]},
    }))
    .expect("test model");
    expand_model(
        &source,
        &ExpandOptions {
            component: "root".into(),
            values: InputValues::default(),
            viewport: Some(Viewport {
                width: 800.0,
                height: Some(844.0),
                initial_font_size: 16.0,
                color_scheme: None,
                media: MediaEnvironment::default(),
            }),
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("expansion")
    .model
}

/// A known document, so `html` and `body` carry no unknown class.
fn document() -> Value {
    let mut body = node("body@0", "body", &[], vec![]);
    body["location"] = json!({"file":"src/test.tsx","line":3,"column":1,"start":20,"end":30});
    let mut html = node("html@0", "html", &[], vec![body]);
    html["location"] = json!({"file":"src/test.tsx","line":2,"column":1,"start":10,"end":40});
    html
}

fn auto() -> Value {
    json!({"kind":"keyword","value":"auto"})
}

/// The width of each link, by `href`: `Some(42)` matched, `Some(10)` did not, `None` unknown.
fn widths(model: &sm::SourceModel) -> Vec<(String, Option<f64>)> {
    fn visit(node: &sm::Node, out: &mut Vec<(String, Option<f64>)>) {
        let sm::Node::Element(element) = node else {
            return;
        };
        if element.tag == "a" {
            let width = element
                .style
                .iter()
                .find(|declaration| declaration.property == sm::StyleProperty::Width)
                .and_then(|declaration| match &declaration.value {
                    sm::StyleValue::Length { value, .. } => Some(*value),
                    _ => None,
                });
            let href = match element.props.get("href") {
                Some(sm::Expr::Literal { value }) => value.as_str().unwrap_or("").to_owned(),
                _ => String::new(),
            };
            out.push((href, width));
        }
        for child in &element.children {
            visit(child, out);
        }
    }
    let mut out = Vec::new();
    visit(&model.components[0].root, &mut out);
    out
}

fn assert_widths(model: &sm::SourceModel, expected: &[(&str, Option<f64>)]) {
    let actual = widths(model);
    let expected: Vec<(String, Option<f64>)> = expected
        .iter()
        .map(|(id, width)| ((*id).to_owned(), *width))
        .collect();
    assert_eq!(actual, expected);
}

#[test]
fn the_only_marker_with_a_target_is_current() {
    // Chrome 161: `c1:Y c2:n` for links to an element and to a missing id.
    let model = expand(
        vec![
            group("g@0", vec![link("c1", "#one"), link("c2", "#nope")]),
            target("one"),
        ],
        auto(),
    );
    assert_widths(&model, &[("#one", Some(42.0)), ("#nope", Some(10.0))]);
}

#[test]
fn a_target_that_appears_in_the_next_expansion_is_noticed() {
    // The two trees differ only in an `id`, which no selector reads.
    let with_target = |id: &str| {
        expand(
            vec![
                group("g@0", vec![link("c1", "#one")]),
                node("t@0", "div", &[("id", id)], vec![]),
            ],
            auto(),
        )
    };
    assert_widths(&with_target("other"), &[("#one", Some(10.0))]);
    assert_widths(&with_target("one"), &[("#one", Some(42.0))]);
    assert_widths(&with_target("other"), &[("#one", Some(10.0))]);
}

#[test]
fn a_link_outside_any_group_never_matches() {
    let model = expand(
        vec![
            node("plain@0", "div", &[], vec![link("c1", "#five")]),
            target("five"),
        ],
        auto(),
    );
    assert_widths(&model, &[("#five", Some(10.0))]);
    let none = expand(
        vec![group("g@0", vec![link("c1", "#five")]), target("five")],
        json!({"kind":"keyword","value":"none"}),
    );
    assert_widths(&none, &[("#five", Some(10.0))]);
}

#[test]
fn several_markers_with_targets_wait_for_layout() {
    // Chrome 161 picks among them by target position and scroll range.
    let model = expand(
        vec![
            group("g@0", vec![link("a1", "#one"), link("a2", "#two")]),
            target("one"),
            target("two"),
        ],
        auto(),
    );
    assert_widths(&model, &[("#one", None), ("#two", None)]);
}

#[test]
fn a_nested_group_keeps_its_own_markers() {
    // Chrome 161: `d1:Y d2:Y` for one link in an inner group and one in the outer group.
    let model = expand(
        vec![
            group(
                "outer@0",
                vec![group("inner@0", vec![link("d1", "#n1")]), link("d2", "#n0")],
            ),
            target("n0"),
            target("n1"),
        ],
        auto(),
    );
    assert_widths(&model, &[("#n1", Some(42.0)), ("#n0", Some(42.0))]);
}

#[test]
fn an_unknown_group_value_keeps_the_match_unknown() {
    let model = expand(
        vec![group("g@0", vec![link("c1", "#one")]), target("one")],
        json!({"kind":"unresolved","text":"var(--group)","reason":"test"}),
    );
    assert_widths(&model, &[("#one", None)]);
}

#[test]
fn a_hidden_marker_is_neither_current_nor_a_rival() {
    // Chrome 161: `h1:Y h2:n` when the second link is not rendered.
    let hidden = node("h2", "a", &[("href", "#t8x"), ("hidden", "")], vec![]);
    let model = expand(
        vec![
            group("g@0", vec![link("h1", "#t8"), hidden]),
            target("t8x"),
            target("t8"),
        ],
        auto(),
    );
    assert_widths(&model, &[("#t8", Some(42.0)), ("#t8x", Some(10.0))]);
}
