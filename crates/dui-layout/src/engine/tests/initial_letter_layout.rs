//! Drop caps (`initialLetterSize`, `initialLetterSink`). Expected values were measured in
//! Chrome 159 and 161: a 220px paragraph of 16px Arial with a 24px line height, the text
//! `Hello aa aa …` and `initial-letter` on its `::first-letter`.

use super::*;
use crate::measure::FontMetrics;
use sm::StyleProperty as P;

/// Arial's advances, vertical metrics, cap height and the ink of `H`, per em.
struct Arial;

impl TextMeasurer for Arial {
    fn measure(&mut self, text: &str, style: &TextStyle, _width: Option<f64>) -> TextMeasure {
        let size = style.font.size;
        let width = text
            .chars()
            .map(|ch| {
                size * match ch {
                    'H' => 1479.0 / 2048.0,
                    'l' => 455.0 / 2048.0,
                    ' ' => 569.0 / 2048.0,
                    _ => 1139.0 / 2048.0,
                }
            })
            .sum();
        let (ascent, descent) = (size * 0.905, size * 0.212);
        TextMeasure {
            width,
            height: style.line_height.unwrap_or(ascent + descent),
            ascent,
        }
    }

    fn first_available_font_metrics(&mut self, style: &TextStyle) -> Option<(f64, f64)> {
        Some((style.font.size * 0.905, style.font.size * 0.212))
    }

    fn font_metrics(&mut self, style: &TextStyle) -> FontMetrics {
        FontMetrics {
            cap_height: Some(style.font.size * 1467.0 / 2048.0),
            normal_line_height: Some(style.font.size * 1.15),
            ..FontMetrics::default()
        }
    }

    fn glyph_ink(&mut self, text: &str, style: &TextStyle) -> Option<(f64, f64)> {
        (text == "H").then(|| {
            let em = style.font.size / 2048.0;
            (164.0 * em, 1314.0 * em)
        })
    }
}

fn paragraph(letter: Vec<sm::StyleDeclaration>) -> BoxTree {
    let words = vec!["aa"; 24].join(" ");
    let mut cap = element(
        "p::first-letter",
        sm::GENERATED_FIRST_LETTER_TAG,
        vec![text("cap", "H")],
    );
    cap.style = letter;
    let mut p = element(
        "p",
        "p",
        vec![
            sm::Node::Element(cap),
            text("rest", &format!("ello {words}")),
        ],
    );
    p.style.extend([
        declaration(P::Width, px(220.0)),
        declaration(P::FontSize, px(16.0)),
        declaration(P::LineHeight, px(24.0)),
        declaration(P::FontFamily, keyword("Arial")),
    ]);
    let root = element("root", "div", vec![sm::Node::Element(p)]);
    layout_test_tree_with_measurer(root, &mut Arial)
}

fn number(value: f64) -> sm::StyleValue {
    sm::StyleValue::Number { value }
}

fn drop_cap(size: f64, sink: f64) -> BoxTree {
    paragraph(vec![
        declaration(P::InitialLetterSize, number(size)),
        declaration(P::InitialLetterSink, number(sink)),
    ])
}

/// (text start, x, y) of each line of the paragraph's text after the letter, relative to
/// the paragraph.
fn lines(tree: &BoxTree) -> Vec<(String, f64, f64)> {
    let p = box_by_id(tree, "p");
    let mut boxes = Vec::new();
    flatten_boxes(&tree.root, &mut boxes);
    let mut out: Vec<(String, f64, f64)> = boxes
        .into_iter()
        .filter(|node| node.id != "p::first-letter")
        .flat_map(|node| {
            node.text_lines.iter().map(move |line| {
                (
                    line.text.chars().take(4).collect(),
                    node.x + line.x - p.x,
                    node.y + line.y - p.y,
                )
            })
        })
        .collect();
    out.sort_by(|a, b| a.2.total_cmp(&b.2));
    out
}

#[test]
fn a_drop_cap_shortens_its_lines_by_its_ink() {
    // Chrome: the text beside an `initial-letter: 3` H starts at 46.625 on the first three
    // lines, and the fourth line starts at the content edge; the paragraph is 96px.
    let tree = drop_cap(3.0, 3.0);
    let lines = lines(&tree);
    assert!(lines.len() >= 4, "{lines:?}");
    for (_, x, _) in &lines[..3] {
        assert!((x - 46.625).abs() < 0.1, "{lines:?}");
    }
    assert!(lines[3].1.abs() < 0.05, "{lines:?}");
    let p = box_by_id(&tree, "p");
    assert!((p.height - 96.0).abs() < 0.05, "{p:?}");
    let letter = box_by_id(&tree, "p::first-letter");
    let fragment = &letter.text_lines[0];
    // The cap height spans two lines and the paragraph's cap height: 83.0px Arial.
    assert!(
        (fragment.style.font.size - 83.0).abs() < 0.1,
        "{fragment:?}"
    );
    // Its ink is flush with the content edge and its baseline is on the third line's.
    assert!(
        (letter.x + fragment.x + 164.0 * 83.0 / 2048.0).abs() < 0.1,
        "{letter:?}"
    );
    let baseline = letter.y + fragment.y + fragment.baseline - p.y;
    // Chrome's ink ends on pixel row 65: line baselines are whole pixels.
    assert!((baseline - 65.0).abs() < 0.1, "{baseline}");
}

#[test]
fn a_raised_drop_cap_moves_the_text_down() {
    // Chrome: `initial-letter: 3 1` moves the text 48px and shortens one line; the
    // paragraph grows to 120px. `2.5` (sink 2) moves it 12px.
    let tree = drop_cap(3.0, 1.0);
    let raised = lines(&tree);
    assert!((raised[0].2 - 48.0).abs() < 0.1, "{raised:?}");
    assert!((raised[0].1 - 46.625).abs() < 0.1, "{raised:?}");
    assert!(raised[1].1.abs() < 0.05, "{raised:?}");
    let p = box_by_id(&tree, "p");
    assert!(
        (p.height - 120.0).abs() < 0.05,
        "{raised:?} {:?} {}",
        p.padding,
        p.height
    );
    let letter = box_by_id(&tree, "p::first-letter");
    let fragment = &letter.text_lines[0];
    let baseline = letter.y + fragment.y + fragment.baseline - p.y;
    assert!((baseline - 65.0).abs() < 0.1, "{baseline} {letter:?}");
    let half = paragraph(vec![declaration(P::InitialLetterSize, number(2.5))]);
    assert!((lines(&half)[0].2 - 12.0).abs() < 0.1, "{:?}", lines(&half));
}
