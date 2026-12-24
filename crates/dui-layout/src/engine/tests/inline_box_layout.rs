//! Inline boxes with edges and inline blocks on a line.

use super::*;
use crate::measure::FontMetrics;

/// Measurer whose first available face scales ascent 700 and descent 100
/// per 1000 upm (the archived fixture probe), while runs needing the
/// fallback face shape with a much taller face. The line box may grow with
/// the fallback face; a non-replaced inline box's content area never may.
struct FallbackContentMeasurer;

impl FallbackContentMeasurer {
    fn primary(size: f64) -> (f64, f64) {
        (size * 0.7, size * 0.1)
    }

    fn run_metrics(text: &str, size: f64) -> (f64, f64) {
        if text.is_ascii() {
            Self::primary(size)
        } else {
            (size * 1.2, size * 0.4)
        }
    }
}

impl TextMeasurer for FallbackContentMeasurer {
    fn measure(
        &mut self,
        text: &str,
        style: &TextStyle,
        _available_width: Option<f64>,
    ) -> TextMeasure {
        let size = style.font.size.max(0.0);
        let (ascent, descent) = Self::run_metrics(text, size);
        TextMeasure {
            width: text.chars().count() as f64 * size * 0.5,
            height: ascent + descent,
            ascent,
        }
    }

    fn shaped_font_metrics(&mut self, text: &str, style: &TextStyle) -> Option<(f64, f64)> {
        Some(Self::run_metrics(text, style.font.size.max(0.0)))
    }

    fn first_available_font_metrics(&mut self, style: &TextStyle) -> Option<(f64, f64)> {
        Some(Self::primary(style.font.size.max(0.0)))
    }

    fn font_metrics(&mut self, style: &TextStyle) -> FontMetrics {
        FontMetrics {
            normal_line_height: Some(style.font.size.max(0.0) * 1.6),
            ..FontMetrics::default()
        }
    }
}

fn mixed_span_tree(size: f64, span: sm::Element, extra_children: Vec<sm::Node>) -> BoxTree {
    let mut root_children = vec![sm::Node::Element(span)];
    root_children.extend(extra_children);
    let mut root = element("root", "div", root_children);
    root.style
        .push(declaration(sm::StyleProperty::Width, px(300.0)));
    root.style
        .push(declaration(sm::StyleProperty::FontSize, px(size)));
    let model = test_model(root);
    let input = LayoutInput {
        component: "component".to_owned(),
        width: 500.0,
        height: 500.0,
        root_font_size: Some(16.0),
        font_scale: None,
        zoom: None,
        color_scheme: None,
    };
    let mut measurer = FallbackContentMeasurer;
    layout_model(&model, &input, &mut measurer).expect("layout test model")
}

fn mixed_span(id: &str) -> sm::Element {
    element(
        id,
        "span",
        vec![text("mixed", "A\u{ac00}\u{b098}\u{b2e4}\u{ac01}A")],
    )
}

#[test]
fn inline_box_content_area_uses_only_the_first_available_font() {
    // The first available face scales ascent 700 and descent 100 per 1000
    // upm; each component is rounded independently. Chrome measures the
    // same content-area heights for this face: 9/10/11/13/16/19.
    for (size, expected) in [
        (12.0, 9.0),
        (13.333, 10.0),
        (14.0, 11.0),
        (16.0, 13.0),
        (20.0, 16.0),
        (24.0, 19.0),
    ] {
        let tree = mixed_span_tree(size, mixed_span("span"), Vec::new());
        let inline = box_by_id(&tree, "span");
        assert!(
            (inline.height - expected).abs() < 0.001,
            "size {size}: content area should be {expected}, got {}",
            inline.height
        );
        // The fallback face inflates the line box the inline box lives in,
        // but never the inline box itself.
        let line_height = box_by_id(&tree, "root").height;
        assert!(
            line_height > inline.height + size * 0.5,
            "size {size}: fallback-driven line height {line_height} should tower over                  the content area {}",
            inline.height
        );
    }
}

#[test]
fn inline_box_content_top_is_the_baseline_minus_the_rounded_ascent() {
    // Two baseline-aligned inline boxes in the same line share the line
    // baseline, so the difference of their content tops is exactly the
    // difference of their rounded first-available ascents — independent of
    // how the fallback face inflates the line or where the baseline sits.
    // A line-centered or line-height-derived placement cannot reproduce it.
    let mut big = mixed_span("big");
    big.style
        .push(declaration(sm::StyleProperty::FontSize, px(24.0)));
    let tree = mixed_span_tree(16.0, mixed_span("span"), vec![sm::Node::Element(big)]);
    let small = box_by_id(&tree, "span");
    let big = box_by_id(&tree, "big");
    // round(0.7 * 16) = 11 and round(0.7 * 24) = 17, so the smaller box's
    // content top sits 6px below the larger box's.
    assert!(
        (small.y - big.y - 6.0).abs() < 0.001,
        "small top {} - big top {} should be 6, got {}",
        small.y,
        big.y,
        small.y - big.y
    );
    assert!((small.height - 13.0).abs() < 0.001);
    assert!((big.height - 19.0).abs() < 0.001);
}

#[test]
fn inline_box_content_area_includes_vertical_padding_and_border() {
    let mut padded = mixed_span("padded");
    padded.style = vec![
        declaration(sm::StyleProperty::PaddingTop, px(3.0)),
        declaration(sm::StyleProperty::PaddingBottom, px(5.0)),
        declaration(sm::StyleProperty::BorderTopStyle, keyword("solid")),
        declaration(sm::StyleProperty::BorderBottomStyle, keyword("solid")),
        declaration(sm::StyleProperty::BorderTopWidth, px(2.0)),
        declaration(sm::StyleProperty::BorderBottomWidth, px(1.0)),
    ];
    let mut root_children = vec![
        sm::Node::Element(mixed_span("clean")),
        sm::Node::Element(padded),
    ];
    let mut root = element("root", "div", Vec::new());
    root.children.append(&mut root_children);
    root.style
        .push(declaration(sm::StyleProperty::Width, px(300.0)));
    root.style
        .push(declaration(sm::StyleProperty::FontSize, px(16.0)));
    let model = test_model(root);
    let input = LayoutInput {
        component: "component".to_owned(),
        width: 500.0,
        height: 500.0,
        root_font_size: Some(16.0),
        font_scale: None,
        zoom: None,
        color_scheme: None,
    };
    let mut measurer = FallbackContentMeasurer;
    let tree = layout_model(&model, &input, &mut measurer).expect("layout test model");
    let clean = box_by_id(&tree, "clean");
    let padded = box_by_id(&tree, "padded");
    // round(11.2) + round(1.6) + 3 + 5 + 2 + 1 = 24 against the clean 13.
    assert!(
        (padded.height - 24.0).abs() < 0.001,
        "border-box height should add vertical padding and border, got {}",
        padded.height
    );
    assert!((clean.height - 13.0).abs() < 0.001);
    // Sharing the line baseline, the padded border-box top starts
    // padding-top + border-top = 5px above the clean content area top.
    assert!(
        (clean.y - padded.y - 5.0).abs() < 0.001,
        "clean top {} - padded top {} should be 5, got {}",
        clean.y,
        padded.y,
        clean.y - padded.y
    );
}

#[test]
fn deterministic_fallback_keeps_the_legacy_inline_box_rect() {
    // The deterministic measurer is on its documented deterministic
    // fallback: it exposes no first-available metrics and no unknown
    // reason, so the inline box keeps the legacy line-height-derived
    // rectangle — finite, and identical to unarchived text before the
    // content-area rule. Only an archived face the measurer is responsible
    // for but cannot prove may make the rectangle unknown.
    let root = element("root", "div", vec![sm::Node::Element(mixed_span("span"))]);
    let tree = layout_test_tree(root);
    let inline = box_by_id(&tree, "span");
    assert!(
        !inline
            .unresolved
            .iter()
            .any(|entry| entry.starts_with("inlineContentArea")),
        "{:?}",
        inline.unresolved
    );
    assert!(
        (inline.height - 19.2).abs() < 0.001,
        "legacy deterministic height should be 16 * 1.2, got {}",
        inline.height
    );
}

struct UnprovenVerticalMeasurer {
    fallback: DeterministicTextMeasurer,
}

impl TextMeasurer for UnprovenVerticalMeasurer {
    fn measure(
        &mut self,
        text: &str,
        style: &TextStyle,
        available_width: Option<f64>,
    ) -> TextMeasure {
        self.fallback.measure(text, style, available_width)
    }

    fn first_available_font_metrics_unknown_reason(
        &mut self,
        _style: &TextStyle,
    ) -> Option<String> {
        Some("test vertical metrics are unproven".to_owned())
    }
}

#[test]
fn inline_box_rect_unknown_carries_the_measurer_reason() {
    let root = element("root", "div", vec![sm::Node::Element(mixed_span("span"))]);
    let model = test_model(root);
    let input = LayoutInput {
        component: "component".to_owned(),
        width: 500.0,
        height: 500.0,
        root_font_size: Some(16.0),
        font_scale: None,
        zoom: None,
        color_scheme: None,
    };
    let mut measurer = UnprovenVerticalMeasurer {
        fallback: DeterministicTextMeasurer::default(),
    };
    let tree = layout_model(&model, &input, &mut measurer).expect("layout test model");
    let unresolved = &box_by_id(&tree, "span").unresolved;
    assert!(
        unresolved
            .iter()
            .any(|entry| entry == "inlineContentArea: test vertical metrics are unproven"),
        "{unresolved:?}"
    );
}

fn full_line_control(width: f64, white_space: &str) -> sm::Element {
    use sm::StyleProperty as P;
    let mut icon = displayed(element("icon", "svg", vec![]), "inline-block");
    icon.style.extend([
        declaration(P::Width, px(16.0)),
        declaration(P::Height, px(16.0)),
        declaration(P::VerticalAlign, keyword("middle")),
        declaration(P::MarginEnd, px(4.0)),
    ]);
    let mut control = displayed(
        element(
            "control",
            "button",
            vec![
                sm::Node::Element(icon),
                text("caption", " Sign in by email"),
            ],
        ),
        "inline-block",
    );
    control.style.extend([
        declaration(P::Width, length(100.0, sm::LengthUnit::Percent)),
        declaration(P::BoxSizing, keyword("border-box")),
        declaration(P::VerticalAlign, keyword("middle")),
        declaration(P::WhiteSpace, keyword(white_space)),
        declaration(P::OverflowWrap, keyword("break-word")),
        declaration(P::TextAlign, keyword("center")),
        declaration(P::PaddingStart, px(12.0)),
        declaration(P::PaddingEnd, px(12.0)),
        declaration(P::PaddingTop, px(8.0)),
        declaration(P::PaddingBottom, px(8.0)),
    ]);
    let mut parent = element("column", "div", vec![sm::Node::Element(control)]);
    parent.style.extend([
        declaration(P::Width, px(width)),
        declaration(P::LineHeight, px(24.0)),
    ]);
    parent
}

#[test]
fn full_line_inline_block_wraps_inside_the_allocated_box() {
    for (width, space, height) in [
        (163.0, "normal", 64.0),
        (222.0, "normal", 40.0),
        (163.0, "nowrap", 40.0),
    ] {
        let tree = layout_test_tree(full_line_control(width, space));
        let button = box_by_id(&tree, "control");
        let icon = box_by_id(&tree, "icon");
        assert_eq!((button.width, button.height), (width, height), "{button:?}");
        assert_eq!(box_by_id(&tree, "column").height, height);
        assert_eq!((icon.width, icon.height), (16.0, 16.0));
        assert!(button.text_lines.iter().any(|f| f.text.contains("email")));
        if space == "normal" {
            assert!(
                button
                    .text_lines
                    .iter()
                    .all(|f| f.x >= 12.0 && f.x + f.width <= width - 12.0 + 0.01),
                "{button:?}"
            );
        }
    }
}

#[test]
fn full_line_inline_block_preserves_long_words_across_emergency_breaks() {
    let mut parent = full_line_control(110.0, "normal");
    let sm::Node::Element(control) = &mut parent.children[0] else {
        panic!("missing control")
    };
    let label = "LongUnbrokenAccountIdentifier";
    control.children[1] = text("caption", label);
    let tree = layout_test_tree(parent);
    let button = box_by_id(&tree, "control");
    assert!(button.height > 64.0);
    assert_eq!(
        button
            .text_lines
            .iter()
            .map(|f| f.text.as_str())
            .collect::<String>(),
        label
    );
    assert!(
        button.text_lines.iter().all(|f| f.x + f.width <= 98.01),
        "{button:?}"
    );
}

#[test]
fn an_absolute_inline_tag_box_is_kept_and_does_not_split_its_line() {
    use sm::StyleProperty as P;
    let badge = styled(
        "badge",
        "span",
        vec![
            (P::Position, keyword("absolute")),
            (P::Top, px(2.0)),
            (P::Right, px(3.0)),
            (P::Width, px(10.0)),
            (P::Height, px(8.0)),
        ],
        vec![],
    );
    let tree = layout_test_tree(styled(
        "host",
        "div",
        vec![(P::Position, keyword("relative")), (P::Width, px(200.0))],
        vec![
            text("before", "one "),
            sm::Node::Element(badge),
            text("after", "two"),
        ],
    ));
    let host = box_by_id(&tree, "host");
    let badge = box_by_id(&tree, "badge");
    assert_eq!((badge.x - host.x, badge.y - host.y), (187.0, 2.0));
    assert_eq!((badge.width, badge.height), (10.0, 8.0));
    let plain = layout_test_tree(styled(
        "host",
        "div",
        vec![(P::Width, px(200.0))],
        vec![text("before", "one two")],
    ));
    assert_eq!(host.height, box_by_id(&plain, "host").height);
}

#[test]
fn an_absolute_box_is_laid_out_against_its_positioned_inline_box() {
    use sm::StyleProperty as P;
    let underline = styled(
        "underline",
        "span",
        vec![
            (P::Position, keyword("absolute")),
            (P::Left, px(0.0)),
            (P::Bottom, px(0.0)),
            (P::Width, length(100.0, sm::LengthUnit::Percent)),
            (P::Height, px(2.0)),
        ],
        vec![],
    );
    let link = styled(
        "link",
        "a",
        vec![(P::Position, keyword("relative"))],
        vec![text("label", "docs"), sm::Node::Element(underline)],
    );
    let tree = layout_test_tree(element(
        "host",
        "p",
        vec![text("lead", "see "), sm::Node::Element(link)],
    ));
    let link = box_by_id(&tree, "link");
    let underline = box_by_id(&tree, "underline");
    assert!(link.x > 0.0 && link.width > 0.0);
    assert!((underline.x - link.x).abs() < 0.01);
    assert!((underline.width - link.width).abs() < 0.01);
    assert!((underline.y + 2.0 - link.y - link.height).abs() < 0.01);
}

#[test]
fn inline_margins_borders_and_padding_take_space_along_the_line() {
    use sm::StyleProperty as P;
    let line = |style: Vec<(P, sm::StyleValue)>| {
        layout_test_tree(element(
            "host",
            "p",
            vec![
                text("a", "a"),
                sm::Node::Element(styled(
                    "outer",
                    "span",
                    vec![],
                    vec![sm::Node::Element(styled(
                        "inner",
                        "code",
                        style,
                        vec![text("b", "b")],
                    ))],
                )),
                text("c", "c"),
            ],
        ))
    };
    let x = |tree: &BoxTree, id: &str| {
        tree.root
            .text_lines
            .iter()
            .find(|line| line.node_id.as_deref() == Some(id))
            .map(|line| line.x)
            .unwrap()
    };
    let plain = line(vec![]);
    let edged = line(vec![
        (P::MarginStart, px(3.0)),
        (P::MarginEnd, px(5.0)),
        (P::PaddingStart, px(7.0)),
        (P::PaddingEnd, px(9.0)),
        (P::PaddingTop, px(4.0)),
        (P::BorderLeftStyle, keyword("solid")),
        (P::BorderRightStyle, keyword("solid")),
        (P::BorderLeftWidth, px(1.0)),
        (P::BorderRightWidth, px(2.0)),
    ]);
    assert!((x(&edged, "b") - x(&plain, "b") - 11.0).abs() < 0.01);
    assert!((x(&edged, "c") - x(&plain, "c") - 27.0).abs() < 0.01);
    assert_eq!(edged.root.height, plain.root.height);
    let inner = box_by_id(&edged, "inner");
    let outer = box_by_id(&edged, "outer");
    let bare = box_by_id(&plain, "inner");
    assert!((inner.width - bare.width - 19.0).abs() < 0.01);
    assert!((outer.width - bare.width - 27.0).abs() < 0.01);
    assert_eq!((inner.padding.left, inner.border.right), (7.0, 2.0));
    assert_eq!(inner.height, bare.height + 4.0);
}

#[test]
fn box_edges_do_not_change_white_space_collapsing() {
    use sm::StyleProperty as P;
    let tree = layout_test_tree(element(
        "host",
        "p",
        vec![
            sm::Node::Element(styled(
                "first",
                "b",
                vec![(P::PaddingStart, px(5.0))],
                vec![text("a", " a ")],
            )),
            sm::Node::Element(styled(
                "second",
                "b",
                vec![(P::PaddingEnd, px(5.0))],
                vec![text("b", " b ")],
            )),
        ],
    ));
    let line: String = tree
        .root
        .text_lines
        .iter()
        .map(|line| line.text.as_str())
        .collect();
    assert_eq!(line, "a b");
}

#[test]
fn full_line_inline_block_keeps_mixed_or_constrained_boxes_atomic() {
    use sm::StyleProperty as P;
    for (prop, value, expected_width, expected_height) in [
        (P::Width, keyword("auto"), 163.0, 64.0),
        (P::Width, length(50.0, sm::LengthUnit::Percent), 81.5, 112.0),
        (P::BoxSizing, keyword("content-box"), 187.0, 40.0),
        (P::VerticalAlign, keyword("baseline"), 163.0, 64.0),
        (P::Position, keyword("absolute"), 163.0, 64.0),
        (P::MaxWidth, px(100.0), 100.0, 88.0),
        (P::MarginStart, px(3.0), 163.0, 64.0),
        (P::Height, px(40.0), 163.0, 40.0),
    ] {
        let mut parent = full_line_control(163.0, "normal");
        if prop == P::Position {
            // The percentage width counts from the containing block, so give the
            // out-of-flow box the same one as the in-flow cases.
            parent.style.push(declaration(prop, keyword("relative")));
        }
        let sm::Node::Element(control) = &mut parent.children[0] else {
            panic!("missing control")
        };
        control.style.retain(|d| d.property != prop);
        control.style.push(declaration(prop, value));
        let tree = layout_test_tree(parent);
        let control = box_by_id(&tree, "control");
        assert!(
            (control.width - expected_width).abs() < 0.01
                && (control.height - expected_height).abs() < 0.01,
            "{prop:?}: {control:?}"
        );
    }
    let mut parent = full_line_control(163.0, "normal");
    parent.children.push(text("suffix", " after"));
    let tree = layout_test_tree(parent);
    assert_eq!(box_by_id(&tree, "control").height, 64.0);
}

#[test]
fn atomic_inline_shrink_to_fit_subtracts_horizontal_margins() {
    use sm::StyleProperty as P;
    // CSS2 §10.3.9 measures the available width for shrink-to-fit after the
    // atomic box's own margins. A long wrapping line therefore uses 80px of a
    // 100px containing block when 10px margins consume the rest.
    let case = |margin: Option<f64>, id: &str| {
        let mut control = element(
            id,
            "span",
            vec![text("control-text", "aaaaaa aaaaaa aaaaaa")],
        );
        control
            .style
            .push(declaration(P::Display, keyword("inline-block")));
        if let Some(margin) = margin {
            control.style.push(declaration(P::MarginStart, px(margin)));
            control.style.push(declaration(P::MarginEnd, px(margin)));
        }
        let mut parent = element("parent", "div", vec![sm::Node::Element(control)]);
        parent.style.push(declaration(P::Width, px(100.0)));
        parent
    };
    let tree = layout_test_tree(element(
        "root",
        "div",
        vec![
            sm::Node::Element(case(None, "plain")),
            sm::Node::Element(case(Some(10.0), "margined")),
        ],
    ));
    let plain = box_by_id(&tree, "plain");
    let margined = box_by_id(&tree, "margined");
    assert!((plain.width - 100.0).abs() < 0.01, "{plain:?}");
    assert!((margined.width - 80.0).abs() < 0.01, "{margined:?}");
    assert!(
        (margined.x - box_by_id(&tree, "parent").x - 10.0).abs() < 0.01,
        "{margined:?}"
    );
}

#[test]
fn a_relatively_positioned_inline_box_moves_with_its_text_and_leaves_its_place() {
    use sm::StyleProperty as P;
    let line = |moved: bool| {
        let mut style = vec![
            (P::Top, length(-0.5, sm::LengthUnit::Em)),
            (P::Left, px(3.0)),
        ];
        if moved {
            style.push((P::Position, keyword("relative")));
        }
        let sup = styled("sup", "sup", style, vec![text("sup/text", "1")]);
        let link = styled(
            "link",
            "a",
            vec![
                (P::Position, keyword("relative")),
                (P::Bottom, px(if moved { 2.0 } else { 0.0 })),
            ],
            vec![text("link/text", "note"), sm::Node::Element(sup)],
        );
        layout_test_tree(element(
            "line",
            "p",
            vec![sm::Node::Element(link), text("rest", "after")],
        ))
    };
    let (still, moved) = (line(false), line(true));
    let shift = |id: &str| {
        let (before, after) = (box_by_id(&still, id), box_by_id(&moved, id));
        (after.x - before.x, after.y - before.y)
    };
    assert_eq!(shift("line"), (0.0, 0.0));
    assert_eq!(shift("link"), (0.0, -2.0));
    // Half of the 16 px font size, and the 2 px of the link around it.
    assert_eq!(shift("sup"), (3.0, -10.0));
    let text = |tree: &BoxTree, id: &str| {
        let line = box_by_id(tree, "line").text_lines.iter();
        line.clone()
            .find(|line| line.node_id.as_deref() == Some(id))
            .map(|line| (line.x, line.baseline))
            .expect("text")
    };
    for (id, x, y) in [
        ("sup/text", 3.0, -10.0),
        ("link/text", 0.0, -2.0),
        ("rest", 0.0, 0.0),
    ] {
        let (before, after) = (text(&still, id), text(&moved, id));
        assert_eq!((after.0 - before.0, after.1 - before.1), (x, y), "{id}");
    }
}
