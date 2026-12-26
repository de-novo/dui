//! Text that is fitted to its box in a font whose advances do not shrink evenly with its size,
//! as in the system fonts of Apple.

use super::*;
use sm::StyleProperty as P;

/// Every letter is half as wide as the font is large, and a tenth of a pixel wider for each
/// pixel that the font is smaller than 20.
struct Uneven(DeterministicTextMeasurer);

impl TextMeasurer for Uneven {
    fn measure(&mut self, text: &str, style: &TextStyle, width: Option<f64>) -> TextMeasure {
        let size = style.font.size;
        let letter = size / 2.0 + (20.0 - size).max(0.0) / 10.0;
        TextMeasure {
            width: letter * text.chars().count() as f64,
            ..self.0.measure(text, style, width)
        }
    }
}

type Styles<'a> = &'a [(P, sm::StyleValue)];

fn laid_out(id: &str, content: &str, styles: Styles<'_>) -> BoxNode {
    let mut root = element(id, "div", vec![text("t", content)]);
    root.style.extend([
        declaration(P::Display, keyword("block")),
        declaration(P::FontSize, px(20.0)),
        declaration(P::LineHeight, sm::StyleValue::Number { value: 1.25 }),
    ]);
    let own = styles.iter().cloned();
    root.style
        .extend(own.map(|(property, value)| declaration(property, value)));
    let mut measurer = Uneven(DeterministicTextMeasurer::default());
    let tree = layout_test_tree_with_measurer(root, &mut measurer);
    let node = box_by_id(&tree, id).clone();
    assert!(node.unresolved.is_empty(), "{:?}", node.unresolved);
    node
}

/// A label of one line that shrinks to `least` percent of its size.
fn label(content: &str, width: f64, least: f64, more: Styles<'_>) -> BoxNode {
    let percent = |value| sm::StyleValue::Length {
        value,
        unit: sm::LengthUnit::Percent,
    };
    let mut styles = vec![
        (P::Width, px(width)),
        (P::MaxLines, sm::StyleValue::Number { value: 1.0 }),
        (P::TextFit, keyword("grow-shrink")),
        (P::TextFitMinimumSize, percent(least)),
        (P::TextFitMaximumSize, percent(100.0)),
    ];
    styles.extend(more.iter().cloned());
    laid_out("root", content, &styles)
}

fn size(node: &BoxNode) -> f64 {
    node.text_lines[0].style.font.size
}

#[test]
fn fitted_text_is_as_wide_as_its_font_sets_it_at_the_smaller_size() {
    // Ten letters are 100px wide at 20px. Evenly smaller they would be 83.75px wide at
    // 16.75px, but the font sets them 87px wide there and 84px wide at 16px.
    let node = label("1234567890", 84.0, 50.0, &[]);
    assert_eq!((size(&node), node.text_lines[0].width), (16.0, 84.0));
    assert_eq!(size(&label("1234567890", 100.0, 50.0, &[])), 20.0);
}

#[test]
fn the_smallest_size_is_a_whole_quarter_of_a_pixel() {
    // 11.9px and 12.65px, as `UILabel` and SwiftUI round them.
    let of = |from: f64, least| {
        size(&label(
            "1234567890",
            10.0,
            least,
            &[(P::FontSize, px(from))],
        ))
    };
    assert_eq!((of(17.0, 70.0), of(23.0, 55.0)), (12.0, 12.75));
}

#[test]
fn text_that_is_still_too_wide_is_cut_at_its_smallest_size() {
    let node = label(
        "1234567890",
        60.0,
        80.0,
        &[
            (P::OverflowX, keyword("hidden")),
            (P::OverflowY, keyword("hidden")),
            (P::BlockEllipsis, keyword("ellipsis")),
            (P::InlineTruncation, keyword("ellipsis")),
            (P::TruncationPosition, keyword("end-filled")),
        ],
    );
    let shown: String = node.text_lines.iter().map(|line| &*line.text).collect();
    // At 16px each letter and the ellipsis are 8.4px wide.
    assert_eq!((size(&node), shown.as_str()), (16.0, "123456\u{2026}"));
}

#[test]
fn fitted_text_that_does_not_wrap_has_the_height_of_its_size() {
    let node = label(
        "1234567890",
        84.0,
        50.0,
        &[(P::WhiteSpace, keyword("nowrap"))],
    );
    assert_eq!((size(&node), node.height), (16.0, 20.0));
}

#[test]
fn align_content_moves_the_text_of_a_block() {
    let top = |align: &str, height: f64| {
        let styles = [
            (P::Width, px(200.0)),
            (P::Height, px(height)),
            (P::AlignContent, keyword(align)),
        ];
        laid_out("root", "12345", &styles).text_lines[0].y
    };
    assert_eq!(
        ["start", "center", "end"].map(|align| top(align, 100.0)),
        [0.0, 37.5, 75.0]
    );
    // Text that is taller than its box starts at the top.
    assert_eq!(top("center", 10.0), 0.0);
}

#[test]
fn a_fit_step_is_added_to_the_minimum_before_scaling() {
    let fitted = |width, step| {
        let node = label(
            "1234567890",
            width,
            50.0,
            &[
                (P::FontSize, px(14.0)),
                (P::TextFitMinimumSize, px(10.0)),
                (P::TextFitMaximumSize, px(60.0)),
                (P::TextFitStep, px(step)),
            ],
        );
        size(&node)
    };
    assert_eq!(fitted(100.0, 1.0), 20.0);
    assert_eq!(fitted(102.5, 0.5), 20.5);
    assert_eq!(fitted(102.5, 1.0), 20.0);
    assert_eq!(fitted(105.0, 7.0), 17.0);
}
