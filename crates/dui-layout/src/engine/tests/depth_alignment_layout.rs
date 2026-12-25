//! `depthAlignment`, after SwiftUI `DepthAlignment`: in a container as deep as its deepest
//! child, `front` moves a box forward to the container's front and `back` to its back.
use super::*;
use sm::StyleProperty as P;

fn child(id: &str, style: Vec<(P, sm::StyleValue)>) -> sm::Node {
    let mut node = element(id, "div", Vec::new());
    node.style = vec![
        declaration(P::Width, px(50.0)),
        declaration(P::Height, px(50.0)),
    ];
    node.style.extend(
        style
            .into_iter()
            .map(|(property, value)| declaration(property, value)),
    );
    sm::Node::Element(node)
}

fn raised(z: f64) -> (P, sm::StyleValue) {
    let length = |value| sm::Length {
        value,
        unit: sm::LengthUnit::Px,
    };
    (
        P::Transform,
        sm::StyleValue::Transforms {
            operations: vec![sm::TransformOperation::Translate(sm::TranslateOperation {
                translate: sm::TranslateAxes {
                    x: length(0.0),
                    y: length(0.0),
                    z: Some(length(z)),
                },
            })],
        },
    )
}

fn depth(children: Vec<sm::Node>) -> BoxTree {
    let mut stack = element("stack", "div", children);
    stack.style = vec![declaration(P::PerspectiveDistance, px(200.0))];
    layout_test_tree(element("root", "div", vec![sm::Node::Element(stack)]))
}

fn shift(tree: &BoxTree, id: &str) -> Option<f64> {
    box_by_id(tree, id)
        .placed_transform
        .as_ref()
        .map(|m| m[2][3])
}

#[test]
fn front_and_back_meet_the_container_depth() {
    let tree = depth(vec![
        child("deep", vec![raised(40.0)]),
        child("front", vec![(P::DepthAlignment, keyword("front"))]),
        child(
            "back",
            vec![(P::DepthAlignment, keyword("back")), raised(10.0)],
        ),
        child("center", vec![(P::DepthAlignment, keyword("center"))]),
    ]);
    // The container spans z 0 to 40: the flat box moves forward 40 and the raised one
    // back to 0.
    assert_eq!(shift(&tree, "front"), Some(40.0));
    assert_eq!(shift(&tree, "back"), Some(-10.0));
    assert_eq!(shift(&tree, "center"), None);
    assert_eq!(shift(&tree, "deep"), None);
    // Seen through the container's perspective, the box in front is drawn larger.
    let front = box_by_id(&tree, "front");
    let page = front.transform.as_ref().expect("transform").page;
    let (left, _) = crate::transform::map_point(&page, front.x, front.y).expect("point");
    let (right, _) =
        crate::transform::map_point(&page, front.x + front.width, front.y).expect("point");
    assert!(right - left > 50.0);
}

#[test]
fn flat_children_have_no_depth_to_move_in() {
    let tree = depth(vec![
        child("a", vec![(P::DepthAlignment, keyword("front"))]),
        child("b", Vec::new()),
    ]);
    assert_eq!(shift(&tree, "a"), None);
}
