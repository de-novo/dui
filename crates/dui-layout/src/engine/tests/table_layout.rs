//! Tables against boxes measured in Chrome 151. Contents are blocks of a fixed size, so no
//! number depends on a font.

use super::*;
use crate::engine::table::{BorderSide, BoxArea};
use sm::StyleProperty as P;

type Style = Vec<(P, sm::StyleValue)>;

fn styled(mut element: sm::Element, style: Style) -> sm::Element {
    element.style.extend(
        style
            .into_iter()
            .map(|(property, value)| declaration(property, value)),
    );
    element
}

fn nodes(elements: Vec<sm::Element>) -> Vec<sm::Node> {
    elements.into_iter().map(sm::Node::Element).collect()
}

fn block(width: f64, height: f64) -> sm::Element {
    styled(
        element(&format!("i{width}x{height}"), "div", Vec::new()),
        vec![(P::Width, px(width)), (P::Height, px(height))],
    )
}

fn spanning(mut cell: sm::Element, name: &str, count: u32) -> sm::Element {
    cell.props.insert(
        name.to_owned(),
        sm::Expr::Literal {
            value: serde_json::json!(count),
        },
    );
    cell
}

/// A cell at the top of its row.
fn td(id: &str, content: sm::Element, style: Style) -> sm::Element {
    let cell = element(id, "td", nodes(vec![content]));
    styled(
        styled(cell, vec![(P::VerticalAlign, keyword("top"))]),
        style,
    )
}

fn tr(id: &str, cells: Vec<sm::Element>) -> sm::Element {
    element(id, "tr", nodes(cells))
}

fn table(rows: Vec<sm::Element>, style: Style) -> sm::Element {
    styled(element("table", "table", nodes(rows)), style)
}

fn gaps(x: f64, y: f64) -> (P, sm::StyleValue) {
    (
        P::BorderSpacing,
        sm::StyleValue::BorderSpacing {
            horizontal: math_dimension(x, sm::LengthUnit::Px),
            vertical: math_dimension(y, sm::LengthUnit::Px),
        },
    )
}

fn border(width: f64) -> Style {
    vec![
        (P::BorderWidth, px(width)),
        (P::BorderStyle, keyword("solid")),
    ]
}

fn collapse() -> (P, sm::StyleValue) {
    (P::BorderCollapse, keyword("collapse"))
}

fn percent(value: f64) -> sm::StyleValue {
    length(value, sm::LengthUnit::Percent)
}

fn layout(root: sm::Element) -> BoxTree {
    layout_test_tree(element("root", "div", vec![sm::Node::Element(root)]))
}

/// The box of `id` from the corner of the table, to two digits as Chrome's numbers.
fn area(tree: &BoxTree, id: &str) -> [f64; 4] {
    let table = box_by_id(tree, "table");
    let node = box_by_id(tree, id);
    [node.x - table.x, node.y - table.y, node.width, node.height]
        .map(|value| (value * 100.0).round() / 100.0)
}

#[track_caller]
fn check(root: sm::Element, expected: &[(&str, [f64; 4])]) {
    let tree = layout(root);
    for (id, expected) in expected {
        assert_eq!(area(&tree, id), *expected, "{id}");
    }
}

#[test]
fn columns_take_their_widest_cell_and_spacing_is_around_every_cell() {
    check(
        table(
            vec![
                tr(
                    "r1",
                    vec![
                        td("a", block(50.0, 20.0), vec![]),
                        td("b", block(30.0, 20.0), vec![]),
                    ],
                ),
                tr(
                    "r2",
                    vec![
                        td("c", block(20.0, 20.0), vec![]),
                        td("d", block(60.0, 20.0), vec![]),
                    ],
                ),
            ],
            vec![gaps(4.0, 6.0)],
        ),
        &[
            ("table", [0.0, 0.0, 122.0, 58.0]),
            ("r1", [4.0, 6.0, 114.0, 20.0]),
            ("a", [4.0, 6.0, 50.0, 20.0]),
            ("b", [58.0, 6.0, 60.0, 20.0]),
            ("c", [4.0, 32.0, 50.0, 20.0]),
            ("d", [58.0, 32.0, 60.0, 20.0]),
        ],
    );
}

#[test]
fn a_row_span_covers_its_rows_and_moves_later_cells() {
    let tall = spanning(td("a", block(50.0, 90.0), vec![]), "rowSpan", 2);
    let tree = layout(table(
        vec![
            tr("r1", vec![tall, td("b", block(30.0, 20.0), vec![])]),
            tr("r2", vec![td("c", block(20.0, 30.0), vec![])]),
            tr(
                "r3",
                vec![
                    td("d", block(10.0, 20.0), vec![]),
                    td("e", block(10.0, 20.0), vec![]),
                ],
            ),
        ],
        vec![gaps(4.0, 6.0)],
    ));
    assert_eq!(area(&tree, "a"), [4.0, 6.0, 50.0, 90.0]);
    // The rows share the extra 34px in proportion to their heights.
    assert_eq!(area(&tree, "r1")[3], 33.6);
    assert_eq!(area(&tree, "r2")[3], 50.4);
    assert_eq!(area(&tree, "c")[0], 58.0);
    assert_eq!(area(&tree, "d")[0], 4.0);
}

#[test]
fn the_height_of_a_table_goes_to_rows_without_one() {
    let fixed = styled(
        tr("r1", vec![td("a", block(50.0, 20.0), vec![])]),
        vec![(P::Height, px(50.0))],
    );
    check(
        table(
            vec![
                fixed,
                tr("r2", vec![td("b", block(20.0, 20.0), vec![])]),
                tr(
                    "r3",
                    vec![td("c", block(20.0, 20.0), vec![(P::Height, px(40.0))])],
                ),
            ],
            vec![(P::Height, px(200.0))],
        ),
        &[
            ("r1", [0.0, 0.0, 50.0, 50.0]),
            ("r2", [0.0, 50.0, 50.0, 110.0]),
            ("r3", [0.0, 160.0, 50.0, 40.0]),
        ],
    );
}

#[test]
fn cells_place_their_content_and_share_a_height() {
    let align = |value| vec![(P::VerticalAlign, keyword(value))];
    let one = |id: &str, height, value| td(id, block(20.0, height), align(value));
    let tree = layout(table(
        vec![tr(
            "r",
            vec![
                one("a", 20.0, "top"),
                one("b", 21.0, "middle"),
                one("c", 22.0, "bottom"),
                one("d", 80.0, "top"),
            ],
        )],
        vec![],
    ));
    for id in ["a", "b", "c", "d"] {
        assert_eq!(area(&tree, id)[3], 80.0, "{id}");
    }
    assert_eq!(area(&tree, "i20x20")[1], 0.0);
    assert_eq!(area(&tree, "i20x21")[1], 29.5);
    assert_eq!(area(&tree, "i20x22")[1], 58.0);
}

/// Chrome 161: a column narrower than the `inline-flex` box in it breaks the box over two
/// lines, and its row is as high as both.
#[test]
fn a_row_is_as_high_as_an_inline_flex_box_that_its_column_breaks() {
    let second = styled(block(30.0, 10.0), Vec::new());
    let first = sm::Element {
        id: "first".to_owned(),
        ..second.clone()
    };
    let broken = styled(
        element("broken", "span", nodes(vec![first, second])),
        vec![
            (P::Display, keyword("inline-flex")),
            (P::Wrap, keyword("wrap")),
            (P::VerticalAlign, keyword("top")),
        ],
    );
    let rows = vec![
        tr(
            "r1",
            vec![
                td("c1", broken, Vec::new()),
                td("c2", block(40.0, 10.0), Vec::new()),
            ],
        ),
        tr(
            "r2",
            vec![
                td("c3", block(31.0, 10.0), Vec::new()),
                td("c4", block(39.0, 10.0), Vec::new()),
            ],
        ),
    ];
    check(
        table(
            rows,
            vec![
                (P::Width, px(80.0)),
                (P::FontSize, px(0.0)),
                (P::LineHeight, px(0.0)),
                gaps(0.0, 0.0),
            ],
        ),
        &[
            ("c1", [0.0, 0.0, 40.0, 20.0]),
            ("c2", [40.0, 0.0, 40.0, 20.0]),
            ("c3", [0.0, 20.0, 40.0, 10.0]),
        ],
    );
}

#[test]
fn a_share_of_the_height_needs_a_height_of_the_cell_or_the_table() {
    let half = || {
        styled(
            element("half", "div", Vec::new()),
            vec![(P::Width, px(20.0)), (P::Height, percent(50.0))],
        )
    };
    let middle = |style: Style| {
        styled(
            td("cell", half(), style),
            vec![(P::VerticalAlign, keyword("middle"))],
        )
    };
    let beside = || td("beside", block(20.0, 80.0), vec![]);
    let one = |cell, style| layout(table(vec![tr("r", vec![cell, beside()])], style));
    let tree = one(middle(vec![(P::Height, px(80.0))]), vec![]);
    assert_eq!(area(&tree, "half"), [0.0, 20.0, 20.0, 40.0]);
    let tree = one(middle(vec![]), vec![(P::Height, px(200.0))]);
    assert_eq!(area(&tree, "half"), [0.0, 50.0, 20.0, 100.0]);
    let tree = one(middle(vec![]), vec![]);
    assert_eq!(area(&tree, "half"), [0.0, 40.0, 20.0, 0.0]);
}

#[test]
fn a_table_in_a_cell_fills_the_final_width_of_its_column() {
    let inner = styled(
        element(
            "inner",
            "table",
            nodes(vec![tr(
                "ir",
                vec![
                    td("x", block(10.0, 20.0), vec![]),
                    td("y", block(30.0, 20.0), vec![]),
                ],
            )]),
        ),
        vec![(P::Width, percent(100.0))],
    );
    check(
        table(
            vec![tr(
                "r",
                vec![td("a", inner, vec![]), td("b", block(40.0, 20.0), vec![])],
            )],
            vec![(P::Width, px(400.0))],
        ),
        &[
            ("a", [0.0, 0.0, 200.0, 20.0]),
            ("inner", [0.0, 0.0, 200.0, 20.0]),
            ("x", [0.0, 0.0, 50.0, 20.0]),
            ("y", [50.0, 0.0, 150.0, 20.0]),
        ],
    );
}

#[test]
fn a_stretched_table_fills_its_height_with_its_rows() {
    let table = table(
        vec![tr("r", vec![td("a", block(10.0, 20.0), vec![])])],
        vec![],
    );
    let row = styled(
        element("flex", "div", nodes(vec![table])),
        vec![(P::Display, keyword("flex")), (P::Height, px(100.0))],
    );
    let tree = layout(row);
    assert_eq!(area(&tree, "table"), [0.0, 0.0, 10.0, 100.0]);
    assert_eq!(area(&tree, "a"), [0.0, 0.0, 10.0, 100.0]);
}

#[test]
fn captions_are_outside_the_part_that_is_decorated() {
    let below = styled(
        element("below", "caption", nodes(vec![block(20.0, 20.0)])),
        vec![
            (P::CaptionSide, keyword("bottom")),
            (P::MarginTop, px(3.0)),
            (P::MarginBottom, px(3.0)),
            (P::MarginStart, px(3.0)),
            (P::MarginEnd, px(3.0)),
        ],
    );
    let above = element("above", "caption", nodes(vec![block(21.0, 20.0)]));
    let mut style = border(2.0);
    style.push((P::PaddingTop, px(5.0)));
    let tree = layout(table(
        vec![
            below,
            above,
            tr("r", vec![td("a", block(50.0, 20.0), vec![])]),
        ],
        style,
    ));
    assert_eq!(area(&tree, "table"), [0.0, 0.0, 54.0, 75.0]);
    assert_eq!(area(&tree, "above"), [0.0, 0.0, 54.0, 20.0]);
    assert_eq!(area(&tree, "a"), [2.0, 27.0, 50.0, 20.0]);
    assert_eq!(area(&tree, "below"), [3.0, 52.0, 48.0, 20.0]);
    assert_eq!(
        box_by_id(&tree, "table").decoration_area,
        Some(BoxArea {
            x: 0.0,
            y: 20.0,
            width: 54.0,
            height: 29.0,
        })
    );
}

#[test]
fn collapsed_borders_are_shared_and_drawn_by_the_table() {
    let cell = |id: &str, width| td(id, block(20.0, 20.0), border(width));
    let mut style = border(5.0);
    style.extend([
        collapse(),
        gaps(10.0, 10.0),
        (P::PaddingTop, px(30.0)),
        (P::PaddingStart, px(30.0)),
    ]);
    let tree = layout(table(
        vec![tr("r", vec![cell("a", 1.0), cell("b", 3.0)])],
        style,
    ));
    // Each box has half of a line. Spacing and the padding of the table do not count.
    assert_eq!(area(&tree, "table"), [0.0, 0.0, 53.0, 30.0]);
    assert_eq!(area(&tree, "a"), [2.5, 2.5, 24.0, 25.0]);
    assert_eq!(area(&tree, "b"), [26.5, 2.5, 24.0, 25.0]);
    let lines = box_by_id(&tree, "table")
        .collapsed_borders
        .as_ref()
        .expect("the table has the lines");
    let between = lines
        .iter()
        .find(|line| line.node_id == "b")
        .expect("the wider border wins");
    assert_eq!((between.x, between.width), (25.0, 3.0));
    assert_eq!(between.side, BorderSide::Left);
    assert_eq!(
        box_by_id(&tree, "a").collapsed_borders.as_deref(),
        Some(&[][..])
    );
}

#[test]
fn columns_run_from_the_right_in_right_to_left_text() {
    let rtl = || (P::WritingDirection, keyword("rtl"));
    let cell = |id: &str, style| td(id, block(20.0, 20.0), style);
    check(
        table(
            vec![
                tr(
                    "r1",
                    vec![
                        spanning(td("a", block(20.0, 20.0), vec![]), "colSpan", 2),
                        td("b", block(10.0, 20.0), vec![]),
                    ],
                ),
                tr(
                    "r2",
                    vec![
                        td("c", block(10.0, 20.0), vec![]),
                        cell("d", vec![]),
                        td("e", block(30.0, 20.0), vec![]),
                    ],
                ),
            ],
            vec![rtl(), gaps(4.0, 6.0), (P::Width, px(300.0))],
        ),
        &[
            ("a", [150.0, 6.0, 146.0, 20.0]),
            ("b", [4.0, 6.0, 142.0, 20.0]),
            ("c", [248.67, 32.0, 47.33, 20.0]),
            ("d", [150.0, 32.0, 94.67, 20.0]),
            ("e", [4.0, 32.0, 142.0, 20.0]),
        ],
    );
    let mut left = border(2.0);
    left.push((P::BorderLeftWidth, px(10.0)));
    let tree = layout(table(
        vec![tr("r", vec![cell("a", left), cell("b", border(2.0))])],
        vec![rtl(), collapse()],
    ));
    // The left border of the first cell is between the two.
    assert_eq!(area(&tree, "table"), [0.0, 0.0, 54.0, 24.0]);
    assert_eq!(area(&tree, "a"), [27.0, 1.0, 26.0, 22.0]);
    assert_eq!(area(&tree, "b"), [1.0, 1.0, 26.0, 22.0]);
}

#[test]
fn missing_table_boxes_are_added_around_parts_and_content() {
    let part =
        |id: &str, display: &str, child| displayed(element(id, "div", nodes(vec![child])), display);
    let cell = |id: &str, width| part(id, "table-cell", block(width, 20.0));
    // Blocks beside a row share one cell, and the row after them starts a new line.
    let tree = layout(displayed(
        element(
            "table",
            "div",
            nodes(vec![
                block(20.0, 20.0),
                block(30.0, 20.0),
                part("row", "table-row", cell("a", 10.0)),
            ]),
        ),
        "table",
    ));
    assert_eq!(area(&tree, "table"), [0.0, 0.0, 30.0, 60.0]);
    assert_eq!(area(&tree, "i30x20"), [0.0, 20.0, 30.0, 20.0]);
    assert_eq!(area(&tree, "a"), [0.0, 40.0, 30.0, 20.0]);
    // Rows without a table share its columns.
    let tree = layout(element(
        "table",
        "div",
        nodes(vec![
            displayed(
                element("r1", "div", nodes(vec![cell("a", 10.0), cell("b", 20.0)])),
                "table-row",
            ),
            displayed(
                element("r2", "div", nodes(vec![cell("c", 40.0), cell("d", 5.0)])),
                "table-row",
            ),
        ]),
    ));
    assert_eq!(area(&tree, "a"), [0.0, 0.0, 40.0, 20.0]);
    assert_eq!(area(&tree, "b"), [40.0, 0.0, 20.0, 20.0]);
    assert_eq!(area(&tree, "d"), [40.0, 20.0, 20.0, 20.0]);
}

#[test]
fn table_parts_are_blocks_as_items_floats_and_outside_the_flow() {
    let cell = |id: &str, style| {
        styled(
            displayed(
                element(id, "div", nodes(vec![block(10.0, 20.0)])),
                "table-cell",
            ),
            style,
        )
    };
    let tree = layout(styled(
        element(
            "table",
            "div",
            nodes(vec![cell("a", vec![]), cell("b", vec![])]),
        ),
        vec![(P::Display, keyword("grid")), (P::Width, px(100.0))],
    ));
    assert_eq!(area(&tree, "a"), [0.0, 0.0, 100.0, 20.0]);
    assert_eq!(area(&tree, "b"), [0.0, 20.0, 100.0, 20.0]);
    let tree = layout(displayed(
        element(
            "table",
            "div",
            nodes(vec![
                cell("out", vec![(P::Position, keyword("absolute"))]),
                cell("a", vec![]),
            ]),
        ),
        "table",
    ));
    assert_eq!(area(&tree, "table"), [0.0, 0.0, 10.0, 20.0]);
    assert_eq!(area(&tree, "a"), [0.0, 0.0, 10.0, 20.0]);
}

#[test]
fn a_forced_break_ends_a_line_of_a_cell() {
    // Chrome: a cell with `b<br>c` is as wide as its widest line.
    let cell = |children: Vec<sm::Node>| {
        layout(table(
            vec![tr("row", vec![element("cell", "td", children)])],
            Vec::new(),
        ))
    };
    let line = |id: &str, content: &str| text(id, content);
    let one = cell(vec![line("a", "bb")]);
    let two = cell(vec![
        line("a", "bb"),
        sm::Node::Element(element("break", "br", Vec::new())),
        line("b", "c"),
    ]);
    assert_eq!(area(&one, "cell")[2], area(&two, "cell")[2]);
    assert!(area(&two, "cell")[3] > area(&one, "cell")[3]);
}

fn table_cell(id: &str, tag: &str, value: &str) -> sm::Element {
    displayed(
        element(id, tag, vec![text(&format!("{id}-text"), value)]),
        "table-cell",
    )
}

fn table_group(id: &str, tag: &str, display: &str, rows: Vec<sm::Element>) -> sm::Element {
    displayed(
        element(id, tag, rows.into_iter().map(sm::Node::Element).collect()),
        display,
    )
}

fn spacing_pair(
    horizontal: sm::LengthExpressionNode,
    vertical: sm::LengthExpressionNode,
) -> sm::StyleValue {
    sm::StyleValue::BorderSpacing {
        horizontal,
        vertical,
    }
}

fn fixed_test_table_with_spacing(spacing: sm::StyleValue) -> sm::Element {
    use sm::StyleProperty as P;
    let mut first = table_cell("a", "th", "first");
    first.style.push(declaration(P::Width, px(80.0)));
    first.style.push(declaration(P::PaddingStart, px(8.0)));
    first
        .style
        .push(declaration(P::BoxSizing, keyword("border-box")));
    let header = table_row(
        "header",
        vec![
            first,
            table_cell("b", "th", "B"),
            table_cell("c", "th", "C"),
        ],
    );
    let mut long = table_cell("d", "td", "averylongunbreakablevalueinthefirstcolumn");
    long.style.push(declaration(P::Width, px(900.0)));
    let body = table_row(
        "body",
        vec![long, table_cell("e", "td", "E"), table_cell("f", "td", "F")],
    );
    let mut table = displayed(
        element(
            "fixed",
            "table",
            vec![
                sm::Node::Element(table_group(
                    "head",
                    "thead",
                    "table-header-group",
                    vec![header],
                )),
                sm::Node::Element(table_group(
                    "content",
                    "tbody",
                    "table-row-group",
                    vec![body],
                )),
            ],
        ),
        "table",
    );
    table.style.push(declaration(P::Width, px(300.0)));
    table
        .style
        .push(declaration(P::TableLayout, keyword("fixed")));
    table.style.push(declaration(P::BorderSpacing, spacing));
    table
}

fn fixed_test_table(
    horizontal: sm::LengthExpressionNode,
    vertical: sm::LengthExpressionNode,
) -> sm::Element {
    fixed_test_table_with_spacing(spacing_pair(horizontal, vertical))
}

fn unresolved_spacing(text: &str) -> sm::StyleValue {
    sm::StyleValue::Unresolved {
        text: text.into(),
        reason: "test invalid border spacing".into(),
        refinement: None,
    }
}

/// GTK `ColumnView`: a column that expands takes an equal share of what the contents leave.
#[test]
fn growing_columns_are_as_wide_as_their_contents_and_share_the_rest() {
    let grow = |share: f64| vec![(P::Grow, sm::StyleValue::Number { value: share })];
    let widths_in = |shares: [f64; 2], width: f64, snapping: &str| {
        let row = |id: &str, contents: [f64; 2]| {
            let cells = contents.into_iter().enumerate();
            tr(
                id,
                cells
                    .map(|(at, width)| {
                        td(&format!("{id}{at}"), block(width, 10.0), grow(shares[at]))
                    })
                    .collect(),
            )
        };
        let rows = vec![row("head", [35.0, 47.0]), row("body", [29.0, 10.0])];
        let style = vec![
            (P::Width, px(width)),
            (P::TableLayout, keyword("grow")),
            (P::PixelSnapping, keyword(snapping)),
        ];
        let root = element("root", "div", nodes(vec![table(rows, style)]));
        let tree = layout_test_tree(root);
        ["head0", "head1", "body0", "body1"].map(|id| box_by_id(&tree, id).width)
    };
    // `Gtk.ColumnView` shares whole points, and the first column takes the one that is over.
    let whole = widths_in([1.0, 1.0], 241.0, "text-point");
    assert_eq!(whole, [115.0, 126.0, 115.0, 126.0]);
    let parts = widths_in([1.0, 1.0], 241.0, "auto");
    assert_eq!(parts, [114.5, 126.5, 114.5, 126.5]);
    let widths = |shares| widths_in(shares, 240.0, "auto");
    assert_eq!(widths([1.0, 1.0]), [114.0, 126.0, 114.0, 126.0]);
    assert_eq!(widths([0.0, 1.0]), [35.0, 205.0, 35.0, 205.0]);
    assert_eq!(widths([0.0, 0.0]), [35.0, 47.0, 35.0, 47.0]);
}

#[test]
fn a_cell_that_spans_all_columns_does_so_only_in_a_growing_table() {
    let grow = || (P::Grow, sm::StyleValue::Number { value: 1.0 });
    let columns = |layout: &str| {
        let title = vec![(P::ColumnSpan, keyword("all"))];
        let rows = vec![
            tr("title", vec![td("all", block(20.0, 10.0), title)]),
            tr(
                "body",
                vec![
                    td("first", block(35.0, 10.0), vec![grow()]),
                    td("second", block(47.0, 10.0), vec![grow()]),
                ],
            ),
        ];
        let style = vec![(P::Width, px(240.0)), (P::TableLayout, keyword(layout))];
        let tree = layout_test_tree(element("root", "div", nodes(vec![table(rows, style)])));
        ["all", "first", "second"].map(|id| box_by_id(&tree, id).width)
    };
    assert_eq!(columns("grow"), [240.0, 114.0, 126.0]);
    let [title, first, _] = columns("auto");
    assert_eq!(title, first);
}

#[test]
fn fixed_table_shares_first_row_tracks_across_groups_and_keeps_both_gaps() {
    let table = fixed_test_table(
        math_dimension(0.125, sm::LengthUnit::Rem),
        math_dimension(4.0, sm::LengthUnit::Px),
    );
    let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(table)]));
    let table = box_by_id(&tree, "fixed");
    assert_eq!(table.width, 300.0);
    for [left, middle, right] in [["a", "b", "c"], ["d", "e", "f"]] {
        for (id, x, width) in [
            (left, 2.0, 80.0),
            (middle, 84.0, 106.0),
            (right, 192.0, 106.0),
        ] {
            let cell = box_by_id(&tree, id);
            assert_eq!((cell.x, cell.width), (x, width), "{id}");
        }
    }
    let first = box_by_id(&tree, "a");
    let last = box_by_id(&tree, "d");
    assert_eq!(first.y, 4.0);
    assert!((last.y - first.y - first.height - 4.0).abs() < 0.01);
    assert!((table.height - last.y - last.height - 4.0).abs() < 0.01);
}

fn first_row(table: sm::Element, cells: &[&str]) -> Vec<(f64, f64)> {
    let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(table)]));
    cells
        .iter()
        .map(|id| {
            let cell = box_by_id(&tree, id);
            (cell.x, cell.width)
        })
        .collect()
}

#[test]
fn fixed_table_evaluates_typed_spacing_calculations() {
    let table = fixed_test_table(
        math_sum(vec![
            math_dimension(1.0, sm::LengthUnit::Em),
            math_dimension(2.0, sm::LengthUnit::Px),
        ]),
        math_dimension(4.0, sm::LengthUnit::Px),
    );
    assert_eq!(
        first_row(table, &["a", "b", "c"]),
        [(18.0, 80.0), (116.0, 74.0), (208.0, 74.0)]
    );
}

#[test]
fn fixed_table_clamps_negative_spacing_calculations() {
    let table = fixed_test_table(
        math_sum(vec![
            math_dimension(2.0, sm::LengthUnit::Px),
            math_negate(math_dimension(5.0, sm::LengthUnit::Px)),
        ]),
        math_dimension(4.0, sm::LengthUnit::Px),
    );
    assert_eq!(
        first_row(table, &["a", "b", "c"]),
        [(0.0, 80.0), (80.0, 110.0), (190.0, 110.0)]
    );
}

#[test]
fn fixed_table_has_no_gaps_for_unknown_spacing_and_follows_spans() {
    for invalid in ["var(--missing)", "10%", "-1px", "1px 2px 3px", "auto"] {
        assert_eq!(
            first_row(
                fixed_test_table_with_spacing(unresolved_spacing(invalid)),
                &["a", "b", "c"]
            ),
            [(0.0, 80.0), (80.0, 110.0), (190.0, 110.0)],
            "{invalid}"
        );
    }
    let mut table = fixed_test_table(
        math_dimension(0.0, sm::LengthUnit::Px),
        math_dimension(0.0, sm::LengthUnit::Px),
    );
    let sm::Node::Element(head) = &mut table.children[0] else {
        panic!("head")
    };
    let sm::Node::Element(row) = &mut head.children[0] else {
        panic!("row")
    };
    let sm::Node::Element(cell) = &mut row.children[0] else {
        panic!("cell")
    };
    cell.props.insert(
        "colSpan".into(),
        sm::Expr::Literal {
            value: serde_json::json!(2),
        },
    );
    // Four columns: the spanning cell gives each of its two half of its width.
    assert_eq!(
        first_row(table, &["a", "b", "c", "d", "e", "f"]),
        [
            (0.0, 80.0),
            (80.0, 110.0),
            (190.0, 110.0),
            (0.0, 40.0),
            (40.0, 40.0),
            (80.0, 110.0)
        ]
    );
}

#[test]
fn nested_fixed_tables_use_independent_tracks_and_auto_tables_keep_intrinsic_sizing() {
    let zero = || math_dimension(0.0, sm::LengthUnit::Px);
    let mut outer = fixed_test_table(
        math_dimension(2.0, sm::LengthUnit::Px),
        math_dimension(2.0, sm::LengthUnit::Px),
    );
    let mut inner = fixed_test_table(
        math_dimension(5.0, sm::LengthUnit::Px),
        math_dimension(5.0, sm::LengthUnit::Px),
    );
    inner.style[1].value = px(200.0);
    let sm::Node::Element(group) = &mut outer.children[1] else {
        panic!("group")
    };
    let sm::Node::Element(row) = &mut group.children[0] else {
        panic!("row")
    };
    let sm::Node::Element(cell) = &mut row.children[1] else {
        panic!("cell")
    };
    fn rename(element: &mut sm::Element) {
        element.id.insert_str(0, "nested-");
        for child in &mut element.children {
            if let sm::Node::Element(child) = child {
                rename(child);
            }
            if let sm::Node::Text(child) = child {
                child.id.insert_str(0, "nested-");
            }
        }
    }
    rename(&mut inner);
    cell.children = vec![sm::Node::Element(inner)];
    let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(outer)]));
    assert_eq!(box_by_id(&tree, "e").width, 106.0);
    assert_eq!(box_by_id(&tree, "nested-e").width, 50.0);
    let mut auto = fixed_test_table(zero(), zero());
    auto.style[2].value = keyword("auto");
    let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(auto)]));
    assert!(box_by_id(&tree, "d").width > 80.0);
}

/// `table-layout` and `border-spacing` are still unmodeled winners. Layout must
/// not apply their raw text: the box tree is identical with and without the
/// unmodeled declarations.
#[test]
fn table_layout_and_border_spacing_text_are_not_applied() {
    use sm::StyleProperty as P;
    let build = |with_evidence: bool| {
        let mut first = table_cell("a", "th", "first");
        first.style.push(declaration(P::Width, px(80.0)));
        let header = table_row("header", vec![first, table_cell("b", "th", "B")]);
        let long = table_cell("d", "td", "averylongunbreakablevalueinthefirstcolumn");
        let body = table_row("body", vec![long, table_cell("e", "td", "E")]);
        let mut table = displayed(
            element(
                "fixed",
                "table",
                vec![sm::Node::Element(header), sm::Node::Element(body)],
            ),
            "table",
        );
        table.style.push(declaration(P::Width, px(300.0)));
        if with_evidence {
            for (name, value) in [("table-layout", "fixed"), ("border-spacing", "2px")] {
                table.unmodeled_style.push(sm::UnmodeledStyle {
                    substituted_value: None,
                    css_property: name.into(),
                    syntax: sm::StyleSyntax::Inline,
                    text: format!("{name}:{value}"),
                    affects_paint: true,
                    affects_layout: true,
                    location: location(),
                });
            }
        }
        layout_test_tree(element("root", "div", vec![sm::Node::Element(table)]))
    };
    let without = build(false);
    let with = build(true);
    for id in ["fixed", "a", "b", "d", "e"] {
        let before = box_by_id(&without, id);
        let after = box_by_id(&with, id);
        assert_eq!(
            (before.x, before.y, before.width, before.height),
            (after.x, after.y, after.width, after.height),
            "{id}: unmodeled table text changed geometry"
        );
    }
}

#[test]
fn table_grid_minimum_and_authored_width_both_constrain_all_rows() {
    use sm::StyleProperty as P;
    let block_cell = |id: &str, width: f64| {
        let mut child = element(&format!("{id}-block"), "div", Vec::new());
        child.style.push(declaration(P::Width, px(width)));
        displayed(
            element(id, "td", vec![sm::Node::Element(child)]),
            "table-cell",
        )
    };
    for (width, expected) in [(40.0, [120.0, 60.0]), (240.0, [160.0, 80.0])] {
        let first = table_row("first", vec![block_cell("a", 36.0), block_cell("b", 60.0)]);
        let second = table_row(
            "second",
            vec![block_cell("c", 120.0), table_cell("d", "td", "Hi")],
        );
        let mut table = displayed(
            element(
                "table",
                "table",
                vec![sm::Node::Element(first), sm::Node::Element(second)],
            ),
            "table",
        );
        table.style.push(declaration(P::Width, px(width)));
        let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(table)]));
        assert_eq!(box_by_id(&tree, "table").width, expected[0] + expected[1]);
        for [left, right] in [["a", "b"], ["c", "d"]] {
            assert_eq!(box_by_id(&tree, left).width, expected[0]);
            assert_eq!(box_by_id(&tree, right).x, expected[0]);
            assert_eq!(box_by_id(&tree, right).width, expected[1]);
        }
    }
}

#[test]
fn table_columns_track_min_and_max_content_widths() {
    let wide = "aaaaaaaaaa bb";
    let narrow = "cc";
    let table = element(
        "table",
        "table",
        vec![sm::Node::Element(element(
            "tbody",
            "tbody",
            vec![
                sm::Node::Element(element(
                    "row1",
                    "tr",
                    vec![
                        sm::Node::Element(element("c1", "td", vec![text("t1", wide)])),
                        sm::Node::Element(element("c2", "td", vec![text("t2", narrow)])),
                    ],
                )),
                sm::Node::Element(element(
                    "row2",
                    "tr",
                    vec![
                        sm::Node::Element(element("c3", "td", vec![text("t3", narrow)])),
                        sm::Node::Element(element("c4", "td", vec![text("t4", wide)])),
                    ],
                )),
            ],
        ))],
    );
    let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(table)]));
    let columns = ["c1", "c2", "c3", "c4"].map(|id| {
        let cell = box_by_id(&tree, id);
        (cell.x, cell.width)
    });
    assert_eq!(columns[0], columns[2]);
    assert_eq!(columns[1], columns[3]);
    assert_eq!(columns[0].1, columns[1].1);
}

#[test]
fn explicit_ua_table_display_values_layout_row_groups() {
    let head = table_group(
        "head",
        "thead",
        "table-header-group",
        vec![table_row(
            "head-row",
            vec![
                table_cell("head-c1", "th", "crate"),
                table_cell("head-c2", "th", "responsibility"),
            ],
        )],
    );
    let body = table_group(
        "body",
        "tbody",
        "table-row-group",
        vec![table_row(
            "body-row",
            vec![
                table_cell("body-c1", "td", "core"),
                table_cell("body-c2", "td", "deterministic model"),
            ],
        )],
    );
    let foot = table_group(
        "foot",
        "tfoot",
        "table-footer-group",
        vec![table_row(
            "foot-row",
            vec![
                table_cell("foot-c1", "td", "end"),
                table_cell("foot-c2", "td", "footer"),
            ],
        )],
    );
    let table = displayed(
        element(
            "table",
            "table",
            vec![
                sm::Node::Element(head),
                sm::Node::Element(foot),
                sm::Node::Element(body),
            ],
        ),
        "table",
    );

    let tree = layout_test_tree(table);
    let head_box = box_by_id(&tree, "head");
    let body_box = box_by_id(&tree, "body");
    let foot_box = box_by_id(&tree, "foot");
    assert!(head_box.height > 0.0);
    assert!(body_box.height > 0.0);
    assert!(foot_box.height > 0.0);
    assert!(head_box.y < body_box.y);
    assert!(body_box.y < foot_box.y);
    let head_first = box_by_id(&tree, "head-c1");
    let body_first = box_by_id(&tree, "body-c1");
    let foot_first = box_by_id(&tree, "foot-c1");
    assert!((head_first.x - body_first.x).abs() < 0.01);
    assert!((head_first.width - body_first.width).abs() < 0.01);
    assert!((body_first.x - foot_first.x).abs() < 0.01);
}

#[test]
fn nowrap_cell_keeps_its_entire_line_in_the_table_minimum() {
    let mut cell = table_cell("value", "td", "alpha beta gamma");
    cell.style.push(declaration(
        sm::StyleProperty::WhiteSpace,
        keyword("nowrap"),
    ));
    let mut table = displayed(
        element(
            "table",
            "table",
            vec![sm::Node::Element(table_row("row", vec![cell]))],
        ),
        "table",
    );
    table
        .style
        .push(declaration(sm::StyleProperty::Width, px(32.)));
    let tree = layout_test_tree(table);
    let value = box_by_id(&tree, "value");
    assert_eq!(value.text_lines.len(), 1);
    assert!(value.width + 0.01 >= value.text_lines[0].width);
    assert!(value.width > 32.);
}

#[test]
fn auto_tracks_respect_definite_cell_widths_and_align_both_rows() {
    use sm::StyleProperty as P;
    for width in [120., 500.] {
        let mut a = table_cell("a", "th", "A");
        let mut b = table_cell("b", "th", "B");
        for (cell, sizing) in [(&mut a, "border-box"), (&mut b, "content-box")] {
            cell.style.extend([
                declaration(P::Width, px(80.)),
                declaration(P::PaddingStart, px(8.)),
                declaration(P::PaddingEnd, px(8.)),
                declaration(P::BoxSizing, keyword(sizing)),
                declaration(P::TextAlign, keyword("right")),
            ]);
        }
        let mut table = displayed(
            element(
                "table",
                "table",
                vec![
                    sm::Node::Element(table_row("head", vec![a, b])),
                    sm::Node::Element(table_row(
                        "body",
                        vec![table_cell("c", "td", "1"), table_cell("d", "td", "2")],
                    )),
                ],
            ),
            "table",
        );
        table.style.push(declaration(P::Width, px(width)));
        let tree = layout_test_tree(table);
        let a = box_by_id(&tree, "a");
        let b = box_by_id(&tree, "b");

        assert!(a.x + a.width <= b.x + 0.01);
        assert_eq!(a.width, box_by_id(&tree, "c").width);
        assert_eq!(b.width, box_by_id(&tree, "d").width);
        // The widths of the cells are preferences: Chrome shrinks them to their content.
        assert!((a.width + b.width - width).abs() < 0.01);
    }
}

#[test]
fn auto_cell_fills_its_assigned_column_after_intrinsic_sizing() {
    let mut cell = table_cell("value", "td", "/");
    cell.style.extend([
        declaration(sm::StyleProperty::MaxWidth, px(0.)),
        declaration(sm::StyleProperty::PaddingStart, px(16.)),
        declaration(sm::StyleProperty::OverflowX, keyword("hidden")),
    ]);
    let mut table = displayed(
        element(
            "table",
            "table",
            vec![
                sm::Node::Element(table_row(
                    "head",
                    vec![
                        table_cell("label", "th", "Page"),
                        table_cell("count", "th", "Views"),
                    ],
                )),
                sm::Node::Element(table_row(
                    "body",
                    vec![cell, table_cell("number", "td", "42")],
                )),
            ],
        ),
        "table",
    );
    table
        .style
        .push(declaration(sm::StyleProperty::Width, px(380.)));
    let tree = layout_test_tree(table);
    let value = box_by_id(&tree, "value");
    let label = box_by_id(&tree, "label");
    assert_eq!(value.width, label.width);
    assert!(value.width > 16.);
    assert_eq!(value.x + value.width, box_by_id(&tree, "number").x);
}

#[test]
fn explicit_table_cells_wrap_text_and_share_row_height() {
    let mut table = displayed(
        element(
            "table",
            "table",
            vec![sm::Node::Element(table_group(
                "body",
                "tbody",
                "table-row-group",
                vec![table_row(
                    "row",
                    vec![
                        table_cell(
                            "long",
                            "td",
                            "alpha beta gamma delta epsilon zeta eta theta",
                        ),
                        table_cell("short", "td", "short"),
                    ],
                )],
            ))],
        ),
        "table",
    );
    table
        .style
        .push(declaration(sm::StyleProperty::Width, px(160.0)));

    let tree = layout_test_tree(table);
    let long = box_by_id(&tree, "long");
    let short = box_by_id(&tree, "short");
    let row = box_by_id(&tree, "row");
    assert!(long.height > 30.0, "long cell did not wrap: {long:?}");
    assert!((long.height - short.height).abs() < 0.01);
    assert!((row.height - long.height).abs() < 0.01);
}

#[test]
fn table_caption_is_a_caption_box_and_columns_make_no_box() {
    let caption_text = element(
        "caption-text",
        "span",
        vec![text("caption-lit", "Caption text")],
    );
    let caption = displayed(
        element("caption", "caption", vec![sm::Node::Element(caption_text)]),
        "table-caption",
    );
    let column = displayed(element("column", "col", Vec::new()), "table-column");
    let column_group = displayed(
        element("columns", "colgroup", vec![sm::Node::Element(column)]),
        "table-column-group",
    );
    let body = table_group(
        "body",
        "tbody",
        "table-row-group",
        vec![table_row("row", vec![table_cell("cell", "td", "body")])],
    );
    let table = displayed(
        element(
            "table",
            "table",
            vec![
                sm::Node::Element(column_group),
                sm::Node::Element(body),
                sm::Node::Element(caption),
            ],
        ),
        "table",
    );

    let tree = layout_test_tree(table);
    let caption_box = box_by_id(&tree, "caption");
    let body_box = box_by_id(&tree, "body");
    assert!(caption_box.height > 0.0);
    assert!(caption_box.y < body_box.y);
    assert!(
        caption_box
            .children
            .iter()
            .any(|child| child.id == "caption-text")
    );
    let mut boxes = Vec::new();
    flatten_boxes(&tree.root, &mut boxes);
    assert!(!boxes.iter().any(|node| node.id == "column"));
    assert!(!boxes.iter().any(|node| node.id == "columns"));
}

#[test]
fn inherited_caption_side_bottom_places_the_caption_below_the_table_rows() {
    let caption = displayed(
        element(
            "bottom-caption",
            "caption",
            vec![text("bottom-caption-text", "Caption below")],
        ),
        "table-caption",
    );
    let body = table_group(
        "bottom-body",
        "tbody",
        "table-row-group",
        vec![table_row(
            "bottom-row",
            vec![table_cell("bottom-cell", "td", "body")],
        )],
    );
    let mut table = displayed(
        element(
            "bottom-table",
            "table",
            vec![sm::Node::Element(body), sm::Node::Element(caption)],
        ),
        "table",
    );
    table.style.push(declaration(
        sm::StyleProperty::CaptionSide,
        keyword("bottom"),
    ));

    let tree = layout_test_tree(table);
    let caption_box = box_by_id(&tree, "bottom-caption");
    let body_box = box_by_id(&tree, "bottom-body");
    assert!(caption_box.height > 0.0, "{caption_box:?}");
    assert!(body_box.height > 0.0, "{body_box:?}");
    assert!(
        caption_box.y >= body_box.y + body_box.height - 0.01,
        "caption must follow the table rows: caption {caption_box:?}, body {body_box:?}"
    );
}

#[test]
fn consecutive_table_cells_without_a_row_get_anonymous_table_objects() {
    let wrapper = element(
        "wrapper",
        "div",
        vec![
            sm::Node::Element(table_cell("c1", "div", "first")),
            text("formatting", " \n  "),
            sm::Node::Element(table_cell("c2", "div", "second")),
        ],
    );

    let tree = layout_test_tree(wrapper);
    let first = box_by_id(&tree, "c1");
    let second = box_by_id(&tree, "c2");
    assert!((first.y - second.y).abs() < 0.01);
    assert!(second.x >= first.x + first.width - 0.01);
    assert_eq!(
        tree.root
            .children
            .iter()
            .map(|child| child.id.as_str())
            .collect::<Vec<_>>(),
        vec!["c1", "c2"]
    );
    let mut boxes = Vec::new();
    flatten_boxes(&tree.root, &mut boxes);
    assert!(
        !boxes
            .iter()
            .any(|node| node.kind.starts_with("anonymous-table"))
    );

    let table = displayed(
        element(
            "table",
            "div",
            vec![
                sm::Node::Element(table_cell("direct-c1", "div", "first")),
                sm::Node::Element(table_cell("direct-c2", "div", "second")),
            ],
        ),
        "inline-table",
    );
    let tree = layout_test_tree(table);
    assert_eq!(
        tree.root
            .children
            .iter()
            .map(|child| child.id.as_str())
            .collect::<Vec<_>>(),
        vec!["direct-c1", "direct-c2"]
    );
}
