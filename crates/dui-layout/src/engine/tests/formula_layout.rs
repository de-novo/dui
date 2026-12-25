//! Formulas of MathML laid out as a whole: in a line, on lines of their own and in tables.

use super::{
    box_by_id, declaration, displayed, element, keyword, layout_test_tree_facts_with,
    layout_test_tree_with_measurer, length, px, text,
};
use crate::{
    engine::{BoxNode, BoxTree},
    math_font::{MathConstants, MathInk},
    math_sign::{Sign, SignAxis, SignGlyph, SignPart, SignVariant},
    measure::{TextMeasure, TextMeasurer, TextStyle},
};
use dui_core::source_model::{self as sm, StyleProperty as P};

/// Every character is half as wide as the font size and its ink 0.6 of it high; `g` also
/// reaches 0.2 of it below the baseline.
struct Inked;

impl TextMeasurer for Inked {
    fn measure(&mut self, text: &str, style: &TextStyle, _: Option<f64>) -> TextMeasure {
        let size = style.font.size;
        let height = style.line_height.unwrap_or(size);
        TextMeasure {
            width: text.chars().count() as f64 * size / 2.0,
            height,
            ascent: (height - size) / 2.0 + size * 0.8,
        }
    }

    fn math_constants(&mut self, style: &TextStyle) -> Option<MathConstants> {
        let part = |of_size: f64| style.font.size * of_size;
        Some(MathConstants {
            from_table: true,
            script_scale: 0.5,
            script_script_scale: 0.25,
            axis_height: part(0.25),
            subscript_shift_down: part(0.2),
            subscript_top_max: part(0.5),
            superscript_shift_up: part(0.4),
            superscript_shift_up_cramped: part(0.3),
            superscript_baseline_drop_max: part(0.3),
            space_after_script: part(0.05),
            fraction_numerator_shift_up: part(0.5),
            fraction_denominator_shift_down: part(0.4),
            fraction_rule_thickness: part(0.05),
            radical_vertical_gap: part(0.1),
            radical_rule_thickness: part(0.05),
            radical_extra_ascender: part(0.1),
            radical_kern_before_degree: part(0.1),
            radical_kern_after_degree: part(-0.2),
            radical_degree_bottom_raise: 0.5,
            ..MathConstants::NONE
        })
    }

    fn math_ink(&mut self, text: &str, style: &TextStyle) -> Option<MathInk> {
        Some(MathInk {
            ascent: style.font.size * 0.6,
            descent: style.font.size * if text.contains('g') { 0.2 } else { 0.0 },
        })
    }

    /// Brackets and root signs of 0.8 and 1.6 of the font size, and larger ones from pieces.
    fn math_sign(&mut self, ch: char, style: &TextStyle, axis: SignAxis, _: bool) -> Option<Sign> {
        let size = style.font.size;
        let glyph = |id: u32, width: f64, height: f64| SignGlyph {
            id,
            advance: width * size,
            right: width * size,
            ascent: height * size,
            ..SignGlyph::default()
        };
        let base = glyph(1, 0.5, 0.8);
        if axis == SignAxis::Inline || !"()\u{221a}".contains(ch) {
            return Some(Sign {
                base,
                ..Sign::default()
            });
        }
        Some(Sign {
            base,
            grows: true,
            variants: vec![SignVariant {
                glyph: glyph(2, 0.6, 1.6),
                reach: 1.6 * size,
            }],
            parts: vec![SignPart {
                glyph: glyph(3, 0.6, 1.0),
                start: size,
                end: size,
                reach: size,
                extender: true,
            }],
            ..Sign::default()
        })
    }
}

fn token(tag: &str, value: &str) -> sm::Element {
    element(value, tag, vec![text(&format!("{value}-text"), value)])
}

fn holding(id: &str, tag: &str, children: Vec<sm::Element>) -> sm::Element {
    let children = children.into_iter().map(sm::Node::Element).collect();
    element(id, tag, children)
}

fn with(mut element: sm::Element, styles: Vec<(P, sm::StyleValue)>) -> sm::Element {
    let styles = styles.into_iter();
    (element.style).extend(styles.map(|(property, value)| declaration(property, value)));
    element
}

/// A token one level deeper than what it is in, as the user agent sheet makes scripts.
fn script(tag: &str, value: &str) -> sm::Element {
    let styles = vec![
        (P::FontSize, keyword("math")),
        (P::MathDepth, keyword("add(1)")),
        (P::MathStyle, keyword("compact")),
    ];
    with(token(tag, value), styles)
}

fn fraction() -> sm::Element {
    let parts = vec![script("mn", "1"), script("mn", "2")];
    holding("fraction", "mfrac", parts)
}

/// `a` and the formula in a line of 30px, with a font size of 20px.
fn page(formula: sm::Element) -> sm::Element {
    let content = vec![text("a", "a"), sm::Node::Element(formula)];
    with(
        element("root", "div", content),
        vec![(P::FontSize, px(20.0)), (P::LineHeight, px(30.0))],
    )
}

fn math(children: Vec<sm::Element>) -> sm::Element {
    with(
        holding("math", "math", children),
        vec![(P::MathStyle, keyword("compact"))],
    )
}

fn place(tree: &BoxTree, id: &str) -> [f64; 4] {
    let BoxNode {
        x,
        y,
        width,
        height,
        ..
    } = box_by_id(tree, id);
    [*x, *y, *width, *height]
}

#[test]
fn a_formula_stands_on_the_baseline_of_its_line_and_is_as_high_as_its_ink() {
    let row = vec![token("mi", "x"), token("mo", "+"), token("mi", "g")];
    let tree = layout_test_tree_with_measurer(page(math(row)), &mut Inked);
    // The baseline of the line is 21px down. `+` has 4/18em around it, in steps of 1/64px.
    assert_eq!(place(&tree, "math"), [10.0, 9.0, 38.875, 16.0]);
    assert_eq!(place(&tree, "x"), [10.0, 9.0, 10.0, 12.0]);
    assert_eq!(place(&tree, "+"), [24.4375, 9.0, 10.0, 12.0]);
    assert_eq!(place(&tree, "g"), [38.875, 9.0, 10.0, 16.0]);
    for id in ["x", "+", "g"] {
        assert_eq!(box_by_id(&tree, id).text_lines[0].baseline, 12.0, "{id}");
    }
    assert!(tree.root.unresolved.is_empty());
}

/// The amounts follow the font size of the line, not that of the formula.
#[test]
fn a_formula_is_raised_and_lowered_as_a_script() {
    let baseline = |align: &str| {
        let styles = vec![(P::VerticalAlign, keyword(align)), (P::FontSize, px(10.0))];
        let formula = with(math(vec![token("mi", "x")]), styles);
        let tree = layout_test_tree_with_measurer(page(formula), &mut Inked);
        assert!(tree.root.unresolved.is_empty(), "{align}");
        let (line, formula) = (&tree.root, box_by_id(&tree, "x"));
        line.y + line.text_lines[0].baseline - formula.y - formula.text_lines[0].baseline
    };
    let on_line = baseline("baseline");
    let unit = |value: f64| (value * 64.0).floor() / 64.0;
    assert_eq!(baseline("super") - on_line, unit(20.0 / 3.0 + 1.0));
    assert_eq!(baseline("sub") - on_line, -5.0);
}

#[test]
fn a_fraction_has_its_bar_on_the_axis_and_smaller_parts() {
    let tree = layout_test_tree_with_measurer(page(math(vec![fraction()])), &mut Inked);
    let [x, y, width, height] = place(&tree, "fraction");
    assert_eq!([x, width, height], [10.0, 5.0, 24.0]);
    assert_eq!(place(&tree, "1"), [x, y, 5.0, 6.0]);
    assert_eq!(place(&tree, "2"), [x, y + 18.0, 5.0, 6.0]);
    let bar = &box_by_id(&tree, "fraction").formula_lines[0];
    assert_eq!([bar.x, bar.y, bar.width, bar.height], [0.0, 10.5, 5.0, 1.0]);
}

#[test]
fn scripts_are_raised_and_lowered_by_the_font() {
    let parts = vec![token("mi", "x"), script("mn", "1"), script("mn", "2")];
    let tree = layout_test_tree_with_measurer(
        page(math(vec![holding("scripts", "msubsup", parts)])),
        &mut Inked,
    );
    let [x, y, width, height] = place(&tree, "scripts");
    // Raised by 8px and lowered by 4px, with 1px after the scripts.
    assert_eq!([width, height], [16.0, 18.0]);
    assert_eq!(place(&tree, "x"), [x, y + 2.0, 10.0, 12.0]);
    assert_eq!(place(&tree, "1"), [x + 10.0, y + 12.0, 5.0, 6.0]);
    assert_eq!(place(&tree, "2"), [x + 10.0, y, 5.0, 6.0]);
}

#[test]
fn a_formula_on_its_own_lines_is_in_the_middle_of_its_border_box() {
    let formula = |width: f64| {
        with(
            math(vec![token("mi", "xyz")]),
            vec![
                (P::Display, keyword("block math")),
                (P::Width, px(width)),
                (P::PaddingStart, px(2.0)),
                (P::PaddingEnd, px(8.0)),
            ],
        )
    };
    for (width, start) in [(90.0, 2.0 + (100.0 - 30.0) / 2.0), (12.0, 2.0)] {
        let tree = layout_test_tree_with_measurer(page(formula(width)), &mut Inked);
        assert_eq!(place(&tree, "xyz")[0], start, "{width}");
    }
}

#[test]
fn the_cells_of_a_row_share_the_baseline_of_their_formulas() {
    let cell = |id: &str, content| displayed(holding(id, "mtd", vec![content]), "table-cell");
    let cells = vec![
        cell("letter-cell", token("mi", "x")),
        cell("fraction-cell", fraction()),
    ];
    let row = displayed(holding("row", "mtr", cells), "table-row");
    let table = displayed(holding("table", "mtable", vec![row]), "inline-table");
    let table = with(table, vec![(P::BorderSpacing, px(0.0))]);
    let tree = layout_test_tree_with_measurer(page(math(vec![table])), &mut Inked);
    let top = place(&tree, "row")[1];
    // No line of text makes the row higher than its fraction.
    assert_eq!(place(&tree, "row")[3], 24.0);
    assert_eq!(place(&tree, "1")[1], top);
    assert_eq!(place(&tree, "x")[1], top + 4.0);
}

/// Measured in Chrome 161: the row is a block in its cell, which `center` does not move.
#[test]
fn only_the_legacy_alignments_move_the_row_of_a_cell() {
    for (align, start) in [
        ("center", 0.0),
        ("-webkit-center", 45.0),
        ("-webkit-right", 90.0),
    ] {
        let cell = with(
            displayed(holding("cell", "mtd", vec![token("mi", "x")]), "table-cell"),
            vec![(P::TextAlign, keyword(align)), (P::Width, px(100.0))],
        );
        let row = displayed(holding("row", "mtr", vec![cell]), "table-row");
        let table = displayed(holding("table", "mtable", vec![row]), "inline-table");
        let table = with(table, vec![(P::BorderSpacing, px(0.0))]);
        let tree = layout_test_tree_with_measurer(page(math(vec![table])), &mut Inked);
        let inside = place(&tree, "x")[0] - place(&tree, "cell")[0];
        assert_eq!(inside, start, "{align}");
    }
}

#[test]
fn a_display_of_formulas_is_an_ordinary_one_on_other_elements() {
    for (display, used) in [("math", "inline"), ("block math", "block")] {
        let other = displayed(
            element("other", "section", vec![text("words", "b")]),
            display,
        );
        let (_, facts) = layout_test_tree_facts_with(page(other), &mut Inked);
        assert_eq!(facts["other"].display.as_deref(), Some(used), "{display}");
    }
}

#[test]
fn only_the_elements_of_a_formula_are_in_its_boxes() {
    let mut row = holding("inner", "mrow", vec![token("mi", "x")]);
    row.children.push(text("stray", "between"));
    let row = with(row, vec![(P::Width, length(50.0, sm::LengthUnit::Percent))]);
    let (tree, facts) = layout_test_tree_facts_with(page(math(vec![row])), &mut Inked);
    let math = box_by_id(&tree, "math");
    assert_eq!(math.children.len(), 1);
    assert_eq!(math.children[0].id, "inner");
    assert!(math.children[0].text_lines.is_empty());
    assert_eq!(facts["math"].display.as_deref(), Some("math"));
    assert_eq!(facts["inner"].display.as_deref(), Some("block math"));
    assert!(facts.keys().all(|id| !id.contains('\u{1e}')));
    assert_eq!(
        math.children[0].unresolved,
        ["a percentage inside a formula counts as zero or as not declared"]
    );
}

/// The numbers of the glyphs an operator is drawn with, and where they stand.
fn glyphs(tree: &BoxTree, id: &str) -> Vec<(u32, f64)> {
    let glyphs = box_by_id(tree, id).text_lines[0].glyphs.iter();
    glyphs.map(|glyph| (glyph.id, glyph.y)).collect()
}

fn attribute(mut element: sm::Element, name: &str, value: &str) -> sm::Element {
    let value = sm::Expr::Literal {
        value: value.into(),
    };
    element.props.insert(name.to_owned(), value);
    element
}

#[test]
fn brackets_stretch_to_the_row_beside_them_around_the_axis() {
    let row = vec![token("mo", "("), fraction(), token("mo", ")")];
    let tree = layout_test_tree_with_measurer(page(math(row)), &mut Inked);
    // The fraction reaches 16px above the baseline, 11px above the axis, and 8px below it.
    // Twice 13px takes the form of 32px, in the middle of its room of 0.6em.
    assert_eq!(glyphs(&tree, "("), [(2, 0.0)]);
    assert_eq!(place(&tree, "(")[2], 12.0);
    assert_eq!(place(&tree, "(")[3], 32.0);
    assert_eq!(place(&tree, "(")[1], place(&tree, ")")[1]);
}

#[test]
fn a_bracket_with_nothing_beside_it_keeps_its_size() {
    let tree = layout_test_tree_with_measurer(page(math(vec![token("mo", "(")])), &mut Inked);
    assert_eq!(glyphs(&tree, "("), [(1, 0.0)]);
    assert_eq!(place(&tree, "(")[2], 12.0);
}

#[test]
fn brackets_alone_are_all_as_large_as_the_largest() {
    let large = attribute(token("mo", "("), "minsize", "30px");
    let row = vec![large, token("mo", ")")];
    let tree = layout_test_tree_with_measurer(page(math(row)), &mut Inked);
    assert_eq!(glyphs(&tree, "("), [(2, 0.0)]);
    assert_eq!(glyphs(&tree, ")"), [(2, 0.0)]);
}

#[test]
fn a_root_has_its_sign_before_the_content_and_a_line_over_it() {
    let root = holding("root-of", "msqrt", vec![token("mi", "x")]);
    let tree = layout_test_tree_with_measurer(page(math(vec![root])), &mut Inked);
    let [x, y, width, height] = place(&tree, "root-of");
    // 2px of space, 1px of line and 2px above it; the sign of 16px hangs from the line.
    assert_eq!([width, height], [22.0, 18.0]);
    // The room is that of the widest sign, the content follows the one that is drawn.
    assert_eq!(place(&tree, "x"), [x + 10.0, y + 5.0, 10.0, 12.0]);
    let node = box_by_id(&tree, "root-of");
    assert_eq!(node.text_lines[0].text, "\u{221a}");
    assert_eq!(glyphs(&tree, "root-of"), [(1, 0.0)]);
    let line = &node.formula_lines[0];
    assert_eq!([line.x, line.width, line.height], [10.0, 10.0, 1.0]);
    assert!(tree.root.unresolved.is_empty());
}

#[test]
fn the_index_of_a_root_stands_over_the_start_of_its_sign() {
    let parts = vec![token("mi", "x"), script("mn", "3")];
    let root = holding("root-of", "mroot", parts);
    let tree = layout_test_tree_with_measurer(page(math(vec![root])), &mut Inked);
    let [x, _, width, _] = place(&tree, "root-of");
    // 2px before the index, and 4px back after it.
    assert_eq!(place(&tree, "3")[0], x + 2.0);
    assert_eq!(place(&tree, "x")[0], x + 13.0);
    assert_eq!(width, 25.0);
}

#[test]
fn a_font_without_a_root_sign_is_named() {
    struct Signless;
    impl TextMeasurer for Signless {
        fn measure(&mut self, text: &str, style: &TextStyle, wrap: Option<f64>) -> TextMeasure {
            Inked.measure(text, style, wrap)
        }
        fn math_constants(&mut self, style: &TextStyle) -> Option<MathConstants> {
            Inked.math_constants(style)
        }
        fn math_ink(&mut self, text: &str, style: &TextStyle) -> Option<MathInk> {
            Inked.math_ink(text, style)
        }
    }
    let root = holding("root-of", "msqrt", vec![token("mi", "x")]);
    let tree = layout_test_tree_with_measurer(page(math(vec![root])), &mut Signless);
    let reasons = &box_by_id(&tree, "root-of").unresolved;
    assert_eq!(*reasons, ["display: the font has no root sign"]);
}

/// `merror` has `border: 1px solid` in the user agent sheet. A border given for the whole box
/// is laid out as the same border given for each side.
#[test]
fn a_border_of_the_whole_box_is_the_border_of_each_side() {
    let boxed = |styles| {
        let error = with(holding("error", "merror", vec![token("mn", "4")]), styles);
        let tree = layout_test_tree_with_measurer(page(math(vec![error])), &mut Inked);
        (
            place(&tree, "error"),
            place(&tree, "4"),
            place(&tree, "math"),
        )
    };
    let whole = boxed(vec![
        (P::BorderWidth, px(1.0)),
        (P::BorderStyle, keyword("solid")),
    ]);
    let mut sides = Vec::new();
    for (width, line) in [
        (P::BorderTopWidth, P::BorderTopStyle),
        (P::BorderRightWidth, P::BorderRightStyle),
        (P::BorderBottomWidth, P::BorderBottomStyle),
        (P::BorderLeftWidth, P::BorderLeftStyle),
    ] {
        sides.push((width, px(1.0)));
        sides.push((line, keyword("solid")));
    }
    assert_eq!(whole, boxed(sides));
    // The border is a part of the box: one pixel on each side of the token.
    let (error, four, _) = whole;
    assert_eq!(error[2], four[2] + 2.0);
    assert_eq!(error[3], four[3] + 2.0);
}
