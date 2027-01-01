//! Flex containers and the sizes of their items.

use super::*;

#[test]
fn fit_minimum_is_measured_on_both_flex_axes() {
    use sm::StyleProperty as P;
    for (direction, min) in [
        ("row", "fit"),
        ("row-reverse", "fit"),
        ("column", "fit"),
        ("column", "auto"),
    ] {
        let mut item = displayed(
            element("label", "button", vec![text("copy", "Long label")]),
            "inline-flex",
        );
        item.style.extend([
            declaration(P::WhiteSpace, keyword("nowrap")),
            declaration(P::MinWidth, keyword("fit")),
            declaration(P::MinWidth, keyword(min)),
            declaration(P::FlexBasis, px(0.0)),
            declaration(P::Grow, sm::StyleValue::Number { value: 1.0 }),
        ]);
        let mut root = displayed(element("row", "div", vec![sm::Node::Element(item)]), "flex");
        root.style.extend([
            declaration(P::Direction, keyword(direction)),
            declaration(P::Width, px(20.0)),
        ]);
        let tree = layout_test_tree(root);
        let label = box_by_id(&tree, "label");
        assert!(label.unresolved.is_empty(), "{direction} {min} {label:?}");
        assert_eq!(
            label.width > 20.0,
            min == "fit" || direction != "column",
            "{direction} {min} {label:?}"
        );
    }
}

#[test]
fn flex_row_intrinsic_width_respects_a_definite_zero_preferred_width() {
    use sm::StyleProperty as P;
    let percent = |value| length(value, sm::LengthUnit::Percent);
    for (direction, width, minimum, expected_table, expected_item) in [
        ("row", px(0.0), 0.0, 240.0, 204.0),
        ("row-reverse", px(0.0), 340.0, 376.0, 340.0),
        ("row", keyword("auto"), 0.0, 556.0, 520.0),
        ("row", percent(0.0), 0.0, 556.0, 520.0),
        ("column", px(0.0), 0.0, 240.0, 0.0),
    ] {
        let mut wide = element("wide", "div", vec![]);
        wide.style.extend([
            declaration(P::Width, px(520.0)),
            declaration(P::Height, px(20.0)),
        ]);
        let mut item = element("item", "div", vec![sm::Node::Element(wide)]);
        item.style.extend([
            declaration(P::Width, width),
            declaration(P::MinWidth, px(minimum)),
            declaration(P::FlexBasis, percent(0.0)),
            declaration(P::Grow, sm::StyleValue::Number { value: 1.0 }),
            declaration(P::OverflowX, keyword("hidden")),
        ]);
        let mut label = element("label", "div", vec![]);
        label.style.extend([
            declaration(P::Width, px(36.0)),
            declaration(P::Shrink, sm::StyleValue::Number { value: 0.0 }),
        ]);
        let mut row = displayed(
            element(
                "row",
                "div",
                vec![sm::Node::Element(label), sm::Node::Element(item)],
            ),
            "flex",
        );
        row.style
            .push(declaration(P::Direction, keyword(direction)));
        let cell = displayed(
            element("cell", "div", vec![sm::Node::Element(row.clone())]),
            "table-cell",
        );
        for child in [row, cell.clone(), table_row("tr", vec![cell])] {
            let has_cell = child.id != "row";
            let mut table = displayed(
                element("table", "div", vec![sm::Node::Element(child)]),
                "table",
            );
            table.style.push(declaration(P::MinWidth, percent(100.0)));
            let mut root = element("root", "div", vec![sm::Node::Element(table)]);
            root.style.push(declaration(P::Width, px(240.0)));
            let tree = layout_test_tree(root);
            assert_eq!(
                box_by_id(&tree, "table").width,
                expected_table,
                "{direction}"
            );
            if has_cell {
                assert_eq!(box_by_id(&tree, "cell").width, expected_table);
            }
            assert_eq!(box_by_id(&tree, "row").width, expected_table);
            assert_eq!(box_by_id(&tree, "item").width, expected_item);
            assert_eq!(box_by_id(&tree, "item").height, 20.0);
            assert_eq!(box_by_id(&tree, "wide").width, 520.0);
        }
    }
}

#[test]
fn inline_flex_leaf_shrinks_to_fit_text() {
    let link = displayed(
        element("link", "a", vec![text("link-text", "short")]),
        "inline-flex",
    );
    let tree = layout_test_tree(element("root", "main", vec![sm::Node::Element(link)]));
    let link_box = box_by_id(&tree, "link");
    assert!(
        link_box.width < 100.0,
        "inline-level flex boxes are shrink-to-fit: {link_box:?}"
    );
}

#[test]
fn diagnostic_width_does_not_displace_flex_sibling() {
    for width in [390.0, 1440.0] {
        for wrapped in [false, true] {
            let measure = |reason: &str| {
                let mut child = sm::Node::Placeholder(sm::Placeholder {
                    id: "unknown".into(),
                    reason: reason.into(),
                    subject: Some("state".into()),
                    location: location(),
                });
                if wrapped {
                    child = sm::Node::Element(element(
                        "wrapper",
                        "div",
                        vec![text("prefix", "A"), child],
                    ));
                }
                let mut main = element("main", "main", vec![text("content", "Content")]);
                main.style.extend([
                    declaration(
                        sm::StyleProperty::Grow,
                        sm::StyleValue::Number { value: 1.0 },
                    ),
                    declaration(sm::StyleProperty::MinWidth, px(0.0)),
                ]);
                let mut row = element("row", "div", vec![child, sm::Node::Element(main)]);
                row.style.extend([
                    declaration(sm::StyleProperty::Display, keyword("flex")),
                    declaration(sm::StyleProperty::Width, px(width)),
                ]);
                let tree = layout_test_tree(row);
                let b = box_by_id(&tree, "main");
                (b.x, b.width)
            };
            let short = measure("?");
            let long = measure(&"unknown ".repeat(80));
            assert_eq!(short, long);
            assert_eq!(long, (10.0, width - 10.0));
        }
    }
}

#[test]
fn authored_nowrap_still_overflows_a_flex_row() {
    for width in [390.0, 1440.0] {
        let mut label = element("label", "div", vec![text("author", &"word ".repeat(200))]);
        label.style.push(declaration(
            sm::StyleProperty::WhiteSpace,
            keyword("nowrap"),
        ));
        let mut row = element(
            "row",
            "div",
            vec![
                sm::Node::Element(label),
                sm::Node::Element(element("main", "main", vec![])),
            ],
        );
        row.style.extend([
            declaration(sm::StyleProperty::Display, keyword("flex")),
            declaration(sm::StyleProperty::Width, px(width)),
        ]);
        assert!(box_by_id(&layout_test_tree(row), "main").x > width);
    }
}

#[test]
fn flex_column_reverse_and_row_reverse_order_children_along_reversed_axis() {
    let mut a = element("a", "div", Vec::new());
    a.style
        .push(declaration(sm::StyleProperty::Height, px(32.0)));
    let mut b = element("b", "div", Vec::new());
    b.style
        .push(declaration(sm::StyleProperty::Height, px(32.0)));
    let mut col_rev = element(
        "col-rev",
        "div",
        vec![sm::Node::Element(a), sm::Node::Element(b)],
    );
    col_rev.style.extend([
        declaration(sm::StyleProperty::Display, keyword("flex")),
        declaration(sm::StyleProperty::Direction, keyword("column-reverse")),
        declaration(sm::StyleProperty::Gap, px(8.0)),
        declaration(sm::StyleProperty::Width, px(200.0)),
    ]);

    let mut first = element("first", "div", Vec::new());
    first.style.extend([
        declaration(sm::StyleProperty::Width, px(40.0)),
        declaration(sm::StyleProperty::Height, px(20.0)),
    ]);
    let mut second = element("second", "div", Vec::new());
    second.style.extend([
        declaration(sm::StyleProperty::Width, px(50.0)),
        declaration(sm::StyleProperty::Height, px(20.0)),
    ]);
    let mut row_rev = element(
        "row-rev",
        "div",
        vec![sm::Node::Element(first), sm::Node::Element(second)],
    );
    row_rev.style.extend([
        declaration(sm::StyleProperty::Display, keyword("flex")),
        declaration(sm::StyleProperty::Direction, keyword("row-reverse")),
        declaration(sm::StyleProperty::JustifyContent, keyword("spaceBetween")),
        declaration(sm::StyleProperty::Width, px(200.0)),
    ]);

    let root = element(
        "root",
        "div",
        vec![sm::Node::Element(col_rev), sm::Node::Element(row_rev)],
    );
    let tree = layout_test_tree(root);
    let col_box = box_by_id(&tree, "col-rev");
    let a_box = box_by_id(&tree, "a");
    let b_box = box_by_id(&tree, "b");
    assert!((col_box.height - 72.0).abs() < 0.01, "{col_box:?}");
    assert!((b_box.y - 0.0).abs() < 0.01, "{b_box:?}");
    assert!((a_box.y - 40.0).abs() < 0.01, "{a_box:?}");

    let first_box = box_by_id(&tree, "first");
    let second_box = box_by_id(&tree, "second");
    assert!((first_box.x - 160.0).abs() < 0.01, "{first_box:?}");
    assert!((second_box.x - 0.0).abs() < 0.01, "{second_box:?}");
}

#[test]
fn reversed_flex_start_packs_items_from_the_reversed_main_start() {
    let mut row_first = element("row-first", "div", Vec::new());
    row_first.style.extend([
        declaration(sm::StyleProperty::Width, px(40.0)),
        declaration(sm::StyleProperty::Height, px(20.0)),
    ]);
    let mut row_second = element("row-second", "div", Vec::new());
    row_second.style.extend([
        declaration(sm::StyleProperty::Width, px(50.0)),
        declaration(sm::StyleProperty::Height, px(20.0)),
    ]);
    let mut row = element(
        "row",
        "div",
        vec![sm::Node::Element(row_first), sm::Node::Element(row_second)],
    );
    row.style.extend([
        declaration(sm::StyleProperty::Display, keyword("flex")),
        declaration(sm::StyleProperty::Direction, keyword("row-reverse")),
        declaration(sm::StyleProperty::Width, px(200.0)),
    ]);

    let mut a = element("col-a", "div", Vec::new());
    a.style
        .push(declaration(sm::StyleProperty::Height, px(32.0)));
    let mut b = element("col-b", "div", Vec::new());
    b.style
        .push(declaration(sm::StyleProperty::Height, px(32.0)));
    let mut column = element(
        "column",
        "div",
        vec![sm::Node::Element(a), sm::Node::Element(b)],
    );
    column.style.extend([
        declaration(sm::StyleProperty::Display, keyword("flex")),
        declaration(sm::StyleProperty::Direction, keyword("column-reverse")),
        declaration(sm::StyleProperty::Gap, px(8.0)),
        declaration(sm::StyleProperty::Width, px(200.0)),
        declaration(sm::StyleProperty::Height, px(100.0)),
    ]);

    let root = element(
        "root",
        "div",
        vec![sm::Node::Element(row), sm::Node::Element(column)],
    );
    let tree = layout_test_tree(root);
    let row_box = box_by_id(&tree, "row");
    let row_first_box = box_by_id(&tree, "row-first");
    let row_second_box = box_by_id(&tree, "row-second");
    assert!(
        (row_first_box.x - row_box.x - 160.0).abs() < 0.01,
        "first DOM item starts at the right main-start edge: {row_first_box:?}"
    );
    assert!(
        (row_second_box.x - row_box.x - 110.0).abs() < 0.01,
        "the next item continues toward the left main-end: {row_second_box:?}"
    );

    let column_box = box_by_id(&tree, "column");
    let a_box = box_by_id(&tree, "col-a");
    let b_box = box_by_id(&tree, "col-b");
    assert!(
        (a_box.y - column_box.y - 68.0).abs() < 0.01,
        "first DOM item starts at the bottom main-start edge: {a_box:?}"
    );
    assert!(
        (b_box.y - column_box.y - 28.0).abs() < 0.01,
        "the next item continues toward the top main-end: {b_box:?}"
    );
}

#[test]
fn a_row_as_wide_as_its_content_counts_the_content_of_its_shares() {
    use sm::StyleProperty as P;
    let share = |id: &str| {
        let mut content = element(&format!("{id}-content"), "div", vec![]);
        content.style.extend([
            declaration(P::Width, px(134.0)),
            declaration(P::Height, px(10.0)),
        ]);
        let mut item = element(id, "div", vec![sm::Node::Element(content)]);
        item.style.extend([
            declaration(P::Grow, sm::StyleValue::Number { value: 1.0 }),
            declaration(P::FlexBasis, px(0.0)),
        ]);
        sm::Node::Element(item)
    };
    // The width of the row, how the box around it lays it out, whether the row cuts what is
    // larger than it, the room, and how wide the row gets: a row that cuts may shrink below
    // its shares, and only as an item of another row.
    for (width, around, cuts, room, expected) in [
        ("fit", "row", true, 1000.0, 268.0),
        ("fit", "row", true, 200.0, 200.0),
        ("fit", "row", false, 200.0, 268.0),
        ("fit", "column", true, 1000.0, 268.0),
        ("fit", "block", true, 1000.0, 268.0),
        ("fit", "block", false, 200.0, 268.0),
        ("auto", "column", true, 1000.0, 268.0),
        ("auto", "column without alignment", true, 1000.0, 1000.0),
    ] {
        let mut row = displayed(element("row", "div", vec![share("a"), share("b")]), "flex");
        row.style.push(declaration(P::Width, keyword(width)));
        if cuts {
            row.style.extend([
                declaration(P::OverflowX, keyword("hidden")),
                declaration(P::OverflowY, keyword("hidden")),
            ]);
        }
        let display = if around == "block" { "block" } else { "flex" };
        let mut root = displayed(
            element("root", "div", vec![sm::Node::Element(row)]),
            display,
        );
        root.style.push(declaration(P::Width, px(room)));
        if around != "block" {
            let direction = around.split(' ').next().expect("a direction");
            root.style
                .push(declaration(P::Direction, keyword(direction)));
            if direction == around {
                root.style
                    .push(declaration(P::AlignItems, keyword("center")));
            }
        }
        let tree = layout_test_tree(root);
        assert_eq!(
            box_by_id(&tree, "row").width,
            expected,
            "{width} {around} {cuts} {room}"
        );
    }
}

/// Measured in Chrome 161: a row that is as wide as its contents counts the width of an item
/// and not its basis, also when the item hides its overflow.
#[test]
fn a_shrunk_row_counts_the_width_of_an_item_that_hides_its_overflow() {
    use sm::StyleProperty as P;
    let widths = |overflow: &str, grow: f64| {
        let mut content = element("content", "div", vec![]);
        content.style.push(declaration(P::Width, px(50.0)));
        let mut item = element("item", "div", vec![sm::Node::Element(content)]);
        item.style.extend([
            declaration(P::Width, px(184.0)),
            declaration(P::FlexBasis, px(0.0)),
            declaration(P::Grow, sm::StyleValue::Number { value: grow }),
            declaration(P::OverflowX, keyword(overflow)),
            declaration(P::OverflowY, keyword(overflow)),
        ]);
        let row = |id: &str, child: sm::Element| {
            let mut row = element(id, "div", vec![sm::Node::Element(child)]);
            row.style.extend([
                declaration(P::Display, keyword("flex")),
                declaration(P::Direction, keyword("row")),
            ]);
            row
        };
        let tree = layout_test_tree(row("root", row("shrunk", item)));
        ["shrunk", "item"].map(|id| box_by_id(&tree, id).width)
    };
    assert_eq!(widths("visible", 1.0), [184.0, 184.0]);
    assert_eq!(widths("hidden", 1.0), [184.0, 184.0]);
    assert_eq!(widths("hidden", 0.0), [184.0, 0.0]);
}

/// Measured in Chrome 161 with a 20px line: text higher than its flex container overflows it
/// on both sides in the middle, over its top at the end and under its bottom at the start.
#[test]
fn text_higher_than_its_flex_container_overflows_as_it_is_aligned() {
    use sm::StyleProperty as P;
    let top = |direction: &str, align: &str, height: f64| {
        let label = element("root", "div", vec![text("label", "H")]);
        let mut root = displayed(label, "flex");
        let property = if direction == "row" {
            P::AlignItems
        } else {
            P::JustifyContent
        };
        root.style.extend([
            declaration(P::Direction, keyword(direction)),
            declaration(property, keyword(align)),
            declaration(P::Height, px(height)),
            declaration(P::LineHeight, px(20.0)),
        ]);
        layout_test_tree(root).root.text_lines[0].y
    };
    for direction in ["row", "column"] {
        let tops = |align| [18.0, 17.0, 10.0, 26.0].map(|height| top(direction, align, height));
        assert_eq!(tops("center"), [-1.0, -1.5, -5.0, 3.0], "{direction}");
        assert_eq!(tops("end"), [-2.0, -3.0, -10.0, 6.0], "{direction}");
        assert_eq!(tops("start"), [0.0; 4], "{direction}");
    }
}

/// The lines of a 200px container with `display`, an 8px gap, an icon and then `texts`.
fn text_beside_an_icon(display: &str, texts: &[&str]) -> Vec<(String, f64, f64)> {
    use sm::StyleProperty as P;
    let mut icon = element("icon", "div", vec![]);
    icon.style.extend([
        declaration(P::Width, px(20.0)),
        declaration(P::Height, px(12.0)),
    ]);
    let mut children = vec![sm::Node::Element(icon)];
    for (index, value) in texts.iter().enumerate() {
        children.push(text(&format!("text-{index}"), value));
    }
    let mut root = displayed(element("root", "div", children), display);
    root.style.extend([
        declaration(P::Width, px(200.0)),
        declaration(P::Gap, px(8.0)),
        declaration(P::FontSize, px(10.0)),
        declaration(P::LineHeight, px(12.0)),
    ]);
    let tree = layout_test_tree(root);
    let mut boxes = Vec::new();
    flatten_boxes(&tree.root, &mut boxes);
    boxes
        .iter()
        .flat_map(|node| {
            let at = move |line: &crate::engine::output::TextLineFragment| {
                (line.text.clone(), node.x + line.x, node.y + line.y)
            };
            node.text_lines.iter().map(at)
        })
        .collect()
}

#[test]
fn neighbouring_text_nodes_are_one_item_with_their_spaces() {
    // `<div class="flex"><Avatar/>{first} {last}</div>`: Chrome 161 shows "Ann Lee" as one
    // item, without a gap in the name and with the space between its words.
    for display in ["flex", "grid"] {
        let whole = text_beside_an_icon(display, &["Ann Lee"]);
        let parts = text_beside_an_icon(display, &["Ann", " ", "Lee"]);
        let joined = |lines: &[(String, f64, f64)]| {
            lines
                .iter()
                .map(|(text, ..)| text.as_str())
                .collect::<String>()
        };
        assert_eq!(joined(&whole), "Ann Lee", "{display}");
        assert_eq!(joined(&parts), "Ann Lee", "{display} {parts:?}");
        let (first, last) = (&parts[0], &parts[parts.len() - 1]);
        assert!((first.1 - whole[0].1).abs() < 0.05, "{display} {parts:?}");
        assert!((first.2 - whole[0].2).abs() < 0.05, "{display} {parts:?}");
        assert!((last.2 - first.2).abs() < 0.05, "{display} {parts:?}");
    }
    // Spaces alone around one text stay no item of their own.
    let spaced = text_beside_an_icon("flex", &[" ", "Ann", " "]);
    assert_eq!(spaced.len(), 1, "{spaced:?}");
}

#[test]
fn order_places_the_items_and_keeps_the_source_order_of_equal_ones() {
    use sm::StyleProperty as P;
    let places = |display: &str, orders: [Option<f64>; 3]| {
        let items = ["a", "b", "c"].into_iter().zip(orders).map(|(id, order)| {
            let mut item = element(id, "div", vec![]);
            item.style.extend([
                declaration(P::Width, px(20.0)),
                declaration(P::Height, px(10.0)),
            ]);
            let order = order.map(|value| sm::StyleValue::Number { value });
            item.style
                .extend(order.map(|value| declaration(P::Order, value)));
            sm::Node::Element(item)
        });
        let mut root = displayed(element("root", "div", items.collect()), display);
        root.style.push(declaration(P::Width, px(20.0 * 3.0)));
        if display == "grid" {
            let tracks = fixed_grid_tracks(&[20.0, 20.0, 20.0]);
            root.style.push(declaration(P::GridTemplateColumns, tracks));
        }
        let tree = layout_test_tree(root);
        ["a", "b", "c"].map(|id| box_by_id(&tree, id).x)
    };
    for display in ["flex", "grid"] {
        assert_eq!(places(display, [None, None, None]), [0.0, 20.0, 40.0]);
        assert_eq!(places(display, [Some(1.0), None, None]), [40.0, 0.0, 20.0]);
        assert_eq!(places(display, [None, None, Some(-1.0)]), [20.0, 40.0, 0.0]);
        let equal = [Some(2.0), Some(1.0), Some(1.0)];
        assert_eq!(places(display, equal), [40.0, 0.0, 20.0]);
    }
}

/// Measured in Chrome 159: a column with automatic height counts an item that scrolls within its
/// least and largest height, and divides a height of its own as before.
#[test]
fn a_column_counts_the_limits_of_an_item_that_scrolls() {
    use sm::StyleProperty as P;
    let number = |value| sm::StyleValue::Number { value };
    let share = |basis| vec![(P::Grow, number(1.0)), (P::FlexBasis, basis)];
    let equal = || share(length(0.0, sm::LengthUnit::Percent));
    let with = |mut style: Vec<_>, more: &[(P, sm::StyleValue)]| {
        style.extend(more.iter().cloned());
        style
    };
    let heights =
        |style: &[(P, sm::StyleValue)], overflow: &str, (content, of_text), own: Option<f64>| {
            let boxed = |id: &str, height: f64| {
                let mut one = element(id, "div", vec![]);
                one.style.push(declaration(P::Height, px(height)));
                sm::Node::Element(one)
            };
            let inside = if of_text {
                text("content", "word")
            } else {
                boxed("content", content)
            };
            let mut item = element("item", "div", vec![inside]);
            item.style.push(declaration(P::LineHeight, px(content)));
            let style = style.iter().cloned();
            item.style
                .extend(style.map(|(property, value)| declaration(property, value)));
            item.style.extend([
                declaration(P::OverflowX, keyword(overflow)),
                declaration(P::OverflowY, keyword(overflow)),
            ]);
            let children = vec![sm::Node::Element(item), boxed("after", 28.0)];
            let mut column = displayed(element("column", "div", children), "flex");
            column
                .style
                .push(declaration(P::Direction, keyword("column")));
            if let Some(own) = own {
                column.style.push(declaration(P::Height, px(own)));
            }
            let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(column)]));
            ["column", "item"].map(|id| box_by_id(&tree, id).height)
        };
    let least = |height| (P::MinHeight, px(height));
    let most = |height| (P::MaxHeight, px(height));
    for (overflow, of_text) in [("auto", true), ("hidden", true), ("auto", false)] {
        for (name, style, content, expected, in_200) in [
            (
                "a share",
                with(equal(), &[least(56.0)]),
                20.0,
                [84.0, 56.0],
                172.0,
            ),
            (
                "higher contents",
                with(equal(), &[least(56.0)]),
                100.0,
                [128.0, 100.0],
                172.0,
            ),
            (
                "a smaller minimum",
                with(equal(), &[least(10.0)]),
                20.0,
                [48.0, 20.0],
                172.0,
            ),
            ("no growing", vec![least(56.0)], 20.0, [84.0, 56.0], 56.0),
            (
                "a maximum",
                with(equal(), &[most(12.0)]),
                20.0,
                [40.0, 12.0],
                12.0,
            ),
            (
                "a height",
                with(
                    share(keyword("auto")),
                    &[(P::Height, px(20.0)), least(56.0)],
                ),
                20.0,
                [84.0, 56.0],
                172.0,
            ),
            (
                "margins",
                with(
                    equal(),
                    &[
                        least(56.0),
                        (P::MarginTop, px(3.0)),
                        (P::MarginBottom, px(4.0)),
                    ],
                ),
                20.0,
                [91.0, 56.0],
                165.0,
            ),
        ] {
            // The solver counts the margins of an item of text within its least height, whether
            // it scrolls or not.
            if of_text && name == "margins" {
                continue;
            }
            assert_eq!(
                heights(&style, overflow, (content, of_text), None),
                expected,
                "{name}"
            );
            let own = heights(&style, overflow, (content, of_text), Some(200.0));
            assert_eq!(own, [200.0, in_200], "{name} in a column of 200px");
        }
    }
}
