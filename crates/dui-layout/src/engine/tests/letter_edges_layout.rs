//! `letterSpacingEdges`: a line of n letters has n - 1 letter spacings (Android).

use super::{declaration, element, keyword, layout_test_tree_with_measurer, px, text};
use crate::{
    engine::BoxNode,
    measure::{TextMeasure, TextMeasurer, TextStyle},
};
use dui_core::source_model::{self as sm, StyleProperty as P};

/// Every character is 10px wide, before its letter spacing.
struct Cells;

impl TextMeasurer for Cells {
    fn measure(&mut self, text: &str, style: &TextStyle, _: Option<f64>) -> TextMeasure {
        TextMeasure {
            width: (10.0 + style.font.letter_spacing) * text.chars().count() as f64,
            height: style.line_height.unwrap_or(20.0),
            ascent: 15.0,
        }
    }
}

fn block(styles: Vec<(P, sm::StyleValue)>, content: Vec<sm::Node>) -> BoxNode {
    let mut root = element("root", "div", content);
    root.style = [
        (P::FontSize, px(16.0)),
        (P::LineHeight, px(20.0)),
        (P::Display, keyword("flow-root")),
    ]
    .into_iter()
    .chain(styles)
    .map(|(property, value)| declaration(property, value))
    .collect();
    let tree = layout_test_tree_with_measurer(root, &mut Cells);
    assert!(
        tree.root.unresolved.is_empty(),
        "{:?}",
        tree.root.unresolved
    );
    tree.root
}

/// A label of the width of its text in a row of 200px.
fn spaced(edges: &str, width: Option<f64>, words: &str, more: &[(P, &str)]) -> BoxNode {
    let mut label = element("label", "div", vec![text("t", words)]);
    let width = width.map(|width| declaration(P::Width, px(width)));
    let own = more
        .iter()
        .map(|(property, value)| declaration(*property, keyword(value)));
    label.style = width.into_iter().chain(own).collect();
    let styles = vec![
        (P::Display, keyword("flex")),
        (P::Width, px(200.0)),
        (P::LetterSpacing, px(4.0)),
        (P::LetterSpacingEdges, keyword(edges)),
    ];
    let node = block(styles, vec![sm::Node::Element(label)]);
    node.children[0].clone()
}

/// Android: a line of n letters has n - 1 letter spacings, and a label inherits that.
#[test]
fn a_line_can_leave_out_the_letter_spacing_at_its_ends() {
    assert_eq!(spaced("keep", None, "aaa", &[]).width, 42.0);
    assert_eq!(spaced("trim", None, "aaa", &[]).width, 38.0);
    // It decides whether a word still fits, and each line leaves out its own.
    let two = |edges, width| {
        let node = spaced(edges, Some(width), "aa bb", &[]);
        let lines = node.text_lines.iter();
        lines
            .map(|line| (line.text.clone(), line.width))
            .collect::<Vec<_>>()
    };
    let line = |text: &str, width: f64| (text.to_owned(), width);
    assert_eq!(two("trim", 66.0), [line("aa bb", 66.0)]);
    assert_eq!(two("keep", 66.0), [line("aa", 28.0), line("bb", 28.0)]);
    assert_eq!(two("trim", 65.0), [line("aa", 24.0), line("bb", 24.0)]);
    // The narrowest width of the text is that of its longest word.
    let narrow = |edges| {
        let mut label = element("label", "div", vec![text("t", "aaa bb")]);
        label.style = vec![declaration(P::Width, keyword("min-content"))];
        let styles = vec![
            (P::LetterSpacing, px(4.0)),
            (P::LetterSpacingEdges, keyword(edges)),
        ];
        block(styles, vec![sm::Node::Element(label)]).children[0].width
    };
    assert_eq!((narrow("keep"), narrow("trim")), (42.0, 38.0));
}

#[test]
fn aligned_and_balanced_lines_leave_out_the_letter_spacing_at_their_ends() {
    let places = |edges, words, width, more: &[(P, &str)]| {
        let node = spaced(edges, Some(width), words, more);
        let lines = node.text_lines.iter();
        lines
            .map(|line| (line.x, line.width, line.text.clone()))
            .collect::<Vec<_>>()
    };
    let line = |x: f64, width: f64, text: &str| (x, width, text.to_owned());
    let center = [(P::TextAlign, "center")];
    assert_eq!(
        places("keep", "aa", 100.0, &center),
        [line(36.0, 28.0, "aa")]
    );
    assert_eq!(
        places("trim", "aa", 100.0, &center),
        [line(38.0, 24.0, "aa")]
    );
    let end = [(P::TextAlign, "right")];
    assert_eq!(places("trim", "aa", 100.0, &end), [line(76.0, 24.0, "aa")]);
    // Four words in two lines: each line gets two of them.
    let even = [(P::LineBreakStrategy, "balance")];
    assert_eq!(
        places("trim", "aa bb cc dd", 110.0, &even),
        [line(0.0, 66.0, "aa bb"), line(0.0, 66.0, "cc dd")]
    );
}

/// The text, place and width of each piece of the lines, from left to right.
fn pieces(edges: &str, width: f64, words: &str, more: &[(P, &str)]) -> Vec<(String, f64, f64)> {
    let node = spaced(edges, Some(width), words, more);
    let mut pieces: Vec<_> = node
        .text_lines
        .iter()
        .map(|line| (line.line, line.text.clone(), line.x, line.width))
        .collect();
    pieces.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.total_cmp(&b.2)));
    pieces
        .into_iter()
        .map(|(_, text, x, width)| (text, x, width))
        .collect()
}

fn piece(text: &str, x: f64, width: f64) -> (String, f64, f64) {
    (text.to_owned(), x, width)
}

/// The hyphen is the last glyph of its line, so the letter before it keeps its spacing.
#[test]
fn a_hyphen_leaves_out_its_letter_spacing() {
    let word = "aa\u{ad}bb";
    assert_eq!(
        pieces("trim", 38.0, word, &[]),
        [piece("aa\u{2010}", 0.0, 38.0), piece("bb", 0.0, 24.0)]
    );
    // With its spacing the hyphen does not fit, and the word does not break.
    assert_eq!(pieces("keep", 41.0, word, &[]).len(), 2);
    assert_eq!(
        pieces("keep", 42.0, word, &[])[0],
        piece("aa\u{2010}", 0.0, 42.0)
    );
}

/// The letters grow and their spacing does not: 3 letters of 30px and two spacings of 4px.
#[test]
fn fitted_text_does_not_count_the_letter_spacing_at_its_end() {
    let size = |edges| {
        let node = spaced(edges, Some(98.0), "aaa", &[(P::TextFit, "grow")]);
        let line = &node.text_lines[0];
        assert!((line.width - 98.0).abs() < 1e-6, "{line:?}");
        line.style.font.size
    };
    assert!((size("trim") - 16.0 * 90.0 / 30.0).abs() < 1e-6);
    assert!((size("keep") - 16.0 * 86.0 / 30.0).abs() < 1e-6);
}

#[test]
fn a_truncated_line_does_not_count_the_letter_spacing_at_its_end() {
    let cut = |edges, width, position| {
        let more = [
            (P::WhiteSpace, "nowrap"),
            (P::OverflowX, "hidden"),
            (P::OverflowY, "hidden"),
            (P::InlineTruncation, "ellipsis"),
            (P::TruncationPosition, position),
        ];
        let pieces = pieces(edges, width, "abcdef", &more);
        pieces
            .into_iter()
            .map(|(text, ..)| text)
            .collect::<Vec<_>>()
    };
    // Six letters are 80px wide without the last spacing, and four with an ellipsis 66px.
    assert_eq!(cut("trim", 80.0, "end"), ["abcdef"]);
    assert_eq!(cut("keep", 80.0, "end"), ["abcd", "\u{2026}"]);
    assert_eq!(cut("trim", 66.0, "end"), ["abcd", "\u{2026}"]);
    assert_eq!(cut("keep", 66.0, "end"), ["abc", "\u{2026}"]);
    assert_eq!(cut("trim", 66.0, "start"), ["\u{2026}", "cdef"]);
    assert_eq!(cut("keep", 66.0, "start"), ["\u{2026}", "def"]);
}

/// The spacing of a letter is on its right in both directions, as in Chrome. The last word of
/// a right-to-left line stands on the left and keeps it; the first word has none after it.
#[test]
fn a_right_to_left_line_leaves_the_letter_spacing_out_on_its_right() {
    let words = "\u{5d0}\u{5d1} \u{5d2}\u{5d3}";
    let places = |edges| {
        let more = [(P::WritingDirection, "rtl"), (P::TextAlign, "left")];
        let pieces = pieces(edges, 200.0, words, &more);
        pieces.into_iter().map(|(_, x, _)| x).collect::<Vec<_>>()
    };
    // The same places from the left; from the right the line is one spacing shorter.
    assert_eq!(places("trim"), places("keep"));
    let right = |edges| pieces(edges, 200.0, words, &[(P::WritingDirection, "rtl")])[0].1;
    assert_eq!((right("keep"), right("trim")), (130.0, 134.0));
}

/// The spacing after the last letter of an inline block is left out in the block's own line,
/// and not a second time in the line the block is in.
#[test]
fn a_line_that_ends_with_an_inline_block_ends_with_the_whole_block() {
    let mut label = element("label", "div", vec![text("t", "aaa")]);
    label.style = vec![declaration(P::Display, keyword("inline-block"))];
    let styles = vec![
        (P::Width, px(200.0)),
        (P::TextAlign, keyword("right")),
        (P::LetterSpacing, px(4.0)),
        (P::LetterSpacingEdges, keyword("trim")),
    ];
    let node = block(styles, vec![sm::Node::Element(label)]);
    let label = &node.children[0];
    assert_eq!((label.x, label.width), (162.0, 38.0));
}
