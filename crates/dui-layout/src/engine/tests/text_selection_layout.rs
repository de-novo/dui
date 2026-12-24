//! Where a selection is highlighted. `auto` follows Chrome 161, measured with a DOM `Range`;
//! the other keywords follow Flutter's `BoxHeightStyle`
//! (https://api.flutter.dev/flutter/dart-ui/BoxHeightStyle.html) and `BoxWidthStyle`
//! (https://api.flutter.dev/flutter/dart-ui/BoxWidthStyle.html).
use super::*;
use crate::engine::{
    BoxNode, BoxTree, SelectionBox, TextLineFragment, TextSelectionBoxes, layout_model,
    text_selection_boxes,
};
use sm::StyleProperty as P;

const TEXT: &str = "Hello world here and";

/// A 20px paragraph with a 40px line height: at 130px wide its lines are "Hello world" and
/// "here and", at 90px "Hello", "world" and "here and".
fn paragraph(wide: f64, style: Vec<(P, sm::StyleValue)>) -> sm::Element {
    let mut out = element("p", "div", vec![text("p/text", TEXT)]);
    out.style.extend(
        [
            (P::FontSize, px(20.0)),
            (P::LineHeight, px(40.0)),
            (P::Width, px(wide)),
        ]
        .into_iter()
        .chain(style)
        .map(|(property, value)| declaration(property, value)),
    );
    out
}

fn select(root: sm::Element, (start, end): (usize, usize)) -> (BoxTree, TextSelectionBoxes) {
    let mut model = test_model(root);
    let point = |offset| sm::TextPoint {
        node: "p/text".to_owned(),
        offset,
    };
    model.text_selection = Some(sm::TextSelection {
        start: point(start),
        end: point(end),
    });
    let input = LayoutInput {
        component: "component".to_owned(),
        width: 500.0,
        height: 500.0,
        root_font_size: None,
        font_scale: None,
        zoom: None,
        color_scheme: None,
    };
    let mut measurer = DeterministicTextMeasurer::default();
    let tree = layout_model(&model, &input, &mut measurer).expect("layout");
    let boxes = text_selection_boxes(&model, &input, &tree, &mut measurer);
    (tree, boxes)
}

fn width(text: &str) -> f64 {
    let style = TextStyle {
        font: crate::measure::TextFont {
            size: 20.0,
            ..crate::measure::TextFont::default()
        },
        ..TextStyle::default()
    };
    DeterministicTextMeasurer::default()
        .measure(text, &style, None)
        .width
}

fn lines(tree: &BoxTree) -> Vec<TextLineFragment> {
    fn find<'a>(node: &'a BoxNode, id: &str) -> Option<&'a BoxNode> {
        if node.id == id {
            return Some(node);
        }
        node.children.iter().find_map(|child| find(child, id))
    }
    find(&tree.root, "p")
        .expect("the paragraph")
        .text_lines
        .clone()
}

fn highlights(boxes: &TextSelectionBoxes) -> Vec<SelectionBox> {
    assert_eq!(boxes.unresolved, Vec::new());
    boxes.boxes.get("p").cloned().unwrap_or_default()
}

#[test]
fn auto_covers_the_line_box_and_the_selected_advances_with_the_hanging_space() {
    let (tree, boxes) = select(paragraph(130.0, Vec::new()), (3, 14));
    let shown = lines(&tree);
    let texts: Vec<_> = shown.iter().map(|line| line.text.as_str()).collect();
    assert_eq!(texts, ["Hello world", "here and"]);
    let found = highlights(&boxes);
    assert_eq!(found.len(), 2);
    let (first, second) = (&shown[0], &shown[1]);
    // "lo world" and the space the wrap collapsed after it.
    assert_eq!(found[0].fragment, 0);
    assert_eq!(found[0].glyphs.0, first.x + width("Hel"));
    assert_eq!(
        found[0].glyphs.1,
        first.x + width(TEXT.get(..11).unwrap_or_default())
    );
    assert_eq!(found[0].right, found[0].glyphs.1 + width(" "));
    assert_eq!((found[0].top, found[0].bottom), (first.y, first.y + 40.0));
    // "he"
    assert_eq!(
        (found[1].left, found[1].right),
        (second.x, second.x + width("he"))
    );
    assert_eq!((found[1].top, found[1].bottom), (second.y, second.y + 40.0));
}

#[test]
fn nothing_is_highlighted_without_a_selection() {
    let mut model = test_model(paragraph(130.0, Vec::new()));
    model.text_selection = None;
    let input = LayoutInput {
        component: "component".to_owned(),
        width: 500.0,
        height: 500.0,
        root_font_size: None,
        font_scale: None,
        zoom: None,
        color_scheme: None,
    };
    let mut measurer = DeterministicTextMeasurer::default();
    let tree = layout_model(&model, &input, &mut measurer).expect("layout");
    assert_eq!(
        text_selection_boxes(&model, &input, &tree, &mut measurer),
        TextSelectionBoxes::default()
    );
}

/// The selection of all three lines with `selectionHighlightHeight: height`.
fn heights(height: &str) -> (Vec<TextLineFragment>, Vec<(f64, f64)>) {
    let (tree, boxes) = select(
        paragraph(90.0, vec![(P::SelectionHighlightHeight, keyword(height))]),
        (0, TEXT.len()),
    );
    let found = highlights(&boxes)
        .iter()
        .map(|found| (found.top, found.bottom))
        .collect();
    (lines(&tree), found)
}

#[test]
fn glyphs_runs_from_the_font_ascent_to_its_descent() {
    // `tight`: "Provide tight bounding boxes that fit heights per run."
    let (shown, found) = heights("glyphs");
    // The deterministic measurer has no font tables; its probe gives the ascent and descent.
    let probe = DeterministicTextMeasurer::default().measure(
        " ",
        &TextStyle {
            line_height: None,
            ..shown[0].style.clone()
        },
        None,
    );
    let (ascent, descent) = (probe.ascent, probe.height - probe.ascent);
    let expected: Vec<_> = shown
        .iter()
        .map(|line| (line.baseline - ascent, line.baseline + descent))
        .collect();
    assert_eq!(found, expected);
}

#[test]
fn line_spacing_goes_half_above_and_half_below_except_at_the_paragraph_ends() {
    // `includeLineSpacingMiddle`: "Line spacing is not included above the first line and
    // below the last line".
    let (_, tight) = heights("tallest-glyph");
    let (_, middle) = heights("line");
    let (_, top) = heights("line-from-top");
    let (_, bottom) = heights("line-to-bottom");
    assert_eq!(tight.len(), 3);
    let gap = |upper: usize| tight[upper + 1].0 - tight[upper].1;
    assert!(gap(0) > 0.0);
    assert_eq!(middle[0], (tight[0].0, tight[0].1 + gap(0) / 2.0));
    assert_eq!(
        middle[1],
        (tight[1].0 - gap(0) / 2.0, tight[1].1 + gap(1) / 2.0)
    );
    assert_eq!(middle[2], (tight[2].0 - gap(1) / 2.0, tight[2].1));
    assert_eq!(
        top,
        [tight[0], (tight[0].1, tight[1].1), (tight[1].1, tight[2].1)]
    );
    assert_eq!(
        bottom,
        [(tight[0].0, tight[1].0), (tight[1].0, tight[2].0), tight[2]]
    );
}

#[test]
fn strut_is_the_paragraph_strut_around_each_baseline() {
    // `strut`: the strut of the paragraph; the model's paragraph strut is its CSS strut,
    // its 40px line height around the font's ascent and descent, the same on every line.
    let (shown, found) = heights("strut");
    assert_eq!(found.len(), 3);
    let above = shown[0].baseline - found[0].0;
    for (line, (top, bottom)) in shown.iter().zip(found) {
        assert!((line.baseline - top - above).abs() < 1e-9);
        assert!((bottom - top - 40.0).abs() < 1e-9);
    }
}

#[test]
fn widest_line_reaches_the_widest_line_on_lines_the_selection_runs_past() {
    // `BoxWidthStyle.max`: "Adds up to two additional boxes as needed at the beginning and/or
    // end of each line so that the widths of the boxes in line are the same width as the
    // widest line in the paragraph."
    let (tree, boxes) = select(
        paragraph(
            90.0,
            vec![(P::SelectionHighlightWidth, keyword("widest-line"))],
        ),
        (6, 18),
    );
    let shown = lines(&tree);
    let widest = shown
        .iter()
        .map(|line| line.x + line.width)
        .fold(f64::NEG_INFINITY, f64::max);
    let found = highlights(&boxes);
    let rights: Vec<_> = found.iter().map(|found| found.right).collect();
    // "world" and its hanging space reach the widest line, "here a" on the last selected line
    // keeps its own end.
    assert_eq!(rights.len(), 2);
    assert!((rights[0] - widest).abs() < 1e-9);
    assert!(rights[0] > shown[1].x + shown[1].width + width(" "));
    assert!((rights[1] - (shown[2].x + width("here a"))).abs() < 1e-9);
}

#[test]
fn an_unknown_keyword_is_reported() {
    let (_, boxes) = select(
        paragraph(
            130.0,
            vec![(P::SelectionHighlightHeight, keyword("ribbon"))],
        ),
        (0, 5),
    );
    assert!(boxes.boxes.is_empty());
    assert_eq!(boxes.unresolved.len(), 1);
}
