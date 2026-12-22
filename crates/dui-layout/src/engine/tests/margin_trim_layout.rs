//! `marginTrim` measured in Chrome 159: `.c { width: 120px; border: 2px solid;
//! margin-bottom: 30px }` containers holding `.k { height: 20px }` blocks.
use super::*;
use sm::StyleProperty as P;

fn styled(mut element: sm::Element, style: Vec<(P, sm::StyleValue)>) -> sm::Element {
    element.style.extend(
        style
            .into_iter()
            .map(|(property, value)| declaration(property, value)),
    );
    element
}

fn block(id: &str, height: Option<f64>, margins: (f64, f64)) -> sm::Node {
    let mut style = vec![
        (P::MarginTop, px(margins.0)),
        (P::MarginBottom, px(margins.1)),
    ];
    if let Some(height) = height {
        style.push((P::Height, px(height)));
    }
    sm::Node::Element(styled(element(id, "div", Vec::new()), style))
}

/// A trimming container `c` with `children` and more declarations, laid out on its own.
fn container(trim: &str, extra: Vec<(P, sm::StyleValue)>, children: Vec<sm::Node>) -> BoxTree {
    let mut style = vec![
        (P::Width, px(120.0)),
        (P::BorderTopWidth, px(2.0)),
        (P::BorderBottomWidth, px(2.0)),
        (P::BorderTopStyle, keyword("solid")),
        (P::BorderBottomStyle, keyword("solid")),
        (P::MarginTrim, keyword(trim)),
    ];
    style.extend(extra);
    let c = styled(element("c", "div", children), style);
    layout_test_tree(element("root", "div", vec![sm::Node::Element(c)]))
}

fn top_and_height(tree: &BoxTree, id: &str) -> (f64, f64) {
    let node = box_by_id(tree, id);
    (node.y, node.height)
}

#[test]
fn the_margins_at_a_trimmed_edge_are_dropped() {
    let two = || {
        vec![
            block("a", Some(20.0), (14.0, 14.0)),
            block("b", Some(20.0), (10.0, 18.0)),
        ]
    };
    // block-start: `a` at the border, `b` after the collapsed 14px; the box is 76 tall.
    let tree = container("block-start", Vec::new(), two());
    assert_eq!(top_and_height(&tree, "a").0, 2.0);
    assert_eq!(top_and_height(&tree, "b").0, 36.0);
    assert_eq!(top_and_height(&tree, "c").1, 76.0);
    // block-end: `b` keeps its top, the box ends at its border box; 72 tall.
    let tree = container("block-end", Vec::new(), two());
    assert_eq!(top_and_height(&tree, "a").0, 16.0);
    assert_eq!(top_and_height(&tree, "b").0, 50.0);
    assert_eq!(top_and_height(&tree, "c").1, 72.0);
}

#[test]
fn margins_that_collapse_into_the_edge_are_dropped_too() {
    // Chrome 159: a nested first child (`margin-top: 8px` then 14px) and an empty first child
    // (`margin: 9px 0`) both leave the 20px block at the border; the box is 24 tall.
    let inner = styled(
        element("p", "div", vec![block("k", Some(20.0), (14.0, 0.0))]),
        vec![(P::MarginTop, px(8.0))],
    );
    let tree = container("block-start", Vec::new(), vec![sm::Node::Element(inner)]);
    assert_eq!(top_and_height(&tree, "p").0, 2.0);
    assert_eq!(top_and_height(&tree, "k").0, 2.0);
    assert_eq!(top_and_height(&tree, "c").1, 24.0);
    let tree = container(
        "block-start",
        Vec::new(),
        vec![
            block("e", None, (9.0, 9.0)),
            block("k", Some(20.0), (14.0, 0.0)),
        ],
    );
    assert_eq!(top_and_height(&tree, "k").0, 2.0);
    assert_eq!(top_and_height(&tree, "c").1, 24.0);
}

#[test]
fn padding_does_not_stop_trimming_and_out_of_flow_boxes_keep_their_margins() {
    // Chrome 159: with `padding-top: 5px` the block is at 7; a float with `margin-top: 12px`
    // keeps it (at 14) while the first in-flow block is trimmed (at 2).
    let tree = container(
        "block-start",
        vec![(P::PaddingTop, px(5.0))],
        vec![block("k", Some(20.0), (14.0, 0.0))],
    );
    assert_eq!(top_and_height(&tree, "k").0, 7.0);
    let float = styled(
        element("f", "div", Vec::new()),
        vec![
            (P::Float, keyword("left")),
            (P::Width, px(10.0)),
            (P::Height, px(10.0)),
            (P::MarginTop, px(12.0)),
        ],
    );
    let tree = container(
        "block-start",
        Vec::new(),
        vec![
            sm::Node::Element(float),
            block("k", Some(20.0), (14.0, 0.0)),
        ],
    );
    assert_eq!(top_and_height(&tree, "f").0, 14.0);
    assert_eq!(top_and_height(&tree, "k").0, 2.0);
}

#[test]
fn flex_containers_keep_their_items_margins() {
    // Chrome 159 trims nothing in a flex container: the item stays at 2 + 14.
    let tree = container(
        "block-start",
        vec![(P::Display, keyword("flex"))],
        vec![block("k", Some(20.0), (14.0, 0.0))],
    );
    assert_eq!(top_and_height(&tree, "k").0, 16.0);
}
