//! Rows measured in Chromium 161.
use super::*;
use sm::StyleProperty as P;

/// The height of a grid with 80 px of clipped content in its first row, and of that row.
fn heights(rows: &[f64], style: Vec<(P, sm::StyleValue)>) -> (f64, f64) {
    let mut content = element("content", "div", Vec::new());
    content.style.push(declaration(P::Height, px(80.0)));
    let mut first = element("first", "div", vec![sm::Node::Element(content)]);
    first
        .style
        .push(declaration(P::OverflowY, keyword("hidden")));
    let mut second = element("second", "div", Vec::new());
    second.style.extend([
        declaration(P::Height, px(40.0)),
        declaration(P::OverflowY, keyword("hidden")),
    ]);
    let mut children = vec![sm::Node::Element(first)];
    children.extend((rows.len() > 1).then_some(sm::Node::Element(second)));
    let mut grid = element("grid", "div", children);
    let tracks = (rows.iter())
        .map(|fr| sm::GridTrack::Fraction(sm::FractionTrack { fr: *fr }))
        .collect();
    grid.style.extend([
        declaration(P::Display, keyword("grid")),
        declaration(P::GridTemplateRows, sm::StyleValue::Tracks { tracks }),
    ]);
    (grid.style).extend((style.into_iter()).map(|(name, value)| declaration(name, value)));
    let tree = layout_test_tree(grid);
    let height = |id| box_by_id(&tree, id).height;
    (height("grid"), height("first"))
}

#[test]
fn part_of_a_share_is_part_of_the_height_the_grid_came_to() {
    for (fr, expected) in [
        (0.0, (0.0, 0.0)),
        (0.25, (20.0, 5.0)),
        (0.5, (40.0, 20.0)),
        (1.0, (80.0, 80.0)),
    ] {
        assert_eq!(heights(&[fr], Vec::new()), expected, "{fr}fr");
    }
    assert_eq!(heights(&[0.5, 0.25], Vec::new()), (80.0, 20.0));
}

#[test]
fn limits_and_edges_of_the_grid_keep_their_part() {
    let padded = vec![(P::PaddingTop, px(10.0)), (P::PaddingBottom, px(12.0))];
    assert_eq!(heights(&[0.5], padded), (62.0, 20.0));
    let tall = vec![(P::MinHeight, px(60.0))];
    assert_eq!(heights(&[0.5], tall), (60.0, 30.0));
    let low = vec![(P::MaxHeight, px(30.0))];
    assert_eq!(heights(&[0.5], low), (30.0, 15.0));
}
