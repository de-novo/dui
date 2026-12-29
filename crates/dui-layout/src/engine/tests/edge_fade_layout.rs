//! Android fading edges (`scrollEdgeEffect: soft`): `ViewConfiguration.FADING_EDGE_LENGTH`
//! is 12 dp, at most half the faded side, and each edge fades by the part of that length
//! left to scroll
//! (https://android.googlesource.com/platform/frameworks/base/+/refs/heads/main/core/java/android/view/ViewConfiguration.java,
//! https://android.googlesource.com/platform/frameworks/base/+/refs/heads/main/core/java/android/widget/ScrollView.java
//! `getBottomFadingEdgeStrength`).
use super::*;
use sm::StyleProperty as P;

fn scroller(content: (f64, f64), style: Vec<(P, sm::StyleValue)>) -> BoxNode {
    let mut inner = element("content", "div", Vec::new());
    inner.style = vec![
        declaration(P::Width, px(content.0)),
        declaration(P::Height, px(content.1)),
    ];
    let mut scroller = element("s", "div", vec![sm::Node::Element(inner)]);
    scroller.style = vec![
        declaration(P::Width, px(100.0)),
        declaration(P::Height, px(100.0)),
        declaration(P::OverflowX, keyword("hidden")),
        declaration(P::OverflowY, keyword("hidden")),
    ];
    scroller.style.extend(
        style
            .into_iter()
            .map(|(property, value)| declaration(property, value)),
    );
    let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(scroller)]));
    box_by_id(&tree, "s").clone()
}

#[test]
fn soft_edges_fade_toward_the_overflow_by_the_length_left_to_scroll() {
    let soft = || vec![(P::ScrollEdgeEffect, keyword("soft"))];
    // 200px of content in a 100px box: the bottom fades over the full 12px, the top, at
    // the start, not at all.
    let fade = scroller((100.0, 200.0), soft()).edge_fade.expect("fade");
    assert_eq!(
        (fade.top, fade.bottom, fade.left, fade.right),
        (0.0, 12.0, 0.0, 0.0)
    );
    assert_eq!((fade.area.width, fade.area.height), (100.0, 100.0));
    // 6px left to scroll is half the length: the fade is half as long.
    let fade = scroller((100.0, 106.0), soft()).edge_fade.expect("fade");
    assert_eq!(fade.bottom, 6.0);
    // A fade of one pixel or less is not drawn; content that fits draws none.
    assert_eq!(scroller((100.0, 101.0), soft()).edge_fade, None);
    assert_eq!(scroller((100.0, 100.0), soft()).edge_fade, None);
    // A set length is kept up to half the side.
    let mut long = soft();
    long.push((P::ScrollEdgeEffectLength, px(80.0)));
    let fade = scroller((300.0, 100.0), long).edge_fade.expect("fade");
    assert_eq!((fade.right, fade.bottom), (50.0, 0.0));
    assert_eq!(fade.gradients, Some([0., 80., 0., 0.]));
    assert_eq!(scroller((100.0, 200.0), Vec::new()).edge_fade, None);
}

#[test]
fn a_hard_edge_effect_is_reported() {
    let node = scroller((100.0, 200.0), vec![(P::ScrollEdgeEffect, keyword("hard"))]);
    assert_eq!(node.edge_fade, None);
    assert!(
        node.unresolved
            .iter()
            .any(|reason| reason.starts_with("scrollEdgeEffect: hard")),
        "{node:#?}"
    );
}

#[test]
fn optional_edge_fade_round_trips_without_changing_its_wire_shape() {
    use serde_json::{from_value, json, to_value};

    let soft = (P::ScrollEdgeEffect, keyword("soft"));
    let mut expected = json!({
        "area": {"x": 0.0, "y": 0.0, "width": 100.0, "height": 100.0},
        "top": 0.0, "right": 12.0, "bottom": 0.0, "left": 0.0
    });
    let ordinary = expected.clone();
    expected["right"] = json!(50.0);
    expected["gradients"] = json!([0.0, 80.0, 0.0, 0.0]);
    for (style, fade) in [
        (vec![], None),
        (vec![soft.clone()], Some(ordinary)),
        (
            vec![soft, (P::ScrollEdgeEffectLength, px(80.0))],
            Some(expected),
        ),
    ] {
        let node = scroller((300.0, 100.0), style);
        let wire = to_value(&node).expect("serialize scroller");
        assert_eq!(wire.get("edgeFade"), fade.as_ref());
        let decoded: BoxNode = from_value(wire.clone()).expect("read scroller");
        assert_eq!(decoded.edge_fade, node.edge_fade);
        assert_eq!(to_value(decoded).expect("serialize again"), wire);
    }
}
