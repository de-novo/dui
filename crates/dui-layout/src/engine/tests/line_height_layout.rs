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
