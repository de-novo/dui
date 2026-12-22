//! Layout of the inline text rules: secret-text masks, soft hyphens, line-break strictness
//! and leading distribution. The deterministic measurer gives an ASCII glyph 0.52em and
//! any other glyph 1em.

use super::*;
use sm::StyleProperty as P;

fn lines_of(value: &str, width: f64, styles: &[(P, sm::StyleValue)]) -> Vec<String> {
    let mut root = sized_text_root("root", value, width);
    for (property, value) in styles {
        root.style.push(declaration(*property, value.clone()));
    }
    let tree = layout_test_tree(root);
    box_by_id(&tree, "root")
        .text_lines
        .iter()
        .map(|line| line.text.clone())
        .collect()
}

#[test]
fn text_mask_replaces_every_character_before_measuring() {
    let mut root = sized_text_root("root", "ab c", 100.0);
    root.style.push(declaration(P::TextMask, keyword("disc")));
    let tree = layout_test_tree(root);
    let line = &box_by_id(&tree, "root").text_lines[0];
    assert_eq!(line.text, "\u{2022}".repeat(4));
    // Four non-ASCII marks at 1em each.
    assert!((line.width - 40.0).abs() < 1e-6, "{line:?}");
    assert_eq!(
        lines_of("pw", 100.0, &[(P::TextMask, keyword("\"*\""))]),
        ["**"]
    );
}

#[test]
fn a_soft_hyphen_breaks_and_shows_the_hyphen() {
    // "aaaa" is 20.8px, "aaaabbbb" 41.6px, and the hyphen 10px.
    let value = "aaaa\u{ad}bbbb";
    assert_eq!(lines_of(value, 40.0, &[]), ["aaaa\u{2010}", "bbbb"]);
    // Without a break the soft hyphen draws nothing.
    assert_eq!(lines_of(value, 100.0, &[]), ["aaaabbbb"]);
    // `hyphens: none` gives no break at a soft hyphen.
    assert_eq!(
        lines_of(value, 40.0, &[(P::Hyphenation, keyword("none"))]),
        ["aaaabbbb"]
    );
    assert_eq!(
        lines_of(value, 40.0, &[(P::HyphenationCharacter, keyword("\"-\""))]),
        ["aaaa-", "bbbb"]
    );
}

#[test]
fn a_hyphen_that_does_not_fit_moves_the_break_back() {
    // "cc aaaa" is 34px wide: with the hyphen it would be 44px, so the line ends after
    // "cc" and the next one at the soft hyphen.
    assert_eq!(
        lines_of("cc aaaa\u{ad}bbbb", 40.0, &[]),
        ["cc", "aaaa\u{2010}", "bbbb"]
    );
}

#[test]
fn the_hyphen_is_part_of_the_line_width() {
    // In no room every word overflows, and the soft hyphen still ends the first line.
    let tree = layout_test_tree(sized_text_root("root", "aaaa\u{ad}bbbb", 0.0));
    let lines = &box_by_id(&tree, "root").text_lines;
    assert_eq!(lines.len(), 2);
    assert!((lines[0].width - 30.8).abs() < 1e-6, "{:?}", lines[0]);
    assert!((lines[1].x - 0.0).abs() < 1e-6);
}

#[test]
fn line_break_anywhere_breaks_inside_words() {
    // Each ASCII glyph is 5.2px.
    assert_eq!(
        lines_of(
            "abcd",
            11.0,
            &[(P::LineBreakStrictness, keyword("anywhere"))]
        ),
        ["ab", "cd"]
    );
    assert_eq!(lines_of("abcd", 11.0, &[]), ["abcd"]);
}

#[test]
fn normal_line_breaking_allows_a_break_before_small_kana() {
    // Each glyph is 10px: three fit on a 30px line.
    let value = "あああぁ";
    assert_eq!(lines_of(value, 30.0, &[]), ["ああ", "あぁ"]);
    assert_eq!(
        lines_of(value, 30.0, &[(P::LineBreakStrictness, keyword("normal"))]),
        ["あああ", "ぁ"]
    );
}

#[test]
fn leading_distribution_moves_the_baseline() {
    let baseline = |share: sm::StyleValue| {
        let mut root = sized_text_root("root", "a", 100.0);
        root.style.push(declaration(P::LineHeight, px(40.0)));
        root.style.push(declaration(P::LeadingDistribution, share));
        let tree = layout_test_tree(root);
        box_by_id(&tree, "root").text_lines[0].baseline
    };
    let even = baseline(sm::StyleValue::Number { value: 0.5 });
    let top = baseline(sm::StyleValue::Number { value: 0.0 });
    let bottom = baseline(sm::StyleValue::Number { value: 1.0 });
    assert!(top < even && even < bottom, "{top} {even} {bottom}");
}

#[test]
fn break_spaces_keeps_spaces_that_never_hang() {
    let spaces = [(P::WhiteSpace, keyword("break-spaces"))];
    // "aa " is 13.2px and a space 2.8px. Everything fits in 30px.
    assert_eq!(lines_of("aa  bb", 30.0, &spaces), ["aa  bb"]);
    // The second space breaks to the next line instead of hanging.
    assert_eq!(lines_of("aa  bb", 15.0, &spaces), ["aa ", " bb"]);
    let lines = {
        let mut root = sized_text_root("root", "aa  bb", 15.0);
        root.style
            .push(declaration(P::WhiteSpace, keyword("break-spaces")));
        let tree = layout_test_tree(root);
        box_by_id(&tree, "root").text_lines.clone()
    };
    // The space after the word counts toward the line.
    assert!((lines[0].width - 13.2).abs() < 1e-6, "{:?}", lines[0]);
    // Collapsible spaces would join into one.
    assert_eq!(lines_of("aa  bb", 30.0, &[]), ["aa bb"]);
}

#[test]
fn keep_all_breaks_cjk_text_only_at_spaces() {
    // Each glyph is 10px; "漢字" fits a 25px line and the space is 2.8px.
    let value = "漢字 漢字";
    assert_eq!(lines_of(value, 25.0, &[]), ["漢字", "漢字"]);
    assert_eq!(lines_of("漢字漢", 25.0, &[]), ["漢字", "漢"]);
    assert_eq!(
        lines_of("漢字漢", 25.0, &[(P::WordBreak, keyword("keep-all"))]),
        ["漢字漢"]
    );
}

#[test]
fn line_and_paragraph_spacing_move_lines_apart() {
    let layout = |styles: &[(P, sm::StyleValue)]| {
        let mut root = sized_text_root("root", "aa bb\ncc", 12.0);
        root.style.push(declaration(P::LineHeight, px(20.0)));
        root.style
            .push(declaration(P::WhiteSpace, keyword("pre-line")));
        for (property, value) in styles {
            root.style.push(declaration(*property, value.clone()));
        }
        let tree = layout_test_tree(root);
        let node = box_by_id(&tree, "root");
        let tops: Vec<f64> = node.text_lines.iter().map(|line| line.y).collect();
        (tops, node.height)
    };
    // "aa" and "bb" wrap; "cc" follows a forced break.
    assert_eq!(layout(&[]), (vec![0.0, 20.0, 40.0], 60.0));
    assert_eq!(
        layout(&[(P::LineSpacing, px(5.0))]),
        (vec![0.0, 25.0, 50.0], 70.0)
    );
    assert_eq!(
        layout(&[(P::ParagraphSpacing, px(7.0))]),
        (vec![0.0, 20.0, 47.0], 67.0)
    );
}

/// The deterministic advances with a font whose ascent is 0.8em, descent 0.2em, cap height
/// 0.7em and x-height 0.5em.
struct MetricMeasurer(DeterministicTextMeasurer);

impl TextMeasurer for MetricMeasurer {
    fn measure(&mut self, text: &str, style: &TextStyle, width: Option<f64>) -> TextMeasure {
        self.0.measure(text, style, width)
    }

    fn first_available_font_metrics(&mut self, style: &TextStyle) -> Option<(f64, f64)> {
        Some((style.font.size * 0.8, style.font.size * 0.2))
    }

    fn font_metrics(&mut self, style: &TextStyle) -> FontMetrics {
        FontMetrics {
            cap_height: Some(style.font.size * 0.7),
            x_height: Some(style.font.size * 0.5),
            ..self.0.font_metrics(style)
        }
    }
}

#[test]
fn text_box_trim_removes_the_space_outside_the_chosen_edges() {
    // 20px text in a 40px line: the baseline is 26px down, 10px of leading above the
    // 16px ascent and 10px below the 4px descent.
    let layout = |styles: &[(P, &str)]| {
        let mut root = sized_text_root("root", "a", 100.0);
        root.style.push(declaration(P::FontSize, px(20.0)));
        root.style.push(declaration(P::LineHeight, px(40.0)));
        for (property, value) in styles {
            root.style.push(declaration(*property, keyword(value)));
        }
        let mut measurer = MetricMeasurer(DeterministicTextMeasurer::default());
        let tree = layout_test_tree_with_measurer(root, &mut measurer);
        let node = box_by_id(&tree, "root");
        (node.text_lines[0].baseline, node.height)
    };
    assert_eq!(layout(&[]), (26.0, 40.0));
    assert_eq!(layout(&[(P::TextBoxTrim, "start")]), (16.0, 30.0));
    assert_eq!(layout(&[(P::TextBoxTrim, "end")]), (26.0, 30.0));
    assert_eq!(layout(&[(P::TextBoxTrim, "both")]), (16.0, 20.0));
    assert_eq!(
        layout(&[(P::TextBoxTrim, "both"), (P::TextBoxEdge, "cap alphabetic")]),
        (14.0, 14.0)
    );
    assert_eq!(
        layout(&[(P::TextBoxTrim, "start"), (P::TextBoxEdge, "ex text")]),
        (10.0, 24.0)
    );
    // An ideographic edge needs baselines the measurer does not give.
    assert_eq!(
        layout(&[
            (P::TextBoxTrim, "both"),
            (P::TextBoxEdge, "ideographic ideographic")
        ]),
        (26.0, 40.0)
    );
}

#[test]
fn a_masked_input_value_is_sized_as_its_marks() {
    let mut input = element("control", "input", Vec::new());
    input.props.insert(
        "value".to_owned(),
        sm::Expr::Literal {
            value: serde_json::Value::String("hello".to_owned()),
        },
    );
    input.style.extend([
        declaration(P::Appearance, keyword("auto")),
        declaration(P::FontSize, px(10.0)),
        declaration(P::LineHeight, px(14.0)),
        declaration(P::FieldSizing, keyword("content")),
        declaration(P::TextMask, keyword("disc")),
    ]);
    let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(input)]));
    let node = box_by_id(&tree, "control");
    // Five marks at 1em, not five ASCII letters at 0.52em.
    assert!((node.width - 50.0).abs() < 0.01, "{node:?}");
    assert!(
        node.text_lines
            .iter()
            .all(|line| line.text == "\u{2022}".repeat(5)),
        "{node:?}"
    );
}

#[test]
fn mask_text_marks_each_utf16_unit_and_keeps_text_without_a_mark() {
    assert_eq!(mask_text("a\u{1F600}", "square"), "\u{25A0}".repeat(3));
    assert_eq!(mask_text("pw", "\"*\""), "**");
    assert_eq!(mask_text("pw", "none"), "pw");
}

#[test]
fn a_soft_hyphen_before_a_space_is_no_break_and_keeps_the_space() {
    // The line breaks at the space, so no hyphen shows.
    assert_eq!(lines_of("aaaa\u{ad} bbbb", 40.0, &[]), ["aaaa", "bbbb"]);
    // "cccc aaaa" is 44.4px and fits at 50px; the word is not carried down and the space
    // between the words stays.
    assert_eq!(
        lines_of("cccc aaaa\u{ad} bbbb", 50.0, &[]),
        ["cccc aaaa", "bbbb"]
    );
}

fn ja(strictness: &str) -> [(P, sm::StyleValue); 2] {
    [
        (P::LineBreakStrictness, keyword(strictness)),
        (P::ContentLanguage, keyword("\"ja\"")),
    ]
}

#[test]
fn keep_all_wins_over_relaxed_line_breaking() {
    let keep = (P::WordBreak, keyword("keep-all"));
    for strictness in ["normal", "loose"] {
        let rules = [keep.clone(), (P::LineBreakStrictness, keyword(strictness))];
        assert_eq!(
            lines_of("サーバー", 25.0, &rules),
            ["サーバー"],
            "{strictness}"
        );
        assert_eq!(
            lines_of("あああぁ", 25.0, &rules),
            ["あああぁ"],
            "{strictness}"
        );
    }
    let anywhere = [keep, (P::LineBreakStrictness, keyword("anywhere"))];
    assert_eq!(lines_of("サーバー", 25.0, &anywhere), ["サー", "バー"]);
}

#[test]
fn keep_all_keeps_iteration_marks_and_marked_clusters_in_the_word() {
    let keep = [(P::WordBreak, keyword("keep-all"))];
    assert_eq!(lines_of("佐々木", 25.0, &keep), ["佐々木"]);
    assert_eq!(lines_of("か\u{3099}き", 15.0, &keep).len(), 1);
    assert_eq!(lines_of("葛\u{e0100}飾", 15.0, &keep).len(), 1);
}

#[test]
fn relaxed_breaks_keep_brackets_with_their_text() {
    // No break after the opening bracket.
    let lines = lines_of("ああ「〜い」", 30.0, &ja("normal"));
    assert!(lines.iter().all(|line| !line.ends_with('「')), "{lines:?}");
    // Small kana after a closing bracket may start a line.
    assert_eq!(
        lines_of("「え」って", 30.0, &ja("normal")),
        ["「え」", "って"]
    );
}

#[test]
fn anywhere_keeps_an_emoji_zwj_sequence_whole() {
    let family = "\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}";
    let anywhere = [(P::LineBreakStrictness, keyword("anywhere"))];
    assert_eq!(lines_of(family, 15.0, &anywhere), [family]);
    assert_eq!(lines_of("ab", 6.0, &anywhere), ["a", "b"]);
}

#[test]
fn text_that_does_not_wrap_has_no_soft_hyphen_or_tailored_breaks() {
    for (value, strictness) in [("aaaa\u{ad}bbbb", "auto"), ("aaaabbbb", "anywhere")] {
        let mut span = element("span", "span", vec![text("t", value)]);
        span.style.extend([
            declaration(P::WhiteSpace, keyword("nowrap")),
            declaration(P::LineBreakStrictness, keyword(strictness)),
        ]);
        let mut root = sized_text_root("root", "cc ", 40.0);
        root.children.push(sm::Node::Element(span));
        let tree = layout_test_tree(root);
        let lines: Vec<_> = box_by_id(&tree, "root")
            .text_lines
            .iter()
            .map(|line| (line.line, line.text.clone()))
            .collect();
        let last = lines.iter().map(|(line, _)| *line).max();
        assert_eq!(last, Some(1), "{lines:?}");
        let second: String = lines
            .iter()
            .filter(|(line, _)| *line == 1)
            .map(|(_, text)| text.as_str())
            .collect();
        assert_eq!(second, "aaaabbbb", "{lines:?}");
    }
}

#[test]
fn an_inline_box_includes_the_hyphen_shown_at_its_break() {
    let span = element("span", "span", vec![text("t", "aaaa\u{ad}bbbb")]);
    let mut root = element("root", "div", vec![sm::Node::Element(span)]);
    root.style.extend([
        declaration(P::Width, px(40.0)),
        declaration(P::FontSize, px(10.0)),
    ]);
    let tree = layout_test_tree(root);
    let span = box_by_id(&tree, "span");
    // "aaaa" is 20.8px and the hyphen 10px.
    let first = span
        .inline_fragments
        .iter()
        .find(|part| part.line == 0)
        .expect("first part");
    assert!((first.width - 30.8).abs() < 0.01, "{span:?}");
    let line = &box_by_id(&tree, "root").text_lines[0];
    assert!((line.width - 30.8).abs() < 0.01, "{line:?}");
}

fn min_content_width(value: &str, styles: &[(P, sm::StyleValue)]) -> f64 {
    let mut boxed = element("box", "div", vec![text("t", value)]);
    boxed.style.extend([
        declaration(P::Width, keyword("min-content")),
        declaration(P::FontSize, px(10.0)),
    ]);
    for (property, value) in styles {
        boxed.style.push(declaration(*property, value.clone()));
    }
    let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(boxed)]));
    box_by_id(&tree, "box").width
}

#[test]
fn min_content_counts_the_text_the_lines_show() {
    // "aaaa" and its hyphen, not the whole 41.6px word.
    assert!((min_content_width("aaaa\u{ad}bbbb", &[]) - 30.8).abs() < 0.01);
    // Five marks with no space between them, at 1em each.
    let masked = min_content_width("a b c", &[(P::TextMask, keyword("disc"))]);
    assert!((masked - 50.0).abs() < 0.01, "{masked}");
}

fn trimmed(display: Option<&str>, children: Vec<sm::Node>) -> BoxNode {
    let mut boxed = element("box", "div", children);
    boxed.style.extend([
        declaration(P::FontSize, px(10.0)),
        declaration(P::LineHeight, px(40.0)),
        declaration(P::TextBoxTrim, keyword("both")),
    ]);
    if let Some(display) = display {
        boxed.style.push(declaration(P::Display, keyword(display)));
    }
    let mut measurer = MetricMeasurer(DeterministicTextMeasurer::default());
    let tree = layout_test_tree_with_measurer(
        element("root", "div", vec![sm::Node::Element(boxed)]),
        &mut measurer,
    );
    box_by_id(&tree, "box").clone()
}

#[test]
fn a_flex_container_of_text_is_not_trimmed() {
    let block = trimmed(None, vec![text("t", "Save")]);
    assert!(block.height < 40.0, "{block:?}");
    let flex = trimmed(Some("flex"), vec![text("t", "Save")]);
    assert!((flex.height - 40.0).abs() < 0.01, "{flex:?}");
}

#[test]
fn trimming_through_block_children_is_reported() {
    let section = trimmed(
        None,
        vec![sm::Node::Element(element(
            "p",
            "p",
            vec![text("t", "Body")],
        ))],
    );
    assert!(
        section
            .unresolved
            .iter()
            .any(|reason| reason.starts_with("textBoxTrim:")),
        "{section:?}"
    );
}

#[test]
fn the_end_trim_shortens_the_block_but_keeps_the_line_for_its_contents() {
    let mut badge = element("badge", "span", Vec::new());
    badge.style.extend([
        declaration(P::Display, keyword("inline-block")),
        declaration(P::Width, px(20.0)),
        declaration(P::Height, px(20.0)),
    ]);
    let mut title = element(
        "title",
        "h2",
        vec![text("t", "Title "), sm::Node::Element(badge.clone())],
    );
    title.style.extend([
        declaration(P::FontSize, px(20.0)),
        declaration(P::LineHeight, px(40.0)),
    ]);
    let mut trimmed_title = title.clone();
    trimmed_title.id = "trimmed".to_owned();
    trimmed_title
        .style
        .push(declaration(P::TextBoxTrim, keyword("end")));
    if let Some(sm::Node::Element(badge)) = trimmed_title.children.get_mut(1) {
        badge.id = "trimmed-badge".to_owned();
    }
    let mut measurer = MetricMeasurer(DeterministicTextMeasurer::default());
    let tree = layout_test_tree_with_measurer(
        element(
            "root",
            "div",
            vec![sm::Node::Element(title), sm::Node::Element(trimmed_title)],
        ),
        &mut measurer,
    );
    let (plain, cut) = (box_by_id(&tree, "title"), box_by_id(&tree, "trimmed"));
    assert!(cut.height < plain.height, "{cut:?}");
    let offset = |badge: &str, block: &BoxNode| box_by_id(&tree, badge).y - block.y;
    assert!(
        (offset("badge", plain) - offset("trimmed-badge", cut)).abs() < 0.01,
        "the badge keeps its place in the line"
    );
}

/// The height of a 3-line block whose content starts with `first`.
fn spaced_height(first: sm::Node, spacing: Option<f64>, list_item: bool) -> f64 {
    let mut block = element("block", "div", vec![first, text("rest", " bb cc")]);
    block.style.extend([
        declaration(P::Width, px(20.0)),
        declaration(P::FontSize, px(10.0)),
    ]);
    if list_item {
        block.style.extend([
            declaration(P::Display, keyword("list-item")),
            declaration(P::ListStyleType, keyword("disc")),
            declaration(P::MarginStart, px(40.0)),
        ]);
    }
    if let Some(spacing) = spacing {
        block.style.push(declaration(P::LineSpacing, px(spacing)));
    }
    let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(block)]));
    let block = box_by_id(&tree, "block");
    assert_eq!(
        block.text_lines.iter().map(|line| line.line).max(),
        Some(2),
        "{block:?}"
    );
    block.height
}

#[test]
fn line_spacing_belongs_to_the_block_whatever_its_first_content() {
    let span = || sm::Node::Element(element("span", "span", vec![text("t", "aa")]));
    let words = || text("t", "aa");
    for (first, list_item) in [(span as fn() -> sm::Node, false), (words, true)] {
        let plain = spaced_height(first(), None, list_item);
        let spaced = spaced_height(first(), Some(5.0), list_item);
        assert!(
            (spaced - plain - 10.0).abs() < 0.01,
            "{plain} {spaced} {list_item}"
        );
    }
}

#[test]
fn a_list_marker_follows_the_items_leading_distribution() {
    let item = |marked: bool| {
        let mut li = marked_li("item", vec![text("item-text", "alpha")], false, "1. ");
        let mut marker = list_marker(false, "1. ", 20.0);
        if let sm::ListMarkerFont::Resolved(font) = &mut marker.font {
            font.line_height = px(40.0);
        }
        li.marker = marked.then(|| Box::new(marker));
        li.style.extend([
            declaration(P::FontSize, px(20.0)),
            declaration(P::LineHeight, px(40.0)),
            declaration(
                P::LeadingDistribution,
                sm::StyleValue::Number { value: 0.0 },
            ),
        ]);
        let mut measurer = MetricMeasurer(DeterministicTextMeasurer::default());
        let tree = layout_test_tree_with_measurer(
            element("root", "div", vec![sm::Node::Element(li)]),
            &mut measurer,
        );
        let item = box_by_id(&tree, "item");
        (item.height, first_line_baseline(item))
    };
    // The line keeps its 40px height, with the 16px ascent at the top.
    assert_eq!(item(false), (40.0, 16.0));
    assert_eq!(item(true), item(false));
}

#[test]
fn a_replaced_box_strut_follows_the_leading_distribution() {
    let mut image = element("image", "img", Vec::new());
    image.style.extend([
        declaration(P::Width, px(10.0)),
        declaration(P::Height, px(10.0)),
    ]);
    let mut block = element(
        "block",
        "div",
        vec![text("t", "a "), sm::Node::Element(image)],
    );
    block.style.extend([
        declaration(P::FontSize, px(20.0)),
        declaration(P::LineHeight, px(40.0)),
        declaration(
            P::LeadingDistribution,
            sm::StyleValue::Number { value: 0.0 },
        ),
    ]);
    let mut measurer = MetricMeasurer(DeterministicTextMeasurer::default());
    let tree = layout_test_tree_with_measurer(
        element("root", "div", vec![sm::Node::Element(block)]),
        &mut measurer,
    );
    let block = box_by_id(&tree, "block");
    assert!((block.height - 40.0).abs() < 0.01, "{block:?}");
}

#[test]
fn pretty_and_balanced_lines_keep_the_hyphen_of_a_soft_hyphen_break() {
    for strategy in ["pretty", "balance"] {
        let rules = [
            (P::LineBreakStrategy, keyword(strategy)),
            (P::LineHeight, px(12.0)),
        ];
        assert_eq!(
            lines_of("aaaa\u{ad}bbbb", 40.0, &rules),
            ["aaaa\u{2010}", "bbbb"],
            "{strategy}"
        );
        let lines = lines_of("cc aaaa\u{ad}bbbb dd", 40.0, &rules);
        assert!(
            lines.iter().any(|line| line.ends_with('\u{2010}')),
            "{strategy}: {lines:?}"
        );
    }
}

#[test]
fn an_inline_block_breaks_after_a_hyphen_at_its_min_content_width() {
    for (value, expected) in [("aaaa-bbbb", 26.0), ("aaaa\u{ad}bbbb", 30.8)] {
        let mut chip = element("chip", "span", vec![text("t", value)]);
        chip.style
            .push(declaration(P::Display, keyword("inline-block")));
        let mut root = element("root", "div", vec![sm::Node::Element(chip)]);
        root.style.extend([
            declaration(P::Width, px(10.0)),
            declaration(P::FontSize, px(10.0)),
        ]);
        let tree = layout_test_tree(root);
        let chip = box_by_id(&tree, "chip");
        // "aaaa-" is 26px, "aaaa" and a hyphen 30.8px.
        assert!((chip.width - expected).abs() < 0.01, "{value:?}: {chip:?}");
    }
}

#[test]
fn emphasis_marks_grow_a_line_whose_leading_cannot_hold_them() {
    // 20px text with a 16px ascent and 4px descent: the marks need 26px over the
    // baseline, or 14px under it.
    let layout = |line_height: f64, position: &str| {
        let mut root = sized_text_root("root", "aa", 100.0);
        root.style.extend([
            declaration(P::FontSize, px(20.0)),
            declaration(P::LineHeight, px(line_height)),
            declaration(P::TextEmphasisMark, keyword("filled dot")),
            declaration(P::TextEmphasisPosition, keyword(position)),
        ]);
        let mut measurer = MetricMeasurer(DeterministicTextMeasurer::default());
        let tree = layout_test_tree_with_measurer(root, &mut measurer);
        let node = box_by_id(&tree, "root");
        (node.height, node.text_lines[0].baseline)
    };
    assert_eq!(layout(30.0, "over right"), (35.0, 26.0));
    assert_eq!(layout(30.0, "under right"), (35.0, 21.0));
    assert_eq!(layout(40.0, "over right"), (40.0, 26.0));
    assert_eq!(layout(40.0, "under right"), (40.0, 26.0));
}

#[test]
fn truncation_at_the_start_or_middle_keeps_the_end_or_both_ends() {
    // 16px ASCII glyphs are 8.32px and the ellipsis 16px, so 34px of a 50px line stay.
    let shown = |position: &str| {
        let mut node = inline_truncation_case("t", vec![text("tt", "abcdefgh")], "ellipsis");
        node.style
            .push(declaration(P::TruncationPosition, keyword(position)));
        let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(node)]));
        let node = box_by_id(&tree, "t");
        assert!(node.unresolved.is_empty(), "{node:#?}");
        let mut parts: Vec<_> = node
            .text_lines
            .iter()
            .map(|part| (part.x, part.text.clone()))
            .collect();
        parts.sort_by(|a, b| a.0.total_cmp(&b.0));
        parts.into_iter().map(|(_, text)| text).collect::<Vec<_>>()
    };
    assert_eq!(shown("start"), ["…", "efgh"]);
    assert_eq!(shown("middle"), ["ab", "…", "gh"]);
    assert_eq!(shown("end"), ["abcd", "…"]);
}

#[test]
fn start_truncation_of_mixed_runs_is_reported() {
    let bold = sm::Node::Element(element("b", "b", vec![text("bt", "efgh")]));
    let mut node = inline_truncation_case("t", vec![text("tt", "abcd"), bold], "ellipsis");
    node.style
        .push(declaration(P::TruncationPosition, keyword("start")));
    let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(node)]));
    let node = box_by_id(&tree, "t");
    assert!(
        node.unresolved
            .iter()
            .any(|reason| reason.starts_with("truncationPosition:")),
        "{node:#?}"
    );
}

fn inline_block_line(chip_styles: &[(P, sm::StyleValue)], content: &str) -> (BoxNode, BoxNode) {
    let mut chip = element("chip", "span", vec![text("t", content)]);
    chip.style.extend([
        declaration(P::Display, keyword("inline-block")),
        declaration(P::Width, px(20.0)),
    ]);
    chip.style.extend(
        chip_styles
            .iter()
            .map(|(property, value)| declaration(*property, value.clone())),
    );
    let mut root = element(
        "root",
        "div",
        vec![text("x", "x "), sm::Node::Element(chip)],
    );
    root.style.extend([
        declaration(P::Width, px(200.0)),
        declaration(P::FontSize, px(10.0)),
        declaration(P::LineHeight, px(10.0)),
    ]);
    let mut measurer = MetricMeasurer(DeterministicTextMeasurer::default());
    let tree = layout_test_tree_with_measurer(root, &mut measurer);
    (
        box_by_id(&tree, "root").clone(),
        box_by_id(&tree, "chip").clone(),
    )
}

#[test]
fn a_wrapped_inline_block_aligns_its_last_line_unless_it_asks_for_the_first() {
    // Three 10px lines with an 8px ascent: the last baseline is 28px below the box top.
    let outer_baseline = |styles: &[(P, sm::StyleValue)]| {
        let (root, chip) = inline_block_line(styles, "aa bb cc");
        assert_eq!(chip.text_lines.len(), 3, "{chip:#?}");
        (root.text_lines[0].baseline, chip.y, root.height)
    };
    assert_eq!(outer_baseline(&[]), (28.0, 0.0, 30.0));
    assert_eq!(
        outer_baseline(&[(P::BaselineSource, keyword("last"))]),
        (28.0, 0.0, 30.0)
    );
    // The first line sits on the outer baseline and the box hangs 22px below it.
    assert_eq!(
        outer_baseline(&[(P::BaselineSource, keyword("first"))]),
        (8.0, 0.0, 30.0)
    );
}

#[test]
fn an_inline_block_scroll_container_aligns_its_margin_edge_only_by_default() {
    let hidden = (P::OverflowY, keyword("hidden"));
    let (root, chip) = inline_block_line(std::slice::from_ref(&hidden), "aa bb cc");
    // The bottom margin edge (30px) sits on the outer baseline.
    assert_eq!(
        (root.text_lines[0].baseline, chip.y),
        (30.0, 0.0),
        "{root:#?}"
    );
    let (root, _) = inline_block_line(&[hidden, (P::BaselineSource, keyword("last"))], "aa bb cc");
    assert_eq!(root.text_lines[0].baseline, 28.0);
}

#[test]
fn baseline_source_on_an_inline_flex_box_is_reported() {
    let (_, chip) = inline_block_line(
        &[
            (P::Display, keyword("inline-flex")),
            (P::BaselineSource, keyword("first")),
        ],
        "aa",
    );
    assert!(
        chip.unresolved
            .iter()
            .any(|reason| reason.starts_with("baselineSource:")),
        "{chip:#?}"
    );
}

fn baseline_offset_box(styles: &[(P, sm::StyleValue)]) -> BoxNode {
    let mut root = sized_text_root("root", "aa", 100.0);
    root.style.extend([
        declaration(P::FontSize, px(10.0)),
        declaration(P::LineHeight, px(10.0)),
    ]);
    root.style.extend(
        styles
            .iter()
            .map(|(property, value)| declaration(*property, value.clone())),
    );
    let mut measurer = MetricMeasurer(DeterministicTextMeasurer::default());
    box_by_id(&layout_test_tree_with_measurer(root, &mut measurer), "root").clone()
}

#[test]
fn baseline_offsets_replace_the_padding_that_keeps_the_baselines_at_their_distance() {
    // A 10px line with its baseline 8px below its top.
    let plain = baseline_offset_box(&[(P::PaddingTop, px(4.0))]);
    assert_eq!(
        (plain.height, plain.text_lines[0].baseline - plain.y),
        (14.0, 12.0)
    );
    let node = baseline_offset_box(&[
        (P::PaddingTop, px(4.0)),
        (P::FirstBaselineOffset, px(20.0)),
        (P::LastBaselineOffset, px(6.0)),
    ]);
    assert!(node.unresolved.is_empty(), "{node:#?}");
    // 20px down to the baseline, then 2px of the line and 4px more below it.
    assert_eq!(node.text_lines[0].baseline - node.y, 20.0);
    assert_eq!(node.height, 26.0);
    // A distance shorter than the line's own ascent leaves no padding at all.
    let node = baseline_offset_box(&[(P::PaddingTop, px(4.0)), (P::FirstBaselineOffset, px(5.0))]);
    assert_eq!(
        (node.text_lines[0].baseline - node.y, node.height),
        (8.0, 10.0)
    );
}

#[test]
fn a_baseline_offset_over_a_percentage_padding_is_reported() {
    let node = baseline_offset_box(&[
        (
            P::PaddingTop,
            sm::StyleValue::Length {
                value: 10.0,
                unit: sm::LengthUnit::Percent,
            },
        ),
        (P::FirstBaselineOffset, px(20.0)),
    ]);
    assert!(
        node.unresolved
            .iter()
            .any(|reason| reason.starts_with("firstBaselineOffset:")),
        "{node:#?}"
    );
}

fn visual_runs(root: sm::Element) -> (Vec<String>, BoxNode) {
    let tree = layout_test_tree(root);
    let node = box_by_id(&tree, "root").clone();
    let mut parts: Vec<_> = node
        .text_lines
        .iter()
        .filter(|part| part.line == 0 && !part.text.trim().is_empty())
        .map(|part| (part.x, part.text.trim().to_owned()))
        .collect();
    parts.sort_by(|a, b| a.0.total_cmp(&b.0));
    (parts.into_iter().map(|(_, text)| text).collect(), node)
}

#[test]
fn right_to_left_words_take_their_visual_order_in_a_left_to_right_line() {
    let (runs, node) = visual_runs(sized_text_root("root", "one שלום עולם two", 400.0));
    assert_eq!(runs, ["one", "עולם", "שלום", "two"], "{node:#?}");
    assert!(node.unresolved.is_empty(), "{:?}", node.unresolved);
}

#[test]
fn a_right_to_left_paragraph_reverses_its_runs_and_keeps_numbers_and_latin_forward() {
    // UAX #9 W7 makes the number after the Latin words left-to-right too, so one run
    // holds them.
    let mut root = sized_text_root("root", "مرحبا abc def 123 سلام", 400.0);
    root.style
        .push(declaration(P::WritingDirection, keyword("rtl")));
    let (runs, _) = visual_runs(root);
    assert_eq!(runs, ["سلام", "abc def 123", "مرحبا"]);
}

#[test]
fn an_isolated_inline_box_keeps_its_content_together() {
    // Without isolation the Hebrew of the span and the text after it would form one run.
    let mut span = element("s", "span", vec![text("st", "אבג")]);
    span.style
        .push(declaration(P::BidiMode, keyword("isolate")));
    let mut root = element(
        "root",
        "div",
        vec![text("a", "x "), sm::Node::Element(span), text("b", " דה y")],
    );
    root.style.push(declaration(P::Width, px(400.0)));
    let (runs, _) = visual_runs(root);
    assert_eq!(runs, ["x", "אבג", "דה", "y"]);
}

#[test]
fn text_overridden_against_its_direction_is_reported() {
    let mut root = sized_text_root("root", "abc", 400.0);
    root.style.extend([
        declaration(P::WritingDirection, keyword("rtl")),
        declaration(P::BidiMode, keyword("bidi-override")),
    ]);
    let (_, node) = visual_runs(root);
    assert!(
        node.unresolved
            .iter()
            .any(|reason| reason.starts_with("bidiMode:")),
        "{node:#?}"
    );
}

fn out_of_flow_after_text(
    abs_styles: &[(P, sm::StyleValue)],
    root_styles: &[(P, sm::StyleValue)],
) -> (BoxNode, BoxNode) {
    let mut abs = element("abs", "span", vec![text("at", "Z")]);
    abs.style
        .push(declaration(P::Position, keyword("absolute")));
    abs.style.extend(
        abs_styles
            .iter()
            .map(|(property, value)| declaration(*property, value.clone())),
    );
    let mut root = element(
        "root",
        "div",
        vec![
            text("a", "hello aaaa bbbb cccc dddd "),
            sm::Node::Element(abs),
            text("b", " world"),
        ],
    );
    root.style.extend([
        declaration(P::Width, px(100.0)),
        declaration(P::FontSize, px(10.0)),
        declaration(P::LineHeight, px(10.0)),
    ]);
    root.style.extend(
        root_styles
            .iter()
            .map(|(property, value)| declaration(*property, value.clone())),
    );
    let tree = layout_test_tree(root);
    (
        box_by_id(&tree, "root").clone(),
        box_by_id(&tree, "abs").clone(),
    )
}

#[test]
fn an_inline_out_of_flow_box_takes_its_place_in_the_laid_out_line() {
    let (root, abs) = out_of_flow_after_text(&[], &[]);
    // "dddd " ends the second line at 23.6px; the box starts there, at the line's top.
    let before = root
        .text_lines
        .iter()
        .find(|part| part.text == "dddd ")
        .expect("second line");
    assert_eq!((abs.x, abs.y), (before.x + before.width, 10.0), "{root:#?}");
    assert!(abs.unresolved.is_empty(), "{:?}", abs.unresolved);
    assert!(root.text_lines.iter().all(|part| !part.text.is_empty()));
    let (_, abs) =
        out_of_flow_after_text(&[(P::MarginStart, px(7.0)), (P::MarginTop, px(3.0))], &[]);
    assert_eq!((abs.x, abs.y), (23.6 + 7.0, 13.0));
}

#[test]
fn a_block_level_out_of_flow_box_starts_below_its_line() {
    let (_, abs) = out_of_flow_after_text(&[(P::Display, keyword("block"))], &[]);
    assert_eq!((abs.x, abs.y), (0.0, 20.0));
    assert!(abs.unresolved.is_empty(), "{:?}", abs.unresolved);
}

#[test]
fn an_inset_axis_keeps_its_inset_and_the_other_takes_the_line() {
    let (_, abs) = out_of_flow_after_text(&[(P::Left, px(5.0))], &[]);
    assert_eq!((abs.x, abs.y), (5.0, 10.0));
}

#[test]
fn an_out_of_flow_box_on_an_aligned_line_stays_reported() {
    let (_, abs) = out_of_flow_after_text(&[], &[(P::TextAlign, keyword("center"))]);
    assert!(
        abs.unresolved
            .iter()
            .any(|reason| reason.starts_with("left:")),
        "{abs:#?}"
    );
}
