//! Tables against boxes measured in Chrome 151. Contents are blocks of a fixed size, so no
//! number depends on a font.
use super::*;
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
