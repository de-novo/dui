//! `wheelCurvature` and `lensMagnification` on a 200×100 wheel of 20px rows, against the
//! cylinder of Flutter's `ListWheelScrollView`: diameter = ratio × viewport height, a row at
//! the viewport's edge turned by asin(1 / ratio), perspective 0.003 seen from the center.
use super::*;
use sm::StyleProperty as P;

fn wheel(rows: usize, padding_top: f64, style: Vec<(P, sm::StyleValue)>) -> BoxTree {
    wheel_of(20.0, rows, padding_top, style)
}

fn wheel_of(
    height: f64,
    rows: usize,
    padding_top: f64,
    style: Vec<(P, sm::StyleValue)>,
) -> BoxTree {
    let children = (0..rows)
        .map(|index| {
            let mut row = element(&format!("r{index}"), "div", Vec::new());
            row.style = vec![declaration(P::Height, px(height))];
            sm::Node::Element(row)
        })
        .collect();
    let mut wheel = element("w", "div", children);
    wheel.style = vec![
        declaration(P::Width, px(200.0)),
        declaration(P::Height, px(100.0)),
        declaration(P::OverflowY, keyword("scroll")),
        declaration(P::PaddingTop, px(padding_top)),
        declaration(P::BoxSizing, keyword("border-box")),
    ];
    wheel.style.extend(
        style
            .into_iter()
            .map(|(property, value)| declaration(property, value)),
    );
    layout_test_tree(element("root", "div", vec![sm::Node::Element(wheel)]))
}

fn number(value: f64) -> sm::StyleValue {
    sm::StyleValue::Number { value }
}

/// Where a layout point of a box is painted.
fn painted(tree: &BoxTree, id: &str, x: f64, y: f64) -> (f64, f64) {
    let node = box_by_id(tree, id);
    let page = node.transform.as_ref().expect("transform").page;
    let (x, y) = crate::transform::map_point(&page, x, y).expect("point");
    ((x * 1000.0).round() / 1000.0, (y * 1000.0).round() / 1000.0)
}

/// The center of a row `s` from the center of the wheel, turned by `s / 50` of `at_edge` and
/// seen from 1 / 0.003 px.
fn on_cylinder(s: f64, radius: f64, at_edge: f64) -> f64 {
    let angle = s / 50.0 * at_edge;
    let w = 1.0 + 0.003 * radius * (1.0 - angle.cos());
    let y = 50.0 + radius * angle.sin() / w;
    (y * 1000.0).round() / 1000.0
}

#[test]
fn rows_are_wrapped_around_the_cylinder() {
    let tree = wheel(10, 0.0, vec![(P::WheelCurvature, number(2.0))]);
    // The row at the center is where it was laid out.
    assert_eq!(painted(&tree, "r2", 100.0, 50.0), (100.0, 50.0));
    // The cylinder is twice as thick as the viewport is high: its edge turns by 30 degrees.
    let edge = 0.5_f64.asin();
    assert_eq!(
        painted(&tree, "r3", 100.0, 70.0),
        (100.0, on_cylinder(20.0, 100.0, edge))
    );
    assert_eq!(
        painted(&tree, "r0", 100.0, 10.0),
        (100.0, on_cylinder(-40.0, 100.0, edge))
    );
    // Its edges come closer together as it turns away.
    let (_, top) = painted(&tree, "r4", 100.0, 80.0);
    let (_, bottom) = painted(&tree, "r4", 100.0, 100.0);
    assert!(bottom - top < 20.0 * (0.8 * edge).cos() + 0.01);
    // Rows away from the center are drawn narrower, seen farther away.
    let (left, _) = painted(&tree, "r4", 0.0, 90.0);
    assert!(left > 0.0);
    // A projected row holds its positioned descendants, as a transformed box does.
    assert!(box_by_id(&tree, "r4").contains_positioned.fixed);
}

#[test]
fn rows_past_a_quarter_turn_are_not_drawn() {
    // The edge of the viewport is where the cylinder turns away: 50px from the center.
    let tree = wheel(10, 0.0, vec![(P::WheelCurvature, number(1.0))]);
    assert!(!box_by_id(&tree, "r4").placement_hidden);
    assert!(box_by_id(&tree, "r5").placement_hidden);
    // A compacter wheel shows more of them.
    let compact = [
        (P::WheelCurvature, number(1.0)),
        (P::WheelCompactness, number(1.5)),
    ];
    let tree = wheel(10, 0.0, compact.to_vec());
    assert!(!box_by_id(&tree, "r5").placement_hidden);
    assert!(box_by_id(&tree, "r6").placement_hidden);
}

#[test]
fn the_rows_of_the_flutter_date_picker_are_where_its_picture_has_them() {
    // CupertinoDatePicker, 216px high with rows of 32px: ratio 1.07, squeeze 1.25. The
    // middles of the rows below the chosen one are measured to half a pixel.
    let style = [
        (P::Height, px(216.0)),
        (P::WheelCurvature, number(1.07)),
        (P::WheelCompactness, number(1.25)),
    ];
    let tree = wheel_of(32.0, 5, 92.0, style.to_vec());
    for (row, distance) in [("r1", 32.5), ("r2", 59.5), ("r3", 78.0), ("r4", 87.5)] {
        let (_, y) = painted(&tree, row, 100.0, box_by_id(&tree, row).y + 16.0);
        assert!((y - 108.0 - distance).abs() <= 0.5, "{row}: {y}");
    }
}

#[test]
fn a_wheel_seen_from_its_side_leans_towards_it() {
    let bent = |more: Vec<(P, sm::StyleValue)>| {
        let mut style = vec![(P::WheelCurvature, number(2.0))];
        style.extend(more);
        wheel(5, 0.0, style)
    };
    // Seen from 0.3 of 200px after the center, x = 160 stays and the start comes closer.
    let tree = bent(vec![
        (P::WheelOffAxis, number(-0.3)),
        (P::LensMagnification, number(1.5)),
    ]);
    assert_eq!(painted(&tree, "r4", 160.0, 90.0).0, 160.0);
    assert!(painted(&tree, "r4", 0.0, 90.0).0 > 0.0);
    // The lens enlarges around the same line.
    assert_eq!(painted(&tree, "r2", 100.0, 50.0), (70.0, 50.0));
    // From farther away the rows shrink less.
    let left = |tree: &BoxTree| painted(tree, "r4", 0.0, 90.0).0;
    let far = bent(vec![(P::WheelPerspective, number(0.001))]);
    assert!(left(&far) < left(&bent(Vec::new())));
}

#[test]
fn the_lens_enlarges_the_centered_row() {
    let tree = wheel(5, 0.0, vec![(P::LensMagnification, number(1.5))]);
    assert_eq!(painted(&tree, "r2", 0.0, 40.0), (-50.0, 35.0));
    assert!(box_by_id(&tree, "r1").transform.is_none());
    assert!(box_by_id(&tree, "w").unresolved.is_empty());
    // Rows 10px off the center put the lens across two rows.
    let tree = wheel(5, 10.0, vec![(P::LensMagnification, number(1.5))]);
    assert!(
        box_by_id(&tree, "w")
            .unresolved
            .contains(&crate::wheel::LENS_ACROSS_ROWS.to_owned())
    );
}

#[test]
fn a_lens_without_rows_is_reported() {
    let tree = wheel(0, 0.0, vec![(P::LensMagnification, number(2.0))]);
    assert!(
        box_by_id(&tree, "w")
            .unresolved
            .contains(&crate::wheel::LENS_WITHOUT_ROWS.to_owned())
    );
}

/// Flutter's `FixedExtentScrollController(initialItem: 5)`: the row in the middle is flat, and
/// its neighbours bend away from it alike.
#[test]
fn a_scrolled_wheel_bends_around_its_own_middle() {
    let mut style = vec![(P::WheelCurvature, number(2.0))];
    style.push((P::InitialScrollPosition, keyword("start center")));
    let tree = wheel(11, 0.0, style);
    // Half of what goes past the viewport, 60, is scrolled away. The layout keeps the rows
    // where they stood before that, and so does the point a row's own transform answers.
    let scrolled = 60.0;
    let edge = 0.5_f64.asin();
    assert_eq!(
        painted(&tree, "r5", 100.0, 50.0 + scrolled),
        (100.0, 50.0 + scrolled)
    );
    for (row, s) in [("r7", 40.0), ("r3", -40.0)] {
        let (_, y) = painted(&tree, row, 100.0, 50.0 + s + scrolled);
        assert!((y - scrolled - on_cylinder(s, 100.0, edge)).abs() < 0.001);
    }
    // A flat list of this size has room for five rows, and the wheel shows no more.
    for (row, hidden) in [("r2", true), ("r3", false), ("r7", false), ("r8", true)] {
        assert_eq!(box_by_id(&tree, row).placement_hidden, hidden, "{row}");
    }
}
