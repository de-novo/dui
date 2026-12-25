use super::{Page, PageReferences};
use serde_json::{Value, json};

fn el(id: &str, tag: &str, props: Value, children: Vec<Value>) -> Value {
    let props = props
        .as_object()
        .into_iter()
        .flatten()
        .map(|(name, value)| (name.clone(), json!({"kind":"literal","value":value})))
        .collect::<serde_json::Map<_, _>>();
    json!({"kind":"element","id":id,"tag":tag,"props":props,"style":[],"children":children})
}

fn svg(id: &str, children: Vec<Value>) -> Value {
    el(
        id,
        "svg",
        json!({"width":16,"height":16,"viewBox":"0 0 16 16"}),
        children,
    )
}

/// `<symbol id="i">` with a red square, filled from a gradient of the drawing `paints`.
fn symbol(fill: &str) -> Value {
    let square = el(
        "square",
        "rect",
        json!({"width":16,"height":16,"fill":fill}),
        vec![],
    );
    el(
        "symbol",
        "symbol",
        json!({"id":"i","viewBox":"0 0 16 16"}),
        vec![square],
    )
}

fn icon(id: &str) -> Value {
    svg(id, vec![el("use", "use", json!({"href":"#i"}), vec![])])
}

fn page(children: Vec<Value>) -> Value {
    el("page", "div", json!({}), children)
}

/// The colour in the middle of the drawing `id` of `page`, and what the report says.
fn middle(page: &Value, id: &str) -> ([u8; 4], usize) {
    let node = page["children"]
        .as_array()
        .and_then(|children| children.iter().find(|child| child["id"] == id))
        .expect("drawing");
    let env = crate::RenderEnv {
        page_references: PageReferences::of(Some(page)),
        ..crate::RenderEnv::default()
    };
    let text = crate::serialized_inline_svg(node, None, &env).expect("serialize");
    let tree = usvg::Tree::from_str(&text, &crate::svg_options(&text)).expect("parse");
    let mut pixels = resvg::tiny_skia::Pixmap::new(16, 16).expect("pixmap");
    let still = resvg::tiny_skia::Transform::identity();
    resvg::render(&tree, still, &mut pixels.as_mut());
    let mut report = crate::RenderReport::default();
    super::report(page, &mut report);
    let pixel = pixels.pixel(8, 8).expect("pixel");
    (
        [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()],
        report.unrenderable.len(),
    )
}

const RED: [u8; 4] = [255, 0, 0, 255];
const CLEAR: [u8; 4] = [0; 4];

#[test]
fn a_symbol_is_drawn_wherever_the_page_uses_it() {
    let page = page(vec![
        icon("before"),
        svg(
            "sprite",
            vec![
                symbol("#ff0000"),
                el("use", "use", json!({"href":"#i"}), vec![]),
            ],
        ),
        icon("after"),
    ]);
    for id in ["before", "sprite", "after"] {
        assert_eq!(middle(&page, id), (RED, 0), "{id}");
    }
}

#[test]
fn a_symbol_brings_the_gradient_of_a_third_drawing() {
    let stop = |offset: u32| {
        el(
            &format!("stop{offset}"),
            "stop",
            json!({"offset":offset,"stop-color":"#ff0000"}),
            vec![],
        )
    };
    let gradient = el(
        "gradient",
        "linearGradient",
        json!({"id":"red"}),
        vec![stop(0), stop(1)],
    );
    let page = |hidden: bool| {
        let mut paints = svg("paints", vec![gradient.clone()]);
        if hidden {
            paints["style"] =
                json!([{"property":"display","value":{"kind":"keyword","value":"none"}}]);
        }
        page(vec![
            paints,
            svg("sprite", vec![symbol("url(#red)")]),
            icon("icon"),
        ])
    };
    assert_eq!(middle(&page(false), "icon"), (RED, 0));
    // Chrome finds no gradient in a drawing that is not displayed.
    assert_eq!(middle(&page(true), "icon"), (CLEAR, 0));
}

#[test]
fn an_element_that_is_no_drawing_is_reported() {
    let page = page(vec![
        el("block", "div", json!({"id":"i"}), vec![]),
        icon("icon"),
    ]);
    assert_eq!(middle(&page, "icon"), (CLEAR, 1));
}

#[test]
fn a_symbol_takes_the_color_of_the_place_that_uses_it() {
    // An executed page writes the color of the definition's place on every element there.
    let ink = |property: &str, color: &str, provenance: Value| {
        json!({"property":property,"value":{"kind":"color","value":color},"provenance":provenance,
               "from":{"syntax":"stylesheet","text":property}})
    };
    let blue =
        |node: &mut Value| node["style"] = json!([ink("color", "#0000ff", json!("inherited"))]);
    let sprite = |paint: Value| {
        let mut symbol = symbol("currentColor");
        blue(&mut symbol);
        blue(&mut symbol["children"][0]);
        let style = symbol["children"][0]["style"].as_array_mut();
        style.expect("style").push(paint);
        let mut sprite = svg(
            "sprite",
            vec![symbol, el("use", "use", json!({"href":"#i"}), vec![])],
        );
        sprite["style"] = json!([ink("color", "#0000ff", Value::Null)]);
        sprite
    };
    let page = |paint: Value| {
        let mut icon = icon("icon");
        icon["style"] = json!([ink("color", "#ff0000", Value::Null)]);
        page(vec![sprite(paint), icon])
    };
    let recorded = json!(dui_core::source_model::StyleDeclarationProvenance::CurrentColor);
    let own = page(ink("fillPaint", "#0000ff", recorded));
    assert_eq!(middle(&own, "icon"), (RED, 0));
    assert_eq!(middle(&own, "sprite"), ([0, 0, 255, 255], 0));
    // A paint that the symbol declares stays.
    let fixed = page(ink("fillPaint", "#0000ff", Value::Null));
    assert_eq!(middle(&fixed, "icon"), ([0, 0, 255, 255], 0));
}

#[test]
fn many_references_out_of_a_drawing_are_one_reason() {
    let uses = ["a", "b"].map(|id| {
        let target = json!({"href": format!("#{id}")});
        el(id, "use", target, vec![])
    });
    let targets = ["a", "b"].map(|id| el(id, "div", json!({"id": id}), vec![]));
    let mut children = vec![svg("logo", uses.to_vec())];
    children.extend(targets);
    let mut report = crate::RenderReport::default();
    super::report(&page(children), &mut report);
    let reasons: Vec<_> = report
        .unrenderable
        .iter()
        .map(|issue| &issue.reason)
        .collect();
    assert_eq!(reasons.len(), 2);
    assert_eq!(reasons[0], reasons[1]);
}

#[test]
fn a_page_is_searched_for_ids_only_when_a_drawing_names_one() {
    let square = el("square", "rect", json!({"fill":"red"}), vec![]);
    let plain = page(vec![svg("a", vec![square])]);
    let found = Page::of(&plain);
    assert!(found.used_elsewhere(0).copies.is_empty());
    assert!(found.first.get().is_none());
    let naming = page(vec![icon("a"), svg("b", vec![symbol("red")])]);
    let found = Page::of(&naming);
    assert_eq!(found.used_elsewhere(0).copies.len(), 1);
    assert!(found.first.get().is_some());
}
