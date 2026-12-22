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

type Styles = Vec<(P, sm::StyleValue)>;

fn block(id: &str, height: f64, style: Vec<(P, sm::StyleValue)>) -> sm::Element {
    let mut style = style;
    style.push((P::Height, px(height)));
    styled(element(id, "div", Vec::new()), style)
}

/// `.s { width: 200px; height: 100px; overflow: auto; border: 2px solid;
/// scrollbar-width: none }` with more declarations.
fn scroller(id: &str, style: Vec<(P, sm::StyleValue)>, items: Vec<sm::Element>) -> sm::Element {
    let mut all = vec![
        (P::Width, px(200.0)),
        (P::Height, px(100.0)),
        (P::OverflowX, keyword("auto")),
        (P::OverflowY, keyword("auto")),
        (P::BorderWidth, px(2.0)),
        (P::BorderStyle, keyword("solid")),
        (P::ScrollbarWidth, keyword("none")),
    ];
    all.extend(style);
    styled(element(id, "div", children(items)), all)
}

fn target(id: &str, height: f64, mut style: Vec<(P, sm::StyleValue)>) -> sm::Element {
    style.push((P::InitialScrollTarget, keyword("nearest")));
    block(id, height, style)
}

/// Five 60px blocks, the third one the initial target with `style`.
fn five(style: Vec<(P, sm::StyleValue)>) -> Vec<sm::Element> {
    vec![
        block("i1", 60.0, vec![]),
        block("i2", 60.0, vec![]),
        target("t", 60.0, style),
        block("i4", 60.0, vec![]),
        block("i5", 60.0, vec![]),
    ]
}

fn offset_y(tree: &BoxTree, id: &str) -> f64 {
    box_by_id(tree, id)
        .scroll_offset
        .map_or(0.0, |offset| offset.y)
}

#[test]
fn an_initial_target_scrolls_its_container_as_chrome_does() {
    // Chrome 159 `scrollTop` of each container in sc.html and sc2.html.
    let align = |value: &str| (P::ScrollSnapAlign, keyword(value));
    let snap = |value: &str| (P::ScrollSnapType, keyword(value));
    let cases: Vec<(&str, Styles, Vec<sm::Element>, f64)> = vec![
        ("start", vec![], five(vec![]), 120.0),
        ("center", vec![], five(vec![align("center center")]), 100.0),
        ("end", vec![], five(vec![align("end end")]), 80.0),
        (
            "padding",
            vec![(P::ScrollPaddingTop, px(10.0))],
            five(vec![]),
            110.0,
        ),
        // Without snapping the scroll margin of the target does not count.
        (
            "margin",
            vec![],
            five(vec![(P::ScrollMarginTop, px(5.0))]),
            120.0,
        ),
        (
            "snapped-margin",
            vec![snap("y mandatory")],
            five(vec![(P::ScrollMarginTop, px(5.0)), align("start start")]),
            115.0,
        ),
        (
            "end-padding",
            vec![
                (P::ScrollPaddingTop, px(10.0)),
                (P::ScrollPaddingBottom, px(10.0)),
            ],
            five(vec![align("end end")]),
            90.0,
        ),
        (
            "clamped",
            vec![],
            vec![
                block("i1", 60.0, vec![]),
                block("i2", 60.0, vec![]),
                block("i3", 60.0, vec![]),
                target("t", 60.0, vec![]),
            ],
            140.0,
        ),
        (
            "first",
            vec![],
            vec![
                block("i1", 60.0, vec![]),
                target("t", 60.0, vec![]),
                target("t2", 60.0, vec![]),
                block("i4", 60.0, vec![]),
                block("i5", 60.0, vec![]),
            ],
            60.0,
        ),
        (
            "mandatory",
            vec![snap("y mandatory")],
            vec![
                block("i1", 30.0, vec![]),
                block("i2", 60.0, vec![align("start start")]),
                block("i3", 60.0, vec![]),
            ],
            30.0,
        ),
        (
            "near",
            vec![snap("y proximity")],
            vec![
                block("i1", 33.0, vec![]),
                block("i2", 60.0, vec![align("start start")]),
                block("i3", 60.0, vec![]),
            ],
            33.0,
        ),
        (
            "far",
            vec![snap("y proximity")],
            vec![
                block("i1", 34.0, vec![]),
                block("i2", 60.0, vec![align("start start")]),
                block("i3", 60.0, vec![]),
            ],
            0.0,
        ),
        (
            "none",
            vec![],
            vec![
                block("i1", 60.0, vec![]),
                block("i2", 60.0, vec![(P::InitialScrollTarget, keyword("none"))]),
                block("i3", 60.0, vec![]),
            ],
            0.0,
        ),
    ];
    for (id, style, items, expected) in cases {
        let tree = layout_test_tree(scroller(id, style, items));
        assert_eq!(offset_y(&tree, id), expected, "{id}");
    }
}

#[test]
fn a_nested_or_positioned_target_scrolls_by_its_own_box() {
    // r: 90 and x6: 160 in Chrome 159.
    let nested = scroller(
        "r",
        vec![],
        vec![
            block("i1", 60.0, vec![]),
            styled(
                element(
                    "wrap",
                    "div",
                    children(vec![block("pad", 30.0, vec![]), target("t", 10.0, vec![])]),
                ),
                vec![(P::Height, px(60.0))],
            ),
            block("i3", 60.0, vec![]),
            block("i4", 60.0, vec![]),
        ],
    );
    assert_eq!(offset_y(&layout_test_tree(nested), "r"), 90.0);
    let positioned = scroller(
        "x6",
        vec![],
        vec![
            block("i1", 60.0, vec![]),
            styled(
                element(
                    "rel",
                    "div",
                    children(vec![target(
                        "t",
                        10.0,
                        vec![
                            (P::Position, keyword("absolute")),
                            (P::Top, px(100.0)),
                            (P::Width, px(10.0)),
                        ],
                    )]),
                ),
                vec![(P::Height, px(60.0)), (P::Position, keyword("relative"))],
            ),
            block("i3", 60.0, vec![]),
            block("i4", 60.0, vec![]),
            block("i5", 60.0, vec![]),
        ],
    );
    assert_eq!(offset_y(&layout_test_tree(positioned), "x6"), 160.0);
}

#[test]
fn the_still_frame_moves_content_and_keeps_sticky_boxes_in_view() {
    let sticky = |id: &str, top: f64| {
        block(
            id,
            20.0,
            vec![(P::Position, keyword("sticky")), (P::Top, px(top))],
        )
    };
    // k: the sticky header stays at the top of the scrollport, Chrome 924 - 922 = 2.
    let mut items = vec![sticky("k-st", 0.0)];
    items.extend(five(vec![]));
    let tree = layout_test_tree(scroller("k", vec![], items));
    assert_eq!(offset_y(&tree, "k"), 140.0);
    let frame = scrolled(&tree.root);
    let container = box_by_id_in(&frame, "k");
    assert_eq!(box_by_id_in(&frame, "k-st").y - container.y, 2.0);
    // The target is at the top of the scrollport.
    assert_eq!(box_by_id_in(&frame, "t").y - container.y, 2.0);
    // x8: a sticky box sticks without any scrolling, Chrome 1034 - 1022 = 12.
    let tree = layout_test_tree(scroller(
        "x8",
        vec![],
        vec![
            sticky("x8-st", 10.0),
            block("i1", 60.0, vec![]),
            block("i2", 60.0, vec![]),
        ],
    ));
    let frame = scrolled(&tree.root);
    assert_eq!(
        box_by_id_in(&frame, "x8-st").y - box_by_id_in(&frame, "x8").y,
        12.0
    );
    // x9: the sticky box stops at the end of its 40px containing block,
    // Chrome 1118 - 1136 = -18.
    let tree = layout_test_tree(scroller(
        "x9",
        vec![],
        vec![
            block("i1", 60.0, vec![]),
            styled(
                element("wrap", "div", children(vec![sticky("x9-st", 5.0)])),
                vec![(P::Height, px(40.0))],
            ),
            target("t", 60.0, vec![]),
            block("i4", 60.0, vec![]),
            block("i5", 60.0, vec![]),
        ],
    ));
    assert_eq!(offset_y(&tree, "x9"), 100.0);
    let frame = scrolled(&tree.root);
    assert_eq!(
        box_by_id_in(&frame, "x9-st").y - box_by_id_in(&frame, "x9").y,
        -18.0
    );
}

fn box_by_id_in<'n>(node: &'n BoxNode, id: &str) -> &'n BoxNode {
    fn find<'n>(node: &'n BoxNode, id: &str) -> Option<&'n BoxNode> {
        if node.id == id {
            return Some(node);
        }
        node.children.iter().find_map(|child| find(child, id))
    }
    find(node, id).unwrap_or_else(|| panic!("no box {id}"))
}
