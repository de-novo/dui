//! Reads under zoom.

use super::*;
use crate::{measurement_boxes, proven_container_inline_sizes};
use dui_layout::BoxTree;
use sm::StyleProperty as P;

#[test]
fn zoomed_boxes_report_scaled_rectangles_and_unscaled_cssom_metrics() {
    let mut child_element = element("zoomed", "div", Vec::new());
    xpath(&mut child_element, "/root[1]/div[1]");
    display(&mut child_element, "block");
    for (property, css, value) in [
        (P::Width, "width", 50.0),
        (P::Height, "height", 25.0),
        (P::BorderLeftWidth, "border-left-width", 1.0),
        (P::BorderRightWidth, "border-right-width", 1.0),
        (P::BorderTopWidth, "border-top-width", 1.0),
        (P::BorderBottomWidth, "border-bottom-width", 1.0),
        (P::PaddingStart, "padding-left", 2.0),
        (P::PaddingEnd, "padding-right", 2.0),
    ] {
        length_style(&mut child_element, property, css, value, sm::LengthUnit::Px);
    }
    number_style(&mut child_element, P::Zoom, "zoom", 2.0);
    let mut root_element = element("root", "div", vec![sm::Node::Element(child_element)]);
    xpath(&mut root_element, "/root[1]");
    display(&mut root_element, "block");
    let root = sm::Node::Element(root_element);
    let mut zoomed_box = test_box("zoomed", "div", 24.0, 36.0, 100.0, 50.0, Vec::new());
    zoomed_box.border.left = 2.0;
    zoomed_box.border.right = 2.0;
    zoomed_box.border.top = 2.0;
    zoomed_box.border.bottom = 2.0;
    zoomed_box.padding.left = 4.0;
    zoomed_box.padding.right = 4.0;
    let tree = BoxTree {
        component: "root".to_owned(),
        viewport: dui_layout::Size2 {
            width: 200.0,
            height: 200.0,
        },
        root: test_box("root", "div", 4.0, 6.0, 200.0, 200.0, vec![zoomed_box]),
    };
    let mut zoom_fact = fact("block");
    zoom_fact.effective_zoom = Some(2.0);
    let mut root_fact = fact("block");
    root_fact.effective_zoom = Some(1.0);
    let facts = LayoutFacts::from([
        ("root".to_owned(), root_fact),
        ("zoomed".to_owned(), zoom_fact),
    ]);
    let (boxes, unresolved) = measurement_boxes(
        measurement_elements(&root, None, None, None),
        &tree,
        &facts,
        &BTreeMap::new(),
        true,
        None,
        &Default::default(),
    );
    assert!(unresolved.is_empty(), "{unresolved:?}");
    let zoomed = &boxes["/root[1]/div[1]"];
    assert_eq!(metric(zoomed, "x"), 24.0);
    assert_eq!(metric(zoomed, "width"), 100.0);
    assert_eq!(metric(zoomed, "offsetWidth"), 50.0);
    assert_eq!(metric(zoomed, "offsetHeight"), 25.0);
    assert_eq!(metric(zoomed, "offsetLeft"), 10.0);
    assert_eq!(metric(zoomed, "offsetTop"), 15.0);
    assert_eq!(metric(zoomed, "clientWidth"), 48.0);
    assert_eq!(metric(zoomed, "clientHeight"), 23.0);
    assert_eq!(metric(zoomed, "clientLeft"), 1.0);
    assert_eq!(metric(zoomed, "clientTop"), 1.0);
    assert_eq!(metric(zoomed, "scrollWidth"), 48.0);
    assert_eq!(metric(zoomed, "scrollHeight"), 23.0);
    let resize = zoomed.get("resize").expect("resize");
    assert_eq!(metric(resize, "contentWidth"), 44.0);
    assert_eq!(metric(resize, "paddingLeft"), 2.0);
    assert_eq!(metric(resize, "borderWidth"), 50.0);
}

#[test]
fn zoomed_query_container_width_is_unscaled_for_container_queries() {
    let mut container_element = element("container", "div", Vec::new());
    display(&mut container_element, "block");
    keyword_style(
        &mut container_element,
        P::ContainerType,
        "container-type",
        "inline-size",
    );
    length_style(
        &mut container_element,
        P::Width,
        "width",
        100.0,
        sm::LengthUnit::Px,
    );
    number_style(&mut container_element, P::Zoom, "zoom", 2.0);
    let mut root_element = element("root", "div", vec![sm::Node::Element(container_element)]);
    display(&mut root_element, "block");
    let root = sm::Node::Element(root_element);
    let container_box = test_box("container", "div", 0.0, 0.0, 200.0, 100.0, Vec::new());
    let tree = BoxTree {
        component: "root".to_owned(),
        viewport: dui_layout::Size2 {
            width: 200.0,
            height: 200.0,
        },
        root: test_box("root", "div", 0.0, 0.0, 200.0, 200.0, vec![container_box]),
    };
    let mut container_fact = fact("block");
    container_fact.effective_zoom = Some(2.0);
    container_fact.inline_size_input_proven = true;
    let mut root_fact = fact("block");
    root_fact.effective_zoom = Some(1.0);
    let facts = LayoutFacts::from([
        ("root".to_owned(), root_fact),
        ("container".to_owned(), container_fact),
    ]);
    let widths = proven_container_inline_sizes(
        measurement_elements(&root, None, None, None),
        &tree,
        &facts,
        true,
        None,
    );
    assert_eq!(widths.get("container"), Some(&100.0), "{widths:?}");
}

fn declare(element: &mut sm::Element, property: P, text: &str, value: sm::StyleValue) {
    element.style.push(sm::StyleDeclaration {
        important: None,
        property,
        value,
        when: None,
        provenance: None,
        cascade: None,
        font_size_evidence: None,
        from: sm::StyleSource {
            syntax: sm::StyleSyntax::Stylesheet,
            text: text.to_owned(),
            location: location(),
        },
    });
}

/// A list item with a square marker image of `size` pixels.
fn item_with_marker_image(id: &str, index: u32, zoom: f64, image: &str, size: f64) -> sm::Node {
    let mut item = element(id, "li", Vec::new());
    xpath(&mut item, &format!("/root[1]/ul[1]/li[{index}]"));
    display(&mut item, "list-item");
    number_style(&mut item, P::Zoom, "zoom", zoom);
    declare(
        &mut item,
        P::ListStyleImage,
        &format!("list-style-image: url({image});"),
        sm::StyleValue::Image {
            paint: sm::FillPaint::Image {
                reference: sm::FillImageReference::Project { path: image.into() },
                part: None,
            },
            intrinsic_width: Some(size),
            intrinsic_height: Some(size),
            intrinsic_ratio: Some(1.0),
        },
    );
    sm::Node::Element(item)
}

/// A zoomed scroll container with a fixed size and a list with zoomed marker images.
fn zoomed_scroller_and_list() -> sm::Node {
    let mut ul = element(
        "ul",
        "ul",
        vec![
            item_with_marker_image("small-li", 1, 0.5, "dot.svg", 18.0),
            item_with_marker_image("tall-li", 2, 2.0, "dot2.svg", 10.0),
        ],
    );
    xpath(&mut ul, "/root[1]/ul[1]");
    display(&mut ul, "block");

    let mut unknown_child = element("scroller-child", "div", Vec::new());
    xpath(&mut unknown_child, "/root[1]/div[1]/div[1]");
    declare(
        &mut unknown_child,
        P::Display,
        "display: ruby;",
        sm::StyleValue::Unresolved {
            text: "ruby".into(),
            reason: "Unsupported display value".into(),
            refinement: None,
        },
    );
    let mut scroller = element("scroller", "div", vec![sm::Node::Element(unknown_child)]);
    xpath(&mut scroller, "/root[1]/div[1]");
    display(&mut scroller, "block");
    keyword_style(&mut scroller, P::BoxSizing, "box-sizing", "border-box");
    keyword_style(&mut scroller, P::OverflowX, "overflow-x", "auto");
    keyword_style(&mut scroller, P::OverflowY, "overflow-y", "auto");
    length_style(&mut scroller, P::Width, "width", 100.0, sm::LengthUnit::Px);
    length_style(&mut scroller, P::Height, "height", 60.0, sm::LengthUnit::Px);
    number_style(&mut scroller, P::Zoom, "zoom", 2.0);

    let mut root_el = element(
        "root",
        "div",
        vec![sm::Node::Element(scroller), sm::Node::Element(ul)],
    );
    xpath(&mut root_el, "/root[1]");
    display(&mut root_el, "block");
    sm::Node::Element(root_el)
}

fn zoomed_scroller_and_list_boxes() -> BoxTree {
    let line = |text: &str| dui_layout::TextLineFragment {
        line: 0,
        x: 0.0,
        y: 0.0,
        width: 8.0,
        height: 16.0,
        baseline: 12.0,
        text: text.to_owned(),
        node_id: None,
        list_marker: false,
        right_to_left: false,
        marker_symbol: None,
        turn: None,
        squeeze: None,
        glyphs: Vec::new(),
        style: dui_layout::TextStyle {
            font: dui_layout::TextFont {
                family: "test".to_owned(),
                size: 10.0,
                weight: 400.0,
                italic: false,
                letter_spacing: 0.0,
                word_spacing: 0.0,
                features: Vec::new(),
                variation_axes: Vec::new(),
                variant_numeric: None,
                ..Default::default()
            },
            line_height: None,
            white_space: "normal".to_owned(),
            overflow_wrap: "normal".to_owned(),
        },
    };
    let mut small_box = test_box("small-li", "li", 0.0, 0.0, 100.0, 16.0, Vec::new());
    small_box.text_lines.push(line("a"));
    let mut tall_box = test_box("tall-li", "li", 0.0, 16.0, 100.0, 16.0, Vec::new());
    tall_box.text_lines.push(line("b"));
    let scroller_child_box = test_box("scroller-child", "div", 0.0, 0.0, 50.0, 20.0, Vec::new());
    let scroller_box = test_box(
        "scroller",
        "div",
        0.0,
        0.0,
        200.0,
        120.0,
        vec![scroller_child_box],
    );
    let ul_box = test_box(
        "ul",
        "ul",
        0.0,
        120.0,
        100.0,
        32.0,
        vec![small_box, tall_box],
    );
    BoxTree {
        component: "root".to_owned(),
        viewport: dui_layout::Size2 {
            width: 400.0,
            height: 400.0,
        },
        root: test_box(
            "root",
            "div",
            0.0,
            0.0,
            400.0,
            400.0,
            vec![scroller_box, ul_box],
        ),
    }
}

#[test]
fn zoomed_marker_image_and_fixed_scroll_container_scale_declared_dimensions() {
    let root = zoomed_scroller_and_list();
    let tree = zoomed_scroller_and_list_boxes();
    let facts = [
        ("root", "block", 1.0),
        ("ul", "block", 1.0),
        ("small-li", "list-item", 0.5),
        ("tall-li", "list-item", 2.0),
        ("scroller", "block", 2.0),
        ("scroller-child", "block", 2.0),
    ]
    .map(|(id, display, zoom)| {
        let mut fact = fact(display);
        fact.effective_zoom = Some(zoom);
        (id.to_owned(), fact)
    });
    let facts = LayoutFacts::from(facts);
    let elements = measurement_elements(&root, None, None, None);
    let (boxes, unresolved) = measurement_boxes(
        elements,
        &tree,
        &facts,
        &BTreeMap::new(),
        true,
        None,
        &Default::default(),
    );
    // 18 * 0.5 = 9 <= 12 (discharged), whereas 10 * 2.0 = 20 > 12 (stays unknown).
    assert!(
        boxes.contains_key("/root[1]/ul[1]/li[1]"),
        "zoomed-down marker image should discharge: {unresolved:?}"
    );
    assert!(
        !boxes.contains_key("/root[1]/ul[1]/li[2]")
            && unresolved
                .iter()
                .any(|entry| entry["xpath"] == "/root[1]/ul[1]/li[2]"),
        "zoomed-up marker image exceeding baseline must stay unknown: {unresolved:?}"
    );
    // Fixed scroll container matches declared 100x60 * zoom 2.0 == 200x120.
    assert!(
        boxes.contains_key("/root[1]/div[1]"),
        "zoomed fixed scroll container must remain proven: {unresolved:?}"
    );
}
