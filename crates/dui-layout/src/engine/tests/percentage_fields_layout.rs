//! Text fields with a percentage width, when no measurer knows the width of their characters.
//!
//! The expected sizes are CSS arithmetic: CSS 2.1 §10.2 takes the percentage of the content
//! width of the containing block, §10.4 applies the limits, and CSS Sizing 3 §5.2.1 counts a
//! percentage as `auto` where the containing block takes its width from its contents.

use super::*;
use crate::engine::replaced::lengths::REPLACED_SIZE_UNKNOWN;
use sm::StyleProperty as P;

type Styles = Vec<(P, sm::StyleValue)>;

fn percent(value: f64) -> sm::StyleValue {
    length(value, sm::LengthUnit::Percent)
}

/// The field of the login page in #2246, with `more` after its own styles.
fn field(sizing: &str, more: Styles) -> sm::Node {
    let mut styles = vec![
        (P::Display, keyword("inline-block")),
        (P::BoxSizing, keyword(sizing)),
        (P::Width, percent(100.0)),
        (P::MinWidth, px(0.0)),
        (P::Height, px(32.0)),
        (P::PaddingStart, px(10.0)),
        (P::PaddingEnd, px(10.0)),
        (P::BorderLeftStyle, keyword("solid")),
        (P::BorderRightStyle, keyword("solid")),
        (P::BorderLeftWidth, px(1.0)),
        (P::BorderRightWidth, px(1.0)),
    ];
    for (property, value) in more {
        styles.retain(|(own, _)| *own != property);
        styles.push((property, value));
    }
    sm::Node::Element(styled("field", "input", styles, Vec::new()))
}

fn boxed(id: &str, styles: Styles, children: Vec<sm::Node>) -> sm::Node {
    sm::Node::Element(styled(id, "div", styles, children))
}

/// In a page 500 px wide.
fn laid_out(child: sm::Node) -> BoxTree {
    layout_test_tree(element("root", "div", vec![child]))
}

fn unknown(node: &BoxNode) -> bool {
    node.unresolved
        .iter()
        .any(|reason| reason.starts_with(REPLACED_SIZE_UNKNOWN))
}

#[test]
fn a_field_fills_its_block_whatever_gives_the_block_its_width() {
    // The block has 20 px of padding and 1 px of border on each side.
    for (width, content) in [
        (None, 500.0 - 42.0),
        (Some(percent(50.0)), 250.0),
        (Some(px(300.0)), 300.0),
    ] {
        for (sizing, extras) in [("border-box", 0.0), ("content-box", 22.0)] {
            let mut styles = vec![
                (P::PaddingStart, px(20.0)),
                (P::PaddingEnd, px(20.0)),
                (P::BorderLeftStyle, keyword("solid")),
                (P::BorderRightStyle, keyword("solid")),
                (P::BorderLeftWidth, px(1.0)),
                (P::BorderRightWidth, px(1.0)),
            ];
            styles.extend(width.clone().map(|width| (P::Width, width)));
            let tree = laid_out(boxed("block", styles, vec![field(sizing, Vec::new())]));
            let node = box_by_id(&tree, "field");
            assert_eq!(
                (node.x, node.width, node.height),
                (21.0, content + extras, 32.0),
                "{width:?} {sizing}: {node:?}"
            );
            assert!(node.unresolved.is_empty(), "{node:?}");
            assert!(box_by_id(&tree, "block").unresolved.is_empty());
        }
    }
}

#[test]
fn the_limits_of_a_field_apply_to_its_percentage() {
    for (limit, expected) in [
        ((P::MinWidth, px(400.0)), 400.0),
        ((P::MaxWidth, px(120.0)), 120.0),
        ((P::MaxWidth, percent(50.0)), 150.0),
    ] {
        let block = vec![(P::Width, px(300.0))];
        let tree = laid_out(boxed(
            "block",
            block,
            vec![field("border-box", vec![limit])],
        ));
        let node = box_by_id(&tree, "field");
        assert_eq!((node.width, node.height), (expected, 32.0), "{node:?}");
        assert!(node.unresolved.is_empty(), "{node:?}");
    }
}

/// The room of these blocks is shared out without asking for the width of the field.
#[test]
fn a_field_resolves_in_rows_and_grids_that_do_not_depend_on_it() {
    let one_fraction = sm::StyleValue::Tracks {
        tracks: vec![
            sm::GridTrack::Fraction(sm::FractionTrack { fr: 1.0 }),
            sm::GridTrack::Fraction(sm::FractionTrack { fr: 1.0 }),
        ],
    };
    let column = vec![
        (P::Display, keyword("flex")),
        (P::Direction, keyword("column")),
    ];
    let grown = vec![
        (P::Grow, sm::StyleValue::Number { value: 1.0 }),
        (P::FlexBasis, px(0.0)),
    ];
    let grid = vec![
        (P::Display, keyword("grid")),
        (P::GridTemplateColumns, one_fraction),
    ];
    let row = vec![
        (P::Display, keyword("flex")),
        (P::Direction, keyword("row")),
    ];
    for (outer, inner, expected) in [
        (column, Vec::new(), 500.0),
        (grid, Vec::new(), 250.0),
        (row, grown, 500.0),
    ] {
        let block = boxed("block", inner, vec![field("border-box", Vec::new())]);
        let tree = laid_out(boxed("outer", outer.clone(), vec![block]));
        let node = box_by_id(&tree, "field");
        assert_eq!((node.width, node.height), (expected, 32.0), "{outer:?}");
        assert!(node.unresolved.is_empty(), "{outer:?}: {node:?}");
    }
}

/// These blocks are as wide as the field asks for, and its own width is not known.
#[test]
fn a_field_stays_unknown_where_its_block_takes_its_width_from_it() {
    let row = vec![
        (P::Display, keyword("flex")),
        (P::Direction, keyword("row")),
    ];
    let auto_columns = vec![
        (P::Display, keyword("grid")),
        (
            P::GridTemplateColumns,
            sm::StyleValue::Tracks {
                tracks: vec![
                    sm::GridTrack::Keyword(sm::GridTrackKeyword::Auto),
                    sm::GridTrack::Fraction(sm::FractionTrack { fr: 1.0 }),
                ],
            },
        ),
    ];
    let table = vec![(P::Display, keyword("table"))];
    for (outer, inner) in [
        (row, Vec::new()),
        (auto_columns, Vec::new()),
        (table, vec![(P::Display, keyword("table-cell"))]),
        (Vec::new(), vec![(P::Float, keyword("left"))]),
        (Vec::new(), vec![(P::Display, keyword("inline-block"))]),
        (Vec::new(), vec![(P::Width, keyword("fit"))]),
        (Vec::new(), vec![(P::Position, keyword("absolute"))]),
    ] {
        let case = format!("{outer:?} {inner:?}");
        let block = boxed("block", inner, vec![field("border-box", Vec::new())]);
        let tree = laid_out(boxed("outer", outer, vec![block]));
        let node = box_by_id(&tree, "field");
        assert!(unknown(node), "{case}: {node:?}");
        // Padding and border alone must not look like the width of the field.
        assert_eq!(node.width, 0.0, "{case}: {node:?}");
    }
}

#[test]
fn an_automatic_width_stays_unknown() {
    let auto = field("border-box", vec![(P::Width, keyword("auto"))]);
    let tree = laid_out(boxed("block", vec![(P::Width, px(300.0))], vec![auto]));
    let node = box_by_id(&tree, "field");
    assert!(unknown(node) && node.width == 0.0, "{node:?}");
}

/// The width that is there is drawn, and the field says that it is not proven.
#[test]
fn a_field_in_a_block_of_an_undecided_width_reports_it() {
    let undecided = sm::StyleValue::Unresolved {
        reason: "unresolved width".to_owned(),
        text: "var(--size)".to_owned(),
        refinement: None,
    };
    let inner = boxed("inner", Vec::new(), vec![field("border-box", Vec::new())]);
    let tree = laid_out(boxed("block", vec![(P::Width, undecided)], vec![inner]));
    assert!(unknown(box_by_id(&tree, "field")));
}

/// A block of a width of its own inside a box that shrinks around its contents.
#[test]
fn a_definite_block_inside_a_shrunk_box_is_enough() {
    for shrunk in [
        (P::Display, keyword("inline-block")),
        (P::Float, keyword("left")),
        (P::Position, keyword("absolute")),
    ] {
        let block = boxed(
            "block",
            vec![(P::Width, px(240.0))],
            vec![field("border-box", Vec::new())],
        );
        let tree = laid_out(boxed("outer", vec![shrunk.clone()], vec![block]));
        let node = box_by_id(&tree, "field");
        assert_eq!((node.width, node.height), (240.0, 32.0), "{shrunk:?}");
        assert!(node.unresolved.is_empty(), "{shrunk:?}: {node:?}");
    }
}

/// The widths of a `select` and of the block around it, in a page 500 px wide.
fn select_widths(around: Styles, sizes: Styles) -> [f64; 2] {
    let option = |id: &str, label: &str| {
        let words = text(&format!("{id}-text"), label);
        sm::Node::Element(styled(id, "option", Vec::new(), vec![words]))
    };
    let mut styles = vec![
        (P::Display, keyword("inline-block")),
        (P::BoxSizing, keyword("border-box")),
        (P::Height, px(32.0)),
        (P::PaddingStart, px(10.0)),
        (P::PaddingEnd, px(32.0)),
    ];
    styles.extend(sizes);
    let options = vec![option("one", "Profile"), option("two", "Notifications")];
    let select = sm::Node::Element(styled("select", "select", styles, options));
    let tree = laid_out(boxed("block", around, vec![select]));
    ["block", "select"].map(|id| box_by_id(&tree, id).width)
}

/// CSS Sizing 3 §5.2.1: the percentage counts as `auto` in the width of the box around the
/// `select`. Chrome 159 gives each of these boxes the width that it has without the percentage.
#[test]
fn a_select_that_fills_its_box_does_not_widen_it() {
    for around in [
        vec![(P::Width, keyword("fit"))],
        vec![(P::Float, keyword("left"))],
        vec![(P::Display, keyword("inline-block"))],
        vec![(P::Position, keyword("absolute"))],
    ] {
        let own = select_widths(around.clone(), Vec::new());
        assert!(own[0] > 42.0 && own[0] < 500.0, "{around:?}: {own:?}");
        let filled = select_widths(around.clone(), vec![(P::Width, percent(100.0))]);
        assert_eq!(filled, own, "{around:?}");
    }
}

/// Chrome 159: a given width is filled, and `max-width: 100%` only makes a `select` smaller.
#[test]
fn a_select_fills_a_given_width_and_keeps_its_own_below_a_limit() {
    let full = || vec![(P::Width, percent(100.0))];
    let limited = || vec![(P::MaxWidth, percent(100.0))];
    let fit = || vec![(P::Width, keyword("fit"))];
    assert_eq!(
        select_widths(vec![(P::Width, px(300.0))], full()),
        [300.0; 2]
    );
    assert_eq!(
        select_widths(vec![(P::Width, percent(50.0))], full()),
        [250.0; 2]
    );
    assert_eq!(select_widths(Vec::new(), full()), [500.0; 2]);
    let own = select_widths(fit(), Vec::new());
    assert_eq!(select_widths(fit(), limited()), own);
    assert_eq!(
        select_widths(vec![(P::Width, px(300.0))], limited()),
        [300.0, own[1]]
    );
    assert_eq!(
        select_widths(vec![(P::Width, px(60.0))], limited()),
        [60.0; 2]
    );
}

/// Knows the character widths of a text field, as the measurer of the viewer does.
struct WithFields;

impl TextMeasurer for WithFields {
    fn measure(&mut self, text: &str, style: &TextStyle, width: Option<f64>) -> TextMeasure {
        BrowserRoundedMetricsMeasurer.measure(text, style, width)
    }

    fn field_character_widths(&mut self, style: &TextStyle) -> Option<(f64, f64)> {
        Some((style.font.size * 0.5, style.font.size))
    }
}

/// Chrome 159: each of these blocks is as wide as the image, 80 px, or as the field is without
/// the percentage.
#[test]
fn an_image_and_a_field_of_known_width_do_not_widen_the_block_they_fill() {
    let widths = |around: &Styles, tag: &str, width: Option<sm::StyleValue>| {
        let mut styles = vec![
            (P::Display, keyword("inline-block")),
            (P::BoxSizing, keyword("border-box")),
        ];
        styles.extend(width.map(|width| (P::Width, width)));
        if tag == "input" {
            // This measurer does not know the height of a line.
            styles.push((P::Height, px(32.0)));
        }
        let mut inner = styled("inner", tag, styles, Vec::new());
        if tag == "img" {
            for (name, side) in [("intrinsicWidth", 80.0), ("intrinsicHeight", 40.0)] {
                let value = sm::Expr::Literal { value: side.into() };
                inner.props.insert(name.to_owned(), value);
            }
        } else {
            string_prop(&mut inner, "type", "text");
        }
        let block = boxed("block", around.clone(), vec![sm::Node::Element(inner)]);
        let tree =
            layout_test_tree_with_measurer(element("root", "div", vec![block]), &mut WithFields);
        ["block", "inner"].map(|id| box_by_id(&tree, id).width)
    };
    for around in [
        vec![(P::Width, keyword("fit"))],
        vec![(P::Float, keyword("left"))],
        vec![(P::Display, keyword("inline-block"))],
        vec![(P::Position, keyword("absolute"))],
    ] {
        let filled = widths(&around, "img", Some(percent(100.0)));
        assert_eq!(filled, [80.0; 2], "{around:?}");
        let own = widths(&around, "input", None);
        // 20 average characters of 8 px, and 8 px more for the widest one.
        assert_eq!(own, [168.0; 2], "{around:?}");
        let filled = widths(&around, "input", Some(percent(100.0)));
        assert_eq!(filled, own, "{around:?}");
    }
}
