//! Boxes that HTML elements have without a style of the page. The numbers are what Chrome
//! gives for the same content with the font of the deterministic measurer: 0.52em for an
//! ASCII glyph.

use super::*;
use crate::engine::html_boxes::{broken_image_id, fieldset_content_id};
use sm::StyleProperty as P;

fn attributes(element: &mut sm::Element, attributes: &[(&str, serde_json::Value)]) {
    for (name, value) in attributes {
        element.props.insert(
            (*name).to_owned(),
            sm::Expr::Literal {
                value: value.clone(),
            },
        );
    }
}

fn styled(mut element: sm::Element, style: &[(P, sm::StyleValue)]) -> sm::Element {
    for (property, value) in style {
        element.style.push(declaration(*property, value.clone()));
    }
    element
}

fn block(id: &str, tag: &str, children: Vec<sm::Node>) -> sm::Element {
    styled(
        element(id, tag, children),
        &[(P::Display, keyword("block"))],
    )
}

fn place(node: &BoxNode) -> (f64, f64, f64, f64) {
    (node.x, node.y, node.width, node.height)
}

#[test]
fn an_outside_marker_of_a_right_to_left_item_stands_right_of_it() {
    let marked = |marker, id: &str| {
        let mut li = element(id, "li", vec![text("text", "One")]);
        li.marker = Some(Box::new(marker));
        styled(
            li,
            &[
                (P::WritingDirection, keyword("rtl")),
                (P::PaddingEnd, px(0.0)),
                (P::Width, px(200.0)),
            ],
        )
    };
    let tree = layout_test_tree(marked(symbolic_list_marker(false, "disc", 16.0), "li"));
    let marker = box_by_id(&tree, "li::marker");
    let symbol = marker.text_lines[0].marker_symbol.as_ref().expect("symbol");
    // The mirror of a left-to-right item: the disc is as far from the text on its own side.
    let mirrored = {
        let mut li = element("li", "li", vec![text("text", "One")]);
        li.marker = Some(Box::new(symbolic_list_marker(false, "disc", 16.0)));
        layout_test_tree(styled(li, &[(P::Width, px(200.0))]))
    };
    let other = box_by_id(&mirrored, "li::marker");
    let other_symbol = other.text_lines[0].marker_symbol.as_ref().expect("symbol");
    let right_gap = marker.x + symbol.x - 200.0;
    let left_gap = -(other.x + other_symbol.x + other_symbol.width);
    assert!(
        (right_gap - left_gap).abs() < 1e-6,
        "{right_gap} {left_gap}"
    );

    let tree = layout_test_tree(marked(list_marker(false, "12. ", 16.0), "li"));
    let marker = box_by_id(&tree, "li::marker");
    let shown: String = marker
        .text_lines
        .iter()
        .map(|line| line.text.as_str())
        .collect();
    assert!((marker.x - 200.0).abs() < 1e-6, "{}", marker.x);
    assert_eq!(shown, " .12");
    assert_eq!(marker.text_lines.len(), 1, "{:?}", marker.text_lines);
}

#[test]
fn a_broken_image_is_a_small_picture_and_its_words() {
    let image = |own: &[(&str, serde_json::Value)]| {
        let mut image = styled(
            element("image", "img", Vec::new()),
            &[(P::Opacity, sm::StyleValue::Number { value: 1.0 })],
        );
        attributes(&mut image, own);
        let root = block("root", "div", vec![sm::Node::Element(image)]);
        layout_test_tree(styled(root, &[(P::Width, px(300.0))]))
    };
    let broken = ("imageBroken", true.into());
    let address = ("src", "missing.png".into());
    // Words: the picture stands before them in the line.
    let tree = image(&[address.clone(), broken.clone(), ("alt", "Alt".into())]);
    let icon = box_by_id(&tree, &broken_image_id("image"));
    assert_eq!((icon.x, icon.width, icon.height), (0.0, 16.0, 16.0));
    // No words and no size: the picture alone.
    let tree = image(&[address.clone(), broken.clone()]);
    let icon = box_by_id(&tree, &broken_image_id("image"));
    assert_eq!((icon.width, icon.height), (16.0, 16.0));
    // No words but a size: a box of that size.
    let (width, height) = (("width", 120.into()), ("height", 60.into()));
    let tree = image(&[address, broken, width, height]);
    let box_ = box_by_id(&tree, "image");
    assert_eq!((box_.width, box_.height), (120.0, 60.0));
    // Nothing to load and nothing to say.
    let tree = image(&[]);
    let mut boxes = Vec::new();
    flatten_boxes(&tree.root, &mut boxes);
    assert!(boxes.iter().all(|node| node.id != broken_image_id("image")));
}

#[test]
fn a_legend_stands_on_the_border_of_its_fieldset() {
    // HTML §15.3.13. The border of the fieldset starts at the middle of the legend and its
    // content under the legend and the padding.
    let legend = styled(
        block("legend", "legend", vec![text("word", "Name")]),
        &[(P::Height, px(20.0))],
    );
    let body = styled(block("body", "div", Vec::new()), &[(P::Height, px(30.0))]);
    let mut border = Vec::new();
    for side in [
        P::BorderTopWidth,
        P::BorderRightWidth,
        P::BorderBottomWidth,
        P::BorderLeftWidth,
    ] {
        border.push((side, px(2.0)));
    }
    for side in [
        P::BorderTopStyle,
        P::BorderRightStyle,
        P::BorderBottomStyle,
        P::BorderLeftStyle,
    ] {
        border.push((side, keyword("solid")));
    }
    for side in [
        P::PaddingTop,
        P::PaddingBottom,
        P::PaddingStart,
        P::PaddingEnd,
    ] {
        border.push((side, px(5.0)));
    }
    border.push((P::Width, px(200.0)));
    let fieldset = styled(
        block(
            "fieldset",
            "fieldset",
            vec![sm::Node::Element(legend), sm::Node::Element(body)],
        ),
        &border,
    );
    let tree = layout_test_tree(fieldset);
    let fieldset = box_by_id(&tree, "fieldset");
    let legend = box_by_id(&tree, "legend");
    let content = box_by_id(&tree, &fieldset_content_id("fieldset"));
    // The words of the legend and no more: four glyphs.
    assert_eq!(legend.y, 0.0);
    assert!(legend.width < 60.0, "{legend:?}");
    assert_eq!((content.y, content.height), (25.0, 30.0));
    assert_eq!(fieldset.height, 20.0 + 5.0 + 30.0 + 5.0 + 2.0);
    let area = fieldset.decoration_area.as_ref().expect("area");
    assert_eq!((area.y, area.height), (9.0, fieldset.height - 9.0));
}

#[test]
fn a_closed_details_shows_no_loose_text() {
    let details = |open: bool| {
        let summary = block("summary", "summary", vec![text("label", "More")]);
        let mut details = block(
            "details",
            "details",
            vec![sm::Node::Element(summary), text("loose", "Text")],
        );
        if open {
            attributes(&mut details, &[("open", true.into())]);
        }
        let tree = layout_test_tree(details);
        let height = |id: &str| box_by_id(&tree, id).height;
        (height("details"), height("summary"))
    };
    let (whole, summary) = details(false);
    assert_eq!(whole, summary);
    let (whole, summary) = details(true);
    assert!(whole > summary);
}

fn control(tag: &str, own: &[(&str, serde_json::Value)], style: &[(P, sm::StyleValue)]) -> BoxTree {
    let mut control = styled(
        element("control", tag, Vec::new()),
        &[(P::Display, keyword("inline-block"))],
    );
    attributes(&mut control, own);
    let control = styled(control, style);
    layout_test_tree(block("root", "div", vec![sm::Node::Element(control)]))
}

#[test]
fn a_native_check_box_has_no_border_and_no_padding() {
    // Chrome: `<input type=checkbox style="border:2px solid;padding:3px">` is 13 by 13.
    let frame = [
        (P::BorderTopWidth, px(2.0)),
        (P::BorderTopStyle, keyword("solid")),
        (P::PaddingStart, px(3.0)),
    ];
    let own = [("type", "checkbox".into())];
    let tree = control("input", &own, &frame);
    assert_eq!(place(box_by_id(&tree, "control")).2, 13.0);
    assert_eq!(place(box_by_id(&tree, "control")).3, 13.0);
    let mut plain = frame.to_vec();
    plain.push((P::Appearance, keyword("none")));
    let tree = control("input", &own, &plain);
    assert_eq!(place(box_by_id(&tree, "control")).2, 3.0);
    assert_eq!(place(box_by_id(&tree, "control")).3, 2.0);
}

#[test]
fn a_slider_with_suggestions_has_room_for_their_marks() {
    // Chrome: 129 by 16, and 22 high when `list` names a `<datalist>` of the document.
    let slider = |list: &str| {
        let mut slider = styled(
            element("control", "input", Vec::new()),
            &[(P::Display, keyword("inline-block"))],
        );
        attributes(
            &mut slider,
            &[("type", "range".into()), ("list", list.into())],
        );
        let mut marks = styled(
            element("marks", "datalist", Vec::new()),
            &[(P::Display, keyword("none"))],
        );
        attributes(&mut marks, &[("id", "l".into())]);
        let children = vec![sm::Node::Element(slider), sm::Node::Element(marks)];
        let tree = layout_test_tree(block("root", "div", children));
        let node = box_by_id(&tree, "control");
        (node.width, node.height)
    };
    assert_eq!(slider("l"), (129.0, 22.0));
    assert_eq!(slider("other"), (129.0, 16.0));
    // A count of marks needs the same room.
    let own = [("type", "range".into())];
    for (count, height) in [(0.0, 16.0), (5.0, 22.0)] {
        let marks = [(P::TickMarks, sm::StyleValue::Number { value: count })];
        let tree = control("input", &own, &marks);
        assert_eq!(box_by_id(&tree, "control").height, height, "{count}");
    }
    let places = [(P::TickMarkPositions, keyword("\"0.2 0.5\""))];
    let tree = control("input", &own, &places);
    assert_eq!(box_by_id(&tree, "control").height, 22.0);
}

#[test]
fn a_poster_gives_a_video_its_size() {
    let size = |own: &[(&str, serde_json::Value)]| {
        let tree = control("video", own, &[]);
        let node = box_by_id(&tree, "control");
        (node.width, node.height)
    };
    assert_eq!(size(&[]), (300.0, 150.0));
    let poster = [
        ("poster", "a.png".into()),
        ("intrinsicWidth", 80.into()),
        ("intrinsicHeight", 60.into()),
    ];
    assert_eq!(size(&poster), (80.0, 60.0));
}

#[test]
fn an_image_can_have_its_middle_on_that_of_the_line_or_of_the_text() {
    // Android `PlaceholderSpan`: the middle of the line, which grows on both sides, and the
    // middle of the ascent and descent of the text.
    let laid_out = |align: &str, height: f64| {
        let image = styled(
            element("image", "img", Vec::new()),
            &[
                (P::Width, px(40.0)),
                (P::Height, px(height)),
                (P::VerticalAlign, keyword(align)),
            ],
        );
        let nodes = vec![text("word", "Text"), sm::Node::Element(image)];
        let root = styled(
            block("root", "div", nodes),
            &[(P::FontSize, px(10.0)), (P::LineHeight, px(20.0))],
        );
        let tree = layout_test_tree(root);
        let (root, image) = (box_by_id(&tree, "root"), box_by_id(&tree, "image"));
        (root.height, image.y - root.y, root.text_lines[0].baseline)
    };
    // A low image leaves the line as it is; a high one makes it 30px high.
    let (height, top, baseline) = laid_out("line-middle", 10.0);
    assert_eq!((height, top), (20.0, 5.0));
    let (tall, over, lower) = laid_out("line-middle", 30.0);
    assert_eq!((tall, over, lower - baseline), (30.0, 0.0, 5.0));
    // The test font reaches 9.7px above the baseline and 2.5px below it: the middle is 3.6px
    // above it.
    let (height, over, baseline) = laid_out("text-middle", 10.0);
    assert_eq!(height, 20.0);
    assert!(
        (over + 5.0 - (baseline - 3.6)).abs() < 0.01,
        "{over} {baseline}"
    );
}

#[test]
fn an_image_can_have_its_middle_on_the_baseline() {
    // HTML §15.4.3 `align=middle`: half of the image is under the baseline of the text.
    let image = styled(
        element("image", "img", Vec::new()),
        &[
            (P::Width, px(40.0)),
            (P::Height, px(30.0)),
            (P::VerticalAlign, keyword("baseline-middle")),
        ],
    );
    let root = block(
        "root",
        "div",
        vec![text("word", "Text"), sm::Node::Element(image)],
    );
    let tree = layout_test_tree(styled(root, &[(P::FontSize, px(10.0))]));
    let root = box_by_id(&tree, "root");
    let image = box_by_id(&tree, "image");
    let line = root
        .text_lines
        .iter()
        .find(|line| line.text.starts_with("Text"))
        .expect("text");
    assert!(
        (image.y + 15.0 - (line.y + line.baseline)).abs() < 0.51,
        "{line:?} {image:?}"
    );
}

#[test]
fn a_field_can_be_as_large_as_its_text() {
    // CSS UI 4 §4.4. Chrome: 28.17 px of text give a 28.17 px wide field, an empty one is one
    // pixel wide, and a number field keeps 11 px for its buttons.
    let size = |tag: &str, own: &[(&str, serde_json::Value)]| {
        let style = [
            (P::FieldSizing, keyword("content")),
            (P::FontSize, px(10.0)),
            (P::LineHeight, px(14.0)),
            (P::WhiteSpace, keyword("pre-wrap")),
        ];
        let tree = control(tag, own, &style);
        let node = box_by_id(&tree, "control");
        (
            (node.width * 100.0).round() / 100.0,
            (node.height * 100.0).round() / 100.0,
        )
    };
    assert_eq!(size("input", &[("value", "hello".into())]), (26.0, 14.0));
    assert_eq!(
        size("input", &[("placeholder", "hey".into())]),
        (15.6, 14.0)
    );
    assert_eq!(size("input", &[]), (1.0, 14.0));
    let number = [("type", "number".into()), ("value", "12".into())];
    assert_eq!(size("input", &number), (21.4, 14.0));
    assert_eq!(size("textarea", &[("value", "hello".into())]), (26.0, 14.0));
    assert_eq!(
        size("textarea", &[("placeholder", "hey".into())]),
        (15.61, 14.0)
    );
    // The text cursor stands on the line after the last line break.
    assert_eq!(size("textarea", &[("value", "hello\n".into())]).1, 28.0);
    assert_eq!(size("textarea", &[]).1, 14.0);
}

#[test]
fn a_line_break_inside_an_inline_block_does_not_break_the_line_around_it() {
    let boxed = styled(
        element("boxed", "div", vec![text("lines", "one\ntwo")]),
        &[
            (P::Display, keyword("inline-block")),
            (P::WhiteSpace, keyword("pre-wrap")),
        ],
    );
    let root = block(
        "root",
        "div",
        vec![text("a", "a"), sm::Node::Element(boxed), text("b", "b")],
    );
    let tree = layout_test_tree(root);
    let boxed = box_by_id(&tree, "boxed");
    let near = |a: f64, b: f64| (a - b).abs() < 0.01;
    assert!(
        near(boxed.width, 24.96) && near(boxed.height, 38.4),
        "{boxed:?}"
    );
    assert!(tree.root.height < 45.0, "one line: {:?}", tree.root);
}

/// The top and the height of each box of a page with an element `tag` over its `main`.
fn boxes_beside_main(tag: &str, display: &sm::StyleValue) -> BTreeMap<String, (f64, f64)> {
    let probe = element("probe", tag, vec![text("source", "body { color: red }")]);
    let probe = styled(probe, &[(P::Display, display.clone())]);
    let main = block("main", "main", vec![text("words", "Orders")]);
    let root = block(
        "root",
        "body",
        vec![sm::Node::Element(probe), sm::Node::Element(main)],
    );
    let tree = layout_test_tree(styled(root, &[(P::Width, px(300.0))]));
    let mut boxes = Vec::new();
    flatten_boxes(&tree.root, &mut boxes);
    let place = |node: &&BoxNode| (node.id.clone(), (node.y, node.height));
    boxes.iter().map(place).collect()
}

#[test]
fn an_element_that_html_hides_stays_hidden_while_its_display_is_unknown() {
    let unknown = sm::StyleValue::Unresolved {
        text: "none".to_owned(),
        reason: "unreadable stylesheet".to_owned(),
        refinement: None,
    };
    for tag in [
        "area", "base", "basefont", "datalist", "head", "link", "meta", "noembed", "noframes",
        "param", "rp", "script", "style", "template", "title",
    ] {
        let boxes = boxes_beside_main(tag, &unknown);
        let height = boxes.get("probe").map_or(0.0, |(_, height)| *height);
        assert_eq!(height, 0.0, "{tag}: {boxes:?}");
        assert_eq!(boxes["main"].0, 0.0, "{tag}: {boxes:?}");
        assert!(boxes["main"].1 > 0.0, "{tag}: {boxes:?}");
        // A page that shows such an element, as `style { display: block }` does.
        let boxes = boxes_beside_main(tag, &keyword("block"));
        assert!(boxes["probe"].1 > 0.0, "{tag}: {boxes:?}");
        assert!(boxes["main"].0 > 0.0, "{tag}: {boxes:?}");
    }
    // Any other element keeps its box.
    for tag in ["div", "p", "span"] {
        let boxes = boxes_beside_main(tag, &unknown);
        assert!(boxes["main"].0 > 0.0, "{tag}: {boxes:?}");
    }
}

#[test]
fn a_list_and_a_route_outlet_have_the_boxes_of_a_plain_container() {
    // The roles say what an element is for. Neither has a space, a marker or a paint of its
    // own: a marker is a part of its item, and an outlet shows only what is in it.
    let boxes = |role: Option<sm::ElementRole>| {
        let mut target = block(
            "target",
            "div",
            vec![
                text("words", "Ag"),
                sm::Node::Element(block("item", "div", vec![text("one", "one")])),
            ],
        );
        target.role = role;
        let tree = layout_test_tree(block("root", "div", vec![sm::Node::Element(target)]));
        ["root", "target", "item"].map(|id| place(box_by_id(&tree, id)))
    };
    let plain = boxes(None);
    assert_eq!(boxes(Some(sm::ElementRole::List)), plain);
    assert_eq!(boxes(Some(sm::ElementRole::RouteOutlet)), plain);
}
