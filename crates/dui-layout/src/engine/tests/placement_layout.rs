//! Containing blocks, scroll offsets and anchored boxes measured in Chrome 159.
use super::*;
use sm::StyleProperty as P;

fn styled(mut element: sm::Element, style: Vec<(P, sm::StyleValue)>) -> sm::Element {
    element.style.extend(
        style
            .into_iter()
            .map(|(property, value)| declaration(property, value)),
    );
    element
}

fn children(elements: Vec<sm::Element>) -> Vec<sm::Node> {
    elements.into_iter().map(sm::Node::Element).collect()
}

/// `.p { margin: 20px; width: 200px; height: 100px; padding: 10px; border: 3px solid }`
/// with one more declaration, holding `.f { position: fixed; left: 5px; top: 7px;
/// width: 50%; height: 10px }`.
fn holder(id: &str, property: P, value: sm::StyleValue, child: sm::Element) -> sm::Element {
    styled(
        element(id, "div", children(vec![child])),
        vec![
            (P::MarginTop, px(20.0)),
            (P::MarginBottom, px(20.0)),
            (P::MarginStart, px(20.0)),
            (P::MarginEnd, px(20.0)),
            (P::Width, px(200.0)),
            (P::Height, px(100.0)),
            (P::PaddingTop, px(10.0)),
            (P::PaddingBottom, px(10.0)),
            (P::PaddingStart, px(10.0)),
            (P::PaddingEnd, px(10.0)),
            (P::BorderWidth, px(3.0)),
            (P::BorderStyle, keyword("solid")),
            (property, value),
        ],
    )
}

fn fixed(id: &str) -> sm::Element {
    styled(
        element(id, "div", Vec::new()),
        vec![
            (P::Position, keyword("fixed")),
            (P::Left, px(5.0)),
            (P::Top, px(7.0)),
            (P::Width, length(50.0, sm::LengthUnit::Percent)),
            (P::Height, px(10.0)),
        ],
    )
}

#[test]
fn a_box_that_contains_fixed_boxes_places_them_in_its_padding_box() {
    // Chrome 159, 800px viewport, the holders inside `<div style="padding: 1px">`:
    // wt 29 31 110 10, cp 29 177 110 10, cv 29 323 110 10, fb 29 469 110 10, and the
    // size-contained `cs` escapes to the viewport at 5 7 (50% of the viewport wide).
    let cases = [
        ("wt", P::WillChange, keyword("transform")),
        ("cp", P::Containment, keyword("paint")),
        ("cv", P::ContentVisibility, keyword("auto")),
        (
            "fb",
            P::Filter,
            sm::StyleValue::Filters {
                operations: vec![sm::FilterOperation::Blur {
                    radius: sm::Length {
                        value: 0.0,
                        unit: sm::LengthUnit::Px,
                    },
                }],
            },
        ),
        ("cs", P::Containment, keyword("size")),
    ];
    let holders = cases
        .iter()
        .map(|(id, property, value)| {
            holder(&format!("{id}-holder"), *property, value.clone(), fixed(id))
        })
        .collect();
    let root = styled(
        element("root", "div", children(holders)),
        vec![
            (P::PaddingTop, px(1.0)),
            (P::PaddingBottom, px(1.0)),
            (P::PaddingStart, px(1.0)),
            (P::PaddingEnd, px(1.0)),
        ],
    );
    let tree = layout_test_tree(root);
    for (index, (id, _, _)) in cases[..4].iter().enumerate() {
        let node = box_by_id(&tree, id);
        let y = 31.0 + 146.0 * index as f64;
        assert_eq!(
            (node.x, node.y, node.width, node.height),
            (29.0, y, 110.0, 10.0),
            "{id}"
        );
        assert!(
            box_by_id(&tree, &format!("{id}-holder"))
                .contains_positioned
                .fixed
        );
    }
    let escaped = box_by_id(&tree, "cs");
    // The test viewport is 500px wide.
    assert_eq!((escaped.x, escaped.y, escaped.width), (5.0, 7.0, 250.0));
    assert!(box_by_id(&tree, "cs-holder").contains_positioned.is_none());
}

#[test]
fn a_fixed_box_behind_a_relative_box_stays_unresolved() {
    // Chrome places the fixed box against the transformed holder and ignores the relative
    // box between them. Taffy would place it against the relative box, so it is reported.
    let relative = styled(
        element("relative", "div", children(vec![fixed("inner")])),
        vec![
            (P::Position, keyword("relative")),
            (P::MarginStart, px(30.0)),
        ],
    );
    let root = holder("outer", P::WillChange, keyword("transform"), relative);
    let tree = layout_test_tree(root);
    assert!(
        box_by_id(&tree, "inner")
            .unresolved
            .iter()
            .any(|entry| entry == fixed::FIXED_BEHIND_ABSOLUTE)
    );
}
