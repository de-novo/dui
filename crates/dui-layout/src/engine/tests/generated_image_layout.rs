//! Image boxes of `content: url()` (CSS Generated Content 3 §2). The cascade turns every
//! `url()` of a `::before` or `::after` content list into an anonymous `img` box, and the
//! layout treats it as a replaced inline box of the image's natural size. Expected values
//! were measured in Chrome 159 with a 20×10 PNG and `font: 10px/12px monospace`,
//! `letter-spacing: -0.822px` and `word-spacing: -2.4px`.

use super::*;
use sm::StyleProperty as P;

fn image(id: &str, size: Option<(u32, u32)>) -> sm::Node {
    let mut image = element(id, "img", vec![]);
    image.props.insert(
        "src".to_owned(),
        sm::Expr::Literal {
            value: "images/dot.png".into(),
        },
    );
    if let Some((width, height)) = size {
        for (name, value) in [("intrinsicWidth", width), ("intrinsicHeight", height)] {
            image.props.insert(
                name.to_owned(),
                sm::Expr::Literal {
                    value: serde_json::json!(value),
                },
            );
        }
    }
    sm::Node::Element(image)
}

fn host(size: Option<(u32, u32)>) -> BoxTree {
    let mut before = element(
        "root::before",
        sm::GENERATED_BEFORE_TAG,
        vec![
            image("root::before/image-0", size),
            text("root::before/text-1", "x"),
        ],
    );
    before
        .style
        .push(declaration(P::Display, keyword("inline")));
    let mut root = element("root", "div", vec![text("t", "ab")]);
    root.style.extend([
        declaration(P::Width, px(200.0)),
        declaration(P::FontSize, px(10.0)),
        declaration(P::LineHeight, px(12.0)),
    ]);
    root.generated_boxes = Some(Box::new(sm::GeneratedBoxes {
        before: Some(sm::Node::Element(before)),
        ..Default::default()
    }));
    layout_test_tree(root)
}

#[test]
fn a_content_image_is_a_replaced_inline_box_of_its_natural_size() {
    let tree = host(Some((20, 10)));
    let image = box_by_id(&tree, "root::before/image-0");
    assert!((image.x - 0.0).abs() < 0.05, "{image:?}");
    assert!((image.width - 20.0).abs() < 0.05, "{image:?}");
    assert!((image.height - 10.0).abs() < 0.05, "{image:?}");
    let mut boxes = Vec::new();
    flatten_boxes(&tree.root, &mut boxes);
    let ab = boxes
        .iter()
        .flat_map(|node| {
            node.text_lines
                .iter()
                .map(move |line| (node.x + line.x, line))
        })
        .find(|(_, line)| line.text == "ab")
        .map(|(x, _)| x);
    // Chrome: the text after the image and the generated "x" starts at 25.2px.
    assert!(ab.is_some_and(|x| (x - 25.2).abs() < 0.05), "{ab:?}");
    // The image's bottom edge sits on the baseline. The line height itself follows the
    // measurer's font ascent, so Chrome's 13px monospace line is not compared here.
    let baseline = tree
        .root
        .text_lines
        .first()
        .map(|line| line.y + line.baseline);
    assert!(
        baseline.is_some_and(|baseline| (image.y + image.height - baseline).abs() < 0.05),
        "{image:?} {baseline:?}"
    );
}

#[test]
fn a_content_image_of_unknown_size_is_reported_not_guessed() {
    let tree = host(None);
    let image = box_by_id(&tree, "root::before/image-0");
    assert!(!image.unresolved.is_empty(), "{image:?}");
}

fn image_marker(inside: bool, size: Option<(f64, f64)>) -> BoxTree {
    content_marker(inside, size, false)
}

fn content_marker(inside: bool, size: Option<(f64, f64)>, from_content: bool) -> BoxTree {
    let mut marker = list_marker(inside, "", 10.0);
    marker.content = sm::ListMarkerContent::Image {
        image: Box::new(sm::StyleValue::Image {
            paint: sm::FillPaint::Image {
                reference: sm::FillImageReference::Project {
                    path: "images/dot.png".to_owned(),
                },
                part: None,
            },
            intrinsic_width: size.map(|(width, _)| width),
            intrinsic_height: size.map(|(_, height)| height),
            intrinsic_ratio: None,
        }),
        from_content,
    };
    let mut li = element("item", "li", vec![text("item-text", "ab")]);
    li.style.extend([
        declaration(P::FontSize, px(10.0)),
        declaration(P::LineHeight, px(12.0)),
    ]);
    li.marker = Some(Box::new(marker));
    let mut root = element("root", "div", vec![sm::Node::Element(li)]);
    root.style.extend([
        declaration(P::Width, px(200.0)),
        declaration(P::PaddingStart, px(60.0)),
    ]);
    layout_test_tree(root)
}

/// The rectangle of the marker image of `item` (x, y, width, height), from the marker box
/// and its `image` symbol.
fn marker_image_rect(tree: &BoxTree) -> (f64, f64, f64, f64) {
    let marker = box_by_id(tree, "item::marker");
    let line = &marker.text_lines[0];
    let symbol = line.marker_symbol.as_ref().expect("symbol");
    assert_eq!(symbol.kind, "image");
    (
        marker.x + line.x + symbol.x,
        marker.y + line.y + symbol.y,
        symbol.width,
        symbol.height,
    )
}

#[test]
fn an_outside_image_marker_ends_seven_pixels_before_the_content_on_the_baseline() {
    let tree = image_marker(false, Some((20.0, 10.0)));
    let item = box_by_id(&tree, "item");
    let (x, y, width, height) = marker_image_rect(&tree);
    // Chrome: the 20x10 image spans x 33..53 before content at 60, bottom on the baseline.
    assert!((x - 33.0).abs() < 0.05, "{x}");
    assert!((width - 20.0).abs() < 0.05 && (height - 10.0).abs() < 0.05);
    assert!((y + height - first_line_baseline(item)).abs() < 0.05, "{y}");
    assert!(
        (item.x + item.text_lines[0].x - 60.0).abs() < 0.05,
        "{item:?}"
    );
}

#[test]
fn an_inside_image_marker_advances_the_content_by_its_width_and_the_gap() {
    let tree = image_marker(true, Some((20.0, 10.0)));
    let item = box_by_id(&tree, "item");
    let (x, y, _, height) = marker_image_rect(&tree);
    // Chrome: the image spans x 60..80 and the text starts at 87.
    assert!((x - 60.0).abs() < 0.05, "{x}");
    let text = item.text_lines.iter().find(|line| line.text == "ab");
    assert!(
        text.is_some_and(|line| (item.x + line.x - 87.0).abs() < 0.05),
        "{item:?}"
    );
    assert!((y + height - first_line_baseline(item)).abs() < 0.05, "{y}");
}

#[test]
fn an_image_marker_without_a_natural_size_is_reported() {
    let tree = image_marker(false, None);
    let item = box_by_id(&tree, "item");
    assert!(!tree_has_box(&tree, "item::marker"));
    assert!(
        item.unresolved
            .iter()
            .any(|entry| entry.starts_with("listStyleImage: list marker geometry")),
        "{item:?}"
    );
}

#[test]
fn a_marker_content_image_has_no_gap_like_marker_text() {
    // Chrome: `::marker { content: url() }` spans x 40..60 outside and 60..80 inside, with
    // the text right after the inside image at 80.
    let outside = content_marker(false, Some((20.0, 10.0)), true);
    let (x, ..) = marker_image_rect(&outside);
    assert!((x - 40.0).abs() < 0.05, "{x}");
    let inside = content_marker(true, Some((20.0, 10.0)), true);
    let item = box_by_id(&inside, "item");
    let (x, ..) = marker_image_rect(&inside);
    assert!((x - 60.0).abs() < 0.05, "{x}");
    let text = item.text_lines.iter().find(|line| line.text == "ab");
    assert!(
        text.is_some_and(|line| (item.x + line.x - 80.0).abs() < 0.05),
        "{item:?}"
    );
}

/// A `::before` box of `display: flex` with the content pieces `children` and `style`.
fn flex_host(children: Vec<sm::Node>, style: Vec<sm::StyleDeclaration>) -> BoxTree {
    let mut before = element("root::before", sm::GENERATED_BEFORE_TAG, children);
    before.style.push(declaration(P::Display, keyword("flex")));
    before.style.extend(style);
    let mut root = element("root", "div", vec![]);
    root.style.extend([
        declaration(P::Width, px(200.0)),
        declaration(P::FontSize, px(10.0)),
        declaration(P::LineHeight, px(12.0)),
    ]);
    root.generated_boxes = Some(Box::new(sm::GeneratedBoxes {
        before: Some(sm::Node::Element(before)),
        ..Default::default()
    }));
    layout_test_tree(root)
}

/// The page x of the start of the text fragment `text` and its line's top.
fn text_at(tree: &BoxTree, text: &str) -> Option<(f64, f64)> {
    let mut boxes = Vec::new();
    flatten_boxes(&tree.root, &mut boxes);
    boxes.iter().find_map(|node| {
        node.text_lines
            .iter()
            .find(|line| line.text == text)
            .map(|line| (node.x + line.x, node.y + line.y))
    })
}

#[test]
fn a_flex_or_grid_content_list_is_one_anonymous_item() {
    // Chrome 160 (`.x::before { content: url(dot.png) "x"; display: flex; ... }`): the
    // pieces stay on one line in a column flex box, "x" keeps the image beside it under
    // `space-between` (image at 5.2px), and a lone image in a 40px flex or grid box keeps
    // its natural 20x10 size at the top instead of stretching.
    let column = flex_host(
        vec![
            image("root::before/image-0", Some((20, 10))),
            text("root::before/text-1", "x"),
        ],
        vec![declaration(P::Direction, keyword("column"))],
    );
    let picture = box_by_id(&column, "root::before/image-0");
    assert!(picture.x.abs() < 0.05, "{picture:?}");
    let (x, _) = text_at(&column, "x").expect("x");
    assert!((x - 20.0).abs() < 0.05, "{x}");
    let spaced = flex_host(
        vec![
            text("root::before/text-0", "x"),
            image("root::before/image-1", Some((20, 10))),
        ],
        vec![declaration(P::JustifyContent, keyword("space-between"))],
    );
    let picture = box_by_id(&spaced, "root::before/image-1");
    assert!((picture.x - 5.2).abs() < 0.05, "{picture:?}");
    for display in ["flex", "grid"] {
        let tall = flex_host(
            vec![image("root::before/image-0", Some((20, 10)))],
            vec![
                declaration(P::Display, keyword(display)),
                declaration(P::Height, px(40.0)),
            ],
        );
        let picture = box_by_id(&tall, "root::before/image-0");
        assert!(
            (picture.width - 20.0).abs() < 0.05 && (picture.height - 10.0).abs() < 0.05,
            "{display}: {picture:?}"
        );
        assert!(picture.y.abs() < 0.05, "{display}: {picture:?}");
        assert!(
            (box_by_id(&tall, "root::before").height - 40.0).abs() < 0.05,
            "{display}"
        );
    }
}
