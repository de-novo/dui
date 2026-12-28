//! The size of images, canvases and vector graphics.

use super::*;
use crate::engine::replaced::lengths::REPLACED_SIZE_UNKNOWN;

#[test]
fn ratio_free_control_does_not_take_height_from_width_in_a_flex_column() {
    use sm::StyleProperty as P;
    for width in [180.0, 420.0] {
        let mut pane = element("pane", "div", Vec::new());
        pane.style.extend([
            declaration(P::Grow, sm::StyleValue::Number { value: 1.0 }),
            declaration(P::MinHeight, px(0.0)),
            declaration(P::OverflowY, keyword("auto")),
        ]);
        let mut control = displayed(element("control", "textarea", Vec::new()), "flex");
        string_prop(&mut control, "rows", "1");
        control.style.extend([
            declaration(P::Width, length(100.0, sm::LengthUnit::Percent)),
            declaration(P::PaddingTop, px(8.0)),
            declaration(P::PaddingBottom, px(8.0)),
            declaration(P::BoxSizing, keyword("border-box")),
            declaration(P::MinHeight, px(48.0)),
        ]);
        let mut composer = displayed(
            element("composer", "div", vec![sm::Node::Element(control)]),
            "flex",
        );
        composer
            .style
            .push(declaration(P::Direction, keyword("column")));
        let mut outer = displayed(
            element(
                "outer",
                "div",
                vec![sm::Node::Element(pane), sm::Node::Element(composer)],
            ),
            "flex",
        );
        outer.style.extend([
            declaration(P::Width, px(width)),
            declaration(P::Height, px(320.0)),
            declaration(P::Direction, keyword("column")),
        ]);
        let tree = layout_test_tree(outer);
        let field = box_by_id(&tree, "control");
        assert_eq!((field.width, field.height), (width, 48.0));
        assert_eq!(box_by_id(&tree, "pane").height, 272.0);
    }
}

#[test]
fn replaced_measurement_transfers_only_real_ratios() {
    use sm::StyleProperty as P;
    for (tag, width, height, axis, expected) in [
        ("canvas", 0, 30, P::Width, (120.0, 30.0)),
        ("canvas", 40, 0, P::Height, (40.0, 120.0)),
        ("canvas", 40, 20, P::Width, (120.0, 60.0)),
        ("canvas", 40, 20, P::Height, (240.0, 120.0)),
    ] {
        let mut item = displayed(element("item", tag, vec![]), "block");
        for (name, value) in [("width", width), ("height", height)] {
            item.props.insert(
                name.into(),
                sm::Expr::Literal {
                    value: serde_json::json!(value),
                },
            );
        }
        item.style.push(declaration(axis, px(120.0)));
        let mut outer = displayed(
            element("outer", "div", vec![sm::Node::Element(item)]),
            "flex",
        );
        outer
            .style
            .push(declaration(P::AlignItems, keyword("start")));
        let tree = layout_test_tree(outer);
        let node = box_by_id(&tree, "item");
        assert_eq!(
            (node.width, node.height),
            expected,
            "{axis:?} {width} x {height}"
        );
    }
}

#[test]
fn percentless_calc_min_height_sizes_a_replaced_input() {
    let mut input = element("calc-input", "input", Vec::new());
    input.style.extend([
        declaration(sm::StyleProperty::Display, keyword("block")),
        declaration(sm::StyleProperty::Width, px(100.0)),
        declaration(sm::StyleProperty::FontSize, px(16.0)),
        declaration(
            sm::StyleProperty::MinHeight,
            math_expression(math_sum(vec![
                math_dimension(1.5, sm::LengthUnit::Em),
                math_dimension(0.5, sm::LengthUnit::Rem),
                sm::LengthExpressionNode::Product {
                    factors: vec![
                        math_dimension(1.0, sm::LengthUnit::Px),
                        sm::LengthExpressionNode::Number { value: 2.0 },
                    ],
                },
            ])),
        ),
    ]);
    let root = element("root", "div", vec![sm::Node::Element(input)]);
    let tree = layout_test_tree(root);
    let input_box = box_by_id(&tree, "calc-input");
    assert!((input_box.height - 34.0).abs() < 0.001, "{input_box:?}");
    assert!(input_box.unresolved.is_empty(), "{input_box:?}");
}

#[test]
fn percent_width_replaced_input_keeps_proven_width_with_calc_min_height() {
    let mut input = element("exact-input", "input", Vec::new());
    input.props.insert(
        "type".to_owned(),
        sm::Expr::Literal {
            value: serde_json::Value::String("email".to_owned()),
        },
    );
    input.style.extend([
        declaration(sm::StyleProperty::Display, keyword("block")),
        declaration(sm::StyleProperty::BoxSizing, keyword("border-box")),
        declaration(
            sm::StyleProperty::Width,
            length(100.0, sm::LengthUnit::Percent),
        ),
        declaration(
            sm::StyleProperty::FontSize,
            length(0.875, sm::LengthUnit::Rem),
        ),
        declaration(
            sm::StyleProperty::LineHeight,
            sm::StyleValue::Number { value: 1.5 },
        ),
        declaration(
            sm::StyleProperty::PaddingTop,
            length(0.25, sm::LengthUnit::Rem),
        ),
        declaration(
            sm::StyleProperty::PaddingBottom,
            length(0.25, sm::LengthUnit::Rem),
        ),
        declaration(
            sm::StyleProperty::PaddingStart,
            length(0.5, sm::LengthUnit::Rem),
        ),
        declaration(
            sm::StyleProperty::PaddingEnd,
            length(0.5, sm::LengthUnit::Rem),
        ),
        declaration(sm::StyleProperty::BorderStyle, keyword("solid")),
        declaration(sm::StyleProperty::BorderTopWidth, px(1.0)),
        declaration(sm::StyleProperty::BorderBottomWidth, px(1.0)),
        declaration(sm::StyleProperty::BorderLeftWidth, px(1.0)),
        declaration(sm::StyleProperty::BorderRightWidth, px(1.0)),
        declaration(sm::StyleProperty::Appearance, keyword("none")),
        declaration(sm::StyleProperty::MarginTop, px(0.0)),
        declaration(sm::StyleProperty::MarginBottom, px(0.0)),
        declaration(
            sm::StyleProperty::MinHeight,
            math_expression(math_sum(vec![
                math_dimension(1.5, sm::LengthUnit::Em),
                math_dimension(0.5, sm::LengthUnit::Rem),
                sm::LengthExpressionNode::Product {
                    factors: vec![
                        math_dimension(1.0, sm::LengthUnit::Px),
                        sm::LengthExpressionNode::Number { value: 2.0 },
                    ],
                },
            ])),
        ),
    ]);
    let mut parent = element("parent", "div", vec![sm::Node::Element(input)]);
    parent.style.extend([
        declaration(sm::StyleProperty::Display, keyword("block")),
        declaration(
            sm::StyleProperty::Width,
            length(83.33333333, sm::LengthUnit::Percent),
        ),
        declaration(sm::StyleProperty::FlexBasis, keyword("auto")),
    ]);
    let mut row = element("row", "div", vec![sm::Node::Element(parent)]);
    row.style.extend([
        declaration(sm::StyleProperty::Display, keyword("flex")),
        declaration(sm::StyleProperty::Width, px(1065.1875)),
    ]);
    let root = element("root", "div", vec![sm::Node::Element(row)]);
    let tree = layout_test_tree(root);
    let input_box = box_by_id(&tree, "exact-input");
    assert!((input_box.width - 887.65625).abs() < 0.01, "{input_box:?}");
    assert!((input_box.height - 31.0).abs() < 0.01, "{input_box:?}");
    assert!(input_box.unresolved.is_empty(), "{input_box:?}");
}

#[test]
fn canvas_uses_html_intrinsic_dimensions_and_respects_explicit_css_size() {
    fn literal(value: &str) -> sm::Expr {
        sm::Expr::Literal {
            value: serde_json::Value::String(value.to_owned()),
        }
    }
    let default_canvas = element("default-canvas", "canvas", Vec::new());

    let mut attr_canvas = element("attr-canvas", "canvas", Vec::new());
    attr_canvas.props.insert("width".to_owned(), literal("420"));
    attr_canvas
        .props
        .insert("height".to_owned(), literal("180"));

    let mut styled_canvas = element("styled-canvas", "canvas", Vec::new());
    styled_canvas
        .props
        .insert("width".to_owned(), literal("840"));
    styled_canvas
        .props
        .insert("height".to_owned(), literal("360"));
    styled_canvas.style.extend([
        declaration(sm::StyleProperty::Width, px(420.0)),
        declaration(sm::StyleProperty::Height, px(180.0)),
    ]);

    let root = element(
        "root",
        "div",
        vec![
            sm::Node::Element(default_canvas),
            sm::Node::Element(attr_canvas),
            sm::Node::Element(styled_canvas),
        ],
    );
    let tree = layout_test_tree(root);

    let default_box = box_by_id(&tree, "default-canvas");
    assert!((default_box.width - 300.0).abs() < 0.01, "{default_box:?}");
    assert!((default_box.height - 150.0).abs() < 0.01, "{default_box:?}");

    let attr_box = box_by_id(&tree, "attr-canvas");
    assert!((attr_box.width - 420.0).abs() < 0.01, "{attr_box:?}");
    assert!((attr_box.height - 180.0).abs() < 0.01, "{attr_box:?}");

    let styled_box = box_by_id(&tree, "styled-canvas");
    assert!((styled_box.width - 420.0).abs() < 0.01, "{styled_box:?}");
    assert!((styled_box.height - 180.0).abs() < 0.01, "{styled_box:?}");
}

#[test]
// An inline-level replaced element inside a block lays out as an atomic inline box sized
// from its natural dimensions (CSS 2.1 §10.3.2, §10.6.2; HTML §15.4.3 maps `width` and
// `height` attributes to presentational hints and the natural aspect ratio).
fn inline_replaced_image_in_a_block_gets_its_attribute_size() {
    fn literal(value: &str) -> sm::Expr {
        sm::Expr::Literal {
            value: serde_json::Value::String(value.to_owned()),
        }
    }
    fn image(id: &str, display: Option<&str>) -> sm::Element {
        let mut image = element(id, "img", Vec::new());
        image.props.insert("width".to_owned(), literal("160"));
        image.props.insert("height".to_owned(), literal("120"));
        if let Some(display) = display {
            image
                .style
                .push(declaration(sm::StyleProperty::Display, keyword(display)));
        }
        image.style.extend([
            declaration(
                sm::StyleProperty::MaxWidth,
                length(100.0, sm::LengthUnit::Percent),
            ),
            declaration(sm::StyleProperty::Height, keyword("auto")),
        ]);
        image
    }
    let default_wrap = element(
        "default-wrap",
        "div",
        vec![sm::Node::Element(image("default-image", None))],
    );
    let inline_wrap = element(
        "inline-wrap",
        "div",
        vec![sm::Node::Element(image("inline-image", Some("inline")))],
    );
    let mut flex_item = element(
        "flex-item",
        "div",
        vec![sm::Node::Element(image("flex-image", Some("inline")))],
    );
    flex_item.style.extend([
        declaration(sm::StyleProperty::Display, keyword("block")),
        declaration(
            sm::StyleProperty::Shrink,
            sm::StyleValue::Number { value: 0.0 },
        ),
    ]);
    let mut flex_text = element("flex-text", "div", vec![text("flex-text-content", "text")]);
    flex_text.style.push(declaration(
        sm::StyleProperty::Grow,
        sm::StyleValue::Number { value: 1.0 },
    ));
    let mut flex_row = element(
        "flex-row",
        "div",
        vec![sm::Node::Element(flex_item), sm::Node::Element(flex_text)],
    );
    flex_row
        .style
        .push(declaration(sm::StyleProperty::Display, keyword("flex")));
    let mut middle_image = image("middle-image", Some("inline"));
    middle_image.style.push(declaration(
        sm::StyleProperty::VerticalAlign,
        keyword("middle"),
    ));
    let middle_wrap = element("middle-wrap", "div", vec![sm::Node::Element(middle_image)]);
    let mut narrow_wrap = element(
        "narrow-wrap",
        "div",
        vec![sm::Node::Element(image("narrow-image", Some("inline")))],
    );
    narrow_wrap
        .style
        .push(declaration(sm::StyleProperty::Width, px(100.0)));
    let unknown_wrap = element(
        "unknown-wrap",
        "div",
        vec![sm::Node::Element(element(
            "unknown-image",
            "img",
            Vec::new(),
        ))],
    );
    let root = element(
        "root",
        "div",
        vec![
            sm::Node::Element(default_wrap),
            sm::Node::Element(inline_wrap),
            sm::Node::Element(flex_row),
            sm::Node::Element(middle_wrap),
            sm::Node::Element(narrow_wrap),
            sm::Node::Element(unknown_wrap),
        ],
    );
    let tree = layout_test_tree(root);
    for id in [
        "default-image",
        "inline-image",
        "flex-image",
        "middle-image",
    ] {
        let image_box = box_by_id(&tree, id);
        assert!(
            (image_box.width - 160.0).abs() < 0.01,
            "{id}: {image_box:?}"
        );
        assert!(
            (image_box.height - 120.0).abs() < 0.01,
            "{id}: {image_box:?}"
        );
        assert!(image_box.unresolved.is_empty(), "{id}: {image_box:?}");
    }
    // Baseline-aligned: the image's bottom sits on the baseline, so the parent's strut
    // descent stays below it and the image starts at the top of the line box.
    for id in ["default-wrap", "inline-wrap", "flex-item"] {
        let wrap = box_by_id(&tree, id);
        assert!(wrap.height > 120.0, "{id}: {wrap:?}");
    }
    let inline_wrap = box_by_id(&tree, "inline-wrap");
    assert!((box_by_id(&tree, "inline-image").y - inline_wrap.y).abs() < 0.01);
    assert!((box_by_id(&tree, "flex-item").width - 160.0).abs() < 0.01);
    // `vertical-align: middle` keeps the line box at the image height.
    let middle_wrap = box_by_id(&tree, "middle-wrap");
    assert!((middle_wrap.height - 120.0).abs() < 0.01, "{middle_wrap:?}");
    // `max-width: 100%` resolves against the containing block once it is known.
    let narrow = box_by_id(&tree, "narrow-image");
    assert!((narrow.width - 100.0).abs() < 0.01, "{narrow:?}");
    assert!((narrow.height - 75.0).abs() < 0.01, "{narrow:?}");
    // No natural size and no CSS size: the box exists and is unresolved, never a
    // silent zero.
    let unknown = box_by_id(&tree, "unknown-image");
    assert!(
        unknown
            .unresolved
            .iter()
            .any(|reason| reason.starts_with(REPLACED_SIZE_UNKNOWN)),
        "{unknown:?}"
    );
    assert!(
        !box_by_id(&tree, "unknown-wrap").unresolved.is_empty(),
        "the line box height depends on the unknown size"
    );
}

#[test]
fn inline_replaced_sizes_follow_css_and_presentational_hints() {
    fn literal(value: &str) -> sm::Expr {
        sm::Expr::Literal {
            value: serde_json::Value::String(value.to_owned()),
        }
    }
    // CSS sizes beat the dimension attributes; the attribute ratio sizes the auto height.
    let mut scaled = element("scaled", "img", Vec::new());
    scaled.props.insert("width".to_owned(), literal("400"));
    scaled.props.insert("height".to_owned(), literal("200"));
    scaled.style.extend([
        declaration(sm::StyleProperty::Width, px(100.0)),
        declaration(sm::StyleProperty::Height, keyword("auto")),
    ]);
    // Without a CSS height the height attribute still applies.
    let mut hinted = element("hinted", "img", Vec::new());
    hinted.props.insert("width".to_owned(), literal("400"));
    hinted.props.insert("height".to_owned(), literal("200"));
    hinted
        .style
        .push(declaration(sm::StyleProperty::Width, px(100.0)));
    // A loaded image's natural ratio wins over the attribute ratio.
    let mut natural = element("natural", "img", Vec::new());
    natural.props.insert("width".to_owned(), literal("90"));
    natural
        .props
        .insert("intrinsicWidth".to_owned(), literal("300"));
    natural
        .props
        .insert("intrinsicHeight".to_owned(), literal("100"));
    // An inline svg sized by CSS with a view box ratio.
    let mut icon = element("icon", "svg", Vec::new());
    icon.props
        .insert("viewBox".to_owned(), literal("0 0 24 12"));
    icon.style
        .push(declaration(sm::StyleProperty::Height, px(16.0)));
    let root = element(
        "root",
        "div",
        vec![
            sm::Node::Element(scaled),
            text("gap-0", " "),
            sm::Node::Element(hinted),
            text("gap", " "),
            sm::Node::Element(natural),
            text("gap-2", " "),
            sm::Node::Element(icon),
        ],
    );
    let tree = layout_test_tree(root);
    let scaled = box_by_id(&tree, "scaled");
    assert!((scaled.width - 100.0).abs() < 0.01, "{scaled:?}");
    assert!((scaled.height - 50.0).abs() < 0.01, "{scaled:?}");
    let hinted = box_by_id(&tree, "hinted");
    assert!((hinted.width - 100.0).abs() < 0.01, "{hinted:?}");
    assert!((hinted.height - 200.0).abs() < 0.01, "{hinted:?}");
    let natural = box_by_id(&tree, "natural");
    assert!((natural.width - 90.0).abs() < 0.01, "{natural:?}");
    assert!((natural.height - 30.0).abs() < 0.01, "{natural:?}");
    let icon = box_by_id(&tree, "icon");
    assert!((icon.width - 32.0).abs() < 0.01, "{icon:?}");
    assert!((icon.height - 16.0).abs() < 0.01, "{icon:?}");
    assert!(icon.x > natural.x + natural.width, "{icon:?} {natural:?}");
}

#[test]
fn replaced_svg_with_unproven_css_size_stays_unknown() {
    fn literal(value: &str) -> sm::Expr {
        sm::Expr::Literal {
            value: serde_json::Value::String(value.to_owned()),
        }
    }
    let mut icon = element("unproven-icon", "svg", Vec::new());
    icon.props
        .insert("viewBox".to_owned(), literal("0 0 24 24"));
    icon.style.extend([
        declaration(
            sm::StyleProperty::Width,
            sm::StyleValue::Unresolved {
                reason: "test unproven width".to_owned(),
                text: "width: 1em".to_owned(),
                refinement: None,
            },
        ),
        declaration(
            sm::StyleProperty::Height,
            sm::StyleValue::Unresolved {
                reason: "test unproven height".to_owned(),
                text: "height: 1em".to_owned(),
                refinement: None,
            },
        ),
    ]);
    let mut root = element("root", "div", vec![sm::Node::Element(icon)]);
    root.style
        .push(declaration(sm::StyleProperty::Width, px(300.0)));
    let tree = layout_test_tree(root);
    let icon = box_by_id(&tree, "unproven-icon");
    assert_eq!(icon.width, 0.0, "{icon:?}");
    assert_eq!(icon.height, 0.0, "{icon:?}");
    assert!(
        icon.unresolved
            .iter()
            .any(|entry| entry.contains("replaced element size is unknown")),
        "{icon:?}"
    );
}

#[test]
fn every_unproven_replaced_size_constraint_keeps_svg_size_unknown() {
    fn literal(value: &str) -> sm::Expr {
        sm::Expr::Literal {
            value: serde_json::Value::String(value.to_owned()),
        }
    }
    for property in [
        sm::StyleProperty::Width,
        sm::StyleProperty::Height,
        sm::StyleProperty::MinWidth,
        sm::StyleProperty::MaxWidth,
        sm::StyleProperty::MinHeight,
        sm::StyleProperty::MaxHeight,
        sm::StyleProperty::AspectRatio,
    ] {
        let mut icon = element("icon", "svg", Vec::new());
        icon.props
            .insert("viewBox".to_owned(), literal("0 0 24 24"));
        icon.style.push(declaration(
            property,
            sm::StyleValue::Unresolved {
                reason: "test unproven constraint".to_owned(),
                text: "unproven".to_owned(),
                refinement: None,
            },
        ));
        let mut root = element("root", "div", vec![sm::Node::Element(icon)]);
        root.style
            .push(declaration(sm::StyleProperty::Width, px(300.0)));
        let tree = layout_test_tree(root);
        let icon = box_by_id(&tree, "icon");
        assert_eq!(icon.width, 0.0, "{property:?}: {icon:?}");
        assert_eq!(icon.height, 0.0, "{property:?}: {icon:?}");
        assert!(
            icon.unresolved
                .iter()
                .any(|entry| entry.contains("replaced element size is unknown")),
            "{property:?}: {icon:?}"
        );
    }
}

#[test]
fn vertical_align_lengths_shift_replaced_boxes_against_the_line_strut() {
    fn literal(value: &str) -> sm::Expr {
        sm::Expr::Literal {
            value: serde_json::Value::String(value.to_owned()),
        }
    }
    fn icon(id: &str, align: sm::StyleValue) -> sm::Element {
        let mut icon = element(id, "svg", Vec::new());
        icon.props.insert("width".to_owned(), literal("16"));
        icon.props.insert("height".to_owned(), literal("16"));
        icon.props
            .insert("viewBox".to_owned(), literal("0 0 16 16"));
        icon.style.extend([
            declaration(sm::StyleProperty::Display, keyword("inline-block")),
            declaration(sm::StyleProperty::VerticalAlign, align),
        ]);
        icon
    }
    fn case(id: &str, align: sm::StyleValue) -> sm::Element {
        let mut case = element(
            id,
            "div",
            vec![
                text(&format!("{id}-before"), "x"),
                sm::Node::Element(icon(&format!("{id}-icon"), align)),
                text(&format!("{id}-after"), "x"),
            ],
        );
        case.style.extend([
            declaration(sm::StyleProperty::Width, px(300.0)),
            declaration(sm::StyleProperty::FontSize, px(16.0)),
            declaration(sm::StyleProperty::LineHeight, px(24.0)),
        ]);
        case
    }
    let cases = [
        ("baseline", keyword("baseline"), 1.0, 24.0),
        ("down2", px(-2.0), 3.0, 24.0),
        ("up2", px(2.0), 0.0, 25.0),
        ("downrem", length(-0.125, sm::LengthUnit::Rem), 3.0, 24.0),
        ("up50", length(50.0, sm::LengthUnit::Percent), 0.0, 35.0),
        ("down50", length(-50.0, sm::LengthUnit::Percent), 13.0, 29.0),
    ];
    let root = element(
        "root",
        "div",
        cases
            .iter()
            .map(|(id, align, _, _)| sm::Node::Element(case(id, align.clone())))
            .collect(),
    );
    let tree = layout_test_tree(root);
    for (id, _, icon_y, case_height) in cases {
        let case_box = box_by_id(&tree, id);
        let icon_box = box_by_id(&tree, &format!("{id}-icon"));
        assert!(
            (case_box.height - case_height).abs() < 0.01,
            "{id}: case {case_box:?}"
        );
        assert!(
            (icon_box.y - case_box.y - icon_y).abs() < 0.01,
            "{id}: icon {icon_box:?} in {case_box:?}"
        );
    }
}

#[test]
fn unproven_aspect_ratio_does_not_invalidate_two_definite_replaced_dimensions() {
    fn literal(value: &str) -> sm::Expr {
        sm::Expr::Literal {
            value: serde_json::Value::String(value.to_owned()),
        }
    }
    let mut icon = element("icon", "svg", Vec::new());
    icon.props
        .insert("viewBox".to_owned(), literal("0 0 24 24"));
    icon.style.extend([
        declaration(sm::StyleProperty::Width, px(20.0)),
        declaration(sm::StyleProperty::Height, px(20.0)),
        declaration(
            sm::StyleProperty::AspectRatio,
            sm::StyleValue::Unresolved {
                reason: "test unproven aspect ratio".to_owned(),
                text: "var(--missing-ratio)".to_owned(),
                refinement: None,
            },
        ),
    ]);
    let root = element("root", "div", vec![sm::Node::Element(icon)]);
    let tree = layout_test_tree(root);
    let icon = box_by_id(&tree, "icon");
    assert!((icon.width - 20.0).abs() < 0.01, "{icon:?}");
    assert!((icon.height - 20.0).abs() < 0.01, "{icon:?}");
}

fn svg_with_shape(id: &str) -> sm::Element {
    let mut icon = element(
        id,
        "svg",
        vec![sm::Node::Element(element("shape", "path", Vec::new()))],
    );
    icon.props.insert(
        "viewBox".to_owned(),
        sm::Expr::Literal {
            value: serde_json::Value::String("0 0 24 24".to_owned()),
        },
    );
    icon
}

fn unproven_sizing(icon: &mut sm::Element) {
    icon.style.extend([
        declaration(sm::StyleProperty::Width, unproven_test_length("width: 1em")),
        declaration(
            sm::StyleProperty::Height,
            unproven_test_length("height: 1em"),
        ),
    ]);
}

fn assert_unknown_zero_replaced(tree: &BoxTree, id: &str) {
    let icon = box_by_id(tree, id);
    assert_eq!(icon.width, 0.0, "{id}: {icon:?}");
    assert_eq!(icon.height, 0.0, "{id}: {icon:?}");
    assert!(
        icon.unresolved
            .iter()
            .any(|entry| entry.starts_with(REPLACED_SIZE_UNKNOWN)),
        "{id}: {icon:?}"
    );
}

#[test]
fn unproven_replaced_size_stays_unknown_on_block_flex_grid_and_absolute_paths() {
    let mut block_icon = svg_with_shape("block-icon");
    block_icon
        .style
        .push(declaration(sm::StyleProperty::Display, keyword("block")));
    unproven_sizing(&mut block_icon);

    let mut flex_icon = svg_with_shape("flex-icon");
    unproven_sizing(&mut flex_icon);
    let mut flex = element("flex-parent", "div", vec![sm::Node::Element(flex_icon)]);
    flex.style.extend([
        declaration(sm::StyleProperty::Display, keyword("flex")),
        declaration(sm::StyleProperty::Width, px(300.0)),
    ]);

    let mut grid_icon = svg_with_shape("grid-icon");
    unproven_sizing(&mut grid_icon);
    let mut grid = element("grid-parent", "div", vec![sm::Node::Element(grid_icon)]);
    grid.style.extend([
        declaration(sm::StyleProperty::Display, keyword("grid")),
        declaration(sm::StyleProperty::Width, px(300.0)),
    ]);

    let mut absolute_icon = svg_with_shape("absolute-icon");
    unproven_sizing(&mut absolute_icon);
    absolute_icon.style.extend([
        declaration(sm::StyleProperty::Position, keyword("absolute")),
        declaration(sm::StyleProperty::Top, px(0.0)),
        declaration(sm::StyleProperty::Left, px(0.0)),
    ]);
    let mut absolute_parent = element(
        "absolute-parent",
        "div",
        vec![sm::Node::Element(absolute_icon)],
    );
    absolute_parent.style.extend([
        declaration(sm::StyleProperty::Position, keyword("relative")),
        declaration(sm::StyleProperty::Width, px(300.0)),
        declaration(sm::StyleProperty::Height, px(100.0)),
    ]);

    let root = element(
        "root",
        "div",
        vec![
            sm::Node::Element(block_icon),
            sm::Node::Element(flex),
            sm::Node::Element(grid),
            sm::Node::Element(absolute_parent),
        ],
    );
    let tree = layout_test_tree(root);
    for id in ["block-icon", "flex-icon", "grid-icon", "absolute-icon"] {
        assert_unknown_zero_replaced(&tree, id);
    }
}

#[test]
fn unproven_aspect_ratio_keeps_container_path_svg_size_unknown() {
    let mut icon = svg_with_shape("ratio-icon");
    icon.style.extend([
        declaration(sm::StyleProperty::Display, keyword("block")),
        declaration(sm::StyleProperty::Width, px(20.0)),
        declaration(
            sm::StyleProperty::AspectRatio,
            unproven_test_length("aspect-ratio: var(--missing-ratio)"),
        ),
    ]);
    let root = element("root", "div", vec![sm::Node::Element(icon)]);
    let tree = layout_test_tree(root);
    assert_unknown_zero_replaced(&tree, "ratio-icon");
}

#[test]
fn block_replaced_elements_split_inline_content_into_anonymous_blocks() {
    fn literal(value: &str) -> sm::Expr {
        sm::Expr::Literal {
            value: serde_json::Value::String(value.to_owned()),
        }
    }
    fn chrome_image(id: &str) -> sm::Element {
        let mut image = element(id, "img", Vec::new());
        image.props.insert("width".to_owned(), literal("100"));
        image.props.insert("height".to_owned(), literal("50"));
        image
            .style
            .push(declaration(sm::StyleProperty::Display, keyword("block")));
        image
    }
    fn paragraph(id: &str, children: Vec<sm::Node>) -> sm::Element {
        let mut paragraph = element(id, "p", children);
        paragraph.style.extend([
            declaration(sm::StyleProperty::Width, px(300.0)),
            declaration(sm::StyleProperty::FontSize, px(10.0)),
            declaration(sm::StyleProperty::LineHeight, px(10.0)),
        ]);
        paragraph
    }

    // Chrome 158.0.8127.108 (headless, macOS, 2026-06-28), measured with
    // font:10px/10px monospace and p{width:300px;margin:0}: in
    // `before<img width=100 height=50 style=display:block>after`, Chrome
    // reports p 300x70 and img 100x50 at y=10. `<p><img ...></p>` reports
    // p 300x50 and img at y=0. Nesting the same content in a non-atomic
    // inline `<span>` produces the same split geometry.
    let direct = paragraph(
        "direct",
        vec![
            text("direct-before", "before"),
            sm::Node::Element(chrome_image("direct-image")),
            text("direct-after", "after"),
        ],
    );
    let only = paragraph("only", vec![sm::Node::Element(chrome_image("only-image"))]);
    let nested_inline = paragraph(
        "nested",
        vec![sm::Node::Element(element(
            "nested-span",
            "span",
            vec![
                text("nested-before", "before"),
                sm::Node::Element(chrome_image("nested-image")),
                text("nested-after", "after"),
            ],
        ))],
    );
    let root = element(
        "root",
        "div",
        vec![
            sm::Node::Element(direct),
            sm::Node::Element(only),
            sm::Node::Element(nested_inline),
        ],
    );
    let tree = layout_test_tree(root);
    for (paragraph, image, paragraph_height, image_y) in [
        ("direct", "direct-image", 70.0, 10.0),
        ("only", "only-image", 50.0, 0.0),
        ("nested", "nested-image", 70.0, 10.0),
    ] {
        let paragraph_box = box_by_id(&tree, paragraph);
        let image_box = box_by_id(&tree, image);
        assert!(
            (paragraph_box.width - 300.0).abs() < 0.01,
            "{paragraph_box:?}"
        );
        assert!(
            (paragraph_box.height - paragraph_height).abs() < 0.01,
            "{paragraph}: {paragraph_box:?}"
        );
        assert!(
            (image_box.x - paragraph_box.x).abs() < 0.01,
            "{image_box:?}"
        );
        assert!(
            (image_box.y - paragraph_box.y - image_y).abs() < 0.01,
            "{image}: {image_box:?} in {paragraph_box:?}"
        );
        assert!((image_box.width - 100.0).abs() < 0.01, "{image_box:?}");
        assert!((image_box.height - 50.0).abs() < 0.01, "{image_box:?}");
        assert!(image_box.unresolved.is_empty(), "{image_box:?}");
    }
}
fn inline_percent_control(
    parent_width: Option<sm::StyleValue>,
    child_height: Option<sm::StyleValue>,
    child_sizing: &str,
    extra: Vec<sm::StyleDeclaration>,
) -> BoxTree {
    use sm::StyleProperty as P;
    let mut input = element("field", "input", vec![]);
    input.style.extend([
        declaration(P::Display, keyword("inline-block")),
        declaration(P::BoxSizing, keyword(child_sizing)),
        declaration(P::Width, length(50.0, sm::LengthUnit::Percent)),
        declaration(P::BorderLeftStyle, keyword("solid")),
        declaration(P::BorderRightStyle, keyword("solid")),
        declaration(P::BorderLeftWidth, px(1.)),
        declaration(P::BorderRightWidth, px(1.)),
        declaration(P::PaddingStart, px(10.0)),
        declaration(P::PaddingEnd, px(6.0)),
        declaration(P::PaddingTop, px(3.0)),
        declaration(P::PaddingBottom, px(1.0)),
    ]);
    if let Some(height) = child_height {
        input.style.push(declaration(P::Height, height));
    }
    input.style.extend(extra);
    let mut host = element("host", "div", vec![sm::Node::Element(input)]);
    host.style.extend([
        declaration(P::Display, keyword("block")),
        declaration(P::BoxSizing, keyword("border-box")),
        declaration(P::PaddingStart, px(12.0)),
        declaration(P::PaddingEnd, px(8.0)),
    ]);
    if let Some(width) = parent_width {
        host.style.push(declaration(P::Width, width));
    }
    layout_test_tree(element("root", "div", vec![sm::Node::Element(host)]))
}

#[test]
fn inline_percent_width_uses_the_definite_content_box_without_a_natural_size() {
    for (sizing, width, height) in [("border-box", 110., 32.), ("content-box", 128., 36.)] {
        let tree = inline_percent_control(Some(px(240.)), Some(px(32.)), sizing, vec![]);
        let host = box_by_id(&tree, "host");
        let field = box_by_id(&tree, "field");
        assert!(
            (field.width - width).abs() < 0.01 && (field.height - height).abs() < 0.01,
            "{field:?}"
        );
        assert!((field.x - host.x - 12.).abs() < 0.01, "{field:?}");
        assert!(
            host.unresolved.is_empty() && field.unresolved.is_empty(),
            "{host:?}"
        );
    }
}

#[test]
fn inline_percent_control_fits_the_used_content_width_with_a_zero_minimum() {
    use sm::StyleProperty as P;
    for basis in [
        None,
        Some(length(80., sm::LengthUnit::Percent)),
        Some(px(240.)),
    ] {
        for (sizing, extra_width, height) in [("border-box", 0., 32.), ("content-box", 18., 36.)] {
            let tree = inline_percent_control(
                basis.clone(),
                Some(px(32.)),
                sizing,
                vec![declaration(P::MinWidth, px(0.))],
            );
            let host = box_by_id(&tree, "host");
            let field = box_by_id(&tree, "field");
            assert!(host.width > 20.);
            let expected = (host.width - 20.) * 0.5 + extra_width;
            assert!((field.width - expected).abs() < 0.01, "{field:?}");
            assert!((field.x - host.x - 12.).abs() < 0.01, "{field:?}");
            assert!((field.height - height).abs() < 0.01, "{field:?}");
            assert!(field.unresolved.is_empty(), "{field:?}");
        }
    }
}

#[test]
fn inline_percent_zero_minimum_does_not_choose_a_shrink_to_fit_parent_width() {
    use sm::StyleProperty as P;
    let mut input = displayed(element("field", "input", vec![]), "inline-block");
    input.style.extend([
        declaration(P::Width, length(100., sm::LengthUnit::Percent)),
        declaration(P::MinWidth, px(0.)),
        declaration(P::Height, px(32.)),
    ]);
    let host = displayed(
        element("host", "span", vec![sm::Node::Element(input)]),
        "inline-block",
    );
    let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(host)]));
    let field = box_by_id(&tree, "field");
    assert!(
        field
            .unresolved
            .iter()
            .any(|s| s.starts_with(REPLACED_SIZE_UNKNOWN)),
        "{field:?}"
    );
}

#[test]
fn inline_percent_width_keeps_unproven_bases_and_constraints_unknown() {
    use sm::StyleProperty as P;
    for (basis, height, extra) in [
        (None, Some(px(32.)), vec![]),
        (None, None, vec![declaration(P::MinWidth, px(0.))]),
        (None, Some(px(32.)), vec![declaration(P::MinWidth, px(1.))]),
        (
            None,
            Some(px(32.)),
            vec![
                declaration(P::MinWidth, px(0.)),
                declaration(P::MaxWidth, px(120.)),
            ],
        ),
        (
            None,
            Some(px(32.)),
            vec![
                declaration(P::MinWidth, px(0.)),
                declaration(P::PaddingStart, length(3., sm::LengthUnit::Percent)),
            ],
        ),
        (
            Some(length(80., sm::LengthUnit::Percent)),
            Some(px(32.)),
            vec![],
        ),
        (Some(px(240.)), None, vec![]),
        (
            Some(px(240.)),
            Some(px(32.)),
            vec![declaration(
                P::PaddingBottom,
                length(10., sm::LengthUnit::Percent),
            )],
        ),
        (
            Some(px(240.)),
            Some(px(32.)),
            vec![declaration(P::MinWidth, px(160.))],
        ),
        (
            Some(px(240.)),
            Some(px(32.)),
            vec![declaration(
                P::PaddingEnd,
                length(10., sm::LengthUnit::Percent),
            )],
        ),
    ] {
        let tree = inline_percent_control(basis, height, "border-box", extra);
        let field = box_by_id(&tree, "field");
        assert!(
            field
                .unresolved
                .iter()
                .any(|s| s.starts_with(REPLACED_SIZE_UNKNOWN)),
            "{field:?}"
        );
    }
}

#[test]
fn percentage_width_replaced_child_of_definite_atomic_inline_resolves_against_it() {
    fn literal_number(value: u64) -> sm::Expr {
        sm::Expr::Literal {
            value: serde_json::Value::Number(value.into()),
        }
    }
    let mut image = element("avatar-image", "img", Vec::new());
    image
        .props
        .insert("intrinsicWidth".to_owned(), literal_number(128));
    image
        .props
        .insert("intrinsicHeight".to_owned(), literal_number(128));
    image.style.extend([
        declaration(
            sm::StyleProperty::Width,
            length(100.0, sm::LengthUnit::Percent),
        ),
        declaration(sm::StyleProperty::Height, keyword("auto")),
        declaration(sm::StyleProperty::BoxSizing, keyword("border-box")),
    ]);
    let mut avatar = element("avatar", "span", vec![sm::Node::Element(image)]);
    avatar.style.extend([
        declaration(sm::StyleProperty::Display, keyword("inline-flex")),
        declaration(sm::StyleProperty::Width, px(40.0)),
        declaration(sm::StyleProperty::Height, px(40.0)),
        declaration(sm::StyleProperty::BoxSizing, keyword("border-box")),
    ]);
    let root = element("root", "div", vec![sm::Node::Element(avatar)]);
    let tree = layout_test_tree(root);
    let avatar_box = box_by_id(&tree, "avatar");
    let image_box = box_by_id(&tree, "avatar-image");
    assert!((avatar_box.width - 40.0).abs() < 0.01, "{avatar_box:?}");
    assert!((image_box.width - 40.0).abs() < 0.01, "{image_box:?}");
    assert!((image_box.height - 40.0).abs() < 0.01, "{image_box:?}");
    assert!((image_box.x - avatar_box.x).abs() < 0.01, "{image_box:?}");
    assert!((image_box.y - avatar_box.y).abs() < 0.01, "{image_box:?}");
    assert!(image_box.unresolved.is_empty(), "{image_box:?}");
    assert!(avatar_box.unresolved.is_empty(), "{avatar_box:?}");
}

/// A drawing with a view box of 200 x 100 and no size of its own, with `styles`.
fn drawing_with_a_ratio(
    styles: &[(sm::StyleProperty, sm::StyleValue)],
    empty: bool,
) -> sm::Element {
    let mut shape = element("shape", "rect", Vec::new());
    string_prop(&mut shape, "width", "200");
    string_prop(&mut shape, "height", "100");
    let shapes = vec![sm::Node::Element(shape)];
    let shapes = if empty { Vec::new() } else { shapes };
    let mut drawing = displayed(element("drawing", "svg", shapes), "block");
    string_prop(&mut drawing, "viewBox", "0 0 200 100");
    let styles = styles.iter().cloned();
    let styles = styles.map(|(property, value)| declaration(property, value));
    drawing.style.extend(styles);
    drawing
}

/// CSS 2.2 §10.3.2: with a ratio and no natural size, the width is that of a box which is not
/// replaced. The sizes are those of Chrome 161.
#[test]
fn a_drawing_with_only_a_ratio_takes_the_room_it_has() {
    use sm::StyleProperty as P;
    let margins = [(P::MarginStart, px(10.0)), (P::MarginEnd, px(10.0))];
    let inset = [
        (P::Position, keyword("absolute")),
        (P::Left, px(10.0)),
        (P::Right, px(20.0)),
    ];
    let room =
        |display: &str, width: f64| vec![(P::Display, keyword(display)), (P::Width, px(width))];
    let with = |mut room: Vec<_>, more: &[(P, sm::StyleValue)]| {
        room.extend_from_slice(more);
        room
    };
    let column = [(P::Direction, keyword("column"))];
    let centered = [
        (P::AlignItems, keyword("center")),
        (P::JustifyContent, keyword("center")),
    ];
    let items_centered = [
        (P::AlignItems, keyword("center")),
        (P::JustifyItems, keyword("center")),
    ];
    let cases: Vec<(&str, Vec<_>, Vec<_>, (f64, f64))> = vec![
        ("small block", room("block", 20.0), vec![], (20.0, 10.0)),
        ("large block", room("block", 800.0), vec![], (800.0, 400.0)),
        (
            "margins",
            room("block", 800.0),
            margins.to_vec(),
            (780.0, 390.0),
        ),
        (
            "most width",
            room("block", 800.0),
            vec![(P::MaxWidth, px(100.0))],
            (100.0, 50.0),
        ),
        (
            "given height",
            room("block", 800.0),
            vec![(P::Height, px(40.0))],
            (80.0, 40.0),
        ),
        (
            "absolute",
            with(room("block", 800.0), &[(P::Position, keyword("relative"))]),
            vec![(P::Position, keyword("absolute"))],
            (800.0, 400.0),
        ),
        (
            "insets",
            with(room("block", 800.0), &[(P::Position, keyword("relative"))]),
            inset.to_vec(),
            (770.0, 385.0),
        ),
        ("row", room("flex", 800.0), vec![], (800.0, 400.0)),
        (
            "small row",
            with(room("flex", 20.0), &centered),
            vec![],
            (20.0, 10.0),
        ),
        (
            "row with margins",
            room("flex", 800.0),
            margins.to_vec(),
            (780.0, 390.0),
        ),
        (
            "row of a height",
            with(room("flex", 800.0), &[(P::Height, px(40.0))]),
            vec![],
            (80.0, 40.0),
        ),
        (
            "column",
            with(room("flex", 800.0), &column),
            vec![],
            (800.0, 400.0),
        ),
        (
            "small column",
            with(room("flex", 20.0), &column),
            vec![],
            (20.0, 10.0),
        ),
        ("grid", room("grid", 800.0), vec![], (800.0, 400.0)),
        (
            "small grid",
            with(room("grid", 20.0), &items_centered),
            vec![],
            (20.0, 10.0),
        ),
        (
            "shrinking",
            vec![(P::Width, keyword("max-content"))],
            vec![],
            (0.0, 0.0),
        ),
    ];
    let mut wrong = Vec::new();
    let cases = cases
        .into_iter()
        .flat_map(|case| [(case.clone(), true), (case, false)]);
    for ((name, room, styles, expected), empty) in cases {
        let mut parent = element(
            "room",
            "div",
            vec![sm::Node::Element(drawing_with_a_ratio(&styles, empty))],
        );
        let room = room.into_iter();
        parent
            .style
            .extend(room.map(|(property, value)| declaration(property, value)));
        let root = element("root", "div", vec![sm::Node::Element(parent)]);
        let tree = layout_test_tree(root);
        let drawing = box_by_id(&tree, "drawing");
        let size = (drawing.width, drawing.height);
        if (size.0 - expected.0).abs() > 0.01 || (size.1 - expected.1).abs() > 0.01 {
            wrong.push((name, empty, size, expected));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}
