//! `textExclusion`, `textWidthMeasure`, `textWidthRounding` and `letterSpacingEdges`: the area a text flows around, and the width it takes.

use super::{declaration, element, keyword, layout_test_tree_with_measurer, px, text};
use crate::{
    engine::BoxNode,
    measure::{TextMeasure, TextMeasurer, TextStyle},
};
use dui_core::source_model::{self as sm, StyleProperty as P};

/// Every character is 10px wide, and `f` inks 2px to the left of its place and 3px past its
/// advance. `.` is 3.3px wide. The screen has two device pixels for each CSS pixel.
struct Cells;

impl TextMeasurer for Cells {
    fn measure(&mut self, text: &str, style: &TextStyle, _: Option<f64>) -> TextMeasure {
        TextMeasure {
            width: text
                .chars()
                .map(|ch| if ch == '.' { 3.3 } else { 10.0 } + style.font.letter_spacing)
                .sum(),
            height: style.line_height.unwrap_or(20.0),
            ascent: 15.0,
        }
    }

    fn device_scale(&mut self) -> f64 {
        2.0
    }

    fn glyph_ink(&mut self, text: &str, _: &TextStyle) -> Option<(f64, f64)> {
        Some(if text == "f" {
            (-2.0, 13.0)
        } else {
            (1.0, 9.0)
        })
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

fn lines(node: &BoxNode) -> Vec<(f64, f64, &str)> {
    let lines = node.text_lines.iter();
    lines
        .map(|line| (line.x, line.y, line.text.as_str()))
        .collect()
}

/// A path around the rectangle.
fn area(x: f64, y: f64, width: f64, height: f64) -> sm::StyleValue {
    let (right, bottom) = (x + width, y + height);
    let segments = vec![
        sm::PathSegment::Move { x, y },
        sm::PathSegment::Line { x: right, y },
        sm::PathSegment::Line {
            x: right,
            y: bottom,
        },
        sm::PathSegment::Line { x, y: bottom },
        sm::PathSegment::Close,
    ];
    let shape = sm::ClipShape::Path(sm::ClipShapePath {
        path: sm::ClipShapePathShape {
            segments,
            fill_rule: None,
        },
    });
    sm::StyleValue::ClipShape {
        clips: vec![sm::ClipShapeClip {
            shape,
            reference_box: None,
        }],
    }
}

/// TextKit on macOS 26: a line has a piece on each side of the area, and the text fills one
/// after the other.
#[test]
fn text_flows_around_an_area_of_its_box() {
    let around = |area: sm::StyleValue, style: Option<(P, &str)>, content: Vec<sm::Node>| {
        let own = style.map(|(property, value)| (property, keyword(value)));
        let styles = [(P::Width, px(200.0)), (P::TextExclusion, area)];
        block(styles.into_iter().chain(own).collect(), content)
    };
    let words = |words: &str| vec![text("t", words)];
    let two = || {
        vec![
            text("a", "111"),
            sm::Node::Element(element("br", "br", Vec::new())),
            text("b", "222"),
        ]
    };
    let middle = || area(80.0, 0.0, 40.0, 30.0);
    let node = around(middle(), None, words("111 222 333 44 55 66 777"));
    assert_eq!(
        lines(&node),
        [
            (0.0, 0.0, "111 222"),
            (120.0, 0.0, "333 44"),
            (0.0, 20.0, "55 66"),
            (120.0, 20.0, "777"),
        ]
    );
    assert_eq!(node.height, 40.0);
    // Each piece is centered, and a forced break goes on in the next one.
    let node = around(middle(), Some((P::TextAlign, "center")), two());
    assert_eq!(lines(&node), [(25.0, 0.0, "111"), (145.0, 0.0, "222")]);
    // A word goes on to the piece it fits in, and nothing stands in a covered line.
    let node = around(area(40.0, 0.0, 80.0, 20.0), None, words("111111 22"));
    assert_eq!(lines(&node), [(120.0, 0.0, "111111"), (0.0, 20.0, "22")]);
    let node = around(area(0.0, 30.0, 200.0, 37.0), None, two());
    assert_eq!(lines(&node), [(0.0, 0.0, "111"), (0.0, 67.0, "222")]);
    assert_eq!(node.height, 87.0);
    // Text from the right fills the right piece first.
    let node = around(middle(), Some((P::WritingDirection, "rtl")), two());
    assert_eq!(lines(&node), [(170.0, 0.0, "111"), (50.0, 0.0, "222")]);
}

/// AOSP `TextLine.metrics` and `Layout.draw`: the width of a line holds the ink of its ends,
/// and the whole text moves right by the ink that starts before its lines.
#[test]
fn the_width_of_a_text_can_hold_its_ink() {
    let label = |measure: &str, words: &str| {
        let mut child = element("label", "div", vec![text("t", words)]);
        child.style = vec![declaration(P::TextWidthMeasure, keyword(measure))];
        let styles = vec![
            (P::Display, keyword("flex")),
            (P::AlignItems, keyword("start")),
            (P::Width, px(75.0)),
        ];
        let node = block(styles, vec![sm::Node::Element(child)]);
        let label = &node.children[0];
        let lines: Vec<_> = lines(label)
            .iter()
            .map(|line| (line.0, line.2.to_owned()))
            .collect();
        (label.width, lines)
    };
    let one = |x: f64, text: &str| vec![(x, text.to_owned())];
    assert_eq!(label("advance", "faf"), (30.0, one(0.0, "faf")));
    assert_eq!(label("ink", "faf"), (35.0, one(0.0, "faf")));
    assert_eq!(label("ink-shifted", "faf"), (35.0, one(2.0, "faf")));
    assert_eq!(label("ink", "aaa"), (30.0, one(0.0, "aaa")));
    // Seven letters fit in 75px, but not with their ink.
    assert_eq!(label("advance", "faa aaf").1.len(), 1);
    assert_eq!(label("ink", "faaf aaf").1.len(), 2);
    assert_eq!(label("ink", "aaa aaf").1.len(), 1);
    assert_eq!(label("ink", "faa aaa").1.len(), 1);
}

/// AppKit: a label takes whole device pixels, a button whole points, and both inherit it.
#[test]
fn a_text_can_take_whole_pixels() {
    let width = |rounding: &str, room: f64| {
        let label = element("label", "div", vec![text("t", "aa.")]);
        let styles = vec![
            (P::Display, keyword("flex")),
            (P::Width, px(room)),
            (P::TextWidthRounding, keyword(rounding)),
        ];
        block(styles, vec![sm::Node::Element(label)]).children[0].width
    };
    // The layout itself has units of 1/64 px.
    assert_eq!(width("none", 90.0), (23.3_f64 * 64.0).ceil() / 64.0);
    assert_eq!(width("device-pixel", 90.0), 23.5);
    assert_eq!(width("whole", 90.0), 24.0);
}

/// A label of the width of its text in a row of 200px.
fn spaced(edges: &str, width: Option<f64>, words: &str, more: &[(P, &str)]) -> BoxNode {
    let mut label = element("label", "div", vec![text("t", words)]);
    let width = width.map(|width| declaration(P::Width, px(width)));
    label.style = width.into_iter().collect();
    let own = more
        .iter()
        .map(|(property, value)| (*property, keyword(value)));
    let styles = vec![
        (P::Display, keyword("flex")),
        (P::Width, px(200.0)),
        (P::LetterSpacing, px(4.0)),
        (P::LetterSpacingEdges, keyword(edges)),
    ];
    let node = block(
        styles.into_iter().chain(own).collect(),
        vec![sm::Node::Element(label)],
    );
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
