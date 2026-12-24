//! `maxItemsPerLine` on a wrapping flex container of 50×20 items with 10px gaps: a line ends
//! after the limit or when the next item has no room, and the count starts again on each
//! line (Compose `FlowRow` and `FlowColumn` `maxItemsInEachLine`).
use super::*;
use crate::engine::max_items_per_line::SHARED_CROSS_SPACE;
use sm::StyleProperty as P;

fn flow(direction: &str, room: f64, limit: f64, align: Option<&str>, count: usize) -> BoxTree {
    let items = (0..count)
        .map(|at| {
            let mut item = element(&format!("i{at}"), "div", Vec::new());
            item.style = vec![
                declaration(P::Width, px(50.0)),
                declaration(P::Height, px(20.0)),
                declaration(P::Shrink, sm::StyleValue::Number { value: 0.0 }),
            ];
            sm::Node::Element(item)
        })
        .collect();
    let mut flow = element("flow", "div", items);
    let (size, other) = if direction == "row" {
        (P::Width, P::Height)
    } else {
        (P::Height, P::Width)
    };
    flow.style = vec![
        declaration(P::Display, keyword("flex")),
        declaration(P::Direction, keyword(direction)),
        declaration(P::Wrap, keyword("wrap")),
        declaration(P::RowGap, px(10.0)),
        declaration(P::ColumnGap, px(10.0)),
        declaration(size, px(room)),
        declaration(other, px(200.0)),
        declaration(P::MaxItemsPerLine, sm::StyleValue::Number { value: limit }),
    ];
    if let Some(align) = align {
        flow.style
            .push(declaration(P::AlignContent, keyword(align)));
    }
    layout_test_tree(element("root", "div", vec![sm::Node::Element(flow)]))
}

fn spots(tree: &BoxTree, count: usize) -> Vec<(f64, f64)> {
    let flow = box_by_id(tree, "flow");
    (0..count)
        .map(|at| {
            let item = box_by_id(tree, &format!("i{at}"));
            (item.x - flow.x, item.y - flow.y)
        })
        .collect()
}

#[test]
fn a_line_ends_after_the_limit() {
    let tree = flow("row", 400.0, 2.0, Some("start"), 5);
    assert_eq!(
        spots(&tree, 5),
        [
            (0.0, 0.0),
            (60.0, 0.0),
            (0.0, 30.0),
            (60.0, 30.0),
            (0.0, 60.0)
        ]
    );
    assert_eq!(box_by_id(&tree, "flow").children.len(), 5);
    assert!(box_by_id(&tree, "flow").unresolved.is_empty());
}

#[test]
fn the_count_starts_again_after_a_line_without_room() {
    let tree = flow("row", 130.0, 3.0, Some("start"), 5);
    assert_eq!(
        spots(&tree, 5),
        [
            (0.0, 0.0),
            (60.0, 0.0),
            (0.0, 30.0),
            (60.0, 30.0),
            (0.0, 60.0)
        ]
    );
}

#[test]
fn a_column_ends_after_the_limit() {
    let tree = flow("column", 400.0, 2.0, Some("start"), 3);
    assert_eq!(spots(&tree, 3), [(0.0, 0.0), (0.0, 30.0), (60.0, 0.0)]);
}

#[test]
fn shared_cross_space_is_reported() {
    let tree = flow("row", 400.0, 2.0, None, 3);
    assert!(
        box_by_id(&tree, "flow")
            .unresolved
            .iter()
            .any(|reason| reason == SHARED_CROSS_SPACE)
    );
}
