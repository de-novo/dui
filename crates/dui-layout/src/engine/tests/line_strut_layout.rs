use super::*;

fn number(value: f64) -> sm::StyleValue {
    sm::StyleValue::Number { value }
}

fn word(value: &str) -> sm::StyleValue {
    sm::StyleValue::Keyword {
        value: value.to_owned(),
    }
}

/// The height of two lines of 10px text with `styles` on the box.
fn two_lines(styles: &[(sm::StyleProperty, sm::StyleValue)]) -> f64 {
    let mut root = sized_text_root("root", "aa bb cc", 30.0);
    root.style
        .push(declaration(sm::StyleProperty::LineHeight, px(12.0)));
    for (property, value) in styles {
        root.style.push(declaration(*property, value.clone()));
    }
    box_by_id(&layout_test_tree(root), "root").height
}

#[test]
fn a_line_strut_of_its_own_font_is_the_least_height_of_every_line() {
    use sm::StyleProperty as P;
    assert_eq!(two_lines(&[]), 24.0);
    // StrutStyle: "fontSize * height + fontSize * leading", the leading half above and half
    // below.
    let strut = |size: f64, height: f64, leading: f64| {
        two_lines(&[
            (P::LineStrutFontSize, px(size)),
            (P::LineStrutLineHeight, number(height)),
            (P::LineStrutLeading, number(leading)),
            (P::LineStrutLeadingDistribution, number(0.5)),
        ])
    };
    assert_eq!(strut(20.0, 1.5, 0.0), 60.0);
    assert_eq!(strut(20.0, 1.0, 0.5), 60.0);
    // "No lines may be shorter than the strut": a smaller strut leaves the text's height.
    assert_eq!(strut(4.0, 1.0, 0.0), 24.0);
    // All `auto` is the block's own strut, as in CSS.
    assert_eq!(two_lines(&[(P::LineStrutLeading, number(3.0))]), 24.0);
}

#[test]
fn an_exact_line_strut_gives_every_line_its_height() {
    use sm::StyleProperty as P;
    let exact = |size: f64| {
        two_lines(&[
            (P::LineStrutFontSize, px(size)),
            (P::LineStrutLineHeight, number(1.0)),
            (P::LineStrutLeading, number(0.0)),
            (P::LineStrutLeadingDistribution, number(0.5)),
            (P::LineStrutMode, word("exact")),
        ])
    };
    // forceStrutHeight: "all lines will be laid out with the height of the strut".
    assert_eq!(exact(5.0), 10.0);
    assert_eq!(exact(20.0), 40.0);
    // The block's own strut, exact: the text's own line height.
    assert_eq!(two_lines(&[(P::LineStrutMode, word("exact"))]), 24.0);
}

#[test]
fn a_strut_of_nothing_leaves_the_line_to_its_text() {
    let mut span = element("span", "span", vec![text("small", "small")]);
    span.style
        .push(declaration(sm::StyleProperty::FontSize, px(16.0)));
    let mut root = element("root", "div", vec![sm::Node::Element(span)]);
    for (property, value) in [
        (sm::StyleProperty::FontSize, px(40.0)),
        (sm::StyleProperty::LineStrutFontSize, px(0.0)),
        (sm::StyleProperty::LineStrutLineHeight, keyword("normal")),
    ] {
        root.style.push(declaration(property, value));
    }
    let tree = layout_test_tree(root);
    assert!(tree.root.height < 25.0, "{}", tree.root.height);
}

/// Only the empty strut uses this family. The three faces have distinct
/// ascent/descent pairs in units per em, as in the Flutter 3.50.4 probe.
struct Faces(DeterministicTextMeasurer);

impl TextMeasurer for Faces {
    fn measure(&mut self, text: &str, style: &TextStyle, width: Option<f64>) -> TextMeasure {
        self.0.measure(text, style, width)
    }

    fn first_available_font_metrics(&mut self, style: &TextStyle) -> Option<(f64, f64)> {
        let font = &style.font;
        if font.family != "\"Dui Strut\"" {
            return Some((font.size * 1900. / 2048., font.size * 500. / 2048.));
        }
        let (up, down) = if font.italic {
            (837., 413.)
        } else if font.weight == 700. {
            (1007., 243.)
        } else {
            (823., 207.)
        };
        let px = |units: f64| (units * 65536. / 1000.).round() / 65536. * font.size;
        Some((px(up), px(down)))
    }
}

fn strut_lines(weight: f64, italic: bool, factor: Option<f64>, text_height: bool) -> BoxTree {
    use sm::StyleProperty as P;
    let mut root = sized_text_root("root", "Agile 47\npixel gyp\nDawn 19", 171.);
    root.style.extend([
        declaration(P::WhiteSpace, word("pre-wrap")),
        declaration(P::FontSize, px(16.)),
        declaration(P::FontMetricsRounding, word("line-from-bottom")),
        declaration(P::LineStrutMode, word("exact")),
        declaration(P::LineStrutFontFamily, word("\"Dui Strut\"")),
        declaration(
            P::LineStrutFontSize,
            px(if text_height { 21. } else { 22. }),
        ),
        declaration(P::LineStrutFontWeight, number(weight)),
        declaration(
            P::LineStrutFontStyle,
            word(if italic { "italic" } else { "normal" }),
        ),
        declaration(P::LineStrutLeading, number(0.)),
        declaration(
            P::LineStrutLineHeight,
            factor.map_or_else(|| word("normal"), number),
        ),
    ]);
    if factor.is_some() {
        root.style.push(declaration(
            P::LineStrutLeadingDistribution,
            word("proportional"),
        ));
    }
    if text_height {
        root.style.push(declaration(P::LineHeight, number(1.19)));
    }
    layout_test_tree_with_measurer(root, &mut Faces(DeterministicTextMeasurer::default()))
}

#[test]
fn line_strut_keeps_its_face_until_the_complete_line_is_rounded() {
    // Flutter TextPainter.computeLineMetrics, 390 and 1440 logical pixels.
    // Regular and bold have the same line height but paint a row apart.
    for (weight, italic, factor, advance, first, ink) in [
        (400., false, Some(1.45), 30., 23.880407, 24.),
        (700., false, Some(1.45), 30., 24.080612, 25.),
        (400., true, Some(1.47), 31., 20.800690, 21.),
        (700., false, None, 28., 22.654083, 22.),
    ] {
        let tree = strut_lines(weight, italic, factor, factor.is_some());
        let root = box_by_id(&tree, "root");
        assert_eq!(root.height, advance * 3.);
        assert_eq!(root.text_lines.len(), 3);
        for line in &root.text_lines {
            let top = line.line as f64 * advance;
            assert!((line.metric_baseline() - top - first).abs() < 0.00002);
            assert_eq!(line.baseline, top + ink);
            assert_eq!(line.style.font.weight, 400.);
            assert!(!line.style.font.italic);
        }
    }
}

mod resets;
