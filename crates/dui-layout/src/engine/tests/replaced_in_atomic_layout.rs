//! Vector graphics inside atomic inline boxes.

use super::*;

#[test]
fn block_display_svg_inside_atomic_inline_boxes_is_sized_from_css() {
    fn literal(value: &str) -> sm::Expr {
        sm::Expr::Literal {
            value: serde_json::Value::String(value.to_owned()),
        }
    }
    fn icon(id: &str, width: f64) -> sm::Element {
        let mut icon = element(id, "svg", Vec::new());
        icon.props.insert("width".to_owned(), literal("1em"));
        icon.props.insert("height".to_owned(), literal("1em"));
        icon.props
            .insert("viewBox".to_owned(), literal("0 0 24 24"));
        icon.style.extend([
            declaration(sm::StyleProperty::Display, keyword("block")),
            declaration(sm::StyleProperty::Width, length(width, sm::LengthUnit::Rem)),
            declaration(
                sm::StyleProperty::Height,
                length(width, sm::LengthUnit::Rem),
            ),
            declaration(sm::StyleProperty::VerticalAlign, keyword("middle")),
        ]);
        icon
    }

    // Chrome 158 headless/macOS verification of the neutral fixture: a 20x20 block
    // SVG in an 8px-padding inline-block button gives a 36x36 button with the SVG at
    // content offset (8,8), not a 24px line-box height.
    let mut button = element(
        "button",
        "button",
        vec![sm::Node::Element(icon("button-icon", 1.25))],
    );
    button.style.extend([
        declaration(sm::StyleProperty::Display, keyword("inline-block")),
        declaration(sm::StyleProperty::PaddingStart, px(8.0)),
        declaration(sm::StyleProperty::PaddingEnd, px(8.0)),
        declaration(sm::StyleProperty::PaddingTop, px(8.0)),
        declaration(sm::StyleProperty::PaddingBottom, px(8.0)),
        declaration(sm::StyleProperty::FontSize, px(16.0)),
        declaration(sm::StyleProperty::LineHeight, px(24.0)),
    ]);
    let button_case = element("button-case", "div", vec![sm::Node::Element(button)]);

    // The same fixture uses a 16x16 block SVG in an inline-flex badge. Flex items are
    // blockified rather than becoming inline boxes, but their definite replaced size is
    // still a sizing input to the atomic inline badge.
    let mut badge = element(
        "badge",
        "span",
        vec![
            sm::Node::Element(icon("badge-icon", 1.0)),
            text("badge-text", "abcdef"),
        ],
    );
    badge.style.extend([
        declaration(sm::StyleProperty::Display, keyword("inline-flex")),
        declaration(sm::StyleProperty::PaddingStart, px(12.0)),
        declaration(sm::StyleProperty::PaddingEnd, px(12.0)),
        declaration(sm::StyleProperty::PaddingTop, px(4.0)),
        declaration(sm::StyleProperty::PaddingBottom, px(4.0)),
        declaration(sm::StyleProperty::BorderStyle, keyword("solid")),
        declaration(sm::StyleProperty::BorderLeftWidth, px(1.0)),
        declaration(sm::StyleProperty::BorderRightWidth, px(1.0)),
        declaration(sm::StyleProperty::BorderTopWidth, px(1.0)),
        declaration(sm::StyleProperty::BorderBottomWidth, px(1.0)),
        declaration(sm::StyleProperty::FontSize, px(14.0)),
        declaration(sm::StyleProperty::LineHeight, px(20.0)),
    ]);
    let badge_case = element("badge-case", "div", vec![sm::Node::Element(badge)]);
    let root = element(
        "root",
        "div",
        vec![
            sm::Node::Element(button_case),
            sm::Node::Element(badge_case),
        ],
    );
    let tree = layout_test_tree(root);

    let button_box = box_by_id(&tree, "button");
    let button_icon = box_by_id(&tree, "button-icon");
    assert!((button_box.width - 36.0).abs() < 0.01, "{button_box:?}");
    assert!((button_box.height - 36.0).abs() < 0.01, "{button_box:?}");
    assert!((button_icon.width - 20.0).abs() < 0.01, "{button_icon:?}");
    assert!((button_icon.height - 20.0).abs() < 0.01, "{button_icon:?}");
    assert!(
        (button_icon.x - button_box.x - 8.0).abs() < 0.01,
        "{button_icon:?} in {button_box:?}"
    );
    assert!(
        (button_icon.y - button_box.y - 8.0).abs() < 0.01,
        "{button_icon:?} in {button_box:?}"
    );
    assert!(button_box.unresolved.is_empty(), "{button_box:?}");
    assert!(button_icon.unresolved.is_empty(), "{button_icon:?}");

    let badge_box = box_by_id(&tree, "badge");
    let badge_icon = box_by_id(&tree, "badge-icon");
    assert!((badge_icon.width - 16.0).abs() < 0.01, "{badge_icon:?}");
    assert!((badge_icon.height - 16.0).abs() < 0.01, "{badge_icon:?}");
    assert!((badge_box.height - 30.0).abs() < 0.01, "{badge_box:?}");
    assert!(badge_box.width > 16.0 + 26.0, "{badge_box:?}");
    assert!(badge_icon.unresolved.is_empty(), "{badge_icon:?}");
    assert!(badge_box.unresolved.is_empty(), "{badge_box:?}");
}

#[test]
fn block_display_svg_inside_atomic_content_uses_container_layout() {
    fn literal(value: &str) -> sm::Expr {
        sm::Expr::Literal {
            value: serde_json::Value::String(value.to_owned()),
        }
    }
    fn icon(id: &str) -> sm::Element {
        let mut icon = element(id, "svg", Vec::new());
        icon.props
            .insert("viewBox".to_owned(), literal("0 0 24 24"));
        icon.style.extend([
            declaration(sm::StyleProperty::Display, keyword("block")),
            declaration(sm::StyleProperty::Width, px(20.0)),
            declaration(sm::StyleProperty::Height, px(20.0)),
        ]);
        icon
    }
    fn atomic(id: &str, display: &str, children: Vec<sm::Node>) -> sm::Node {
        let mut atomic = element(id, "span", children);
        atomic.style.extend([
            declaration(sm::StyleProperty::Display, keyword(display)),
            declaration(sm::StyleProperty::PaddingStart, px(8.0)),
            declaration(sm::StyleProperty::PaddingEnd, px(8.0)),
            declaration(sm::StyleProperty::PaddingTop, px(8.0)),
            declaration(sm::StyleProperty::PaddingBottom, px(8.0)),
            declaration(sm::StyleProperty::FontSize, px(16.0)),
            declaration(sm::StyleProperty::LineHeight, px(24.0)),
        ]);
        sm::Node::Element(atomic)
    }
    fn column(children: Vec<sm::Node>) -> sm::Node {
        let mut column = element("column", "span", children);
        column.style.extend([
            declaration(sm::StyleProperty::Display, keyword("inline-flex")),
            declaration(sm::StyleProperty::Direction, keyword("column")),
        ]);
        sm::Node::Element(column)
    }

    // In an inline-block the block SVG and the text are stacked as two block boxes
    // (CSS 2.1 §9.2.1.1); a nested inline wrapper is split by its block child; and a
    // column flex container stacks its items. The independent container layout proves
    // those placements instead of treating the atomic content as one flat inline run.
    let root = element(
        "root",
        "div",
        vec![
            atomic(
                "with-text",
                "inline-block",
                vec![
                    sm::Node::Element(icon("with-text-icon")),
                    text("with-text-label", "Label"),
                ],
            ),
            atomic(
                "wrapped",
                "inline-flex",
                vec![sm::Node::Element(element(
                    "wrapper",
                    "span",
                    vec![
                        sm::Node::Element(icon("wrapped-icon")),
                        text("wrapped-label", "Label"),
                    ],
                ))],
            ),
            column(vec![
                sm::Node::Element(icon("column-icon")),
                text("column-label", "Label"),
            ]),
            atomic(
                "spaced",
                "inline-block",
                vec![
                    text("spaced-before", " \n  "),
                    sm::Node::Element(icon("spaced-icon")),
                    text("spaced-after", "\n"),
                ],
            ),
        ],
    );
    let tree = layout_test_tree(root);
    for id in ["with-text-icon", "wrapped-icon", "column-icon"] {
        let icon = box_by_id(&tree, id);
        assert!(icon.unresolved.is_empty(), "{icon:?}");
    }

    let with_text = box_by_id(&tree, "with-text");
    let with_text_icon = box_by_id(&tree, "with-text-icon");
    assert!((with_text.width - 57.6).abs() < 0.01, "{with_text:?}");
    assert!((with_text.height - 60.0).abs() < 0.01, "{with_text:?}");
    assert!(
        (with_text_icon.x - with_text.x - 8.0).abs() < 0.01
            && (with_text_icon.y - with_text.y - 8.0).abs() < 0.01,
        "{with_text_icon:?} in {with_text:?}"
    );

    let wrapped = box_by_id(&tree, "wrapped");
    let wrapper = box_by_id(&tree, "wrapper");
    let wrapped_icon = box_by_id(&tree, "wrapped-icon");
    assert!((wrapped.width - 57.6).abs() < 0.01, "{wrapped:?}");
    assert!((wrapped.height - 60.0).abs() < 0.01, "{wrapped:?}");
    assert!(
        (wrapper.x - wrapped.x - 8.0).abs() < 0.01
            && (wrapper.y - wrapped.y - 8.0).abs() < 0.01
            && (wrapper.height - 44.0).abs() < 0.01,
        "{wrapper:?} in {wrapped:?}"
    );
    assert!(
        (wrapped_icon.x - wrapper.x).abs() < 0.01 && (wrapped_icon.y - wrapper.y).abs() < 0.01,
        "{wrapped_icon:?} in {wrapper:?}"
    );

    let column = box_by_id(&tree, "column");
    let column_icon = box_by_id(&tree, "column-icon");
    let column_label = box_by_id(&tree, "column-label");
    assert!((column.width - 41.6).abs() < 0.01, "{column:?}");
    assert!((column.height - 39.2).abs() < 0.01, "{column:?}");
    assert!(
        (column_icon.x - column.x).abs() < 0.01
            && (column_icon.y - column.y).abs() < 0.01
            && (column_label.y - column_icon.y - 20.0).abs() < 0.01,
        "{column_icon:?} and {column_label:?} in {column:?}"
    );

    // Collapsible white space beside the sole block child generates no box
    // (CSS 2.1 §9.2.2.1): the box is still the 36x36 the sole child proves.
    let spaced = box_by_id(&tree, "spaced");
    let spaced_icon = box_by_id(&tree, "spaced-icon");
    assert!(spaced_icon.unresolved.is_empty(), "{spaced_icon:?}");
    assert!((spaced.width - 36.0).abs() < 0.01, "{spaced:?}");
    assert!((spaced.height - 36.0).abs() < 0.01, "{spaced:?}");
}

#[test]
fn auto_sized_atomic_inline_includes_nested_svg_replaced_size() {
    fn literal(value: &str) -> sm::Expr {
        sm::Expr::Literal {
            value: serde_json::Value::String(value.to_owned()),
        }
    }
    // SVG 2 §8.12 makes the geometry attributes sizing inputs; CSS 2.1 §9.2.2 makes the
    // inline-block atomic in the parent line while its own content still sizes it.
    let mut icon = element("icon", "svg", Vec::new());
    icon.props.insert("width".to_owned(), literal("16"));
    icon.props.insert("height".to_owned(), literal("16"));
    let mut button = element("button", "button", vec![sm::Node::Element(icon)]);
    button.style = vec![
        declaration(sm::StyleProperty::Display, keyword("inline-block")),
        declaration(sm::StyleProperty::Position, keyword("relative")),
    ];
    let root = element("root", "div", vec![sm::Node::Element(button)]);
    let tree = layout_test_tree(root);
    let button_box = box_by_id(&tree, "button");
    let icon_box = box_by_id(&tree, "icon");
    assert!((button_box.width - 16.0).abs() < 0.01, "{button_box:?}");
    assert!((icon_box.width - 16.0).abs() < 0.01, "{icon_box:?}");
    assert!((icon_box.height - 16.0).abs() < 0.01, "{icon_box:?}");
    assert!(icon_box.unresolved.is_empty(), "{icon_box:?}");
}
