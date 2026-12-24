//! Boxes that `display` removes, flattens or keeps on their line.

use super::*;

#[test]
fn display_and_zoom_inherit_follow_proven_parent_values_and_preserve_unknowns() {
    let mut flex_child = element("flex-child", "span", Vec::new());
    flex_child
        .style
        .push(declaration(sm::StyleProperty::Display, keyword("inherit")));
    flex_child
        .style
        .push(declaration(sm::StyleProperty::Width, px(40.0)));
    flex_child
        .style
        .push(declaration(sm::StyleProperty::Height, px(20.0)));
    let mut flex_parent = element("flex-parent", "div", vec![sm::Node::Element(flex_child)]);
    flex_parent
        .style
        .push(declaration(sm::StyleProperty::Display, keyword("flex")));

    // Inheriting from an element with no explicit `display` uses the parent's default display:
    // - `span` inside plain `div` inherits `block`
    // - `div` inside plain `span` inherits `inline` and stays folded inside `span`
    let mut block_from_div = element("block-from-div", "span", Vec::new());
    block_from_div
        .style
        .push(declaration(sm::StyleProperty::Display, keyword("inherit")));
    let default_block_parent = element(
        "block-parent",
        "div",
        vec![sm::Node::Element(block_from_div)],
    );

    let mut inline_child = element("inline-child", "div", vec![text("inline-child-text", "hi")]);
    inline_child
        .style
        .push(declaration(sm::StyleProperty::Display, keyword("inherit")));
    let default_inline_parent = element(
        "inline-parent",
        "span",
        vec![sm::Node::Element(inline_child)],
    );

    // Inheriting `display` from an unresolved parent keeps the child unresolved.
    let mut unknown_display_child = element("unknown-display-child", "div", Vec::new());
    unknown_display_child
        .style
        .push(declaration(sm::StyleProperty::Display, keyword("inherit")));
    let mut unknown_display_parent = element(
        "unknown-display-parent",
        "div",
        vec![sm::Node::Element(unknown_display_child)],
    );
    unknown_display_parent.style.push(declaration(
        sm::StyleProperty::Display,
        sm::StyleValue::Unresolved {
            text: "ruby".into(),
            reason: "Unsupported display value".into(),
            refinement: None,
        },
    ));

    // `zoom: inherit` repeats the parent's local zoom (effective zoom = 2 * 2 = 4),
    // while inheriting from an unzoomed parent resolves to initial `1`.
    let mut zoomed_inherit_child = element("zoomed-inherit-child", "div", Vec::new());
    zoomed_inherit_child
        .style
        .push(declaration(sm::StyleProperty::Zoom, keyword("inherit")));
    zoomed_inherit_child
        .style
        .push(declaration(sm::StyleProperty::Width, px(25.0)));
    zoomed_inherit_child
        .style
        .push(declaration(sm::StyleProperty::Height, px(10.0)));
    let mut zoomed_parent = element(
        "zoomed-parent",
        "div",
        vec![sm::Node::Element(zoomed_inherit_child)],
    );
    zoomed_parent.style.push(declaration(
        sm::StyleProperty::Zoom,
        sm::StyleValue::Number { value: 2.0 },
    ));

    let mut initial_zoom_child = element("initial-zoom-child", "div", Vec::new());
    initial_zoom_child
        .style
        .push(declaration(sm::StyleProperty::Zoom, keyword("inherit")));
    initial_zoom_child
        .style
        .push(declaration(sm::StyleProperty::Width, px(30.0)));
    initial_zoom_child
        .style
        .push(declaration(sm::StyleProperty::Height, px(10.0)));
    let unzoomed_parent = element(
        "unzoomed-parent",
        "div",
        vec![sm::Node::Element(initial_zoom_child)],
    );

    let mut unknown_zoom_child = element("unknown-zoom-child", "div", Vec::new());
    unknown_zoom_child
        .style
        .push(declaration(sm::StyleProperty::Zoom, keyword("inherit")));
    let mut unknown_zoom_parent = element(
        "unknown-zoom-parent",
        "div",
        vec![sm::Node::Element(unknown_zoom_child)],
    );
    unknown_zoom_parent.style.push(declaration(
        sm::StyleProperty::Zoom,
        sm::StyleValue::Unresolved {
            text: "reset".into(),
            reason: "Unsupported zoom value".into(),
            refinement: None,
        },
    ));

    let root = element(
        "inherit-root",
        "div",
        vec![
            sm::Node::Element(flex_parent),
            sm::Node::Element(default_block_parent),
            sm::Node::Element(default_inline_parent),
            sm::Node::Element(unknown_display_parent),
            sm::Node::Element(zoomed_parent),
            sm::Node::Element(unzoomed_parent),
            sm::Node::Element(unknown_zoom_parent),
        ],
    );
    let model = test_model(root);
    let (tree, facts) = zoom_layout(&model);
    assert_eq!(
        facts
            .get("flex-child")
            .and_then(|fact| fact.display.as_deref()),
        Some("flex")
    );
    assert_eq!(
        facts
            .get("block-from-div")
            .and_then(|fact| fact.display.as_deref()),
        Some("block")
    );
    assert_eq!(
        facts
            .get("inline-parent")
            .and_then(|fact| fact.display.as_deref()),
        Some("inline"),
        "div with display:inherit inside span must stay inline instead of splitting span"
    );
    let unknown_display_box = box_by_id(&tree, "unknown-display-child");
    assert!(
        unknown_display_box
            .unresolved
            .iter()
            .any(|entry| entry.starts_with("display:")),
        "{unknown_display_box:?}"
    );
    assert_eq!(
        facts
            .get("zoomed-inherit-child")
            .and_then(|fact| fact.effective_zoom),
        Some(4.0)
    );
    let zoomed_box = box_by_id(&tree, "zoomed-inherit-child");
    assert!((zoomed_box.width - 100.0).abs() < 0.001, "{zoomed_box:?}");
    assert_eq!(
        facts
            .get("initial-zoom-child")
            .and_then(|fact| fact.effective_zoom),
        Some(1.0)
    );
    let initial_box = box_by_id(&tree, "initial-zoom-child");
    assert!((initial_box.width - 30.0).abs() < 0.001, "{initial_box:?}");
    let unknown_zoom_box = box_by_id(&tree, "unknown-zoom-child");
    assert!(
        unknown_zoom_box
            .unresolved
            .iter()
            .any(|entry| entry.starts_with("zoom:")),
        "{unknown_zoom_box:?}"
    );
}

#[test]
fn zero_border_width_does_not_expand_the_border_box() {
    let sized = |id: &str, border_width: f64| {
        let mut element = element(id, "div", Vec::new());
        element
            .style
            .push(declaration(sm::StyleProperty::Width, px(10.0)));
        element
            .style
            .push(declaration(sm::StyleProperty::Height, px(10.0)));
        element.style.push(declaration(
            sm::StyleProperty::BorderStyle,
            keyword("solid"),
        ));
        element.style.push(declaration(
            sm::StyleProperty::BorderWidth,
            px(border_width),
        ));
        sm::Node::Element(element)
    };
    let root = element(
        "border-root",
        "div",
        vec![sized("zero-border", 0.0), sized("visible-border", 3.0)],
    );
    let tree = layout_test_tree(root);
    let zero = box_by_id(&tree, "zero-border");
    assert_eq!(zero.width, 10.0);
    assert_eq!(zero.height, 10.0);
    assert_eq!(zero.border.left, 0.0);
    assert_eq!(zero.border.right, 0.0);
    assert_eq!(zero.border.top, 0.0);
    assert_eq!(zero.border.bottom, 0.0);
    let visible = box_by_id(&tree, "visible-border");
    assert_eq!(visible.width, 16.0);
    assert_eq!(visible.height, 16.0);
    assert_eq!(visible.border.left, 3.0);
}

#[test]
fn display_contents_children_participate_in_parent_flex_layout() {
    let mut first = element("contents-first", "div", Vec::new());
    first
        .style
        .push(declaration(sm::StyleProperty::Width, px(20.0)));
    first
        .style
        .push(declaration(sm::StyleProperty::Height, px(10.0)));
    let mut second = element("contents-second", "div", Vec::new());
    second
        .style
        .push(declaration(sm::StyleProperty::Width, px(30.0)));
    second
        .style
        .push(declaration(sm::StyleProperty::Height, px(10.0)));
    let wrapper = displayed(
        element(
            "contents-wrapper",
            "div",
            vec![sm::Node::Element(first), sm::Node::Element(second)],
        ),
        "contents",
    );
    let root = displayed(
        element("root", "div", vec![sm::Node::Element(wrapper)]),
        "flex",
    );
    let tree = layout_test_tree(root);
    let mut boxes = Vec::new();
    flatten_boxes(&tree.root, &mut boxes);
    assert!(
        !boxes.iter().any(|node| node.id == "contents-wrapper"),
        "{tree:#?}"
    );
    let first = box_by_id(&tree, "contents-first");
    let second = box_by_id(&tree, "contents-second");
    assert!(
        (second.x - first.x - 20.0).abs() < 0.001,
        "{first:?} {second:?}"
    );
    assert!((first.width - 20.0).abs() < 0.001, "{first:?}");
    assert!((second.width - 30.0).abs() < 0.001, "{second:?}");
}

#[test]
fn undisplayed_and_contents_flex_children_place_their_text() {
    let child = |id: &str, display: &str| {
        let words = text(&format!("{id}-text"), id);
        sm::Node::Element(displayed(element(id, "span", vec![words]), display))
    };
    for display in ["flex", "grid", "block"] {
        let root = displayed(
            element(
                "root",
                "div",
                vec![
                    child("one", "block"),
                    child("off", "none"),
                    child("two", "contents"),
                ],
            ),
            display,
        );
        let tree = layout_test_tree(root);
        let mut boxes = Vec::new();
        flatten_boxes(&tree.root, &mut boxes);
        let drawn = |word: &str| {
            boxes
                .iter()
                .filter(|node| node.text_lines.iter().any(|line| line.text == word))
                .collect::<Vec<_>>()
        };
        assert!(drawn("off").is_empty(), "{display}: {tree:#?}");
        let two = drawn("two");
        assert_eq!(two.len(), 1, "{display}: {tree:#?}");
        assert!(
            two[0].width > 0.0 && two[0].height > 0.0,
            "{display}: {tree:#?}"
        );
    }
}

#[test]
fn contents_children_stay_on_the_line_around_them() {
    let inner = displayed(element("inner", "b", vec![text("t2", "two ")]), "contents");
    let outer = element("outer", "span", vec![sm::Node::Element(inner)]);
    let last = displayed(
        element("last", "div", vec![text("t3", "three")]),
        "contents",
    );
    let root = element(
        "root",
        "div",
        vec![
            text("t1", "one "),
            sm::Node::Element(outer),
            sm::Node::Element(last),
        ],
    );
    let tree = layout_test_tree(root);
    let lines = &tree.root.text_lines;
    let texts = lines
        .iter()
        .map(|line| line.text.as_str())
        .collect::<Vec<_>>();
    assert_eq!(texts, ["one ", "two ", "three"], "{tree:#?}");
    assert!(lines.iter().all(|line| line.line == 0), "{tree:#?}");
    assert!(
        lines[2].x > lines[1].x && lines[1].x > lines[0].x,
        "{tree:#?}"
    );
}

#[test]
fn undisplayed_child_leaves_the_line_around_it_whole() {
    let hidden = displayed(element("off", "span", vec![text("t2", "off")]), "none");
    let root = element(
        "root",
        "div",
        vec![
            text("t1", "one "),
            sm::Node::Element(hidden),
            text("t3", "two"),
        ],
    );
    let tree = layout_test_tree(root);
    let texts = tree.root.text_lines.iter();
    let texts = texts.map(|line| (line.line, line.text.as_str()));
    assert_eq!(
        texts.collect::<Vec<_>>(),
        [(0, "one "), (0, "two")],
        "{tree:#?}"
    );
    let off = box_by_id(&tree, "off");
    assert_eq!((off.width, off.height), (0.0, 0.0));
}

#[test]
fn block_text_child_keeps_its_padding_inside_the_container() {
    let mut child = element("child", "div", vec![text("words", "words")]);
    child.style.extend([
        declaration(sm::StyleProperty::PaddingStart, px(6.0)),
        declaration(sm::StyleProperty::PaddingEnd, px(6.0)),
        declaration(sm::StyleProperty::MarginStart, px(10.0)),
        declaration(sm::StyleProperty::BoxSizing, keyword("content-box")),
    ]);
    let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(child)]));
    let child = box_by_id(&tree, "child");
    assert!(
        (child.x + child.width - tree.root.width).abs() < 0.001,
        "{tree:#?}"
    );
}

/// Counts the texts it is asked about.
#[derive(Default)]
struct CountingMeasurer {
    inner: DeterministicTextMeasurer,
    asked: Vec<String>,
}

impl TextMeasurer for CountingMeasurer {
    fn measure(&mut self, text: &str, style: &TextStyle, width: Option<f64>) -> TextMeasure {
        self.asked.push(text.to_owned());
        self.inner.measure(text, style, width)
    }
}

/// CSS Display 3 §2.5: `display: none` generates no boxes, so its text is in no line.
#[test]
fn text_in_an_element_that_is_not_displayed_is_not_measured() {
    let deep = sm::Node::Element(element("deep", "p", vec![text("deep-text", "within")]));
    let around = element("around", "div", vec![deep]);
    let mut sheet = element("sheet", "style", vec![text("rules", "a whole style sheet")]);
    sheet.style.push(declaration(
        sm::StyleProperty::MaxLines,
        sm::StyleValue::Number { value: 1.0 },
    ));
    let root = element(
        "root",
        "div",
        vec![
            sm::Node::Element(displayed(sheet, "none")),
            sm::Node::Element(displayed(around, "none")),
            sm::Node::Element(element("shown", "p", vec![text("words", "shown")])),
        ],
    );
    let mut measurer = CountingMeasurer::default();
    let tree = layout_test_tree_with_measurer(root, &mut measurer);

    let asked = |word: &str| measurer.asked.iter().any(|text| text.contains(word));
    assert!(asked("shown"));
    for word in ["sheet", "within"] {
        assert!(!asked(word), "{word}: {:?}", measurer.asked);
    }
    // The boxes stay in the tree without a size.
    for id in ["sheet", "around", "deep"] {
        let node = box_by_id(&tree, id);
        assert_eq!((node.width, node.height), (0.0, 0.0), "{id}");
        assert!(node.text_lines.is_empty(), "{id}");
        assert!(node.unresolved.is_empty(), "{id}: {:?}", node.unresolved);
    }
}
