use dui_core::source_model as sm;
use dui_layout::{
    BoxNode, FontMetrics, LayoutInput, TextMeasure, TextMeasurer, TextStyle, layout_model,
};
use serde::Deserialize;
use std::collections::BTreeMap;

const MODEL_JSON: &str = include_str!("fixtures/list-markers/expanded-model.json");
const REFERENCE_JSON: &str = include_str!("fixtures/list-markers/chrome-reference.json");
const TOLERANCE: f64 = 0.011;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Reference {
    viewport: Viewport,
    font_metrics: Vec<ReferenceFontMetrics>,
    text_widths: Vec<ReferenceTextWidth>,
    cases: Vec<ReferenceCase>,
}

#[derive(Deserialize)]
struct Viewport {
    width: f64,
    height: f64,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReferenceFontMetrics {
    size: f64,
    ascent: f64,
    descent: f64,
    normal_line_height: f64,
}

#[derive(Deserialize)]
struct ReferenceTextWidth {
    text: String,
    size: f64,
    width: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReferenceCase {
    id: String,
    item: ReferenceRect,
    content: ReferenceRect,
    first_line_baseline: f64,
    marker: Option<ReferenceMarker>,
}

#[derive(Deserialize)]
struct ReferenceRect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

#[derive(Deserialize)]
struct ReferenceMarker {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

struct ReferenceTextMeasurer {
    widths: BTreeMap<(u64, String), f64>,
    fonts: BTreeMap<u64, ReferenceFontMetrics>,
}

impl ReferenceTextMeasurer {
    fn new(reference: &Reference) -> Self {
        Self {
            widths: reference
                .text_widths
                .iter()
                .map(|entry| ((entry.size.to_bits(), entry.text.clone()), entry.width))
                .collect(),
            fonts: reference
                .font_metrics
                .iter()
                .map(|entry| (entry.size.to_bits(), *entry))
                .collect(),
        }
    }

    fn font(&self, style: &TextStyle) -> ReferenceFontMetrics {
        self.fonts
            .get(&style.font.size.to_bits())
            .copied()
            .unwrap_or_else(|| panic!("missing reference font metrics for {}px", style.font.size))
    }

    fn width(&self, text: &str, style: &TextStyle) -> f64 {
        if text.is_empty() {
            return 0.0;
        }
        self.widths
            .get(&(style.font.size.to_bits(), text.to_owned()))
            .copied()
            .unwrap_or_else(|| {
                panic!(
                    "missing reference text width for {text:?} at {}px",
                    style.font.size
                )
            })
    }
}

impl TextMeasurer for ReferenceTextMeasurer {
    fn measure(
        &mut self,
        text: &str,
        style: &TextStyle,
        _available_width: Option<f64>,
    ) -> TextMeasure {
        let font = self.font(style);
        TextMeasure {
            width: self.width(text, style),
            height: style.line_height.unwrap_or(font.normal_line_height),
            ascent: font.ascent,
        }
    }

    fn shaped_font_metrics(&mut self, _text: &str, style: &TextStyle) -> Option<(f64, f64)> {
        // The leading of the font is part of these, as the trait asks for.
        let font = self.font(style);
        Some((font.ascent, font.normal_line_height - font.ascent))
    }

    fn first_available_font_metrics(&mut self, style: &TextStyle) -> Option<(f64, f64)> {
        let font = self.font(style);
        Some((font.ascent, font.descent))
    }

    fn font_metrics(&mut self, style: &TextStyle) -> FontMetrics {
        FontMetrics {
            normal_line_height: Some(self.font(style).normal_line_height),
            ..FontMetrics::default()
        }
    }
}

fn find_box<'a>(node: &'a BoxNode, id: &str) -> Option<&'a BoxNode> {
    if node.id == id {
        return Some(node);
    }
    node.children.iter().find_map(|child| find_box(child, id))
}

fn assert_close(actual: f64, expected: f64, label: &str) {
    assert!(
        (actual - expected).abs() <= TOLERANCE,
        "{label}: actual {actual}, expected {expected}, difference {}",
        actual - expected
    );
}

#[test]
fn list_marker_geometry_matches_the_committed_reference() {
    let model: sm::SourceModel = serde_json::from_str(MODEL_JSON).expect("fixture model parses");
    let reference: Reference =
        serde_json::from_str(REFERENCE_JSON).expect("reference fixture parses");
    let input = LayoutInput {
        component: "list-marker-fixture".to_owned(),
        width: reference.viewport.width,
        height: reference.viewport.height,
        root_font_size: Some(16.0),
        font_scale: None,
        zoom: None,
        color_scheme: None,
    };
    let mut measurer = ReferenceTextMeasurer::new(&reference);
    let tree = layout_model(&model, &input, &mut measurer).expect("fixture lays out");

    for expected in &reference.cases {
        let item = find_box(&tree.root, &expected.id)
            .unwrap_or_else(|| panic!("missing item box {}", expected.id));
        assert_close(item.x, expected.item.x, &format!("{} item x", expected.id));
        assert_close(item.y, expected.item.y, &format!("{} item y", expected.id));
        assert_close(
            item.width,
            expected.item.width,
            &format!("{} item width", expected.id),
        );
        assert_close(
            item.height,
            expected.item.height,
            &format!("{} item height", expected.id),
        );

        let content = item
            .text_lines
            .iter()
            .find(|fragment| !fragment.list_marker)
            .unwrap_or_else(|| panic!("missing item text fragment {}", expected.id));
        assert_close(
            content.x,
            expected.content.x,
            &format!("{} content x", expected.id),
        );
        assert_close(
            content.width,
            expected.content.width,
            &format!("{} content width", expected.id),
        );
        let first_line_baseline = item
            .text_lines
            .iter()
            .filter(|fragment| fragment.line == 0)
            .map(|fragment| fragment.baseline)
            .fold(0.0, f64::max);
        assert_close(
            first_line_baseline,
            expected.first_line_baseline,
            &format!("{} first-line baseline", expected.id),
        );

        let marker = find_box(&tree.root, &format!("{}::marker", expected.id));
        match (&expected.marker, marker) {
            (Some(expected_marker), Some(marker)) => {
                assert_close(
                    marker.x - item.x,
                    expected_marker.x,
                    &format!("{} marker x", expected.id),
                );
                assert_close(
                    marker.y - item.y,
                    expected_marker.y,
                    &format!("{} marker y", expected.id),
                );
                assert_close(
                    marker.width,
                    expected_marker.width,
                    &format!("{} marker width", expected.id),
                );
                assert_close(
                    marker.height,
                    expected_marker.height,
                    &format!("{} marker height", expected.id),
                );
            }
            (None, None) => {}
            (expected_marker, marker) => panic!(
                "{} marker presence mismatch: reference {:?}, layout {:?}",
                expected.id,
                expected_marker.is_some(),
                marker.is_some()
            ),
        }
    }
}
