//! `scrollHeight` and `scrollWidth` of a scroll container whose rows hold text.

use super::*;
use crate::measurement::{MeasurementInputs, measurement_boxes_with_invariance};
use dui_layout::{BoxTree, EdgeSizes, TextLineFragment};

/// The ascent and descent of the font of every line, or nothing when its widths are estimates.
type ContentArea = Option<(f64, f64)>;

const FONT: ContentArea = Some((10.0, 3.0));

/// `scrollWidth` and `scrollHeight` of a 100 by 40 scroll container with one row, 100 by 60,
/// that has a padding of 8 and two lines of 22 pixels.
fn scroll_size(
    font: ContentArea,
    change: impl Fn(&mut sm::Element, &mut BoxNode, &mut NodeLayoutFacts),
) -> (Option<f64>, Option<f64>) {
    let mut row = element(
        "row",
        "p",
        vec![sm::Node::Text(sm::Text {
            id: "words".to_owned(),
            location: location(),
            parts: vec![literal("Two short\n  lines")],
        })],
    );
    let line = |line: usize, text: &str| TextLineFragment {
        line,
        text: text.to_owned(),
        x: 8.0,
        y: 8.0 + 22.0 * line as f64,
        width: 60.0,
        height: 22.0,
        baseline: 8.0 + 22.0 * line as f64 + 15.0,
        ..measured_line_box().text_lines.remove(0)
    };
    let mut row_box = test_box("row", "p", 0.0, 0.0, 100.0, 60.0, vec![]);
    row_box.padding = EdgeSizes {
        left: 8.0,
        top: 8.0,
        right: 8.0,
        bottom: 8.0,
    };
    row_box.text_lines = vec![line(0, "Two short"), line(1, "lines")];
    let mut row_fact = fact("block");
    change(&mut row, &mut row_box, &mut row_fact);

    let mut list = element("list", "div", vec![sm::Node::Element(row)]);
    xpath(&mut list, "/html[1]/body[1]/div[1]");
    let mut body = element("body", "body", vec![sm::Node::Element(list)]);
    xpath(&mut body, "/html[1]/body[1]");
    let mut html = element("html", "html", vec![sm::Node::Element(body)]);
    xpath(&mut html, "/html[1]");
    let root = sm::Node::Element(html);
    let list_box = test_box("list", "div", 0.0, 0.0, 100.0, 40.0, vec![row_box]);
    let body_box = test_box("body", "body", 0.0, 0.0, 100.0, 40.0, vec![list_box]);
    let tree = BoxTree {
        component: "root".to_owned(),
        viewport: dui_layout::Size2 {
            width: 100.0,
            height: 100.0,
        },
        root: test_box("html", "html", 0.0, 0.0, 100.0, 40.0, vec![body_box]),
    };
    let mut list_fact = fact("block");
    list_fact.overflow_x = Some("auto".to_owned());
    list_fact.overflow_y = Some("auto".to_owned());
    let facts = LayoutFacts::from([
        ("html".into(), fact("block")),
        ("body".into(), fact("block")),
        ("list".into(), list_fact),
        ("row".into(), row_fact),
    ]);
    let (boxes, _, _) = measurement_boxes_with_invariance(
        measurement_elements(&root, None, None, None),
        &MeasurementInputs {
            tree: &tree,
            facts: &facts,
            visuals: &BTreeMap::new(),
            estimated_advances_only: false,
            cascade: None,
            empty_cascade_complete: false,
            read_targets: &BTreeSet::new(),
        },
        |_, _, _| false,
        |_| font,
    );
    let list = &boxes["/html[1]/body[1]/div[1]"];
    assert_eq!(list["clientHeight"], 40.0, "the list itself is proven");
    (list["scrollWidth"].as_f64(), list["scrollHeight"].as_f64())
}

#[test]
fn text_inside_its_own_box_adds_nothing_to_the_scroll_size() {
    assert_eq!(scroll_size(FONT, |_, _, _| {}), (Some(100.0), Some(60.0)));
}

#[test]
fn a_line_with_estimated_widths_leaves_the_scroll_size_unknown() {
    assert_eq!(scroll_size(None, |_, _, _| {}), (None, None));
}

/// The letters of a font are higher than a small `line-height`.
#[test]
fn letters_taller_than_the_line_at_the_edge_leave_the_scroll_size_unknown() {
    let without_padding = |row: &mut BoxNode| {
        row.padding = EdgeSizes::default();
        row.height = 20.0;
        for line in &mut row.text_lines {
            line.x = 0.0;
            line.y = 10.0 * line.line as f64;
            line.height = 10.0;
            line.baseline = line.y + 8.0;
        }
    };
    // 8 + 10 + 3 is one pixel below the box, and 8 - 10 is two above it.
    assert_eq!(
        scroll_size(FONT, |_, row, _| without_padding(row)),
        (None, None)
    );
    assert_eq!(
        scroll_size(Some((8.0, 3.0)), |_, row, _| without_padding(row)),
        (None, None)
    );
    assert_eq!(
        scroll_size(Some((8.0, 2.0)), |_, row, _| without_padding(row)),
        (Some(100.0), Some(40.0))
    );
}

#[test]
fn a_line_that_hangs_out_below_leaves_the_scroll_size_unknown() {
    // A fixed height, lower than the lines.
    let lower = |_: &mut sm::Element, row: &mut BoxNode, _: &mut NodeLayoutFacts| row.height = 50.0;
    assert_eq!(scroll_size(FONT, lower), (None, None));
}

#[test]
fn a_word_wider_than_its_box_leaves_the_scroll_size_unknown() {
    for (x, width) in [(8.0, 93.0), (-1.0, 60.0)] {
        let wide = |_: &mut sm::Element, row: &mut BoxNode, _: &mut NodeLayoutFacts| {
            row.text_lines[1].x = x;
            row.text_lines[1].width = width;
        };
        assert_eq!(scroll_size(FONT, wide), (None, None), "{x} {width}");
    }
}

/// A last line pulled down by its own metrics, as a negative half-leading does.
#[test]
fn a_last_line_that_hangs_below_leaves_the_scroll_size_unknown() {
    let pulled = |_: &mut sm::Element, row: &mut BoxNode, _: &mut NodeLayoutFacts| {
        row.text_lines[1].height = 4.0;
        row.text_lines[1].baseline = 58.0;
    };
    assert_eq!(scroll_size(FONT, pulled), (None, None));
}

#[test]
fn contents_beside_the_text_leave_the_scroll_size_unknown() {
    let missing_line = |_: &mut sm::Element, row: &mut BoxNode, _: &mut NodeLayoutFacts| {
        row.text_lines.pop();
    };
    assert_eq!(scroll_size(FONT, missing_line), (None, None));
    let generated = |row: &mut sm::Element, _: &mut BoxNode, _: &mut NodeLayoutFacts| {
        row.generated_text = Some(Default::default());
        row.generated_boxes = Some(Default::default());
    };
    assert_eq!(scroll_size(FONT, generated), (None, None));
    let clamped = |_: &mut sm::Element, _: &mut BoxNode, fact: &mut NodeLayoutFacts| {
        fact.max_lines = Some(1);
    };
    assert_eq!(scroll_size(FONT, clamped), (None, None));
    let second_text = |row: &mut sm::Element, _: &mut BoxNode, _: &mut NodeLayoutFacts| {
        row.children.push(row.children[0].clone());
    };
    assert_eq!(scroll_size(FONT, second_text), (None, None));
}
