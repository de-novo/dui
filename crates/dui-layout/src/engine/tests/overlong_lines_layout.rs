//! `overlongLineAlign`, and a last line that runs on past the edge of its box.

use super::*;
use sm::StyleProperty as P;

/// Every letter is 10px wide.
struct Ten(DeterministicTextMeasurer);

impl TextMeasurer for Ten {
    fn measure(&mut self, text: &str, style: &TextStyle, width: Option<f64>) -> TextMeasure {
        TextMeasure {
            width: 10.0 * text.chars().count() as f64,
            ..self.0.measure(text, style, width)
        }
    }
}

/// The left edge and the text of each line that a box 50px wide shows.
fn lines(content: &str, styles: &[(P, &str)]) -> Vec<(f64, String)> {
    let mut root = element("root", "div", vec![text("t", content)]);
    root.style.extend([
        declaration(P::Display, keyword("block")),
        declaration(P::Width, px(50.0)),
        declaration(P::LineHeight, px(20.0)),
    ]);
    let own = styles.iter();
    root.style
        .extend(own.map(|(property, value)| match value.parse() {
            Ok(value) => declaration(*property, sm::StyleValue::Number { value }),
            Err(_) => declaration(*property, keyword(value)),
        }));
    let mut measurer = Ten(DeterministicTextMeasurer::default());
    let tree = layout_test_tree_with_measurer(root, &mut measurer);
    let node = box_by_id(&tree, "root");
    assert!(node.unresolved.is_empty(), "{:?}", node.unresolved);
    let mut lines: Vec<(usize, f64, String)> = Vec::new();
    for part in &node.text_lines {
        match lines.last_mut() {
            Some((line, x, shown)) if *line == part.line => {
                *x = x.min(part.x);
                shown.push_str(&part.text);
            }
            _ => lines.push((part.line, part.x, part.text.clone())),
        }
    }
    let shown = lines.into_iter();
    shown
        .map(|(_, x, shown)| (x, shown.trim_end().to_owned()))
        .collect()
}

#[test]
fn a_line_that_is_too_wide_starts_where_the_platform_puts_it() {
    let left = |direction, align, overlong| {
        let styles = [
            (P::WhiteSpace, "nowrap"),
            (P::WritingDirection, direction),
            (P::TextAlign, align),
            (P::OverlongLineAlign, overlong),
        ];
        lines("12345678", &styles)[0].0
    };
    // 80px of text in 50px.
    for (align, aligned) in [("left", 0.0), ("center", -15.0), ("right", -30.0)] {
        assert_eq!(left("ltr", align, "start"), 0.0, "{align}");
        assert_eq!(left("rtl", align, "start"), -30.0, "{align}");
        assert_eq!(left("rtl", align, "left"), 0.0, "{align}");
        assert_eq!(left("ltr", align, "aligned"), aligned, "{align}");
    }
}

#[test]
fn a_flex_box_places_a_text_that_is_too_wide_as_a_whole() {
    let left = |justify, align| {
        let styles = [
            (P::Display, "flex"),
            (P::WhiteSpace, "nowrap"),
            (P::JustifyContent, justify),
            (P::TextAlign, align),
        ];
        lines("12345678", &styles)[0].0
    };
    assert_eq!(left("center", "left"), -15.0);
    assert_eq!(left("end", "left"), -30.0);
    // At the start the text begins at the edge, however its own lines are aligned.
    assert_eq!(left("start", "center"), 0.0);
}

#[test]
fn a_line_that_fits_keeps_its_alignment() {
    for overlong in ["start", "left", "aligned"] {
        let styles = [(P::TextAlign, "right"), (P::OverlongLineAlign, overlong)];
        assert_eq!(lines("123", &styles)[0].0, 20.0, "{overlong}");
    }
}

#[test]
fn the_last_line_without_an_ellipsis_runs_on_past_the_edge() {
    let shown = |position, content| -> Vec<String> {
        let styles = [
            (P::MaxLines, "2"),
            (P::BlockEllipsis, "no-ellipsis"),
            (P::TruncationPosition, position),
        ];
        let shown = lines(content, &styles).into_iter();
        shown.map(|(_, text)| text).take(2).collect()
    };
    let content = "abcd efgh ijkl mnop";
    assert_eq!(shown("end", content), ["abcd", "efgh"]);
    assert_eq!(shown("end-filled", content), ["abcd", "efgh ijkl mnop"]);
    // Text that fits its lines breaks as before.
    assert_eq!(shown("end-filled", "abcd efgh"), ["abcd", "efgh"]);
}

#[test]
fn a_filled_last_line_has_no_space_before_its_ellipsis() {
    let shown = |align| {
        let styles = [
            (P::TextAlign, align),
            (P::MaxLines, "1"),
            (P::OverflowX, "hidden"),
            (P::OverflowY, "hidden"),
            (P::BlockEllipsis, "ellipsis"),
            (P::InlineTruncation, "ellipsis"),
            (P::TruncationPosition, "end-filled"),
        ];
        lines("abc defgh ijkl", &styles).swap_remove(0)
    };
    // Five letters fit, one of them the ellipsis.
    let text = "abc\u{2026}".to_owned();
    assert_eq!(shown("left"), (0.0, text.clone()));
    assert_eq!(shown("right"), (10.0, text));
}

/// Chrome 161: in a box of 300px, texts of 1095.3 and 4831.1 units of 1/64 px start at 9052
/// and 7184 units when centered, and at 18104 and 14368 at the right.
#[test]
fn an_aligned_line_starts_on_a_whole_layout_unit() {
    struct Units(DeterministicTextMeasurer);
    impl TextMeasurer for Units {
        fn measure(&mut self, text: &str, style: &TextStyle, width: Option<f64>) -> TextMeasure {
            TextMeasure {
                width: if text == "a" { 1095.3 } else { 4831.1 } / 64.0,
                ..self.0.measure(text, style, width)
            }
        }
    }
    for (content, align, start) in [
        ("a", "center", 9052.0),
        ("b", "center", 7184.0),
        ("a", "right", 18104.0),
        ("b", "right", 14368.0),
        ("a", "left", 0.0),
    ] {
        let mut root = element("root", "div", vec![text("t", content)]);
        root.style.extend([
            declaration(P::Display, keyword("block")),
            declaration(P::Width, px(300.0)),
            declaration(P::TextAlign, keyword(align)),
        ]);
        let mut measurer = Units(DeterministicTextMeasurer::default());
        let tree = layout_test_tree_with_measurer(root, &mut measurer);
        let line = &box_by_id(&tree, "root").text_lines[0];
        assert_eq!(line.x * 64.0, start, "{content} {align}");
    }
}
