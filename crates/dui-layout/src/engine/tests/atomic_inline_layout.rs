//! Atomic inline boxes laid out on their own.

use super::*;

#[test]
fn absolute_child_with_external_containing_block_inside_atomic_stays_unknown() {
    use sm::StyleProperty as P;
    let mut child = element("absolute-child", "div", Vec::new());
    child.style.extend([
        declaration(P::Position, keyword("absolute")),
        declaration(P::Width, px(10.0)),
        declaration(P::Height, px(10.0)),
        declaration(P::Top, px(20.0)),
        declaration(P::Left, px(30.0)),
    ]);
    let mut atomic = element("atomic", "span", vec![sm::Node::Element(child)]);
    atomic.style.extend([
        declaration(P::Display, keyword("inline-block")),
        declaration(P::Width, px(20.0)),
        declaration(P::Height, px(20.0)),
    ]);
    let mut outer = element(
        "outer",
        "div",
        vec![text("before", "before"), sm::Node::Element(atomic)],
    );
    outer.style.extend([
        declaration(P::Position, keyword("relative")),
        declaration(P::Width, px(100.0)),
        declaration(P::Height, px(100.0)),
        declaration(P::MarginTop, px(50.0)),
        declaration(P::MarginStart, px(100.0)),
    ]);
    let tree = layout_test_tree(outer);
    let child_box = box_by_id(&tree, "absolute-child");
    assert!(
        child_box.unresolved.iter().any(|entry| {
            entry.starts_with("position: absolute box inside an atomic inline box")
        }),
        "{child_box:?}"
    );
}

/// An icon button with a label for screen readers. Chrome 159 puts the label at 13.5px from both
/// edges of the button, whatever its containing block is: a box of 300 by 60, one of 200 by 200
/// and the page. With `top: 0` or `width: 10%` its place or its size follows that block.
#[test]
fn a_label_that_takes_nothing_from_its_containing_block_is_proven_in_an_atomic_box() {
    use sm::StyleProperty as P;
    let percent = |value| sm::StyleValue::Length {
        value,
        unit: sm::LengthUnit::Percent,
    };
    let label = |own: Vec<(P, sm::StyleValue)>, around: &[(P, sm::StyleValue)]| {
        let mut label = element("label", "span", vec![text("name", "Open menu")]);
        let mut style = std::collections::BTreeMap::from([
            (P::Position, keyword("absolute")),
            (P::Width, px(1.0)),
            (P::Height, px(1.0)),
            (P::MarginTop, px(-1.0)),
            (P::MarginBottom, px(-1.0)),
            (P::MarginStart, px(-1.0)),
            (P::MarginEnd, px(-1.0)),
            (P::OverflowX, keyword("hidden")),
            (P::OverflowY, keyword("hidden")),
        ]);
        style.extend(own);
        label.style.extend(
            style
                .into_iter()
                .map(|(name, value)| declaration(name, value)),
        );
        let mut icon = element("icon", "div", Vec::new());
        icon.style.extend([
            declaration(P::Width, px(16.0)),
            declaration(P::Height, px(10.0)),
        ]);
        let mut button = element(
            "button",
            "span",
            vec![sm::Node::Element(icon), sm::Node::Element(label)],
        );
        button.style.extend([
            declaration(P::Display, keyword("inline-flex")),
            declaration(P::AlignItems, keyword("center")),
            declaration(P::JustifyContent, keyword("center")),
            declaration(P::Width, px(28.0)),
            declaration(P::Height, px(28.0)),
        ]);
        let mut outer = element(
            "outer",
            "div",
            vec![text("before", "before"), sm::Node::Element(button)],
        );
        outer.style.extend(
            around
                .iter()
                .map(|(name, value)| declaration(*name, value.clone())),
        );
        let tree = layout_test_tree(outer);
        let (button, label) = (box_by_id(&tree, "button"), box_by_id(&tree, "label"));
        let external = label
            .unresolved
            .iter()
            .any(|entry| entry.contains("external containing block"));
        ((label.x - button.x, label.y - button.y), !external)
    };
    let positioned = |width: f64, height: f64| {
        [
            (P::Position, keyword("relative")),
            (P::Width, px(width)),
            (P::Height, px(height)),
        ]
    };
    for around in [
        &positioned(300.0, 60.0)[..],
        &positioned(200.0, 200.0)[..],
        &[],
    ] {
        assert_eq!(label(vec![], around), ((13.5, 13.5), true));
        // A border is always a length (CSS Backgrounds 3 §3.3), so it cannot follow the
        // containing block. Chrome 159: 11.5px with one of 2px, at all three.
        let border = [
            P::BorderTopWidth,
            P::BorderRightWidth,
            P::BorderBottomWidth,
            P::BorderLeftWidth,
        ]
        .map(|side| (side, px(2.0)));
        let border = [&border[..], &[(P::BorderStyle, keyword("solid"))]].concat();
        assert_eq!(label(border, around), ((11.5, 11.5), true));
    }
    let around = positioned(300.0, 60.0);
    for own in [
        (P::Top, px(0.0)),
        (P::Right, px(0.0)),
        (P::Width, percent(10.0)),
        (P::Height, keyword("auto")),
        (P::MarginStart, percent(10.0)),
        (P::MaxWidth, percent(10.0)),
        (P::MinHeight, keyword("fit")),
    ] {
        assert!(!label(vec![own.clone()], &around).1, "{own:?}");
    }
}

#[test]
fn fixed_child_inside_atomic_stays_unknown() {
    use sm::StyleProperty as P;
    let mut child = element("fixed-child", "div", Vec::new());
    child.style.extend([
        declaration(P::Position, keyword("fixed")),
        declaration(P::Width, px(10.0)),
        declaration(P::Height, px(10.0)),
    ]);
    let mut atomic = element("atomic", "span", vec![sm::Node::Element(child)]);
    atomic.style.extend([
        declaration(P::Display, keyword("inline-block")),
        declaration(P::Width, px(20.0)),
        declaration(P::Height, px(20.0)),
    ]);
    let tree = layout_test_tree(element("outer", "div", vec![sm::Node::Element(atomic)]));
    let child_box = box_by_id(&tree, "fixed-child");
    assert!(
        child_box
            .unresolved
            .iter()
            .any(|entry| { entry.starts_with("position: fixed box inside an atomic inline box") }),
        "{child_box:?}"
    );
}

#[test]
fn atomic_flex_item_explicit_height_is_not_the_text_line_height() {
    use sm::StyleProperty as P;
    // Chrome answers 29px for the explicit border-box height and places the item at
    // the container's 3px content edge. The inline token's text line height is only a
    // measurement input, never a replacement for the specified size.
    let tree = layout_test_tree(atomic_percentage_calc_tree(
        definite_flex_container(),
        vec![declaration(P::Height, px(29.0))],
        false,
    ));
    let parent = box_by_id(&tree, "parent");
    let probe = box_by_id(&tree, "probe");
    assert!(
        probe.unresolved.is_empty()
            && (probe.height - 29.0).abs() < 0.01
            && (probe.y - parent.y - 3.0).abs() < 0.01
            && parent.padding.top == 3.0
            && parent.padding.bottom == 3.0,
        "{probe:?} in {parent:?}"
    );
}

#[test]
fn inline_percentage_padding_and_inline_table_keep_unresolved_evidence() {
    use sm::StyleProperty as P;
    fn literal(value: &str) -> sm::Expr {
        sm::Expr::Literal {
            value: serde_json::Value::String(value.to_owned()),
        }
    }
    let mut span = element("span", "span", vec![text("span-text", "x")]);
    span.style.extend([
        declaration(P::Display, keyword("inline")),
        declaration(P::PaddingStart, length(10.0, sm::LengthUnit::Percent)),
    ]);
    let mut icon = element("icon", "svg", Vec::new());
    icon.props.insert("width".to_owned(), literal("16"));
    icon.props.insert("height".to_owned(), literal("16"));
    icon.props
        .insert("viewBox".to_owned(), literal("0 0 16 16"));
    icon.style.extend([
        declaration(P::Display, keyword("inline-block")),
        declaration(P::PaddingTop, length(10.0, sm::LengthUnit::Percent)),
    ]);
    let root = element(
        "root",
        "div",
        vec![sm::Node::Element(span), sm::Node::Element(icon)],
    );
    let tree = layout_test_tree(root);
    for id in ["span", "icon"] {
        let node = box_by_id(&tree, id);
        assert!(
            node.unresolved.iter().any(|entry| {
                entry == "padding: percentage padding in inline content is not proven"
            }),
            "{id}: {node:?}"
        );
    }
}

fn atomic_input_line(container: sm::Element) -> sm::Element {
    element(
        "line",
        "div",
        vec![sm::Node::Element(container), text("after", "next")],
    )
}

fn atomic_input_child(id: &str, style: Vec<sm::StyleDeclaration>) -> sm::Element {
    let mut child = element(id, "div", Vec::new());
    child.style.extend(style);
    child
}

#[test]
fn atomic_inline_child_specified_width_is_honored() {
    use sm::StyleProperty as P;
    for display in ["inline-flex", "inline-block"] {
        let child = atomic_input_child(
            "probe",
            vec![
                declaration(P::Width, px(42.0)),
                declaration(P::Height, px(20.0)),
            ],
        );
        let mut container = element("container", "div", vec![sm::Node::Element(child)]);
        container
            .style
            .push(declaration(P::Display, keyword(display)));
        let tree = layout_test_tree(atomic_input_line(container));
        let probe = box_by_id(&tree, "probe");
        let container = box_by_id(&tree, "container");
        assert!(
            probe.unresolved.is_empty()
                && (probe.width - 42.0).abs() < 0.01
                && (probe.height - 20.0).abs() < 0.01
                && (container.width - 42.0).abs() < 0.01
                && (container.height - 20.0).abs() < 0.01,
            "{display}: {probe:?} in {container:?}"
        );
    }
}

#[test]
fn nested_atomic_inline_boxes_use_independent_layouts() {
    use sm::StyleProperty as P;
    let innermost = atomic_input_child(
        "innermost",
        vec![
            declaration(P::Width, px(30.0)),
            declaration(P::Height, px(20.0)),
        ],
    );
    let mut inner = element("inner", "span", vec![sm::Node::Element(innermost)]);
    inner
        .style
        .push(declaration(P::Display, keyword("inline-block")));
    let mut outer = element("outer", "span", vec![sm::Node::Element(inner)]);
    outer
        .style
        .push(declaration(P::Display, keyword("inline-block")));
    let tree = layout_test_tree(atomic_input_line(outer));
    let outer_box = box_by_id(&tree, "outer");
    let inner_box = box_by_id(&tree, "inner");
    let innermost_box = box_by_id(&tree, "innermost");
    assert!(
        outer_box.unresolved.is_empty()
            && inner_box.unresolved.is_empty()
            && innermost_box.unresolved.is_empty()
            && (outer_box.width - 30.0).abs() < 0.01
            // The boxes stand on the baseline, and the strut reaches below it.
            && (outer_box.height - 23.84).abs() < 0.01
            && (inner_box.width - 30.0).abs() < 0.01
            && (innermost_box.width - 30.0).abs() < 0.01,
        "{outer_box:?} {inner_box:?} {innermost_box:?}"
    );
}

#[test]
fn atomic_inline_percentless_calc_width_is_honored() {
    use sm::StyleProperty as P;
    let child = atomic_input_child(
        "probe",
        vec![
            declaration(P::Width, px(5.0)),
            declaration(P::Height, px(9.0)),
        ],
    );
    let mut container = element("container", "div", vec![sm::Node::Element(child)]);
    container.style.extend([
        declaration(P::Display, keyword("inline-block")),
        declaration(
            P::Width,
            math_expression(math_sum(vec![
                math_dimension(10.0, sm::LengthUnit::Px),
                math_dimension(20.0, sm::LengthUnit::Px),
            ])),
        ),
    ]);
    let tree = layout_test_tree(atomic_input_line(container));
    let container = box_by_id(&tree, "container");
    assert!(
        container.unresolved.is_empty() && (container.width - 30.0).abs() < 0.01,
        "{container:?}"
    );
}

#[test]
fn atomic_inline_percentless_calc_width_does_not_shrink_to_the_line() {
    use sm::StyleProperty as P;
    let child = atomic_input_child(
        "probe",
        vec![
            declaration(P::Width, px(5.0)),
            declaration(P::Height, px(9.0)),
        ],
    );
    let mut container = element("container", "div", vec![sm::Node::Element(child)]);
    container.style.extend([
        declaration(P::Display, keyword("inline-block")),
        declaration(
            P::Width,
            math_expression(math_sum(vec![
                math_dimension(80.0, sm::LengthUnit::Px),
                math_dimension(20.0, sm::LengthUnit::Px),
            ])),
        ),
    ]);
    let mut line = atomic_input_line(container);
    line.style.push(declaration(P::Width, px(80.0)));
    let tree = layout_test_tree(line);
    let container = box_by_id(&tree, "container");
    assert!(
        container.unresolved.is_empty() && (container.width - 100.0).abs() < 0.01,
        "{container:?}"
    );
}

#[test]
fn atomic_inline_percentless_calc_height_is_honored() {
    use sm::StyleProperty as P;
    let child = atomic_input_child(
        "probe",
        vec![
            declaration(P::Width, px(5.0)),
            declaration(P::Height, px(9.0)),
        ],
    );
    let mut container = element("container", "div", vec![sm::Node::Element(child)]);
    container.style.extend([
        declaration(P::Display, keyword("inline-block")),
        declaration(
            P::Height,
            math_expression(math_sum(vec![
                math_dimension(20.0, sm::LengthUnit::Px),
                math_dimension(10.0, sm::LengthUnit::Px),
            ])),
        ),
    ]);
    let tree = layout_test_tree(atomic_input_line(container));
    let container = box_by_id(&tree, "container");
    assert!(
        container.unresolved.is_empty() && (container.height - 30.0).abs() < 0.01,
        "{container:?}"
    );
}

#[test]
fn atomic_inline_percentage_calc_width_uses_the_proven_line_width() {
    use sm::StyleProperty as P;
    let child = atomic_input_child(
        "probe",
        vec![
            declaration(P::Width, px(5.0)),
            declaration(P::Height, px(9.0)),
        ],
    );
    let mut container = element("container", "div", vec![sm::Node::Element(child)]);
    container.style.extend([
        declaration(P::Display, keyword("inline-block")),
        declaration(
            P::Width,
            math_expression(math_sum(vec![
                math_dimension(50.0, sm::LengthUnit::Percent),
                math_dimension(10.0, sm::LengthUnit::Px),
            ])),
        ),
    ]);
    let mut line = atomic_input_line(container);
    line.style.push(declaration(P::Width, px(100.0)));
    let tree = layout_test_tree(line);
    let container = box_by_id(&tree, "container");
    // CSS2 10.1: the percentage resolves against the containing block
    // width, which the atomic replay proves as the 100px line width.
    assert!(
        container.unresolved.is_empty() && (container.width - 60.0).abs() < 0.01,
        "{container:?}"
    );
}

#[test]
fn atomic_inline_child_percentage_sizes_use_the_atomic_content_box() {
    use sm::StyleProperty as P;
    let child = atomic_input_child(
        "probe",
        vec![
            declaration(P::Width, length(50.0, sm::LengthUnit::Percent)),
            declaration(P::Height, length(50.0, sm::LengthUnit::Percent)),
        ],
    );
    let mut container = element("container", "div", vec![sm::Node::Element(child)]);
    container.style.extend([
        declaration(P::Display, keyword("inline-block")),
        declaration(P::Width, px(100.0)),
        declaration(P::Height, px(50.0)),
    ]);
    let tree = layout_test_tree(atomic_input_line(container));
    let probe = box_by_id(&tree, "probe");
    assert!(
        probe.unresolved.is_empty()
            && (probe.width - 50.0).abs() < 0.01
            && (probe.height - 25.0).abs() < 0.01,
        "{probe:?}"
    );
}

#[test]
fn atomic_inline_child_percentless_calc_sizes_are_honored() {
    use sm::StyleProperty as P;
    let child = atomic_input_child(
        "probe",
        vec![
            declaration(P::Width, flow_calc("calc(30px + 12px)")),
            declaration(P::Height, flow_calc("calc(10px + 10px)")),
        ],
    );
    let mut container = element("container", "div", vec![sm::Node::Element(child)]);
    container
        .style
        .push(declaration(P::Display, keyword("inline-flex")));
    let tree = layout_test_tree(atomic_input_line(container));
    let probe = box_by_id(&tree, "probe");
    assert!(
        probe.unresolved.is_empty()
            && (probe.width - 42.0).abs() < 0.01
            && (probe.height - 20.0).abs() < 0.01,
        "{probe:?}"
    );
}

#[test]
fn atomic_inline_shrink_to_fit_uses_the_containing_block_for_percentage_padding() {
    use sm::StyleProperty as P;
    // CSS2 §10.1 resolves percentage padding against the containing block's width.
    // That width is 100px here, so 10% + 10% leaves 80px of the shrink-to-fit
    // available inline size (CSS2 §10.3.9); the border box fills exactly 100px.
    let mut container = element(
        "container",
        "span",
        vec![text(
            "container-text",
            "aaaaaa aaaaaa aaaaaa aaaaaa aaaaaa aaaaaa aaaaaa aaaaaa",
        )],
    );
    container.style.extend([
        declaration(P::Display, keyword("inline-block")),
        declaration(P::PaddingStart, length(10.0, sm::LengthUnit::Percent)),
        declaration(P::PaddingEnd, length(10.0, sm::LengthUnit::Percent)),
    ]);
    let mut line = element("line", "div", vec![sm::Node::Element(container)]);
    line.style.push(declaration(P::Width, px(100.0)));
    let tree = layout_test_tree(line);
    let container = box_by_id(&tree, "container");
    assert!(
        container.unresolved.is_empty()
            && (container.width - 100.0).abs() < 0.01
            && (container.padding.left - 10.0).abs() < 0.01
            && (container.padding.right - 10.0).abs() < 0.01
            && container
                .text_lines
                .iter()
                .all(|line| line.x + line.width <= 90.01),
        "{container:?}"
    );
}

#[test]
fn atomic_inline_border_width_shorthand_does_not_expand_shrink_to_fit_width() {
    use sm::StyleProperty as P;
    let child = atomic_input_child(
        "probe",
        vec![
            declaration(P::Width, px(10.0)),
            declaration(P::Height, px(20.0)),
        ],
    );
    let mut container = element("container", "div", vec![sm::Node::Element(child)]);
    container.style.extend([
        declaration(P::Display, keyword("inline-block")),
        declaration(P::BorderStyle, keyword("solid")),
        declaration(P::BorderWidth, px(2.0)),
    ]);
    let tree = layout_test_tree(atomic_input_line(container));
    let probe = box_by_id(&tree, "probe");
    let container = box_by_id(&tree, "container");
    assert!(
        probe.unresolved.is_empty()
            && container.unresolved.is_empty()
            && (container.width - 14.0).abs() < 0.01
            && (container.height - 24.0).abs() < 0.01
            && (probe.x - container.x - 2.0).abs() < 0.01
            && (probe.y - container.y - 2.0).abs() < 0.01,
        "{probe:?} in {container:?}"
    );
}

#[test]
fn atomic_inline_child_minimum_sizes_are_honored() {
    use sm::StyleProperty as P;
    let child = atomic_input_child(
        "probe",
        vec![
            declaration(P::Width, px(20.0)),
            declaration(P::Height, px(10.0)),
            declaration(P::MinWidth, px(35.0)),
            declaration(P::MinHeight, px(25.0)),
        ],
    );
    let mut container = element("container", "div", vec![sm::Node::Element(child)]);
    container
        .style
        .push(declaration(P::Display, keyword("inline-flex")));
    let tree = layout_test_tree(atomic_input_line(container));
    let probe = box_by_id(&tree, "probe");
    assert!(
        probe.unresolved.is_empty()
            && (probe.width - 35.0).abs() < 0.01
            && (probe.height - 25.0).abs() < 0.01,
        "{probe:?}"
    );
}

#[test]
fn atomic_inline_child_maximum_sizes_are_honored() {
    use sm::StyleProperty as P;
    let child = atomic_input_child(
        "probe",
        vec![
            declaration(P::Width, px(50.0)),
            declaration(P::Height, px(40.0)),
            declaration(P::MaxWidth, px(30.0)),
            declaration(P::MaxHeight, px(22.0)),
        ],
    );
    let mut container = element("container", "div", vec![sm::Node::Element(child)]);
    container
        .style
        .push(declaration(P::Display, keyword("inline-flex")));
    let tree = layout_test_tree(atomic_input_line(container));
    let probe = box_by_id(&tree, "probe");
    assert!(
        probe.unresolved.is_empty()
            && (probe.width - 30.0).abs() < 0.01
            && (probe.height - 22.0).abs() < 0.01,
        "{probe:?}"
    );
}

#[test]
fn atomic_inline_child_margin_padding_and_border_are_honored() {
    use sm::StyleProperty as P;
    let child = atomic_input_child(
        "probe",
        vec![
            declaration(P::Width, px(20.0)),
            declaration(P::Height, px(10.0)),
            declaration(P::MarginStart, px(6.0)),
            declaration(P::MarginEnd, px(7.0)),
            declaration(P::MarginTop, px(8.0)),
            declaration(P::MarginBottom, px(9.0)),
            declaration(P::PaddingStart, px(2.0)),
            declaration(P::PaddingEnd, px(3.0)),
            declaration(P::PaddingTop, px(4.0)),
            declaration(P::PaddingBottom, px(5.0)),
            declaration(P::BorderStyle, keyword("solid")),
            declaration(P::BorderLeftWidth, px(1.0)),
            declaration(P::BorderRightWidth, px(1.0)),
            declaration(P::BorderTopWidth, px(1.0)),
            declaration(P::BorderBottomWidth, px(1.0)),
        ],
    );
    let mut container = element("container", "div", vec![sm::Node::Element(child)]);
    container
        .style
        .push(declaration(P::Display, keyword("inline-flex")));
    let tree = layout_test_tree(atomic_input_line(container));
    let probe = box_by_id(&tree, "probe");
    let container = box_by_id(&tree, "container");
    // content-box width/height plus 7px horizontal and 11px vertical extras;
    // the flex container's content box is sized by the item's margin box.
    assert!(
        probe.unresolved.is_empty()
            && (probe.width - 27.0).abs() < 0.01
            && (probe.height - 21.0).abs() < 0.01
            && (probe.x - container.x - 6.0).abs() < 0.01
            && (probe.y - container.y - 8.0).abs() < 0.01
            && probe.padding.left == 2.0
            && probe.padding.right == 3.0
            && probe.padding.top == 4.0
            && probe.padding.bottom == 5.0
            && probe.border.left == 1.0
            && probe.border.top == 1.0
            && (container.width - 40.0).abs() < 0.01
            && (container.height - 38.0).abs() < 0.01,
        "{probe:?} in {container:?}"
    );
}

#[test]
fn atomic_inline_row_flex_item_sizing_is_honored() {
    use sm::StyleProperty as P;
    let grow = atomic_input_child(
        "grow",
        vec![
            declaration(P::Grow, sm::StyleValue::Number { value: 1.0 }),
            declaration(P::FlexBasis, length(0.0, sm::LengthUnit::Percent)),
            declaration(P::Height, px(10.0)),
        ],
    );
    let fixed = atomic_input_child(
        "fixed",
        vec![
            declaration(P::Width, px(20.0)),
            declaration(P::Height, px(10.0)),
        ],
    );
    let mut container = element(
        "container",
        "div",
        vec![sm::Node::Element(grow), sm::Node::Element(fixed)],
    );
    container.style.extend([
        declaration(P::Display, keyword("inline-flex")),
        declaration(P::Width, px(100.0)),
    ]);
    let tree = layout_test_tree(atomic_input_line(container));
    let grow = box_by_id(&tree, "grow");
    let fixed = box_by_id(&tree, "fixed");
    assert!(
        grow.unresolved.is_empty()
            && fixed.unresolved.is_empty()
            && (grow.width - 80.0).abs() < 0.01
            && (fixed.width - 20.0).abs() < 0.01
            && (fixed.x - grow.x - 80.0).abs() < 0.01,
        "{grow:?} and {fixed:?}"
    );
}

#[test]
fn atomic_inline_column_flex_item_sizing_is_honored() {
    use sm::StyleProperty as P;
    let grow = atomic_input_child(
        "grow",
        vec![
            declaration(P::Grow, sm::StyleValue::Number { value: 1.0 }),
            declaration(P::FlexBasis, length(0.0, sm::LengthUnit::Percent)),
            declaration(P::Width, px(10.0)),
        ],
    );
    let fixed = atomic_input_child(
        "fixed",
        vec![
            declaration(P::Width, px(10.0)),
            declaration(P::Height, px(30.0)),
        ],
    );
    let mut container = element(
        "container",
        "div",
        vec![sm::Node::Element(grow), sm::Node::Element(fixed)],
    );
    container.style.extend([
        declaration(P::Display, keyword("inline-flex")),
        declaration(P::Direction, keyword("column")),
        declaration(P::Height, px(100.0)),
    ]);
    let tree = layout_test_tree(atomic_input_line(container));
    let grow = box_by_id(&tree, "grow");
    let fixed = box_by_id(&tree, "fixed");
    assert!(
        grow.unresolved.is_empty()
            && fixed.unresolved.is_empty()
            && (grow.height - 70.0).abs() < 0.01
            && (fixed.height - 30.0).abs() < 0.01
            && (fixed.y - grow.y - 70.0).abs() < 0.01,
        "{grow:?} and {fixed:?}"
    );
}

#[test]
fn atomic_inline_grid_item_size_is_honored() {
    use sm::StyleProperty as P;
    let child = atomic_input_child(
        "probe",
        vec![
            declaration(P::Width, px(40.0)),
            declaration(P::Height, px(20.0)),
        ],
    );
    let mut container = element("container", "div", vec![sm::Node::Element(child)]);
    container.style.extend([
        declaration(P::Display, keyword("inline-grid")),
        declaration(P::GridTemplateColumns, fixed_grid_tracks(&[50.0])),
        declaration(P::GridTemplateRows, fixed_grid_tracks(&[25.0])),
    ]);
    let tree = layout_test_tree(atomic_input_line(container));
    let probe = box_by_id(&tree, "probe");
    let container = box_by_id(&tree, "container");
    assert!(
        probe.unresolved.is_empty()
            && (probe.width - 40.0).abs() < 0.01
            && (probe.height - 20.0).abs() < 0.01
            && (container.width - 50.0).abs() < 0.01
            && (container.height - 25.0).abs() < 0.01,
        "{probe:?} in {container:?}"
    );
}

#[test]
fn absolutely_positioned_flex_child_inside_inline_flex_button_has_a_box() {
    let mut badge = element("badge", "span", vec![text("badge-text", "2")]);
    badge.style = vec![
        declaration(sm::StyleProperty::Display, keyword("flex")),
        declaration(sm::StyleProperty::Position, keyword("absolute")),
        declaration(sm::StyleProperty::Width, px(20.0)),
        declaration(sm::StyleProperty::Height, px(20.0)),
        declaration(sm::StyleProperty::Top, px(-4.0)),
        declaration(sm::StyleProperty::Right, px(-4.0)),
    ];
    let mut button = element(
        "button",
        "button",
        vec![text("button-text", "Open"), sm::Node::Element(badge)],
    );
    button.style = vec![
        declaration(sm::StyleProperty::Display, keyword("inline-flex")),
        declaration(sm::StyleProperty::Position, keyword("relative")),
        declaration(sm::StyleProperty::Width, px(40.0)),
        declaration(sm::StyleProperty::Height, px(24.0)),
        declaration(sm::StyleProperty::PaddingStart, px(5.0)),
        declaration(sm::StyleProperty::PaddingEnd, px(5.0)),
        declaration(sm::StyleProperty::PaddingTop, px(3.0)),
        declaration(sm::StyleProperty::PaddingBottom, px(3.0)),
    ];
    let root = element("root", "div", vec![sm::Node::Element(button)]);
    let tree = layout_test_tree(root);
    let badge_box = box_by_id(&tree, "badge");
    assert_eq!(badge_box.width, 20.0, "{badge_box:?}");
    assert_eq!(badge_box.height, 20.0, "{badge_box:?}");
    assert_eq!(badge_box.x, 34.0, "{badge_box:?}");
    assert_eq!(badge_box.y, -4.0, "{badge_box:?}");
}
