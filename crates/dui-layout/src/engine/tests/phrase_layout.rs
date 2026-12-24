//! `word-break: auto-phrase` (CSS Text 4 §5.2) ends lines between the phrases of a text.

use super::{declaration, element, keyword, layout_test_tree_with_measurer, px, text};
use crate::measure::{TextMeasure, TextMeasurer, TextStyle};
use dui_core::source_model::{Node, StyleProperty as P};
use std::collections::BTreeSet;

/// Every character is as wide as the font size.
struct Squares;

impl TextMeasurer for Squares {
    fn measure(&mut self, text: &str, style: &TextStyle, _: Option<f64>) -> TextMeasure {
        TextMeasure {
            width: style.font.size * text.chars().count() as f64,
            height: 20.0,
            ascent: 15.0,
        }
    }
}

/// The lines of a text of 16px in a box of `width`, with `|` between them.
fn lines(language: &str, width: &str, words: &str) -> (f64, String) {
    let mut label = element("label", "div", vec![text("t", words)]);
    let width = match width.parse() {
        Ok(width) => px(width),
        Err(_) => keyword(width),
    };
    label.style = [
        (P::FontSize, px(16.0)),
        (P::Width, width),
        (P::ContentLanguage, keyword(language)),
        (P::WordBreak, keyword("auto-phrase")),
    ]
    .into_iter()
    .map(|(property, value)| declaration(property, value))
    .collect();
    let page = element("page", "div", vec![Node::Element(label)]);
    let node = layout_test_tree_with_measurer(page, &mut Squares)
        .root
        .children
        .remove(0);
    assert!(node.unresolved.is_empty(), "{:?}", node.unresolved);
    let lines: Vec<&str> = node.text_lines.iter().map(|line| &*line.text).collect();
    (node.width, lines.join("|"))
}

/// The places where some width ends the first line. Each text starts with a short phrase, so
/// that no line is too narrow for the phrase it starts with. The places are the ones of
/// Chrome 161.
#[test]
fn a_line_ends_between_phrases() {
    for expected in include_str!("phrase_breaks.txt").lines() {
        let words = expected.replace('|', "");
        let length = words.chars().count();
        let ends: BTreeSet<usize> = (2..length)
            .filter_map(|cells| {
                let (_, lines) = lines("\"ja\"", &(16 * cells).to_string(), &words);
                lines
                    .split_once('|')
                    .map(|(first, _)| first.chars().count())
            })
            .collect();
        let found: String = words
            .chars()
            .enumerate()
            .map(|(at, ch)| {
                if ends.contains(&at) {
                    format!("|{ch}")
                } else {
                    ch.to_string()
                }
            })
            .collect();
        assert_eq!(found, expected);
    }
}

/// A line that is too narrow for the phrase it starts with ends inside it, as without
/// phrases, and the next line keeps phrases whole again. The lines are the ones of Chrome 161.
#[test]
fn a_phrase_wider_than_its_line_is_divided() {
    for expected in include_str!("phrase_lines.txt").lines() {
        let Some((width, expected)) = expected.split_once(' ') else {
            continue;
        };
        let (_, found) = lines("\"ja\"", width, &expected.replace('|', ""));
        assert_eq!(found, expected, "{width}px");
    }
}

/// Japanese and Korean text has phrases, and the longest one is the narrowest width.
#[test]
fn only_some_languages_have_phrases() {
    let words = "私の名前は中野です";
    let phrases = (64.0, "私の|名前は|中野です".to_owned());
    for language in ["\"ja\"", "\"ja-JP\"", "\"ko\""] {
        assert_eq!(lines(language, "min-content", words), phrases);
    }
    for language in ["\"zh\"", "\"en\"", "\"\""] {
        let (width, _) = lines(language, "min-content", words);
        assert_eq!(width, 16.0, "{language}");
    }
}
