//! The indent of the first line.

use super::*;
use crate::{
    engine::leaf_context::TextIndent,
    style::{FontUnitMetrics, LayoutEnvironment},
};

#[test]
fn text_indent_offsets_only_the_first_line_and_narrows_it() {
    let mut leaf = displayed(
        element(
            "indent-leaf",
            "div",
            vec![text("indent-text", "aaaa aaaa aaaa aaaa")],
        ),
        "block",
    );
    leaf.style.extend([
        declaration(sm::StyleProperty::Width, px(100.0)),
        declaration(sm::StyleProperty::FontSize, px(10.0)),
        declaration(sm::StyleProperty::LineHeight, px(12.0)),
        declaration(sm::StyleProperty::TextIndent, px(35.0)),
    ]);

    let tree = layout_test_tree(leaf);
    let leaf_box = box_by_id(&tree, "indent-leaf");
    assert_eq!(leaf_box.height, 24.0, "{leaf_box:?}");
    let first_x = leaf_box
        .text_lines
        .iter()
        .filter(|fragment| fragment.line == 0)
        .map(|fragment| fragment.x)
        .fold(f64::INFINITY, f64::min);
    let later_x = leaf_box
        .text_lines
        .iter()
        .filter(|fragment| fragment.line == 1)
        .map(|fragment| fragment.x)
        .fold(f64::INFINITY, f64::min);
    assert!((first_x - 35.0).abs() < 0.001, "{leaf_box:?}");
    assert!(later_x.abs() < 0.001, "{leaf_box:?}");
}

#[test]
fn negative_text_indent_can_move_the_first_line_before_the_content_edge() {
    let mut leaf = displayed(
        element(
            "negative-indent-leaf",
            "div",
            vec![text("negative-indent-text", "aaaa aaaa aaaa aaaa")],
        ),
        "block",
    );
    leaf.style.extend([
        declaration(sm::StyleProperty::Width, px(80.0)),
        declaration(sm::StyleProperty::FontSize, px(10.0)),
        declaration(sm::StyleProperty::LineHeight, px(12.0)),
        declaration(sm::StyleProperty::TextIndent, px(-20.0)),
    ]);

    let tree = layout_test_tree(leaf);
    let leaf_box = box_by_id(&tree, "negative-indent-leaf");
    assert_eq!(leaf_box.height, 12.0, "{leaf_box:?}");
    let first_x = leaf_box
        .text_lines
        .iter()
        .filter(|fragment| fragment.line == 0)
        .map(|fragment| fragment.x)
        .fold(f64::INFINITY, f64::min);
    assert!((first_x + 20.0).abs() < 0.001, "{leaf_box:?}");
}

#[test]
fn percentage_text_indent_uses_the_content_width() {
    let mut leaf = displayed(
        element(
            "percent-indent-leaf",
            "div",
            vec![text("percent-indent-text", "aaaa aaaa aaaa aaaa")],
        ),
        "block",
    );
    leaf.style.extend([
        declaration(sm::StyleProperty::BoxSizing, keyword("border-box")),
        declaration(sm::StyleProperty::Width, px(120.0)),
        declaration(sm::StyleProperty::PaddingStart, px(10.0)),
        declaration(sm::StyleProperty::PaddingEnd, px(10.0)),
        declaration(sm::StyleProperty::FontSize, px(10.0)),
        declaration(sm::StyleProperty::LineHeight, px(12.0)),
        declaration(
            sm::StyleProperty::TextIndent,
            length(20.0, sm::LengthUnit::Percent),
        ),
    ]);

    let tree = layout_test_tree(leaf);
    let leaf_box = box_by_id(&tree, "percent-indent-leaf");
    assert_eq!(leaf_box.height, 24.0, "{leaf_box:?}");
    let first_x = leaf_box
        .text_lines
        .iter()
        .filter(|fragment| fragment.line == 0)
        .map(|fragment| fragment.x)
        .fold(f64::INFINITY, f64::min);
    // The padding edge is at x=10 and 20% of the 100px content width is 20px.
    assert!((first_x - 30.0).abs() < 0.001, "{leaf_box:?}");
}

#[test]
fn text_indent_is_inherited_by_child_block_text() {
    let child = displayed(
        element(
            "indent-child",
            "div",
            vec![text("indent-child-text", "aaaa aaaa aaaa aaaa")],
        ),
        "block",
    );
    let mut parent = displayed(
        element("indent-parent", "div", vec![sm::Node::Element(child)]),
        "block",
    );
    parent.style.extend([
        declaration(sm::StyleProperty::Width, px(100.0)),
        declaration(sm::StyleProperty::FontSize, px(10.0)),
        declaration(sm::StyleProperty::LineHeight, px(12.0)),
        declaration(sm::StyleProperty::TextIndent, px(30.0)),
    ]);

    let tree = layout_test_tree(parent);
    let child_box = box_by_id(&tree, "indent-child");
    let first_x = child_box
        .text_lines
        .iter()
        .filter(|fragment| fragment.line == 0)
        .map(|fragment| fragment.x)
        .fold(f64::INFINITY, f64::min);
    assert!((first_x - 30.0).abs() < 0.001, "{child_box:?}");
}

#[test]
fn only_the_first_anonymous_block_in_mixed_content_is_indented() {
    let middle = element(
        "indent-middle-block",
        "div",
        vec![text("indent-middle-text", "middle")],
    );
    let mut parent = displayed(
        element(
            "mixed-indent-parent",
            "div",
            vec![
                text("mixed-indent-first", "first"),
                sm::Node::Element(middle),
                text("mixed-indent-second", "second"),
            ],
        ),
        "block",
    );
    parent.style.extend([
        declaration(sm::StyleProperty::Width, px(100.0)),
        declaration(sm::StyleProperty::FontSize, px(10.0)),
        declaration(sm::StyleProperty::LineHeight, px(12.0)),
        declaration(sm::StyleProperty::TextIndent, px(30.0)),
    ]);

    let tree = layout_test_tree(parent);
    let mut anonymous = Vec::new();
    flatten_boxes(&tree.root, &mut anonymous);
    let mut anonymous = anonymous
        .into_iter()
        .filter(|node| node.kind == "anonymous-block")
        .collect::<Vec<_>>();
    anonymous.sort_by(|a, b| a.y.total_cmp(&b.y));
    assert_eq!(anonymous.len(), 2, "{tree:?}");
    let first_x = anonymous[0]
        .text_lines
        .iter()
        .map(|fragment| fragment.x)
        .fold(f64::INFINITY, f64::min);
    let second_x = anonymous[1]
        .text_lines
        .iter()
        .map(|fragment| fragment.x)
        .fold(f64::INFINITY, f64::min);
    assert!((first_x - 30.0).abs() < 0.001, "{anonymous:?}");
    assert!(second_x.abs() < 0.001, "{anonymous:?}");
}

#[test]
fn percentage_text_indent_is_zero_while_measuring_intrinsic_size() {
    let indent = TextIndent {
        value: length(20.0, sm::LengthUnit::Percent),
        env: LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            viewport_gutter: 0.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        },
        font_size: 10.0,
    };
    assert_eq!(indent.px(None, true), Some(0.0));
    assert_eq!(indent.px(Some(100.0), false), Some(20.0));
}
