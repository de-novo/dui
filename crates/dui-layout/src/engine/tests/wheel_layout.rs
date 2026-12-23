//! `wheelCurvature` and `lensMagnification` on a 200×100 wheel of 20px rows, against the
//! cylinder Flutter's `ListWheelScrollView` documents: diameter = ratio × viewport height,
//! rows keep their size along the surface, perspective 0.003 seen from the viewport center.
use super::*;
use sm::StyleProperty as P;

fn wheel(rows: usize, padding_top: f64, style: Vec<(P, sm::StyleValue)>) -> BoxTree {
    let children = (0..rows)
        .map(|index| {
            let mut row = element(&format!("r{index}"), "div", Vec::new());
            row.style = vec![declaration(P::Height, px(20.0))];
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

/// The center of a row turned by `s / radius`, seen from 1 / 0.003 px.
fn on_cylinder(s: f64, radius: f64) -> f64 {
    let angle = s / radius;
    let w = 1.0 + 0.003 * radius * (1.0 - angle.cos());
    let y = 50.0 + radius * angle.sin() / w;
    (y * 1000.0).round() / 1000.0
}

#[test]
fn rows_are_wrapped_around_the_cylinder() {
    let tree = wheel(10, 0.0, vec![(P::WheelCurvature, number(2.0))]);
    // The row at the center is where it was laid out.
    assert_eq!(painted(&tree, "r2", 100.0, 50.0), (100.0, 50.0));
    // A row 20px below the center turns by 0.2 rad on a radius of 100.
    assert_eq!(
        painted(&tree, "r3", 100.0, 70.0),
        (100.0, on_cylinder(20.0, 100.0))
    );
    assert_eq!(
        painted(&tree, "r0", 100.0, 10.0),
        (100.0, on_cylinder(-40.0, 100.0))
    );
    // Its edges come closer together as it turns away.
    let (_, top) = painted(&tree, "r4", 100.0, 80.0);
    let (_, bottom) = painted(&tree, "r4", 100.0, 100.0);
    assert!(bottom - top < 20.0 * (0.4_f64).cos() + 0.01);
    // Rows away from the center are drawn narrower, seen farther away.
    let (left, _) = painted(&tree, "r4", 0.0, 90.0);
    assert!(left > 0.0);
    // A projected row holds its positioned descendants, as a transformed box does.
    assert!(box_by_id(&tree, "r4").contains_positioned.fixed);
}

#[test]
fn rows_past_a_quarter_turn_are_not_drawn() {
    // A radius of 50: a row more than 50π/2 ≈ 78.5px from the center faces away.
    let tree = wheel(10, 0.0, vec![(P::WheelCurvature, number(1.0))]);
    assert!(!box_by_id(&tree, "r5").placement_hidden);
    assert!(box_by_id(&tree, "r6").placement_hidden);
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
