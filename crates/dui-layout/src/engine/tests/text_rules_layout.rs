//! Layout of the inline text rules: secret-text masks, soft hyphens, line-break strictness
//! and leading distribution. The deterministic measurer gives an ASCII glyph 0.52em and
//! any other glyph 1em.

use super::*;
use crate::{engine::text_rules::mask_text, measure::FontMetrics};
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
    // Tai Tham, which has no word list.
    let tree = layout_test_tree(sized_text_root("root", "ᨲᩫ᩠ᩅᨾᩮᩬᩥᨦ", 60.0));
    let node = box_by_id(&tree, "root");
    assert!(
        node.unresolved
            .iter()
            .any(|reason| reason.starts_with("wordBreak:")),
        "{node:#?}"
    );
}

/// The lines of these texts in Chrome 161 in a block of `width: 1px`: every word alone.
#[test]
fn lines_end_between_the_words_of_scripts_without_spaces() {
    let chrome: [&[&str]; 4] = [
        &[
            "ภาษา",
            "ไทย",
            "เป็น",
            "ภาษา",
            "ที่",
            "มี",
            "ระดับ",
            "เสียง",
            "ของ",
            "คำ",
            "แน่นอน",
        ],
        &["ភាសាខ្មែរ", "គឺជា", "ភាសាកំណើត", "របស់", "ជនជាតិ", "ខ្មែរ"],
        &["ພາສາ", "ລາວ", "ເປັນ", "ພາສາ", "ທາງການ", "ຂອງ", "ສາທາລະນະລັດ"],
        &[
            "မြန်မာဘာသာ",
            "စကား",
            "သည်",
            "မြန်မာနိုင်ငံ၏ရုံးသုံးဘာသာ",
            "စကား",
            "ဖြစ်သည်",
        ],
    ];
    for words in chrome {
        assert_eq!(lines_of(&words.concat(), 1.0, &[]), words);
        // A line holds as many words as fit.
        assert_eq!(lines_of(&words.concat(), 10_000.0, &[]), [words.concat()]);
    }
    // A Thai line may not end inside a word that is too wide, unlike with `break-all`.
    assert_eq!(lines_of("สวัสดี", 1.0, &[]), ["สวัสดี"]);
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
            em_box_descent: Some(style.font.size / 10.0),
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
    // The em box ends 2px under the baseline.
    assert_eq!(
        layout(&[
            (P::TextBoxTrim, "both"),
            (P::TextBoxEdge, "ideographic ideographic")
        ]),
        (18.0, 20.0)
    );
    // The ink of the ideographs is not measured.
    assert_eq!(
        layout(&[
            (P::TextBoxTrim, "both"),
            (P::TextBoxEdge, "ideographic-ink ideographic-ink")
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
fn justification_keeps_a_grapheme_together_for_measurement() {
    struct Clusters;
    impl TextMeasurer for Clusters {
        fn measure(&mut self, text: &str, _: &TextStyle, _: Option<f64>) -> TextMeasure {
            use unicode_segmentation::UnicodeSegmentation;
            TextMeasure {
                width: text.graphemes(true).count() as f64 * 10.,
                height: 12.,
                ascent: 9.,
            }
        }
    }
    for text in ["👋🏼", "✌🏼", "👨‍👩‍👧‍👦", "🇰🇷"] {
        let root = sized_text_root("root", &format!("a {text}{text}"), 100.);
        let tree = layout_test_tree_with_measurer(root, &mut Clusters);
        let width: f64 = box_by_id(&tree, "root")
            .text_lines
            .iter()
            .map(|line| line.width)
            .sum();
        assert_eq!(width, 40., "{text}");
    }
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
    // "aaaa" and its hyphen of 30.8px in units of 1/64 px, not the whole 41.6px word.
    assert!((min_content_width("aaaa\u{ad}bbbb", &[]) - 30.8125).abs() < 0.01);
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
fn trimming_through_block_children_uses_the_lines_font() {
    let section = trimmed(
        None,
        vec![sm::Node::Element(element(
            "p",
            "div",
            vec![text("t", "Body")],
        ))],
    );
    assert_eq!(section.height, 10.0);
    assert!(
        section
            .unresolved
            .iter()
            .all(|reason| !reason.starts_with("textBoxTrim:"))
    );
}

fn trimmed_blocks(mut source: &str) -> BoxTree {
    let mut root = element("root", "div", html(&mut source, &mut 0));
    root.style.extend([
        declaration(P::FontSize, px(20.0)),
        declaration(P::LineHeight, px(40.0)),
        declaration(P::TextBoxTrim, keyword("both")),
        declaration(P::TextBoxEdge, keyword("cap alphabetic")),
    ]);
    layout_test_tree_with_measurer(
        root,
        &mut MetricMeasurer(DeterministicTextMeasurer::default()),
    )
}

#[test]
fn trim_only_the_outer_lines_and_use_each_blocks_own_edge() {
    let tree = trimmed_blocks(concat!(
        "<div id='first' style='font-size:10px'>one</div>",
        "<div id='middle'>two</div>",
        "<div id='wrap'><div id='last' style='text-box-edge:ex text'>three</div></div>"
    ));
    let first = box_by_id(&tree, "first");
    assert_eq!(first.text_lines[0].baseline, 7.0);
    assert_eq!(first.height, 24.0);
    assert_eq!(box_by_id(&tree, "middle").height, 40.0);
    assert_eq!(box_by_id(&tree, "last").height, 30.0);
    assert_eq!(box_by_id(&tree, "wrap").height, 30.0);
    assert_eq!(box_by_id(&tree, "root").height, 94.0);
}

#[test]
fn only_in_flow_boxes_can_hold_the_trim_boundary() {
    for (before, height) in [
        ("<div style='display:none'>hidden</div>", 14.0),
        ("<div style='position:absolute'>outside</div>", 14.0),
        ("<div></div>", 26.0),
    ] {
        let source = format!("{before}<div id='child'>body</div>");
        let tree = trimmed_blocks(&source);
        assert_eq!(box_by_id(&tree, "child").height, height, "{before}");
    }
}

#[test]
fn an_intervening_edge_blocks_only_its_own_side() {
    for (style, height) in [
        ("padding-top:5px", 31.0),
        ("padding-bottom:5px", 33.0),
        ("padding-top:5px;padding-bottom:5px", 50.0),
        ("border-bottom-width:3px;border-bottom-style:solid", 31.0),
        ("padding-top:0", 14.0),
        ("text-box-trim:none;text-box-edge:auto", 20.0),
        ("display:flex", 40.0),
        ("display:grid", 40.0),
        (
            "padding-top:2px;padding-bottom:2px;text-box-trim:trim-both;text-box-edge:ex text",
            18.0,
        ),
    ] {
        let source = format!("<div id='child' style='{style}'>body</div>");
        let tree = trimmed_blocks(&source);
        assert_eq!(box_by_id(&tree, "child").height, height, "{style}");
    }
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
    for (value, expected) in [("aaaa-bbbb", 26.0), ("aaaa\u{ad}bbbb", 30.8125)] {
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

/// Chrome 159.0.8154.112 on Linux gives this text nine lines at 300 px with either strategy, in
/// Liberation Sans, whose advances are those of Arial (2026-12-30, #2762). `greedy` ends them
/// after the same words here. For `pretty` Chrome also moves words between earlier lines, which
/// changes no height.
#[test]
fn a_pretty_paragraph_of_normal_line_height_is_as_high_as_in_chrome() {
    let words: Vec<_> = ["alpha", "be", "gamma", "deltas", "of"]
        .into_iter()
        .cycle()
        .take(60)
        .collect();
    let words = words.join(" ");
    for (strategy, last) in [("greedy", 1), ("pretty", 2)] {
        let tree = page(&format!(
            "<div id='p' style='width:300px;line-height:normal;line-break-strategy:{strategy}'>{words}</div><div id='one' style='line-height:normal'>x</div>"
        ));
        let block = box_by_id(&tree, "p");
        let mut counts = [0; 9];
        for line in &block.text_lines {
            counts[line.line] += line.text.split_whitespace().count();
        }
        assert_eq!(counts[..6], [7, 7, 8, 7, 8, 7], "{strategy}");
        assert_eq!(counts[8], last, "{strategy}");
        assert!(block.unresolved.is_empty(), "{:?}", block.unresolved);
        assert!((block.height - 9.0 * box_by_id(&tree, "one").height).abs() < 0.01);
    }
}

/// `overflow-wrap: break-word` changes nothing while every word fits its line. Chrome 159.0.8154.112
/// on Linux gives the lines of `normal` at 300 px and at 220 px, and others as soon as it has to
/// break the long word (2026-12-31, #3240). `anywhere` also changes the min-content width.
#[test]
fn pretty_lines_with_break_word_are_known_while_every_word_fits() {
    let short = "alpha be gamma deltas of alpha be gamma deltas of alpha";
    let long = "alpha be abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz gamma";
    let lines = |width: u32, wrap: &str, words: &str| {
        let tree = page(&format!(
            "<div id='p' style='width:{width}px;line-height:20px;line-break-strategy:pretty;overflow-wrap:{wrap}'>{words}</div>"
        ));
        let block = box_by_id(&tree, "p");
        let texts: Vec<_> = block
            .text_lines
            .iter()
            .map(|line| line.text.clone())
            .collect();
        let known = !block
            .unresolved
            .iter()
            .any(|reason| reason.starts_with("lineBreakStrategy: "));
        (known, block.height, texts)
    };
    for width in [300, 220] {
        let normal = lines(width, "normal", short);
        assert!(normal.0);
        assert_eq!(lines(width, "break-word", short), normal, "{width}");
        assert!(!lines(width, "anywhere", short).0, "{width}");
        assert!(lines(width, "normal", long).0, "{width}");
        assert!(!lines(width, "break-word", long).0, "{width}");
    }
}

/// An inline element can bring another font, and with it another height for the lines it is on.
#[test]
fn pretty_lines_of_normal_height_with_an_inline_element_stay_unproven() {
    let tree = page(
        "<div id='p' style='width:100px;line-height:normal;line-break-strategy:pretty'>alpha be gamma deltas of <b>alpha</b> be gamma</div>",
    );
    let reasons = &box_by_id(&tree, "p").unresolved;
    assert!(
        reasons
            .iter()
            .any(|reason| reason.starts_with("lineBreakStrategy: ")),
        "{reasons:?}"
    );
}

#[test]
fn emphasis_marks_grow_a_line_whose_leading_cannot_hold_them() {
    // Chrome's height and baseline of one line of Arial with marks.
    for (size, line_height, position, expected) in [
        (20, 20, "over right", (29.0, 26.0)),
        (20, 20, "under right", (31.0, 17.0)),
        (20, 40, "over right", (40.0, 27.0)),
        (20, 40, "under right", (41.0, 27.0)),
        (48, 48, "over right", (70.0, 62.0)),
        (48, 48, "under right", (74.0, 40.0)),
    ] {
        let tree = page(&format!(
            "<div id='d' style='font-size:{size}px;line-height:{line_height}px;text-emphasis-style:filled dot;text-emphasis-position:{position}'>x</div>"
        ));
        let node = box_by_id(&tree, "d");
        let got = (node.height, node.text_lines[0].baseline);
        assert_eq!(got, expected, "{size}px/{line_height}px {position}");
    }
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

/// The visible text of `id`, each line from left to right.
fn shown_lines(tree: &BoxTree, id: &str) -> Vec<String> {
    let mut parts: Vec<(usize, f64, String)> = Vec::new();
    let mut open = vec![box_by_id(tree, id)];
    while let Some(node) = open.pop() {
        assert!(node.unresolved.is_empty(), "{:?}", node.unresolved);
        let own = node.text_lines.iter();
        parts.extend(own.map(|part| (part.line, part.x, part.text.clone())));
        open.extend(&node.children);
    }
    parts.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let mut lines = vec![String::new(); parts.last().map_or(0, |part| part.0 + 1)];
    for (line, _, text) in parts {
        lines[line] += &text;
    }
    lines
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
fn truncation_reaches_through_inline_boxes_and_right_to_left_lines() {
    // An Arial digit is 9px at 16px and the ellipsis 16px.
    let line = |styles: &str, content: &str| {
        let tree = page(&format!(
            "<div id='d' style='width:62px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;{styles}'>{content}</div>"
        ));
        let node = box_by_id(&tree, "d");
        let ends = node.text_lines.iter().map(|line| line.x + line.width);
        assert!(ends.fold(0.0, f64::max) <= 62.1, "{:?}", node.text_lines);
        (shown_lines(&tree, "d").remove(0), tree)
    };
    let mixed = "123<b id='b' style='padding-right:4px'>4567</b>890";
    let (text, tree) = line("truncation-position:start", mixed);
    // Five digits are 44.5px and the padding 4px.
    assert_eq!(text, "\u{2026}67890".replace('6', ""));
    // The box around the text that stays moves with it.
    let bold = box_by_id(&tree, "b");
    assert!((bold.x - 16.0).abs() < 0.1, "{bold:?}");
    assert!((bold.width - 12.9).abs() < 0.1, "{bold:?}");
    assert_eq!(line("truncation-position:middle", mixed).0, "123\u{2026}90");
    // The start of right-to-left text is on its right.
    let hebrew = "שששש שלום";
    let start = line("direction:rtl;truncation-position:start", hebrew);
    let first = &box_by_id(&start.1, "d").text_lines;
    let ellipsis = first.iter().find(|part| part.text == "\u{2026}").unwrap();
    assert!((ellipsis.x + 16.0 - 62.0).abs() < 0.1, "{first:?}");
}

/// `NSLineBreakMode.byTruncatingHead`: "the end fits in the container and the missing text
/// at the beginning of the line is indicated by an ellipsis glyph", also in the last line
/// of several.
#[test]
fn the_last_line_of_a_clamp_can_lose_its_start_or_middle() {
    let clamped = |position: &str| {
        let tree = page(&format!(
            "<div id='d' style='width:62px;overflow:hidden;max-lines:2;block-ellipsis:ellipsis;truncation-position:{position}'>12345 12345 67890 12345</div>"
        ));
        assert_eq!(box_by_id(&tree, "d").height, 48.0);
        shown_lines(&tree, "d")
    };
    assert_eq!(clamped("start"), ["12345", "\u{2026}12345"]);
    assert_eq!(clamped("middle"), ["12345", "123\u{2026}45"]);
}

/// AppKit on macOS 26 takes up to 0.03 of the font size from each gap between two letters,
/// and 0.0137 of the system font. A factor of the style is a part of the line, applies
/// without the permission, and 0 forbids the change.
#[test]
fn letters_move_closer_before_a_line_is_truncated() {
    let line = |width: f64, style: &str| {
        let tree = page(&format!(
            "<div id='d' style='width:{width}px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;{style}'>1234567890</div>"
        ));
        let line = box_by_id(&tree, "d").text_lines[0].clone();
        (line.text, line.width, line.style.font.letter_spacing)
    };
    let allow = "truncation-tightening:allow";
    let whole = "1234567890";
    // Ten digits are 88.984px wide at 16px, so nine gaps give 4.32px at most.
    assert_eq!(line(89.0, allow), (whole.to_owned(), 88.984375, 0.0));
    let (text, width, spacing) = line(85.0, allow);
    assert_eq!(text, whole);
    assert!((width - 85.0).abs() < 1e-6 && (spacing + 3.984375 / 9.0).abs() < 1e-6);
    assert_eq!(line(84.7, allow).0, whole);
    assert_ne!(line(84.6, allow).0, whole);
    let system = format!("{allow};font-family:system-ui");
    assert_eq!(line(87.1, &system).0, whole);
    assert_ne!(line(86.9, &system).0, whole);

    let limit = |limit: &str| format!("truncation-tightening-limit:{limit}");
    assert_eq!(line(80.9, &limit("0.1")).0, whole);
    assert_ne!(line(80.8, &limit("0.1")).0, whole);
    assert_ne!(line(85.0, &limit("auto")).0, whole);
    assert_ne!(line(88.0, &format!("{allow};{}", limit("0.0"))).0, whole);
    assert_ne!(line(82.0, &format!("{allow};{}", limit("0.1"))).0, whole);
}

/// Flutter `TextWidthBasis.longestLine`: "The width will be exactly enough to contain the
/// longest line and no longer."
#[test]
fn text_can_be_as_wide_as_its_longest_line() {
    let width = |basis: &str, outer: &str, display: &str| {
        let tree = page(&format!(
            "<div style='width:90px;{outer}'><div id='d' style='display:{display};text-width-basis:{basis}'>12345 1234567 123</div></div>"
        ));
        assert_eq!(shown_lines(&tree, "d"), ["12345", "1234567", "123"]);
        box_by_id(&tree, "d").width
    };
    let column = "display:flex;flex-direction:column;align-items:start";
    for (outer, display) in [(column, "block"), (column, "inline-block"), ("", "block")] {
        assert_eq!(width("available", outer, display), 90.0);
        let longest = width("longest-line", outer, display);
        assert!((longest - 62.3).abs() < 0.1, "{outer} {display} {longest}");
    }
}

/// SwiftUI on macOS 26: `HStack(spacing: 8)` puts a label right after the shortened one before
/// it, and a stack with room left over is as wide as its labels.
#[test]
fn a_shortened_text_in_a_row_takes_the_width_of_its_line() {
    let row = |basis: &str| {
        let tree = page(&format!(
            "<div style='width:100px;display:flex;gap:8px;text-width-basis:{basis}'><div id='a' style='min-width:0;max-lines:1;block-ellipsis:ellipsis'>1234567 1234567</div><div id='b' style='space-priority:1'>123</div></div>"
        ));
        let ([a, b], end) = (["a", "b"].map(|id| box_by_id(&tree, id).clone()), 100.0);
        let line = (a.text_lines.iter()).fold(0.0, |end: f64, part| end.max(part.x + part.width));
        assert!((b.x - a.x - a.width - 8.0).abs() < 1e-6 && b.x + b.width <= end + 1e-6);
        (a.width, line)
    };
    let (width, line) = row("available");
    assert!(line + 1.0 < width, "{line} {width}");
    let (hugged, same) = row("longest-line");
    assert!(
        (hugged - same).abs() < 1e-6 && (same - line).abs() < 1e-6,
        "{hugged} {same}"
    );
}

/// SwiftUI on macOS 26: redacted text has one glyph for every letter, space and line break, and
/// `redacted(reason: .privacy)` leaves the text that is not private as it is.
#[test]
fn redacted_text_has_a_placeholder_for_every_letter() {
    let lines = |styles: &str| {
        let tree = page(&format!(
            "<div style='width:200px;{styles}'><div id='d'>one two</div></div>"
        ));
        shown_lines(&tree, "d")
    };
    let placeholders = ["\u{100BB7}".repeat(7)];
    assert_eq!(lines("content-redaction:placeholder"), placeholders);
    assert_eq!(lines("content-redaction:privacy"), ["one two"]);
    let private = "content-redaction:privacy;content-privacy:sensitive";
    assert_eq!(lines(private), placeholders);
}

/// Android `StaticLayout`: with font padding the first line starts at `FontMetrics.top` and
/// the last one ends at `FontMetrics.bottom`.
#[test]
fn the_tallest_glyphs_of_the_font_make_room_over_and_under_a_block() {
    let block = |styles: &str| {
        let tree = page(&format!(
            "<div id='d' style='font-size:20px;line-height:23px;{styles}'>x<br>x</div>"
        ));
        let node = box_by_id(&tree, "d");
        assert!(node.unresolved.is_empty(), "{:?}", node.unresolved);
        let lines = &node.text_lines;
        (node.height, lines[0].baseline, lines[1].baseline)
    };
    assert_eq!(block(""), (46.0, 18.0, 41.0));
    // `head` of Arial: `yMax` 2129 and `yMin` -665 of 2048, 21px and 7px at 20px, over an
    // ascent of 18px and a descent of 4px.
    assert_eq!(
        block("font-extent-padding:font-extents"),
        (52.0, 21.0, 44.0)
    );
}

/// The metrics of Roboto at a supplied screen scale.
struct RobotoMetrics(DeterministicTextMeasurer, f64);

impl TextMeasurer for RobotoMetrics {
    fn measure(&mut self, text: &str, style: &TextStyle, width: Option<f64>) -> TextMeasure {
        let mut measured = self.0.measure(text, style, width);
        // The deterministic fallback uses a different ascent and line gap.
        // A natural run and its strut here both come from the same Roboto face.
        if style.line_height.is_none()
            && let Some((above, below)) = self.first_available_font_metrics(style)
        {
            measured.ascent = above.round();
            measured.height = above.round() + below.round();
        }
        measured
    }

    fn device_scale(&mut self) -> f64 {
        self.1
    }

    fn first_available_font_metrics(&mut self, style: &TextStyle) -> Option<(f64, f64)> {
        Some((style.font.size * 0.9277, style.font.size * 0.2441))
    }

    fn font_metrics(&mut self, style: &TextStyle) -> FontMetrics {
        FontMetrics {
            normal_line_height: self
                .first_available_font_metrics(style)
                .map(|(above, below)| above.round() + below.round()),
            glyph_extent: Some((style.font.size * 1.0562, style.font.size * 0.271)),
            ..self.0.font_metrics(style)
        }
    }
}

#[test]
fn the_room_for_the_tallest_glyphs_ends_on_a_pixel_of_the_screen() {
    let mut root = sized_text_root("root", "09", 100.0);
    root.style.push(declaration(P::FontSize, px(60.0)));
    root.style.push(declaration(P::LineHeight, px(71.0)));
    root.style
        .push(declaration(P::FontExtentPadding, keyword("font-extents")));
    let mut measurer = RobotoMetrics(DeterministicTextMeasurer::default(), 2.0);
    let tree = layout_test_tree_with_measurer(root, &mut measurer);
    let node = box_by_id(&tree, "root");
    // Android at 2x: 63.4 and 16.3 take 127 and 33 pixels, a view of 80dp with its baseline
    // at 63.5dp.
    assert_eq!((node.text_lines[0].baseline, node.height), (63.5, 80.0));
}

#[test]
fn a_flex_container_centers_a_text_with_the_room_of_its_font() {
    let mut item = element("item", "div", vec![text("t", "09")]);
    item.style.extend([
        declaration(P::Display, keyword("flex")),
        declaration(P::AlignItems, keyword("center")),
        declaration(P::Position, keyword("absolute")),
        declaration(P::Top, px(8.0)),
    ]);
    let mut root = element("root", "div", vec![sm::Node::Element(item)]);
    root.style.extend([
        declaration(P::Position, keyword("relative")),
        declaration(P::FontSize, px(60.0)),
        declaration(P::LineHeight, px(71.0)),
        declaration(P::FontExtentPadding, keyword("font-extents")),
    ]);
    let mut measurer = RobotoMetrics(DeterministicTextMeasurer::default(), 2.0);
    let tree = layout_test_tree_with_measurer(root, &mut measurer);
    let item = box_by_id(&tree, "item");
    // The room of its font under the text is as much a part of it as that above.
    assert_eq!((item.text_lines[0].baseline, item.height), (63.5, 80.0));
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
    // Chrome keeps the first three letters of the second word, at its right end. The first
    // word starts at 59.9375px.
    assert_eq!(
        shown("rtl"),
        [part("…", 9.6), part("עול", 29.6), part("שלום", 59.9)]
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
        // Chrome: 19.9375px.
        shown("text-align:right", long),
        [part("ccc ddd", 19.9), part("…", 88.9)]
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
    // The text is 26px wide and the marker 13.2px, in whole units of 1/64px on its line. Its
    // number is on the right.
    let after = 100.0 - marker.x - marker.width;
    assert!((0.0..1.0 / 64.0).contains(&after), "{marker:#?}");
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
    // "dddd " ends the second line at 23.6px, 1510.4 units of 1/64 px; the box starts at the
    // next whole one, at the line's top.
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
    assert_eq!((abs.x, abs.y), (1511.0 / 64.0 + 7.0, 13.0));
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
        let half_width = style.font.features.iter().any(|part| part.tag == "halt");
        let units = |ch: char| match ch {
            ' '..='~' => ARIAL_ASCII[ch as usize - 32],
            'ש' => 1422,
            'ל' => 948,
            'ו' => 505,
            'ם' => 1226,
            'ע' => 1084,
            '\u{2010}' => 682,
            '「' | '」' | '（' | '）' | '、' | '。' if half_width => 1024,
            _ => 2048,
        };
        let size = style.font.size;
        // The bold face is wider; no test depends on by how much.
        let advances: f64 = text.chars().map(|ch| f64::from(units(ch))).sum();
        // The kerning pairs the tests use.
        let kerning: f64 = [("A ", 113.0), (" A", 113.0), ("AV", 152.0), ("VA", 152.0)]
            .into_iter()
            .map(|(pair, by)| by * text.matches(pair).count() as f64)
            .sum();
        let spacing = style.font.letter_spacing * text.chars().count() as f64;
        let width = (advances - kerning) * size / 2048.0 + spacing;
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

    /// The places macOS gives for the English word the tests use.
    fn hyphenation(&mut self, word: &str, language: &str) -> Option<Vec<usize>> {
        (language == "en").then(|| match word {
            "unquestionably" => vec![2, 6, 10],
            _ => Vec::new(),
        })
    }

    fn font_metrics(&mut self, style: &TextStyle) -> FontMetrics {
        FontMetrics {
            cap_height: Some(style.font.size * 0.716309),
            x_height: Some(style.font.size * 0.519043),
            // `sTypoAscender` 1491 and `sTypoDescender` -431.
            em_box_descent: Some(style.font.size * 431.0 / 1922.0),
            glyph_extent: Some((
                style.font.size * 2129.0 / 2048.0,
                style.font.size * 665.0 / 2048.0,
            )),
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
        "hyphens" => &["hyphenation"],
        "hyphenate-limit-chars" => &["hyphenationLimits"],
        "text-overflow" => &["inlineTruncation"],
        "text-fit-minimum" => &["textFitMinimumSize"],
        "text-fit-maximum" => &["textFitMaximumSize"],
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
    let value = match name {
        "text-spacing-trim" => value,
        _ => value.strip_prefix("trim-").unwrap_or(value),
    };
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
        if let Some(tag) = attribute("lang") {
            let tag = keyword(&format!("\"{tag}\""));
            node.style.push(declaration(P::ContentLanguage, tag));
        }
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

/// Letters of one font are one run across inline boxes, unless an edge is between them.
#[test]
fn letters_are_kerned_across_inline_boxes_as_in_chrome() {
    same_as_chrome(&[
        (
            "A<span id='s'>V</span>A<span id='t'>b</span>",
            &[
                ("root", [0.0, 0.0, 600.0, 24.0]),
                ("s", [9.48, 3.0, 9.48, 17.0]),
                ("t", [29.64, 3.0, 8.91, 17.0]),
            ],
        ),
        (
            "A<span id='s' style='padding-left:1px'>V</span><span id='t'>A</span>",
            &[
                ("root", [0.0, 0.0, 600.0, 24.0]),
                ("s", [10.67, 3.0, 10.48, 17.0]),
                ("t", [21.16, 3.0, 10.67, 17.0]),
            ],
        ),
    ]);
}

/// CSS 2.1 §10.8.1: an empty inline box has a strut, and it counts when its line has other
/// content.
#[test]
fn an_empty_inline_box_grows_its_line_as_in_chrome() {
    same_as_chrome(&[
        (
            "a<span id='s' style='font-size:40px'></span><span id='t'>b</span>",
            &[
                ("root", [0.0, 0.0, 600.0, 33.0]),
                ("s", [8.91, -10.0, 0.0, 44.0]),
                ("t", [8.91, 12.0, 8.91, 17.0]),
            ],
        ),
        (
            "<div id='a' style='width:50px'>aaa <span style='font-size:40px'></span><span id='t'>bbb</span> ccc</div>",
            &[
                ("root", [0.0, 0.0, 600.0, 81.0]),
                ("a", [0.0, 0.0, 50.0, 81.0]),
                ("t", [0.0, 36.0, 26.7, 17.0]),
            ],
        ),
        (
            "<div id='a'><span style='line-height:60px'></span></div>",
            &[
                ("root", [0.0, 0.0, 600.0, 0.0]),
                ("a", [0.0, 0.0, 600.0, 0.0]),
            ],
        ),
    ]);
}

/// CSS 2.1 §8.6: the edges of an inline box are at the ends of its text on the line, whatever
/// the order of the text.
#[test]
fn inline_box_edges_follow_the_visual_order_as_in_chrome() {
    same_as_chrome(&[
        (
            "<div style='direction:rtl;width:300px'>שלום <span id='s' style='padding-left:2px;padding-right:9px'>עולם</span> <span id='t'>שלום</span></div>",
            &[
                ("root", [0.0, 0.0, 600.0, 24.0]),
                ("s", [223.11, 3.0, 40.41, 17.0]),
                ("t", [186.61, 3.0, 32.05, 17.0]),
            ],
        ),
        (
            "<div style='direction:rtl;width:70px'>שלום <span id='s' style='padding-left:2px;padding-right:9px'>עולם שלום</span></div>",
            &[
                ("root", [0.0, 0.0, 600.0, 72.0]),
                ("s", [31.59, 27.0, 38.41, 41.0]),
            ],
        ),
        (
            "<div style='width:300px'>abc <span id='s' style='padding-left:7px;padding-right:11px'>שלום abc עולם</span> <span id='t'>def</span></div>",
            &[
                ("root", [0.0, 0.0, 600.0, 24.0]),
                ("s", [30.25, 3.0, 114.14, 17.0]),
                ("t", [148.84, 3.0, 22.25, 17.0]),
            ],
        ),
    ]);
}

/// A line clamp counts the lines of block children. Each block around the last line ends with
/// it, and the boxes after it keep their places.
#[test]
fn a_line_clamp_ends_its_block_children_as_in_chrome() {
    same_as_chrome(&[
        (
            "<div id='a' style='width:100px;overflow:hidden;max-lines:2;block-ellipsis:ellipsis'><div id='b' style='padding-top:3px;padding-bottom:3px;margin-bottom:7px'>one two three four five six seven</div><div id='c'>eight nine</div></div>",
            &[
                ("root", [0.0, 0.0, 600.0, 54.0]),
                ("a", [0.0, 0.0, 100.0, 54.0]),
                ("b", [0.0, 0.0, 100.0, 54.0]),
                ("c", [0.0, 61.0, 100.0, 24.0]),
            ],
        ),
        (
            "<div id='a' style='width:100px;overflow:hidden;max-lines:2;block-ellipsis:ellipsis'><div id='b' style='padding-top:3px;padding-bottom:3px'><div id='d' style='margin-bottom:5px'>one</div><div id='e' style='height:50px'>two</div><div>three</div></div><div id='c'>eight nine</div></div>",
            &[
                ("root", [0.0, 0.0, 600.0, 85.0]),
                ("a", [0.0, 0.0, 100.0, 85.0]),
                ("b", [0.0, 0.0, 100.0, 85.0]),
                ("d", [0.0, 3.0, 100.0, 24.0]),
                ("e", [0.0, 32.0, 100.0, 50.0]),
                ("c", [0.0, 85.0, 100.0, 24.0]),
            ],
        ),
    ]);
}

/// CSS Text 4 §8 and §6.4: the space between ideographs and letters, half-width punctuation,
/// and the places where a justified line expands. Hiragino Sans, whose ideographs are 1em wide.
#[test]
fn east_asian_spacing_is_as_in_chrome() {
    same_as_chrome(&[
        (
            "<div style='text-autospace:normal'><span id='s'>漢字</span><span id='t'>a1</span><span id='u'>漢</span></div>",
            &[
                ("root", [0.0, 0.0, 600.0, 24.0]),
                ("s", [0.0, 3.0, 34.0, 17.0]),
                ("t", [34.0, 3.0, 19.8, 17.0]),
                ("u", [53.8, 3.0, 16.0, 17.0]),
            ],
        ),
        (
            "<div id='a' style='text-autospace:normal;width:50px'>漢字<span id='s'>ab</span>漢<span id='t'>字</span></div>",
            &[
                ("root", [0.0, 0.0, 600.0, 72.0]),
                ("a", [0.0, 0.0, 50.0, 72.0]),
                ("s", [0.0, 27.0, 19.8, 17.0]),
                ("t", [0.0, 51.0, 16.0, 17.0]),
            ],
        ),
        (
            "<div style='text-align:justify;width:70px'><span id='s'>漢</span>字漢<span id='t'>字</span><span id='u'>漢</span>字</div>",
            &[
                ("root", [0.0, 0.0, 600.0, 48.0]),
                ("s", [0.0, 3.0, 18.0, 17.0]),
                ("t", [54.0, 3.0, 16.0, 17.0]),
                ("u", [0.0, 27.0, 16.0, 17.0]),
            ],
        ),
        (
            "<div style='text-align:justify;width:70px;text-justify:inter-word'><span id='s'>漢</span> <span id='t'>字漢</span>字漢字</div>",
            &[
                ("root", [0.0, 0.0, 600.0, 48.0]),
                ("s", [0.0, 3.0, 16.0, 17.0]),
                ("t", [22.0, 3.0, 32.0, 17.0]),
            ],
        ),
        (
            "<div style='text-align:justify;width:70px;text-justify:inter-character'><span id='s'>ab</span> cd <span id='t'>efg</span> <span id='u'>hi</span></div>",
            &[
                ("root", [0.0, 0.0, 600.0, 48.0]),
                ("s", [0.0, 3.0, 18.84, 17.0]),
                ("t", [46.72, 3.0, 23.28, 17.0]),
                ("u", [0.0, 27.0, 12.45, 17.0]),
            ],
        ),
        (
            "<div style='text-align:justify;width:70px'><span id='s'>漢字</span><span id='t'>ab</span> 漢字漢字</div>",
            &[
                ("root", [0.0, 0.0, 600.0, 48.0]),
                ("s", [0.0, 3.0, 52.2, 17.0]),
                ("t", [52.2, 3.0, 17.8, 17.0]),
            ],
        ),
        (
            "<div>「<span id='s'>「漢」</span>」<span id='t'>（字）、</span>「<span id='u'>あ</span>」</div>",
            &[
                ("root", [0.0, 0.0, 600.0, 24.0]),
                ("s", [16.0, 3.0, 32.0, 17.0]),
                ("t", [64.0, 3.0, 48.0, 17.0]),
                ("u", [120.0, 3.0, 16.0, 17.0]),
            ],
        ),
        (
            "<div style='text-spacing-trim:trim-start'>「<span id='s'>漢」字</span></div>",
            &[
                ("root", [0.0, 0.0, 600.0, 24.0]),
                ("s", [8.0, 3.0, 48.0, 17.0]),
            ],
        ),
        (
            "<div id='a' style='width:48px'>漢字漢「<span id='s'>漢</span>字</div>",
            &[
                ("root", [0.0, 0.0, 600.0, 48.0]),
                ("a", [0.0, 0.0, 48.0, 48.0]),
                ("s", [16.0, 27.0, 16.0, 17.0]),
            ],
        ),
        (
            "<div id='a' style='width:48px;text-spacing-trim:space-first'>漢字漢「<span id='s'>漢</span>字</div>",
            &[
                ("root", [0.0, 0.0, 600.0, 48.0]),
                ("a", [0.0, 0.0, 48.0, 48.0]),
                ("s", [8.0, 27.0, 16.0, 17.0]),
            ],
        ),
        (
            "<div id='a' style='width:48px;text-spacing-trim:space-all'>漢字<span id='s'>漢</span>」「<span id='t'>字</span></div>",
            &[
                ("root", [0.0, 0.0, 600.0, 72.0]),
                ("a", [0.0, 0.0, 48.0, 72.0]),
                ("s", [0.0, 27.0, 16.0, 17.0]),
                ("t", [16.0, 51.0, 16.0, 17.0]),
            ],
        ),
        (
            "<div id='a' style='width:56px'>漢字漢<span id='s'>」</span><span id='t'>字</span></div>",
            &[
                ("root", [0.0, 0.0, 600.0, 48.0]),
                ("a", [0.0, 0.0, 56.0, 48.0]),
                ("s", [48.0, 3.0, 8.0, 17.0]),
                ("t", [0.0, 27.0, 16.0, 17.0]),
            ],
        ),
    ]);
}

/// CSS Text 4 §6.1 and §6.3: the parts of a word fill the line with a hyphen, unless the word
/// is capitalized or the last one of the block, and `hyphenate-limit-chars` keeps some whole.
#[test]
fn words_are_hyphenated_as_in_chrome() {
    same_as_chrome(&[
        (
            "<div id='a' lang='en' style='hyphens:auto;width:90px'>for <span id='s'>unquestionably</span> <span id='t'>then</span></div>",
            &[
                ("root", [0.0, 0.0, 600.0, 72.0]),
                ("a", [0.0, 0.0, 90.0, 72.0]),
                ("s", [0.0, 3.0, 80.95, 41.0]),
                ("t", [0.0, 51.0, 31.14, 17.0]),
            ],
        ),
        (
            "<div id='a' lang='en' style='hyphens:auto;width:90px'>for unquestionably</div>",
            &[
                ("root", [0.0, 0.0, 600.0, 72.0]),
                ("a", [0.0, 0.0, 90.0, 72.0]),
            ],
        ),
        (
            "<div id='a' lang='en' style='hyphens:auto;width:90px'>for <span id='s'>unquestionably</span></div>",
            &[
                ("root", [0.0, 0.0, 600.0, 48.0]),
                ("a", [0.0, 0.0, 90.0, 48.0]),
                ("s", [0.0, 3.0, 80.95, 41.0]),
            ],
        ),
        (
            "<div id='a' lang='en' style='hyphens:auto;width:90px'>for <span id='s'>Unquestionably</span> then</div>",
            &[
                ("root", [0.0, 0.0, 600.0, 72.0]),
                ("a", [0.0, 0.0, 90.0, 72.0]),
                ("s", [0.0, 27.0, 110.3, 17.0]),
            ],
        ),
        (
            "<div id='a' lang='en' style='hyphens:auto;width:60px'>for <span id='s'>unquestionably</span> then</div>",
            &[
                ("root", [0.0, 0.0, 600.0, 96.0]),
                ("a", [0.0, 0.0, 60.0, 96.0]),
                ("s", [0.0, 3.0, 55.16, 65.0]),
            ],
        ),
        (
            "<div lang='en' style='hyphens:auto;width:60px'><div id='s' style='width:min-content'>unquestionably</div></div>",
            &[
                ("root", [0.0, 0.0, 600.0, 96.0]),
                ("s", [0.0, 0.0, 40.03, 96.0]),
            ],
        ),
        (
            "<div id='a' lang='en' style='hyphens:auto;hyphenate-limit-chars:auto auto 6;width:95px'><span id='s'>unquestionably</span> then</div>",
            &[
                ("root", [0.0, 0.0, 600.0, 48.0]),
                ("a", [0.0, 0.0, 95.0, 48.0]),
                ("s", [0.0, 3.0, 57.83, 41.0]),
            ],
        ),
    ]);
}

/// A language whose rules dui may not carry is reported, not left whole in silence.
#[test]
fn a_language_without_hyphenation_rules_is_reported() {
    let tree = page("<div id='a' lang='sv' style='hyphens:auto;width:50px'>kvalificerade</div>");
    let reasons = &box_by_id(&tree, "a").unresolved;
    assert_eq!(
        reasons,
        &[super::super::hyphenation::NO_PATTERNS.to_owned()]
    );
}

#[test]
fn small_capitals_the_font_lacks_are_smaller_capitals() {
    // `font-variant-caps` gives both its features and its keyword; the keyword asks.
    let caps = |name: &str| (P::FontVariantCaps, keyword(name));
    let lines = |tags: &[&str], more: &[(P, sm::StyleValue)]| {
        let mut root = sized_text_root("root", "Ab 1e\u{301}", 100.0);
        root.style.push(declaration(
            P::FontFeatures,
            sm::StyleValue::FontFeatures {
                settings: tags
                    .iter()
                    .map(|tag| sm::FontFeatureSetting {
                        tag: (*tag).into(),
                        value: 1,
                    })
                    .collect(),
            },
        ));
        for (property, value) in more {
            root.style.push(declaration(*property, value.clone()));
        }
        let tree = layout_test_tree(root);
        box_by_id(&tree, "root")
            .text_lines
            .iter()
            .map(|line| {
                let size = line.style.font.glyphs.map_or(1.0, |shape| shape.size);
                (line.text.clone(), size, line.style.font.size)
            })
            .collect::<Vec<_>>()
    };
    let part = |text: &str, size: f64| (text.to_owned(), size, 10.0);
    // The pieces Chrome draws for Arial, which has no small capitals, at 70% of the size.
    assert_eq!(
        lines(&["smcp"], &[caps("small-caps")]),
        [
            part("A", 1.0),
            part("B", 0.7),
            part(" 1", 1.0),
            part("E\u{301}", 0.7)
        ]
    );
    assert_eq!(
        lines(&["c2sc", "smcp"], &[caps("all-small-caps")]),
        [part("AB 1E\u{301}", 0.7)]
    );
    assert_eq!(
        lines(&["unic"], &[caps("unicase")]),
        [
            part("A", 0.7),
            part("b", 1.0),
            part(" 1", 0.7),
            part("e\u{301}", 1.0)
        ]
    );
    assert_eq!(
        lines(
            &["smcp"],
            &[
                caps("small-caps"),
                (P::FontSynthesisSmallCaps, keyword("none"))
            ]
        ),
        [part("Ab 1e\u{301}", 1.0)]
    );
    // The same feature in `font-feature-settings` asks for no small capitals: Chrome draws
    // the text as it is when the font lacks them.
    assert_eq!(lines(&["smcp"], &[]), [part("Ab 1e\u{301}", 1.0)]);
}

/// CSS Ruby 1 §3 and §4: the annotation over or under its base, the room it needs and what
/// it may hang over. Chrome's boxes; the annotation style is Chrome's `ruby > rt` rule.
#[test]
fn ruby_annotations_stand_over_their_base_as_in_chrome() {
    same_as_chrome(&[
        (
            "<ruby>word<rt id='t' style='font-size:8px;line-height:normal'>an</rt></ruby>",
            &[
                ("root", [0.0, 0.0, 600.0, 29.0]),
                ("t", [0.0, 0.0, 34.69, 9.0]),
            ],
        ),
        (
            "A<ruby id='r'>b<rt id='t' style='font-size:8px;line-height:normal'>longer annotation</rt></ruby>C",
            &[
                ("root", [0.0, 0.0, 600.0, 29.0]),
                ("r", [10.67, 8.0, 53.81, 17.0]),
                ("t", [6.67, 0.0, 61.83, 9.0]),
            ],
        ),
        (
            "A<ruby style='ruby-align:space-between'>b<rt style='font-size:8px;line-height:normal'><b id='t'>longer</b></rt></ruby><b id='s'>C</b>",
            &[
                ("root", [0.0, 0.0, 600.0, 29.0]),
                ("t", [10.67, 0.0, 22.25, 9.0]),
                ("s", [32.92, 8.0, 11.56, 17.0]),
            ],
        ),
        (
            "A<ruby style='ruby-position:under'>long base words<rt id='t' style='font-size:8px;line-height:normal'>an</rt></ruby>C",
            &[
                ("root", [0.0, 0.0, 600.0, 29.0]),
                ("t", [10.67, 20.0, 116.5, 9.0]),
            ],
        ),
        // At the start of a line the annotation has nothing to hang over.
        (
            "<p style='width:60px;margin-top:0;margin-bottom:0'>AAAAA <ruby id='r'>b<rt id='t' style='font-size:8px;line-height:normal'>longer</rt></ruby> C</p>",
            &[
                ("r", [0.0, 28.0, 18.25, 17.0]),
                ("t", [0.0, 20.0, 22.25, 9.0]),
            ],
        ),
    ]);
}

/// CSS Display 3 §2.5: a box that generates nothing leaves nothing inside an inline box.
#[test]
fn text_of_a_hidden_box_inside_an_inline_box_takes_no_room() {
    same_as_chrome(&[(
        "A<span>b<i style='display:none'>hidden</i><b id='s'>c</b></span>",
        &[
            ("root", [0.0, 0.0, 600.0, 24.0]),
            ("s", [19.58, 3.0, 8.0, 17.0]),
        ],
    )]);
}

/// CSS Text 5 `text-fit`: the scale of each line, and what it does not reach. Chrome's boxes
/// of text in a block that is 100px or 200px wide.
#[test]
fn fitted_text_fills_its_line_as_in_chrome() {
    same_as_chrome(&[
        (
            "<div id='d' style='text-fit:grow;width:200px;font-size:20px'><b id='s'>short</b></div>",
            &[
                ("d", [0.0, 0.0, 200.0, 24.0]),
                ("s", [0.0, -38.0, 200.0, 98.94]),
            ],
        ),
        (
            "<div id='d' style='text-fit:grow;text-fit-maximum:150%;width:200px;font-size:20px'><b id='s'>short</b></div>",
            &[
                ("d", [0.0, 0.0, 200.0, 24.0]),
                ("s", [0.0, -5.0, 66.7, 33.0]),
            ],
        ),
        (
            "<div id='d' style='text-fit:shrink;white-space:nowrap;width:100px;font-size:20px'><b id='s'>a longer line</b></div>",
            &[
                ("d", [0.0, 0.0, 100.0, 24.0]),
                ("s", [0.0, 1.0, 100.0, 20.17]),
            ],
        ),
        (
            "<div id='d' style='text-fit:shrink;text-fit-minimum:50%;width:20px;font-size:20px'><b id='s'>shorter</b></div>",
            &[
                ("d", [0.0, 0.0, 20.0, 24.0]),
                ("s", [0.0, 6.0, 31.13, 11.0]),
            ],
        ),
        (
            "<div id='d' style='text-fit:grow;width:200px;font-size:20px'>a longer line that <b id='s'>wraps</b> to two <b id='t'>lines</b></div>",
            &[
                ("d", [0.0, 0.0, 200.0, 48.0]),
                ("s", [0.0, 22.0, 67.13, 27.67]),
                ("t", [148.23, 22.0, 51.75, 27.67]),
            ],
        ),
        (
            "<div id='d' style='text-fit:grow per-line;width:200px;font-size:20px'>a longer line that <b id='s'>wraps</b> to two <b id='t'>lines</b></div>",
            &[
                ("d", [0.0, 0.0, 200.0, 48.0]),
                ("s", [0.0, 25.0, 53.36, 22.0]),
                ("t", [117.84, 25.0, 41.14, 22.0]),
            ],
        ),
        (
            "<div id='d' style='text-fit:grow per-line-all;width:200px;font-size:20px'>a longer line that <b id='s'>wraps</b> to two <b id='t'>lines</b></div>",
            &[
                ("d", [0.0, 0.0, 200.0, 48.0]),
                ("s", [0.0, 22.0, 67.13, 27.67]),
                ("t", [148.23, 22.0, 51.75, 27.67]),
            ],
        ),
        (
            "<div id='d' style='text-fit:grow;width:100px;font-size:20px;line-height:1.2'>sho<b id='s' style='vertical-align:super'>rt</b></div>",
            &[
                ("d", [0.0, 0.0, 100.0, 69.95]),
                ("s", [72.52, 2.0, 27.47, 49.45]),
            ],
        ),
        (
            "<div id='d' style='text-fit:grow;width:100px;font-size:20px'>sho<b id='s' style='vertical-align:middle'>rt</b></div>",
            &[
                ("d", [0.0, 0.0, 100.0, 34.28]),
                ("s", [72.52, -2.72, 27.47, 49.45]),
            ],
        ),
        (
            "<div id='d' style='text-fit:grow;width:100px;font-size:20px'>sho<b id='s' style='vertical-align:4px;padding-top:3px;padding-left:5px'>rt</b></div>",
            &[
                ("d", [0.0, 0.0, 100.0, 28.0]),
                ("s", [68.89, -15.0, 31.09, 49.98]),
            ],
        ),
        (
            "<div id='d' style='text-fit:grow;width:200px;font-size:20px;letter-spacing:5px'>shor<img id='i' style='width:10px;height:10px'></div>",
            &[
                ("d", [0.0, 0.0, 200.0, 41.64]),
                ("i", [189.98, 31.64, 10.0, 10.0]),
            ],
        ),
        (
            "<div id='d' style='text-fit:grow;width:200px;font-size:20px'>sh<img id='i' style='width:20px;height:20px'><b id='s'>t</b></div>",
            &[
                ("d", [0.0, 0.0, 200.0, 58.39]),
                ("i", [142.47, 38.39, 20.0, 20.0]),
                ("s", [162.47, -63.0, 37.52, 148.36]),
            ],
        ),
        (
            "<div id='d' style='text-fit:grow;width:100px;font-size:20px;text-box-trim:trim-both;text-box-edge:cap alphabetic'><b id='s'>short</b></div>",
            &[
                ("d", [0.0, 0.0, 100.0, 32.22]),
                ("s", [0.0, -8.25, 100.0, 49.45]),
            ],
        ),
        (
            "<div id='d' style='text-fit:grow;width:100px;font-size:20px'><b id='s' style='font-size:10px;line-height:1.2'>short</b></div>",
            &[
                ("d", [0.0, 0.0, 100.0, 54.45]),
                ("s", [0.0, 2.48, 100.0, 49.45]),
            ],
        ),
    ]);
}

/// Android `autoSizeTextType` and SwiftUI `minimumScaleFactor`: the largest size between two
/// limits at which the text fits the width, the height and the number of lines of its box.
#[test]
fn automatic_text_size_is_the_largest_that_fits_the_box() {
    // The Arial advances of "short" are 2.2236em, and a line is 1.25 times the size high.
    let size = |style: &str, text: &str| {
        let source = format!(
            "<div id='d' style='text-fit:grow-shrink;line-height:1.25;font-size:20px;{style}'>{text}</div>"
        );
        let tree = page(&source);
        let node = box_by_id(&tree, "d");
        (node.text_lines[0].style.font.size, node.text_lines.len())
    };
    let limits = "text-fit-minimum:12px;text-fit-maximum:112px";
    assert_eq!(
        size(&format!("width:200px;height:200px;{limits}"), "short"),
        (89.75, 1)
    );
    assert_eq!(
        size(&format!("width:200px;height:50px;{limits}"), "short"),
        (40.0, 1)
    );
    assert_eq!(
        size(&format!("width:900px;height:900px;{limits}"), "short"),
        (112.0, 1)
    );
    assert_eq!(
        size(&format!("width:10px;height:900px;{limits}"), "short"),
        (12.0, 1)
    );
    // Two lines at 40px are larger than one line of the whole width.
    assert_eq!(
        size(&format!("width:100px;height:100px;{limits}"), "short short"),
        (40.0, 2)
    );
    // A label that only shrinks, to half its size at most, and stays on one line.
    let label = "max-lines:1;text-fit-minimum:50%;text-fit-maximum:100%";
    assert_eq!(
        size(&format!("width:80px;{label}"), "short short"),
        (16.75, 1)
    );
    assert_eq!(
        size(&format!("width:200px;{label}"), "short short"),
        (20.0, 1)
    );
}

/// AOSP `TextView.setupAutoSizeText`: the sizes are whole steps over the smallest one, and a
/// list of sizes replaces them.
#[test]
fn automatic_text_size_is_a_step_or_one_of_a_list() {
    let size = |style: &str| {
        let tree = page(&format!(
            "<div id='d' style='text-fit:grow-shrink;line-height:1.25;font-size:20px;width:900px;{style}'>short</div>"
        ));
        let node = box_by_id(&tree, "d");
        assert!(node.unresolved.is_empty(), "{:?}", node.unresolved);
        node.text_lines[0].style.font.size
    };
    let stepped = "text-fit-minimum:12px;text-fit-maximum:40px;text-fit-step:5px";
    assert_eq!(size(&format!("height:50px;{stepped}")), 37.0);
    assert_eq!(size(&format!("height:46px;{stepped}")), 32.0);
    assert_eq!(size(&format!("height:10px;{stepped}")), 12.0);
    let listed = "text-fit-sizes:\"14 20 33\"";
    assert_eq!(size(&format!("height:200px;{listed}")), 33.0);
    assert_eq!(size(&format!("height:41px;{listed}")), 20.0);
    assert_eq!(size(&format!("height:10px;{listed}")), 14.0);
}

/// What stands over the first line of a block uses the free part of the line before it, in
/// the block before too. A formatting context keeps it inside. Chrome's boxes.
#[test]
fn marks_over_a_first_line_use_the_free_space_of_the_block_before() {
    let marks = "text-emphasis-style:filled dot";
    for (line_height, before, own, height) in [
        (20, "", "", 29.0),
        (30, "", "", 30.0),
        (30, "", ";overflow:hidden", 34.0),
        (20, ";margin-bottom:3px", ";padding-top:2px", 29.0 - 3.0),
    ] {
        let font = format!("font-size:20px;line-height:{line_height}px");
        let tree = page(&format!(
            "<div style='{font}{before}'>x</div><div id='d' style='{font};{marks}{own}'>x</div>"
        ));
        let node = box_by_id(&tree, "d");
        assert_eq!(node.height, height, "{line_height} {before} {own}");
    }
}

#[test]
fn a_box_that_fits_several_texts_exactly_shows_no_ellipsis() {
    let cut = "white-space:nowrap;overflow:hidden;text-overflow:ellipsis";
    for align in ["left", "right", "center"] {
        for texts in [
            "ab<b>cd</b>ef<i>gh</i>",
            "short<b>er</b> one<i>s</i>",
            "a<b>bc</b>d",
        ] {
            let tree = page(&format!(
                "<div id='d' style='float:left;{cut};text-align:{align}'>{texts}</div>"
            ));
            let node = box_by_id(&tree, "d");
            let shown: String = node.text_lines.iter().map(|line| &*line.text).collect();
            assert!(!shown.contains('\u{2026}'), "{align} {shown}");
            assert!(node.inline_ellipses.is_empty(), "{align} {texts}");
        }
    }
}

#[test]
fn fitting_rounds_the_glyph_extents_at_the_selected_size_only() {
    let line = |size, padding, inline, device| {
        let mut root = sized_text_root("root", "09", 100.0);
        root.style.extend([
            declaration(P::FontSize, px(14.0)),
            declaration(P::TextFit, keyword("grow-shrink")),
            declaration(P::TextFitMinimumSize, px(size)),
            declaration(P::TextFitMaximumSize, px(size)),
            declaration(P::TextFitStep, px(0.5)),
        ]);
        if padding {
            root.style
                .push(declaration(P::FontExtentPadding, keyword("font-extents")));
        }
        if inline {
            root.children = vec![sm::Node::Element(element(
                "run",
                "span",
                vec![text("t", "09")],
            ))];
        }
        let mut measurer = RobotoMetrics(DeterministicTextMeasurer::default(), device);
        let tree = layout_test_tree_with_measurer(root, &mut measurer);
        let node = box_by_id(&tree, "root");
        assert!(node.unresolved.is_empty());
        node.text_lines[0].clone()
    };
    for inline in [false, true] {
        let fitted = line(24.0, true, inline, 1.0);
        assert_eq!(
            (fitted.y, fitted.baseline, fitted.height),
            (4.0, 26.0, 28.0)
        );
        for size in [20.5_f64, 24.0] {
            let over = (1.0562 * size * 2.0).ceil() / 2.0;
            let actual =
                line(size, true, inline, 2.0).baseline - line(size, false, inline, 2.0).baseline;
            assert!((actual - (over - 13.0 * (size / 14.0))).abs() < 1e-10);
        }
    }
}
