//! Containing blocks, scroll offsets and anchored boxes measured in Chrome 159.
use super::*;
use crate::engine::fixed;
use crate::engine::{
    anchor, inline::content::INLINE_FILTER_HOLDS_POSITIONED, scroll, scroll::scrolled,
};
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
                    }
                    .into(),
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
            }
            .into(),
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

fn padding(all: f64) -> Styles {
    vec![
        (P::PaddingTop, px(all)),
        (P::PaddingBottom, px(all)),
        (P::PaddingStart, px(all)),
        (P::PaddingEnd, px(all)),
    ]
}

/// The top of `id` in the still frame, from the border-box top of `container`.
fn frame_top(tree: &BoxTree, container: &str, id: &str) -> f64 {
    let frame = scrolled(&tree.root);
    box_by_id_in(&frame, id).y - box_by_id_in(&frame, container).y
}

#[test]
fn sticky_boxes_stay_inside_the_padding_of_their_scroll_container() {
    // Chrome 159, the scroller with `padding: 16px; height: 68px`: a `bottom: 0` footer
    // after two 60px blocks is at 66, a `top: 0` header at offset 156 is at 18.
    let mut style = padding(16.0);
    style.push((P::Height, px(68.0)));
    let footer = block(
        "p1f",
        20.0,
        vec![(P::Position, keyword("sticky")), (P::Bottom, px(0.0))],
    );
    let content = element(
        "p1c",
        "div",
        children(vec![
            block("i1", 60.0, vec![]),
            block("i2", 60.0, vec![]),
            footer,
        ]),
    );
    let tree = layout_test_tree(scroller("p1", style.clone(), vec![content]));
    assert_eq!(frame_top(&tree, "p1", "p1f"), 66.0);
    let mut items = vec![block(
        "p2h",
        20.0,
        vec![(P::Position, keyword("sticky")), (P::Top, px(0.0))],
    )];
    items.extend(five(vec![]));
    let tree = layout_test_tree(scroller("p2", style, items));
    assert_eq!(offset_y(&tree, "p2"), 156.0);
    assert_eq!(frame_top(&tree, "p2", "p2h"), 18.0);
}

#[test]
fn a_sticky_box_inside_a_sticky_box_moves_once() {
    // Chrome 159: at offset 180 the outer `top: 0` box and the inner one are both at 2.
    let inner = block(
        "n1i",
        20.0,
        vec![(P::Position, keyword("sticky")), (P::Top, px(0.0))],
    );
    let mut outer = block(
        "n1o",
        60.0,
        vec![(P::Position, keyword("sticky")), (P::Top, px(0.0))],
    );
    outer.children = children(vec![inner]);
    let mut items = vec![outer];
    items.extend(five(vec![]));
    let tree = layout_test_tree(scroller("n1", vec![], items));
    assert_eq!(offset_y(&tree, "n1"), 180.0);
    assert_eq!(frame_top(&tree, "n1", "n1o"), 2.0);
    assert_eq!(frame_top(&tree, "n1", "n1i"), 2.0);
}

#[test]
fn a_sticky_table_cell_moves_inside_its_table() {
    // Chrome 159: the `bottom: 0` cell of the fourth row of a table with three 60px rows
    // sits at 82, against the bottom of the scrollport, without scrolling.
    let row = |id: &str, cell: sm::Element| element(id, "tr", children(vec![cell]));
    let cell = |id: &str, height: f64, style: Styles| {
        let mut all = vec![
            (P::Height, px(height)),
            (P::PaddingTop, px(0.0)),
            (P::PaddingBottom, px(0.0)),
        ];
        all.extend(style);
        styled(element(id, "td", Vec::new()), all)
    };
    let table = element(
        "table",
        "table",
        children(vec![
            row("r1", cell("c1", 60.0, vec![])),
            row("r2", cell("c2", 60.0, vec![])),
            row("r3", cell("c3", 60.0, vec![])),
            row(
                "r4",
                cell(
                    "tbc",
                    20.0,
                    vec![(P::Position, keyword("sticky")), (P::Bottom, px(0.0))],
                ),
            ),
        ]),
    );
    let tree = layout_test_tree(scroller("tb", vec![], vec![table]));
    assert_eq!(frame_top(&tree, "tb", "tbc"), 82.0);
}

#[test]
fn a_snap_area_larger_than_the_snapport_snaps_where_it_covers_it() {
    // Chrome 159, `scroll-snap-type: y mandatory`: a 30px block and a 300px `center` area
    // give offset 30; a first 300px `end` area keeps offset 0.
    let snap = vec![(P::ScrollSnapType, keyword("y mandatory"))];
    let tree = layout_test_tree(scroller(
        "lg",
        snap.clone(),
        vec![
            block("a", 30.0, vec![]),
            block(
                "b",
                300.0,
                vec![(P::ScrollSnapAlign, keyword("center none"))],
            ),
            block("c", 60.0, vec![]),
        ],
    ));
    assert_eq!(offset_y(&tree, "lg"), 30.0);
    let tree = layout_test_tree(scroller(
        "lg2",
        snap,
        vec![
            block("a", 300.0, vec![(P::ScrollSnapAlign, keyword("end none"))]),
            block("b", 60.0, vec![]),
        ],
    ));
    assert_eq!(offset_y(&tree, "lg2"), 0.0);
}

#[test]
fn a_calculated_scroll_padding_resolves_against_the_scrollport() {
    // Chrome 159, `scroll-padding-top: calc(50% - 10px)`: 40px of padding, offset 80.
    let half = expression(sm::LengthExpressionNode::Sum {
        terms: vec![
            sm::LengthExpressionNode::Dimension {
                value: 50.0,
                unit: sm::LengthUnit::Percent,
            },
            sm::LengthExpressionNode::Negate {
                value: Box::new(sm::LengthExpressionNode::Dimension {
                    value: 10.0,
                    unit: sm::LengthUnit::Px,
                }),
            },
        ],
    });
    let tree = layout_test_tree(scroller(
        "sp",
        vec![(P::ScrollPaddingTop, half)],
        five(vec![]),
    ));
    assert_eq!(offset_y(&tree, "sp"), 80.0);
}

#[test]
fn a_translated_sticky_box_sticks_before_it_is_translated() {
    // Chrome 159, `top: 30px; transform: translateY(-10px)`: on screen at 22, so its layout
    // box sticks at 32 and paint moves it by -10.
    let translate = sm::StyleValue::Transforms {
        operations: vec![sm::TransformOperation::Translate(sm::TranslateOperation {
            translate: sm::TranslateAxes {
                x: sm::Length {
                    value: 0.0,
                    unit: sm::LengthUnit::Px,
                },
                y: sm::Length {
                    value: -10.0,
                    unit: sm::LengthUnit::Px,
                },
                z: None,
            },
        })],
    };
    let sticky = block(
        "trs",
        20.0,
        vec![
            (P::Position, keyword("sticky")),
            (P::Top, px(30.0)),
            (P::Transform, translate),
        ],
    );
    let tree = layout_test_tree(scroller(
        "tr",
        vec![],
        vec![sticky, block("i1", 60.0, vec![]), block("i2", 60.0, vec![])],
    ));
    assert_eq!(frame_top(&tree, "tr", "trs"), 32.0);
}

#[test]
fn text_lines_of_a_scrolled_container_move_with_their_baseline() {
    // Chrome 159, a relative scroller holding text and absolute boxes at top 120 (the
    // target) and 400: offset 120, and the text scrolls out of view.
    let absolute = |id: &str, top: f64, mut style: Styles| {
        style.extend([(P::Position, keyword("absolute")), (P::Top, px(top))]);
        block(id, 10.0, style)
    };
    let mut container = scroller(
        "bl",
        vec![(P::Position, keyword("relative"))],
        vec![
            absolute(
                "bl-t",
                120.0,
                vec![(P::InitialScrollTarget, keyword("nearest"))],
            ),
            absolute("bl-end", 400.0, vec![]),
        ],
    );
    container.children.insert(0, text("bl-text", "text"));
    let tree = layout_test_tree(container);
    let offset = offset_y(&tree, "bl");
    assert_eq!(offset, 120.0);
    let before = &box_by_id(&tree, "bl").text_lines[0];
    let frame = scrolled(&tree.root);
    let after = &box_by_id_in(&frame, "bl").text_lines[0];
    assert_eq!(after.y, before.y - offset);
    assert_eq!(after.baseline, before.baseline - offset);
}

fn page(body_style: Styles, content: Vec<sm::Element>) -> sm::Element {
    let body = styled(element("body", "body", children(content)), body_style);
    let mut html = element("html", "html", Vec::new());
    html.children = children(vec![body]);
    html
}

#[test]
fn overflow_on_body_goes_to_the_viewport() {
    // Chrome 159, 500x500 viewport, `body { overflow-x: hidden; margin: 8px }`: the
    // `top: 20px` header is at 20 and the `bottom: 0` footer after 900px at 470, both kept
    // in the viewport rather than in body.
    let sticky = |id: &str, side: P| {
        block(
            id,
            30.0,
            vec![
                (P::Position, keyword("sticky")),
                (side, px(if side == P::Top { 20.0 } else { 0.0 })),
            ],
        )
    };
    let mut style = vec![(P::OverflowX, keyword("hidden"))];
    style.extend(
        [P::MarginTop, P::MarginBottom, P::MarginStart, P::MarginEnd].map(|side| (side, px(8.0))),
    );
    let tree = layout_test_tree(page(
        style,
        vec![
            sticky("h", P::Top),
            block("spacer", 900.0, vec![]),
            sticky("f", P::Bottom),
        ],
    ));
    let frame = scrolled(&tree.root);
    assert_eq!(box_by_id_in(&frame, "h").y, 20.0);
    assert_eq!(box_by_id_in(&frame, "f").y, 470.0);
}

#[test]
fn a_top_layer_box_does_not_move_with_its_sticky_ancestor() {
    // Chrome 159, 500x500 viewport: a `bottom: 0` footer with a backdrop filter after
    // 1000px sticks at 440; the popover inside it stays at (10, 20).
    let popover = styled(
        element("pp", "div", Vec::new()),
        vec![
            (P::TopLayer, keyword("auto")),
            (P::Position, keyword("fixed")),
            (P::Left, px(10.0)),
            (P::Top, px(20.0)),
            (P::Width, px(10.0)),
            (P::Height, px(10.0)),
        ],
    );
    let mut footer = block(
        "ft",
        60.0,
        vec![
            (P::Position, keyword("sticky")),
            (P::Bottom, px(0.0)),
            (P::BackdropBlur, px(8.0)),
        ],
    );
    footer.children = children(vec![popover]);
    let margins =
        [P::MarginTop, P::MarginBottom, P::MarginStart, P::MarginEnd].map(|side| (side, px(0.0)));
    let tree = layout_test_tree(page(
        margins.to_vec(),
        vec![block("spacer", 1000.0, vec![]), footer],
    ));
    let frame = scrolled(&tree.root);
    assert_eq!(box_by_id_in(&frame, "ft").y, 440.0);
    let popover = box_by_id_in(&frame, "pp");
    assert_eq!((popover.x, popover.y), (10.0, 20.0));
}

#[test]
fn an_offset_of_the_application_is_stronger_than_targets_and_snapping() {
    let percent = |value: f64| sm::StyleValue::Length {
        value,
        unit: sm::LengthUnit::Percent,
    };
    // Five blocks of 60 in a scrollport of 100: at most 200 can be scrolled.
    let at = |style: Vec<(P, sm::StyleValue)>| {
        let snapping = vec![(P::ScrollSnapAlign, keyword("start none"))];
        let tree = layout_test_tree(scroller("s", style, five(snapping)));
        offset_y(&tree, "s")
    };
    let y = P::InitialScrollOffsetY;
    assert!(close(at(vec![(y, keyword("auto"))]), 120.0));
    assert!(close(at(vec![(y, px(75.0))]), 75.0));
    assert!(close(at(vec![(y, percent(150.0))]), 150.0));
    assert!(close(at(vec![(y, px(900.0))]), 200.0));
    let snaps = (P::ScrollSnapType, keyword("y mandatory"));
    assert!(close(at(vec![(y, px(75.0)), snaps]), 75.0));
    let end = (P::InitialScrollPosition, keyword("start end"));
    assert!(close(at(vec![(y, px(0.0)), end]), 0.0));
}

#[test]
fn a_target_that_only_has_to_be_seen_moves_no_further() {
    // The numbers SwiftUI gives for `scrollPosition(id:)` without an anchor: ten rows of 50 in
    // a view of 120, and one of 200 in place of the fifth.
    let at = |wanted: usize, height: f64| {
        let rows = (0..10).map(|index| {
            let height = if index == wanted { height } else { 50.0 };
            let into = (P::InitialScrollTarget, keyword("into-view"));
            let style = if index == wanted { vec![into] } else { vec![] };
            block(&format!("r{index}"), height, style)
        });
        let style = vec![(P::Height, px(120.0))];
        offset_y(&layout_test_tree(scroller("s", style, rows.collect())), "s")
    };
    assert!(close(at(1, 50.0), 0.0));
    assert!(close(at(4, 50.0), 130.0));
    assert!(close(at(9, 50.0), 380.0));
    assert!(close(at(4, 200.0), 200.0));
}

#[test]
fn initial_offsets_move_nested_content_inside_a_single_hidden_axis() {
    // The Android layoutlib scroll_initial_{x,y} layouts put a strip in
    // a 120 by 84 dp frame. Its first colour ends at 42 or 52 dp.
    let dp = |value| length(value, sm::LengthUnit::Dp);
    for (overflow, offset, width, height, first, amount) in [
        (P::OverflowX, P::InitialScrollOffsetX, 178., 84., 42., 27.),
        (P::OverflowY, P::InitialScrollOffsetY, 120., 156., 52., 41.),
    ] {
        let horizontal = overflow == P::OverflowX;
        for distance in [0., amount] {
            let strip = styled(
                element(
                    "strip",
                    "div",
                    children(vec![
                        block(
                            "first",
                            if horizontal { height } else { first },
                            vec![(P::Width, dp(if horizontal { first } else { width }))],
                        ),
                        block("second", 20., vec![(P::Width, dp(20.))]),
                    ]),
                ),
                vec![
                    (P::Width, dp(width)),
                    (P::Height, dp(height)),
                    (P::Display, keyword("flex")),
                    (
                        P::Direction,
                        keyword(if horizontal { "row" } else { "column" }),
                    ),
                ],
            );
            let port = styled(
                element("port", "div", children(vec![strip])),
                vec![
                    (P::Width, dp(120.)),
                    (P::Height, dp(84.)),
                    (overflow, keyword("hidden")),
                    (offset, dp(distance)),
                ],
            );
            let tree = layout_test_tree(element("root", "div", children(vec![port])));
            let frame = scrolled(&tree.root);
            let port = box_by_id_in(&frame, "port");
            let second = box_by_id_in(&frame, "second");
            let edge = first - distance;
            let (x, y) = if horizontal { (edge, 0.) } else { (0., edge) };
            assert!(close(second.x - port.x, x));
            assert!(close(second.y - port.y, y));
            assert_eq!(port.scroll_offset.is_some(), distance != 0.);
        }
    }
}

#[test]
fn an_offset_across_moves_wide_content_and_is_reported_for_right_to_left_text() {
    let x = (P::InitialScrollOffsetX, px(40.0));
    let row = |more: Vec<(P, sm::StyleValue)>| {
        let wide = block("wide", 20.0, vec![(P::Width, px(500.0))]);
        let mut style = vec![x.clone()];
        style.extend(more);
        layout_test_tree(scroller("s", style, vec![wide]))
    };
    let offset = box_by_id(&row(Vec::new()), "s").scroll_offset;
    assert!(close(offset.map_or(0.0, |offset| offset.x), 40.0));
    let tree = row(vec![(P::WritingDirection, keyword("rtl"))]);
    let list = box_by_id(&tree, "s");
    assert!(list.scroll_offset.is_none());
    assert!(
        list.unresolved
            .iter()
            .any(|entry| entry == scroll::RTL_SCROLL_UNSUPPORTED)
    );
}

#[test]
fn scrolling_that_is_not_computed_is_reported() {
    // Chrome 159 scrolls a `column-reverse` list to -120 to show its third item; dui does
    // not compute negative offsets and says so.
    let flex_none = || {
        vec![
            (P::Grow, sm::StyleValue::Number { value: 0.0 }),
            (P::Shrink, sm::StyleValue::Number { value: 0.0 }),
        ]
    };
    let tree = layout_test_tree(scroller(
        "colrev",
        vec![
            (P::Display, keyword("flex")),
            (P::Direction, keyword("column-reverse")),
        ],
        vec![
            block("c1", 60.0, flex_none()),
            block("c2", 60.0, flex_none()),
            target("t", 60.0, flex_none()),
            block("c4", 60.0, flex_none()),
        ],
    ));
    let list = box_by_id(&tree, "colrev");
    assert!(list.scroll_offset.is_none());
    assert!(
        list.unresolved
            .iter()
            .any(|entry| entry == scroll::REVERSED_SCROLL_UNSUPPORTED)
    );
    // Chrome 159 snaps an `overflow-x: auto` row of inline-blocks to the second one at 60;
    // inline-level boxes have no part in the pass.
    let item = |id: &str, width: f64, style: Styles| {
        let mut all = vec![
            (P::Display, keyword("inline-block")),
            (P::Width, px(width)),
            (P::Height, px(20.0)),
        ];
        all.extend(style);
        styled(element(id, "span", Vec::new()), all)
    };
    let tree = layout_test_tree(scroller(
        "row",
        vec![
            (P::WhiteSpace, keyword("nowrap")),
            (P::ScrollSnapType, keyword("x mandatory")),
        ],
        vec![
            item("a", 60.0, vec![]),
            item(
                "b",
                150.0,
                vec![(P::ScrollSnapAlign, keyword("none start"))],
            ),
        ],
    ));
    assert!(
        box_by_id(&tree, "b")
            .unresolved
            .iter()
            .any(|entry| entry == scroll::INLINE_SCROLL_UNSUPPORTED)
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
fn an_area_beside_an_anchor_outside_its_containing_block_reaches_the_anchor() {
    // r8: Chrome places the box at 450 370 against an anchor at 420 350 80x40: the grid's
    // outer lines move out to the anchor's edges, and the box is moved back to them.
    let tree = layout_test_tree(anchored(
        vec![(P::Top, px(350.0)), (P::Left, px(420.0))],
        vec![(P::PlacementArea, keyword("bottom right"))],
        None,
    ));
    let (x, y, _, _) = placed_box(&tree);
    assert_eq!((x, y), (450.0, 370.0));
}

/// `anchored` with three 60px inline-blocks as the placed box's content instead of a size.
fn anchored_blocks(anchor: Styles, placed: Styles) -> sm::Element {
    let mut cb = anchored(anchor, placed, Some("x"));
    let block = |id: &str| {
        styled(
            element(id, "span", Vec::new()),
            vec![
                (P::Display, keyword("inline-block")),
                (P::Width, px(60.0)),
                (P::Height, px(10.0)),
            ],
        )
    };
    if let Some(sm::Node::Element(placed)) = cb.children.get_mut(1) {
        placed.children = children(vec![block("b1"), block("b2"), block("b3")]);
    }
    cb
}

fn sum_px(percent: f64, px_part: f64) -> sm::StyleValue {
    expression(sm::LengthExpressionNode::Sum {
        terms: vec![
            sm::LengthExpressionNode::Dimension {
                value: percent,
                unit: sm::LengthUnit::Percent,
            },
            sm::LengthExpressionNode::Dimension {
                value: px_part,
                unit: sm::LengthUnit::Px,
            },
        ],
    })
}

#[test]
fn lengths_in_an_area_resolve_against_the_area() {
    // Chrome 161, the 400x300 block with the anchor at 150 100 80x40 (cases a2a-a2f).
    let percent = |value| length(value, sm::LengthUnit::Percent);
    let cases: Vec<(Styles, Rect4)> = vec![
        (
            vec![
                (P::PlacementArea, keyword("span-all right")),
                (P::Width, percent(50.0)),
                (P::Height, px(20.0)),
            ],
            (230.0, 110.0, 85.0, 20.0),
        ),
        (
            vec![
                (P::PlacementArea, keyword("span-all right")),
                (P::Width, sum_px(100.0, -20.0)),
                (P::Height, px(20.0)),
            ],
            (230.0, 110.0, 150.0, 20.0),
        ),
        (
            vec![
                (P::PlacementArea, keyword("bottom span-all")),
                (P::Width, px(50.0)),
                (P::Height, percent(100.0)),
            ],
            (165.0, 140.0, 50.0, 160.0),
        ),
        (
            vec![
                (P::PlacementArea, keyword("span-all right")),
                (P::MarginStart, percent(10.0)),
            ],
            (247.0, 110.0, 50.0, 20.0),
        ),
        (
            vec![
                (P::PlacementArea, keyword("bottom right")),
                (P::Top, at("bottom")),
            ],
            (230.0, 140.0, 50.0, 20.0),
        ),
        (
            vec![
                (P::PlacementArea, keyword("bottom right")),
                (P::Left, at("center")),
            ],
            (190.0, 140.0, 50.0, 20.0),
        ),
    ];
    for (index, (placed, expected)) in cases.into_iter().enumerate() {
        let tree = layout_test_tree(anchored(vec![], placed, None));
        assert_eq!(placed_box(&tree), expected, "a2 case {index}");
    }
}

#[test]
fn one_inset_aligns_a_box_in_its_area_toward_that_inset() {
    // Chrome 161 (cases a5a-a5f): `normal` alignment goes to the one inset, and such a box
    // may overflow the containing block.
    let area = |value: &str| (P::PlacementArea, keyword(value));
    let cases: Vec<(Styles, (f64, f64))> = vec![
        (
            vec![area("bottom span-all"), (P::Left, px(100.0))],
            (100.0, 140.0),
        ),
        (
            vec![area("bottom span-all"), (P::Right, px(100.0))],
            (250.0, 140.0),
        ),
        (vec![area("top span-all"), (P::Top, px(5.0))], (165.0, 5.0)),
        (
            vec![area("bottom span-all"), (P::Bottom, px(5.0))],
            (165.0, 275.0),
        ),
        (
            vec![area("bottom span-all"), (P::Left, at("left"))],
            (150.0, 140.0),
        ),
        (
            vec![area("bottom span-all"), (P::Left, px(370.0))],
            (370.0, 140.0),
        ),
    ];
    for (index, (placed, expected)) in cases.into_iter().enumerate() {
        let tree = layout_test_tree(anchored(vec![], placed, None));
        let (x, y, _, _) = placed_box(&tree);
        assert_eq!((x, y), expected, "a5 case {index}");
    }
}

#[test]
fn anchor_centred_boxes_use_the_whole_area_and_shift_into_it() {
    // Chrome 161 (cases a6a-a6e).
    let tree = layout_test_tree(anchored_blocks(
        vec![(P::Left, px(0.0))],
        vec![(P::PlacementArea, keyword("bottom span-all"))],
    ));
    let (x, y, width, _) = placed_box(&tree);
    assert_eq!((x, y, width), (0.0, 140.0, 180.0));
    let cases: Vec<(Styles, Styles, (f64, f64))> = vec![
        (
            vec![(P::Left, px(0.0))],
            vec![
                (P::JustifySelf, keyword("anchorCenter")),
                (P::Left, px(30.0)),
                (P::Top, at("bottom")),
            ],
            (30.0, 140.0),
        ),
        (
            vec![],
            vec![
                (P::JustifySelf, keyword("anchorCenter")),
                (P::AlignSelf, keyword("anchorCenter")),
                (P::Top, at("bottom")),
            ],
            (165.0, 140.0),
        ),
        (
            vec![(P::Left, px(340.0))],
            vec![(P::PlacementArea, keyword("bottom span-all"))],
            (355.0, 140.0),
        ),
        (
            vec![(P::Left, px(0.0))],
            vec![
                (P::PlacementArea, keyword("bottom span-all")),
                (P::Width, px(150.0)),
                (P::PlacementFallbacks, keyword("top right")),
            ],
            (0.0, 140.0),
        ),
    ];
    for (index, (anchor, placed, expected)) in cases.into_iter().enumerate() {
        let tree = layout_test_tree(anchored(anchor, placed, None));
        let (x, y, _, _) = placed_box(&tree);
        assert_eq!((x, y), expected, "a6 case {index}");
    }
}

#[test]
fn intrinsic_and_automatic_sizes_of_anchored_boxes() {
    // Chrome 161, content of three 60px inline-blocks (cases a3a-a3d, a4a, a4b): x, y and
    // width.
    let cases: Vec<(Styles, Styles, (f64, f64, f64))> = vec![
        (
            vec![],
            vec![
                (P::Top, at("bottom")),
                (P::Right, px(0.0)),
                (P::Bottom, keyword("auto")),
                (P::Left, px(0.0)),
                (P::MarginTop, keyword("auto")),
                (P::MarginBottom, keyword("auto")),
                (P::MarginStart, keyword("auto")),
                (P::MarginEnd, keyword("auto")),
                (P::Width, keyword("fit")),
                (P::Height, keyword("fit")),
            ],
            (110.0, 140.0, 180.0),
        ),
        (
            vec![(P::Left, px(280.0))],
            vec![
                (P::Left, at("left")),
                (P::Top, at("bottom")),
                (P::Width, keyword("max-content")),
            ],
            (280.0, 140.0, 180.0),
        ),
        (
            vec![],
            vec![
                (P::Left, at("left")),
                (P::Top, at("bottom")),
                (P::Width, keyword("min-content")),
            ],
            (150.0, 140.0, 60.0),
        ),
        (
            vec![(P::Left, px(220.0))],
            vec![
                (P::Left, at("right")),
                (P::Right, px(0.0)),
                (P::Top, at("top")),
                (P::PlacementFallbacks, keyword("flip-inline")),
            ],
            (300.0, 100.0, 100.0),
        ),
    ];
    for (index, (anchor, placed, expected)) in cases.into_iter().enumerate() {
        let tree = layout_test_tree(anchored_blocks(anchor, placed));
        let (x, y, width, _) = placed_box(&tree);
        assert_eq!((x, y, width), expected, "a3/a4 case {index}");
    }

    // a4a keeps its base placement in the 90px of room. Its width is the layout's own
    // shrink-to-fit of the wrapped line (60), not the pass's.
    let tree = layout_test_tree(anchored_blocks(
        vec![(P::Left, px(230.0))],
        vec![
            (P::Left, at("right")),
            (P::Top, at("top")),
            (P::PlacementFallbacks, keyword("flip-inline")),
        ],
    ));
    let (x, y, _, _) = placed_box(&tree);
    assert_eq!((x, y), (310.0, 100.0));
    let tree = layout_test_tree(anchored_blocks(
        vec![(P::Left, px(100.0))],
        vec![
            (P::PlacementArea, keyword("span-all left")),
            (P::Width, keyword("max-content")),
        ],
    ));
    let (x, _, width, _) = placed_box(&tree);
    assert_eq!((x, width), (0.0, 180.0));
}

#[test]
fn logical_words_follow_the_direction_of_the_containing_block() {
    // Chrome 161 (cases a7a-a7e): the containing block's direction decides
    // `justify-self: start`, `inline-end` and `anchor(start)`.
    let rtl_block = |cb: sm::Element| styled(cb, vec![(P::WritingDirection, keyword("rtl"))]);
    let area = (P::PlacementArea, keyword("bottom span-all"));
    let cases: Vec<(bool, Styles, f64)> = vec![
        (
            true,
            vec![area.clone(), (P::JustifySelf, keyword("start"))],
            350.0,
        ),
        (
            true,
            vec![area.clone(), (P::JustifySelf, keyword("end"))],
            0.0,
        ),
        (
            false,
            vec![
                (P::WritingDirection, keyword("rtl")),
                (P::PlacementArea, keyword("block-end inline-end")),
            ],
            230.0,
        ),
        (
            true,
            vec![
                (P::WritingDirection, keyword("ltr")),
                (P::PlacementArea, keyword("block-end inline-end")),
            ],
            100.0,
        ),
        (
            false,
            vec![
                (P::WritingDirection, keyword("rtl")),
                (P::Left, at("start")),
                (P::Top, at("bottom")),
            ],
            150.0,
        ),
    ];
    for (index, (rtl, placed, expected)) in cases.into_iter().enumerate() {
        let mut cb = anchored(vec![], placed, None);
        if rtl {
            cb = rtl_block(cb);
        }
        let tree = layout_test_tree(cb);
        assert_eq!(placed_box(&tree).0, expected, "a7 case {index}");
    }
}

#[test]
fn fallbacks_apply_without_an_anchor() {
    // Chrome 161 (a9): a box that overflows at the bottom takes `flip-start`.
    let tree = layout_test_tree(anchored(
        vec![],
        vec![
            (P::PlacementAnchor, keyword("none")),
            (P::Top, px(290.0)),
            (P::Left, px(10.0)),
            (P::PlacementFallbacks, keyword("flip-start")),
        ],
        None,
    ));
    assert_eq!(placed_box(&tree), (290.0, 10.0, 20.0, 50.0));
}

#[test]
fn boxes_without_a_positioned_ancestor_are_placed_against_the_viewport() {
    // Chrome 161, 500x500 viewport: an anchor at 300 100 80x40 on a short page; fixed
    // 50x60 boxes with `bottom: anchor(top); left: anchor(left)` at 300 40 and with
    // `position-area: bottom` at 315 140. On a 3000px page an absolute box with the same
    // insets against an anchor at 10 700 is at 10 640.
    let anchor = |id: &str, name: &str, left: f64, top: f64| {
        styled(
            element(id, "div", Vec::new()),
            vec![
                (P::Position, keyword("absolute")),
                (P::Left, px(left)),
                (P::Top, px(top)),
                (P::Width, px(80.0)),
                (P::Height, px(40.0)),
                (P::AnchorName, keyword(name)),
            ],
        )
    };
    let placed = |id: &str, position: &str, name: &str, style: Styles| {
        let mut all = vec![
            (P::Position, keyword(position)),
            (P::Width, px(50.0)),
            (P::Height, px(60.0)),
            (P::PlacementAnchor, keyword(name)),
        ];
        all.extend(style);
        styled(element(id, "div", Vec::new()), all)
    };
    let insets = || vec![(P::Bottom, at("top")), (P::Left, at("left"))];
    let tree = layout_test_tree(element(
        "root",
        "div",
        children(vec![
            anchor("an", "--f", 300.0, 100.0),
            placed("fa", "fixed", "--f", insets()),
            placed(
                "fb",
                "fixed",
                "--f",
                vec![(P::PlacementArea, keyword("bottom span-all"))],
            ),
        ]),
    ));
    let at_of = |tree: &BoxTree, id: &str| {
        let node = box_by_id(tree, id);
        (node.x, node.y)
    };
    assert_eq!(at_of(&tree, "fa"), (300.0, 40.0));
    assert_eq!(at_of(&tree, "fb"), (315.0, 140.0));
    let tree = layout_test_tree(element(
        "root",
        "div",
        children(vec![
            block("tall", 3000.0, vec![]),
            anchor("an2", "--g", 10.0, 700.0),
            placed("ab", "absolute", "--g", insets()),
        ]),
    ));
    assert_eq!(at_of(&tree, "ab"), (10.0, 640.0));
}

#[test]
fn an_inline_anchor_is_found() {
    // Chrome 161, 500px wide, `<div style="position:relative">hello <a
    // style="anchor-name:--l">link text</a> tail` and a 30x12 `position-area: bottom` box:
    // the line 18px tall, the link at 36 0 52.89x17, the box at 47.45 6: centred under the
    // link and moved up into its 18px containing block.
    let link = styled(
        element("link", "a", vec![text("link-text", "link text")]),
        vec![(P::AnchorName, keyword("--l"))],
    );
    let tip = styled(
        element("tip", "div", Vec::new()),
        vec![
            (P::Position, keyword("absolute")),
            (P::PlacementAnchor, keyword("--l")),
            (P::PlacementArea, keyword("bottom span-all")),
            (P::Width, px(30.0)),
            (P::Height, px(12.0)),
        ],
    );
    let root = styled(
        element(
            "line",
            "div",
            vec![
                text("hello", "hello "),
                sm::Node::Element(link),
                text("tail", " tail"),
                sm::Node::Element(tip),
            ],
        ),
        vec![(P::Position, keyword("relative"))],
    );
    let tree = layout_test_tree(root);
    let link = box_by_id(&tree, "link");
    let tip = box_by_id(&tree, "tip");
    assert!((tip.x - (link.x + (link.width - 30.0) / 2.0)).abs() < 0.01);
    let line = box_by_id(&tree, "line");
    assert!((tip.y - (line.y + line.height - 12.0)).abs() < 0.01);
}

#[test]
fn what_the_anchor_pass_cannot_know_is_reported() {
    let reported = |tree: &BoxTree, reason: &str| {
        box_by_id(tree, "p")
            .unresolved
            .iter()
            .any(|entry| entry == reason)
    };
    // Chrome 161 places a popover with an area under the button that opened it; a still
    // model does not say which button that is.
    let tree = layout_test_tree(anchored(
        vec![],
        vec![
            (P::PlacementAnchor, keyword("normal")),
            (P::PlacementArea, keyword("bottom span-all")),
        ],
        None,
    ));
    assert!(reported(&tree, anchor::IMPLICIT_ANCHOR));
    // Chrome 161 uses the transformed box of a `scale(2)` anchor: 270 160, not 230 140.
    let scale = sm::StyleValue::Transforms {
        operations: vec![sm::TransformOperation::Scale(sm::ScaleOperation {
            scale: sm::ScaleAxes {
                x: 2.0,
                y: 2.0,
                z: None,
            },
        })],
    };
    let tree = layout_test_tree(anchored(
        vec![(P::Transform, scale)],
        vec![(P::PlacementArea, keyword("bottom right"))],
        None,
    ));
    assert!(reported(&tree, anchor::TRANSFORMED_ANCHOR));
}

#[test]
fn placement_visibility_hides_the_box_as_chrome_does() {
    // Chrome 159 screenshots: a box that fits nowhere with `no-overflow`, a box whose
    // `anchor()` reads a missing anchor with `anchor-valid`, and a box whose anchor is clipped away (the initial
    // `anchor-visible`) are not drawn; with `always` all are.
    let hidden = |anchor: Styles, placed: Styles, clip: bool| {
        let mut cb = anchored(anchor, placed, None);
        if clip && let Some(sm::Node::Element(anchor)) = cb.children.first().cloned() {
            let clip = styled(
                element("clip", "div", children(vec![anchor])),
                vec![
                    (P::Position, keyword("relative")),
                    (P::OverflowX, keyword("hidden")),
                    (P::OverflowY, keyword("hidden")),
                    (P::Width, px(100.0)),
                    (P::Height, px(50.0)),
                ],
            );
            cb.children[0] = sm::Node::Element(clip);
        }
        box_by_id(&layout_test_tree(cb), "p").placement_hidden
    };
    let visibility = |words: &str| (P::PlacementVisibility, keyword(words));
    let wide = || {
        vec![
            (P::PlacementArea, keyword("center right")),
            (P::Width, px(300.0)),
        ]
    };
    let mut overflow = wide();
    overflow.push(visibility("no-overflow"));
    assert!(hidden(vec![], overflow, false));
    let mut always = wide();
    always.push(visibility("always"));
    assert!(!hidden(vec![], always, false));
    let mut fits = vec![(P::PlacementArea, keyword("center right"))];
    fits.push(visibility("no-overflow"));
    assert!(!hidden(vec![], fits, false));
    // A missing anchor hides the box only when it reads it: through `anchor()` here, not
    // through a default anchor that nothing reads.
    let missing = |left: sm::StyleValue, words: Option<&str>| {
        let mut placed = vec![
            (P::PlacementAnchor, keyword("--nope")),
            (P::Left, left),
            (P::Top, px(0.0)),
        ];
        placed.extend(words.map(visibility));
        hidden(vec![], placed, false)
    };
    let reads = || expression(edge(None, "right", Some(5.0)));
    assert!(missing(reads(), Some("anchor-valid")));
    assert!(!missing(reads(), None));
    assert!(!missing(px(5.0), Some("anchor-valid")));
    let area = || vec![(P::PlacementArea, keyword("span-all right"))];
    assert!(hidden(vec![], area(), true));
    let mut shown = area();
    shown.push(visibility("always"));
    assert!(!hidden(vec![], shown, true));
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

#[test]
fn boxes_against_the_viewport_ignore_a_margin_that_moved_the_root() {
    // Chrome 159: a root moved down 20px by its child's joined top margin; `position: fixed`
    // and `position: absolute` boxes with `top: 10px` and no positioned ancestor are at 10.
    let placed = |id: &str, position: &str| {
        styled(
            element(id, "div", Vec::new()),
            vec![
                (P::Position, keyword(position)),
                (P::Top, px(10.0)),
                (P::Width, px(30.0)),
                (P::Height, px(20.0)),
            ],
        )
    };
    let parent = styled(
        element(
            "t",
            "div",
            children(vec![placed("f", "fixed"), placed("a", "absolute")]),
        ),
        vec![(P::MarginTop, px(20.0)), (P::Height, px(200.0))],
    );
    let tree = layout_test_tree(element("root", "div", children(vec![parent])));
    let at = |id: &str| {
        let node = box_by_id(&tree, id);
        (node.x, node.y)
    };
    assert_eq!(at("root"), (0.0, 20.0));
    assert_eq!(at("t"), (0.0, 20.0));
    assert_eq!(at("f"), (0.0, 10.0));
    assert_eq!(at("a"), (0.0, 10.0));
}

#[test]
fn fixed_boxes_ignore_a_margin_that_moved_a_positioned_root() {
    // Chrome 161: a relative root moved down 30px by its child's joined top margin holds the
    // absolute box (`top: 0` at 30), while the fixed box with `top: 10px` stays at 10.
    let placed = |id: &str, position: &str, top: f64| {
        styled(
            element(id, "div", Vec::new()),
            vec![
                (P::Position, keyword(position)),
                (P::Top, px(top)),
                (P::Width, px(40.0)),
                (P::Height, px(30.0)),
            ],
        )
    };
    let parent = styled(
        element(
            "t",
            "div",
            children(vec![
                placed("f", "fixed", 10.0),
                placed("a", "absolute", 0.0),
            ]),
        ),
        vec![(P::MarginTop, px(30.0)), (P::Height, px(70.0))],
    );
    let root = styled(
        element("root", "div", children(vec![parent])),
        vec![(P::Position, keyword("relative")), (P::Height, px(160.0))],
    );
    let tree = layout_test_tree(root);
    let at = |id: &str| {
        let node = box_by_id(&tree, id);
        (node.x, node.y)
    };
    assert_eq!(at("root"), (0.0, 30.0));
    assert_eq!(at("t"), (0.0, 30.0));
    assert_eq!(at("f"), (0.0, 10.0));
    assert_eq!(at("a"), (0.0, 30.0));
}
