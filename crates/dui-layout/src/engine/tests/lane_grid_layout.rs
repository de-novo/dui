//! `gridAutoFlow: row-lanes` and `column-lanes` in a 320px grid with 10px gaps, as Compose
//! `LazyVerticalStaggeredGrid` and `LazyHorizontalStaggeredGrid` place their items.
use super::*;
use sm::StyleProperty as P;

fn number(value: f64) -> sm::StyleValue {
    sm::StyleValue::Number { value }
}

fn item(at: usize, size: (P, f64), more: Vec<sm::StyleDeclaration>) -> sm::Node {
    let mut node = element(&format!("i{at}"), "div", Vec::new());
    node.style = vec![
        declaration(size.0, px(size.1)),
        declaration(P::BoxSizing, keyword("content-box")),
        declaration(P::PaddingTop, px(2.0)),
    ];
    node.style.extend(more);
    sm::Node::Element(node)
}

fn grid(style: Vec<sm::StyleDeclaration>, items: Vec<sm::Node>) -> BoxTree {
    let mut grid = element("grid", "div", items);
    grid.style = vec![
        declaration(P::Display, keyword("grid")),
        declaration(P::Width, px(320.0)),
        declaration(P::RowGap, px(10.0)),
        declaration(P::ColumnGap, px(10.0)),
        declaration(P::PaddingTop, px(5.0)),
    ];
    grid.style.extend(style);
    layout_test_tree(element("root", "div", vec![sm::Node::Element(grid)]))
}

fn frames(tree: &BoxTree, count: usize) -> Vec<(f64, f64, f64, f64)> {
    let grid = box_by_id(tree, "grid");
    (0..count)
        .map(|at| {
            let node = box_by_id(tree, &format!("i{at}"));
            (node.x - grid.x, node.y - grid.y, node.width, node.height)
        })
        .collect()
}

fn columns(rtl: bool) -> Vec<sm::StyleDeclaration> {
    let mut style = vec![
        declaration(P::GridAutoFlow, keyword("row-lanes")),
        declaration(P::GridTemplateColumns, fixed_grid_tracks(&[100.0; 3])),
    ];
    if rtl {
        style.push(declaration(P::WritingDirection, keyword("rtl")));
    }
    style
}

#[test]
fn an_item_goes_to_the_lane_that_ends_first() {
    let items = |more: fn(usize) -> Vec<sm::StyleDeclaration>| {
        [58.0, 18.0, 38.0, 28.0, 8.0]
            .into_iter()
            .enumerate()
            .map(|(at, height)| item(at, (P::Height, height), more(at)))
            .collect()
    };
    let tree = grid(columns(false), items(|_| Vec::new()));
    assert_eq!(
        frames(&tree, 5),
        [
            (0.0, 5.0, 100.0, 60.0),
            (110.0, 5.0, 100.0, 20.0),
            (220.0, 5.0, 100.0, 40.0),
            (110.0, 35.0, 100.0, 30.0),
            (220.0, 55.0, 100.0, 10.0),
        ]
    );
    // The longest lane, 60px, and the padding.
    assert_eq!(box_by_id(&tree, "grid").height, 65.0);
    let mirrored = frames(&grid(columns(true), items(|_| Vec::new())), 5);
    assert_eq!(mirrored[0].0, 220.0);
    assert_eq!((mirrored[3].0, mirrored[3].1), (110.0, 35.0));
}

#[test]
fn an_item_across_all_lanes_starts_behind_the_longest() {
    let whole = vec![
        declaration(P::GridColumnStart, number(1.0)),
        declaration(P::GridColumnEnd, number(-1.0)),
    ];
    let items = vec![
        item(0, (P::Height, 58.0), Vec::new()),
        item(1, (P::Height, 18.0), Vec::new()),
        item(2, (P::Height, 8.0), whole),
        item(3, (P::Height, 8.0), Vec::new()),
    ];
    let placed = frames(&grid(columns(false), items), 4);
    assert_eq!(placed[2], (0.0, 75.0, 320.0, 10.0));
    assert_eq!(placed[3], (0.0, 95.0, 100.0, 10.0));
}

#[test]
fn lanes_can_run_along_the_rows() {
    let style = vec![
        declaration(P::GridAutoFlow, keyword("column-lanes")),
        declaration(P::Height, px(110.0)),
        declaration(P::BoxSizing, keyword("content-box")),
        declaration(P::GridTemplateRows, fixed_grid_tracks(&[50.0; 2])),
    ];
    let items = [60.0, 20.0, 40.0]
        .into_iter()
        .enumerate()
        .map(|(at, width)| item(at, (P::Width, width), Vec::new()))
        .collect();
    assert_eq!(
        frames(&grid(style, items), 3),
        [
            (0.0, 5.0, 60.0, 50.0),
            (0.0, 65.0, 20.0, 50.0),
            (30.0, 65.0, 40.0, 50.0),
        ]
    );
}
