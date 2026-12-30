//! White space, line breaks, balance and the fragments of text lines.

use super::*;

#[test]
fn word_spacing_moves_the_next_inline_box() {
    let position = |spacing| {
        let next = displayed(element("next", "span", vec![text("right", "b")]), "inline");
        let mut root = displayed(
            element(
                "root",
                "div",
                vec![text("left", "a  "), sm::Node::Element(next)],
            ),
            "block",
        );
        root.style
            .push(declaration(sm::StyleProperty::WordSpacing, px(spacing)));
        let tree = layout_test_tree(root);
        box_by_id(&tree, "next").x
    };
    assert!((position(5.) - position(0.) - 5.).abs() < 0.01);
    assert!((position(-1.) - position(0.) + 1.).abs() < 0.01);
}

#[test]
fn centered_column_block_wraps_within_available_space_without_stretching_short_copy() {
    use sm::StyleProperty as P;
    for (copy, short) in [
        ("Short", true),
        (
            "An extended line of ordinary wrapping words in a nested column with additional content",
            false,
        ),
    ] {
        let leaf = displayed(element("leaf", "div", vec![text("copy", copy)]), "block");
        let inner = displayed(
            element("inner", "div", vec![sm::Node::Element(leaf)]),
            "flex",
        );
        let mut block = displayed(
            element("block", "div", vec![sm::Node::Element(inner)]),
            "block",
        );
        block.style.push(declaration(P::MaxWidth, px(360.)));
        let mut outer = displayed(
            element("outer", "div", vec![sm::Node::Element(block)]),
            "flex",
        );
        outer.style.extend([
            declaration(P::Direction, keyword("column")),
            declaration(P::Width, px(180.)),
            declaration(P::AlignItems, keyword("center")),
        ]);
        let tree = layout_test_tree(outer);
        let child = box_by_id(&tree, "block");
        assert!(
            child.x >= 0. && child.x + child.width <= 180.01,
            "{} {}",
            child.x,
            child.width
        );
        assert_eq!(child.width < 179.99, short, "{}", child.width);
    }
}

#[test]
fn fit_content_uses_the_available_width_and_reflows_auto_column_height() {
    use sm::StyleProperty as P;
    let column = |id: &str, child: sm::Element| {
        let mut node = displayed(element(id, "div", vec![sm::Node::Element(child)]), "flex");
        node.style.extend([
            declaration(P::Direction, keyword("column")),
            declaration(P::BoxSizing, keyword("border-box")),
            declaration(P::MinWidth, px(0.0)),
        ]);
        node
    };
    for (width, label) in [
        (120.0, "longer words for wrapping in a box"),
        (
            180.0,
            "a compact text sample that fills the parent over two lines",
        ),
    ] {
        let mut leaf = element("label", "div", vec![text("copy", label)]);
        leaf.style.extend([
            declaration(P::BoxSizing, keyword("border-box")),
            declaration(P::Width, keyword("fit")),
            declaration(P::MaxWidth, length(100., sm::LengthUnit::Percent)),
            declaration(P::FontSize, px(10.)),
            declaration(P::LineHeight, px(14.)),
        ]);
        let mut bubble = column("bubble", leaf);
        bubble.style.extend([
            declaration(P::Width, keyword("fit")),
            declaration(P::MaxWidth, length(70., sm::LengthUnit::Percent)),
            declaration(P::AlignSelf, keyword("end")),
        ]);
        let mut outer = column("outer", column("row", bubble));
        outer.style.extend([
            declaration(P::Width, px(width)),
            declaration(P::AlignItems, keyword("end")),
        ]);
        let tree = layout_test_tree(outer);
        let row = box_by_id(&tree, "row");
        let bubble = box_by_id(&tree, "bubble");
        let label = box_by_id(&tree, "label");
        assert!(
            (label.width - width * 0.7).abs() < 0.01,
            "{} {}",
            label.width,
            width
        );
        assert!(label.height >= 28.);
        assert_eq!(bubble.height, label.height);
        assert_eq!(row.height, bubble.height);
        assert_eq!(tree.root.height, row.height);
    }
}

#[test]
fn intrinsic_size_keywords_measure_content_widths() {
    use sm::StyleProperty as P;
    // CSS Sizing 3 §4.1: max-content takes the preferred width without any
    // soft wrapping, min-content takes the smallest width that avoids
    // overflow with every soft wrap opportunity taken. A long spaced text
    // must therefore be wider and single-line under max-content, narrower
    // and multi-line under min-content.
    let mut widths = Vec::new();
    for size_keyword in ["max-content", "min-content"] {
        let mut leaf = element(
            "label",
            "div",
            vec![text("copy", "several separated words in one text run")],
        );
        leaf.style.extend([
            declaration(P::BoxSizing, keyword("border-box")),
            declaration(P::Width, keyword(size_keyword)),
            declaration(P::FontSize, px(10.)),
            declaration(P::LineHeight, px(14.)),
        ]);
        let mut outer = element("outer", "div", vec![sm::Node::Element(leaf)]);
        outer.style.extend([
            declaration(P::Display, keyword("flex")),
            declaration(P::Width, px(400.0)),
        ]);
        let tree = layout_test_tree(outer);
        let label = box_by_id(&tree, "label");
        widths.push((size_keyword, label.width, label.height));
    }
    let [(_, max_width, max_height), (_, min_width, min_height)] = widths[..] else {
        panic!("missing measurements")
    };
    assert!(
        max_width > min_width,
        "max-content {max_width} must exceed min-content {min_width}"
    );
    assert!(
        max_height <= 14.5,
        "max-content text stays on one line, got height {max_height}"
    );
    assert!(
        min_height > max_height,
        "min-content wraps into more lines: min {min_height} max {max_height}"
    );
}

#[test]
fn line_break_strategy_balance_rewraps_direct_text_end_to_end() {
    let mut root = sized_text_root("root", "aaaa bbbb cccc dddd", 75.0);
    root.style.push(declaration(
        sm::StyleProperty::LineBreakStrategy,
        keyword("balance"),
    ));
    let tree = layout_test_tree(root);
    let lines = &box_by_id(&tree, "root").text_lines;
    assert_eq!(
        lines
            .iter()
            .map(|line| line.text.as_str())
            .collect::<Vec<_>>(),
        vec!["aaaa bbbb", "cccc dddd"]
    );
}

#[test]
fn line_break_strategy_greedy_keeps_first_fit_lines() {
    let mut root = sized_text_root("root", "aaaa bbbb cccc dddd", 75.0);
    root.style.push(declaration(
        sm::StyleProperty::LineBreakStrategy,
        keyword("greedy"),
    ));
    let tree = layout_test_tree(root);
    let lines = &box_by_id(&tree, "root").text_lines;
    assert_eq!(
        lines
            .iter()
            .map(|line| line.text.as_str())
            .collect::<Vec<_>>(),
        vec!["aaaa bbbb cccc", "dddd"]
    );
}

#[test]
fn text_transform_uppercase_changes_measured_and_rendered_text() {
    let mut root = sized_text_root("root", "aa bb", 100.0);
    root.style.push(declaration(
        sm::StyleProperty::TextTransform,
        keyword("uppercase"),
    ));
    let tree = layout_test_tree(root);
    let lines = &box_by_id(&tree, "root").text_lines;
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].text, "AA BB");
}

#[test]
fn text_line_fragments_wrap_at_soft_spaces() {
    let tree = layout_test_tree(sized_text_root("root", "aa bb cc", 20.0));
    let lines = &box_by_id(&tree, "root").text_lines;
    assert_eq!(
        lines
            .iter()
            .map(|line| line.text.as_str())
            .collect::<Vec<_>>(),
        vec!["aa", "bb", "cc"]
    );
    assert_eq!(
        lines.iter().map(|line| line.line).collect::<Vec<_>>(),
        vec![0, 1, 2]
    );
}

#[test]
fn text_line_fragments_apply_center_alignment() {
    let mut root = sized_text_root("root", "aa", 100.0);
    root.style
        .push(declaration(sm::StyleProperty::TextAlign, keyword("center")));
    let tree = layout_test_tree(root);
    let lines = &box_by_id(&tree, "root").text_lines;
    assert_eq!(lines.len(), 1);
    assert!((lines[0].x - 44.8).abs() < 0.01, "{:?}", lines[0]);
}

#[test]
fn text_line_fragments_use_flex_item_alignment_for_direct_text() {
    let mut root = sized_text_root("root", "aa", 100.0);
    root.style.push(declaration(
        sm::StyleProperty::Display,
        keyword("inline-flex"),
    ));
    root.style.push(declaration(
        sm::StyleProperty::JustifyContent,
        keyword("center"),
    ));
    root.style.push(declaration(
        sm::StyleProperty::AlignItems,
        keyword("center"),
    ));
    root.style
        .push(declaration(sm::StyleProperty::Height, px(40.0)));
    root.style
        .push(declaration(sm::StyleProperty::LineHeight, px(20.0)));
    let tree = layout_test_tree(root);
    let lines = &box_by_id(&tree, "root").text_lines;
    assert_eq!(lines.len(), 1);
    assert!((lines[0].x - 44.8).abs() < 0.01, "{:?}", lines[0]);
    assert!((lines[0].y - 10.0).abs() < 0.01, "{:?}", lines[0]);
}

#[test]
fn text_line_fragments_apply_right_alignment() {
    let mut root = sized_text_root("root", "aa", 100.0);
    root.style
        .push(declaration(sm::StyleProperty::TextAlign, keyword("right")));
    let tree = layout_test_tree(root);
    let lines = &box_by_id(&tree, "root").text_lines;
    assert_eq!(lines.len(), 1);
    assert!((lines[0].x - 89.6).abs() < 0.01, "{:?}", lines[0]);
}

/// The placed text of `aa bb cc`, two words to a line, as (line, text, x, right edge).
fn aligned_lines(styles: &[(sm::StyleProperty, &str)]) -> Vec<(usize, String, f64, f64)> {
    let mut root = sized_text_root("root", "aa bb cc", 30.0);
    for (property, value) in styles {
        root.style.push(declaration(*property, keyword(value)));
    }
    let tree = layout_test_tree(root);
    box_by_id(&tree, "root")
        .text_lines
        .iter()
        .map(|line| {
            (
                line.line,
                line.text.trim().to_owned(),
                line.x,
                line.x + line.width,
            )
        })
        .collect()
}

#[test]
fn justified_lines_reach_both_edges_except_the_last() {
    use sm::StyleProperty as P;
    let lines = aligned_lines(&[(P::TextAlign, "justify")]);
    let texts: Vec<_> = lines
        .iter()
        .map(|(line, text, ..)| (*line, text.as_str()))
        .collect();
    assert_eq!(texts, [(0, "aa"), (0, "bb"), (1, "cc")]);
    assert!(
        close(lines[0].2, 0.0) && close(lines[1].3, 30.0),
        "{lines:?}"
    );
    assert!(close(lines[2].2, 0.0), "{lines:?}");

    // A right-to-left block starts its last line at the right edge.
    let lines = aligned_lines(&[(P::TextAlign, "justify"), (P::WritingDirection, "rtl")]);
    assert!(close(lines[2].3, 30.0), "{lines:?}");

    // `text-justify: none` leaves the line at the start edge in one piece.
    let lines = aligned_lines(&[(P::TextAlign, "justify"), (P::TextJustify, "none")]);
    assert_eq!(lines[0].1, "aa bb");
    assert!(close(lines[0].2, 0.0), "{lines:?}");
}

#[test]
fn the_last_line_can_have_its_own_alignment() {
    use sm::StyleProperty as P;
    let lines = aligned_lines(&[(P::TextAlignLast, "right")]);
    assert!(
        close(lines[0].2, 0.0) && close(lines[1].3, 30.0),
        "{lines:?}"
    );
    let lines = aligned_lines(&[(P::TextAlign, "right"), (P::TextAlignLast, "start")]);
    assert!(
        close(lines[0].3, 30.0) && close(lines[1].2, 0.0),
        "{lines:?}"
    );
    let lines = aligned_lines(&[(P::TextAlign, "center"), (P::TextAlignLast, "auto")]);
    assert!(close(lines[1].2 + lines[1].3, 30.0), "{lines:?}");
    // One word has no separator to widen.
    let lines = aligned_lines(&[(P::TextAlignLast, "justify")]);
    assert!(close(lines[1].2, 0.0), "{lines:?}");
}

#[test]
fn a_box_keeps_room_for_its_minimum_line_count() {
    use sm::StyleProperty as P;
    let height = |lines: Option<f64>| {
        let mut root = sized_text_root("root", "aa bb cc", 30.0);
        root.style.push(declaration(P::LineHeight, px(20.0)));
        if let Some(value) = lines {
            root.style
                .push(declaration(P::MinLines, sm::StyleValue::Number { value }));
        }
        box_by_id(&layout_test_tree(root), "root").height
    };
    assert_eq!(height(None), 40.0);
    assert_eq!(height(Some(1.0)), 40.0);
    assert_eq!(height(Some(3.0)), 60.0);
}

#[test]
fn line_boxes_stay_inside_their_height_bounds() {
    use sm::StyleProperty as P;
    let height = |styles: &[(P, f64)]| {
        let mut root = sized_text_root("root", "aa bb cc", 30.0);
        for (property, value) in styles {
            root.style.push(declaration(*property, px(*value)));
        }
        box_by_id(&layout_test_tree(root), "root").height
    };
    assert_eq!(
        height(&[(P::LineHeight, 20.0), (P::MinLineBoxHeight, 30.0)]),
        60.0
    );
    assert_eq!(
        height(&[(P::LineHeight, 50.0), (P::MaxLineBoxHeight, 30.0)]),
        60.0
    );
    assert_eq!(
        height(&[(P::LineHeight, 20.0), (P::MaxLineBoxHeight, 30.0)]),
        40.0
    );
    // The minimum also bounds a normal line height.
    assert_eq!(height(&[(P::MinLineBoxHeight, 40.0)]), 80.0);
}

#[test]
fn text_line_fragments_preserve_pre_lines_and_nowrap_stays_one_line() {
    let mut pre = sized_text_root("pre-root", "a\nb", 30.0);
    pre.style
        .push(declaration(sm::StyleProperty::WhiteSpace, keyword("pre")));
    let tree = layout_test_tree(pre);
    let pre_lines = &box_by_id(&tree, "pre-root").text_lines;
    assert_eq!(
        pre_lines
            .iter()
            .map(|line| (line.line, line.text.as_str()))
            .collect::<Vec<_>>(),
        vec![(0, "a"), (1, "b")]
    );

    let mut nowrap = sized_text_root("nowrap-root", "aa bb cc", 20.0);
    nowrap.style.push(declaration(
        sm::StyleProperty::WhiteSpace,
        keyword("nowrap"),
    ));
    let tree = layout_test_tree(nowrap);
    let nowrap_lines = &box_by_id(&tree, "nowrap-root").text_lines;
    assert_eq!(nowrap_lines.len(), 1);
    assert_eq!(nowrap_lines[0].text, "aa bb cc");
}

#[test]
fn text_line_fragments_keep_mixed_inline_runs_on_one_line() {
    let mut strong = element("strong", "strong", vec![text("strong-text", "bold")]);
    strong.style.push(declaration(
        sm::StyleProperty::FontWeight,
        sm::StyleValue::Number { value: 700.0 },
    ));
    let mut root = element(
        "root",
        "div",
        vec![
            text("plain-before", "hello "),
            sm::Node::Element(strong),
            text("plain-after", " tail"),
        ],
    );
    root.style
        .push(declaration(sm::StyleProperty::Width, px(300.0)));
    root.style
        .push(declaration(sm::StyleProperty::FontSize, px(10.0)));
    let tree = layout_test_tree(root);
    let lines = &box_by_id(&tree, "root").text_lines;
    assert!(lines.len() >= 3, "{lines:?}");
    assert!(lines.iter().all(|line| line.line == 0));
    assert!(
        lines
            .windows(2)
            .all(|pair| (pair[0].baseline - pair[1].baseline).abs() <= 0.01)
    );
    assert_eq!(lines[0].text, "hello ");
    assert_eq!(
        lines
            .iter()
            .map(|line| line.text.as_str())
            .collect::<String>(),
        "hello bold tail"
    );
    assert!(
        lines.iter().any(|line| line.text == "bold"
            && line.style.font.weight == 700.0
            && line.x > lines[0].x)
    );
}

#[test]
fn text_line_fragments_wrap_cjk_text_at_unicode_opportunities() {
    let tree = layout_test_tree(sized_text_root("root", "漢字漢字", 35.0));
    let lines = &box_by_id(&tree, "root").text_lines;
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(lines[0].text.chars().count(), 3);
    assert_eq!(lines[1].text.chars().count(), 1);
}

#[test]
fn a_preserved_line_break_is_one_line_tall() {
    use sm::StyleProperty as P;
    let lines = |value: &str| {
        layout_test_tree(styled(
            "host",
            "div",
            vec![(P::WhiteSpace, keyword("pre"))],
            vec![text("text", value)],
        ))
        .root
        .height
    };
    assert!((lines("one\ntwo") - 2.0 * lines("one")).abs() < 0.01);
}

#[test]
fn fixed_width_leaf_text_wraps_at_content_width() {
    let mut leaf = displayed(
        element(
            "leaf",
            "div",
            vec![text("leaf-text", "aaaa aaaa aaaa aaaa")],
        ),
        "block",
    );
    leaf.style.extend([
        declaration(sm::StyleProperty::BoxSizing, keyword("border-box")),
        declaration(sm::StyleProperty::Width, px(100.0)),
        declaration(sm::StyleProperty::PaddingTop, px(10.0)),
        declaration(sm::StyleProperty::PaddingBottom, px(10.0)),
        declaration(sm::StyleProperty::PaddingStart, px(10.0)),
        declaration(sm::StyleProperty::PaddingEnd, px(10.0)),
        declaration(sm::StyleProperty::FontSize, px(10.0)),
        declaration(sm::StyleProperty::LineHeight, px(12.0)),
    ]);

    let tree = layout_test_tree(leaf);
    let leaf_box = box_by_id(&tree, "leaf");
    assert!(
        leaf_box.height >= 44.0,
        "text must wrap at the 80px content width, not the 100px border width: {leaf_box:?}"
    );
}

#[test]
fn html_breaks_preserve_empty_lines_without_an_extra_trailing_line() {
    use sm::StyleProperty as P;
    for whitespace in ["normal", "nowrap"] {
        let br = |id| sm::Node::Element(element(id, "br", vec![]));
        let mut root = element(
            "root",
            "div",
            vec![
                br("before"),
                text("a", "A"),
                br("first"),
                br("second"),
                text("b", "B"),
                br("end"),
            ],
        );
        root.style.extend([
            declaration(P::Width, px(200.0)),
            declaration(P::LineHeight, px(20.0)),
            declaration(P::WhiteSpace, keyword(whitespace)),
        ]);
        let tree = layout_test_tree(root);
        let b = box_by_id(&tree, "root");
        assert_eq!(
            b.text_lines
                .iter()
                .map(|f| (f.line, f.text.as_str()))
                .collect::<Vec<_>>(),
            [(1, "A"), (3, "B")]
        );
        assert_eq!(b.height, 80.0);
    }
}

/// Letters of 7.1 px.
struct WideLetters;

impl TextMeasurer for WideLetters {
    fn measure(&mut self, text: &str, style: &TextStyle, _: Option<f64>) -> TextMeasure {
        let height = style.line_height.unwrap_or(16.0);
        TextMeasure {
            width: text.chars().count() as f64 * 7.1,
            height,
            ascent: height * 0.75,
        }
    }
}

#[test]
fn the_text_of_the_next_node_starts_on_a_whole_layout_unit() {
    // Chrome 161: the boxes of `He said <q>one <q>two</q> three</q>.` start on whole 1/64 px.
    let root = element(
        "root",
        "div",
        vec![text("a", "abc"), text("b", "de"), text("c", "f")],
    );
    let tree = layout_test_tree_with_measurer(root, &mut WideLetters);
    let lines = &box_by_id(&tree, "root").text_lines;
    let starts: Vec<f64> = lines.iter().map(|line| line.x * 64.0).collect();
    // 3 letters of 7.1 px take 1363.2 units and 2 letters 908.8.
    assert_eq!(starts, [0.0, 1364.0, 2273.0]);
}

#[test]
fn an_atomic_box_keeps_its_own_width_whatever_its_text_takes() {
    use sm::StyleProperty as P;
    let mut atomic = element("i", "span", vec![text("a", "abc")]);
    atomic.style = vec![
        declaration(P::Display, keyword("inline-block")),
        declaration(P::Width, px(16.0)),
    ];
    let root = element(
        "root",
        "div",
        vec![text("b", "de"), sm::Node::Element(atomic), text("c", "f")],
    );
    let tree = layout_test_tree_with_measurer(root, &mut WideLetters);
    // The text before the box takes whole units, 14.203125 px for 14.2, and the box 16 px.
    assert_eq!(box_by_id(&tree, "i").x, 14.203125);
    let last = box_by_id(&tree, "root")
        .text_lines
        .last()
        .map(|line| line.x);
    assert_eq!(last, Some(30.203125));
}

#[test]
fn a_flush_ellipsis_reserves_the_rounded_advances_of_the_runs_before_the_suffix() {
    use sm::StyleProperty as P;
    let mut label = inline_truncation_case("label", vec![text("a", "abcdefghij")], "ellipsis");
    label
        .style
        .push(declaration(P::TruncationPosition, keyword("middle-flush")));
    // At 7.1 px per glyph, rounding the prefix and marker adds over 0.01 px.
    // Filling the space before rounding would cause a second cut at the end.
    let tree = layout_test_tree_with_measurer(label, &mut WideLetters);
    let lines = &box_by_id(&tree, "label").text_lines;
    let text: String = lines.iter().map(|run| run.text.as_str()).collect();
    assert_eq!(text, "abc…hij");
    let tail = lines.last().expect("suffix");
    assert!((tail.x + tail.width - 50.0).abs() < 1e-9);
}

#[test]
fn a_grid_places_its_only_text_item() {
    use sm::StyleProperty as P;
    for (display, properties, x, y) in [
        ("grid", vec![P::AlignItems, P::JustifyItems], 44.8, 10.0),
        ("grid", vec![P::AlignItems, P::JustifyContent], 44.8, 10.0),
        ("grid", vec![P::AlignItems], 0.0, 10.0),
        ("grid", vec![P::JustifyItems], 44.8, 0.0),
        ("grid", vec![P::AlignContent], 0.0, 10.0),
        ("inline-grid", vec![P::JustifyContent], 44.8, 0.0),
    ] {
        let mut root = sized_text_root("root", "aa", 100.0);
        root.style.extend([
            declaration(P::Display, keyword(display)),
            declaration(P::Height, px(40.0)),
            declaration(P::LineHeight, px(20.0)),
        ]);
        for property in &properties {
            root.style.push(declaration(*property, keyword("center")));
        }
        let tree = layout_test_tree(root);
        let line = &box_by_id(&tree, "root").text_lines[0];
        assert!((line.x - x).abs() < 0.01, "{properties:?} {line:?}");
        assert!((line.y - y).abs() < 0.01, "{properties:?} {line:?}");
    }
}

fn text_in_fractional_columns(count: usize, alignment: sm::StyleProperty) -> (f64, f64) {
    use sm::StyleProperty as P;
    let mut root = sized_text_root("root", "aa", 100.0);
    root.style.extend([
        declaration(P::Display, keyword("grid")),
        declaration(P::Height, px(40.0)),
        declaration(P::LineHeight, px(20.0)),
        declaration(P::AlignItems, keyword("center")),
        declaration(alignment, keyword("center")),
        declaration(
            P::GridTemplateColumns,
            sm::StyleValue::Tracks {
                tracks: vec![sm::GridTrack::Fraction(sm::FractionTrack { fr: 1.0 }); count],
            },
        ),
    ]);
    let tree = layout_test_tree(root);
    let line = &box_by_id(&tree, "root").text_lines[0];
    (line.x, line.y)
}

#[test]
fn two_columns_do_not_center_text_across_the_whole_grid() {
    // The leaf does not yet lay out the first column. Preserve its inline start.
    assert_eq!(
        text_in_fractional_columns(2, sm::StyleProperty::JustifyItems),
        (0.0, 10.0)
    );
}

#[test]
fn one_fraction_leaves_no_room_for_content_alignment() {
    assert_eq!(
        text_in_fractional_columns(1, sm::StyleProperty::JustifyContent),
        (0.0, 10.0)
    );
}
