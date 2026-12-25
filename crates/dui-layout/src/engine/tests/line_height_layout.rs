//! Line heights from the font and from the style.

use super::*;
use crate::measure::FontMetrics;

struct SmallNormalMetricsMeasurer;

impl TextMeasurer for SmallNormalMetricsMeasurer {
    fn measure(
        &mut self,
        text: &str,
        style: &TextStyle,
        _available_width: Option<f64>,
    ) -> TextMeasure {
        TextMeasure {
            width: text.chars().count() as f64 * style.font.size * 0.5,
            height: 8.0,
            ascent: 6.0,
        }
    }

    fn font_metrics(&mut self, _style: &TextStyle) -> FontMetrics {
        FontMetrics {
            normal_line_height: Some(8.0),
            ..FontMetrics::default()
        }
    }
}

#[test]
fn block_strut_normal_line_height_comes_from_the_measurer_even_below_the_fallback() {
    let model = test_model(sized_text_root("root", "normal", 100.0));
    let input = LayoutInput {
        component: "component".to_owned(),
        width: 500.0,
        height: 500.0,
        root_font_size: Some(16.0),
        font_scale: None,
        zoom: None,
        color_scheme: None,
    };
    let mut measurer = SmallNormalMetricsMeasurer;
    let tree = layout_model(&model, &input, &mut measurer).expect("layout test model");
    assert_eq!(box_by_id(&tree, "root").height, 8.0);
}

struct UnknownNormalLineHeightMeasurer {
    fallback: DeterministicTextMeasurer,
}

impl TextMeasurer for UnknownNormalLineHeightMeasurer {
    fn measure(
        &mut self,
        text: &str,
        style: &TextStyle,
        available_width: Option<f64>,
    ) -> TextMeasure {
        self.fallback.measure(text, style, available_width)
    }

    fn normal_line_height_unknown_reason(&mut self, _style: &TextStyle) -> Option<String> {
        Some("test normal line height is unproven".to_owned())
    }
}

#[test]
fn unknown_normal_line_height_marks_geometry_unproven() {
    for explicit in [None, Some(20.0)] {
        let mut root = sized_text_root("root", "normal", 100.0);
        if let Some(line_height) = explicit {
            root.style
                .push(declaration(sm::StyleProperty::LineHeight, px(line_height)));
        }
        let model = test_model(root);
        let input = LayoutInput {
            component: "component".to_owned(),
            width: 500.0,
            height: 500.0,
            root_font_size: Some(16.0),
            font_scale: None,
            zoom: None,
            color_scheme: None,
        };
        let mut measurer = UnknownNormalLineHeightMeasurer {
            fallback: DeterministicTextMeasurer::default(),
        };
        let tree = layout_model(&model, &input, &mut measurer).expect("layout test model");
        let unresolved = &box_by_id(&tree, "root").unresolved;
        assert_eq!(
            unresolved
                .iter()
                .any(|entry| entry.starts_with("lineHeight: test normal line height")),
            explicit.is_none(),
            "{unresolved:?}"
        );
    }
}

#[test]
fn text_in_an_explicit_line_height_sits_on_the_line_baseline() {
    let mut root = element("root", "div", vec![text("text", "code")]);
    root.style.extend([
        declaration(sm::StyleProperty::FontSize, px(16.0)),
        declaration(sm::StyleProperty::LineHeight, px(40.0)),
    ]);
    let input = LayoutInput {
        component: "component".to_owned(),
        width: 500.0,
        height: 500.0,
        root_font_size: Some(16.0),
        font_scale: None,
        zoom: None,
        color_scheme: None,
    };
    let tree = layout_model(
        &test_model(root),
        &input,
        &mut BrowserRoundedMetricsMeasurer,
    )
    .expect("layout");
    // Half of the 40 - 13 - 3 leading goes above the 13px ascent.
    assert_eq!(box_by_id(&tree, "root").text_lines[0].baseline, 25.0);
}

#[test]
fn a_line_height_below_the_font_size_makes_a_lower_line() {
    let mut root = element("root", "div", vec![text("text", "code")]);
    root.style.extend([
        declaration(sm::StyleProperty::FontSize, px(20.0)),
        declaration(sm::StyleProperty::LineHeight, px(11.0)),
    ]);
    let input = LayoutInput {
        component: "component".to_owned(),
        width: 500.0,
        height: 500.0,
        root_font_size: Some(16.0),
        font_scale: None,
        zoom: None,
        color_scheme: None,
    };
    let tree = layout_model(
        &test_model(root),
        &input,
        &mut BrowserRoundedMetricsMeasurer,
    )
    .expect("layout");
    let root = box_by_id(&tree, "root");
    // The -5px leading splits into -3 above the text and -2 below it.
    assert_eq!((root.height, root.text_lines[0].baseline), (11.0, 10.0));
}

/// The test SDK's Roboto Regular face in units per em. Use its unrounded font
/// metrics, so the two leading distributions have different fractional descents.
struct RobotoMetrics;

impl TextMeasurer for RobotoMetrics {
    fn measure(&mut self, text: &str, style: &TextStyle, _: Option<f64>) -> TextMeasure {
        let unit = style.font.size / 2048.0;
        TextMeasure {
            width: text.chars().count() as f64 * style.font.size * 0.5,
            height: 2400.0 * unit,
            ascent: 1900.0 * unit,
        }
    }

    fn first_available_font_metrics(&mut self, style: &TextStyle) -> Option<(f64, f64)> {
        let unit = style.font.size / 2048.0;
        Some((1900.0 * unit, 500.0 * unit))
    }
}

fn six_lines(factor: f64, scale: f64, proportional: bool, rounding: &[&str]) -> BoxTree {
    use sm::StyleProperty as P;
    let mut root = sized_text_root("root", "Hg\nHg\nHg\nHg\nHg\nHg", 140.0);
    let number = |value| sm::StyleValue::Number { value };
    root.style.extend([
        declaration(P::WhiteSpace, keyword("pre-wrap")),
        declaration(P::FontSize, px(14.0)),
        declaration(P::TextScale, number(scale)),
        declaration(P::LineHeight, number(factor)),
        declaration(
            P::LeadingDistribution,
            if proportional {
                keyword("proportional")
            } else {
                number(0.5)
            },
        ),
    ]);
    for mode in rounding {
        root.style
            .push(declaration(P::FontMetricsRounding, keyword(mode)));
    }
    // Retain the line marks used for alignment alongside the painted glyphs.
    let input = LayoutInput {
        component: "component".to_owned(),
        width: 500.0,
        height: 500.0,
        root_font_size: Some(16.0),
        font_scale: None,
        zoom: None,
        color_scheme: None,
    };
    let mut sizing = crate::engine::root_sizing::RootSizing::viewport(&input);
    sizing.line_marks = true;
    crate::turns::finish(crate::engine::layout_pass::layout_impl(
        &test_model(root),
        &input,
        &mut RobotoMetrics,
        &std::collections::BTreeSet::new(),
        true,
        sizing,
    ))
    .expect("line metrics")
    .tree
}

#[test]
fn whole_lines_keep_the_fractional_descent_after_scaling() {
    // TextPainter.computeLineMetrics, scripts/platforms/flutter-host/test/line_metrics_test.dart.
    for (factor, scale, height, even, proportional) in [
        (1.6, 1.0, 22.0, 15.585156, 17.333334),
        (1.61, 1.0, 23.0, 16.515156, 18.304167),
        (1.63, 1.25, 29.0, 20.718945, 23.057293),
    ] {
        for (by_font, first) in [(false, even), (true, proportional)] {
            let tree = six_lines(factor, scale, by_font, &["line-from-bottom"]);
            let root = box_by_id(&tree, "root");
            assert_eq!(root.text_lines.len(), 12);
            assert_eq!(root.height, 6.0 * height);
            let alphabetic: f64 = first + (14.0 * scale * factor - height);
            for line in &root.text_lines {
                let y = line.line as f64 * height;
                assert_eq!((line.y, line.height), (y, height));
                if crate::engine::atomic_baseline::is_line_mark(line) {
                    assert!((line.baseline - y - first).abs() < 0.00002, "{line:?}");
                } else {
                    assert_eq!(line.baseline, y + alphabetic.round());
                }
            }
        }
    }
}

#[test]
fn fractional_text_and_whole_baselines_keep_their_own_rounding() {
    for modes in [&[][..], &["line-from-bottom", "auto"][..]] {
        let tree = six_lines(1.6, 1.0, false, modes);
        let last = box_by_id(&tree, "root")
            .text_lines
            .iter()
            .rfind(|line| !line.text.is_empty())
            .expect("last text");
        assert!(close(last.height, 22.4));
        assert!(close(last.baseline, 5.0 * 22.4 + 15.985156));
    }
    let tree = six_lines(1.6, 1.0, true, &["line-from-bottom", "line"]);
    let last = box_by_id(&tree, "root")
        .text_lines
        .iter()
        .rfind(|line| !line.text.is_empty())
        .expect("last text");
    assert_eq!((last.height, last.baseline), (22.0, 128.0));
}

#[test]
fn css_line_height_advances_by_the_fractional_height() {
    use sm::StyleProperty as P;
    let mut root = sized_text_root("root", "Hg\nHg\nHg\nHg\nHg\nHg", 140.0);
    root.style.extend([
        declaration(P::WhiteSpace, keyword("pre-wrap")),
        declaration(P::FontSize, px(14.0)),
        declaration(P::LineHeight, sm::StyleValue::Number { value: 1.6 }),
    ]);
    let tree = layout_test_tree_with_measurer(root, &mut RobotoMetrics);
    let lines = &box_by_id(&tree, "root").text_lines;
    assert_eq!(lines.len(), 6);
    for (i, line) in lines.iter().enumerate() {
        assert!(close(line.height, 22.4));
        assert!(close(line.baseline, 16.0 + i as f64 * 22.4));
    }
}
