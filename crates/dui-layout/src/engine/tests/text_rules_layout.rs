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
fn only_strict_line_breaking_keeps_small_kana_from_starting_a_line() {
    // Each glyph is 10px: three fit on a 30px line.
    let value = "あああぁ";
    assert_eq!(lines_of(value, 30.0, &[]), ["あああ", "ぁ"]);
    let strictness = |value| [(P::LineBreakStrictness, keyword(value))];
    assert_eq!(
        lines_of(value, 30.0, &strictness("normal")),
        ["あああ", "ぁ"]
    );
    assert_eq!(
        lines_of(value, 30.0, &strictness("strict")),
        ["ああ", "あぁ"]
    );
}

#[test]
fn a_line_starts_with_a_wave_dash_only_in_the_languages_chrome_does_it_in() {
    let first = |language: &str, strictness: &str| {
        let styles = [
            (P::ContentLanguage, keyword(language)),
            (P::LineBreakStrictness, keyword(strictness)),
        ];
        lines_of("漢漢漢〜漢", 30.0, &styles)[0].chars().count()
    };
    assert_eq!(first("\"zh\"", "auto"), 3);
    assert_eq!(first("\"ja\"", "auto"), 2);
    assert_eq!(first("\"ja\"", "normal"), 3);
    assert_eq!(first("\"ko\"", "normal"), 3);
    assert_eq!(first("\"en\"", "loose"), 2);
    assert_eq!(first("\"zh\"", "strict"), 2);
}

#[test]
fn words_that_need_a_dictionary_are_reported() {
    let tree = layout_test_tree(sized_text_root("root", "สวัสดีครับผม", 60.0));
    let node = box_by_id(&tree, "root");
    assert!(
        node.unresolved
            .iter()
            .any(|reason| reason.starts_with("wordBreak:")),
        "{node:#?}"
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
fn a_soft_hyphen_before_a_space_shows_its_hyphen_as_in_chrome() {
    assert_eq!(
        lines_of("aaaa\u{ad} bbbb", 40.0, &[]),
        ["aaaa\u{2010}", "bbbb"]
    );
    // "cccc aaaa" is 44.4px and fits at 50px, but not with the hyphen: the word moves down
    // and keeps its space.
    assert_eq!(
        lines_of("cccc aaaa\u{ad} bbbb", 50.0, &[]),
        ["cccc", "aaaa bbbb"]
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

/// CSS 2.1 §8.6, UAX #9: reordering splits a box into the pieces Chrome's client rects show,
/// and the text between them belongs to no piece.
#[test]
fn reordering_splits_an_inline_box_into_its_pieces_as_in_chrome() {
    // Chrome gives the first box two rects that touch, 179.83 to 222.14 and on to 254.39.
    let pages: [(&str, &[[f64; 4]]); 2] = [
        (
            "<div style='direction:rtl;width:300px;font-size:20px'>שלום <span id='s'>abc עולם</span> def</div>",
            &[[179.83, 1.0, 74.56, 22.0]],
        ),
        (
            "<div style='direction:rtl;width:300px;font-size:20px'>abc <span id='s'>def עולם</span> שלום</div>",
            &[[192.06, 1.0, 42.31, 22.0], [272.19, 1.0, 27.81, 22.0]],
        ),
    ];
    for (source, expected) in pages {
        let tree = page(source);
        let node = box_by_id(&tree, "s");
        let got: Vec<_> = node
            .inline_fragments
            .iter()
            .map(|part| [node.x + part.x, node.y + part.y, part.width, part.height])
            .collect();
        let same = got.len() == expected.len()
            && got
                .iter()
                .flatten()
                .zip(expected.iter().flatten())
                .all(|(a, b)| (a - b).abs() < 0.08);
        assert!(same, "{source}\n{got:?}, Chrome {expected:?}");
    }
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
fn middle_truncation_fits_the_tail_in_half_the_room_first() {
    // Android TextUtils.ellipsize, TruncateAt.MIDDLE: `right = len - breakText(len, false,
    // avail / 2); avail -= measure(right, len); left = breakText(right, true, avail)`
    // (android.googlesource.com/platform/frameworks/base/+/refs/heads/main/core/java/
    // android/text/TextUtils.java). In a 58px line 42px stay: the tail fits 2 glyphs
    // (16.64px) in 21px, and the head 3 glyphs in the 25.36px left.
    let mut node = inline_truncation_case("t", vec![text("tt", "abcdefgh")], "ellipsis");
    node.style[1] = declaration(P::Width, px(58.0));
    node.style
        .push(declaration(P::TruncationPosition, keyword("middle")));
    let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(node)]));
    let mut parts: Vec<_> = box_by_id(&tree, "t")
        .text_lines
        .iter()
        .map(|part| (part.x, part.text.clone()))
        .collect();
    parts.sort_by(|a, b| a.0.total_cmp(&b.0));
    let texts: Vec<_> = parts.into_iter().map(|(_, text)| text).collect();
    assert_eq!(texts, ["abc", "…", "gh"]);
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
fn overridden_text_is_split_into_pieces_the_painter_can_reverse() {
    let overridden = |value: &str, direction: &str| {
        let mut root = sized_text_root("root", value, 400.0);
        root.style.extend([
            declaration(P::WritingDirection, keyword(direction)),
            declaration(P::BidiMode, keyword("bidi-override")),
        ]);
        visual_runs(root)
    };
    // Chrome shows "03:21": every piece is marked right-to-left and drawn reversed.
    let (runs, node) = overridden("12:30", "rtl");
    assert_eq!(runs, ["30", ":", "12"]);
    assert!(node.text_lines.iter().all(|part| part.right_to_left));
    assert!(node.unresolved.is_empty(), "{:?}", node.unresolved);
    // Digits never share a piece with Hebrew letters, which the font system reverses.
    let (runs, _) = overridden("אב12", "rtl");
    assert_eq!(runs, ["12", "אב"]);
    // Hebrew letters set left to right are placed one by one.
    let (runs, node) = overridden("אבג", "ltr");
    assert_eq!(runs, ["א", "ב", "ג"]);
    assert!(node.unresolved.is_empty(), "{:?}", node.unresolved);
    // Arabic letters join, so they cannot be drawn apart.
    let (_, node) = overridden("سلام", "ltr");
    assert!(
        node.unresolved
            .iter()
            .any(|reason| reason.starts_with("bidiMode:")),
        "{node:#?}"
    );
}

#[test]
fn a_bracket_beside_left_to_right_text_is_a_right_to_left_piece() {
    let mut root = sized_text_root("root", "אב (abc) גד", 400.0);
    root.style
        .push(declaration(P::WritingDirection, keyword("rtl")));
    let (runs, node) = visual_runs(root);
    // Each bracket is drawn mirrored, so the screen shows "(abc)".
    assert_eq!(runs, ["גד", ")", "abc", "(", "אב"]);
    for part in &node.text_lines {
        assert_eq!(part.right_to_left, part.text != "abc", "{part:?}");
    }
}

#[test]
fn an_isolated_box_keeps_its_direction_after_a_forced_break() {
    let tree = page("<span style='direction:rtl;unicode-bidi:isolate'>abc!<br>abc!</span>");
    let mut parts: Vec<_> = box_by_id(&tree, "root").text_lines.iter().collect();
    parts.sort_by(|a, b| (a.line, a.x).partial_cmp(&(b.line, b.x)).expect("finite"));
    let shown: Vec<_> = parts.iter().map(|part| part.text.as_str()).collect();
    assert_eq!(shown, ["!", "abc", "!", "abc"]);
}

#[test]
fn an_ellipsis_cuts_a_right_to_left_word_at_its_end() {
    let shown = |direction: &str| {
        let tree = page(&format!(
            "<div id='a' style='direction:{direction};width:100px;overflow:hidden;\
             white-space:nowrap;text-overflow:ellipsis;font-size:20px'>שלום עולם שלום עולם</div>"
        ));
        let mut parts: Vec<_> = box_by_id(&tree, "a").text_lines.clone();
        parts.sort_by(|a, b| a.x.total_cmp(&b.x));
        parts
            .into_iter()
            .filter(|part| !part.text.trim().is_empty())
            .map(|part| (part.text, (part.x * 10.0).round() / 10.0))
            .collect::<Vec<_>>()
    };
    let part = |text: &str, x: f64| (text.to_owned(), x);
    // Chrome keeps the first three letters of the second word, at its right end.
    assert_eq!(
        shown("rtl"),
        [part("…", 9.6), part("עול", 29.6), part("שלום", 60.0)]
    );
    // In a left-to-right box the right side is cut: the last letters stay, on the left.
    assert_eq!(
        shown("ltr"),
        [part("עולם", 0.0), part("לום", 42.3), part("…", 68.5)]
    );
}

#[test]
fn a_clamped_line_ends_with_an_ellipsis_as_in_chrome() {
    // The second line of a 100px box in 20px Arial, from left to right.
    let shown = |styles: &str, content: &str| {
        let tree = page(&format!(
            "<div id='a' style='width:100px;font-size:20px;overflow:hidden;max-lines:2;\
             block-ellipsis:ellipsis;{styles}'>{content}</div>"
        ));
        let node = box_by_id(&tree, "a");
        assert_eq!(node.height, 48.0);
        let anchor = node.block_ellipsis.as_ref().expect("an ellipsis");
        let mut parts: Vec<_> = node
            .text_lines
            .iter()
            .filter(|part| part.line == 1)
            .collect();
        parts.sort_by(|a, b| a.x.total_cmp(&b.x));
        assert!(
            parts
                .iter()
                .any(|part| part.text == "…" && part.x == anchor.x)
        );
        parts
            .into_iter()
            .map(|part| (part.text.clone(), (part.x * 10.0).round() / 10.0))
            .collect::<Vec<_>>()
    };
    let part = |text: &str, x: f64| (text.to_owned(), x);
    let short = "aaa bbb ccc ddd eee ffff ggg";
    let long = "aaa bbb ccc dddd eee ffff ggg";
    assert_eq!(shown("", short), [part("ccc ddd", 0.0), part("…", 68.9)]);
    assert_eq!(shown("", long), [part("ccc ddd", 0.0), part("…", 68.9)]);
    // Aligned text stays where it is. The room is counted from its start.
    assert_eq!(
        shown("text-align:right", short),
        [part("ccc ddd", 31.1), part("…", 100.0)]
    );
    assert_eq!(
        shown("text-align:right", long),
        [part("ccc ddd", 20.0), part("…", 88.9)]
    );
    assert_eq!(
        shown("direction:rtl", "hello world hello world hello"),
        [part("…", 6.6), part("llo world", 26.6)]
    );
    assert_eq!(shown("", "aaa<br><br>bbb"), [part("…", 0.0)]);
}

#[test]
fn an_inside_marker_starts_a_right_to_left_line_at_the_right() {
    let mut item = element("item", "li", vec![text("copy", "hello")]);
    item.style.extend([
        declaration(P::Width, px(100.0)),
        declaration(P::FontSize, px(10.0)),
        declaration(P::WritingDirection, keyword("rtl")),
    ]);
    item.marker = Some(Box::new(list_marker(true, "1. ", 10.0)));
    let tree = layout_test_tree(item);
    let node = box_by_id(&tree, "item");
    let marker = &node.children[0];
    // The text is 26px wide and the marker 13.2px. Its number is on the right.
    assert!(
        (marker.x + marker.width - 100.0).abs() < 1e-6,
        "{marker:#?}"
    );
    assert!((node.text_lines[0].x + 26.0 - marker.x).abs() < 1e-6);
    let number = marker
        .text_lines
        .iter()
        .max_by(|a, b| a.x.total_cmp(&b.x))
        .expect("the marker text");
    assert_eq!(number.text, "1");
}

#[test]
fn the_end_trim_belongs_to_the_last_line_a_clamp_shows() {
    // Chrome: 54.33px. The first line loses 12.67px and the second 13px.
    let tree = page(
        "<div id='a' style='font-size:20px;line-height:40px;text-box-trim:trim-both;\
         text-box-edge:cap alphabetic;max-lines:2;overflow:hidden'>a<br>b<br>c<br>d</div>",
    );
    let height = box_by_id(&tree, "a").height;
    assert!((height - 54.33).abs() < 0.02, "{height}");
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
fn an_out_of_flow_box_moves_with_an_aligned_line() {
    let (root, abs) = out_of_flow_after_text(&[], &[(P::TextAlign, keyword("center"))]);
    let before = root
        .text_lines
        .iter()
        .find(|part| part.text == "dddd ")
        .expect("second line");
    assert_eq!((abs.x, abs.y), (before.x + before.width, 10.0), "{root:#?}");
    assert!(abs.unresolved.is_empty(), "{:?}", abs.unresolved);
}

/// Arial's advances in 1/2048 em, from its `hmtx` table, and its vertical metrics as Chrome
/// uses them. The values the tests below expect were measured in Chrome with this font.
struct Arial;

/// The advances of U+0020 to U+007E.
const ARIAL_ASCII: [u16; 95] = [
    569, 569, 727, 1139, 1139, 1821, 1366, 391, 682, 682, 797, 1196, 569, 682, 569, 569, 1139,
    1139, 1139, 1139, 1139, 1139, 1139, 1139, 1139, 1139, 569, 569, 1196, 1196, 1196, 1139, 2079,
    1366, 1366, 1479, 1479, 1366, 1251, 1593, 1479, 569, 1024, 1366, 1139, 1706, 1479, 1593, 1366,
    1593, 1479, 1366, 1251, 1479, 1366, 1933, 1366, 1366, 1251, 569, 569, 569, 961, 1139, 682,
    1139, 1139, 1024, 1139, 1139, 569, 1139, 1139, 455, 455, 1024, 455, 1706, 1139, 1139, 1139,
    1139, 682, 1024, 569, 1139, 1024, 1479, 1024, 1024, 1024, 684, 532, 684, 1196,
];

impl TextMeasurer for Arial {
    fn measure(&mut self, text: &str, style: &TextStyle, _: Option<f64>) -> TextMeasure {
        let units = |ch: char| match ch {
            ' '..='~' => ARIAL_ASCII[ch as usize - 32],
            'ש' => 1422,
            'ל' => 948,
            'ו' => 505,
            'ם' => 1226,
            'ע' => 1084,
            '\u{2010}' => 682,
            _ => 2048,
        };
        let size = style.font.size;
        // The bold face is wider; no test depends on by how much.
        let advances: f64 = text.chars().map(|ch| f64::from(units(ch))).sum();
        // The one kerning pair the tests use.
        let pairs = text.matches("A ").count() + text.matches(" A").count();
        let width = (advances - 113.0 * pairs as f64) * size / 2048.0;
        let (ascent, descent) = ((size * 0.905273).round(), (size * 0.211914).round());
        TextMeasure {
            width,
            height: ascent + descent,
            ascent,
        }
    }

    fn first_available_font_metrics(&mut self, style: &TextStyle) -> Option<(f64, f64)> {
        Some((style.font.size * 0.905273, style.font.size * 0.211914))
    }

    fn font_metrics(&mut self, style: &TextStyle) -> FontMetrics {
        FontMetrics {
            cap_height: Some(style.font.size * 0.716309),
            x_height: Some(style.font.size * 0.519043),
            ..FontMetrics::default()
        }
    }
}

/// The model properties of one CSS declaration, for the names the tests use.
fn css(name: &str, value: &str) -> Vec<sm::StyleDeclaration> {
    let names: &[&str] = match name {
        "margin-left" => &["marginStart"],
        "margin-right" => &["marginEnd"],
        "padding-left" => &["paddingStart"],
        "padding-right" => &["paddingEnd"],
        "direction" => &["writingDirection"],
        "flex-direction" => &["direction"],
        "unicode-bidi" => &["bidiMode"],
        "contain" => &["containment"],
        "overflow" => &["overflowX", "overflowY"],
        "text-emphasis-style" => &["textEmphasisMark"],
        "text-overflow" => &["inlineTruncation"],
        _ => &[],
    };
    let camel = name
        .split('-')
        .enumerate()
        .fold(String::new(), |out, (at, part)| {
            let (first, rest) = part.split_at(usize::from(at > 0));
            out + &first.to_uppercase() + rest
        });
    let own = [camel.as_str()];
    let names = match name {
        "border-width" | "font" => &[],
        _ if names.is_empty() => &own[..],
        _ => names,
    };
    let value = value.strip_prefix("trim-").unwrap_or(value);
    let number = |unit: &str| value.strip_suffix(unit)?.parse::<f64>().ok();
    let parsed = if value == "0" {
        px(0.0)
    } else if let Some(value) = number("px") {
        px(value)
    } else if let Some(value) = number("%") {
        length(value, sm::LengthUnit::Percent)
    } else if let Some(value) = number("") {
        sm::StyleValue::Number { value }
    } else {
        keyword(value)
    };
    names
        .iter()
        .map(|name| {
            let property = serde_json::from_value(serde_json::json!(name)).expect(name);
            declaration(property, parsed.clone())
        })
        .collect()
}

/// The model of a small piece of HTML with single-quoted `id` and `style` attributes.
fn html(source: &mut &str, count: &mut usize) -> Vec<sm::Node> {
    let mut nodes = Vec::new();
    while !source.is_empty() {
        *count += 1;
        let own = format!("n{count}");
        let end = source.find('<').unwrap_or(source.len());
        let (value, rest) = source.split_at(end);
        *source = rest;
        if !value.is_empty() {
            nodes.push(text(&own, value));
            continue;
        }
        let (tag, rest) = source[1..].split_once('>').expect("a closed tag");
        *source = rest;
        if tag.starts_with('/') {
            break;
        }
        let attribute = |name: &str| {
            let (_, value) = tag.split_once(&format!(" {name}='"))?;
            Some(value.split_once('\'').expect("a closed attribute").0)
        };
        let name = tag.split(' ').next().expect("a tag name");
        let children = match name {
            "br" | "wbr" | "img" => Vec::new(),
            _ => html(source, count),
        };
        let mut node = element(attribute("id").unwrap_or(&own), name, children);
        for (name, value) in attribute("style")
            .into_iter()
            .flat_map(|style| style.split(';'))
            .filter_map(|declaration| declaration.split_once(':'))
        {
            node.style.extend(css(name, value));
        }
        nodes.push(sm::Node::Element(node));
    }
    nodes
}

/// The layout of `source` in a 600px block with `font: 16px/24px Arial`.
fn page(source: &str) -> BoxTree {
    let mut root = element("root", "div", html(&mut &*source, &mut 0));
    for (name, value) in [
        ("width", "600px"),
        ("font-size", "16px"),
        ("line-height", "24px"),
        ("position", "relative"),
        ("display", "flow-root"),
    ] {
        root.style.extend(css(name, value));
    }
    layout_test_tree_with_measurer(root, &mut Arial)
}

type ChromeBoxes<'a> = &'a [(&'a str, &'a [(&'a str, [f64; 4])])];

/// Every named box has the x, y, width and height Chrome gives it, and no reason.
fn same_as_chrome(pages: ChromeBoxes<'_>) {
    for (source, boxes) in pages {
        let tree = page(source);
        for (id, expected) in *boxes {
            let node = box_by_id(&tree, id);
            let got = [node.x, node.y, node.width, node.height];
            // Chrome rounds advances to 1/64px, once for each piece of a line.
            let same = got.iter().zip(expected).all(|(a, b)| (a - b).abs() < 0.08);
            assert!(same, "{source}\n{id}: {got:?}, Chrome {expected:?}");
            assert!(
                node.unresolved.is_empty(),
                "{source}\n{:?}",
                node.unresolved
            );
        }
    }
}

/// CSS 2.1 §10.8: the line box, its boxes and what is aligned inside them.
#[test]
fn vertical_align_places_boxes_and_grows_the_line_as_in_chrome() {
    same_as_chrome(&[
        (
            "A<span id='s' style='vertical-align:sub;font-size:12px;line-height:14px'>b</span>",
            &[
                ("root", [0.0, 0.0, 600.0, 24.19]),
                ("s", [10.67, 10.19, 6.69, 14.0]),
            ],
        ),
        (
            "A<span id='s' style='vertical-align:super;font-size:12px;line-height:14px'>b</span>",
            &[
                ("root", [0.0, 0.0, 600.0, 24.33]),
                ("s", [10.67, 0.0, 6.69, 14.0]),
            ],
        ),
        (
            "A<span id='s' style='vertical-align:middle;font-size:12px;line-height:14px'>b<span id='t' style='font-size:40px;line-height:40px'>C</span></span>",
            &[
                ("root", [0.0, 0.0, 600.0, 40.0]),
                ("s", [10.67, 23.0, 35.58, 14.0]),
                ("t", [17.36, -2.0, 28.89, 44.0]),
            ],
        ),
        (
            "A<img id='s' style='vertical-align:middle;width:10px;height:40px;margin-top:3px;margin-bottom:6px'>",
            &[
                ("root", [0.0, 0.0, 600.0, 49.0]),
                ("s", [10.67, 3.0, 10.0, 40.0]),
            ],
        ),
        (
            "A<span id='s' style='vertical-align:text-top;font-size:12px;line-height:14px'>b<span id='t' style='font-size:40px;line-height:40px'>C</span></span>",
            &[
                ("root", [0.0, 0.0, 600.0, 43.0]),
                ("s", [10.67, 26.0, 35.58, 14.0]),
                ("t", [17.36, 1.0, 28.89, 44.0]),
            ],
        ),
        (
            "A<span id='s' style='vertical-align:text-bottom;display:inline-block;width:10px;height:40px;margin-bottom:5px'></span>",
            &[
                ("root", [0.0, 0.0, 600.0, 49.0]),
                ("s", [10.67, 0.0, 10.0, 40.0]),
            ],
        ),
        (
            "A<span id='s' style='vertical-align:top;display:inline-block;width:10px;height:40px'></span><span id='t' style='vertical-align:bottom;display:inline-block;width:10px;height:60px'></span>",
            &[
                ("root", [0.0, 0.0, 600.0, 60.0]),
                ("s", [10.67, 0.0, 10.0, 40.0]),
                ("t", [20.67, 0.0, 10.0, 60.0]),
            ],
        ),
        (
            "A<span id='s' style='line-height:50px'>e<span id='t' style='vertical-align:top;font-size:12px;line-height:14px'>b<span id='u' style='vertical-align:super;font-size:10px'>C</span></span></span>",
            &[
                ("root", [0.0, 0.0, 600.0, 50.0]),
                ("s", [10.67, 16.0, 22.83, 17.0]),
                ("t", [19.58, 4.0, 13.92, 14.0]),
                ("u", [26.27, 1.0, 7.23, 11.0]),
            ],
        ),
        (
            "A<span id='s' style='vertical-align:50%;font-size:12px;line-height:14px'>b</span>",
            &[
                ("root", [0.0, 0.0, 600.0, 25.0]),
                ("s", [10.67, 0.0, 6.69, 14.0]),
            ],
        ),
        (
            "A<span id='s' style='vertical-align:-5px'>b</span>",
            &[
                ("root", [0.0, 0.0, 600.0, 29.0]),
                ("s", [10.67, 8.0, 8.91, 17.0]),
            ],
        ),
        (
            "A<span id='s' style='vertical-align:super'>b<span id='t' style='vertical-align:super'>c</span></span>",
            &[
                ("root", [0.0, 0.0, 600.0, 36.66]),
                ("s", [10.67, 9.33, 16.91, 17.0]),
                ("t", [19.58, 3.0, 8.0, 17.0]),
            ],
        ),
        (
            "<span style='line-height:50px'><span id='s' style='line-height:10px'>b</span></span>",
            &[
                ("root", [0.0, 0.0, 600.0, 50.0]),
                ("s", [0.0, 16.0, 8.91, 17.0]),
            ],
        ),
    ]);
}

/// The box `x` shows the baseline of the line: 17px below its own top at y = 3.
#[test]
fn atomic_boxes_stand_on_their_baseline_as_in_chrome() {
    same_as_chrome(&[
        (
            "<span id='x'>x</span> <span id='a' style='display:inline-block;width:40px;height:40px'><img style='width:16px;height:16px'></span>",
            &[
                ("root", [0.0, 0.0, 600.0, 40.0]),
                ("x", [0.0, 3.0, 8.0, 17.0]),
                ("a", [12.45, 0.0, 40.0, 40.0]),
            ],
        ),
        (
            "<span id='x'>x</span> <span id='a' style='display:inline-block;width:60px'><span style='display:inline-block;width:50px'>a</span> <span style='display:inline-block;width:50px'>b</span> <span style='display:inline-block;width:50px'>c</span></span>",
            &[
                ("root", [0.0, 0.0, 600.0, 72.0]),
                ("x", [0.0, 51.0, 8.0, 17.0]),
                ("a", [12.45, 0.0, 60.0, 72.0]),
            ],
        ),
        (
            "<span id='x'>x</span> <span id='a' style='display:inline-block;padding-bottom:10px'><div style='overflow:hidden'>aaa</div></span>",
            &[
                ("root", [0.0, 0.0, 600.0, 34.0]),
                ("x", [0.0, 10.0, 8.0, 17.0]),
                ("a", [12.45, 0.0, 26.7, 34.0]),
            ],
        ),
        (
            "<span id='x'>x</span> <span id='a' style='display:inline-block'><div style='display:flex'><div>a</div><div>b<br>c</div></div></span>",
            &[
                ("root", [0.0, 0.0, 600.0, 48.0]),
                ("x", [0.0, 3.0, 8.0, 17.0]),
                ("a", [12.45, 0.0, 17.81, 48.0]),
            ],
        ),
        (
            "<span id='x'>x</span> <span id='a' style='display:inline-block;padding-bottom:10px'><div style='display:flex'><div style='width:20px;height:20px'></div></div></span>",
            &[
                ("root", [0.0, 0.0, 600.0, 30.0]),
                ("x", [0.0, 6.0, 8.0, 17.0]),
                ("a", [12.45, 0.0, 20.0, 30.0]),
            ],
        ),
        (
            "<span id='x'>x</span> <span id='a' style='display:inline-block;contain:layout'>aa</span>",
            &[
                ("root", [0.0, 0.0, 600.0, 31.0]),
                ("x", [0.0, 10.0, 8.0, 17.0]),
                ("a", [12.45, 0.0, 17.8, 24.0]),
            ],
        ),
        (
            "<span id='x'>x</span> <span id='a' style='display:inline-block'>aaa<br><span style='display:inline-block'>bbb</span></span>",
            &[
                ("root", [0.0, 0.0, 600.0, 48.0]),
                ("x", [0.0, 27.0, 8.0, 17.0]),
                ("a", [12.45, 0.0, 26.7, 48.0]),
            ],
        ),
        (
            "<span id='x'>x</span> <span id='a' style='display:inline-block'><br></span>",
            &[
                ("root", [0.0, 0.0, 600.0, 24.0]),
                ("x", [0.0, 3.0, 8.0, 17.0]),
                ("a", [12.45, 0.0, 0.0, 24.0]),
            ],
        ),
        (
            "<span id='x'>x</span> <span id='a' style='display:inline-block;height:20px;overflow:hidden'><span style='display:inline-block;font-size:60px;line-height:80px'>0</span></span>",
            &[
                ("root", [0.0, 0.0, 600.0, 27.0]),
                ("x", [0.0, 6.0, 8.0, 17.0]),
                ("a", [12.45, 0.0, 33.38, 20.0]),
            ],
        ),
        (
            "<span id='a' style='display:inline-block;width:40px;height:40px'></span>",
            &[
                ("root", [0.0, 0.0, 600.0, 47.0]),
                ("a", [0.0, 0.0, 40.0, 40.0]),
            ],
        ),
        (
            "<span id='x' style='font-size:10px;line-height:12px'>small</span>",
            &[
                ("root", [0.0, 0.0, 600.0, 24.0]),
                ("x", [0.0, 8.0, 23.34, 11.0]),
            ],
        ),
        (
            "<span id='x'>x</span> <span id='a' style='display:inline-flex;height:60px;align-items:start'><i>ab</i></span>",
            &[
                ("root", [0.0, 0.0, 600.0, 60.0]),
                ("x", [0.0, 3.0, 8.0, 17.0]),
                ("a", [12.45, 0.0, 17.8, 60.0]),
            ],
        ),
        (
            "<span id='x'>x</span> <span id='a' style='display:inline-flex;flex-direction:column'><i>ab</i><i>cd</i></span>",
            &[
                ("root", [0.0, 0.0, 600.0, 48.0]),
                ("x", [0.0, 3.0, 8.0, 17.0]),
                ("a", [12.45, 0.0, 17.8, 48.0]),
            ],
        ),
        (
            "<span id='x'>x</span> <span id='a' style='display:inline-flex;width:40px;height:40px'></span>",
            &[
                ("root", [0.0, 0.0, 600.0, 47.0]),
                ("x", [0.0, 26.0, 8.0, 17.0]),
                ("a", [12.45, 0.0, 40.0, 40.0]),
            ],
        ),
        (
            "<span id='x'>x</span> <button id='a' style='display:inline-block;padding-top:10px;padding-bottom:10px;padding-left:10px;padding-right:10px;border-width:0;overflow:hidden;font:inherit;width:40px;box-sizing:border-box'>aa</button>",
            &[
                ("root", [0.0, 0.0, 600.0, 44.0]),
                ("x", [0.0, 13.0, 8.0, 17.0]),
                ("a", [12.45, 0.0, 40.0, 44.0]),
            ],
        ),
    ]);
}

/// CSS 2.1 §10.3.7 and §10.6.4: the static position of a box met in or between lines.
#[test]
fn an_out_of_flow_box_keeps_its_place_as_in_chrome() {
    same_as_chrome(&[
        (
            "<div style='text-align:center;width:300px'>Menu<div id='a' style='position:absolute;left:0;width:30px;height:10px'></div></div>",
            &[
                ("root", [0.0, 0.0, 600.0, 24.0]),
                ("a", [0.0, 24.0, 30.0, 10.0]),
            ],
        ),
        (
            "<div style='width:100px'>hello wor<span id='a' style='position:absolute'>aaa bbb ccc</span></div>",
            &[
                ("root", [0.0, 0.0, 600.0, 24.0]),
                ("a", [64.03, 0.0, 86.28, 24.0]),
            ],
        ),
        (
            "<div>text<br><span id='a' style='position:absolute'>Z</span></div>",
            &[
                ("root", [0.0, 0.0, 600.0, 24.0]),
                ("a", [0.0, 24.0, 9.78, 24.0]),
            ],
        ),
        (
            "<div style='width:60px'>hello <span id='a' style='position:absolute'>Z</span> world</div>",
            &[
                ("root", [0.0, 0.0, 600.0, 48.0]),
                ("a", [33.81, 0.0, 9.78, 24.0]),
            ],
        ),
        (
            "<div style='text-align:center;width:300px'><span id='a' style='position:absolute'>Z</span>hello</div>",
            &[
                ("root", [0.0, 0.0, 600.0, 24.0]),
                ("a", [133.09, 0.0, 9.78, 24.0]),
            ],
        ),
        (
            "<div style='text-align:center;width:300px'><span id='a' style='position:absolute'>Z</span></div>",
            &[
                ("root", [0.0, 0.0, 600.0, 0.0]),
                ("a", [150.0, 0.0, 9.78, 24.0]),
            ],
        ),
        (
            "<div style='text-indent:50px;width:300px'><span id='a' style='position:absolute'>Z</span>hello</div>",
            &[
                ("root", [0.0, 0.0, 600.0, 24.0]),
                ("a", [50.0, 0.0, 59.78, 24.0]),
            ],
        ),
        (
            "<div style='direction:rtl;width:300px'>hello<span id='a' style='position:absolute'>Z</span></div>",
            &[
                ("root", [0.0, 0.0, 600.0, 24.0]),
                ("a", [256.41, 0.0, 9.78, 24.0]),
            ],
        ),
        (
            "<div style='direction:rtl;width:300px'><span id='a' style='position:absolute'>Z</span>hello</div>",
            &[
                ("root", [0.0, 0.0, 600.0, 24.0]),
                ("a", [290.22, 0.0, 9.78, 24.0]),
            ],
        ),
        (
            "<div>שלום<span id='a' style='position:absolute'>Z</span> עולם</div>",
            &[
                ("root", [0.0, 0.0, 600.0, 24.0]),
                ("a", [24.06, 0.0, 9.78, 24.0]),
            ],
        ),
    ]);
}

/// CSS Text 3 §5: breaks inside and beside `white-space: nowrap`, and the UAX #14 breaks
/// Chrome keeps or leaves out. The box height counts the lines.
#[test]
fn lines_break_where_chrome_breaks_them() {
    same_as_chrome(&[
        (
            "<div id='a' style='width:60px;font-size:20px'><span id='s' style='white-space:nowrap'>aaa bbb ccc</span></div>",
            &[
                ("root", [0.0, 0.0, 600.0, 24.0]),
                ("a", [0.0, 0.0, 60.0, 24.0]),
                ("s", [0.0, 1.0, 107.86, 22.0]),
            ],
        ),
        (
            "<div id='a' style='width:60px;font-size:20px'>aa <span id='s' style='white-space:nowrap'>bbb-ccc-ddd</span></div>",
            &[
                ("root", [0.0, 0.0, 600.0, 48.0]),
                ("a", [0.0, 0.0, 60.0, 48.0]),
                ("s", [0.0, 25.0, 110.06, 22.0]),
            ],
        ),
        (
            "<div id='a' style='width:min-content;font-size:20px'><span id='s' style='white-space:nowrap'>aaa bbb</span></div>",
            &[
                ("root", [0.0, 0.0, 600.0, 24.0]),
                ("a", [0.0, 0.0, 72.3, 24.0]),
                ("s", [0.0, 1.0, 72.3, 22.0]),
            ],
        ),
        (
            "<div id='a' style='width:60px'><span id='s' style='white-space:nowrap'>aaa-</span><span id='t'>bbbb</span></div>",
            &[
                ("root", [0.0, 0.0, 600.0, 48.0]),
                ("a", [0.0, 0.0, 60.0, 48.0]),
                ("s", [0.0, 3.0, 32.03, 17.0]),
                ("t", [0.0, 27.0, 35.59, 17.0]),
            ],
        ),
        (
            "<div id='a' style='width:0'>aa <i id='s' style='padding-left:5px;padding-right:5px'>bb </i><span id='t'>cc</span></div>",
            &[
                ("root", [0.0, 0.0, 600.0, 72.0]),
                ("a", [0.0, 0.0, 0.0, 72.0]),
                ("s", [0.0, 27.0, 27.8, 17.0]),
                ("t", [0.0, 51.0, 16.0, 17.0]),
            ],
        ),
        (
            "<div id='a' style='width:60px;font-size:20px'>word—word</div>",
            &[
                ("root", [0.0, 0.0, 600.0, 72.0]),
                ("a", [0.0, 0.0, 60.0, 72.0]),
            ],
        ),
        (
            "<div id='a' style='width:60px;font-size:20px'>aaaaa<wbr>bbbbbbb</div>",
            &[
                ("root", [0.0, 0.0, 600.0, 48.0]),
                ("a", [0.0, 0.0, 60.0, 48.0]),
            ],
        ),
        (
            "<div id='a' style='width:60px;font-size:20px'>aaaaa/bbbbbbb</div>",
            &[
                ("root", [0.0, 0.0, 600.0, 24.0]),
                ("a", [0.0, 0.0, 60.0, 24.0]),
            ],
        ),
        (
            "<div id='a' style='width:60px;font-size:20px'>what?bbbbbbb</div>",
            &[
                ("root", [0.0, 0.0, 600.0, 48.0]),
                ("a", [0.0, 0.0, 60.0, 48.0]),
            ],
        ),
    ]);
}

/// CSS Writing Modes 4 §2.4: the place of the text in lines with right-to-left text.
#[test]
fn right_to_left_lines_are_placed_as_in_chrome() {
    same_as_chrome(&[
        (
            "<div style='direction:rtl;white-space:pre-wrap;width:100px;font-size:20px'><span id='s'>שלום</span> עולם שלום עולם</div>",
            &[
                ("root", [0.0, 0.0, 600.0, 48.0]),
                ("s", [59.94, 1.0, 40.06, 22.0]),
            ],
        ),
        (
            "<div style='unicode-bidi:plaintext;width:300px;font-size:20px'><span id='s'>שלום</span></div>",
            &[
                ("root", [0.0, 0.0, 600.0, 24.0]),
                ("s", [259.94, 1.0, 40.06, 22.0]),
            ],
        ),
        (
            "<div style='direction:rtl;unicode-bidi:plaintext;width:300px;font-size:20px'><span id='s'>hello</span></div>",
            &[
                ("root", [0.0, 0.0, 600.0, 24.0]),
                ("s", [0.0, 1.0, 42.27, 22.0]),
            ],
        ),
        (
            "<div style='direction:rtl;overflow-wrap:break-word;width:100px;font-size:20px'>aaaaaaaaaaaaaaaaaa <span id='s'>שלום</span></div>",
            &[
                ("root", [0.0, 0.0, 600.0, 72.0]),
                ("s", [32.13, 49.0, 40.06, 22.0]),
            ],
        ),
        (
            "<div style='direction:rtl;width:300px'>שלום <img id='s' style='width:10px;height:10px;margin-left:3px;margin-right:3px'> עולם</div>",
            &[
                ("root", [0.0, 0.0, 600.0, 24.0]),
                ("s", [250.52, 7.0, 10.0, 10.0]),
            ],
        ),
    ]);
}

/// CSS Text Decoration 3 §3.4: marks reach into the leading between two lines, so only the
/// outermost line grows by the full room.
#[test]
fn emphasis_marks_use_the_leading_of_the_line_beside_them() {
    same_as_chrome(&[
        (
            "<div id='a' style='text-emphasis-style:dot'>abc<br>abc<br><span id='s'>abc</span></div>",
            &[
                ("root", [0.0, 0.0, 600.0, 76.0]),
                ("a", [0.0, 0.0, 600.0, 76.0]),
                ("s", [0.0, 55.0, 25.8, 17.0]),
            ],
        ),
        (
            "<div id='a' style='font-size:24px;line-height:36px;text-emphasis-style:dot'>abc<br>abc<br><span id='s'>abc</span></div>",
            &[
                ("root", [0.0, 0.0, 600.0, 113.0]),
                ("a", [0.0, 0.0, 600.0, 113.0]),
                ("s", [0.0, 81.0, 38.7, 27.0]),
            ],
        ),
        (
            "<div id='a' style='font-size:24px;line-height:36px;text-emphasis-style:dot;text-emphasis-position:under right'>abc<br>abc<br><span id='s'>abc</span></div>",
            &[
                ("root", [0.0, 0.0, 600.0, 115.0]),
                ("a", [0.0, 0.0, 600.0, 115.0]),
                ("s", [0.0, 76.0, 38.7, 27.0]),
            ],
        ),
        (
            "<div id='a' style='font-size:40px;line-height:60px;text-emphasis-style:dot'>abc<br>abc<br><span id='s'>abc</span></div>",
            &[
                ("root", [0.0, 0.0, 600.0, 188.0]),
                ("a", [0.0, 0.0, 600.0, 188.0]),
                ("s", [0.0, 136.0, 64.5, 44.0]),
            ],
        ),
        (
            "<div id='a' style='font-size:40px;line-height:60px;text-emphasis-style:dot;text-emphasis-position:under right'>abc<br>abc<br><span id='s'>abc</span></div>",
            &[
                ("root", [0.0, 0.0, 600.0, 192.0]),
                ("a", [0.0, 0.0, 600.0, 192.0]),
                ("s", [0.0, 128.0, 64.5, 44.0]),
            ],
        ),
    ]);
}

/// CSS Inline 3 §text-box-trim on an inline box.
#[test]
fn an_inline_box_is_trimmed_to_its_text_edges() {
    same_as_chrome(&[
        (
            "<span id='s' style='text-box-trim:trim-both;text-box-edge:cap alphabetic'>Hxp</span>",
            &[
                ("root", [0.0, 0.0, 600.0, 24.0]),
                ("s", [0.0, 5.53, 28.45, 11.47]),
            ],
        ),
        (
            "<span id='s' style='padding-top:2px;padding-bottom:2px;text-box-trim:trim-both;text-box-edge:ex alphabetic'>Hxp</span>",
            &[
                ("root", [0.0, 0.0, 600.0, 24.0]),
                ("s", [0.0, 6.7, 28.45, 12.3]),
            ],
        ),
    ]);
}

/// CSS Inline 3 §baseline-source on boxes with items: the last item gives the last baseline.
#[test]
fn baseline_source_picks_the_first_or_last_item_as_in_chrome() {
    same_as_chrome(&[
        (
            "<span id='x'>x</span> <span id='a' style='display:inline-flex;baseline-source:last'><div>one<br>two</div><div>one</div></span>",
            &[
                ("root", [0.0, 0.0, 600.0, 48.0]),
                ("x", [0.0, 3.0, 8.0, 17.0]),
                ("a", [12.45, 0.0, 53.41, 48.0]),
            ],
        ),
        (
            "<span id='x'>x</span> <span id='a' style='display:inline-flex;baseline-source:first'><div>one<br>two</div><div>one</div></span>",
            &[
                ("root", [0.0, 0.0, 600.0, 48.0]),
                ("x", [0.0, 3.0, 8.0, 17.0]),
                ("a", [12.45, 0.0, 53.41, 48.0]),
            ],
        ),
        (
            "<span id='x'>x</span> <span id='a' style='display:inline-flex;baseline-source:last;flex-direction:column'><div>one</div><div>one<br>two</div></span>",
            &[
                ("root", [0.0, 0.0, 600.0, 72.0]),
                ("x", [0.0, 51.0, 8.0, 17.0]),
                ("a", [12.45, 0.0, 26.7, 72.0]),
            ],
        ),
        (
            "<span id='x'>x</span> <span id='a' style='display:inline-grid;baseline-source:last'><div>one</div><div>one<br>two</div></span>",
            &[
                ("root", [0.0, 0.0, 600.0, 72.0]),
                ("x", [0.0, 51.0, 8.0, 17.0]),
                ("a", [12.45, 0.0, 26.7, 72.0]),
            ],
        ),
        (
            "<span id='x'>x</span> <span id='a' style='display:inline-flex;baseline-source:last;padding-bottom:9px'><div style='width:10px;height:10px'></div></span>",
            &[
                ("root", [0.0, 0.0, 600.0, 26.0]),
                ("x", [0.0, 3.0, 8.0, 17.0]),
                ("a", [12.45, 7.0, 10.0, 19.0]),
            ],
        ),
    ]);
}

/// Arial kerns "A" with a space. Text of one style is one run, whatever boxes it is in.
#[test]
fn letters_are_kerned_with_the_spaces_beside_them() {
    same_as_chrome(&[
        (
            "A <span id='s'>b</span> A<span id='t'>b</span>",
            &[
                ("root", [0.0, 0.0, 600.0, 24.0]),
                ("s", [14.23, 3.0, 8.91, 17.0]),
                ("t", [37.38, 3.0, 8.91, 17.0]),
            ],
        ),
        (
            "<div id='a' style='width:26px'><span id='s'>nA nA</span></div>",
            &[
                ("root", [0.0, 0.0, 600.0, 48.0]),
                ("a", [0.0, 0.0, 26.0, 48.0]),
                ("s", [0.0, 3.0, 19.58, 41.0]),
            ],
        ),
        (
            "A <span id='s' style='padding-left:1px'>A</span> <span id='t'>b</span>",
            &[
                ("root", [0.0, 0.0, 600.0, 24.0]),
                ("s", [14.23, 3.0, 10.8, 17.0]),
                ("t", [29.48, 3.0, 8.91, 17.0]),
            ],
        ),
    ]);
}

/// The bounding box of Roboto Regular, Android's system font: `head` `yMax` 2163 and
/// `yMin` -555 over 2048 units per em
/// (https://github.com/googlefonts/roboto/raw/main/src/hinted/Roboto-Regular.ttf).
struct RobotoBounds(MetricMeasurer);

impl TextMeasurer for RobotoBounds {
    fn measure(&mut self, text: &str, style: &TextStyle, width: Option<f64>) -> TextMeasure {
        self.0.measure(text, style, width)
    }

    fn first_available_font_metrics(&mut self, style: &TextStyle) -> Option<(f64, f64)> {
        self.0.first_available_font_metrics(style)
    }

    fn font_bounds(&mut self, style: &TextStyle) -> Option<(f64, f64)> {
        let size = style.font.size;
        Some((2163.0 / 2048.0 * size, 555.0 / 2048.0 * size))
    }
}

#[test]
fn font_extent_padding_keeps_room_for_the_font_bounding_box() {
    // Android `includeFontPadding`: the first line reaches `FontMetrics.top` above its
    // baseline and the last `bottom` below it
    // (https://developer.android.com/reference/android/graphics/Paint.FontMetrics#top).
    let layout = |padding: Option<&str>| {
        let mut root = sized_text_root("root", "aa\nbb", 100.0);
        root.style.extend([
            declaration(P::FontSize, px(20.0)),
            declaration(P::LineHeight, px(20.0)),
            declaration(P::WhiteSpace, keyword("pre")),
        ]);
        if let Some(padding) = padding {
            root.style
                .push(declaration(P::FontExtentPadding, keyword(padding)));
        }
        let mut measurer = RobotoBounds(MetricMeasurer(DeterministicTextMeasurer::default()));
        box_by_id(&layout_test_tree_with_measurer(root, &mut measurer), "root").clone()
    };
    let plain = layout(None);
    assert_eq!(plain, layout(Some("none")));
    let (top, bottom) = (2163.0 / 2048.0 * 20.0, 555.0 / 2048.0 * 20.0);
    let node = layout(Some("font-extents"));
    assert!(node.unresolved.is_empty(), "{node:#?}");
    let first = node.text_lines[0].baseline - node.y;
    let last = node.text_lines[1].baseline - node.y;
    // 16px of ascent and 4px of descent fill the 20px line: the baseline is 16px down.
    assert_eq!(plain.text_lines[0].baseline - plain.y, 16.0);
    assert!((first - top).abs() < 1e-9, "{first}");
    assert_eq!(last - first, 20.0);
    // 4px of the last line lies below its baseline; the box keeps the font's 5.42px.
    assert!((node.height - (last + bottom)).abs() < 1e-9, "{node:#?}");
}

#[test]
fn font_extent_padding_without_the_font_box_is_reported() {
    let mut root = sized_text_root("root", "aa", 100.0);
    root.style
        .push(declaration(P::FontExtentPadding, keyword("font-extents")));
    let mut measurer = MetricMeasurer(DeterministicTextMeasurer::default());
    let node = box_by_id(&layout_test_tree_with_measurer(root, &mut measurer), "root").clone();
    assert!(
        node.unresolved
            .iter()
            .any(|reason| reason.starts_with("fontExtentPadding:")),
        "{node:#?}"
    );
}
