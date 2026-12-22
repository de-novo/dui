//! Box sizes that a browser gives the same declarations.
use super::*;
use sm::StyleProperty as P;

fn number(value: f64) -> sm::StyleValue {
    sm::StyleValue::Number { value }
}

fn styled(mut element: sm::Element, style: Vec<(P, sm::StyleValue)>) -> sm::Element {
    element.style.extend(
        style
            .into_iter()
            .map(|(property, value)| declaration(property, value)),
    );
    element
}

fn sized(id: &str, width: f64, height: f64) -> sm::Element {
    styled(
        element(id, "div", Vec::new()),
        vec![(P::Width, px(width)), (P::Height, px(height))],
    )
}

fn children(elements: Vec<sm::Element>) -> Vec<sm::Node> {
    elements.into_iter().map(sm::Node::Element).collect()
}

fn x_of(tree: &BoxTree, id: &str) -> f64 {
    box_by_id(tree, id).x
}

#[test]
fn a_border_takes_whole_pixels_and_none_without_a_line() {
    for (width, line, expected) in [
        (px(2.9), "solid", 2.0),
        (px(0.4), "solid", 1.0),
        (px(0.0), "solid", 0.0),
        (length(0.33, sm::LengthUnit::Em), "solid", 5.0),
        (px(5.0), "none", 0.0),
        (px(5.0), "hidden", 0.0),
    ] {
        let boxed = styled(
            sized("boxed", 40.0, 20.0),
            vec![
                (P::BorderWidth, width.clone()),
                (P::BorderStyle, keyword(line)),
            ],
        );
        let node = layout_test_tree(boxed);
        let node = box_by_id(&node, "boxed");
        assert_eq!(node.border.left, expected, "{width:?} {line}");
        assert_eq!(node.width, 40.0 + 2.0 * expected, "{width:?} {line}");
    }
}

#[test]
fn one_side_can_drop_the_line_of_the_whole_border() {
    let boxed = styled(
        sized("boxed", 40.0, 20.0),
        vec![
            (P::BorderWidth, px(3.0)),
            (P::BorderStyle, keyword("solid")),
            (P::BorderLeftStyle, keyword("none")),
        ],
    );
    let tree = layout_test_tree(boxed);
    let node = box_by_id(&tree, "boxed");
    assert_eq!((node.border.left, node.border.right), (0.0, 3.0));
    assert_eq!(node.width, 43.0);
}

#[test]
fn a_border_in_container_units_takes_whole_pixels() {
    let boxed = styled(
        sized("boxed", 40.0, 20.0),
        vec![
            (P::BorderWidth, length(1.0, sm::LengthUnit::Cqw)),
            (P::BorderStyle, keyword("solid")),
        ],
    );
    let root = styled(
        element("container", "div", children(vec![boxed])),
        vec![
            (P::Width, px(270.0)),
            (P::ContainerType, keyword("inline-size")),
        ],
    );
    let tree = layout_test_tree(root);
    assert_eq!(box_by_id(&tree, "boxed").border.left, 2.0);
}

#[test]
fn a_placed_grid_item_makes_equal_implicit_columns() {
    for placement in [(P::GridColumnSpan, 2.0), (P::GridColumnStart, 2.0)] {
        let first = styled(sized("a", 24.0, 20.0), vec![(placement.0, number(2.0))]);
        let grid = styled(
            element(
                "grid",
                "div",
                children(vec![first, sized("b", 24.0, 20.0), sized("c", 24.0, 20.0)]),
            ),
            vec![(P::Display, keyword("grid")), (P::Width, px(150.0))],
        );
        let tree = layout_test_tree(grid);
        let second_column = match placement.0 {
            P::GridColumnStart => "a",
            _ => "c",
        };
        assert_eq!(x_of(&tree, second_column), 75.0, "{placement:?}");
    }
}

#[test]
fn a_column_minimum_takes_every_kind_of_length() {
    let clamp = sm::StyleValue::Clamp {
        min: sm::Length {
            value: 12.0,
            unit: sm::LengthUnit::Px,
        },
        preferred: sm::Length {
            value: 50.0,
            unit: sm::LengthUnit::Px,
        },
        max: sm::Length {
            value: 70.0,
            unit: sm::LengthUnit::Px,
        },
    };
    for minimum in [px(50.0), clamp, length(25.0, sm::LengthUnit::Cqw)] {
        let grid = styled(
            element(
                "grid",
                "div",
                children(vec![
                    sized("a", 20.0, 20.0),
                    sized("b", 20.0, 20.0),
                    sized("c", 20.0, 20.0),
                    sized("d", 20.0, 20.0),
                ]),
            ),
            vec![
                (P::Display, keyword("grid")),
                (P::Width, px(180.0)),
                (P::GridColumnMinimum, minimum.clone()),
            ],
        );
        let root = styled(
            element("container", "div", children(vec![grid])),
            vec![
                (P::Width, px(200.0)),
                (P::ContainerType, keyword("inline-size")),
            ],
        );
        let tree = layout_test_tree(root);
        assert_eq!(x_of(&tree, "c"), 120.0, "{minimum:?}");
        assert_eq!(x_of(&tree, "d"), 0.0, "{minimum:?}");
    }
}

#[test]
fn overlaid_children_share_one_place() {
    let placed = styled(
        sized("b", 30.0, 30.0),
        vec![(P::GridColumnStart, number(3.0))],
    );
    let stack = styled(
        element(
            "stack",
            "div",
            children(vec![sized("a", 24.0, 24.0), placed]),
        ),
        vec![
            (P::Display, keyword("flex")),
            (P::Direction, keyword("overlay")),
            (P::Width, px(140.0)),
        ],
    );
    let tree = layout_test_tree(stack);
    for id in ["a", "b"] {
        let node = box_by_id(&tree, id);
        assert_eq!((node.x, node.y), (0.0, 0.0), "{id}");
    }
    assert_eq!(box_by_id(&tree, "stack").height, 30.0);
}

#[test]
fn a_content_basis_ignores_the_width() {
    for basis in ["content", "fit-content"] {
        let item = styled(
            element("item", "div", children(vec![sized("inner", 24.0, 10.0)])),
            vec![(P::Width, px(30.0)), (P::FlexBasis, keyword(basis))],
        );
        let row = styled(
            element("row", "div", children(vec![item])),
            vec![(P::Display, keyword("flex")), (P::Width, px(160.0))],
        );
        let tree = layout_test_tree(row);
        assert_eq!(box_by_id(&tree, "item").width, 24.0, "{basis}");
    }
}

/// Two words that wrap into two lines of 20px in a narrow box.
fn words(id: &str, style: Vec<(P, sm::StyleValue)>) -> sm::Element {
    let mut item = styled(
        element(id, "div", vec![text("words", "aaaa bbbb")]),
        vec![
            (P::Display, keyword("block")),
            (P::FontSize, px(10.0)),
            (P::LineHeight, px(20.0)),
        ],
    );
    item.style
        .extend(style.into_iter().map(|(p, v)| declaration(p, v)));
    item
}

#[test]
fn content_limits_measure_the_box() {
    let natural = |style| {
        let root = styled(
            element("root", "div", children(vec![words("item", style)])),
            vec![(P::Width, px(300.0))],
        );
        let tree = layout_test_tree(root);
        let node = box_by_id(&tree, "item");
        assert!(node.unresolved.is_empty(), "{node:?}");
        (node.width, node.height)
    };
    let (widest, _) = natural(vec![(P::Width, keyword("max-content"))]);
    let (narrowest, _) = natural(vec![(P::Width, keyword("min-content"))]);
    assert!(narrowest < widest && widest < 300.0);

    for (limit, expected) in [
        ("min-content", narrowest),
        ("max-content", widest),
        ("fit", widest),
    ] {
        let min = natural(vec![(P::Width, px(5.0)), (P::MinWidth, keyword(limit))]);
        assert_eq!(min.0, expected, "minWidth {limit}");
        let max = natural(vec![(P::MaxWidth, keyword(limit))]);
        assert_eq!(max.0, expected, "maxWidth {limit}");
        let min = natural(vec![
            (P::Width, px(narrowest)),
            (P::Height, px(5.0)),
            (P::MinHeight, keyword(limit)),
        ]);
        assert_eq!(min.1, 40.0, "minHeight {limit}");
        let max = natural(vec![
            (P::Width, px(narrowest)),
            (P::Height, px(500.0)),
            (P::MaxHeight, keyword(limit)),
        ]);
        assert_eq!(max.1, 40.0, "maxHeight {limit}");
    }
}

#[test]
fn a_content_limit_keeps_padding_outside_the_content_box() {
    let item = words(
        "item",
        vec![
            (P::Width, px(5.0)),
            (P::PaddingStart, px(7.0)),
            (P::MinWidth, keyword("max-content")),
        ],
    );
    let plain = words("plain", vec![(P::Width, keyword("max-content"))]);
    let tree = layout_test_tree(element("root", "div", children(vec![item, plain])));
    assert_eq!(
        box_by_id(&tree, "item").width,
        box_by_id(&tree, "plain").width + 7.0
    );
}

#[test]
fn a_fitting_minimum_stops_at_the_room_there_is() {
    let root = styled(
        element(
            "root",
            "div",
            children(vec![words(
                "item",
                vec![(P::Width, px(5.0)), (P::MinWidth, keyword("fit"))],
            )]),
        ),
        vec![(P::Width, px(30.0))],
    );
    let tree = layout_test_tree(root);
    assert_eq!(box_by_id(&tree, "item").width, 30.0);
}

#[test]
fn table_tags_lay_out_as_a_table_without_a_display() {
    let row = element(
        "row",
        "tr",
        children(vec![
            styled(element("a", "td", Vec::new()), vec![(P::Width, px(50.0))]),
            styled(element("b", "td", Vec::new()), vec![(P::Width, px(40.0))]),
        ]),
    );
    let table = element("table", "table", children(vec![row]));
    let tree = layout_test_tree(element("root", "div", children(vec![table])));
    assert_eq!((x_of(&tree, "a"), x_of(&tree, "b")), (0.0, 50.0));
}

#[test]
fn a_content_minimum_wins_over_a_smaller_maximum() {
    let item = words(
        "item",
        vec![
            (P::MaxWidth, px(5.0)),
            (P::MinWidth, keyword("max-content")),
        ],
    );
    let plain = words("plain", vec![(P::Width, keyword("max-content"))]);
    let tree = layout_test_tree(element("root", "div", children(vec![item, plain])));
    assert_eq!(
        box_by_id(&tree, "item").width,
        box_by_id(&tree, "plain").width
    );
}

#[test]
fn text_in_an_inline_flex_box_wraps_in_a_narrow_row() {
    let item = words("item", vec![(P::Display, keyword("inline-flex"))]);
    let row = styled(
        element("row", "div", children(vec![item])),
        vec![(P::Display, keyword("flex")), (P::Width, px(25.0))],
    );
    let tree = layout_test_tree(row);
    assert_eq!(box_by_id(&tree, "item").text_lines.len(), 2);
}
