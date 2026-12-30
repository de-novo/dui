//! Atomic inline boxes inside each other, as KaTeX writes a formula. The expected numbers are
//! Chrome's, for 20px Liberation Mono (12px a character) and Liberation Sans on 30px lines.

use super::*;
use crate::measure::measure_with_advances;
use sm::StyleProperty as P;

/// 12px a character, and every text it was asked about.
#[derive(Default)]
struct Mono {
    asked: usize,
}

impl TextMeasurer for Mono {
    fn measure(&mut self, text: &str, style: &TextStyle, width: Option<f64>) -> TextMeasure {
        self.asked += 1;
        measure_with_advances(text, style, width, |part| {
            Some(12.0 * part.chars().count() as f64)
        })
        .expect("every character has a width")
    }
}

fn styled_span(id: &str, styles: &[(P, sm::StyleValue)], children: Vec<sm::Node>) -> sm::Element {
    let mut span = element(id, "span", children);
    let styles = styles.iter().cloned();
    span.style = styles
        .map(|(name, value)| declaration(name, value))
        .collect();
    span
}

fn line(width: f64, children: Vec<sm::Element>) -> sm::Element {
    let mut children: Vec<_> = children.into_iter().map(sm::Node::Element).collect();
    children.insert(0, text("before", "a"));
    let mut line = element("line", "p", children);
    line.style = vec![
        declaration(P::Width, px(width)),
        declaration(P::FontSize, px(20.0)),
        declaration(P::LineHeight, px(30.0)),
    ];
    line
}

/// CSS Sizing 3 §3.2: the words name a size of the contents, not the width of the line.
#[test]
fn a_content_width_of_an_inline_block_is_that_of_its_contents() {
    for (word, line_width, width, height) in [
        ("min-content", 1440.0, 36.0, 60.0),
        ("max-content", 1440.0, 72.0, 30.0),
        ("fit", 1440.0, 72.0, 30.0),
        ("min-content", 60.0, 36.0, 60.0),
        ("max-content", 60.0, 72.0, 30.0),
        ("fit", 60.0, 60.0, 60.0),
    ] {
        for padding in [0.0, 5.0] {
            let styles = [
                (P::Display, keyword("inline-block")),
                (P::BoxSizing, keyword("border-box")),
                (P::PaddingStart, px(padding)),
                (P::PaddingEnd, px(padding)),
                (P::Width, keyword(word)),
            ];
            let atomic = styled_span("box", &styles, vec![text("words", "mmm mm")]);
            let root = line(line_width, vec![atomic]);
            let tree = layout_test_tree_with_measurer(root, &mut Mono::default());
            let node = box_by_id(&tree, "box");
            // The padded box fits in the narrow line only up to the width of the line.
            let expected = if (word, line_width) == ("fit", 60.0) {
                60.0
            } else {
                width + 2.0 * padding
            };
            assert_eq!(
                (node.width, node.height),
                (expected, height),
                "{word} in {line_width} with {padding}"
            );
        }
    }
}

struct Cell {
    align: &'static str,
    height: f64,
    padding_bottom: f64,
    text: &'static str,
}

fn cell(align: &'static str, height: f64, padding_bottom: f64) -> Cell {
    Cell {
        align,
        height,
        padding_bottom,
        text: "x",
    }
}

/// How far the line's baseline is below the top of an `inline-table` with these rows.
fn table_baseline(rows: Vec<Vec<Cell>>) -> (f64, BoxTree) {
    let rows = rows.into_iter().enumerate().map(|(row, cells)| {
        let cells = cells.into_iter().enumerate().map(|(column, cell)| {
            let styles = [
                (P::Display, keyword("table-cell")),
                (P::VerticalAlign, keyword(cell.align)),
                (P::Height, px(cell.height)),
                (P::PaddingBottom, px(cell.padding_bottom)),
            ];
            let id = format!("cell-{row}-{column}");
            let words = text(&format!("text-{row}-{column}"), cell.text);
            sm::Node::Element(styled_span(&id, &styles, vec![words]))
        });
        let display = [(P::Display, keyword("table-row"))];
        sm::Node::Element(styled_span(
            &format!("row-{row}"),
            &display,
            cells.collect(),
        ))
    });
    let table = [(P::Display, keyword("inline-table"))];
    let table = styled_span("table", &table, rows.collect());
    // An empty inline-block stands on the baseline.
    let mark = [
        (P::Display, keyword("inline-block")),
        (P::Width, px(1.0)),
        (P::Height, px(1.0)),
    ];
    let root = line(600.0, vec![styled_span("mark", &mark, vec![]), table]);
    let tree = layout_test_tree_with_measurer(root, &mut Mono::default());
    let mark = box_by_id(&tree, "mark");
    let from_top = mark.y + mark.height - box_by_id(&tree, "table").y;
    (from_top, tree)
}

/// CSS 2.2 §17.5.3: a row without a cell on its baseline has it at the bottom of the lowest
/// content box, whatever text the cells hold.
#[test]
fn an_inline_table_stands_on_the_content_of_cells_without_a_baseline() {
    for (name, expected, rows) in [
        ("bottom", 40.0, vec![vec![cell("bottom", 40.0, 0.0)]]),
        ("middle", 40.0, vec![vec![cell("middle", 40.0, 0.0)]]),
        ("top", 40.0, vec![vec![cell("top", 40.0, 0.0)]]),
        (
            "the first row",
            40.0,
            vec![
                vec![cell("bottom", 40.0, 0.0)],
                vec![cell("baseline", 30.0, 0.0)],
            ],
        ),
        (
            "the lowest content",
            44.0,
            vec![vec![cell("bottom", 40.0, 7.0), cell("bottom", 40.0, 3.0)]],
        ),
        (
            "no text",
            40.0,
            vec![vec![Cell {
                text: "",
                ..cell("baseline", 40.0, 7.0)
            }]],
        ),
    ] {
        let (from_top, _) = table_baseline(rows);
        assert!((from_top - expected).abs() < 0.01, "{name}: {from_top}");
    }
}

#[test]
fn an_inline_table_stands_on_the_text_of_a_cell_on_the_baseline() {
    for rows in [
        vec![vec![cell("baseline", 40.0, 0.0)]],
        vec![vec![cell("bottom", 60.0, 0.0), cell("baseline", 40.0, 0.0)]],
    ] {
        let column = rows[0].len() - 1;
        let (from_top, tree) = table_baseline(rows);
        let words = first_line_baseline(box_by_id(&tree, &format!("cell-0-{column}")));
        let expected = words - box_by_id(&tree, "table").y;
        assert!((from_top - expected).abs() < 0.01, "{from_top} {expected}");
        assert!(from_top < 30.0, "{from_top}");
    }
}

/// Every level is laid out for its smallest, its preferred and its used width, and again in the
/// line around it. The levels inside answer that from the layouts they already have.
#[test]
fn a_level_of_nesting_adds_work_and_does_not_multiply_it() {
    let asked = |levels: usize| {
        let mut inner = vec![text("words", "mm mm")];
        for level in 0..levels {
            let styles = [(P::Display, keyword("inline-block"))];
            let around = styled_span(&format!("level-{level}"), &styles, inner);
            inner = vec![sm::Node::Element(around)];
        }
        let root = styled_span("around", &[(P::Display, keyword("inline-block"))], inner);
        let mut measurer = Mono::default();
        layout_test_tree_with_measurer(line(300.0, vec![root]), &mut measurer);
        measurer.asked
    };
    let (three, six) = (asked(3), asked(6));
    assert!(six < 3 * three, "{three} texts, then {six}");
}
