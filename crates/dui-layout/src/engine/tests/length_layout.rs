//! Font relative lengths and length expressions.

use super::*;
use crate::style::{FontUnitMetrics, LayoutEnvironment, length_expression_px};

#[test]
fn font_relative_lengths_resolve_from_measurer_metrics() {
    let mut wide = element("ch-width", "div", Vec::new());
    wide.style.push(declaration(
        sm::StyleProperty::Width,
        length(10.0, sm::LengthUnit::Ch),
    ));
    wide.style.push(declaration(
        sm::StyleProperty::Height,
        length(2.0, sm::LengthUnit::Lh),
    ));
    let mut water = element("ic-width", "div", Vec::new());
    water.style.push(declaration(
        sm::StyleProperty::Width,
        length(3.0, sm::LengthUnit::Ic),
    ));
    water
        .style
        .push(declaration(sm::StyleProperty::Height, px(1.0)));
    let mut root = element(
        "root",
        "div",
        vec![sm::Node::Element(wide), sm::Node::Element(water)],
    );
    root.style
        .push(declaration(sm::StyleProperty::FontSize, px(10.0)));
    let tree = layout_test_tree(root);
    let ch = box_by_id(&tree, "ch-width");
    assert!((ch.width - 52.0).abs() < 0.001, "{ch:?}");
    assert!((ch.height - 24.0).abs() < 0.001, "{ch:?}");
    let ic = box_by_id(&tree, "ic-width");
    assert!((ic.width - 30.0).abs() < 0.001, "{ic:?}");
}

#[test]
fn root_line_height_unit_uses_the_root_computed_line_height() {
    let mut child = element("rlh-width", "div", Vec::new());
    child.style.push(declaration(
        sm::StyleProperty::Width,
        length(2.0, sm::LengthUnit::Rlh),
    ));
    child
        .style
        .push(declaration(sm::StyleProperty::Height, px(1.0)));
    let mut root = element("root", "div", vec![sm::Node::Element(child)]);
    root.style
        .push(declaration(sm::StyleProperty::FontSize, px(10.0)));
    root.style
        .push(declaration(sm::StyleProperty::LineHeight, px(15.0)));
    let tree = layout_test_tree(root);
    let child = box_by_id(&tree, "rlh-width");
    assert!((child.width - 30.0).abs() < 0.001, "{child:?}");
}

#[test]
fn percentless_font_calc_resolves_after_layout() {
    let mut child = element("calc-ch", "div", Vec::new());
    child.style.extend([
        declaration(
            sm::StyleProperty::Width,
            math_expression(math_sum(vec![
                math_dimension(2.0, sm::LengthUnit::Ch),
                math_dimension(4.0, sm::LengthUnit::Px),
            ])),
        ),
        declaration(sm::StyleProperty::Height, px(1.0)),
    ]);
    let mut root = element("root", "div", vec![sm::Node::Element(child)]);
    root.style
        .push(declaration(sm::StyleProperty::FontSize, px(10.0)));
    let tree = layout_test_tree(root);
    let child = box_by_id(&tree, "calc-ch");
    assert!((child.width - 14.4).abs() < 0.001, "{child:?}");
    assert!(child.unresolved.is_empty(), "{child:?}");
}

#[test]
fn percentless_font_viewport_calc_resolves_for_normal_flow_height() {
    let mut child = element("calc-vh-em", "div", Vec::new());
    child.style.push(declaration(
        sm::StyleProperty::Height,
        math_expression(math_sum(vec![
            math_negate(math_dimension(3.0, sm::LengthUnit::Em)),
            math_dimension(100.0, sm::LengthUnit::Vh),
        ])),
    ));
    let root = element("root", "div", vec![sm::Node::Element(child)]);
    let tree = layout_test_tree(root);
    let child = box_by_id(&tree, "calc-vh-em");
    assert!((child.height - 452.0).abs() < 0.001, "{child:?}");
    assert!(child.unresolved.is_empty(), "{child:?}");
}

#[test]
fn percentless_font_viewport_calc_survives_flex_row_relayout() {
    let mut child = element("calc-vh-em-flex", "div", Vec::new());
    child.style.extend([
        declaration(
            sm::StyleProperty::Height,
            math_expression(math_sum(vec![
                math_negate(math_dimension(3.0, sm::LengthUnit::Em)),
                math_dimension(100.0, sm::LengthUnit::Vh),
            ])),
        ),
        declaration(sm::StyleProperty::FlexBasis, keyword("auto")),
    ]);
    let mut sibling = element("tall-sibling", "div", Vec::new());
    sibling.style.extend([
        declaration(sm::StyleProperty::Width, px(10.0)),
        declaration(sm::StyleProperty::Height, px(490.0)),
    ]);
    let mut root = element(
        "root",
        "div",
        vec![sm::Node::Element(child), sm::Node::Element(sibling)],
    );
    root.style
        .push(declaration(sm::StyleProperty::Display, keyword("flex")));
    let tree = layout_test_tree(root);
    let child = box_by_id(&tree, "calc-vh-em-flex");
    assert!((child.height - 452.0).abs() < 0.001, "{child:?}");
    assert!(child.unresolved.is_empty(), "{child:?}");
}

#[test]
fn percentless_calc_height_is_a_definite_percentage_basis_for_children() {
    let mut inner = element("inner-percent", "div", Vec::new());
    inner.style.push(declaration(
        sm::StyleProperty::Height,
        sm::StyleValue::Length {
            value: 100.0,
            unit: sm::LengthUnit::Percent,
        },
    ));
    let mut child = element("calc-vh-em-parent", "div", vec![sm::Node::Element(inner)]);
    child.style.push(declaration(
        sm::StyleProperty::Height,
        math_expression(math_sum(vec![
            math_negate(math_dimension(3.0, sm::LengthUnit::Em)),
            math_dimension(100.0, sm::LengthUnit::Vh),
        ])),
    ));
    let root = element("root", "div", vec![sm::Node::Element(child)]);
    let tree = layout_test_tree(root);
    let child = box_by_id(&tree, "calc-vh-em-parent");
    let inner = box_by_id(&tree, "inner-percent");
    assert!((child.height - 452.0).abs() < 0.001, "{child:?}");
    assert!((inner.height - 452.0).abs() < 0.001, "{inner:?}");
}

#[test]
fn percentless_length_expression_resolves_with_element_font_metrics() {
    let mut child = element("expression-ch", "div", Vec::new());
    child.style.extend([
        declaration(
            sm::StyleProperty::Width,
            math_expression(math_sum(vec![
                math_dimension(2.0, sm::LengthUnit::Ch),
                math_dimension(4.0, sm::LengthUnit::Px),
            ])),
        ),
        declaration(sm::StyleProperty::Height, px(1.0)),
    ]);
    let mut root = element("root", "div", vec![sm::Node::Element(child)]);
    root.style
        .push(declaration(sm::StyleProperty::FontSize, px(10.0)));
    let tree = layout_test_tree(root);
    let child = box_by_id(&tree, "expression-ch");
    assert!((child.width - 14.4).abs() < 0.001, "{child:?}");
    assert!(child.unresolved.is_empty(), "{child:?}");
}

#[test]
fn in_flow_width_expression_uses_containing_block_width() {
    let mut child = element("expression-width", "div", Vec::new());
    child.style.extend([
        declaration(
            sm::StyleProperty::Width,
            math_expression(math_sum(vec![
                math_dimension(100.0, sm::LengthUnit::Percent),
                math_negate(math_dimension(2.0, sm::LengthUnit::Ch)),
            ])),
        ),
        declaration(sm::StyleProperty::Height, px(1.0)),
    ]);
    let mut parent = element("parent", "div", vec![sm::Node::Element(child)]);
    parent.style.extend([
        declaration(sm::StyleProperty::Width, px(400.0)),
        declaration(sm::StyleProperty::FontSize, px(10.0)),
    ]);
    let root = element("root", "div", vec![sm::Node::Element(parent)]);
    let tree = layout_test_tree(root);
    let child = box_by_id(&tree, "expression-width");
    assert!((child.width - 389.6).abs() < 0.001, "{child:?}");
    assert!(child.unresolved.is_empty(), "{child:?}");
}

#[test]
fn vertical_margin_expression_uses_containing_block_width() {
    let mut child = element("expression-margin", "div", Vec::new());
    child.style.extend([
        declaration(sm::StyleProperty::Width, px(20.0)),
        declaration(sm::StyleProperty::Height, px(10.0)),
        declaration(
            sm::StyleProperty::MarginTop,
            math_expression(math_sum(vec![
                math_dimension(10.0, sm::LengthUnit::Percent),
                math_negate(math_dimension(5.0, sm::LengthUnit::Px)),
            ])),
        ),
    ]);
    let mut parent = element("parent", "div", vec![sm::Node::Element(child)]);
    parent.style.extend([
        declaration(sm::StyleProperty::Width, px(400.0)),
        declaration(sm::StyleProperty::Height, px(100.0)),
    ]);
    let root = element("root", "div", vec![sm::Node::Element(parent)]);
    let tree = layout_test_tree(root);
    let child = box_by_id(&tree, "expression-margin");
    // CSS2 §8.3: vertical margin percentages also use the containing block width.
    assert!((child.y - 35.0).abs() < 0.001, "{child:?}");
    assert!(child.unresolved.is_empty(), "{child:?}");
}

#[test]
fn mixed_unit_length_expression_produces_proven_height() {
    let expression = math_sum(vec![
        math_dimension(1.5, sm::LengthUnit::Em),
        math_dimension(0.75, sm::LengthUnit::Rem),
        sm::LengthExpressionNode::Product {
            factors: vec![
                math_dimension(1.0, sm::LengthUnit::Px),
                sm::LengthExpressionNode::Number { value: 2.0 },
            ],
        },
    ]);
    let mut child = element("mixed-expression-height", "div", Vec::new());
    child.style.extend([
        font_declaration(px(16.0), 16.0, 16.0),
        declaration(sm::StyleProperty::Width, px(20.0)),
        declaration(sm::StyleProperty::Height, math_expression(expression)),
    ]);
    let root = element("root", "div", vec![sm::Node::Element(child)]);
    let tree = layout_test_tree(root);
    let child = box_by_id(&tree, "mixed-expression-height");
    // 1.5em at 16px plus 0.75rem at 16px plus 1px*2 is 38px.
    assert!((child.height - 38.0).abs() < 0.001, "{child:?}");
    assert!(child.unresolved.is_empty(), "{child:?}");
}

#[test]
fn absolute_width_expression_uses_padding_box_and_viewport_units() {
    let width_calc = math_sum(vec![sm::LengthExpressionNode::Product {
        factors: vec![
            math_sum(vec![
                math_dimension(100.0, sm::LengthUnit::Vw),
                math_negate(math_dimension(100.0, sm::LengthUnit::Percent)),
            ]),
            sm::LengthExpressionNode::Invert {
                value: Box::new(sm::LengthExpressionNode::Number { value: 2.0 }),
            },
        ],
    }]);
    let width_expression = sm::LengthExpressionNode::Min {
        values: vec![
            math_dimension(16.0, sm::LengthUnit::Rem),
            sm::LengthExpressionNode::Max {
                values: vec![math_dimension(150.0, sm::LengthUnit::Px), width_calc],
            },
        ],
    };
    let mut child = element("absolute-expression", "div", Vec::new());
    child.style.extend([
        declaration(sm::StyleProperty::Position, keyword("absolute")),
        declaration(
            sm::StyleProperty::Left,
            length(100.0, sm::LengthUnit::Percent),
        ),
        declaration(sm::StyleProperty::Width, math_expression(width_expression)),
        declaration(sm::StyleProperty::Height, px(10.0)),
    ]);
    let mut parent = element("positioned-parent", "div", vec![sm::Node::Element(child)]);
    parent.style.extend([
        declaration(sm::StyleProperty::Position, keyword("relative")),
        declaration(sm::StyleProperty::Width, px(100.0)),
        declaration(sm::StyleProperty::Height, px(100.0)),
    ]);
    let root = element("root", "div", vec![sm::Node::Element(parent)]);
    let tree = layout_test_tree(root);
    let child = box_by_id(&tree, "absolute-expression");
    // max(150, (500 - 100) / 2) is 200, then min(256, 200) is 200.
    assert!((child.width - 200.0).abs() < 0.001, "{child:?}");
    assert!((child.x - 100.0).abs() < 0.001, "{child:?}");
    assert!(child.unresolved.is_empty(), "{child:?}");
}

#[test]
fn absolute_inset_expression_uses_padding_box_height() {
    let mut child = element("absolute-inset-expression", "div", Vec::new());
    child.style.extend([
        declaration(sm::StyleProperty::Position, keyword("absolute")),
        declaration(
            sm::StyleProperty::Top,
            math_expression(math_sum(vec![
                math_dimension(50.0, sm::LengthUnit::Percent),
                math_negate(math_dimension(10.0, sm::LengthUnit::Px)),
            ])),
        ),
        declaration(sm::StyleProperty::Width, px(20.0)),
        declaration(sm::StyleProperty::Height, px(10.0)),
    ]);
    let mut parent = element("positioned-parent", "div", vec![sm::Node::Element(child)]);
    parent.style.extend([
        declaration(sm::StyleProperty::Position, keyword("relative")),
        declaration(sm::StyleProperty::Width, px(100.0)),
        declaration(sm::StyleProperty::Height, px(100.0)),
        declaration(sm::StyleProperty::PaddingTop, px(10.0)),
        declaration(sm::StyleProperty::PaddingBottom, px(10.0)),
    ]);
    let root = element("root", "div", vec![sm::Node::Element(parent)]);
    let tree = layout_test_tree(root);
    let child = box_by_id(&tree, "absolute-inset-expression");
    // The padding box height is 120px; 50% - 10px positions the child at 50px.
    assert!((child.y - 50.0).abs() < 0.001, "{child:?}");
    assert!(child.unresolved.is_empty(), "{child:?}");
}

#[test]
fn percent_font_calc_resolves_against_the_containing_block_width() {
    let mut child = element("calc-percent", "div", Vec::new());
    child.style.extend([
        declaration(
            sm::StyleProperty::Width,
            math_expression(math_sum(vec![
                math_dimension(100.0, sm::LengthUnit::Percent),
                math_negate(math_dimension(2.0, sm::LengthUnit::Ch)),
            ])),
        ),
        declaration(sm::StyleProperty::Height, px(1.0)),
    ]);
    let root = element("root", "div", vec![sm::Node::Element(child)]);
    let tree = layout_test_tree(root);
    let child = box_by_id(&tree, "calc-percent");
    // CSS2 10.1: width percentages resolve against the containing block
    // width. The root block fills the 500px input; 2ch at the default
    // metrics and font size is 16.64px.
    assert!((child.width - 483.36).abs() < 0.01, "{child:?}");
    assert!(child.unresolved.is_empty(), "{child:?}");
}

#[test]
fn unknown_font_metrics_stay_unknown() {
    let mut child = element("unknown-ex", "div", Vec::new());
    child.style.push(declaration(
        sm::StyleProperty::Width,
        length(4.0, sm::LengthUnit::Ex),
    ));
    child.style.push(declaration(
        sm::StyleProperty::Height,
        length(4.0, sm::LengthUnit::Cap),
    ));
    let root = element("root", "div", vec![sm::Node::Element(child)]);
    let tree = layout_test_tree(root);
    let child = box_by_id(&tree, "unknown-ex");
    assert!(
        child
            .unresolved
            .iter()
            .any(|entry| entry == "width: font metric ex is unknown"),
        "{child:?}"
    );
    assert!(
        child
            .unresolved
            .iter()
            .any(|entry| entry == "height: font metric cap is unknown"),
        "{child:?}"
    );
}

#[test]
fn font_size_ch_uses_parent_metrics_and_computes_to_absolute_length() {
    let mut grandchild = element("grandchild", "div", vec![text("grandchild-text", "x")]);
    grandchild
        .style
        .push(declaration(sm::StyleProperty::FontSize, keyword("inherit")));
    let mut child = element("child", "div", vec![sm::Node::Element(grandchild)]);
    child.style.push(declaration(
        sm::StyleProperty::FontSize,
        length(2.0, sm::LengthUnit::Ch),
    ));
    let mut root = element("root", "div", vec![sm::Node::Element(child)]);
    root.style
        .push(declaration(sm::StyleProperty::FontSize, px(10.0)));
    let tree = layout_test_tree(root);
    let grandchild = box_by_id(&tree, "grandchild");
    let size = grandchild.text_lines[0].style.font.size;
    assert!((size - 10.4).abs() < 0.001, "{grandchild:?}");
}

#[test]
fn font_size_evidence_separates_text_metrics_from_em_resolution() {
    let mut badge = element(
        "badge",
        "div",
        vec![
            sm::Node::Element(element("badge-child", "div", vec![text("badge-text", "x")])),
            sm::Node::Element(element(
                "unitless-child",
                "div",
                vec![text("unitless-text", "x")],
            )),
        ],
    );
    badge.style.push(font_declaration(
        length(0.65, sm::LengthUnit::Em),
        4.875,
        6.0,
    ));
    badge.style.push(declaration(
        sm::StyleProperty::LineHeight,
        sm::StyleValue::Number { value: 1.0 },
    ));
    let child = match &mut badge.children[0] {
        sm::Node::Element(child) => child,
        _ => panic!("child element"),
    };
    child.style.push(declaration(
        sm::StyleProperty::Width,
        length(2.0, sm::LengthUnit::Em),
    ));
    child.style.push(declaration(
        sm::StyleProperty::LineHeight,
        length(0.5, sm::LengthUnit::Em),
    ));
    let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(badge)]));
    let child_box = box_by_id(&tree, "badge-child");
    assert!(
        (child_box.width - 9.75).abs() < 0.001,
        "width: 2em uses the unclamped specified 4.875px: {child_box:?}"
    );
    let line = child_box
        .text_lines
        .first()
        .unwrap_or_else(|| panic!("badge child text line: {child_box:?}"));
    assert!(
        (line.style.font.size - 6.0).abs() < 0.001,
        "text metrics use the clamped computed size: {line:?}"
    );
    assert!(
        (line.style.line_height.unwrap_or_default() - 2.4375).abs() < 0.001,
        "length line-height uses the unclamped specified size: {line:?}"
    );
    let unitless_box = box_by_id(&tree, "unitless-child");
    let unitless_line = unitless_box
        .text_lines
        .first()
        .unwrap_or_else(|| panic!("unitless child text line: {unitless_box:?}"));
    assert!(
        (unitless_line.style.font.size - 6.0).abs() < 0.001,
        "inherited text metrics keep the clamped computed size: {unitless_line:?}"
    );
    assert!(
        (unitless_line.style.line_height.unwrap_or_default() - 6.0).abs() < 0.001,
        "unitless line-height uses the clamped computed size: {unitless_line:?}"
    );
}

#[test]
fn normal_line_height_under_font_size_evidence_uses_the_clamped_computed_size() {
    let mut clamped = element("clamped", "div", vec![text("clamped-text", "Ag")]);
    clamped.style.push(font_declaration(
        length(0.65, sm::LengthUnit::Em),
        4.875,
        6.0,
    ));
    clamped.style.push(declaration(
        sm::StyleProperty::LineHeight,
        keyword("normal"),
    ));
    let mut reference = element("reference", "div", vec![text("reference-text", "Ag")]);
    reference.style.push(declaration(
        sm::StyleProperty::FontSize,
        length(6.0, sm::LengthUnit::Px),
    ));
    reference.style.push(declaration(
        sm::StyleProperty::LineHeight,
        keyword("normal"),
    ));
    let mut unclamped = element("unclamped", "div", vec![text("unclamped-text", "Ag")]);
    unclamped.style.push(declaration(
        sm::StyleProperty::FontSize,
        length(4.875, sm::LengthUnit::Px),
    ));
    unclamped.style.push(declaration(
        sm::StyleProperty::LineHeight,
        keyword("normal"),
    ));
    let tree = layout_test_tree(element(
        "root",
        "div",
        vec![
            sm::Node::Element(clamped),
            sm::Node::Element(reference),
            sm::Node::Element(unclamped),
        ],
    ));
    let clamped_box = box_by_id(&tree, "clamped");
    let reference_box = box_by_id(&tree, "reference");
    let unclamped_box = box_by_id(&tree, "unclamped");
    assert!(
        (clamped_box.height - reference_box.height).abs() < 0.001,
        "normal line-height follows the clamped 6px font: {clamped_box:?} vs {reference_box:?}"
    );
    assert!(
        (clamped_box.height - unclamped_box.height).abs() > 0.001,
        "the clamped box must not use the unclamped 4.875px metrics: {clamped_box:?} vs {unclamped_box:?}"
    );
}

#[test]
fn length_expression_resolves_font_relative_units_with_element_metrics() {
    let env = LayoutEnvironment {
        width: 500.0,
        height: 500.0,
        viewport_gutter: 0.0,
        root_font_size: 16.0,
        font_scale: 1.0,
        zoom: 1.0,
        dark: false,
        font: FontUnitMetrics {
            ch: Some(5.2),
            ex: None,
            cap: None,
            ic: Some(10.0),
            lh: Some(12.0),
            rlh: Some(15.0),
            ..Default::default()
        },
    };
    let dim = math_dimension;
    let ch_calc = math_sum(vec![
        dim(10.0, sm::LengthUnit::Ch),
        dim(2.0, sm::LengthUnit::Px),
    ]);
    let px = length_expression_px(&ch_calc, env, 10.0, Some(0.0), None).expect("calc");
    assert!((px - 54.0).abs() < 0.001);
    let ex_calc = math_sum(vec![
        dim(1.0, sm::LengthUnit::Ex),
        dim(2.0, sm::LengthUnit::Px),
    ]);
    assert_eq!(
        length_expression_px(&ex_calc, env, 10.0, Some(0.0), None),
        None
    );
}
