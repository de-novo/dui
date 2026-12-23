//! The boxes of shapes inside vector graphics.

use super::*;

#[test]
fn svg_child_boxes_use_view_box_scaled_shape_geometry() {
    fn literal(value: &str) -> sm::Expr {
        sm::Expr::Literal {
            value: serde_json::Value::String(value.to_owned()),
        }
    }
    let mut circle = element("circle", "circle", Vec::new());
    circle.props.insert("cx".to_owned(), literal("12"));
    circle.props.insert("cy".to_owned(), literal("12"));
    circle.props.insert("r".to_owned(), literal("8.75"));
    let mut svg = element("svg", "svg", vec![sm::Node::Element(circle)]);
    svg.props.insert("viewBox".to_owned(), literal("0 0 24 24"));
    svg.style
        .push(declaration(sm::StyleProperty::Display, keyword("block")));
    svg.style
        .push(declaration(sm::StyleProperty::Width, px(22.0)));
    svg.style
        .push(declaration(sm::StyleProperty::Height, px(22.0)));
    let root = element("root", "main", vec![sm::Node::Element(svg)]);
    let tree = layout_test_tree(root);
    let circle_box = box_by_id(&tree, "circle");
    let scale = 22.0 / 24.0;
    assert!((circle_box.x - (12.0 - 8.75) * scale).abs() < 0.001);
    assert!((circle_box.y - (12.0 - 8.75) * scale).abs() < 0.001);
    assert!((circle_box.width - 17.5 * scale).abs() < 0.001);
    assert!((circle_box.height - 17.5 * scale).abs() < 0.001);
}
