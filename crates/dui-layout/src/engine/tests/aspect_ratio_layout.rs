//! Boxes and items with an aspect ratio.

use super::*;

#[test]
fn column_auto_minimum_caps_an_in_flow_child_at_the_specified_height() {
    use sm::StyleProperty as P;
    for (child_height, zero_min, positioned, proven) in [
        (300., false, false, true),
        (250., false, false, true),
        (200., false, false, false),
        (300., true, false, false),
        (300., false, true, false),
    ] {
        let mut child = displayed(element("child", "div", vec![]), "block");
        child.style.push(declaration(P::Height, px(child_height)));
        if positioned {
            child
                .style
                .push(declaration(P::Position, keyword("absolute")));
        }
        let mut item = displayed(
            element("item", "div", vec![sm::Node::Element(child)]),
            "block",
        );
        item.style.push(declaration(
            P::Height,
            length(100., sm::LengthUnit::Percent),
        ));
        if zero_min {
            item.style.push(declaration(P::MinHeight, px(0.)));
        }
        let mut sibling = displayed(element("sibling", "div", vec![]), "block");
        sibling.style.extend([
            declaration(P::Height, px(28.)),
            declaration(P::Shrink, sm::StyleValue::Number { value: 0. }),
        ]);
        let mut column = displayed(
            element(
                "column",
                "div",
                vec![sm::Node::Element(item), sm::Node::Element(sibling)],
            ),
            "flex",
        );
        column.style.extend([
            declaration(P::Direction, keyword("column")),
            declaration(P::Height, px(250.)),
        ]);
        let (tree, facts) = layout_test_tree_facts(column);
        assert_eq!(facts["item"].capped_column_minimum, proven);
        assert_eq!(
            box_by_id(&tree, "item").height,
            if proven { 250. } else { 222. }
        );
    }
}

#[test]
fn ratio_flex_item_supplies_the_percentage_child_height() {
    use sm::StyleProperty as P;
    let percent = |value| length(value, sm::LengthUnit::Percent);
    for (width, ratio, align, expected) in [
        (326.0, 1.0, "center", 158.0),
        (406.0, 1.0, "center", 192.0),
        (326.0, 2.0, "start", 79.0),
        (326.0, 1.0, "stretch", 158.0),
    ] {
        let mut child = element("child", "div", vec![]);
        child.style.extend([
            declaration(P::Width, percent(100.0)),
            declaration(P::Height, percent(100.0)),
        ]);
        let mut frame = displayed(
            element("frame", "div", vec![sm::Node::Element(child)]),
            "flex",
        );
        frame.style.extend([
            declaration(P::AspectRatio, sm::StyleValue::Number { value: ratio }),
            declaration(P::MaxHeight, px(192.0)),
            declaration(P::Grow, sm::StyleValue::Number { value: 1.0 }),
            declaration(P::FlexBasis, percent(0.0)),
        ]);
        let mut label = element("label", "div", vec![]);
        label.style.extend([
            declaration(P::Width, px(168.0)),
            declaration(P::Height, px(50.0)),
        ]);
        let mut row = displayed(
            element(
                "row",
                "div",
                vec![sm::Node::Element(frame), sm::Node::Element(label)],
            ),
            "flex",
        );
        row.style.extend([
            declaration(P::Width, px(width)),
            declaration(P::AlignItems, keyword(align)),
        ]);
        let tree = layout_test_tree(row);
        for id in ["frame", "child"] {
            let b = box_by_id(&tree, id);
            assert!((b.width - (width - 168.0)).abs() < 0.01, "{id}: {b:?}");
            assert!((b.height - expected).abs() < 0.01, "{id}: {b:?}");
        }
    }
}

#[test]
fn a_largest_height_leaves_the_width_of_a_placed_box() {
    use sm::StyleProperty as P;
    let percent = |value| length(value, sm::LengthUnit::Percent);
    let ratio = || declaration(P::AspectRatio, sm::StyleValue::Number { value: 4.976 });
    // Chrome 161 in a container of 300 by 200. Only a width that follows from two edges
    // shrinks with the height.
    let placed = || {
        [P::Position, P::Left, P::Bottom]
            .into_iter()
            .zip([keyword("absolute"), px(0.), px(0.)])
            .map(|(property, value)| declaration(property, value))
            .collect::<Vec<_>>()
    };
    let wide = || declaration(P::Width, percent(100.));
    for (style, width) in [
        ([placed(), vec![wide()]].concat(), 300.),
        (
            [placed(), vec![declaration(P::Right, px(0.))]].concat(),
            199.97,
        ),
    ] {
        let mut item = displayed(element("item", "div", vec![]), "block");
        item.style.extend(style);
        item.style
            .extend([ratio(), declaration(P::MaxHeight, percent(20.1))]);
        let mut holder = displayed(
            element("holder", "div", vec![sm::Node::Element(item)]),
            "block",
        );
        holder.style.extend([
            declaration(P::Position, keyword("relative")),
            declaration(P::Width, px(300.)),
            declaration(P::Height, px(200.)),
        ]);
        let tree = layout_test_tree(holder);
        let laid_out = box_by_id(&tree, "item");
        assert!(
            (laid_out.width - width).abs() < 0.1 && (laid_out.height - 40.2).abs() < 0.1,
            "{laid_out:?}"
        );
    }
}

#[test]
fn block_minimum_height_does_not_widen_a_specified_ratio_box() {
    use sm::StyleProperty as P;
    let full = || length(100.0, sm::LengthUnit::Percent);
    for display in ["flex", "block", "grid"] {
        for (width, minimum, expected_width, expected_height) in [
            (full(), None, 120.0, 90.0),
            (px(100.0), None, 100.0, 90.0),
            (full(), Some(150.0), 150.0, 90.0),
            (px(240.0), None, 240.0, 120.0),
        ] {
            let mut inner = element("inner", "div", vec![]);
            inner.style.extend([
                declaration(P::Display, keyword("block")),
                declaration(P::Width, full()),
                declaration(P::Height, full()),
            ]);
            let mut frame = element("frame", "div", vec![sm::Node::Element(inner)]);
            frame.style.extend([
                declaration(P::Display, keyword(display)),
                declaration(P::Width, width),
                declaration(P::Height, full()),
                declaration(P::MinHeight, px(90.0)),
                declaration(P::AspectRatio, sm::StyleValue::Number { value: 2.0 }),
            ]);
            if let Some(minimum) = minimum {
                frame.style.push(declaration(P::MinWidth, px(minimum)));
            }
            let mut parent = element("parent", "div", vec![sm::Node::Element(frame)]);
            parent.style.extend([
                declaration(P::Display, keyword("block")),
                declaration(P::Width, px(120.0)),
            ]);
            let mut root = element("root", "div", vec![sm::Node::Element(parent)]);
            root.style.push(declaration(P::Display, keyword("block")));
            let tree = layout_test_tree(root);
            for id in ["frame", "inner"] {
                let b = box_by_id(&tree, id);
                assert!(
                    (b.width - expected_width).abs() < 0.01,
                    "{display} {id} width {} expected {expected_width}",
                    b.width
                );
                assert!(
                    (b.height - expected_height).abs() < 0.01,
                    "{display} {id} height {} expected {expected_height}",
                    b.height
                );
            }
        }
    }
}

#[test]
fn explicit_aspect_ratio_sizes_the_automatic_cross_axis() {
    let mut frame = element("frame", "div", Vec::new());
    frame.style.extend([
        declaration(sm::StyleProperty::Display, keyword("block")),
        declaration(sm::StyleProperty::Width, px(200.0)),
        declaration(
            sm::StyleProperty::AspectRatio,
            sm::StyleValue::Number { value: 2.0 },
        ),
    ]);
    let tree = layout_test_tree(frame);
    let frame_box = box_by_id(&tree, "frame");
    assert!((frame_box.width - 200.0).abs() < 0.01, "{frame_box:?}");
    assert!((frame_box.height - 100.0).abs() < 0.01, "{frame_box:?}");
}

#[test]
fn explicit_aspect_ratio_overrides_intrinsic_replaced_ratio() {
    fn literal(value: &str) -> sm::Expr {
        sm::Expr::Literal {
            value: serde_json::Value::String(value.to_owned()),
        }
    }
    let mut image = element("image", "img", Vec::new());
    image.props.insert("width".to_owned(), literal("400"));
    image.props.insert("height".to_owned(), literal("300"));
    image.style.extend([
        declaration(sm::StyleProperty::Display, keyword("block")),
        declaration(sm::StyleProperty::Width, px(200.0)),
        declaration(
            sm::StyleProperty::AspectRatio,
            sm::StyleValue::Number { value: 2.0 },
        ),
    ]);
    let tree = layout_test_tree(image);
    let image_box = box_by_id(&tree, "image");
    assert!((image_box.width - 200.0).abs() < 0.01, "{image_box:?}");
    assert!((image_box.height - 100.0).abs() < 0.01, "{image_box:?}");
}

#[test]
// Grid items with percentage sizes and compressible replaced content follow CSS Grid 1
// §6.6 (<https://www.w3.org/TR/css-grid-1/#min-size-auto>) and CSS Sizing 3 §5.2
// (<https://www.w3.org/TR/css-sizing-3/#replaced-intrinsic>).
fn grid_capture_frame_keeps_explicit_ratio_with_percentage_replaced_child() {
    fn number_literal(value: f64) -> sm::Expr {
        sm::Expr::Literal {
            value: serde_json::Value::Number(serde_json::Number::from_f64(value).expect("finite")),
        }
    }
    let mut image = element("image", "img", Vec::new());
    image
        .props
        .insert("intrinsicWidth".to_owned(), number_literal(400.0));
    image
        .props
        .insert("intrinsicHeight".to_owned(), number_literal(200.0));
    image.style.extend([
        declaration(
            sm::StyleProperty::Width,
            sm::StyleValue::Length {
                value: 100.0,
                unit: sm::LengthUnit::Percent,
            },
        ),
        declaration(
            sm::StyleProperty::Height,
            sm::StyleValue::Length {
                value: 100.0,
                unit: sm::LengthUnit::Percent,
            },
        ),
    ]);
    let mut frame = element("frame", "div", vec![sm::Node::Element(image)]);
    frame.style.extend([
        declaration(sm::StyleProperty::Display, keyword("grid")),
        declaration(sm::StyleProperty::Width, px(200.0)),
        declaration(
            sm::StyleProperty::AspectRatio,
            sm::StyleValue::Number { value: 2.0 },
        ),
    ]);
    let tree = layout_test_tree(frame);
    let frame_box = box_by_id(&tree, "frame");
    let image_box = box_by_id(&tree, "image");
    assert!((frame_box.width - 200.0).abs() < 0.01, "{frame_box:?}");
    assert!((frame_box.height - 100.0).abs() < 0.01, "{frame_box:?}");
    assert!((image_box.width - 200.0).abs() < 0.01, "{image_box:?}");
    assert!((image_box.height - 100.0).abs() < 0.01, "{image_box:?}");
}

/// Sizes measured in Chrome: a block `<img width="700" height="500">` in a block of 583px, with
/// a file of 700x443 and without one.
#[test]
fn an_automatic_side_of_a_block_picture_has_the_ratio_of_its_file() {
    use sm::StyleProperty as P;
    let wide = || (P::Width, length(100.0, sm::LengthUnit::Percent));
    let auto = |side| (side, keyword("auto"));
    let file = Some((700, 443));
    for (name, style, file, expected) in [
        ("full", vec![wide(), auto(P::Height)], file, (583.0, 368.95)),
        ("height", vec![auto(P::Height)], file, (700.0, 443.0)),
        ("width", vec![auto(P::Width)], file, (790.06, 500.0)),
        (
            "both",
            vec![auto(P::Width), auto(P::Height)],
            file,
            (700.0, 443.0),
        ),
        ("neither", vec![], file, (700.0, 500.0)),
        (
            "full without a file",
            vec![wide(), auto(P::Height)],
            None,
            (583.0, 416.42),
        ),
        (
            "height without a file",
            vec![auto(P::Height)],
            None,
            (700.0, 500.0),
        ),
    ] {
        let mut picture = displayed(element("picture", "img", Vec::new()), "block");
        let mut sides = vec![("width", 700), ("height", 500)];
        if let Some((width, height)) = file {
            sides.extend([("intrinsicWidth", width), ("intrinsicHeight", height)]);
        }
        for (side, value) in sides {
            let value = serde_json::json!(value);
            (picture.props).insert(side.to_owned(), sm::Expr::Literal { value });
        }
        let style = style.into_iter();
        (picture.style).extend(style.map(|(side, value)| declaration(side, value)));
        let mut around = element("around", "div", vec![sm::Node::Element(picture)]);
        around.style.push(declaration(P::Width, px(583.0)));
        let tree = layout_test_tree(around);
        let shown = box_by_id(&tree, "picture");
        assert!(
            (shown.width - expected.0).abs() < 0.02 && (shown.height - expected.1).abs() < 0.02,
            "{name}: {} x {}, not {expected:?}",
            shown.width,
            shown.height
        );
    }
}
