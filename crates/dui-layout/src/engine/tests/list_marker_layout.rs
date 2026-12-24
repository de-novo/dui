//! List markers inside and outside of their item.

use super::*;
use crate::{engine::list_marker_shape, measure::FontMetrics};

/// Metrics measured from the platform Arial face used by the reference browser.
/// The widths only need to be deterministic in these tests; vertical metrics and
/// browser rounding are the evidence under test.
struct ArialEvidenceMeasurer;

impl ArialEvidenceMeasurer {
    fn raw_vertical(size: f64) -> (f64, f64, f64) {
        (
            size * (14.484375 / 16.0),
            size * (3.390625 / 16.0),
            size * (0.5234375 / 16.0),
        )
    }

    fn vertical(size: f64) -> (f64, f64, f64) {
        let (ascent, descent, gap) = Self::raw_vertical(size);
        let ascent = ascent.round();
        let descent = descent.round();
        let normal = ascent + descent + gap.round();
        (ascent, descent, normal)
    }

    fn shaped(size: f64) -> (f64, f64) {
        let (ascent, descent, normal) = Self::vertical(size);
        crate::inline_leading_metrics(ascent, descent, normal)
    }
}

impl TextMeasurer for ArialEvidenceMeasurer {
    fn measure(
        &mut self,
        text: &str,
        style: &TextStyle,
        _available_width: Option<f64>,
    ) -> TextMeasure {
        let size = style.font.size.max(0.0);
        let width = text
            .chars()
            .map(|ch| {
                size * match ch {
                    '•' => 0.3501,
                    ' ' | '.' => 0.2778,
                    '0'..='9' => 0.5556,
                    _ => 0.5,
                }
            })
            .sum();
        let (_, _, normal) = Self::vertical(size);
        let height = style.line_height.unwrap_or(normal).max(size);
        let (ascent, _) = Self::shaped(size);
        TextMeasure {
            width,
            height,
            ascent,
        }
    }

    fn shaped_font_metrics(&mut self, _text: &str, style: &TextStyle) -> Option<(f64, f64)> {
        Some(Self::shaped(style.font.size.max(0.0)))
    }

    fn first_available_font_metrics(&mut self, style: &TextStyle) -> Option<(f64, f64)> {
        let (ascent, descent, _) = Self::raw_vertical(style.font.size.max(0.0));
        Some((ascent, descent))
    }

    fn font_metrics(&mut self, style: &TextStyle) -> FontMetrics {
        FontMetrics {
            normal_line_height: Some(Self::vertical(style.font.size.max(0.0)).2),
            ..FontMetrics::default()
        }
    }
}

fn symbolic_marked_li(
    id: &str,
    children: Vec<sm::Node>,
    inside: bool,
    kind: &str,
    size_px: f64,
) -> sm::Element {
    let mut li = element(id, "li", children);
    li.marker = Some(Box::new(symbolic_list_marker(inside, kind, size_px)));
    li
}

#[test]
fn outside_list_marker_becomes_a_box_and_keeps_first_line_baseline() {
    let li = marked_li("item", vec![text("item-text", "alpha")], false, "1. ");
    let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(li)]));
    let item = box_by_id(&tree, "item");
    let marker = box_by_id(&tree, "item::marker");
    assert_eq!(marker.kind, "list-marker");
    assert_eq!(marker.text_lines.len(), 1);
    assert_eq!(marker.text_lines[0].text, "1. ");
    assert!(!item.text_lines.iter().any(|fragment| fragment.list_marker));
    let expected_width = 2.0 * 16.0 * 0.52 + 16.0 * 0.28;
    assert!((marker.width - expected_width).abs() < 0.001);
    assert!((marker.x + marker.width - item.x).abs() < 0.001);
    let content_baseline = first_line_baseline(item);
    let marker_baseline = marker.y + marker.text_lines[0].baseline;
    assert!((marker_baseline - content_baseline).abs() < 0.001);
}

fn image_marked_li(id: &str, inside: bool, size: Option<(f64, f64)>) -> sm::Element {
    let mut marker = list_marker(inside, "", 16.0);
    marker.content = sm::ListMarkerContent::Image {
        image: Box::new(sm::StyleValue::Image {
            paint: sm::FillPaint::LinearGradient {
                angle: 90.0,
                corner: None,
                stops: Vec::new(),
                repeating: false,
                interpolation: None,
            },
            intrinsic_width: size.map(|size| size.0),
            intrinsic_height: size.map(|size| size.1),
            intrinsic_ratio: None,
        }),
        from_content: false,
    };
    let mut li = element(id, "li", vec![text(&format!("{id}-text"), "alpha")]);
    li.marker = Some(Box::new(marker));
    li
}

#[test]
fn a_marker_image_sits_on_the_baseline_seven_pixels_from_the_text() {
    // Chrome: an outside image ends 7px before the content edge, an inside one
    // starts at it with the text 7px after; the bottom edge is on the baseline.
    for inside in [false, true] {
        let li = image_marked_li("item", inside, Some((5.0, 4.0)));
        let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(li)]));
        let item = box_by_id(&tree, "item");
        let marker = box_by_id(&tree, "item::marker");
        let fragment = &marker.text_lines[0];
        let symbol = fragment.marker_symbol.as_ref().expect("an image symbol");
        assert_eq!(symbol.kind, "image");
        assert!(symbol.paint.is_some());
        assert_eq!((symbol.width, symbol.height), (5.0, 4.0));
        let image_right = marker.x + symbol.x + symbol.width;
        let image_bottom = marker.y + symbol.y + symbol.height;
        assert!((image_bottom - first_line_baseline(item)).abs() < 0.001);
        if inside {
            assert!((marker.x + symbol.x - item.x).abs() < 0.001);
            assert!((item.text_lines[0].x - 12.0).abs() < 0.001);
        } else {
            assert!((item.x - image_right - 7.0).abs() < 0.001);
        }
    }
    // A gradient has no size of its own: a square of half the rounded ascent.
    let li = image_marked_li("item", false, None);
    let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(li)]));
    let marker = box_by_id(&tree, "item::marker");
    let symbol = marker.text_lines[0]
        .marker_symbol
        .as_ref()
        .expect("an image symbol");
    assert_eq!(symbol.width, symbol.height);
    assert!(symbol.width > 0.0);
}

#[test]
fn inside_list_marker_takes_inline_width_before_content() {
    let li = marked_li("item", vec![text("item-text", "alpha")], true, "1. ");
    let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(li)]));
    let item = box_by_id(&tree, "item");
    let marker = box_by_id(&tree, "item::marker");
    let expected_width = 2.0 * 16.0 * 0.52 + 16.0 * 0.28;
    assert!((marker.width - expected_width).abs() < 0.001);
    assert!((marker.x - item.x).abs() < 0.001);
    assert_eq!(item.text_lines.len(), 1);
    // The text starts on the next whole unit of 1/64 px.
    let start = (expected_width * 64.0).ceil() / 64.0;
    assert!((item.text_lines[0].x - start).abs() < 0.001);
}

#[test]
fn larger_outside_marker_font_raises_the_first_line() {
    let mut li = marked_li("item", vec![text("item-text", "alpha")], false, "1. ");
    li.marker = Some(Box::new(list_marker(false, "1. ", 32.0)));
    let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(li)]));
    let item = box_by_id(&tree, "item");
    // An outside marker is aligned on the line baseline. Its ascent can raise that
    // baseline, but its descent does not deepen the host line box; the marker box may
    // overflow below the list item instead.
    let host_descent = 16.0 * 1.2 * 0.2;
    let marker_ascent = 32.0 * 1.2 * 0.8;
    assert!((item.height - (marker_ascent + host_descent)).abs() < 0.001);
    let marker = box_by_id(&tree, "item::marker");
    assert!((marker.height - 32.0 * 1.2).abs() < 0.001);
    let content_baseline = first_line_baseline(item);
    let marker_baseline = marker.y + marker.text_lines[0].baseline;
    assert!((marker_baseline - content_baseline).abs() < 0.001);
}

#[test]
fn a_symbol_marker_takes_the_size_and_gap_its_item_sets() {
    let mut li = symbolic_marked_li(
        "item",
        vec![text("item-text", "alpha")],
        false,
        "disc",
        25.0,
    );
    li.style
        .push(declaration(sm::StyleProperty::ListMarkerSize, px(12.0)));
    li.style
        .push(declaration(sm::StyleProperty::ListMarkerGap, px(5.0)));
    let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(li)]));
    let item = box_by_id(&tree, "item");
    let marker = box_by_id(&tree, "item::marker");
    // The shape is 12px with its 1px padding on each side, on the centre of the 8px
    // shape at y 12, and its box ends 5px before the content.
    assert!((marker.width - 14.0).abs() < 0.001, "{}", marker.width);
    assert!((item.x - (marker.x + marker.width) - 5.0).abs() < 0.001);
    let symbol = marker.text_lines[0]
        .marker_symbol
        .as_ref()
        .expect("symbolic marker shape");
    assert_eq!((symbol.width, symbol.height), (12.0, 12.0));
    assert!((symbol.y - 10.0).abs() < 0.001, "{}", symbol.y);
    assert!(item.unresolved.is_empty(), "{:?}", item.unresolved);
    // On a text marker they are reported.
    let mut li = marked_li("item", vec![text("item-text", "alpha")], false, "1. ");
    li.style
        .push(declaration(sm::StyleProperty::ListMarkerGap, px(5.0)));
    let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(li)]));
    let item = box_by_id(&tree, "item");
    assert!(
        item.unresolved
            .iter()
            .any(|reason| reason.contains(list_marker_shape::NOT_A_SYMBOL)),
        "{:?}",
        item.unresolved
    );
}

#[test]
fn symbolic_outside_marker_uses_counter_style_shape_geometry() {
    let li = symbolic_marked_li(
        "item",
        vec![text("item-text", "alpha")],
        false,
        "disc",
        25.0,
    );
    let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(li)]));
    let item = box_by_id(&tree, "item");
    let marker = box_by_id(&tree, "item::marker");
    assert!((marker.width - 10.0).abs() < 0.001);
    assert!((item.x - marker.x - 24.0).abs() < 0.001);
    let symbol = marker.text_lines[0]
        .marker_symbol
        .as_ref()
        .expect("symbolic marker shape");
    assert_eq!(symbol.kind, "disc");
    assert!((symbol.x - 1.0).abs() < 0.001);
    assert!((symbol.y - 12.0).abs() < 0.001);
    assert!((symbol.width - 8.0).abs() < 0.001);
    assert!((symbol.height - 8.0).abs() < 0.001);
}

#[test]
fn symbolic_inside_marker_advances_by_shape_padding_and_font_size() {
    let li = symbolic_marked_li(
        "item",
        vec![text("item-text", "alpha")],
        true,
        "square",
        25.0,
    );
    let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(li)]));
    let item = box_by_id(&tree, "item");
    let marker = box_by_id(&tree, "item::marker");
    assert!((marker.width - 10.0).abs() < 0.001);
    assert!((item.x - marker.x - 1.0).abs() < 0.001);
    assert_eq!(item.text_lines.len(), 1);
    // The inside symbol margins are -1px before the box and 1em after it.
    assert!((item.text_lines[0].x - 34.0).abs() < 0.001);
    let symbol = marker.text_lines[0]
        .marker_symbol
        .as_ref()
        .expect("symbolic marker shape");
    assert_eq!(symbol.kind, "square");
}

#[test]
fn zoom_scales_symbolic_marker_padding_and_inside_advance() {
    let plain_inside = symbolic_marked_li(
        "plain-inside",
        vec![text("plain-inside-text", "alpha")],
        true,
        "square",
        25.0,
    );
    let mut zoomed_inside = symbolic_marked_li(
        "zoomed-inside",
        vec![text("zoomed-inside-text", "alpha")],
        true,
        "square",
        25.0,
    );
    zoomed_inside.style.push(declaration(
        sm::StyleProperty::Zoom,
        sm::StyleValue::Number { value: 2.0 },
    ));
    let plain_outside = symbolic_marked_li(
        "plain-outside",
        vec![text("plain-outside-text", "alpha")],
        false,
        "square",
        25.0,
    );
    let mut zoomed_outside = symbolic_marked_li(
        "zoomed-outside",
        vec![text("zoomed-outside-text", "alpha")],
        false,
        "square",
        25.0,
    );
    zoomed_outside.style.push(declaration(
        sm::StyleProperty::Zoom,
        sm::StyleValue::Number { value: 2.0 },
    ));
    let tree = layout_test_tree(element(
        "root",
        "div",
        vec![
            sm::Node::Element(plain_inside),
            sm::Node::Element(zoomed_inside),
            sm::Node::Element(plain_outside),
            sm::Node::Element(zoomed_outside),
        ],
    ));
    let plain_item = box_by_id(&tree, "plain-inside");
    let zoomed_item = box_by_id(&tree, "zoomed-inside");
    let plain_marker = box_by_id(&tree, "plain-inside::marker");
    let zoomed_marker = box_by_id(&tree, "zoomed-inside::marker");
    assert!((zoomed_marker.width - plain_marker.width * 2.0).abs() < 0.001);
    assert!((zoomed_item.text_lines[0].x - plain_item.text_lines[0].x * 2.0).abs() < 0.001);
    let plain_symbol = plain_marker.text_lines[0]
        .marker_symbol
        .as_ref()
        .expect("plain symbolic marker");
    let zoomed_symbol = zoomed_marker.text_lines[0]
        .marker_symbol
        .as_ref()
        .expect("zoomed symbolic marker");
    assert!((zoomed_symbol.x - plain_symbol.x * 2.0).abs() < 0.001);
    assert!((zoomed_symbol.width - plain_symbol.width * 2.0).abs() < 0.001);

    let plain_item = box_by_id(&tree, "plain-outside");
    let zoomed_item = box_by_id(&tree, "zoomed-outside");
    let plain_marker = box_by_id(&tree, "plain-outside::marker");
    let zoomed_marker = box_by_id(&tree, "zoomed-outside::marker");
    let plain_gap = plain_item.x - plain_marker.x;
    let zoomed_gap = zoomed_item.x - zoomed_marker.x;
    assert!((zoomed_gap - plain_gap * 2.0).abs() < 0.001);
}

#[test]
fn circle_marker_is_symbolic_but_literal_marker_text_is_not() {
    let li = symbolic_marked_li(
        "item",
        vec![text("item-text", "alpha")],
        false,
        "circle",
        20.0,
    );
    let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(li)]));
    assert_eq!(
        box_by_id(&tree, "item::marker").text_lines[0]
            .marker_symbol
            .as_ref()
            .map(|symbol| symbol.kind.as_str()),
        Some("circle")
    );

    let li = marked_li("literal", vec![text("literal-text", "alpha")], false, "• ");
    let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(li)]));
    let marker = box_by_id(&tree, "literal::marker");
    assert!(marker.text_lines[0].marker_symbol.is_none());
    assert!(marker.width > 7.0);
}

#[test]
fn symbolic_marker_geometry_matches_browser_reference_values() {
    let root = element(
        "root",
        "div",
        vec![
            sm::Node::Element(symbolic_marked_li(
                "outside",
                vec![text("outside-text", "alpha")],
                false,
                "disc",
                16.0,
            )),
            sm::Node::Element(symbolic_marked_li(
                "inside-big",
                vec![text("inside-big-text", "alpha")],
                true,
                "square",
                32.0,
            )),
            sm::Node::Element(symbolic_marked_li(
                "outside-big",
                vec![text("outside-big-text", "alpha")],
                false,
                "circle",
                32.0,
            )),
        ],
    );
    let mut measurer = ArialEvidenceMeasurer;
    let tree = layout_test_tree_with_measurer(root, &mut measurer);

    let item = box_by_id(&tree, "outside");
    let marker = box_by_id(&tree, "outside::marker");
    assert!((item.height - 18.0).abs() < 0.001);
    assert!((marker.width - 7.0).abs() < 0.001);
    assert!((marker.height - 18.0).abs() < 0.001);
    assert!((item.x - marker.x - 17.0).abs() < 0.001);
    assert!((marker.y - item.y).abs() < 0.001);
    assert!((first_line_baseline(item) - (item.y + 14.0)).abs() < 0.001);
    let symbol = marker.text_lines[0].marker_symbol.as_ref().unwrap();
    assert!((symbol.y - 7.0).abs() < 0.001);
    assert!((symbol.width - 5.0).abs() < 0.001);

    let item = box_by_id(&tree, "inside-big");
    let marker = box_by_id(&tree, "inside-big::marker");
    assert!((item.height - 37.0).abs() < 0.001);
    assert!((marker.width - 12.0).abs() < 0.001);
    assert!((marker.height - 36.0).abs() < 0.001);
    assert!((item.x - marker.x - 1.0).abs() < 0.001);
    assert!((marker.y - item.y).abs() < 0.001);
    assert!((first_line_baseline(item) - (item.y + 29.0)).abs() < 0.001);

    let item = box_by_id(&tree, "outside-big");
    let marker = box_by_id(&tree, "outside-big::marker");
    assert!((item.height - 33.0).abs() < 0.001);
    assert!((marker.width - 12.0).abs() < 0.001);
    assert!((marker.height - 37.0).abs() < 0.001);
    assert!((item.x - marker.x - 27.0).abs() < 0.001);
    assert!((marker.y - item.y).abs() < 0.001);
    assert!((first_line_baseline(item) - (item.y + 29.0)).abs() < 0.001);
}

#[test]
fn empty_list_item_still_lays_out_an_outside_marker_line() {
    let li = marked_li("item", Vec::new(), false, "1. ");
    let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(li)]));
    let item = box_by_id(&tree, "item");
    assert!((item.height - 16.0 * 1.2).abs() < 0.001);
    assert_eq!(box_by_id(&tree, "item::marker").kind, "list-marker");
}

#[test]
fn marker_participates_in_the_first_anonymous_line_before_block_children() {
    let li = marked_li(
        "item",
        vec![
            text("item-text", "alpha"),
            sm::Node::Element(element("nested", "div", vec![text("nested-text", "beta")])),
        ],
        false,
        "1. ",
    );
    let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(li)]));
    let marker = box_by_id(&tree, "item::marker");
    let nested = box_by_id(&tree, "nested");
    assert!(marker.y < nested.y);
    let item = box_by_id(&tree, "item");
    assert!(!item.text_lines.iter().any(|fragment| fragment.list_marker));
}
