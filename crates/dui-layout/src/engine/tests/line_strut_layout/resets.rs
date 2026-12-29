//! The Flutter reset probe uses 100-point faces with a zero line gap.
//! The glyphs keep their face when only the empty strut changes.

use super::*;
use crate::measure::FontMetrics;
use sm::StyleProperty as P;

struct Gapless(Faces);

impl TextMeasurer for Gapless {
    fn inner(&mut self) -> Option<&mut dyn TextMeasurer> {
        Some(&mut self.0)
    }

    fn measure(&mut self, text: &str, style: &TextStyle, width: Option<f64>) -> TextMeasure {
        self.0.measure(text, style, width)
    }

    fn font_metrics(&mut self, style: &TextStyle) -> FontMetrics {
        FontMetrics {
            normal_line_height: self
                .first_available_font_metrics(style)
                .map(|(ascent, descent)| ascent + descent),
            ..FontMetrics::default()
        }
    }
}

fn check(settings: &[(P, sm::StyleValue)], advance: f64, first: f64, origin: f64) {
    for width in [390., 1440.] {
        let mut root = sized_text_root("root", "xxxx\nxxx\nxx", width);
        root.style.extend([
            declaration(P::WhiteSpace, word("pre-wrap")),
            declaration(P::FontSize, px(100.)),
            declaration(P::LineHeight, number(1.5)),
            declaration(P::LeadingDistribution, number(0.5)),
            declaration(P::FontMetricsRounding, word("line-from-bottom")),
            declaration(P::LineStrutMode, word("exact")),
            declaration(P::LineStrutFontFamily, word("\"Dui Strut\"")),
            declaration(P::LineStrutFontSize, px(100.)),
            declaration(P::LineStrutLineHeight, word("normal")),
            declaration(P::LineStrutLeading, number(0.)),
        ]);
        for (property, value) in settings {
            root.style.push(declaration(*property, value.clone()));
        }
        let mut faces = Gapless(Faces(DeterministicTextMeasurer::default()));
        let tree = layout_test_tree_with_measurer(root, &mut faces);
        let node = box_by_id(&tree, "root");
        assert_eq!(node.height, 3. * advance);
        assert_eq!(node.text_lines.len(), 3);
        for (i, line) in node.text_lines.iter().enumerate() {
            let top = advance * i as f64;
            assert!((line.metric_baseline() - top - first).abs() < 0.001);
            assert_eq!(line.baseline, top + origin);
            assert!(!line.style.font.italic);
            assert_eq!(line.style.font.weight, 400.);
        }
    }
}

#[test]
fn a_strut_reset_replaces_a_previous_number_or_face() {
    let regular = |settings: &[(P, sm::StyleValue)]| check(settings, 103., 82.299927, 82.);
    for (property, old, reset) in [
        (P::LineStrutFontStyle, word("italic"), word("normal")),
        (P::LineStrutFontWeight, number(700.), number(400.)),
        (P::LineStrutLineHeight, number(1.5), word("normal")),
        (P::LineStrutLeading, number(0.3), word("font")),
    ] {
        regular(&[(property, old), (property, reset)]);
    }
    check(
        &[(P::LineStrutFontStyle, word("italic"))],
        125.,
        83.700562,
        84.,
    );
    check(
        &[(P::LineStrutFontWeight, number(700.))],
        125.,
        100.700378,
        101.,
    );
}

#[test]
fn proportional_strut_moves_ink_within_the_same_line_advance() {
    let mut settings = vec![
        (P::LineStrutLineHeight, number(1.5)),
        (P::LineStrutLeadingDistribution, number(0.5)),
    ];
    check(&settings, 150., 105.799866, 106.);
    settings.push((P::LineStrutLeadingDistribution, word("proportional")));
    check(&settings, 150., 119.854225, 120.);
}
