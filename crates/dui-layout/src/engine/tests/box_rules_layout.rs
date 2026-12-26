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
fn shares_are_rounded_down_and_leave_the_rest_free() {
    let widths = |rounding: &str| {
        let item = |id: &str| styled(id, &[(P::Grow, number(1.0))], vec![]);
        let bar = [
            (P::Display, keyword("flex")),
            (P::Width, px(320.0)),
            (P::FlexShareRounding, keyword(rounding)),
        ];
        let items = vec![item("a"), item("b"), item("c")];
        let tree = page("column", None, vec![styled("bar", &bar, items)]);
        ["b", "c"].map(|id| (box_by_id(&tree, id).x, box_by_id(&tree, id).width))
    };
    assert_eq!(widths("device-pixel"), [(106.0, 106.0), (212.0, 106.0)]);
    assert!(widths("none")[1].0 > 213.0);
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

/// Labels of 10px and 30px in a container with these styles.
fn labels(container: &[(P, sm::StyleValue)]) -> BoxTree {
    let label = |id: &str, size: f64| {
        styled(
            id,
            &[(P::FontSize, px(size))],
            vec![text(&format!("{id}-text"), "a")],
        )
    };
    let mut root = element(
        "root",
        "div",
        vec![label("small", 10.0), label("large", 30.0)],
    );
    for (property, value) in container {
        root.style.push(declaration(*property, value.clone()));
    }
    layout_test_tree(root)
}

#[test]
fn texts_of_different_sizes_stand_on_one_baseline() {
    for display in ["flex", "grid"] {
        let mut container = vec![
            (P::Display, keyword(display)),
            (P::AlignItems, keyword("baseline")),
        ];
        if display == "grid" {
            container.push((P::GridAutoFlow, keyword("column")));
        }
        let tree = labels(&container);
        assert!(
            close(baseline(&tree, "small"), baseline(&tree, "large")),
            "{display}"
        );
        assert_eq!(box_by_id(&tree, "large").y, 0.0);
        let (small, root) = (box_by_id(&tree, "small"), box_by_id(&tree, "root"));
        assert!(small.y > 0.0 && small.y + small.height < root.height);
    }
}

#[test]
fn whole_points_put_the_baseline_on_the_rounded_ascents() {
    let row = [
        (P::Display, keyword("flex")),
        (P::AlignItems, keyword("baseline")),
        (P::PixelSnapping, keyword("text-point")),
    ];
    let plain = labels(&row[..2]);
    let own = |id: &str| baseline(&plain, id) - box_by_id(&plain, id).y;
    let line = own("small").ceil().max(own("large").ceil());
    let tree = labels(&row);
    for id in ["small", "large"] {
        assert!(
            close(box_by_id(&tree, id).y, line - own(id).floor()),
            "{id}"
        );
    }
}

#[test]
fn explicit_leaf_baselines_align_directly_and_through_a_selected_child() {
    let marker = |id: &str, distance| {
        styled(
            id,
            &[
                (P::Width, px(26.0)),
                (P::Height, px(22.0)),
                (P::FirstBaselineOffset, px(distance)),
            ],
            vec![],
        )
    };
    for (index, expected) in [(0.0, [0.0, 10.0]), (1.0, [14.0, 0.0])] {
        let column = styled(
            "column",
            &[
                (P::Display, keyword("flex")),
                (P::Direction, keyword("column")),
                (P::BaselineChild, number(index)),
                (P::Height, px(54.0)),
            ],
            vec![marker("a", 6.0), marker("b", 8.0)],
        );
        let mut root = element("root", "div", vec![marker("side", 16.0), column]);
        root.style = vec![
            declaration(P::Display, keyword("flex")),
            declaration(P::Direction, keyword("row")),
            declaration(P::AlignItems, keyword("baseline")),
        ];
        let tree = layout_test_tree(root);
        assert_eq!(
            ["side", "column"].map(|id| box_by_id(&tree, id).y),
            expected
        );
        for id in ["a", "b", "side"] {
            assert!(box_by_id(&tree, id).unresolved.is_empty());
        }
    }
}
