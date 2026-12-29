//! Form controls on the baseline of their line, for measurers with and without an interface to
//! raw font metrics.
//!
//! The expected places are CSS 2.1 §10.8.1 by hand. Every measurer here gives the font a rounded
//! ascent of 13 and descent of 3 px, so the baseline of a box of height `h` with its text in the
//! middle is `h / 2 + 5` from its top. Chrome 159 gives the fields of the login page in #2246 the
//! same 32 px for the line and for the field.

use super::*;
use sm::StyleProperty as P;

/// Knows a shaped run, and no font on its own.
struct ShapedOnly;

impl TextMeasurer for ShapedOnly {
    fn measure(&mut self, text: &str, style: &TextStyle, width: Option<f64>) -> TextMeasure {
        BrowserRoundedMetricsMeasurer.measure(text, style, width)
    }

    fn shaped_font_metrics(&mut self, _: &str, _: &TextStyle) -> Option<(f64, f64)> {
        Some((13.4, 2.6))
    }
}

/// Is responsible for a font whose metrics it cannot read.
struct Unreadable(DeterministicTextMeasurer);

impl TextMeasurer for Unreadable {
    fn measure(&mut self, text: &str, style: &TextStyle, width: Option<f64>) -> TextMeasure {
        self.0.measure(text, style, width)
    }

    fn first_available_font_metrics_unknown_reason(&mut self, _: &TextStyle) -> Option<String> {
        Some("no metrics in this test".to_owned())
    }
}

fn control(id: &str, kind: &str, (width, height): (f64, f64)) -> sm::Node {
    let mut control = styled(
        id,
        "input",
        vec![
            (P::Display, keyword("inline-block")),
            (P::BoxSizing, keyword("border-box")),
            (P::Width, px(width)),
            (P::Height, px(height)),
            (P::PaddingTop, px(4.0)),
            (P::PaddingBottom, px(4.0)),
        ],
        Vec::new(),
    );
    string_prop(&mut control, "type", kind);
    sm::Node::Element(control)
}

/// A block of 14 px text with this line height.
fn line(line_height: f64, children: Vec<sm::Node>, measurer: &mut dyn TextMeasurer) -> BoxTree {
    let style = vec![
        (P::Width, px(400.0)),
        (P::FontSize, px(14.0)),
        (P::LineHeight, px(line_height)),
    ];
    let block = styled("block", "div", style, children);
    let root = element("root", "div", vec![sm::Node::Element(block)]);
    layout_test_tree_facts_with(root, measurer).0
}

fn measurers() -> [(&'static str, Box<dyn TextMeasurer>); 3] {
    [
        ("no metrics", Box::new(DeterministicTextMeasurer::default())),
        ("shaped run", Box::new(ShapedOnly)),
        ("raw metrics", Box::new(BrowserRoundedMetricsMeasurer)),
    ]
}

#[test]
fn a_field_and_its_line_are_equally_high() {
    for (name, mut measurer) in measurers() {
        for kind in ["email", "password"] {
            let tree = line(
                20.0,
                vec![control("field", kind, (200.0, 32.0))],
                &mut *measurer,
            );
            let field = box_by_id(&tree, "field");
            assert_eq!((field.y, field.height), (0.0, 32.0), "{name}: {field:?}");
            assert_eq!(box_by_id(&tree, "block").height, 32.0, "{name}");
            assert!(field.unresolved.is_empty(), "{name}: {field:?}");
        }
    }
}

#[test]
fn a_field_stands_in_the_middle_of_a_taller_line() {
    for (name, mut measurer) in measurers() {
        let tree = line(
            48.0,
            vec![control("field", "text", (200.0, 32.0))],
            &mut *measurer,
        );
        assert_eq!(box_by_id(&tree, "field").y, 8.0, "{name}");
        assert_eq!(box_by_id(&tree, "block").height, 48.0, "{name}");
    }
}

/// The text beside a field is on the baseline of the field, 16 + 5 from the top of the line, and
/// a check box stands on that baseline.
#[test]
fn text_and_a_check_box_share_the_baseline_of_a_field() {
    for (name, mut measurer) in measurers() {
        let tree = line(
            20.0,
            vec![
                control("check", "checkbox", (16.0, 16.0)),
                text("label", "Remember"),
                control("field", "text", (200.0, 32.0)),
            ],
            &mut *measurer,
        );
        let block = box_by_id(&tree, "block");
        assert_eq!(block.height, 32.0, "{name}");
        assert_eq!(block.text_lines[0].baseline, 21.0, "{name}");
        assert_eq!(box_by_id(&tree, "field").y, 0.0, "{name}");
        assert_eq!(box_by_id(&tree, "check").y, 5.0, "{name}");
    }
}

#[test]
fn a_font_that_cannot_be_read_leaves_the_place_of_the_field_unproven() {
    let mut measurer = Unreadable(DeterministicTextMeasurer::default());
    let children = vec![
        control("field", "text", (200.0, 32.0)),
        control("check", "checkbox", (16.0, 16.0)),
    ];
    let tree = line(20.0, children, &mut measurer);
    assert_eq!(
        box_by_id(&tree, "field").unresolved,
        ["controlBaseline: no metrics in this test"]
    );
    assert!(box_by_id(&tree, "check").unresolved.is_empty());
}
