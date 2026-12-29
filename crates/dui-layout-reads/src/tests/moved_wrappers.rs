//! A block and an unknown box after it, in a wrapper that a box further out can move.

use super::*;
use crate::measurement_boxes;
use sm::{LengthUnit, StyleProperty as P};

const READ: &str = "/html[1]/body[1]/main[1]/div[2]/div[1]";

type Styles<'a> = &'a [(P, &'a str)];

/// A keyword, a number of pixels, a percentage or a plain number.
fn set(element: &mut sm::Element, styles: Styles) {
    for (property, value) in styles {
        if let Some(px) = value.strip_suffix("px") {
            px_style(element, *property, px.parse().expect("pixels"));
        } else if let Some(part) = value.strip_suffix('%') {
            let part = part.parse().expect("percentage");
            length_style(element, *property, "test", part, LengthUnit::Percent);
        } else if let Ok(number) = value.parse() {
            number_style(element, *property, "test", number);
        } else {
            keyword_style(element, *property, "test", value);
        }
    }
}

fn block(id: &str, tag: &str, styles: Styles, children: Vec<sm::Element>) -> sm::Element {
    let children = children.into_iter().map(sm::Node::Element).collect();
    let mut element = element(id, tag, children);
    if !styles.iter().any(|(property, _)| *property == P::Display) {
        display(&mut element, "block");
    }
    set(&mut element, styles);
    element
}

/// What the worker learns about the first block of the wrapper.
#[derive(Debug, PartialEq)]
enum Answer {
    Known,
    SizeOnly,
    Unknown,
}

/// The page of #2786. `beside` is the block before the wrapper.
struct Page<'a> {
    main: Styles<'a>,
    beside: Styles<'a>,
    wrapper: Styles<'a>,
    read: Styles<'a>,
    /// What is not known of the block after the read one.
    unknown: (P, &'a str),
}

const PAGE: Page = Page {
    main: &[],
    beside: &[(P::Height, "1200px")],
    wrapper: &[],
    read: &[(P::Height, "100px")],
    unknown: (P::Height, "height"),
};

/// A block before the wrapper that never shrinks.
const RIGID: Styles = &[(P::Height, "1200px"), (P::Shrink, "0")];

const COLUMN: [(P, &str); 3] = [
    (P::Display, "flex"),
    (P::Direction, "column"),
    (P::Height, "5000px"),
];

impl Page<'_> {
    fn answer(&self) -> Answer {
        let mut read = block("read", "div", self.read, vec![]);
        xpath(&mut read, READ);
        let mut unknown = block("unknown", "div", &[], vec![]);
        let (property, name) = self.unknown;
        unresolved_style(&mut unknown, property, name, "var(--size)");
        let main = block(
            "main",
            "main",
            self.main,
            vec![
                block("beside", "div", self.beside, vec![]),
                block("wrapper", "div", self.wrapper, vec![read, unknown]),
            ],
        );
        answer(main)
    }
}

fn answer(main: sm::Element) -> Answer {
    let root = sm::Node::Element(block("body", "body", &[], vec![main]));
    let model = sm::SourceModel {
        components: vec![
            serde_json::from_value(serde_json::json!({
                "id": "page", "name": "Page", "root": root, "slots": [],
                "location": location(),
            }))
            .expect("component"),
        ],
        ..serde_json::from_value(serde_json::json!({
            "schemaVersion": 1, "extractor": {"name": "test", "version": "0"}, "files": [],
            "screens": [], "components": [], "edges": [],
        }))
        .expect("model")
    };
    let input = dui_layout::LayoutInput {
        component: "page".to_owned(),
        width: 800.0,
        height: 600.0,
        root_font_size: None,
        font_scale: None,
        color_scheme: None,
        zoom: None,
    };
    let mut measurer = dui_layout::DeterministicTextMeasurer::default();
    let (tree, facts) =
        dui_layout::layout_model_with_facts(&model, &input, &mut measurer).expect("layout");
    let (boxes, unresolved) = measurement_boxes(
        measurement_elements(&model.components[0].root, None, None, None),
        &tree,
        &facts,
        &Default::default(),
        false,
        None,
        &BTreeSet::from(["read"]),
    );
    let Some(found) = boxes.get(READ) else {
        assert!(!unresolved.is_empty());
        return Answer::Unknown;
    };
    if found["sizeOnly"] != true {
        return Answer::Known;
    }
    assert_eq!(found["offsetHeight"], 100.0);
    assert!(found.get("offsetTop").is_none() && found.get("x").is_none());
    Answer::SizeOnly
}

fn in_column(more: Styles) -> Answer {
    let main = [&COLUMN[..], more].concat();
    Page {
        main: &main,
        ..PAGE
    }
    .answer()
}

#[test]
fn a_centered_column_moves_the_block_and_keeps_its_size() {
    for value in [
        "center",
        "end",
        "spaceAround",
        "spaceEvenly",
        "spaceBetween",
    ] {
        let found = in_column(&[(P::JustifyContent, value)]);
        assert_eq!(found, Answer::SizeOnly, "{value}");
    }
}

#[test]
fn a_column_that_starts_at_its_top_keeps_the_block_known() {
    for more in [
        &[(P::JustifyContent, "start")][..],
        &[(P::JustifyContent, "normal")],
        &[],
    ] {
        let page = Page {
            main: &column("5000px", more),
            beside: RIGID,
            ..PAGE
        };
        assert_eq!(page.answer(), Answer::Known, "{more:?}");
        // The block before the wrapper can shrink for it.
        assert_eq!(in_column(more), Answer::SizeOnly, "{more:?}");
    }
}

#[test]
fn a_centered_column_as_tall_as_its_contents_moves_nothing() {
    let main = [
        (P::Display, "flex"),
        (P::Direction, "column"),
        (P::JustifyContent, "center"),
    ];
    let page = Page {
        main: &main,
        ..PAGE
    };
    assert_eq!(page.answer(), Answer::Known);
}

#[test]
fn a_wrapper_with_its_own_height_does_not_move() {
    let main = [&COLUMN[..], &[(P::JustifyContent, "center")]].concat();
    let page = Page {
        main: &main,
        wrapper: &[(P::Height, "900px")],
        ..PAGE
    };
    assert_eq!(page.answer(), Answer::Known);
}

#[test]
fn a_block_that_takes_the_rest_of_a_column_leaves_nothing_to_center() {
    let main = [&COLUMN[..], &[(P::JustifyContent, "center")]].concat();
    let page = Page {
        main: &main,
        beside: RIGID,
        wrapper: &[(P::Grow, "1")],
        ..PAGE
    };
    assert_eq!(page.answer(), Answer::Known);
}

#[test]
fn auto_margins_center_like_the_column_does() {
    let main = COLUMN;
    let page = Page {
        main: &main,
        wrapper: &[(P::MarginTop, "auto")],
        ..PAGE
    };
    assert_eq!(page.answer(), Answer::SizeOnly);
}

#[test]
fn a_row_moves_the_block_by_its_cross_alignment() {
    let found = |align| {
        Page {
            main: &[
                (P::Display, "flex"),
                (P::Height, "5000px"),
                (P::AlignItems, align),
            ],
            wrapper: &[(P::Width, "300px")],
            ..PAGE
        }
        .answer()
    };
    assert_eq!(found("center"), Answer::SizeOnly);
    assert_eq!(found("end"), Answer::SizeOnly);
    assert_eq!(found("start"), Answer::Known);
    assert_eq!(found("stretch"), Answer::Known);
}

#[test]
fn content_alignment_moves_what_is_in_a_block() {
    let found = |height, align| {
        let mut main = vec![(P::AlignContent, align)];
        main.extend(height);
        Page {
            main: &main,
            ..PAGE
        }
        .answer()
    };
    let tall = Some((P::Height, "5000px"));
    assert_eq!(found(tall, "center"), Answer::SizeOnly);
    assert_eq!(found(tall, "end"), Answer::SizeOnly);
    assert_eq!(found(tall, "start"), Answer::Known);
    assert_eq!(found(tall, "normal"), Answer::Known);
    assert_eq!(found(None, "center"), Answer::Known);
}

#[test]
fn content_alignment_moves_what_is_in_a_grid() {
    let found = |align| {
        Page {
            main: &[
                (P::Display, "grid"),
                (P::Height, "5000px"),
                (P::AlignContent, align),
            ],
            ..PAGE
        }
        .answer()
    };
    assert_eq!(found("center"), Answer::SizeOnly);
    assert_eq!(found("start"), Answer::Known);
    // The rows share the room that is left.
    assert_eq!(found("normal"), Answer::SizeOnly);
}

#[test]
fn a_grid_row_that_takes_the_rest_leaves_nothing_to_center() {
    let found = |rows: serde_json::Value| {
        let mut read = block("read", "div", PAGE.read, vec![]);
        xpath(&mut read, READ);
        let mut unknown = block("unknown", "div", &[], vec![]);
        unresolved_style(&mut unknown, P::Height, "height", "var(--h)");
        let styles = [
            (P::Display, "grid"),
            (P::Height, "5000px"),
            (P::AlignContent, "center"),
        ];
        let children = vec![
            block("beside", "div", PAGE.beside, vec![]),
            block("wrapper", "div", &[], vec![read, unknown]),
        ];
        let mut main = block("main", "main", &styles, children);
        keyword_style(&mut main, P::GridTemplateRows, "test", "none");
        let rows = serde_json::json!({"kind": "tracks", "tracks": rows});
        main.style.last_mut().expect("rows").value = serde_json::from_value(rows).expect("tracks");
        answer(main)
    };
    let rest = serde_json::json!({"fr": 1.0});
    assert_eq!(found(serde_json::json!(["auto", "auto"])), Answer::SizeOnly);
    assert_eq!(found(serde_json::json!(["auto", rest])), Answer::Known);
}

#[test]
fn alignment_moves_what_is_in_a_table_cell() {
    let found = |align: Styles| {
        let mut read = block("read", "div", &[(P::Height, "100px")], vec![]);
        xpath(&mut read, READ);
        let mut unknown = block("unknown", "div", &[], vec![]);
        unresolved_style(&mut unknown, P::Height, "height", "var(--h)");
        let styles = [&[(P::Display, "table-cell"), (P::Height, "5000px")], align].concat();
        let wrapper = block("wrapper", "div", &[], vec![read, unknown]);
        let cell = block("cell", "td", &styles, vec![wrapper]);
        let row = block("row", "tr", &[(P::Display, "table-row")], vec![cell]);
        let table = [(P::Display, "table"), (P::Width, "400px")];
        answer(block("main", "table", &table, vec![row]))
    };
    assert_ne!(found(&[(P::AlignContent, "center")]), Answer::Known);
    assert_ne!(found(&[(P::VerticalAlign, "middle")]), Answer::Known);
    assert_eq!(found(&[(P::VerticalAlign, "top")]), Answer::Known);
    assert_eq!(found(&[(P::AlignContent, "start")]), Answer::Known);
}

#[test]
fn a_box_fixed_to_the_window_does_not_move_with_the_column() {
    let main = [&COLUMN[..], &[(P::JustifyContent, "center")]].concat();
    let page = Page {
        main: &main,
        read: &[
            (P::Height, "100px"),
            (P::Width, "100px"),
            (P::Position, "fixed"),
            (P::Top, "0px"),
            (P::Left, "0px"),
        ],
        ..PAGE
    };
    assert_eq!(page.answer(), Answer::Known);
}

#[test]
fn a_size_that_depends_on_the_place_or_the_contents_stays_unknown() {
    let main = [&COLUMN[..], &[(P::JustifyContent, "center")]].concat();
    for read in [
        &[(P::Height, "100.5px")][..],
        &[(P::Height, "100px"), (P::MinHeight, "10%")],
    ] {
        let page = Page {
            main: &main,
            read,
            ..PAGE
        };
        assert_eq!(page.answer(), Answer::Unknown, "{read:?}");
    }
    // The items of this column are as wide as what they hold.
    let main = [&main[..], &[(P::AlignItems, "start")]].concat();
    let page = Page {
        main: &main,
        ..PAGE
    };
    assert_eq!(page.answer(), Answer::Unknown);
}

#[test]
fn a_box_whose_own_width_alone_is_unknown_moves_nothing() {
    use crate::proof::Taint;
    let styles = [&COLUMN[..], &[(P::JustifyContent, "center")]].concat();
    let items = ["read", "unknown"].map(|id| block(id, "div", &[], vec![]));
    let wrapper = block("wrapper", "div", &[], items.into());
    let root = sm::Node::Element(block("main", "main", &styles, vec![wrapper]));
    let facts = LayoutFacts::from(["main", "wrapper", "read", "unknown"].map(|id| {
        let display = if id == "main" { "flex" } else { "block" };
        (id.to_owned(), fact(display))
    }));
    let context = dependency_context(&root, &facts);
    assert!(context.unknown_affects_read("unknown", "read", Taint::LayoutScope));
    assert!(!context.unknown_affects_read("unknown", "read", Taint::OwnWidth));
}

const WIDTH: (P, &str) = (P::Width, "width");

fn column<'a>(height: &'a str, more: Styles<'a>) -> Vec<(P, &'a str)> {
    let own = [
        (P::Display, "flex"),
        (P::Direction, "column"),
        (P::Height, height),
    ];
    [&own[..], more].concat()
}

#[test]
fn an_item_before_the_wrapper_that_flexes_moves_it() {
    let found = |height, more, beside| {
        Page {
            main: &column(height, more),
            beside,
            ..PAGE
        }
        .answer()
    };
    let tall = &[(P::Height, "1200px")][..];
    let growing = &[(P::Grow, "1")];
    // The first block gives way to the wrapper, or takes what the wrapper leaves.
    assert_eq!(found("500px", &[], tall), Answer::SizeOnly);
    assert_eq!(found("5000px", &[], growing), Answer::SizeOnly);
    assert_eq!(found("500px", &[], RIGID), Answer::Known);
    // A wrapper that is too high for the first column goes to the second one.
    let wrap = &[(P::Wrap, "wrap")];
    assert_eq!(found("1300px", wrap, RIGID), Answer::SizeOnly);

    // A column as high as its contents never makes one of them smaller.
    let main = [(P::Display, "flex"), (P::Direction, "column")];
    let page = Page {
        main: &main,
        ..PAGE
    };
    assert_eq!(page.answer(), Answer::Known);
    let main = [&main[..], &[(P::MaxHeight, "500px")]].concat();
    let page = Page {
        main: &main,
        ..PAGE
    };
    assert_eq!(page.answer(), Answer::SizeOnly);
}

#[test]
fn a_box_on_a_line_stands_by_its_height() {
    let found = |align, first| {
        Page {
            beside: &[
                (P::Height, "300px"),
                (P::Width, "200px"),
                (P::Display, first),
            ],
            wrapper: &[
                (P::Display, "inline-block"),
                (P::Width, "200px"),
                (P::VerticalAlign, align),
            ],
            ..PAGE
        }
        .answer()
    };
    assert_ne!(found("baseline", "inline-block"), Answer::Known);
    assert_ne!(found("middle", "inline-block"), Answer::Known);
    assert_eq!(found("top", "inline-block"), Answer::Known);
    // Alone on its line.
    assert_eq!(found("baseline", "block"), Answer::Known);
}

#[test]
fn a_wrapper_as_wide_as_its_contents_gives_its_width_to_the_block() {
    let found = |main, wrapper, read, unknown| {
        Page {
            main,
            beside: RIGID,
            wrapper,
            read,
            unknown,
        }
        .answer()
    };
    let row = &[(P::Display, "flex")][..];
    let free = PAGE.read;
    let own = &[(P::Height, "100px"), (P::Width, "80px")][..];
    let height = PAGE.unknown;
    for (main, wrapper) in [
        (row, &[(P::Shrink, "0")][..]),
        (&[], &[(P::Float, "left")]),
        (&[], &[(P::Width, "fit-content")]),
    ] {
        assert_ne!(
            found(main, wrapper, free, WIDTH),
            Answer::Known,
            "{wrapper:?}"
        );
        assert_eq!(
            found(main, wrapper, own, WIDTH),
            Answer::Known,
            "{wrapper:?}"
        );
        assert_eq!(
            found(main, wrapper, free, height),
            Answer::Known,
            "{wrapper:?}"
        );
    }
    // Its place depends on the width where the wrapper ends at the right or is centered.
    let centered = &[
        (P::Width, "fit-content"),
        (P::MarginStart, "auto"),
        (P::MarginEnd, "auto"),
    ];
    let right = &[(P::Float, "right")];
    assert_ne!(found(&[], centered, own, WIDTH), Answer::Known);
    assert_ne!(found(&[], right, own, WIDTH), Answer::Known);
    // A wrapper with its own width, or one that fills the page, passes nothing on.
    assert_eq!(
        found(row, &[(P::Width, "300px")], free, WIDTH),
        Answer::Known
    );
    assert_eq!(found(&[], &[], free, WIDTH), Answer::Known);
}

/// The first block shrinks for a wrapper that needs more than the 100 px that are left.
#[test]
fn a_box_larger_than_the_room_in_its_line_moves_the_block() {
    let found = |beside, wrapper| {
        Page {
            main: &column("1400px", &[]),
            beside,
            wrapper,
            ..PAGE
        }
        .answer()
    };
    let tall = PAGE.beside;
    assert_eq!(found(tall, &[]), Answer::SizeOnly);
    assert_eq!(found(RIGID, &[]), Answer::Known);
    // A limit that fits is no reason yet to call the block known.
    let limited = &[(P::MaxHeight, "150px")];
    assert_eq!(found(tall, limited), Answer::SizeOnly);
}

/// The rows of a grid share the room that is left, so the second one starts by the unknown
/// height. Its table and its block keep the size that their own contents give them.
#[test]
fn a_box_that_only_moves_keeps_the_size_of_its_own_contents() {
    for shown in ["block", "table"] {
        let inside = match shown {
            "table" => {
                let cell = [(P::Display, "table-cell"), (P::Height, "100px")];
                let cell = block("cell", "td", &cell, vec![]);
                block("row", "tr", &[(P::Display, "table-row")], vec![cell])
            }
            _ => block("inside", "div", &[(P::Height, "100px")], vec![]),
        };
        let own = [(P::Display, shown), (P::Width, "640px")];
        let mut read = block("read", "div", &own, vec![inside]);
        xpath(&mut read, READ);
        let mut unknown = block("unknown", "div", &[], vec![]);
        unresolved_style(&mut unknown, P::Height, "height", "var(--h)");
        let grid = [(P::Display, "grid"), (P::Height, "5000px")];
        let children = vec![
            block("beside", "div", PAGE.beside, vec![]),
            block("wrapper", "div", &[], vec![read, unknown]),
        ];
        let found = answer(block("main", "main", &grid, children));
        assert_eq!(found, Answer::SizeOnly, "{shown}");
    }
}
