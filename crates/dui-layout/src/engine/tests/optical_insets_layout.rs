//! `opticalInset*`: layout aligns a box's alignment rectangle, its frame less the insets, and
//! the frame reaches past it (UIKit `alignmentRectInsets`: "the frame of the view minus the
//! alignment rect insets"; Android optical bounds).
use super::*;
use crate::engine::optical_insets::UNAPPLIED;
use sm::StyleProperty as P;

fn row(align: &str, first: Vec<(P, sm::StyleValue)>) -> BoxTree {
    let mut a = element("a", "div", Vec::new());
    a.style = vec![
        declaration(P::Width, px(60.0)),
        declaration(P::Height, px(40.0)),
    ];
    a.style.extend(
        first
            .into_iter()
            .map(|(property, value)| declaration(property, value)),
    );
    let mut b = element("b", "div", Vec::new());
    b.style = vec![
        declaration(P::Width, px(20.0)),
        declaration(P::Height, px(20.0)),
    ];
    let mut row = element(
        "row",
        "div",
        vec![sm::Node::Element(a), sm::Node::Element(b)],
    );
    row.style = vec![
        declaration(P::Display, keyword("flex")),
        declaration(P::AlignItems, keyword(align)),
        declaration(P::Height, px(100.0)),
    ];
    layout_test_tree(element("root", "div", vec![sm::Node::Element(row)]))
}

fn at(tree: &BoxTree, id: &str) -> (f64, f64, f64, f64) {
    let row = box_by_id(tree, "row");
    let node = box_by_id(tree, id);
    (node.x - row.x, node.y - row.y, node.width, node.height)
}

#[test]
fn the_alignment_rectangle_is_placed_and_the_frame_reaches_past_it() {
    let tree = row(
        "start",
        vec![
            (P::OpticalInsetStart, px(5.0)),
            (P::OpticalInsetTop, px(3.0)),
        ],
    );
    assert_eq!(at(&tree, "a"), (-5.0, -3.0, 60.0, 40.0));
    assert_eq!(at(&tree, "b").0, 55.0);
    let tree = row(
        "center",
        vec![(P::OpticalInsetTop, px(3.0)), (P::OpticalInsetEnd, px(4.0))],
    );
    assert_eq!(at(&tree, "a").1, 28.5);
    assert_eq!(at(&tree, "b").0, 56.0);
    assert!(box_by_id(&tree, "a").unresolved.is_empty());
}

#[test]
fn an_automatic_margin_keeps_the_frame_and_is_reported() {
    let tree = row(
        "start",
        vec![
            (P::OpticalInsetStart, px(5.0)),
            (P::MarginStart, keyword("auto")),
        ],
    );
    assert!(
        box_by_id(&tree, "a")
            .unresolved
            .iter()
            .any(|reason| reason == UNAPPLIED)
    );
}

#[test]
fn physical_offsets_place_the_frame_while_rules_place_the_alignment_rectangle() {
    let frame = |mut style: Vec<(P, sm::StyleValue)>| {
        style.extend([
            (P::OpticalInsetStart, px(6.0)),
            (P::OpticalInsetEnd, px(8.0)),
            (P::OpticalInsetTop, px(4.0)),
            (P::OpticalInsetBottom, px(2.0)),
        ]);
        let mut child = element("a", "div", vec![]);
        child.style = style.into_iter().map(|(p, v)| declaration(p, v)).collect();
        let mut parent = element("row", "div", vec![sm::Node::Element(child)]);
        parent.style = vec![
            declaration(P::Width, px(200.0)),
            declaration(P::Height, px(160.0)),
            declaration(P::Position, keyword("relative")),
        ];
        let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(parent)]));
        assert!(box_by_id(&tree, "a").unresolved.is_empty());
        at(&tree, "a")
    };
    for (x, y) in [
        ((P::Left, 32.0), (P::Top, 40.0)),
        ((P::Right, 72.0), (P::Bottom, 56.0)),
    ] {
        assert_eq!(
            frame(vec![
                (P::Position, keyword("absolute")),
                (x.0, px(x.1)),
                (y.0, px(y.1)),
                (P::Width, px(96.0)),
                (P::Height, px(64.0)),
            ]),
            (32.0, 40.0, 96.0, 64.0)
        );
    }
    for rules in [
        "left = 32, top = 40, width = 96, height = 64",
        "left = 32, top = 40, right = 128, bottom = 104",
    ] {
        assert_eq!(
            frame(vec![(P::EdgeConstraint, keyword(&format!("\"{rules}\"")))]),
            (26.0, 36.0, 110.0, 70.0)
        );
    }
}
