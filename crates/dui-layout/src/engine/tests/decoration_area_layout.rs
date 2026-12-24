//! `decorationArea`: a box paints itself on another rectangle and its layout stays.
use super::*;
use crate::engine::{decoration_area::UNRESOLVED, table::BoxArea};
use sm::StyleProperty as P;

fn area_of(value: serde_json::Value) -> (Option<BoxArea>, Vec<String>, (f64, f64)) {
    let mut child = element("child", "div", Vec::new());
    child.style = vec![declaration(P::Height, px(10.0))];
    let mut view = element("view", "div", vec![sm::Node::Element(child)]);
    view.style = vec![
        declaration(P::Width, px(100.0)),
        declaration(P::Height, px(60.0)),
        declaration(
            P::DecorationArea,
            serde_json::from_value(value).expect("a value"),
        ),
    ];
    let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(view)]));
    let view = box_by_id(&tree, "view");
    let child = box_by_id(&tree, "child");
    (
        view.decoration_area,
        view.unresolved.clone(),
        (child.width, view.height),
    )
}

fn shape(shape: serde_json::Value) -> serde_json::Value {
    serde_json::json!({ "kind": "clipShape", "clips": [{ "shape": shape }] })
}

#[test]
fn a_rectangle_counts_from_the_border_box_and_the_content_keeps_its_layout() {
    let px = |value: f64| serde_json::json!({ "value": value, "unit": "px" });
    let half = serde_json::json!({ "value": 50, "unit": "percent" });
    let inset = serde_json::json!({ "inset": { "top": px(0.0), "right": half, "bottom": px(20.0), "left": px(-5.0) } });
    let (area, unresolved, sizes) = area_of(shape(inset));
    assert_eq!(
        area,
        Some(BoxArea {
            x: -5.0,
            y: 0.0,
            width: 55.0,
            height: 40.0
        })
    );
    assert!(unresolved.is_empty());
    assert_eq!(sizes, (100.0, 60.0));
}

#[test]
fn none_is_the_border_box_and_a_circle_is_no_rectangle() {
    let none = serde_json::json!({ "kind": "keyword", "value": "none" });
    assert_eq!(area_of(none).0, None);
    let circle = serde_json::json!({ "circle": { "radius": { "value": 5, "unit": "px" } } });
    let (area, unresolved, _) = area_of(shape(circle));
    assert_eq!((area, unresolved), (None, vec![UNRESOLVED.to_owned()]));
}
