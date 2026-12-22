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

fn blur_zero() -> sm::StyleValue {
    sm::StyleValue::Filters {
        operations: vec![sm::FilterOperation::Blur {
            radius: sm::Length {
                value: 0.0,
                unit: sm::LengthUnit::Px,
            },
        }],
    }
}

#[test]
fn inline_boxes_hold_positioned_descendants_by_the_inline_rules() {
    // Chrome 159, `<p>a <span ...>x<i abs></i><i fixed></i></span></p>` with
    // `left: 5px; top: 7px` boxes: a relative inline-block clips its 100px absolute child to
    // 40px; on plain spans `filter: blur(0)` holds both boxes at the span (48.34, ...),
    // `position: relative` only the absolute one, and a transform neither (both at 5, 7).
    let positioned = |id: &str, position: &str| {
        styled(
            element(id, "i", Vec::new()),
            vec![
                (P::Position, keyword(position)),
                (P::Left, px(5.0)),
                (P::Top, px(7.0)),
                (P::Width, px(10.0)),
                (P::Height, px(10.0)),
            ],
        )
    };
    let span = |id: &str, style: Styles| {
        let mut nodes = vec![text(&format!("{id}-text"), "x")];
        nodes.extend(children(vec![
            positioned(&format!("{id}-a"), "absolute"),
            positioned(&format!("{id}-f"), "fixed"),
        ]));
        styled(element(id, "span", nodes), style)
    };
    let line = |id: &str, inner: sm::Element| {
        element(
            id,
            "p",
            vec![text(&format!("{id}-text"), "a "), sm::Node::Element(inner)],
        )
    };
    let root = element(
        "root",
        "div",
        children(vec![
            line(
                "p-ib",
                span(
                    "ib",
                    vec![
                        (P::Position, keyword("relative")),
                        (P::Display, keyword("inline-block")),
                        (P::OverflowX, keyword("hidden")),
                        (P::OverflowY, keyword("hidden")),
                        (P::Width, px(40.0)),
                        (P::Height, px(40.0)),
                    ],
                ),
            ),
            line("p-sf", span("sf", vec![(P::Filter, blur_zero())])),
            line(
                "p-st",
                span(
                    "st",
                    vec![(
                        P::Transform,
                        sm::StyleValue::Transforms {
                            operations: vec![sm::TransformOperation::Translate(
                                sm::TranslateOperation {
                                    translate: sm::TranslateAxes {
                                        x: sm::Length {
                                            value: 1.0,
                                            unit: sm::LengthUnit::Px,
                                        },
                                        y: sm::Length {
                                            value: 0.0,
                                            unit: sm::LengthUnit::Px,
                                        },
                                        z: None,
                                    },
                                },
                            )],
                        },
                    )],
                ),
            ),
            line("p-sr", span("sr", vec![(P::Position, keyword("relative"))])),
        ]),
    );
    let tree = layout_test_tree(root);
    let holds = |id: &str| box_by_id(&tree, id).contains_positioned;
    let absolute = crate::containing_block::PositionedContainer {
        absolute: true,
        fixed: false,
    };
    assert_eq!(holds("ib"), absolute);
    assert_eq!(holds("sr"), absolute);
    assert!(holds("st").is_none());
    assert!(holds("sf").absolute && holds("sf").fixed);
    // Layout places them against an inline box only when it is positioned.
    assert!(
        box_by_id(&tree, "sf")
            .unresolved
            .iter()
            .any(|entry| entry == INLINE_FILTER_HOLDS_POSITIONED)
    );
    assert!(
        !box_by_id(&tree, "sr")
            .unresolved
            .iter()
            .any(|entry| entry == INLINE_FILTER_HOLDS_POSITIONED)
    );
}

#[test]
fn a_filter_on_the_root_element_holds_nothing() {
    // Chrome 159, 600px viewport, a 2000px body and `position: fixed; inset: 0`: with
    // `filter: blur(0px)` on html the fixed box stays as tall as the viewport, with it on body
    // it is 2000px tall. The test viewport is 500px tall.
    let page = |on_html: bool| {
        let overlay = styled(
            element("overlay", "div", Vec::new()),
            vec![
                (P::Position, keyword("fixed")),
                (P::Top, px(0.0)),
                (P::Right, px(0.0)),
                (P::Bottom, px(0.0)),
                (P::Left, px(0.0)),
            ],
        );
        let mut body = styled(
            element(
                "body",
                "body",
                children(vec![block("tall", 2000.0, Vec::new()), overlay]),
            ),
            vec![
                (P::MarginTop, px(0.0)),
                (P::MarginBottom, px(0.0)),
                (P::MarginStart, px(0.0)),
                (P::MarginEnd, px(0.0)),
            ],
        );
        let mut html = element("html", "html", Vec::new());
        if on_html {
            html = styled(html, vec![(P::Filter, blur_zero())]);
        } else {
            body = styled(body, vec![(P::Filter, blur_zero())]);
        }
        html.children = children(vec![body]);
        layout_test_tree(html)
    };
    let on_html = page(true);
    assert!(box_by_id(&on_html, "html").contains_positioned.is_none());
    assert_eq!(box_by_id(&on_html, "overlay").height, 500.0);
    assert_eq!(box_by_id(&page(false), "overlay").height, 2000.0);
}

type Styles = Vec<(P, sm::StyleValue)>;
/// x, y, width, height.
type Rect4 = (f64, f64, f64, f64);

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

fn edge(name: Option<&str>, side: &str, fallback: Option<f64>) -> sm::LengthExpressionNode {
    sm::LengthExpressionNode::Anchor {
        size: false,
        name: name.map(str::to_owned),
        side: side.to_owned(),
        fallback: fallback.map(|value| {
            Box::new(sm::LengthExpressionNode::Dimension {
                value,
                unit: sm::LengthUnit::Px,
            })
        }),
    }
}

fn expression(expression: sm::LengthExpressionNode) -> sm::StyleValue {
    sm::StyleValue::LengthExpression { expression }
}

fn at(side: &str) -> sm::StyleValue {
    expression(edge(None, side, None))
}

fn anchor_size(side: &str) -> sm::LengthExpressionNode {
    sm::LengthExpressionNode::Anchor {
        size: true,
        name: None,
        side: side.to_owned(),
        fallback: None,
    }
}

/// `.cb { position: relative; width: 400px; height: 300px; border: 2px solid }` holding
/// `.an { position: absolute; left: 150px; top: 100px; width: 80px; height: 40px;
/// anchor-name: --a }` with its own changes, then `#p { position: absolute;
/// position-anchor: --a; width: 50px; height: 20px }` with its own.
fn anchored(anchor: Styles, placed: Styles, words: Option<&str>) -> sm::Element {
    let mut anchor_style = vec![
        (P::Position, keyword("absolute")),
        (P::Left, px(150.0)),
        (P::Top, px(100.0)),
        (P::Width, px(80.0)),
        (P::Height, px(40.0)),
        (P::AnchorName, keyword("--a")),
    ];
    anchor_style.extend(anchor);
    let mut placed_style = vec![
        (P::Position, keyword("absolute")),
        (P::PlacementAnchor, keyword("--a")),
    ];
    if words.is_none() {
        placed_style.extend([(P::Width, px(50.0)), (P::Height, px(20.0))]);
    }
    placed_style.extend(placed);
    let content = words.map_or_else(Vec::new, |value| vec![text("p-text", value)]);
    styled(
        element(
            "cb",
            "div",
            children(vec![
                styled(element("an", "div", Vec::new()), anchor_style),
                styled(element("p", "div", content), placed_style),
            ]),
        ),
        vec![
            (P::Position, keyword("relative")),
            (P::Width, px(400.0)),
            (P::Height, px(300.0)),
            (P::BorderWidth, px(2.0)),
            (P::BorderStyle, keyword("solid")),
        ],
    )
}

/// The placed box from the padding box of its containing block.
fn placed_box(tree: &BoxTree) -> (f64, f64, f64, f64) {
    let cb = box_by_id(tree, "cb");
    let node = box_by_id(tree, "p");
    (
        node.x - cb.x - 2.0,
        node.y - cb.y - 2.0,
        node.width,
        node.height,
    )
}

#[test]
fn a_placement_area_aligns_the_box_toward_its_anchor_as_chrome_does() {
    // Chrome 159 rects, from the padding box of each containing block.
    let cases: Vec<(&str, Styles, Styles, (f64, f64))> = vec![
        (
            "p1",
            vec![],
            vec![(P::PlacementArea, keyword("top span-all"))],
            (165.0, 80.0),
        ),
        (
            "p2",
            vec![],
            vec![(P::PlacementArea, keyword("bottom right"))],
            (230.0, 140.0),
        ),
        (
            "p3",
            vec![],
            vec![(P::PlacementArea, keyword("center center"))],
            (165.0, 110.0),
        ),
        (
            "p4",
            vec![],
            vec![(P::PlacementArea, keyword("span-bottom left"))],
            (100.0, 100.0),
        ),
        (
            "p5",
            vec![],
            vec![(P::PlacementArea, keyword("span-all right"))],
            (230.0, 110.0),
        ),
        (
            "p14",
            vec![],
            vec![
                (P::PlacementArea, keyword("top span-all")),
                (P::MarginTop, px(5.0)),
                (P::MarginBottom, px(5.0)),
                (P::MarginStart, px(5.0)),
                (P::MarginEnd, px(5.0)),
            ],
            (165.0, 75.0),
        ),
        (
            "p16",
            vec![],
            vec![(P::PlacementArea, keyword("block-end inline-start"))],
            (100.0, 140.0),
        ),
        (
            "p17",
            vec![],
            vec![
                (P::PlacementArea, keyword("bottom span-all")),
                (P::AlignSelf, keyword("start")),
                (P::JustifySelf, keyword("end")),
            ],
            (350.0, 140.0),
        ),
        (
            "p19",
            vec![],
            vec![
                (P::PlacementArea, keyword("top span-all")),
                (P::Top, px(3.0)),
                (P::Right, px(3.0)),
                (P::Bottom, px(3.0)),
                (P::Left, px(3.0)),
            ],
            (165.0, 77.0),
        ),
        // r10: the box overflows its area and moves back into the containing block.
        (
            "r10",
            vec![(P::Top, px(250.0))],
            vec![(P::PlacementArea, keyword("bottom span-all"))],
            (165.0, 280.0),
        ),
        // r11: without its default anchor the area has no effect.
        (
            "r11",
            vec![],
            vec![
                (P::PlacementArea, keyword("top span-all")),
                (P::PlacementAnchor, keyword("--zz")),
            ],
            (0.0, 0.0),
        ),
        // r12: a span of all tracks centers the box on the anchor and fits its width.
        (
            "r12",
            vec![(P::Left, px(10.0))],
            vec![
                (P::PlacementArea, keyword("top span-all")),
                (P::Width, px(100.0)),
            ],
            (0.0, 80.0),
        ),
    ];
    for (name, anchor, placed, expected) in cases {
        let tree = layout_test_tree(anchored(anchor, placed, None));
        let (x, y, _, _) = placed_box(&tree);
        assert_eq!((x, y), expected, "{name}");
    }
    // r13: stretch fills the whole area.
    let tree = layout_test_tree(anchored(
        vec![],
        vec![
            (P::PlacementArea, keyword("top span-all")),
            (P::AlignSelf, keyword("stretch")),
            (P::JustifySelf, keyword("stretch")),
            (P::Width, keyword("auto")),
            (P::Height, keyword("auto")),
        ],
        None,
    ));
    assert_eq!(placed_box(&tree), (0.0, 0.0, 400.0, 100.0));
}

#[test]
fn an_automatic_size_fits_the_content_into_the_area() {
    // q1: `top` centers the content box on the anchor above it. q2: `left` limits the
    // width to the 150px area, which the long text fills.
    let tree = layout_test_tree(anchored(
        vec![],
        vec![(P::PlacementArea, keyword("top span-all"))],
        Some("Hello world text"),
    ));
    let (x, y, width, height) = placed_box(&tree);
    assert!(width > 0.0 && width < 400.0, "{width}");
    let near = |value: f64, expected: f64| (value - expected).abs() < 0.01;
    assert!(
        near(x + width / 2.0, 190.0) && near(y + height, 100.0),
        "{x} {y}"
    );
    let tree = layout_test_tree(anchored(
        vec![],
        vec![(P::PlacementArea, keyword("span-all left"))],
        Some("Hello world text that is long enough to wrap"),
    ));
    let (x, y, width, height) = placed_box(&tree);
    assert!(near(x, 0.0) && near(width, 150.0), "{x} {width}");
    assert!(near(y + height / 2.0, 120.0), "{y} {height}");
}

#[test]
fn anchor_functions_resolve_against_the_anchor_box() {
    let calc = |terms| expression(sm::LengthExpressionNode::Sum { terms });
    let minus = |value| sm::LengthExpressionNode::Negate {
        value: Box::new(sm::LengthExpressionNode::Dimension {
            value,
            unit: sm::LengthUnit::Px,
        }),
    };
    let cases: Vec<(&str, Styles, Rect4)> = vec![
        (
            "p6",
            vec![(P::Top, at("bottom")), (P::Left, at("right"))],
            (230.0, 140.0, 50.0, 20.0),
        ),
        (
            "p7",
            vec![
                (P::Top, calc(vec![edge(None, "top", None), minus(10.0)])),
                (P::Right, at("left")),
            ],
            (100.0, 90.0, 50.0, 20.0),
        ),
        (
            "p8",
            vec![
                (P::Width, expression(anchor_size("width"))),
                (
                    P::Height,
                    expression(sm::LengthExpressionNode::Product {
                        factors: vec![
                            anchor_size("height"),
                            sm::LengthExpressionNode::Invert {
                                value: Box::new(sm::LengthExpressionNode::Number { value: 2.0 }),
                            },
                        ],
                    }),
                ),
                (P::Top, at("bottom")),
                (P::Left, at("left")),
            ],
            (150.0, 140.0, 80.0, 20.0),
        ),
        (
            "p9",
            vec![
                (P::Top, at("bottom")),
                (P::JustifySelf, keyword("anchorCenter")),
            ],
            (165.0, 140.0, 50.0, 20.0),
        ),
        (
            "p13",
            vec![
                (P::Top, expression(edge(Some("--zz"), "bottom", Some(7.0)))),
                (P::Left, expression(edge(Some("--zz"), "right", Some(9.0)))),
            ],
            (9.0, 7.0, 50.0, 20.0),
        ),
        (
            "p15",
            vec![(P::Top, at("50%")), (P::Left, at("center"))],
            (190.0, 120.0, 50.0, 20.0),
        ),
    ];
    for (name, placed, expected) in cases {
        let tree = layout_test_tree(anchored(vec![], placed, None));
        assert_eq!(placed_box(&tree), expected, "{name}");
    }
}

#[test]
fn fallbacks_are_tried_in_order_until_the_box_fits() {
    let fallback = |area: &str, fallbacks: &str| {
        vec![
            (P::PlacementArea, keyword(area)),
            (P::PlacementFallbacks, keyword(fallbacks)),
        ]
    };
    let corner = || vec![(P::Top, px(10.0)), (P::Left, px(10.0))];
    let low = || vec![(P::Top, px(200.0)), (P::Left, px(10.0))];
    let cases: Vec<(&str, Styles, Styles, Rect4)> = vec![
        (
            "p10",
            vec![(P::Top, px(10.0))],
            fallback("top span-all", "flip-block"),
            (165.0, 50.0, 50.0, 20.0),
        ),
        (
            "p11",
            corner(),
            fallback(
                "top left",
                "flip-block, flip-inline, flip-block flip-inline",
            ),
            (90.0, 50.0, 50.0, 20.0),
        ),
        (
            "p12",
            vec![(P::Top, px(10.0))],
            fallback("top span-all", "bottom span-all"),
            (165.0, 50.0, 50.0, 20.0),
        ),
        // r1: no option fits, so the base placement moves into the containing block.
        (
            "r1",
            corner(),
            fallback("top left", "flip-block flip-start"),
            (0.0, 0.0, 50.0, 20.0),
        ),
        // s1 and s2: the tactics apply in their written order; flip-start swaps the sizes.
        (
            "s1",
            low(),
            fallback("top left", "flip-block flip-start"),
            (90.0, 150.0, 20.0, 50.0),
        ),
        (
            "s2",
            low(),
            fallback("top left", "flip-start flip-block"),
            (0.0, 180.0, 50.0, 20.0),
        ),
        (
            "s4",
            low(),
            fallback("top left", "flip-x"),
            (90.0, 180.0, 50.0, 20.0),
        ),
        (
            "r5",
            vec![(P::Top, px(10.0)), (P::Left, px(300.0))],
            vec![
                (P::Top, at("top")),
                (P::Left, at("right")),
                (P::PlacementFallbacks, keyword("flip-inline")),
            ],
            (250.0, 10.0, 50.0, 20.0),
        ),
        (
            "r6",
            vec![(P::Top, px(10.0)), (P::Left, px(300.0))],
            vec![
                (P::Top, at("top")),
                (P::Left, at("right")),
                (P::MarginStart, px(5.0)),
                (P::PlacementFallbacks, keyword("flip-inline")),
            ],
            (245.0, 10.0, 50.0, 20.0),
        ),
        (
            "s5",
            vec![(P::Top, px(200.0)), (P::Left, px(300.0))],
            vec![
                (P::Top, at("top")),
                (P::Left, at("right")),
                (P::PlacementFallbacks, keyword("flip-start")),
            ],
            (300.0, 240.0, 20.0, 50.0),
        ),
    ];
    for (name, anchor, placed, expected) in cases {
        let tree = layout_test_tree(anchored(anchor, placed, None));
        assert_eq!(placed_box(&tree), expected, "{name}");
    }
    // p18 and r3: `most-height` sorts the base placement with the fallbacks, so the taller
    // area above wins even where the base fits (r3).
    for (name, top, expected) in [("p18", 250.0, 230.0), ("r3", 200.0, 180.0)] {
        let mut placed = fallback("bottom span-all", "flip-block");
        placed.push((P::PlacementFallbackOrder, keyword("most-height")));
        let tree = layout_test_tree(anchored(vec![(P::Top, px(top))], placed, None));
        assert_eq!(placed_box(&tree).1, expected, "{name}");
    }
}

#[test]
fn right_to_left_writing_mirrors_the_inline_words() {
    // s7 and s8: in a right-to-left containing block, inline-start is the right side.
    let rtl = |placed: Styles| {
        let mut root = anchored(vec![], placed, None);
        root.style
            .push(declaration(P::WritingDirection, keyword("rtl")));
        root
    };
    let tree = layout_test_tree(rtl(vec![(
        P::PlacementArea,
        keyword("block-end inline-start"),
    )]));
    assert_eq!(placed_box(&tree).0, 230.0);
    assert_eq!(placed_box(&tree).1, 140.0);
    let tree = layout_test_tree(rtl(vec![(P::Top, at("start")), (P::Left, at("start"))]));
    assert_eq!((placed_box(&tree).0, placed_box(&tree).1), (230.0, 100.0));
}

#[test]
fn an_area_beside_an_anchor_outside_its_containing_block_is_reported() {
    // r8: Chrome places the box at 450 370 against an anchor at 420 350, by a rule the
    // specification does not state, so the box is reported instead of guessed.
    let tree = layout_test_tree(anchored(
        vec![(P::Top, px(350.0)), (P::Left, px(420.0))],
        vec![(P::PlacementArea, keyword("bottom right"))],
        None,
    ));
    assert!(
        box_by_id(&tree, "p")
            .unresolved
            .iter()
            .any(|entry| entry == anchor::ANCHOR_OUTSIDE)
    );
}

#[test]
fn a_top_layer_box_is_placed_against_the_viewport() {
    // Chrome 159, 800×600: a shown manual popover (`position: fixed; inset: 0; margin: auto`)
    // and a modal dialog center in the viewport although their parent is transformed and
    // clips (pp 381 284 38×32, dm 361 272 78×56). A shown `position: absolute` popover is
    // placed against the viewport too (pa 10 10). Here the viewport is 500×500.
    let centered = |id: &str, top_layer: bool| {
        let mut style = vec![
            (P::Position, keyword("fixed")),
            (P::Top, px(0.0)),
            (P::Right, px(0.0)),
            (P::Bottom, px(0.0)),
            (P::Left, px(0.0)),
            (P::MarginTop, keyword("auto")),
            (P::MarginBottom, keyword("auto")),
            (P::MarginStart, keyword("auto")),
            (P::MarginEnd, keyword("auto")),
            (P::Width, px(40.0)),
            (P::Height, px(30.0)),
        ];
        if top_layer {
            style.push((P::TopLayer, keyword("auto")));
        }
        styled(element(id, "div", Vec::new()), style)
    };
    let absolute = styled(
        element("pa", "div", Vec::new()),
        vec![
            (P::Position, keyword("absolute")),
            (P::Left, px(10.0)),
            (P::Top, px(10.0)),
            (P::Width, px(30.0)),
            (P::Height, px(20.0)),
            (P::TopLayer, keyword("auto")),
        ],
    );
    let parent = styled(
        element(
            "t",
            "div",
            children(vec![centered("pp", true), absolute, centered("in", false)]),
        ),
        vec![
            (P::WillChange, keyword("transform")),
            (P::Position, keyword("relative")),
            (P::OverflowX, keyword("hidden")),
            (P::OverflowY, keyword("hidden")),
            (P::MarginTop, px(20.0)),
            (P::MarginStart, px(50.0)),
            (P::Width, px(300.0)),
            (P::Height, px(200.0)),
        ],
    );
    let tree = layout_test_tree(element("root", "div", children(vec![parent])));
    let rect = |id: &str| {
        let node = box_by_id(&tree, id);
        (node.x, node.y, node.width, node.height)
    };
    assert_eq!(rect("pp"), (230.0, 235.0, 40.0, 30.0));
    assert_eq!(rect("pa"), (10.0, 10.0, 30.0, 20.0));
    // Outside the top layer the same box centers in the transformed parent.
    assert_eq!(rect("in"), (180.0, 105.0, 40.0, 30.0));
}
