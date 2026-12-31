//! A sticky or fixed box whose position or inset is not proven (#1017). It is laid out by what
//! is known, in the flow or out of it, and names the open value, also on a scrolled page. A box
//! that is laid out as if everything were known would look like a proven one.
use super::*;
use crate::engine::{ScrollPosition, layout_model_at_page_scroll, scrolled};
use sm::StyleProperty as P;

fn block(id: &str, height: f64, style: Vec<(P, sm::StyleValue)>) -> sm::Node {
    let mut element = element(id, "div", vec![]);
    element.style.push(declaration(P::Height, px(height)));
    element.style.extend(
        style
            .into_iter()
            .map(|(name, value)| declaration(name, value)),
    );
    sm::Node::Element(element)
}

fn open() -> sm::StyleValue {
    sm::StyleValue::Unresolved {
        text: "var(--place)".into(),
        reason: "the winning rule is not proven".into(),
        refinement: None,
    }
}

/// A box of 40px with this style between 100px and 900px of page: its top in the viewport, the
/// top of the box after it, and what it names as open.
fn placed(position: sm::StyleValue, top: sm::StyleValue, y: f64) -> (f64, f64, Vec<String>) {
    let root = element(
        "root",
        "div",
        vec![
            block("before", 100.0, vec![]),
            block("target", 40.0, vec![(P::Position, position), (P::Top, top)]),
            block("after", 900.0, vec![]),
        ],
    );
    let input = LayoutInput {
        component: "component".to_owned(),
        width: 500.0,
        height: 500.0,
        root_font_size: Some(16.0),
        font_scale: None,
        zoom: None,
        color_scheme: None,
    };
    let mut measurer = DeterministicTextMeasurer::default();
    let page = ScrollPosition { x: 0.0, y };
    let (mut tree, _) = layout_model_at_page_scroll(&test_model(root), &input, &mut measurer, page)
        .expect("layout");
    tree.root = scrolled(&tree.root);
    let target = box_by_id(&tree, "target");
    let named = target.unresolved.clone();
    (target.y, box_by_id(&tree, "after").y, named)
}

const SCROLLS: [f64; 2] = [0.0, 300.0];

#[test]
fn a_box_of_unknown_position_stays_in_the_flow_and_says_so() {
    // The rule may have said sticky or fixed: with a known inset either would leave this place.
    for y in SCROLLS {
        let (top, after, named) = placed(open(), px(0.0), y);
        assert_eq!((top, after), (100.0 - y, 140.0 - y), "scrolled by {y}");
        assert_eq!(named, ["position: the winning rule is not proven"]);
    }
}

#[test]
fn a_sticky_box_of_unknown_inset_does_not_stick_and_says_so() {
    for y in SCROLLS {
        let (top, after, named) = placed(keyword("sticky"), open(), y);
        assert_eq!((top, after), (100.0 - y, 140.0 - y), "scrolled by {y}");
        assert_eq!(named, ["top: the winning rule is not proven"]);
    }
    // The same box sticks once the inset is known, and has nothing to say.
    assert_eq!(
        placed(keyword("sticky"), px(0.0), 300.0),
        (0.0, -160.0, vec![])
    );
}

#[test]
fn a_fixed_box_of_unknown_inset_stays_out_of_the_flow_and_says_so() {
    for y in SCROLLS {
        let (top, after, named) = placed(keyword("fixed"), open(), y);
        // It keeps the place it has on the page at rest, and nothing makes room for it.
        assert_eq!((top, after), (100.0, 100.0 - y), "scrolled by {y}");
        assert_eq!(named, ["top: the winning rule is not proven"]);
    }
    assert_eq!(
        placed(keyword("fixed"), px(0.0), 300.0),
        (0.0, -200.0, vec![])
    );
}
