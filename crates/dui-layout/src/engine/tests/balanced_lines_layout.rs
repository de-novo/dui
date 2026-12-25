//! `text-wrap: balance` with the lines of Chrome 161 for the same text in 10px Courier, whose
//! characters are 6px wide.

use super::{declaration, element, keyword, layout_test_tree_with_measurer, px, text};
use crate::measure::{TextMeasure, TextMeasurer, TextStyle};
use dui_core::source_model::{self as sm, StyleProperty as P};

struct Cells;

impl TextMeasurer for Cells {
    fn measure(&mut self, text: &str, style: &TextStyle, _: Option<f64>) -> TextMeasure {
        TextMeasure {
            width: 6.0 * text.chars().count() as f64,
            height: style.line_height.unwrap_or(20.0),
            ascent: 15.0,
        }
    }
}

/// The paragraph's lines at `width`; words between `[` and `]` are inline code with a padding
/// of 4px, `/` is a forced break.
fn lines(words: &str, width: f64) -> Vec<String> {
    let mut content = Vec::new();
    for (index, part) in words.split_inclusive(['[', ']', '/']).enumerate() {
        let id = format!("part-{index}");
        let words = part.trim_end_matches(['[', ']', '/']);
        if part.ends_with(']') {
            let mut code = element(&id, "code", vec![text(&format!("{id}-text"), words)]);
            code.style = [P::PaddingLeft, P::PaddingRight]
                .map(|side| declaration(side, px(4.0)))
                .to_vec();
            code.style.push(declaration(P::Display, keyword("inline")));
            content.push(sm::Node::Element(code));
        } else {
            content.push(text(&id, words));
        }
        if part.ends_with('/') {
            content.push(sm::Node::Element(element(
                &format!("{id}-br"),
                "br",
                vec![],
            )));
        }
    }
    let mut paragraph = element("p", "p", content);
    paragraph.style = [
        (P::FontSize, px(10.0)),
        (P::LineHeight, px(20.0)),
        (P::Width, px(width)),
        (P::Display, keyword("block")),
        (P::LineBreakStrategy, keyword("balance")),
    ]
    .map(|(property, value)| declaration(property, value))
    .to_vec();
    let root = layout_test_tree_with_measurer(paragraph, &mut Cells).root;
    assert!(root.unresolved.is_empty(), "{:?}", root.unresolved);
    let mut lines: Vec<String> = Vec::new();
    collect(&root, &mut lines);
    lines
        .into_iter()
        .map(|line| line.trim().to_owned())
        .collect()
}

fn collect(node: &crate::engine::BoxNode, lines: &mut Vec<String>) {
    for piece in &node.text_lines {
        if lines.len() <= piece.line {
            lines.resize(piece.line + 1, String::new());
        }
        lines[piece.line].push_str(&piece.text);
    }
}

const CODE: &str = "Our whole way in lives inside [src/way]. If you plan to use it as your own way \
                    in, you might want to place [Provider] at the root route.";

#[test]
fn a_paragraph_with_inline_code_has_even_lines() {
    assert_eq!(
        lines(CODE, 300.0),
        [
            "Our whole way in lives inside src/way. If you",
            "plan to use it as your own way in, you might",
            "want to place Provider at the root route.",
        ]
    );
    assert_eq!(lines(CODE, 390.0), lines(CODE, 300.0));
    assert_eq!(
        lines(CODE, 180.0),
        [
            "Our whole way in lives inside",
            "src/way. If you plan to",
            "use it as your own way in,",
            "you might want to place",
            "Provider at the root route.",
        ]
    );
}

#[test]
fn only_the_lines_before_the_first_forced_break_are_even() {
    assert_eq!(
        lines(
            "One two three four five six/seven eight nine ten eleven",
            150.0
        ),
        [
            "One two three",
            "four five six",
            "seven eight nine ten",
            "eleven",
        ]
    );
}

#[test]
fn few_words_are_broken_at_the_narrowest_width() {
    // Chrome counts at least four words for the even spaces.
    assert_eq!(lines("aaaa bbbb cc", 60.0), ["aaaa", "bbbb cc"]);
}

#[test]
fn seven_lines_and_a_word_wider_than_the_block_stay_as_they_are() {
    let seven = ["one two three four"; 7].join(" ");
    assert_eq!(lines(&seven, 120.0), ["one two three four"; 7]);
    assert_eq!(
        lines("one two three abcdefghijklmnopqrstuvwxyz four", 100.0),
        ["one two three", "abcdefghijklmnopqrstuvwxyz", "four"]
    );
}
