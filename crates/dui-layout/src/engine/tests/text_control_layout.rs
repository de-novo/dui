//! The size of text controls, buttons and lists.

use super::*;
use crate::engine::{
    controls::CONTROL_AVERAGE_CHAR_WIDTH_UNPROVEN, replaced::lengths::REPLACED_SIZE_UNKNOWN,
};

fn select_fixture(id: &str) -> sm::Element {
    element(
        id,
        "select",
        vec![
            sm::Node::Element(element(
                "short-option",
                "option",
                vec![text("short-text", "A")],
            )),
            sm::Node::Element(element(
                "long-option",
                "option",
                vec![text("long-text", "Long language")],
            )),
        ],
    )
}

#[test]
fn closed_select_is_a_leaf_without_option_boxes() {
    let mut select = select_fixture("language-select");
    select
        .style
        .push(declaration(sm::StyleProperty::FontSize, px(10.0)));
    let mut root = element("root", "div", vec![sm::Node::Element(select)]);
    root.style
        .push(declaration(sm::StyleProperty::Direction, keyword("row")));
    let tree = layout_test_tree(root);
    let select_box = box_by_id(&tree, "language-select");
    assert!(select_box.children.is_empty(), "{select_box:?}");
    assert!(select_box.width > 60.0, "{select_box:?}");
    let mut boxes = Vec::new();
    flatten_boxes(&tree.root, &mut boxes);
    assert!(
        !boxes
            .iter()
            .any(|node| node.tag.as_deref() == Some("option"))
    );
}

#[test]
fn a_closed_select_without_its_look_has_the_line_of_its_style() {
    let height = |look: &str, line: Option<f64>| {
        let mut select = select_fixture("s");
        (select.style).extend([
            declaration(sm::StyleProperty::Appearance, keyword(look)),
            declaration(sm::StyleProperty::FontSize, px(16.0)),
        ]);
        (select.style)
            .extend(line.map(|line| declaration(sm::StyleProperty::LineHeight, px(line))));
        let root = element("root", "div", vec![sm::Node::Element(select)]);
        box_by_id(&layout_test_tree(root), "s").height
    };
    assert_eq!(height("none", Some(24.0)), 24.0);
    assert_eq!(height("none", Some(10.0)), 10.0);
    let normal = height("none", None);
    assert_eq!(height("auto", None), normal + 2.0);
    assert_eq!(height("auto", Some(24.0)), normal + 2.0);
}

fn empty_control(tag: &str, sizing: &str) -> sm::Element {
    let mut control = element("control", tag, vec![]);
    control.style.extend([
        declaration(sm::StyleProperty::Display, keyword("inline-block")),
        declaration(sm::StyleProperty::BoxSizing, keyword(sizing)),
        declaration(sm::StyleProperty::Width, px(84.0)),
        declaration(sm::StyleProperty::Height, px(26.0)),
        declaration(sm::StyleProperty::PaddingStart, px(4.0)),
        declaration(sm::StyleProperty::PaddingBottom, px(2.0)),
    ]);
    control
}

#[test]
fn empty_inline_controls_occupy_space_between_text_runs() {
    for tag in ["input", "textarea"] {
        let control = empty_control(tag, "border-box");
        let tree = layout_test_tree(element(
            "root",
            "div",
            vec![
                text("before", "A"),
                sm::Node::Element(control),
                text("after", "B"),
            ],
        ));
        let node = box_by_id(&tree, "control");
        assert_eq!((node.width, node.height), (84.0, 26.0), "{node:?}");
        let root = box_by_id(&tree, "root");
        assert!(root.height >= node.height);
        let lines = &root.text_lines;
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert_eq!((lines[0].text.as_str(), lines[1].text.as_str()), ("A", "B"));
        assert!(
            node.x > 0.0 && lines[1].x >= node.x + node.width - 0.01,
            "{root:?}"
        );
    }
}

#[test]
fn a_control_has_its_size_whatever_its_inner_display_type() {
    for tag in ["select", "input", "textarea", "img"] {
        for display in ["inline", "inline-flex", "inline-grid", "inline-table"] {
            let mut control = empty_control(tag, "border-box");
            control
                .style
                .retain(|item| item.property != sm::StyleProperty::Display);
            control
                .style
                .push(declaration(sm::StyleProperty::Display, keyword(display)));
            // The wrapper is as wide as the control, and a mark is placed at its end.
            let mut wrapper = element("wrapper", "div", vec![sm::Node::Element(control)]);
            wrapper.style.push(declaration(
                sm::StyleProperty::Width,
                keyword("max-content"),
            ));
            let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(wrapper)]));
            let node = box_by_id(&tree, "control");
            assert_eq!((node.width, node.height), (84.0, 26.0), "{tag} {display}");
            let wrapper = box_by_id(&tree, "wrapper");
            assert_eq!(wrapper.width, 84.0, "{tag} {display}");
        }
    }
}

#[test]
fn empty_inline_controls_keep_standalone_content_size_and_wrap_as_one_box() {
    for standalone in [true, false] {
        let mut children = Vec::new();
        if !standalone {
            children.push(text("before", "Start "));
        }
        children.push(sm::Node::Element(empty_control("input", "content-box")));
        let mut root = element("root", "div", children);
        root.style
            .push(declaration(sm::StyleProperty::Width, px(90.0)));
        let tree = layout_test_tree(root);
        let node = box_by_id(&tree, "control");
        assert_eq!((node.width, node.height), (88.0, 28.0), "{node:?}");
        assert_eq!(node.x, 0.0, "{node:?}");
        assert_eq!(node.y >= 16.0, !standalone, "{node:?}");
    }
}

#[test]
fn empty_inline_controls_preserve_unknown_and_hidden_sizes() {
    for tag in ["input", "textarea"] {
        let auto = element("auto", tag, vec![]);
        let mut unknown = element("unknown", tag, vec![]);
        unknown.style.extend([
            declaration(sm::StyleProperty::PaddingStart, px(4.0)),
            declaration(sm::StyleProperty::PaddingBottom, px(2.0)),
            declaration(
                sm::StyleProperty::Width,
                sm::StyleValue::Unresolved {
                    reason: "unresolved width".to_owned(),
                    text: "var(--size)".to_owned(),
                    refinement: None,
                },
            ),
            declaration(sm::StyleProperty::Height, px(26.0)),
        ]);
        let mut hidden = empty_control(tag, "border-box");
        hidden.style[0] = declaration(sm::StyleProperty::Display, keyword("none"));
        let tree = layout_test_tree(element(
            "root",
            "div",
            vec![
                sm::Node::Element(auto),
                sm::Node::Element(unknown),
                sm::Node::Element(hidden),
            ],
        ));
        for id in ["auto", "unknown"] {
            let node = box_by_id(&tree, id);
            // The width of a field needs the average width of the characters.
            assert_eq!(node.width, 0.0, "{node:?}");
            assert!(
                node.unresolved
                    .iter()
                    .any(|s| s.starts_with(REPLACED_SIZE_UNKNOWN)),
                "{node:?}"
            );
        }
        let hidden = box_by_id(&tree, "control");
        assert_eq!((hidden.width, hidden.height), (0.0, 0.0));
    }
}

#[test]
fn empty_inline_controls_require_proven_display_and_keep_textarea_content() {
    let mut unknown = empty_control("input", "border-box");
    unknown.style[0] = declaration(
        sm::StyleProperty::Display,
        sm::StyleValue::Unresolved {
            reason: "runtime class".to_owned(),
            text: "var(--display)".to_owned(),
            refinement: None,
        },
    );
    let textarea = element("populated", "textarea", vec![text("value", "Memo")]);
    let tree = layout_test_tree(element(
        "root",
        "div",
        vec![sm::Node::Element(unknown), sm::Node::Element(textarea)],
    ));
    let control = box_by_id(&tree, "control");
    assert_eq!((control.width, control.height), (0.0, 0.0), "{control:?}");
    assert!(
        control
            .unresolved
            .iter()
            .any(|s| s.starts_with(REPLACED_SIZE_UNKNOWN))
    );
    let populated = box_by_id(&tree, "populated");
    // The control draws its text itself, so the page has no line for it.
    assert_eq!(populated.height, 38.4, "{populated:?}");
    let root = box_by_id(&tree, "root");
    assert!(root.text_lines.is_empty(), "{root:?}");
}

#[test]
fn inline_closed_select_is_atomic_and_hides_option_text() {
    let mut select = select_fixture("language-select");
    select
        .style
        .push(declaration(sm::StyleProperty::FontSize, px(10.0)));
    let mut root = element(
        "root",
        "div",
        vec![
            text("before", "before "),
            sm::Node::Element(select),
            text("after", " after"),
        ],
    );
    root.style
        .push(declaration(sm::StyleProperty::Width, px(300.0)));
    root.style
        .push(declaration(sm::StyleProperty::FontSize, px(10.0)));
    let tree = layout_test_tree(root);
    let select_box = box_by_id(&tree, "language-select");
    assert!(select_box.children.is_empty(), "{select_box:?}");
    assert!(select_box.width > 60.0, "{select_box:?}");
    let root_box = box_by_id(&tree, "root");
    let painted = root_box
        .text_lines
        .iter()
        .map(|line| line.text.as_str())
        .collect::<String>();
    assert!(!painted.contains('\u{feff}'), "{painted:?}");
    assert!(!painted.contains("Long language"), "{painted:?}");
    let mut boxes = Vec::new();
    flatten_boxes(&tree.root, &mut boxes);
    assert!(
        !boxes
            .iter()
            .any(|node| node.tag.as_deref() == Some("option"))
    );
}

#[test]
fn native_control_height_is_intrinsic_while_width_stays_unproven() {
    let mut input = native_text_control("input", "input", "block");
    input.style.extend([
        declaration(sm::StyleProperty::PaddingTop, px(8.0)),
        declaration(sm::StyleProperty::PaddingBottom, px(8.0)),
        declaration(sm::StyleProperty::BorderTopStyle, keyword("solid")),
        declaration(sm::StyleProperty::BorderBottomStyle, keyword("solid")),
        declaration(sm::StyleProperty::BorderTopWidth, px(1.0)),
        declaration(sm::StyleProperty::BorderBottomWidth, px(1.0)),
    ]);
    let mut area = native_text_control("area", "textarea", "block");
    string_prop(&mut area, "rows", "2");
    area.style.extend([
        declaration(sm::StyleProperty::PaddingTop, px(8.0)),
        declaration(sm::StyleProperty::PaddingBottom, px(8.0)),
        declaration(sm::StyleProperty::BorderTopStyle, keyword("solid")),
        declaration(sm::StyleProperty::BorderBottomStyle, keyword("solid")),
        declaration(sm::StyleProperty::BorderTopWidth, px(1.0)),
        declaration(sm::StyleProperty::BorderBottomWidth, px(1.0)),
    ]);
    let tree = layout_test_tree(element(
        "root",
        "div",
        vec![sm::Node::Element(input), sm::Node::Element(area)],
    ));
    for (id, height) in [("input", 30.0), ("area", 42.0)] {
        let node = box_by_id(&tree, id);
        assert!(
            (node.height - height).abs() < 0.01,
            "{id}: {} != {height}: {node:?}",
            node.height
        );
        assert!(
            node.unresolved.iter().any(|reason| reason
                == &format!(
                    "{REPLACED_SIZE_UNKNOWN}: width: {CONTROL_AVERAGE_CHAR_WIDTH_UNPROVEN}"
                )),
            "{id}: {node:?}"
        );
        assert!(
            !node
                .unresolved
                .iter()
                .any(|reason| reason.contains("height:")),
            "{id}: {node:?}"
        );
    }
}

/// A control has no aspect ratio, so one that grows along its row or is as wide as its parent
/// keeps its height.
#[test]
fn a_control_that_gets_wider_keeps_its_height() {
    let height = |grow: Option<f64>| {
        let mut select = select_fixture("choice");
        if let Some(value) = grow {
            select.style.push(declaration(
                sm::StyleProperty::Grow,
                sm::StyleValue::Number { value },
            ));
        }
        let mut root = element("root", "div", vec![sm::Node::Element(select)]);
        root.style.extend([
            declaration(sm::StyleProperty::Display, keyword("flex")),
            declaration(sm::StyleProperty::Direction, keyword("row")),
            declaration(sm::StyleProperty::Width, px(900.0)),
        ]);
        let choice = box_by_id(&layout_test_tree(root), "choice").clone();
        assert_eq!(choice.width > 800.0, grow.is_some(), "{choice:?}");
        choice.height
    };
    assert_eq!(height(Some(1.0)), height(None));
}

/// CSS Sizing 3 §5.2.1: a share of a width that follows the contents is automatic, so the
/// parent is as wide as the control itself, and the control then fills it.
#[test]
fn a_control_as_wide_as_its_shrunk_parent_keeps_its_own_width() {
    let width = |share: bool| {
        let mut select = select_fixture("choice");
        if share {
            let mut full = px(100.0);
            if let sm::StyleValue::Length { unit, .. } = &mut full {
                *unit = sm::LengthUnit::Percent;
            }
            select
                .style
                .push(declaration(sm::StyleProperty::Width, full));
        }
        let parent = element("parent", "div", vec![sm::Node::Element(select)]);
        let mut root = element("root", "div", vec![sm::Node::Element(parent)]);
        for (property, value) in [
            (sm::StyleProperty::Display, "flex"),
            (sm::StyleProperty::Direction, "row"),
        ] {
            root.style.push(declaration(property, keyword(value)));
        }
        let tree = layout_test_tree(root);
        (
            box_by_id(&tree, "parent").width,
            box_by_id(&tree, "choice").width,
        )
    };
    let own = width(false);
    assert!(own.1 > 60.0, "{own:?}");
    assert_eq!(width(true), own);
}

#[test]
fn native_control_height_adds_extras_for_border_box_too() {
    let mut area = native_text_control("area", "textarea", "block");
    string_prop(&mut area, "rows", "2");
    area.style.extend([
        declaration(sm::StyleProperty::BoxSizing, keyword("border-box")),
        declaration(sm::StyleProperty::PaddingTop, px(8.0)),
        declaration(sm::StyleProperty::PaddingBottom, px(8.0)),
        declaration(sm::StyleProperty::BorderTopStyle, keyword("solid")),
        declaration(sm::StyleProperty::BorderBottomStyle, keyword("solid")),
        declaration(sm::StyleProperty::BorderTopWidth, px(1.0)),
        declaration(sm::StyleProperty::BorderBottomWidth, px(1.0)),
    ]);
    let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(area)]));
    let node = box_by_id(&tree, "area");
    assert!((node.height - 42.0).abs() < 0.01, "{node:?}");
    assert!(
        node.unresolved.iter().any(|reason| reason
            == &format!("{REPLACED_SIZE_UNKNOWN}: width: {CONTROL_AVERAGE_CHAR_WIDTH_UNPROVEN}")),
        "{node:?}"
    );
}

#[test]
fn native_inline_control_height_is_intrinsic_while_width_stays_unproven() {
    let mut area = native_text_control("area", "textarea", "inline-block");
    string_prop(&mut area, "rows", "4");
    area.style.extend([
        declaration(sm::StyleProperty::PaddingTop, px(8.0)),
        declaration(sm::StyleProperty::PaddingBottom, px(8.0)),
        declaration(sm::StyleProperty::BorderTopStyle, keyword("solid")),
        declaration(sm::StyleProperty::BorderBottomStyle, keyword("solid")),
        declaration(sm::StyleProperty::BorderTopWidth, px(1.0)),
        declaration(sm::StyleProperty::BorderBottomWidth, px(1.0)),
    ]);
    let tree = layout_test_tree(element(
        "root",
        "div",
        vec![text("before", "A"), sm::Node::Element(area)],
    ));
    let node = box_by_id(&tree, "area");
    assert!((node.height - 66.0).abs() < 0.01, "{node:?}");
    assert!(
        node.unresolved.iter().any(|reason| reason
            == &format!("{REPLACED_SIZE_UNKNOWN}: width: {CONTROL_AVERAGE_CHAR_WIDTH_UNPROVEN}")),
        "{node:?}"
    );
}

#[test]
fn definite_control_axes_do_not_inherit_the_other_axis_unknown() {
    let mut exact = native_text_control("exact", "textarea", "block");
    exact.style.extend([
        declaration(sm::StyleProperty::Width, px(50.0)),
        declaration(sm::StyleProperty::Height, px(22.0)),
    ]);
    let mut wide = native_text_control("wide", "textarea", "block");
    wide.style
        .push(declaration(sm::StyleProperty::Width, px(50.0)));
    let mut tall = native_text_control("tall", "textarea", "block");
    tall.style
        .push(declaration(sm::StyleProperty::Height, px(22.0)));
    let tree = layout_test_tree(element(
        "root",
        "div",
        vec![
            sm::Node::Element(exact),
            sm::Node::Element(wide),
            sm::Node::Element(tall),
        ],
    ));
    let exact = box_by_id(&tree, "exact");
    assert_eq!((exact.width, exact.height), (50.0, 22.0), "{exact:?}");
    assert!(exact.unresolved.is_empty(), "{exact:?}");
    let wide = box_by_id(&tree, "wide");
    assert_eq!(wide.width, 50.0, "{wide:?}");
    assert!((wide.height - 24.0).abs() < 0.01, "{wide:?}");
    assert!(
        !wide
            .unresolved
            .iter()
            .any(|reason| reason.contains(CONTROL_AVERAGE_CHAR_WIDTH_UNPROVEN)),
        "{wide:?}"
    );
    let tall = box_by_id(&tree, "tall");
    assert_eq!(tall.height, 22.0, "{tall:?}");
    assert!(
        tall.unresolved.iter().any(|reason| reason
            == &format!("{REPLACED_SIZE_UNKNOWN}: width: {CONTROL_AVERAGE_CHAR_WIDTH_UNPROVEN}")),
        "{tall:?}"
    );
    assert!(
        !tall
            .unresolved
            .iter()
            .any(|reason| reason.contains("height:")),
        "{tall:?}"
    );
}

#[test]
fn field_sizing_content_sizes_input_to_its_value_text() {
    let mut input = element("control", "input", Vec::new());
    input.props.insert(
        "value".to_owned(),
        sm::Expr::Literal {
            value: serde_json::Value::String("hello".to_owned()),
        },
    );
    input.style.extend([
        declaration(sm::StyleProperty::Appearance, keyword("auto")),
        declaration(sm::StyleProperty::FontSize, px(10.0)),
        declaration(sm::StyleProperty::LineHeight, px(14.0)),
        declaration(sm::StyleProperty::FieldSizing, keyword("content")),
    ]);
    let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(input)]));
    let node = box_by_id(&tree, "control");
    // Deterministic measurer: 5 ASCII glyphs at 0.52em each.
    assert!((node.width - 26.0).abs() < 0.01, "{node:?}");
    assert!((node.height - 14.0).abs() < 0.01, "{node:?}");
    assert!(node.unresolved.is_empty(), "{node:?}");
}

#[test]
fn field_sizing_content_sizes_textarea_to_its_text() {
    let mut control = element("control", "textarea", vec![text("value", "hello world")]);
    control.style.extend([
        declaration(sm::StyleProperty::FontSize, px(10.0)),
        declaration(sm::StyleProperty::LineHeight, px(14.0)),
        declaration(sm::StyleProperty::FieldSizing, keyword("content")),
    ]);
    let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(control)]));
    let node = box_by_id(&tree, "control");
    // Eleven glyphs at 0.52em with a collapsed 0.28em separating space.
    assert!((node.width - 54.8125).abs() < 0.01, "{node:?}");
    assert!((node.height - 14.0).abs() < 0.01, "{node:?}");
    assert!(node.unresolved.is_empty(), "{node:?}");
}

#[test]
fn field_sizing_content_measures_hard_lines_of_a_block_textarea() {
    let mut control = element("control", "textarea", vec![text("value", "hello\nworld")]);
    control.style.extend([
        declaration(sm::StyleProperty::Display, keyword("block")),
        declaration(sm::StyleProperty::FontSize, px(10.0)),
        declaration(sm::StyleProperty::LineHeight, px(14.0)),
        declaration(sm::StyleProperty::WhiteSpace, keyword("pre-line")),
        declaration(sm::StyleProperty::FieldSizing, keyword("content")),
    ]);
    let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(control)]));
    let node = box_by_id(&tree, "control");
    // A block-level control still stretches in width; its height is the two
    // measured hard lines rather than the fixed rows of the UA control.
    assert!((node.height - 28.0).abs() < 0.01, "{node:?}");
    assert!(node.unresolved.is_empty(), "{node:?}");
}

#[test]
fn a_text_area_of_fixed_size_needs_the_width_of_a_character() {
    let mut control = element("control", "textarea", Vec::new());
    control.style.extend([
        declaration(sm::StyleProperty::FontSize, px(10.0)),
        declaration(sm::StyleProperty::FieldSizing, keyword("fixed")),
    ]);
    let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(control)]));
    let node = box_by_id(&tree, "control");
    assert_eq!((node.width, node.height), (0.0, 24.0), "{node:?}");
    assert!(
        node.unresolved
            .iter()
            .any(|reason| reason.starts_with(REPLACED_SIZE_UNKNOWN)),
        "{node:?}"
    );
}

#[test]
fn input_without_field_sizing_stays_on_the_unknown_size_path() {
    let mut input = element("control", "input", Vec::new());
    input.props.insert(
        "value".to_owned(),
        sm::Expr::Literal {
            value: serde_json::Value::String("hello".to_owned()),
        },
    );
    input
        .style
        .push(declaration(sm::StyleProperty::FontSize, px(10.0)));
    let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(input)]));
    let node = box_by_id(&tree, "control");
    assert_eq!((node.width, node.height), (0.0, 12.0), "{node:?}");
    assert!(
        node.unresolved
            .iter()
            .any(|reason| reason.starts_with(REPLACED_SIZE_UNKNOWN)),
        "{node:?}"
    );
}

#[test]
fn substitute_field_metrics_size_the_box_without_proving_the_system_width() {
    #[derive(Default)]
    struct Substitute(DeterministicTextMeasurer);
    impl TextMeasurer for Substitute {
        fn inner(&mut self) -> Option<&mut dyn TextMeasurer> {
            Some(&mut self.0)
        }
        fn measure(&mut self, text: &str, style: &TextStyle, limit: Option<f64>) -> TextMeasure {
            self.0.measure(text, style, limit)
        }
        fn fallback_field_character_widths(&mut self, _: &TextStyle) -> Option<(f64, f64)> {
            Some((7., 10.))
        }
    }
    for display in ["block", "inline-block"] {
        for (tag, expected) in [("input", 143.), ("textarea", 156.)] {
            let field = native_text_control("field", tag, display);
            let root = element("root", "div", vec![sm::Node::Element(field)]);
            let tree = layout_test_tree_with_measurer(root, &mut Substitute::default());
            let node = box_by_id(&tree, "field");
            assert_eq!(node.width, expected, "{display} {tag}");
            assert!(
                [node, &tree.root].iter().any(|b| b
                    .unresolved
                    .iter()
                    .any(|r| r.contains(CONTROL_AVERAGE_CHAR_WIDTH_UNPROVEN))),
                "{display} {tag}"
            );
        }
    }
}
