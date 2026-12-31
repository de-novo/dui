//! Vertical scrollbars that a box with `overflow-y: auto` is proven not to have.
//!
//! Every expected answer is what Chrome 159 shows for the same boxes (Linux, classic scrollbars
//! of 15px): the difference of `offsetWidth` and `clientWidth`.

use super::*;
use sm::StyleProperty as P;

fn boxed(id: &str, style: &[(P, sm::StyleValue)], children: Vec<sm::Node>) -> sm::Element {
    let mut one = element(id, "div", children);
    let style = style.iter().cloned();
    one.style
        .extend(style.map(|(property, value)| declaration(property, value)));
    one
}

fn inner(id: &str, style: &[(P, sm::StyleValue)], children: Vec<sm::Node>) -> sm::Node {
    sm::Node::Element(boxed(id, style, children))
}

fn high(height: f64) -> (P, sm::StyleValue) {
    (P::Height, px(height))
}

fn scrolls() -> (P, sm::StyleValue) {
    (P::OverflowX, keyword("hidden"))
}

/// The scroll container `scroller` with `children` in a block.
fn scroller(style: &[(P, sm::StyleValue)], children: Vec<sm::Node>) -> sm::Node {
    let mut all = vec![scrolls()];
    all.extend(style.iter().cloned());
    inner("scroller", &all, children)
}

/// The layout of `content` beside classic scrollbars of 15px.
fn laid_out(content: sm::Node, measurer: &mut dyn TextMeasurer) -> (BoxTree, LayoutFacts) {
    let mut model = test_model(element("root", "div", vec![content]));
    model.environment = Some(sm::ExpansionEnvironment {
        scrollbar: Some(sm::ScrollbarEnvironment {
            kind: sm::ScrollbarType::Classic,
            auto_thickness: Some(15.0),
            thin_thickness: Some(11.0),
        }),
        ..Default::default()
    });
    let input = LayoutInput {
        component: "component".to_owned(),
        width: 500.0,
        height: 500.0,
        root_font_size: Some(16.0),
        font_scale: None,
        color_scheme: None,
        zoom: None,
    };
    layout_model_with_facts(&model, &input, measurer).expect("layout test model")
}

/// Whether `scroller` is proven to have no vertical scrollbar. An open question is never
/// answered with a width.
fn proven_absent(content: sm::Node) -> bool {
    let (tree, facts) = laid_out(content, &mut BrowserRoundedMetricsMeasurer);
    assert_eq!(box_by_id(&tree, "scroller").scrollbar.right, 0.0);
    facts["scroller"].scrollbar_inline_unknowns.is_empty()
}

/// The page box of an app shell: a growing item with `overflow-x: hidden` under a header, in a
/// column that a row of at least 900px stretches.
fn shell(content: f64, sibling: Option<sm::Node>) -> sm::Node {
    let content = inner("content", &[high(content)], vec![]);
    shell_around(content, 0.0, sibling)
}

/// The same around `content`, with a least height of the page box.
fn shell_around(content: sm::Node, least: f64, sibling: Option<sm::Node>) -> sm::Node {
    let grow = [
        (P::Grow, sm::StyleValue::Number { value: 1.0 }),
        (P::FlexBasis, length(0.0, sm::LengthUnit::Percent)),
        (P::MinHeight, px(least)),
    ];
    let fixed = [
        high(48.0),
        (P::Shrink, sm::StyleValue::Number { value: 0.0 }),
    ];
    let mut items = vec![
        inner("header", &fixed, vec![]),
        scroller(&grow, vec![content]),
    ];
    items.extend(sibling);
    let column = [
        (P::Display, keyword("flex")),
        (P::Direction, keyword("column")),
        (P::Width, px(300.0)),
    ];
    let row = [(P::Display, keyword("flex")), (P::MinHeight, px(900.0))];
    inner("row", &row, vec![inner("column", &column, items)])
}

#[test]
fn a_box_that_grows_with_its_contents_has_no_vertical_scrollbar() {
    // Less and more than the 900px of the row.
    assert!(proven_absent(shell(200.0, None)));
    assert!(proven_absent(shell(1200.0, None)));
    // A box in it whose height is not known, with and without a least height of the page box.
    for least in [0.0, 100.0] {
        let open = [(P::Height, unproven_test_length("unknown"))];
        let block = inner("block", &[], vec![inner("open", &open, vec![])]);
        assert!(proven_absent(shell_around(block, least, None)), "{least}");
    }
    // In a block, whatever the height of the text is.
    assert!(proven_absent(scroller(
        &[],
        vec![text("copy", "some words")]
    )));
    let grid = [
        (P::Display, keyword("grid")),
        (P::GridTemplateColumns, fixed_grid_tracks(&[100.0, 100.0])),
    ];
    let cells = vec![
        inner("low", &[high(30.0)], vec![]),
        inner("tall", &[high(80.0)], vec![]),
    ];
    assert!(proven_absent(scroller(
        &[],
        vec![inner("grid", &grid, cells)]
    )));
}

/// Two items that grow from a basis of 0% share the 900px in halves: the one of 600px has a bar.
#[test]
fn a_box_that_shares_the_free_space_stays_open() {
    let other = [
        (P::Grow, sm::StyleValue::Number { value: 1.0 }),
        (P::FlexBasis, length(0.0, sm::LengthUnit::Percent)),
    ];
    assert!(!proven_absent(shell(
        600.0,
        Some(inner("other", &other, vec![]))
    )));
}

#[test]
fn a_box_with_a_height_of_its_own_stays_open() {
    let tall = || vec![inner("content", &[high(90.0)], vec![])];
    assert!(!proven_absent(scroller(&[high(20.0)], tall())));
    assert!(!proven_absent(scroller(
        &[(P::MaxHeight, px(20.0))],
        tall()
    )));
    // Stretched to a line or a row that is lower than its contents.
    for display in ["flex", "grid"] {
        let line = [(P::Display, keyword(display)), high(50.0)];
        assert!(!proven_absent(inner(
            "line",
            &line,
            vec![scroller(&[], tall())]
        )));
    }
    let rows = [
        (P::Display, keyword("grid")),
        (P::GridTemplateRows, fixed_grid_tracks(&[20.0])),
    ];
    assert!(!proven_absent(inner(
        "rows",
        &rows,
        vec![scroller(&[], tall())]
    )));
}

#[test]
fn what_leaves_its_parent_counts_where_it_ends() {
    let positioned = || (P::Position, keyword("relative"));
    let absolute = |height: f64, top: f64| {
        let style = [
            (P::Position, keyword("absolute")),
            (P::Top, px(top)),
            (P::Left, px(0.0)),
            (P::Width, px(9.0)),
            high(height),
        ];
        inner("absolute", &style, vec![])
    };
    let content = || inner("content", &[high(20.0)], vec![]);
    // 9px from the top fit in 20px, 90px do not.
    assert!(proven_absent(scroller(
        &[positioned()],
        vec![content(), absolute(9.0, 0.0)]
    )));
    assert!(!proven_absent(scroller(
        &[positioned()],
        vec![content(), absolute(90.0, 0.0)]
    )));
    // The containing block is outside the scroll container, which does not scroll the box.
    assert!(proven_absent(scroller(
        &[],
        vec![content(), absolute(90.0, 0.0)]
    )));
    // A lower box around higher contents, open and as a scroll container of its own.
    let around = |clips: bool| {
        let mut style = vec![high(20.0)];
        style.extend(clips.then(|| (P::OverflowY, keyword("hidden"))));
        let content = inner("content", &[high(90.0)], vec![]);
        proven_absent(scroller(&[], vec![inner("around", &style, vec![content])]))
    };
    assert!(!around(false));
    assert!(around(true));
    // A relative offset, and a negative margin with and without padding under it.
    let moved = [high(20.0), positioned(), (P::Top, px(10.0))];
    assert!(!proven_absent(scroller(
        &[],
        vec![inner("moved", &moved, vec![])]
    )));
    let pulled = || {
        inner(
            "pulled",
            &[high(20.0), (P::MarginBottom, px(-10.0))],
            vec![],
        )
    };
    assert!(!proven_absent(scroller(&[], vec![pulled()])));
    assert!(proven_absent(scroller(
        &[(P::PaddingBottom, px(16.0))],
        vec![pulled()]
    )));
    // Turned, which moves the end of the box; the angle does not matter here.
    let turned = sm::StyleValue::Transforms {
        operations: vec![sm::TransformOperation::Rotate(sm::RotateOperation {
            rotate: sm::RotateDegrees { degrees: 90.0 },
        })],
    };
    let shifted = [high(20.0), (P::Transform, turned)];
    assert!(!proven_absent(scroller(
        &[],
        vec![inner("shifted", &shifted, vec![])]
    )));
}

/// In a line of 8px a font of 16px hangs out, 12px are scrolled. 5px of padding hold it.
#[test]
fn text_that_hangs_out_of_its_line_counts() {
    let line = |padding: f64| {
        let style = [
            (P::FontSize, px(16.0)),
            (P::LineHeight, sm::StyleValue::Number { value: 0.5 }),
            (P::PaddingBottom, px(padding)),
        ];
        proven_absent(scroller(&style, vec![text("copy", "words")]))
    };
    assert!(!line(0.0));
    assert!(line(5.0));
    // A measurer that does not know the font leaves the end of its text open.
    let copy = scroller(&[], vec![text("copy", "words")]);
    let (_, facts) = laid_out(copy, &mut DeterministicTextMeasurer::default());
    assert!(!facts["scroller"].scrollbar_inline_unknowns.is_empty());
}

/// The case of an app shell whose content is a query container (`@container/main`): its width
/// is proven through the scroll container.
#[test]
fn a_query_container_in_a_growing_box_has_a_proven_width() {
    let width = |height: Option<f64>| {
        let main = [(P::ContainerType, keyword("inline-size"))];
        let content = inner("content", &[high(90.0)], vec![]);
        let mut style = vec![(P::Width, px(300.0))];
        style.extend(height.map(high));
        let page = scroller(&style, vec![inner("main", &main, vec![content])]);
        let root = element("root", "div", vec![page]);
        let (tree, facts) =
            scrollbar_test_tree_facts(root, sm::ScrollbarType::Classic, Some(15.0), Some(11.0));
        facts["main"]
            .inline_size_input_proven
            .then_some(box_by_id(&tree, "main").width)
    };
    assert_eq!(width(None), Some(300.0));
    assert_eq!(width(Some(20.0)), None);
}
