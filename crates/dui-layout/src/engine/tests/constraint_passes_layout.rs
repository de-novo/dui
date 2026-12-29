//! What `edgeConstraint` boxes need once rules decide their widths, and parents that are as
//! long as their constrained children. The pictures of UIKit in
//! `rules/controls/measured/uikit-values.v1.json` (`constraint-…`) show the same layouts.
use super::*;
use sm::StyleProperty as P;

fn quoted(text: &str) -> sm::StyleValue {
    keyword(&format!("\"{text}\""))
}

fn ruled(id: &str, rules: &str, more: Vec<sm::StyleDeclaration>, inner: Vec<sm::Node>) -> sm::Node {
    let mut node = element(id, "div", inner);
    node.style = more;
    node.style
        .push(declaration(P::EdgeConstraint, quoted(rules)));
    sm::Node::Element(node)
}

fn tree(width: f64, height: Option<f64>, children: Vec<sm::Node>) -> BoxTree {
    let mut parent = element("p", "div", children);
    parent.style = vec![declaration(P::Width, px(width))];
    if let Some(height) = height {
        parent.style.push(declaration(P::Height, px(height)));
    }
    let after = element("after", "div", Vec::new());
    layout_test_tree(element(
        "root",
        "div",
        vec![sm::Node::Element(parent), sm::Node::Element(after)],
    ))
}

fn frame(tree: &BoxTree, id: &str) -> (f64, f64, f64, f64) {
    let node = box_by_id(tree, id);
    let round = |value: f64| (value * 100.0).round() / 100.0;
    (
        round(node.x),
        round(node.y),
        round(node.width),
        round(node.height),
    )
}

fn words(id: &str) -> Vec<sm::Node> {
    vec![text(id, "The harbour lights go out one after another")]
}

#[test]
fn a_text_that_rules_make_narrower_is_as_tall_as_its_lines() {
    let layout = |width: f64| {
        let children = vec![
            ruled(
                "name",
                &format!("left = 10, top = 5, width = {width}"),
                Vec::new(),
                words("name-text"),
            ),
            ruled(
                "rule",
                "left = 0, width = 20, top = #name.bottom + 6, bottom = parent.bottom",
                Vec::new(),
                Vec::new(),
            ),
        ];
        tree(600.0, Some(400.0), children)
    };
    let (wide, narrow) = (layout(500.0), layout(120.0));
    let lines = box_by_id(&narrow, "name").text_lines.len();
    assert_eq!(box_by_id(&wide, "name").text_lines.len(), 1);
    assert!(lines > 1);
    let one = frame(&wide, "name").3;
    assert_eq!(frame(&narrow, "name").3, one * lines as f64);
    let below = frame(&narrow, "rule");
    assert_eq!(below.1, 5.0 + one * lines as f64 + 6.0);
    assert_eq!(below.1 + below.3, 400.0);
}

#[test]
fn a_parent_without_a_height_is_as_tall_as_its_rules_ask() {
    let tree = tree(
        200.0,
        None,
        vec![ruled(
            "a",
            "left = 8, right = parent.right - 8, top = 8, bottom = parent.bottom - 12, height = 30",
            Vec::new(),
            Vec::new(),
        )],
    );
    assert_eq!(frame(&tree, "p"), (0.0, 0.0, 200.0, 50.0));
    assert_eq!(frame(&tree, "a"), (8.0, 8.0, 184.0, 30.0));
    assert_eq!(frame(&tree, "after").1, 50.0);
}

#[test]
fn a_card_grows_with_the_text_inside_it() {
    let edges = "left = parent.left + 10, right = parent.right - 10, top = parent.top + 10, bottom = parent.bottom - 10";
    let label = ruled("label", edges, Vec::new(), words("label-text"));
    let card = ruled(
        "card",
        "left = parent.left + 20, right = parent.right - 20, top = parent.top + 20",
        Vec::new(),
        vec![label],
    );
    let next = ruled(
        "next",
        "left = 0, top = #card.bottom, width = 10, height = 10",
        Vec::new(),
        Vec::new(),
    );
    let tree = tree(200.0, Some(300.0), vec![card, next]);
    let label = frame(&tree, "label");
    assert!(box_by_id(&tree, "label").text_lines.len() > 1);
    assert_eq!((label.0, label.1, label.2), (30.0, 30.0, 140.0));
    assert_eq!(frame(&tree, "card"), (20.0, 20.0, 160.0, label.3 + 20.0));
    assert_eq!(frame(&tree, "next").1, 40.0 + label.3);
}

#[test]
fn limits_of_the_style_hold_against_edges() {
    let tree = tree(
        200.0,
        Some(100.0),
        vec![ruled(
            "a",
            "left = 0, right = parent.right @750, top = 0, height = 10",
            vec![declaration(P::MaxWidth, px(120.0))],
            Vec::new(),
        )],
    );
    assert_eq!(frame(&tree, "a").2, 120.0);
}

#[test]
fn the_last_baseline_is_the_one_of_the_last_line() {
    let children = vec![
        ruled(
            "name",
            "left = 0, top = 0, width = 120",
            Vec::new(),
            words("name-text"),
        ),
        ruled(
            "note",
            "left = #name.right, last-baseline = #name.last-baseline",
            Vec::new(),
            vec![text("note-text", "Lantern")],
        ),
    ];
    let tree = tree(400.0, Some(200.0), children);
    let last = |id: &str| {
        let node = box_by_id(&tree, id);
        let line = node.text_lines.last().expect("a line of text");
        ((node.y + line.baseline) * 100.0).round()
    };
    assert!(box_by_id(&tree, "name").text_lines.len() > 1);
    assert_eq!(last("name"), last("note"));
}

#[test]
fn rules_place_the_alignment_rectangle_of_a_box() {
    let insets = vec![
        declaration(P::Width, px(40.0)),
        declaration(P::Height, px(40.0)),
        declaration(P::OpticalInsetTop, px(4.0)),
        declaration(P::OpticalInsetStart, px(6.0)),
        declaration(P::OpticalInsetBottom, px(2.0)),
        declaration(P::OpticalInsetEnd, px(8.0)),
    ];
    let small = |id: &str, rules: &str| {
        let size = vec![
            declaration(P::Width, px(30.0)),
            declaration(P::Height, px(30.0)),
        ];
        ruled(id, rules, size, Vec::new())
    };
    let children = vec![
        ruled("outer", "left = 16, top = 16", insets, Vec::new()),
        small("beside", "left = #outer.right, top = #outer.top"),
        small("below", "left = #outer.left, top = #outer.bottom"),
    ];
    let tree = tree(100.0, Some(100.0), children);
    assert_eq!(frame(&tree, "outer"), (10.0, 12.0, 40.0, 40.0));
    assert_eq!(frame(&tree, "beside"), (42.0, 16.0, 30.0, 30.0));
    assert_eq!(frame(&tree, "below"), (16.0, 50.0, 30.0, 30.0));
}

/// The same file is checked against the reader of iOS trees in
/// `examples/platforms/auto_layout_tree.rs` of dui-native-map, so this goes from the constraints
/// that a source writes, and sets later, to the frames.
#[test]
fn constraints_of_a_source_tree_place_its_views() {
    #[derive(serde::Deserialize)]
    struct Recorded {
        model: sm::Node,
    }
    let recorded = include_str!("../../../../../fixtures/native-constraints/tree.json");
    let recorded: Recorded = serde_json::from_str(recorded).expect("recorded tree");
    let sm::Node::Element(page) = recorded.model else {
        panic!("the model of a tree is an element")
    };
    let tree = layout_test_tree(page);
    assert_eq!(frame(&tree, "page"), (0.0, 0.0, 320.0, 200.0));
    assert_eq!(frame(&tree, "page.0"), (16.0, 12.0, 288.0, 20.0));
    assert_eq!(frame(&tree, "page.1"), (16.0, 46.0, 40.0, 24.0));
}
