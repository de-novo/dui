//! `fontLeading`, `fallbackFontSpacing`, `paragraphSpacingBefore` and `textScale`, with the
//! numbers TextKit and SwiftUI give on macOS 26.

use super::*;
use crate::measure::FontMetrics;
use sm::StyleProperty as P;

/// Helvetica Neue as the system measures it: at 16px its ascent is 15.232, its descent 3.408
/// and its line gap 0.448. A glyph outside ASCII comes from a font that is 30px high.
struct HelveticaNeue(DeterministicTextMeasurer);

fn without_gap(style: &TextStyle) -> bool {
    (style.font.glyphs).is_some_and(|glyphs| glyphs.without_line_gap)
}

impl TextMeasurer for HelveticaNeue {
    fn measure(&mut self, text: &str, style: &TextStyle, width: Option<f64>) -> TextMeasure {
        self.0.measure(text, style, width)
    }

    fn first_available_font_metrics(&mut self, style: &TextStyle) -> Option<(f64, f64)> {
        Some((style.font.size * 0.952, style.font.size * 0.213))
    }

    fn shaped_font_metrics(&mut self, text: &str, style: &TextStyle) -> Option<(f64, f64)> {
        Some(if text.is_ascii() {
            (15.0, if without_gap(style) { 3.0 } else { 3.448 })
        } else {
            (24.0, 6.0)
        })
    }

    fn font_metrics(&mut self, style: &TextStyle) -> FontMetrics {
        FontMetrics {
            normal_line_height: Some(if without_gap(style) { 18.0 } else { 18.448 }),
            ..FontMetrics::default()
        }
    }
}

/// The tops of the lines of `text` and the height of its box.
fn lines(text: &str, styles: &[(P, sm::StyleValue)]) -> (Vec<f64>, f64) {
    let mut root = sized_text_root("root", text, 200.0);
    root.style.push(declaration(P::FontSize, px(16.0)));
    root.style
        .push(declaration(P::WhiteSpace, keyword("pre-line")));
    for (property, value) in styles {
        root.style.push(declaration(*property, value.clone()));
    }
    let mut measurer = HelveticaNeue(DeterministicTextMeasurer::default());
    let tree = layout_test_tree_with_measurer(root, &mut measurer);
    let node = box_by_id(&tree, "root");
    let tops = node.text_lines.iter().map(|line| line.y - node.y).collect();
    (tops, node.height)
}

fn height(text: &str, styles: &[(P, sm::StyleValue)]) -> f64 {
    lines(text, styles).1
}

#[test]
fn a_line_without_font_leading_is_the_rounded_ascent_and_descent() {
    // NSLayoutManager: 18.45 with the gap, 18 without it.
    assert!(close(height("one\ntwo", &[]), 36.9));
    let none = (P::FontLeading, keyword("none"));
    assert!(close(height("one\ntwo", std::slice::from_ref(&none)), 36.0));
    // A taller font still makes its line higher.
    assert!(close(height("one\n漢", std::slice::from_ref(&none)), 48.0));
    // An explicit line height has no gap in it.
    assert!(close(
        height("one", &[none, (P::LineHeight, px(30.0))]),
        30.0
    ));
}

#[test]
fn a_tight_and_a_loose_font_move_lines_by_two_pixels() {
    let plain = height("one\ntwo\nthree", &[]);
    let variant = |word| height("one\ntwo\nthree", &[(P::FontLeading, keyword(word))]);
    assert!(close(variant("tight"), plain - 4.0));
    assert!(close(variant("loose"), plain + 4.0));
    assert!(close(variant("standard"), plain));
    // One line has no line to be near.
    let one = height("one", &[(P::FontLeading, keyword("tight"))]);
    assert!(close(one, height("one", &[])));
}

#[test]
fn a_length_is_the_gap_between_two_lines() {
    let gap = |lines| height(lines, &[(P::FontLeading, px(1.5))]);
    // The gap of the font itself, .45 a line, is not kept as well.
    assert!(close(gap("one"), 18.0));
    assert!(close(gap("one\ntwo\nthree"), 3.0 * 18.0 + 2.0 * 1.5));
}

#[test]
fn a_tall_glyph_of_another_font_does_not_make_the_line_higher() {
    assert!(close(height("漢", &[]), 30.0));
    let none = [(P::FallbackFontSpacing, keyword("none"))];
    assert!(close(height("漢", &none), 18.448));
    assert!(close(height("one", &none), 18.448));
}

#[test]
fn the_room_before_a_paragraph_adds_to_the_room_after_the_one_above() {
    let styles = [
        (P::LineHeight, px(18.0)),
        (P::ParagraphSpacingBefore, px(10.0)),
        (P::ParagraphSpacing, px(7.0)),
    ];
    // NSLayoutManager puts the baselines of three paragraphs 35 points apart, and nothing
    // before the first one.
    let half = |line: f64| (0..3).map(|at| f64::from(at) * line).collect::<Vec<_>>();
    assert_eq!(lines("one\ntwo\nthree", &styles).0, half(35.0));
    assert_eq!(lines("one\ntwo\nthree", &styles[..2]).0, half(28.0));
}

#[test]
fn secondary_text_is_smaller_on_the_same_line() {
    let text = |family: &str, scale: &str| {
        let mut root = sized_text_root("root", "HH", 200.0);
        root.style.push(declaration(P::FontFamily, keyword(family)));
        root.style.push(declaration(P::TextScale, keyword(scale)));
        let tree = layout_test_tree(root);
        let node = box_by_id(&tree, "root");
        let glyphs = node.text_lines[0].style.font.glyphs;
        (
            glyphs.map_or(1.0, |glyphs| glyphs.size),
            node.text_lines[0].style.font.weight,
            node.height,
        )
    };
    let main = text("system-ui", "auto");
    assert_eq!(main.0, 1.0);
    assert_eq!(text("system-ui", "secondary"), (0.8, 500.0, main.2));
    assert_eq!(text("Georgia", "secondary"), text("Georgia", "auto"));
}

/// Flutter `Text(textScaler: TextScaler.linear(1.5))`: the text and its line grow, the padding
/// in `em` does not.
#[test]
fn a_text_scale_multiplies_the_used_font_size() {
    let text = |scale: Option<f64>| {
        let value = |value| sm::StyleValue::Number { value };
        let em = sm::StyleValue::Length {
            value: 1.0,
            unit: sm::LengthUnit::Em,
        };
        let mut root = sized_text_root("root", "HH", 200.0);
        root.style.push(declaration(P::FontSize, px(20.0)));
        root.style.push(declaration(P::LineHeight, value(1.25)));
        root.style.push(declaration(P::PaddingTop, em));
        root.style
            .extend(scale.map(|scale| declaration(P::TextScale, value(scale))));
        let tree = layout_test_tree(root);
        let node = box_by_id(&tree, "root");
        let line = &node.text_lines[0];
        (line.style.font.size, line.height, node.padding.top)
    };
    assert_eq!(text(None), (20.0, 25.0, 20.0));
    assert_eq!(text(Some(1.5)), (30.0, 37.5, 20.0));
}

/// A measurer that reads the style as the painter's does: the own ascent and descent of the
/// font, 0.9 and 0.2 of the size, unless the style gives others.
struct Overridden(DeterministicTextMeasurer);

impl Overridden {
    fn extent(style: &TextStyle) -> (f64, f64) {
        let size = style.font.size;
        let glyphs = style.font.glyphs.unwrap_or_default();
        glyphs.font_extent((size * 0.9, size * 0.2), size)
    }
}

impl TextMeasurer for Overridden {
    fn measure(&mut self, text: &str, style: &TextStyle, width: Option<f64>) -> TextMeasure {
        self.0.measure(text, style, width)
    }

    fn first_available_font_metrics(&mut self, style: &TextStyle) -> Option<(f64, f64)> {
        Some(Self::extent(style))
    }

    fn shaped_font_metrics(&mut self, _: &str, style: &TextStyle) -> Option<(f64, f64)> {
        let (ascent, descent) = Self::extent(style);
        Some((ascent.round(), descent.round()))
    }
}

/// The baseline of the first line of 20px text and the height of its box.
fn overridden(styles: &[(P, sm::StyleValue)]) -> (f64, f64) {
    let mut root = sized_text_root("root", "one", 200.0);
    root.style.push(declaration(P::FontSize, px(20.0)));
    for (property, value) in styles {
        root.style.push(declaration(*property, value.clone()));
    }
    let mut measurer = Overridden(DeterministicTextMeasurer::default());
    let tree = layout_test_tree_with_measurer(root, &mut measurer);
    let node = box_by_id(&tree, "root");
    (node.text_lines[0].baseline - node.y, node.height)
}

#[test]
fn a_style_gives_the_ascent_and_the_descent_of_the_font() {
    let number = |value| sm::StyleValue::Number { value };
    let ascent = (P::FontAscentOverride, number(1.1));
    let descent = (P::FontDescentOverride, number(0.4));
    assert_eq!(overridden(&[]), (18.0, 22.0));
    assert_eq!(overridden(std::slice::from_ref(&ascent)), (22.0, 26.0));
    assert_eq!(overridden(std::slice::from_ref(&descent)), (18.0, 26.0));
    let normal = (P::FontAscentOverride, keyword("normal"));
    assert_eq!(overridden(&[normal, descent.clone()]), (18.0, 26.0));
    // In a line of its own height the leading goes around the given extent: 30 and 40px high.
    let line = (P::LineHeight, px(40.0));
    assert_eq!(overridden(&[ascent, descent, line]), (27.0, 40.0));
}

/// A font that brings 2px after each letter for its size, as Apple's system font does.
struct Tracked;

impl TextMeasurer for Tracked {
    fn measure(&mut self, text: &str, style: &TextStyle, _: Option<f64>) -> TextMeasure {
        let glyphs = style.font.glyphs.unwrap_or_default();
        let own = if glyphs.without_tracking { 0.0 } else { 2.0 };
        TextMeasure {
            width: text.chars().count() as f64 * (10.0 + own + style.font.letter_spacing),
            height: 20.0,
            ascent: 16.0,
        }
    }
}

#[test]
fn a_text_loses_the_spacing_of_its_font_and_keeps_that_of_its_style() {
    let width = |styles: &[(P, sm::StyleValue)]| {
        let mut root = sized_text_root("root", "one", 200.0);
        for (property, value) in styles {
            root.style.push(declaration(*property, value.clone()));
        }
        let tree = layout_test_tree_with_measurer(root, &mut Tracked);
        box_by_id(&tree, "root").text_lines[0].width
    };
    let none = (P::FontTracking, keyword("none"));
    let spacing = (P::LetterSpacing, px(1.0));
    assert_eq!(width(&[]), 36.0);
    assert_eq!(width(&[(P::FontTracking, keyword("auto"))]), 36.0);
    assert_eq!(width(std::slice::from_ref(&none)), 30.0);
    assert_eq!(width(&[none, spacing]), 33.0);
}
