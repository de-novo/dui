//! Alignment of items, lines and legacy centered blocks.

use super::*;

#[test]
fn balanced_flex_lines_share_items_evenly() {
    use sm::StyleProperty as P;
    let rows = |wrap: &str, lines: Option<f64>| {
        let mut styles = vec![
            declaration(P::Display, keyword("flex")),
            declaration(P::Width, px(100.0)),
            declaration(P::Wrap, keyword(wrap)),
        ];
        if let Some(value) = lines {
            styles.push(declaration(
                P::BalancedLineCount,
                sm::StyleValue::Number { value },
            ));
        }
        let ids = ["a", "b", "c", "d"];
        let items = ids
            .iter()
            .map(|id| {
                block(
                    id,
                    vec![
                        declaration(P::Width, px(30.0)),
                        declaration(P::Height, px(10.0)),
                    ],
                    vec![],
                )
            })
            .collect();
        let tree = laid_out(block("root", styles, items));
        ids.map(|id| box_by_id(&tree, id).y)
    };
    assert_eq!(rows("wrap", None), [0.0, 0.0, 0.0, 10.0]);
    assert_eq!(rows("balance", None), [0.0, 0.0, 10.0, 10.0]);
    assert_eq!(rows("balance-reverse", None), [10.0, 10.0, 0.0, 0.0]);
    assert_eq!(rows("balance", Some(4.0)), [0.0, 10.0, 20.0, 30.0]);
}

#[test]
fn webkit_text_align_values_align_inline_content_as_physical_alignments() {
    for (value, expected_x) in [
        ("-webkit-left", 0.0),
        ("-webkit-center", 44.8),
        ("-webkit-right", 89.6),
    ] {
        let mut root = sized_text_root("root", "aa", 100.0);
        root.style
            .push(declaration(sm::StyleProperty::TextAlign, keyword(value)));
        let tree = layout_test_tree(root);
        let lines = &box_by_id(&tree, "root").text_lines;
        assert_eq!(lines.len(), 1);
        assert!(
            (lines[0].x - expected_x).abs() < 0.01,
            "{value} line x: {:?}",
            lines[0]
        );
    }
}

#[test]
fn webkit_center_aligns_an_overconstrained_block_child() {
    let mut child = element("child", "div", Vec::new());
    child
        .style
        .push(declaration(sm::StyleProperty::Width, px(200.0)));
    child
        .style
        .push(declaration(sm::StyleProperty::Height, px(20.0)));
    let mut root = element("root", "div", vec![sm::Node::Element(child)]);
    root.style
        .push(declaration(sm::StyleProperty::Width, px(500.0)));
    root.style.push(declaration(
        sm::StyleProperty::TextAlign,
        keyword("-webkit-center"),
    ));
    let tree = layout_test_tree(root);
    let child = box_by_id(&tree, "child");
    assert!((child.x - 150.0).abs() < 0.01, "{child:?}");
}

#[test]
fn webkit_right_aligns_an_overconstrained_block_child() {
    let mut child = element("child", "div", Vec::new());
    child
        .style
        .push(declaration(sm::StyleProperty::Width, px(200.0)));
    child
        .style
        .push(declaration(sm::StyleProperty::Height, px(20.0)));
    let mut root = element("root", "div", vec![sm::Node::Element(child)]);
    root.style
        .push(declaration(sm::StyleProperty::Width, px(500.0)));
    root.style.push(declaration(
        sm::StyleProperty::TextAlign,
        keyword("-webkit-right"),
    ));
    let tree = layout_test_tree(root);
    let child = box_by_id(&tree, "child");
    assert!((child.x - 300.0).abs() < 0.01, "{child:?}");
}

#[test]
fn the_innermost_webkit_alignment_wins_for_nested_blocks() {
    let mut grandchild = element("grandchild", "div", Vec::new());
    grandchild
        .style
        .push(declaration(sm::StyleProperty::Width, px(200.0)));
    grandchild
        .style
        .push(declaration(sm::StyleProperty::Height, px(20.0)));
    let mut inner = element("inner", "div", vec![sm::Node::Element(grandchild)]);
    inner
        .style
        .push(declaration(sm::StyleProperty::Width, px(400.0)));
    inner.style.push(declaration(
        sm::StyleProperty::TextAlign,
        keyword("-webkit-right"),
    ));
    let mut outer = element("outer", "div", vec![sm::Node::Element(inner)]);
    outer
        .style
        .push(declaration(sm::StyleProperty::Width, px(500.0)));
    outer.style.push(declaration(
        sm::StyleProperty::TextAlign,
        keyword("-webkit-center"),
    ));
    let tree = layout_test_tree(outer);
    let inner = box_by_id(&tree, "inner");
    let grandchild = box_by_id(&tree, "grandchild");
    assert!((inner.x - 50.0).abs() < 0.01, "{inner:?}");
    assert!((grandchild.x - 250.0).abs() < 0.01, "{grandchild:?}");
}

#[test]
fn webkit_alignment_does_not_realign_a_child_with_an_auto_end_margin() {
    let mut child = element("child", "div", Vec::new());
    child
        .style
        .push(declaration(sm::StyleProperty::Width, px(200.0)));
    child
        .style
        .push(declaration(sm::StyleProperty::Height, px(20.0)));
    child
        .style
        .push(declaration(sm::StyleProperty::MarginEnd, keyword("auto")));
    let mut root = element("root", "div", vec![sm::Node::Element(child)]);
    root.style
        .push(declaration(sm::StyleProperty::Width, px(500.0)));
    root.style.push(declaration(
        sm::StyleProperty::TextAlign,
        keyword("-webkit-center"),
    ));
    let tree = layout_test_tree(root);
    let child = box_by_id(&tree, "child");
    assert!((child.x - 0.0).abs() < 0.01, "{child:?}");
}

#[test]
fn grid_justify_items_aligns_children_along_inline_axis() {
    use sm::StyleProperty as P;
    for (value, expected_x, expected_width, explicit_width) in [
        ("start", 0.0, 40.0, Some(40.0)),
        ("center", 100.0, 40.0, Some(40.0)),
        ("end", 200.0, 40.0, Some(40.0)),
        ("stretch", 0.0, 240.0, None),
    ] {
        let mut child = element("child", "div", vec![]);
        child.style.push(declaration(P::Height, px(20.0)));
        if let Some(width) = explicit_width {
            child.style.push(declaration(P::Width, px(width)));
        }
        let mut root = element("root", "div", vec![sm::Node::Element(child)]);
        root.style = vec![
            declaration(P::Display, keyword("grid")),
            declaration(P::Width, px(240.0)),
            declaration(P::Height, px(100.0)),
            declaration(P::JustifyItems, keyword(value)),
        ];
        let tree = layout_test_tree(root);
        let box_node = box_by_id(&tree, "child");
        assert!(
            (box_node.x - expected_x).abs() < 0.01,
            "justifyItems:{value} expected x={expected_x}, got {box_node:?}"
        );
        assert!(
            (box_node.width - expected_width).abs() < 0.01,
            "justifyItems:{value} expected width={expected_width}, got {box_node:?}"
        );
    }
}

#[test]
fn grid_justify_self_inherits_auto_and_overrides_container_justify_items() {
    use sm::StyleProperty as P;
    for (container, child_value, expected_x, expected_width, explicit_width) in [
        ("end", "auto", 200.0, 40.0, Some(40.0)),
        ("end", "start", 0.0, 40.0, Some(40.0)),
        ("start", "center", 100.0, 40.0, Some(40.0)),
        ("start", "end", 200.0, 40.0, Some(40.0)),
        ("start", "stretch", 0.0, 240.0, None),
    ] {
        let mut child = element("child", "div", vec![]);
        child.style = vec![
            declaration(P::Height, px(20.0)),
            declaration(P::JustifySelf, keyword(child_value)),
        ];
        if let Some(width) = explicit_width {
            child.style.push(declaration(P::Width, px(width)));
        }
        let mut root = element("root", "div", vec![sm::Node::Element(child)]);
        root.style = vec![
            declaration(P::Display, keyword("grid")),
            declaration(P::Width, px(240.0)),
            declaration(P::Height, px(100.0)),
            declaration(P::JustifyItems, keyword(container)),
        ];
        let tree = layout_test_tree(root);
        let box_node = box_by_id(&tree, "child");
        assert!(
            (box_node.x - expected_x).abs() < 0.01,
            "justifyItems:{container} justifySelf:{child_value} expected x={expected_x}, got {box_node:?}"
        );
        assert!(
            (box_node.width - expected_width).abs() < 0.01,
            "justifyItems:{container} justifySelf:{child_value} expected width={expected_width}, got {box_node:?}"
        );
    }
}

#[test]
fn flex_align_self_inherits_auto_and_overrides_container_align_items() {
    use sm::StyleProperty as P;
    for (container, child_value, expected_y, expected_height, explicit_height) in [
        ("end", "auto", 56.0, 24.0, Some(24.0)),
        ("end", "start", 0.0, 24.0, Some(24.0)),
        ("start", "center", 28.0, 24.0, Some(24.0)),
        ("start", "end", 56.0, 24.0, Some(24.0)),
        ("start", "stretch", 0.0, 80.0, None),
    ] {
        let mut child = element("child", "div", vec![]);
        child.style = vec![
            declaration(P::Width, px(32.0)),
            declaration(P::AlignSelf, keyword(child_value)),
        ];
        if let Some(height) = explicit_height {
            child.style.push(declaration(P::Height, px(height)));
        }
        let mut root = element("root", "div", vec![sm::Node::Element(child)]);
        root.style = vec![
            declaration(P::Display, keyword("flex")),
            declaration(P::Direction, keyword("row")),
            declaration(P::Width, px(160.0)),
            declaration(P::Height, px(80.0)),
            declaration(P::AlignItems, keyword(container)),
        ];
        let tree = layout_test_tree(root);
        let box_node = box_by_id(&tree, "child");
        assert!(
            (box_node.y - expected_y).abs() < 0.01,
            "alignItems:{container} alignSelf:{child_value} expected y={expected_y}, got {box_node:?}"
        );
        assert!(
            (box_node.height - expected_height).abs() < 0.01,
            "alignItems:{container} alignSelf:{child_value} expected height={expected_height}, got {box_node:?}"
        );
    }
}

#[test]
fn flex_align_content_distributes_wrapped_lines() {
    use sm::StyleProperty as P;
    for (value, expected_y0, expected_y1, explicit_height, expected_height) in [
        ("start", 0.0, 24.0, Some(24.0), 24.0),
        ("center", 36.0, 60.0, Some(24.0), 24.0),
        ("end", 72.0, 96.0, Some(24.0), 24.0),
        ("stretch", 0.0, 60.0, None, 60.0),
        ("spaceBetween", 0.0, 96.0, Some(24.0), 24.0),
        ("spaceAround", 18.0, 78.0, Some(24.0), 24.0),
        ("spaceEvenly", 24.0, 72.0, Some(24.0), 24.0),
    ] {
        let mut child_a = element("a", "div", vec![]);
        child_a.style = vec![declaration(P::Width, px(100.0))];
        let mut child_b = element("b", "div", vec![]);
        child_b.style = vec![declaration(P::Width, px(100.0))];
        if let Some(height) = explicit_height {
            child_a.style.push(declaration(P::Height, px(height)));
            child_b.style.push(declaration(P::Height, px(height)));
        }
        let mut root = element(
            "root",
            "div",
            vec![sm::Node::Element(child_a), sm::Node::Element(child_b)],
        );
        root.style = vec![
            declaration(P::Display, keyword("flex")),
            declaration(P::Direction, keyword("row")),
            declaration(P::Wrap, keyword("wrap")),
            declaration(P::Width, px(160.0)),
            declaration(P::Height, px(120.0)),
            declaration(P::AlignContent, keyword(value)),
        ];
        let tree = layout_test_tree(root);
        let box_a = box_by_id(&tree, "a");
        let box_b = box_by_id(&tree, "b");
        assert!(
            (box_a.y - expected_y0).abs() < 0.01 && (box_b.y - expected_y1).abs() < 0.01,
            "alignContent:{value} expected y=({expected_y0}, {expected_y1}), got a={box_a:?} b={box_b:?}"
        );
        assert!(
            (box_a.height - expected_height).abs() < 0.01
                && (box_b.height - expected_height).abs() < 0.01,
            "alignContent:{value} expected height={expected_height}, got a={box_a:?} b={box_b:?}"
        );
    }
}
