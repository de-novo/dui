//! `boxDecorationBreak: clone` on inline boxes. Expected values were measured in Chrome 159
//! with `font: 10px/12px monospace`, `letter-spacing: -0.822px` and `word-spacing: -2.4px`,
//! which give every ASCII glyph the deterministic measurer's 0.52em advance (5.2px) and a
//! space its 2.8px.

use super::*;
use crate::engine::clone_edges;
use sm::StyleProperty as P;

fn span(clone: bool) -> sm::Element {
    let mut span = element("s", "span", vec![text("s-text", "aaaa bbbb cccc dddd")]);
    span.style.extend([
        declaration(P::MarginStart, px(4.0)),
        declaration(P::BorderLeftWidth, px(3.0)),
        declaration(P::BorderLeftStyle, keyword("solid")),
        declaration(P::BorderRightWidth, px(2.0)),
        declaration(P::BorderRightStyle, keyword("solid")),
        declaration(P::PaddingStart, px(6.0)),
        declaration(P::PaddingEnd, px(6.0)),
    ]);
    if clone {
        span.style
            .push(declaration(P::BoxDecorationBreak, keyword("clone")));
    }
    span
}

fn sentence(clone: bool, width: f64) -> BoxTree {
    let mut root = element(
        "root",
        "div",
        vec![
            text("before", "xx "),
            sm::Node::Element(span(clone)),
            text("after", " yy"),
        ],
    );
    root.style.extend([
        declaration(P::Width, px(width)),
        declaration(P::FontSize, px(10.0)),
        declaration(P::LineHeight, px(12.0)),
    ]);
    layout_test_tree(root)
}

/// The left edge and width of each line fragment of the span, relative to the container.
fn spans(tree: &BoxTree) -> Vec<(f64, f64)> {
    let node = box_by_id(tree, "s");
    node.inline_fragments
        .iter()
        .map(|f| (node.x + f.x, f.width))
        .collect()
}

fn starts(tree: &BoxTree) -> Vec<(String, f64, f64)> {
    let root = box_by_id(tree, "root");
    root.text_lines
        .iter()
        .map(|line| {
            (
                line.text.trim().to_owned(),
                root.x + line.x,
                root.y + line.y,
            )
        })
        .collect()
}

fn assert_close(actual: &[(f64, f64)], expected: &[(f64, f64)]) {
    assert!(
        actual.len() == expected.len()
            && actual
                .iter()
                .zip(expected)
                .all(|(a, e)| (a.0 - e.0).abs() < 0.05 && (a.1 - e.1).abs() < 0.05),
        "expected {expected:?}, got {actual:?}"
    );
}

#[test]
fn a_sliced_inline_box_has_its_edges_only_at_its_ends() {
    let tree = sentence(false, 57.6);
    assert_close(&spans(&tree), &[(17.2, 29.8), (0.0, 44.4), (0.0, 28.8)]);
}

#[test]
fn a_cloned_inline_box_repeats_its_edges_and_margin_on_every_line() {
    let tree = sentence(true, 57.6);
    let node = box_by_id(&tree, "s");
    assert!(node.unresolved.is_empty(), "{:?}", node.unresolved);
    assert_close(&spans(&tree), &[(17.2, 37.8), (4.0, 61.4), (4.0, 37.8)]);
    let lines: Vec<(f64, f64)> = starts(&tree)
        .into_iter()
        .filter(|(text, _, _)| !text.is_empty())
        .map(|(_, x, y)| (x, y))
        .collect();
    // "xx", "aaaa", "bbbb cccc", "dddd", "yy": the end edges after "dddd" push "yy".
    let expected_x = [0.0, 26.2, 13.0, 13.0, 41.8];
    assert_eq!(lines.len(), expected_x.len(), "{:?}", starts(&tree));
    for ((x, _), expected) in lines.iter().zip(expected_x) {
        assert!((x - expected).abs() < 0.05, "{:?}", starts(&tree));
    }
}

#[test]
fn a_cloned_start_edge_that_would_move_a_break_stays_sliced_and_says_so() {
    // At 54px "bbbb cccc" (44.4px) fits a line without the 13px of cloned start edges, not
    // with them: Chrome then breaks after every word.
    let tree = sentence(true, 54.0);
    let node = box_by_id(&tree, "s");
    assert!(
        node.unresolved
            .iter()
            .any(|entry| entry == clone_edges::REFLOW),
        "{node:?}"
    );
    assert_eq!(spans(&tree).len(), 3);
    assert!((spans(&tree)[1].0).abs() < 0.05);
}

#[test]
fn centred_cloned_lines_are_reported() {
    let mut root = element("root", "div", vec![sm::Node::Element(span(true))]);
    root.style.extend([
        declaration(P::Width, px(40.0)),
        declaration(P::FontSize, px(10.0)),
        declaration(P::TextAlign, keyword("center")),
    ]);
    let tree = layout_test_tree(root);
    let node = box_by_id(&tree, "s");
    assert!(
        node.unresolved
            .iter()
            .any(|entry| entry == clone_edges::ALIGNED),
        "{node:?}"
    );
}

#[test]
fn every_part_of_a_cloned_inline_box_around_a_block_has_all_its_edges() {
    // Chrome 160: `aaaa<div style="height:10px"></div>bbbb` in the span. Sliced, the parts
    // are [4, 0, 29.8, 11] and [0, 22, 28.8, 11]; cloned, both are 37.8 wide at x 4.
    let parts = |clone: bool| -> Vec<(f64, f64, f64)> {
        let mut inline = span(clone);
        let mut block = element("block", "div", Vec::new());
        block.style.push(declaration(P::Height, px(10.0)));
        inline.children = vec![
            text("s-a", "aaaa"),
            sm::Node::Element(block),
            text("s-b", "bbbb"),
        ];
        let mut root = element("root", "div", vec![sm::Node::Element(inline)]);
        root.style.extend([
            declaration(P::Width, px(200.0)),
            declaration(P::FontSize, px(10.0)),
            declaration(P::LineHeight, px(12.0)),
        ]);
        let tree = layout_test_tree(root);
        let root = box_by_id(&tree, "root");
        let node = box_by_id(&tree, "s");
        node.inline_fragments
            .iter()
            .map(|f| (node.x + f.x - root.x, node.y + f.y - root.y, f.width))
            .collect()
    };
    let close = |actual: Vec<(f64, f64, f64)>, expected: [(f64, f64, f64); 2]| {
        assert!(
            actual.len() == 2
                && actual.iter().zip(&expected).all(|(a, e)| {
                    (a.0 - e.0).abs() < 0.05 && (a.1 - e.1).abs() < 0.05 && (a.2 - e.2).abs() < 0.05
                }),
            "expected {expected:?}, got {actual:?}"
        );
    };
    close(parts(false), [(4.0, 0.0, 29.8), (0.0, 22.0, 28.8)]);
    close(parts(true), [(4.0, 0.0, 37.8), (4.0, 22.0, 37.8)]);
}
