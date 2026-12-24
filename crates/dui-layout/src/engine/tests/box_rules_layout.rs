//! Sizes in steps, quarter turns and chosen baselines. The numbers of the first two are what
//! Flutter 3 gives the same boxes in a widget test.

use super::*;
use sm::StyleProperty as P;

fn number(value: f64) -> sm::StyleValue {
    sm::StyleValue::Number { value }
}

fn styled(id: &str, styles: &[(P, sm::StyleValue)], children: Vec<sm::Node>) -> sm::Node {
    let styles = styles
        .iter()
        .map(|(property, value)| declaration(*property, value.clone()))
        .collect();
    block(id, styles, children)
}

fn sized(id: &str, width: f64, height: f64) -> sm::Node {
    styled(
        id,
        &[(P::Width, px(width)), (P::Height, px(height))],
        vec![],
    )
}

fn page(direction: &str, height: Option<f64>, children: Vec<sm::Node>) -> BoxTree {
    let mut root = element("root", "div", children);
    for (property, value) in [
        (P::Display, keyword("flex")),
        (P::Direction, keyword(direction)),
        (P::AlignItems, keyword("start")),
        (P::FontSize, px(10.0)),
    ] {
        root.style.push(declaration(property, value));
    }
    if let Some(height) = height {
        root.style.push(declaration(P::Height, px(height)));
    }
    layout_test_tree(root)
}

/// Where a box is drawn: left, top, width and height.
fn drawn(tree: &BoxTree, id: &str) -> [f64; 4] {
    let node = box_by_id(tree, id);
    let Some(transform) = &node.transform else {
        return [node.x, node.y, node.width, node.height];
    };
    let m = transform.page;
    let corners = [
        (0.0, 0.0),
        (node.width, 0.0),
        (0.0, node.height),
        (node.width, node.height),
    ];
    let points = corners.map(|(dx, dy)| {
        let (x, y) = (node.x + dx, node.y + dy);
        (
            m[0][0] * x + m[0][1] * y + m[0][2],
            m[1][0] * x + m[1][1] * y + m[1][2],
        )
    });
    let least = |pick: fn(&(f64, f64)) -> f64| points.iter().map(pick).fold(f64::MAX, f64::min);
    let most = |pick: fn(&(f64, f64)) -> f64| points.iter().map(pick).fold(f64::MIN, f64::max);
    let (left, top) = (least(|p| p.0), least(|p| p.1));
    [left, top, most(|p| p.0) - left, most(|p| p.1) - top].map(|value| value.round())
}

fn turned(turns: f64) -> sm::Node {
    let turn = [(P::LayoutQuarterTurns, number(turns))];
    styled("turned", &turn, vec![sized("inner", 60.0, 20.0)])
}

#[test]
fn a_box_on_its_side_takes_the_room_of_its_turned_sides() {
    for (turns, size) in [
        (1.0, [20.0, 60.0]),
        (2.0, [60.0, 20.0]),
        (3.0, [20.0, 60.0]),
    ] {
        let children = vec![
            sized("a", 10.0, 10.0),
            turned(turns),
            sized("d", 10.0, 10.0),
        ];
        let tree = page("column", None, children);
        assert_eq!(
            drawn(&tree, "turned"),
            [0.0, 10.0, size[0], size[1]],
            "{turns}"
        );
        assert_eq!(box_by_id(&tree, "d").y, 10.0 + size[1], "{turns}");
    }
    let tree = page("row", None, vec![turned(1.0), sized("d", 10.0, 10.0)]);
    assert_eq!(drawn(&tree, "turned"), [0.0, 0.0, 20.0, 60.0]);
    assert_eq!(box_by_id(&tree, "d").x, 20.0);
}

#[test]
fn turned_text_breaks_at_the_height_of_its_parent() {
    // Ten words of 5.2px each with 5.2px between them: 98.8px on one line.
    let words = || {
        let turn = [(P::LayoutQuarterTurns, number(1.0))];
        vec![styled(
            "turned",
            &turn,
            vec![text("copy", "a a a a a a a a a a")],
        )]
    };
    let free = page("column", None, words());
    assert_eq!(box_by_id(&free, "turned").text_lines.len(), 1);
    let low = page("column", Some(60.0), words());
    assert_eq!(box_by_id(&low, "turned").text_lines.len(), 2);
    assert_eq!(drawn(&low, "turned")[3], 60.0);
}

#[test]
fn a_size_in_steps_is_rounded_up() {
    let steps = |width: f64, height: f64| {
        let steps = [(P::WidthStep, px(56.0)), (P::HeightStep, px(40.0))];
        let tree = page(
            "column",
            None,
            vec![styled("box", &steps, vec![sized("inner", width, height)])],
        );
        let node = box_by_id(&tree, "box");
        (node.width, node.height)
    };
    assert_eq!(steps(70.0, 45.0), (112.0, 80.0));
    assert_eq!(steps(112.0, 80.0), (112.0, 80.0));
}

/// A column of two texts of 10px and 30px beside one of 10px, all on one baseline.
fn beside(column: &[(P, sm::StyleValue)], row: &[(P, sm::StyleValue)]) -> BoxTree {
    let label = |id: &str, size: f64| {
        styled(
            id,
            &[(P::FontSize, px(size))],
            vec![text(&format!("{id}-text"), "a")],
        )
    };
    let mut own = vec![
        (P::Display, keyword("flex")),
        (P::Direction, keyword("column")),
    ];
    own.extend_from_slice(column);
    let mut root = element(
        "root",
        "div",
        vec![
            styled(
                "column",
                &own,
                vec![label("small", 10.0), label("large", 30.0)],
            ),
            label("side", 10.0),
        ],
    );
    let mut styles = vec![
        (P::Display, keyword("flex")),
        (P::AlignItems, keyword("baseline")),
    ];
    styles.extend_from_slice(row);
    for (property, value) in styles {
        root.style.push(declaration(property, value));
    }
    layout_test_tree(root)
}

fn baseline(tree: &BoxTree, id: &str) -> f64 {
    let node = box_by_id(tree, id);
    node.y + node.text_lines[0].baseline
}

#[test]
fn a_container_has_the_baseline_of_the_child_it_names() {
    let plain = beside(&[], &[]);
    assert!(close(baseline(&plain, "side"), baseline(&plain, "small")));
    let second = beside(&[(P::BaselineChild, number(1.0))], &[]);
    assert!(close(baseline(&second, "side"), baseline(&second, "large")));
    // The row still fits its children.
    assert_eq!(
        box_by_id(&second, "root").height,
        box_by_id(&second, "column").height
    );
}

#[test]
fn children_on_one_baseline_share_the_free_room() {
    let top = |position: &str| {
        let row = [
            (P::Height, px(100.0)),
            (P::BaselineGroupPosition, keyword(position)),
        ];
        let tree = beside(&[], &row);
        (
            box_by_id(&tree, "column").y,
            box_by_id(&tree, "column").height,
        )
    };
    let (at_top, height) = top("top");
    assert_eq!(at_top, 0.0);
    // The free room is shared in whole pixels.
    assert!(close(top("center").0, ((100.0 - height) / 2.0).floor()));
    assert!(close(top("bottom").0, (100.0 - height).floor()));
}

#[test]
fn a_container_without_a_baseline_stands_in_the_middle() {
    let row = [
        (P::Height, px(100.0)),
        (P::BaselineGroupPosition, keyword("top")),
    ];
    let tree = beside(&[(P::BaselineChild, keyword("none"))], &row);
    let column = box_by_id(&tree, "column");
    assert!(close(column.y, (100.0 - column.height) / 2.0));
    // The other child keeps the baseline of the row to itself.
    assert_eq!(box_by_id(&tree, "side").y, 0.0);
}

/// The rows of GTK 4.24.1 with a box or a grid in them that asks for `GTK_ALIGN_BASELINE_FILL`.
#[test]
fn a_child_on_the_baseline_may_be_as_high_as_its_row() {
    let stretch = |word| (P::BaselineStretch, keyword(word));
    let second = (P::BaselineChild, number(0.0));
    let row = [(P::Height, px(120.0)), (P::PaddingTop, px(0.0))];
    // The label beside the column stands lower than the column's first one.
    let plain = beside(&[second.clone(), (P::PaddingTop, px(4.0))], &row);
    let content = beside(
        &[second.clone(), (P::PaddingTop, px(4.0)), stretch("content")],
        &row,
    );
    let still = beside(&[second, (P::PaddingTop, px(4.0)), stretch("box")], &row);
    for tree in [&content, &still] {
        assert_eq!(box_by_id(tree, "column").y, 0.0);
        assert_eq!(box_by_id(tree, "column").height, 120.0);
        assert!(close(baseline(tree, "side"), baseline(&plain, "side")));
    }
    assert!(close(
        baseline(&content, "small"),
        baseline(&content, "side")
    ));

    // In a row with free room the content of the box stays where it is.
    let middle = [
        (P::Height, px(120.0)),
        (P::BaselineGroupPosition, keyword("center")),
    ];
    let content = beside(&[stretch("content")], &middle);
    assert!(close(
        baseline(&content, "small"),
        baseline(&content, "side")
    ));
    let still = beside(&[stretch("box")], &middle);
    assert!(baseline(&still, "side") > baseline(&still, "small") + 10.0);
    assert_eq!(box_by_id(&still, "small").y, box_by_id(&still, "column").y);
}
