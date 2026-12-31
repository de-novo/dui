//! Percentages and percentage expressions in normal flow.

use super::*;
use crate::style::{FontUnitMetrics, LayoutEnvironment, length_expression_px};

#[test]
fn mixed_percentage_calc_evaluates_against_a_definite_basis() {
    use sm::LengthExpressionNode as N;
    let env = LayoutEnvironment {
        width: 500.0,
        height: 500.0,
        viewport_gutter: 0.0,
        root_font_size: 16.0,
        font_scale: 1.0,
        zoom: 1.0,
        dark: false,
        font: FontUnitMetrics::default(),
    };
    let dim = math_dimension;
    let sum = math_sum;
    let neg = math_negate;
    let eval = |node| length_expression_px(&node, env, 16.0, Some(200.0), None);
    // calc(100% - 1.5rem)
    assert_eq!(
        eval(sum(vec![
            dim(100.0, sm::LengthUnit::Percent),
            neg(dim(1.5, sm::LengthUnit::Rem)),
        ])),
        Some(176.0)
    );
    // calc((100% - 20px) / 2)
    assert_eq!(
        eval(N::Product {
            factors: vec![
                sum(vec![
                    dim(100.0, sm::LengthUnit::Percent),
                    neg(dim(20.0, sm::LengthUnit::Px)),
                ]),
                N::Invert {
                    value: Box::new(N::Number { value: 2.0 }),
                },
            ],
        }),
        Some(90.0)
    );
    // calc(min(100%, 150px) - 10px)
    assert_eq!(
        eval(sum(vec![
            N::Min {
                values: vec![
                    dim(100.0, sm::LengthUnit::Percent),
                    dim(150.0, sm::LengthUnit::Px),
                ],
            },
            neg(dim(10.0, sm::LengthUnit::Px)),
        ])),
        Some(140.0)
    );
    // round(down, 100% / 3, 1px)
    assert_eq!(
        eval(N::Round {
            strategy: sm::RoundStrategy::Down,
            value: Box::new(dim(100.0 / 3.0, sm::LengthUnit::Percent)),
            step: Box::new(dim(1.0, sm::LengthUnit::Px)),
        }),
        Some(66.0)
    );
    // calc(-3em + 100vh), resolved against the viewport rather than a basis.
    assert_eq!(
        length_expression_px(
            &sum(vec![
                neg(dim(3.0, sm::LengthUnit::Em)),
                dim(100.0, sm::LengthUnit::Vh),
            ]),
            env,
            16.0,
            Some(0.0),
            None,
        ),
        Some(452.0)
    );
}

/// CSS Flexbox 1 §9.8: an item that stretches across a column has the width of the column, so
/// a calculation in it has a basis. An item along a row has none.
#[test]
fn percentage_calc_resolves_in_a_row_that_stretches_across_a_column() {
    use sm::StyleProperty as P;
    let blocks = |direction: &str| {
        let mut block = element("block", "div", Vec::new());
        let share = |value, unit| sm::LengthExpressionNode::Dimension { value, unit };
        let expression = sm::LengthExpressionNode::Round {
            strategy: sm::RoundStrategy::Down,
            value: Box::new(sm::LengthExpressionNode::Sum {
                terms: vec![
                    share(20.0, sm::LengthUnit::Percent),
                    share(-1.6, sm::LengthUnit::Px),
                ],
            }),
            step: Box::new(share(1.0, sm::LengthUnit::Px)),
        };
        block.style.push(declaration(
            P::Width,
            sm::StyleValue::LengthExpression { expression },
        ));
        let flex = |id: &str, direction: &str, child| {
            let mut one = element(id, "div", vec![sm::Node::Element(child)]);
            one.style.extend([
                declaration(P::Display, keyword("flex")),
                declaration(P::Direction, keyword(direction)),
                declaration(P::Position, keyword("relative")),
            ]);
            one
        };
        let mut outer = flex("outer", direction, flex("row", "row", block));
        outer.style.push(declaration(P::Width, px(200.0)));
        let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(outer)]));
        box_by_id(&tree, "block").width
    };
    assert_eq!(blocks("column"), 38.0);
    assert_eq!(blocks("row"), 0.0);
}

#[test]
fn absolute_child_percentage_calc_resolves_after_containing_block_layout() {
    let mut parent = element("parent", "div", Vec::new());
    parent.style.extend([
        declaration(sm::StyleProperty::Position, keyword("relative")),
        declaration(sm::StyleProperty::Width, px(400.0)),
        declaration(sm::StyleProperty::Height, px(300.0)),
    ]);
    let mut child = element("child", "div", Vec::new());
    child.style.extend([
        declaration(sm::StyleProperty::Position, keyword("absolute")),
        declaration(sm::StyleProperty::Width, px(500.0)),
        declaration(
            sm::StyleProperty::MaxWidth,
            math_expression(math_sum(vec![
                math_dimension(100.0, sm::LengthUnit::Percent),
                math_negate(math_dimension(1.5, sm::LengthUnit::Rem)),
            ])),
        ),
    ]);
    parent.children.push(sm::Node::Element(child));
    let tree = layout_test_tree(parent);
    let child_box = box_by_id(&tree, "child");
    assert!((child_box.width - 376.0).abs() < 0.01, "{child_box:?}");
    assert!(child_box.unresolved.is_empty(), "{child_box:?}");
}

#[test]
fn absolute_percentage_calc_stays_unresolved_when_containing_width_is_unproven() {
    let mut parent = element("parent", "div", Vec::new());
    parent.style.extend([
        declaration(sm::StyleProperty::Position, keyword("relative")),
        declaration(
            sm::StyleProperty::Width,
            sm::StyleValue::Unresolved {
                reason: "test unresolved width".to_owned(),
                text: "var(--missing-width)".to_owned(),
                refinement: None,
            },
        ),
        declaration(sm::StyleProperty::Height, px(300.0)),
    ]);
    let mut child = element("child", "div", Vec::new());
    child.style.extend([
        declaration(sm::StyleProperty::Position, keyword("absolute")),
        declaration(sm::StyleProperty::Width, px(500.0)),
        declaration(
            sm::StyleProperty::MaxWidth,
            math_expression(math_sum(vec![
                math_dimension(100.0, sm::LengthUnit::Percent),
                math_negate(math_dimension(1.5, sm::LengthUnit::Rem)),
            ])),
        ),
    ]);
    parent.children.push(sm::Node::Element(child));
    let tree = layout_test_tree(parent);
    let child_box = box_by_id(&tree, "child");
    assert!(
        child_box
            .unresolved
            .iter()
            .any(|entry| entry.starts_with("maxWidth:")),
        "{child_box:?}"
    );
}

#[test]
fn flow_height_uses_constrained_content_box_before_laying_out_descendants() {
    use sm::StyleProperty as P;
    for (sizing, min, max, expected) in [
        ("border-box", 0.0, 100.0, 24.0),
        ("content-box", 0.0, 100.0, 31.0),
        ("border-box", 40.0, 100.0, 32.0),
        ("border-box", 0.0, 30.0, 22.0),
        ("border-box", 36.0, 30.0, 28.0),
        ("border-box", 0.0, 5.0, 0.0),
    ] {
        let mut inner = element("inner", "div", vec![]);
        inner
            .style
            .push(declaration(P::Height, flow_calc("calc(50% + 1px)")));
        let mut child = element("child", "div", vec![sm::Node::Element(inner)]);
        child
            .style
            .push(declaration(P::Height, flow_calc("calc(100% - 1px)")));
        let mut parent = element("parent", "div", vec![sm::Node::Element(child)]);
        parent.style.extend([
            declaration(P::BoxSizing, keyword(sizing)),
            declaration(P::Height, px(32.0)),
            declaration(P::MinHeight, px(min)),
            declaration(P::MaxHeight, px(max)),
            declaration(P::PaddingTop, px(3.0)),
            declaration(P::PaddingBottom, px(3.0)),
            declaration(P::BorderBottomStyle, keyword("solid")),
            declaration(P::BorderBottomWidth, px(1.0)),
        ]);
        let tree = layout_test_tree(parent);
        for (id, h) in [("child", expected), ("inner", expected * 0.5 + 1.0)] {
            let node = box_by_id(&tree, id);
            assert!(
                node.unresolved.is_empty() && (node.height - h).abs() < 0.01,
                "{sizing} {min} {max} {id}: {node:?}"
            );
        }
    }
}

#[test]
fn flow_height_rejects_unproven_bases_and_unknown_cascade_values() {
    use sm::StyleProperty as P;
    let relative_clamp = sm::StyleValue::Clamp {
        min: sm::Length {
            value: 10.0,
            unit: sm::LengthUnit::Px,
        },
        preferred: sm::Length {
            value: 50.0,
            unit: sm::LengthUnit::Percent,
        },
        max: sm::Length {
            value: 80.0,
            unit: sm::LengthUnit::Px,
        },
    };
    for (height, extra, child) in [
        (relative_clamp.clone(), None, flow_calc("calc(100% - 1px)")),
        (
            px(50.0),
            Some(declaration(P::MaxHeight, relative_clamp.clone())),
            flow_calc("calc(100% - 1px)"),
        ),
        (
            px(50.0),
            Some(declaration(P::PaddingBottom, relative_clamp)),
            flow_calc("calc(100% - 1px)"),
        ),
        (keyword("auto"), None, flow_calc("calc(100% - 1px)")),
        (keyword("auto"), None, flow_calc("calc(max(100%, 24px))")),
        (
            length(80.0, sm::LengthUnit::Percent),
            None,
            flow_calc("calc(100% - 1px)"),
        ),
        (
            px(50.0),
            Some(declaration(
                P::PaddingTop,
                length(10.0, sm::LengthUnit::Percent),
            )),
            flow_calc("calc(100% - 1px)"),
        ),
        (
            px(50.0),
            Some(declaration(
                P::MaxHeight,
                length(75.0, sm::LengthUnit::Percent),
            )),
            flow_calc("calc(100% - 1px)"),
        ),
        (
            px(50.0),
            Some(declaration(
                P::BorderBottomWidth,
                flow_calc("calc(var(--gap))"),
            )),
            flow_calc("calc(100% - 1px)"),
        ),
        (px(50.0), None, flow_calc("calc(100% - var(--gap))")),
        (
            px(50.0),
            None,
            sm::StyleValue::Unresolved {
                reason: "unproven cascade".into(),
                text: "calc(100% - 1px)".into(),
                refinement: None,
            },
        ),
    ] {
        let mut item = element("item", "div", vec![]);
        item.style.push(declaration(P::Height, child));
        let mut parent = element("parent", "div", vec![sm::Node::Element(item)]);
        parent.style.extend([
            declaration(P::Height, height),
            declaration(P::BoxSizing, keyword("border-box")),
        ]);
        parent.style.extend(extra);
        let tree = layout_test_tree(parent);
        let node = box_by_id(&tree, "item");
        assert!(
            node.unresolved.iter().any(|e| e.starts_with("height:")),
            "{node:?}"
        );
    }
}

#[test]
fn flow_height_does_not_use_a_flex_items_provisional_main_size() {
    use sm::StyleProperty as P;
    for direction in ["row", "column", "column-reverse"] {
        let mut item = element("item", "div", vec![]);
        item.style
            .push(declaration(P::Height, flow_calc("calc(100% - 1px)")));
        let mut parent = displayed(
            element("parent", "div", vec![sm::Node::Element(item)]),
            "inline-flex",
        );
        parent.style.push(declaration(P::Height, px(40.0)));
        let mut outer = displayed(
            element("outer", "div", vec![sm::Node::Element(parent)]),
            "flex",
        );
        outer.style.extend([
            declaration(P::Height, px(20.0)),
            declaration(P::Direction, keyword(direction)),
        ]);
        let tree = layout_test_tree(outer);
        let node = box_by_id(&tree, "item");
        // The item of a column has shrunk to the 20 px of the column.
        let wanted = if direction == "row" { 39.0 } else { 19.0 };
        assert!(
            node.unresolved.is_empty() && (node.height - wanted).abs() < 0.01,
            "{node:?}"
        );
    }
}

#[test]
fn in_flow_percentage_max_width_resolves_against_the_containing_block_width() {
    let mut parent = element("parent", "div", Vec::new());
    parent.style.extend([
        declaration(sm::StyleProperty::Width, px(400.0)),
        declaration(sm::StyleProperty::Height, px(300.0)),
    ]);
    let mut child = element("child", "div", Vec::new());
    child.style.extend([
        declaration(sm::StyleProperty::Width, px(500.0)),
        declaration(
            sm::StyleProperty::MaxWidth,
            math_expression(math_sum(vec![
                math_dimension(100.0, sm::LengthUnit::Percent),
                math_negate(math_dimension(1.5, sm::LengthUnit::Rem)),
            ])),
        ),
    ]);
    parent.children.push(sm::Node::Element(child));
    let tree = layout_test_tree(parent);
    let child_box = box_by_id(&tree, "child");
    // CSS2 10.1: max-width percentages resolve against the containing
    // block width (400px), so calc(100% - 1.5rem) is 376px.
    assert!((child_box.width - 376.0).abs() < 0.01, "{child_box:?}");
    assert!(
        !child_box
            .unresolved
            .iter()
            .any(|entry| entry.starts_with("maxWidth:")),
        "{child_box:?}"
    );
}

/// The sizes are those of Chrome: `max-width` and `max-height` of 100% less a length.
#[test]
fn limits_with_a_percentage_resolve_in_boxes_of_a_definite_size() {
    use sm::StyleProperty as P;
    let less = |length: f64| {
        math_expression(math_sum(vec![
            math_dimension(100.0, sm::LengthUnit::Percent),
            math_dimension(-length, sm::LengthUnit::Px),
        ]))
    };
    let column = [
        declaration(P::Display, keyword("flex")),
        declaration(P::Direction, keyword("column")),
    ];
    let absolute = [declaration(P::Position, keyword("absolute"))];
    let floating = [declaration(P::Float, keyword("left"))];
    let framed = [
        declaration(P::PaddingTop, px(10.0)),
        declaration(P::PaddingStart, px(10.0)),
        declaration(P::BoxSizing, keyword("border-box")),
    ];
    let cases = [
        (
            "a column out of the flow",
            [&absolute[..], &column].concat(),
            (180.0, 90.0),
        ),
        ("a float", floating.to_vec(), (180.0, 90.0)),
        ("a column", column.to_vec(), (180.0, 90.0)),
        (
            "a column with padding",
            [&column[..], &framed].concat(),
            (170.0, 80.0),
        ),
    ];
    for (label, styles, expected) in cases {
        let mut child = element("child", "div", Vec::new());
        child.style.extend([
            declaration(P::Width, px(300.0)),
            declaration(P::Height, px(300.0)),
            declaration(P::Shrink, sm::StyleValue::Number { value: 0.0 }),
            declaration(P::MaxWidth, less(20.0)),
            declaration(P::MaxHeight, less(30.0)),
        ]);
        let mut parent = element("parent", "div", vec![sm::Node::Element(child)]);
        parent.style.extend([
            declaration(P::Width, px(200.0)),
            declaration(P::Height, px(120.0)),
        ]);
        parent.style.extend(styles);
        let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(parent)]));
        let child = box_by_id(&tree, "child");
        let near =
            (child.width - expected.0).abs() < 0.01 && (child.height - expected.1).abs() < 0.01;
        assert!(near && child.unresolved.is_empty(), "{label}: {child:?}");
    }
}

/// A box outside the flow has a height that its content does not change: with both edges set,
/// or with a percentage. An expression in a child reads it like a plain percentage does. The
/// heights are the ones of Chrome 161.
#[test]
fn an_expression_reads_the_height_of_a_box_outside_the_flow() {
    let half = || math_dimension(50.0, sm::LengthUnit::Percent);
    let floor = || sm::LengthExpressionNode::Round {
        strategy: sm::RoundStrategy::Down,
        value: Box::new(half()),
        step: Box::new(math_dimension(1.0, sm::LengthUnit::Px)),
    };
    let less = || math_sum(vec![half(), math_dimension(-1.0, sm::LengthUnit::Px)]);
    let percent = |value| length(value, sm::LengthUnit::Percent);
    let edges = || vec![(sm::StyleProperty::Bottom, px(10.0))];
    let share = || vec![(sm::StyleProperty::Height, percent(80.0))];
    let height = |expression, sizes: Vec<_>, display: &str, between: bool| {
        let mut bar = element("bar", "div", vec![]);
        bar.style = vec![
            declaration(sm::StyleProperty::Height, math_expression(expression)),
            declaration(
                sm::StyleProperty::Shrink,
                sm::StyleValue::Number { value: 0.0 },
            ),
        ];
        let mut content = vec![sm::Node::Element(bar)];
        if between {
            let mut middle = element("middle", "div", content);
            middle.style = vec![declaration(sm::StyleProperty::Height, percent(50.0))];
            content = vec![sm::Node::Element(middle)];
        }
        let mut outer = element("outer", "div", content);
        outer.style = [
            (sm::StyleProperty::Position, keyword("absolute")),
            (sm::StyleProperty::Top, px(10.0)),
            (sm::StyleProperty::Width, px(20.0)),
            (sm::StyleProperty::Display, keyword(display)),
            (sm::StyleProperty::Direction, keyword("column")),
        ]
        .into_iter()
        .chain(sizes)
        .map(|(property, value)| declaration(property, value))
        .collect();
        let mut root = element("root", "div", vec![sm::Node::Element(outer)]);
        root.style = vec![
            declaration(sm::StyleProperty::Position, keyword("relative")),
            declaration(sm::StyleProperty::Height, px(101.0)),
        ];
        let tree = layout_test_tree(root);
        box_by_id(&tree, "bar").height
    };
    assert_eq!(height(floor(), edges(), "flex", false), 40.0);
    assert_eq!(height(floor(), edges(), "block", false), 40.0);
    assert_eq!(height(less(), edges(), "flex", false), 39.5);
    assert_eq!(height(floor(), share(), "flex", false), 40.0);
    assert_eq!(height(floor(), edges(), "block", true), 20.0);
}

/// The width of a box outside the flow can be the room between its left and right edges. The
/// widths are the ones of Chrome 161 in a box of 200px.
#[test]
fn an_expression_reads_the_width_between_two_edges() {
    use sm::StyleProperty as P;
    let percent = |value| length(value, sm::LengthUnit::Percent);
    let sum = |share, more| {
        math_expression(math_sum(vec![
            math_dimension(share, sm::LengthUnit::Percent),
            math_dimension(more, sm::LengthUnit::Px),
        ]))
    };
    let width = |left, bar, display: &str| {
        let mut inner = element("bar", "div", vec![]);
        inner.style = vec![declaration(P::Width, bar)];
        let mut outer = element("outer", "div", vec![sm::Node::Element(inner)]);
        outer.style = vec![
            declaration(P::Position, keyword("absolute")),
            declaration(P::Left, left),
            declaration(P::Right, px(0.0)),
            declaration(P::Height, px(40.0)),
            declaration(P::Display, keyword(display)),
        ];
        let mut root = element("root", "div", vec![sm::Node::Element(outer)]);
        root.style = vec![
            declaration(P::Position, keyword("relative")),
            declaration(P::Width, px(200.0)),
            declaration(P::Height, px(120.0)),
        ];
        box_by_id(&layout_test_tree(root), "bar").width
    };
    let near = |width: f64, wanted: f64| assert!((width - wanted).abs() < 1e-4, "{width}");
    for display in ["block", "flex"] {
        near(width(percent(60.0), percent(50.0), display), 40.0);
        near(width(sum(60.0, 6.0), percent(50.0), display), 37.0);
        near(width(percent(60.0), sum(50.0, -2.0), display), 38.0);
        near(width(sum(60.0, 6.0), sum(50.0, -2.0), display), 35.0);
    }
}

#[test]
fn a_percentage_waits_for_the_boxes_around_it() {
    use sm::StyleProperty as P;
    // calc(share% + more px)
    let sum = |share, more| {
        math_expression(math_sum(vec![
            math_dimension(share, sm::LengthUnit::Percent),
            math_dimension(more, sm::LengthUnit::Px),
        ]))
    };
    let half = || sum(50.0, 0.0);
    let boxes = |display: &str, outer: Vec<sm::StyleDeclaration>, levels: usize| {
        let mut inner = element("inner", "div", vec![]);
        inner.style = vec![
            declaration(P::Width, half()),
            declaration(P::Height, half()),
        ];
        for level in 0..levels {
            let mut around = element(
                &format!("around-{level}"),
                "div",
                vec![sm::Node::Element(inner)],
            );
            around.style = outer.clone();
            inner = around;
        }
        let mut root = element("root", "div", vec![sm::Node::Element(inner)]);
        root.style = vec![
            declaration(P::Display, keyword(display)),
            declaration(P::Direction, keyword("column")),
            declaration(P::Width, px(340.0)),
            declaration(P::Height, px(200.0)),
        ];
        let inner = box_by_id(&layout_test_tree(root), "inner").clone();
        (inner.width, inner.height)
    };
    let near = |found: f64, wanted: f64| assert!((found - wanted).abs() < 1e-3, "{found} {wanted}");
    for display in ["block", "flex"] {
        for (property, wanted) in [
            (P::Width, 60.0),
            (P::MarginEnd, 110.0),
            (P::MarginStart, 110.0),
            (P::PaddingStart, 110.0),
            (P::PaddingEnd, 110.0),
        ] {
            // Of the 340 px, the property takes 120: the width itself, or what is beside it.
            near(
                boxes(display, vec![declaration(property, sum(40.0, -16.0))], 1).0,
                wanted,
            );
        }
    }
    let height = vec![declaration(P::Height, sum(100.0, -44.0))];
    near(boxes("block", height.clone(), 1).1, 78.0);
    // An item of a column with a height has a definite one too, also when it had to shrink.
    near(boxes("flex", height, 1).1, 78.0);
    let tall = vec![
        declaration(P::Height, px(300.0)),
        declaration(P::MinHeight, px(0.0)),
    ];
    near(boxes("flex", tall, 1).1, 100.0);
    let shrunk = vec![declaration(P::Height, px(300.0))];
    near(boxes("flex", shrunk, 1).1, 100.0);
    let padded = vec![
        declaration(P::BoxSizing, keyword("border-box")),
        declaration(P::Height, px(200.0)),
        declaration(P::PaddingTop, sum(20.0, 2.0)),
    ];
    near(boxes("block", padded, 1).1, 65.0);
    // Boxes in each other settle from the outside in: 340, 326, 312, ...
    let margin = vec![declaration(P::MarginEnd, sum(0.0001, 13.99966))];
    assert!((boxes("block", margin, 12).0 - (340.0 - 12.0 * 14.0) / 2.0).abs() < 0.01);
}

/// Two items of 280 px share 200 px, or two of 40 px grow to it, and each holds a share of itself.
#[test]
fn a_share_of_a_flex_item_does_not_change_the_item() {
    use sm::StyleProperty as P;
    let share = |percent, more| {
        math_expression(math_sum(vec![
            math_dimension(percent, sm::LengthUnit::Percent),
            math_dimension(more, sm::LengthUnit::Px),
        ]))
    };
    for (direction, along) in [("row", P::Width), ("column", P::Height)] {
        for (own, more) in [(280.0, 10.0), (280.0, -10.0), (40.0, 10.0)] {
            let item = |name: &str| {
                let mut inner = element(&format!("inner-{name}"), "div", vec![]);
                inner.style = vec![declaration(along, share(100.0, more))];
                let mut item = element(name, "div", vec![sm::Node::Element(inner)]);
                item.style = vec![
                    declaration(along, px(own)),
                    declaration(P::Grow, sm::StyleValue::Number { value: 1.0 }),
                ];
                sm::Node::Element(item)
            };
            let mut root = element("root", "div", vec![item("one"), item("two")]);
            root.style = vec![
                declaration(P::Display, keyword("flex")),
                declaration(P::Direction, keyword(direction)),
                declaration(P::Width, px(200.0)),
                declaration(P::Height, px(200.0)),
            ];
            let tree = layout_test_tree(root);
            let size = |id: &str| {
                let found = box_by_id(&tree, id);
                if direction == "row" {
                    found.width
                } else {
                    found.height
                }
            };
            for name in ["one", "two"] {
                let inner = size(&format!("inner-{name}"));
                assert!(
                    (size(name) - 100.0).abs() < 0.01,
                    "{direction} {own} {}",
                    size(name)
                );
                assert!(
                    (inner - 100.0 - more).abs() < 0.01,
                    "{direction} {own} {inner}"
                );
            }
        }
    }
}

/// `height: 100%` from the page through a growing flex item and a row of a grid down to a box
/// that fills its container: each step has a definite height, so the last one has it too.
#[test]
fn a_full_height_goes_from_the_page_through_flex_and_grid() {
    use sm::StyleProperty as P;
    let full = || declaration(P::Height, length(100.0, sm::LengthUnit::Percent));
    let zero = |property| declaration(property, px(0.0));
    let word = |property, value| declaration(property, keyword(value));
    let fill = [P::Top, P::Right, P::Bottom, P::Left].map(zero);
    let fill = [vec![word(P::Position, "absolute")], fill.to_vec()].concat();
    let cell = block(
        "cell",
        vec![full(), word(P::Position, "relative")],
        vec![block("fill", fill, vec![])],
    );
    let rows = sm::StyleValue::Tracks {
        tracks: vec![
            sm::GridTrack::Fraction(sm::FractionTrack { fr: 1.0 }),
            sm::GridTrack::Keyword(sm::GridTrackKeyword::Auto),
        ],
    };
    let grid = vec![
        word(P::Display, "grid"),
        full(),
        declaration(P::GridTemplateRows, rows),
    ];
    let foot = block("foot", vec![declaration(P::Height, px(10.0))], vec![]);
    let grow = vec![
        declaration(P::Grow, sm::StyleValue::Number { value: 1.0 }),
        zero(P::FlexBasis),
        zero(P::MinHeight),
    ];
    let inner = block(
        "inner",
        vec![full()],
        vec![block("grid", grid, vec![cell, foot])],
    );
    let page = vec![
        word(P::Display, "flex"),
        word(P::Direction, "column"),
        full(),
    ];
    let tree = laid_out(block("page", page, vec![block("item", grow, vec![inner])]));
    let heights = ["page", "item", "inner", "grid", "cell", "fill"];
    let heights = heights.map(|id| box_by_id(&tree, id).height);
    assert_eq!(heights, [500.0, 500.0, 500.0, 500.0, 490.0, 490.0]);
}

/// A tab of `/dashboard/default-v1` of next-shadcn-admin at 1440x920: a list 32 px high with a
/// padding of 3 px, and in it a button with `height: calc(100% - 1px)`, a text and a positioned
/// box. In Chrome 159 the button is 25 px high at 3.5 px with `box-sizing: border-box`. Its text is
/// an anonymous item, which has no height of the button to wait for (CSS 2 §9.2.1.1).
#[test]
fn the_text_of_a_button_does_not_wait_for_the_height_of_the_button() {
    use sm::StyleProperty as P;
    let case = |list_height: sm::StyleValue, font_size: sm::StyleValue| {
        let mut line = element("line", "i", vec![]);
        line.style
            .push(declaration(P::Position, keyword("absolute")));
        let children = vec![text("text", "Tab"), sm::Node::Element(line)];
        let mut button = element("button", "button", children);
        button.style.extend([
            declaration(P::Display, keyword("inline-flex")),
            declaration(P::AlignItems, keyword("center")),
            declaration(P::Position, keyword("relative")),
            declaration(P::BoxSizing, keyword("border-box")),
            declaration(P::FontSize, font_size),
            declaration(P::Height, flow_calc("calc(100% - 1px)")),
        ]);
        let mut list = element("list", "div", vec![sm::Node::Element(button)]);
        list.style.extend([
            declaration(P::Display, keyword("flex")),
            declaration(P::AlignItems, keyword("center")),
            declaration(P::BoxSizing, keyword("border-box")),
            declaration(P::Height, list_height),
            declaration(P::PaddingTop, px(3.)),
            declaration(P::PaddingBottom, px(3.)),
        ]);
        let (tree, _) =
            layout_test_tree_facts(element("root", "div", vec![sm::Node::Element(list)]));
        let button = box_by_id(&tree, "button");
        let open = ["button", "text"].map(|id| box_by_id(&tree, id).unresolved.clone());
        (button.y, button.height, open)
    };
    assert_eq!(case(px(32.), px(14.)), (3.5, 25., [vec![], vec![]]));
    // The button keeps what is not known of its height, and the text what it inherits.
    let unknown = || unproven_test_length("unknown");
    let (_, _, [button, text]) = case(unknown(), px(14.));
    assert!(!button.is_empty() && text.is_empty(), "{button:?} {text:?}");
    let (_, _, [_, text]) = case(px(32.), unknown());
    assert!(
        text.iter().any(|entry| entry.starts_with("fontSize:")),
        "{text:?}"
    );
}
