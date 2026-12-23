//! Multi-column fragmentation. Every expected value was measured in Chrome 159 with
//! `getBoundingClientRect`, `getClientRects` and text ranges on the same structure, with
//! 20px line boxes (`font: 16px/20px`), relative to the multi-column container.

use super::*;
use sm::StyleProperty as P;

const TOLERANCE: f64 = 0.02;

fn number(value: f64) -> sm::StyleValue {
    sm::StyleValue::Number { value }
}

/// A block with `count` lines, one word each.
fn lines_block(id: &str, count: usize) -> sm::Element {
    let value: Vec<String> = (0..count).map(|i| format!("w{i}")).collect();
    let mut block = element(
        id,
        "div",
        vec![text(&format!("{id}-text"), &value.join("\n"))],
    );
    block
        .style
        .push(declaration(P::WhiteSpace, keyword("pre-line")));
    block
}

fn sized(id: &str, height: f64) -> sm::Element {
    let mut block = element(id, "div", Vec::new());
    block.style.push(declaration(P::Height, px(height)));
    block
}

fn columns(count: f64, children: Vec<sm::Element>) -> sm::Element {
    let mut container = element(
        "columns",
        "div",
        children.into_iter().map(sm::Node::Element).collect(),
    );
    container.style.extend([
        declaration(P::ColumnCount, number(count)),
        declaration(P::ColumnGap, px(10.0)),
        declaration(P::Width, px(320.0)),
        declaration(P::LineHeight, px(20.0)),
        declaration(P::FontSize, px(16.0)),
    ]);
    container
}

fn own_lines(count: f64, lines: usize) -> sm::Element {
    let mut container = columns(count, Vec::new());
    let value: Vec<String> = (0..lines).map(|i| format!("w{i}")).collect();
    container.children = vec![text("columns-text", &value.join("\n"))];
    container
        .style
        .push(declaration(P::WhiteSpace, keyword("pre-line")));
    container
}

fn close(actual: f64, expected: f64) -> bool {
    (actual - expected).abs() <= TOLERANCE
}

fn assert_rect(node: &BoxNode, expected: [f64; 4]) {
    let actual = [node.x, node.y, node.width, node.height];
    assert!(
        actual.iter().zip(expected).all(|(a, e)| close(*a, e)),
        "{}: expected {expected:?}, got {actual:?}",
        node.id
    );
}

fn assert_fragments(node: &BoxNode, expected: &[[f64; 4]]) {
    let actual: Vec<[f64; 4]> = node
        .block_fragments
        .iter()
        .map(|f| [node.x + f.x, node.y + f.y, f.width, f.height])
        .collect();
    assert!(
        actual.len() == expected.len()
            && actual
                .iter()
                .zip(expected)
                .all(|(a, e)| a.iter().zip(e).all(|(a, e)| close(*a, *e))),
        "{}: expected fragments {expected:?}, got {actual:?}",
        node.id
    );
}

/// The top-left corner of every line of `node`, in container coordinates.
fn line_corners(node: &BoxNode) -> Vec<(f64, f64)> {
    node.text_lines
        .iter()
        .map(|line| (node.x + line.x, node.y + line.y))
        .collect()
}

fn assert_lines(node: &BoxNode, expected: &[(f64, f64)]) {
    let actual = line_corners(node);
    assert!(
        actual.len() == expected.len()
            && actual
                .iter()
                .zip(expected)
                .all(|(a, e)| close(a.0, e.0) && close(a.1, e.1)),
        "{}: expected lines {expected:?}, got {actual:?}",
        node.id
    );
}

fn resolved(tree: &BoxTree) {
    let mut boxes = Vec::new();
    flatten_boxes(&tree.root, &mut boxes);
    for node in boxes {
        assert!(
            !node
                .unresolved
                .iter()
                .any(|entry| entry.contains("multicol")),
            "{}: {:?}",
            node.id,
            node.unresolved
        );
    }
}

#[test]
fn lines_of_one_block_are_split_over_balanced_columns_keeping_two_orphans_and_widows() {
    let tree = layout_test_tree(columns(3.0, vec![lines_block("p", 7)]));
    resolved(&tree);
    assert_rect(box_by_id(&tree, "columns"), [0.0, 0.0, 320.0, 60.0]);
    let block = box_by_id(&tree, "p");
    assert_rect(block, [0.0, 0.0, 320.0, 60.0]);
    assert_fragments(
        block,
        &[
            [0.0, 0.0, 100.0, 60.0],
            [110.0, 0.0, 100.0, 60.0],
            [220.0, 0.0, 100.0, 40.0],
        ],
    );
    assert_lines(
        block,
        &[
            (0.0, 0.0),
            (0.0, 20.0),
            (0.0, 40.0),
            (110.0, 0.0),
            (110.0, 20.0),
            (220.0, 0.0),
            (220.0, 20.0),
        ],
    );
}

#[test]
fn one_orphan_and_one_widow_let_the_columns_fill() {
    let mut container = columns(3.0, vec![lines_block("p", 7)]);
    container.style.extend([
        declaration(P::MinimumLinesBeforeBreak, number(1.0)),
        declaration(P::MinimumLinesAfterBreak, number(1.0)),
    ]);
    let tree = layout_test_tree(container);
    resolved(&tree);
    let block = box_by_id(&tree, "p");
    assert_fragments(
        block,
        &[
            [0.0, 0.0, 100.0, 60.0],
            [110.0, 0.0, 100.0, 60.0],
            [220.0, 0.0, 100.0, 20.0],
        ],
    );
}

#[test]
fn a_sliced_block_keeps_its_top_edges_in_the_first_column_and_its_bottom_in_the_last() {
    let mut block = lines_block("p", 7);
    block.style.extend([
        declaration(P::PaddingTop, px(5.0)),
        declaration(P::PaddingBottom, px(5.0)),
        declaration(P::PaddingStart, px(5.0)),
        declaration(P::PaddingEnd, px(5.0)),
    ]);
    for (width, style) in [
        (P::BorderTopWidth, P::BorderTopStyle),
        (P::BorderBottomWidth, P::BorderBottomStyle),
        (P::BorderLeftWidth, P::BorderLeftStyle),
        (P::BorderRightWidth, P::BorderRightStyle),
    ] {
        block.style.push(declaration(width, px(2.0)));
        block.style.push(declaration(style, keyword("solid")));
    }
    let tree = layout_test_tree(columns(3.0, vec![block]));
    resolved(&tree);
    let block = box_by_id(&tree, "p");
    assert_fragments(
        block,
        &[
            [0.0, 0.0, 100.0, 60.0],
            [110.0, 0.0, 100.0, 60.0],
            [220.0, 0.0, 100.0, 47.0],
        ],
    );
    assert_lines(
        block,
        &[
            (7.0, 7.0),
            (7.0, 27.0),
            (117.0, 0.0),
            (117.0, 20.0),
            (117.0, 40.0),
            (227.0, 0.0),
            (227.0, 20.0),
        ],
    );
}

#[test]
fn only_column_forces_a_column_break() {
    let mut second = sized("b", 20.0);
    second
        .style
        .push(declaration(P::BreakBefore, keyword("column")));
    let mut third = sized("c", 10.0);
    third
        .style
        .push(declaration(P::BreakAfter, keyword("column")));
    let tree = layout_test_tree(columns(
        3.0,
        vec![sized("a", 30.0), second, third, sized("d", 10.0)],
    ));
    resolved(&tree);
    assert_rect(box_by_id(&tree, "columns"), [0.0, 0.0, 320.0, 30.0]);
    assert_rect(box_by_id(&tree, "a"), [0.0, 0.0, 100.0, 30.0]);
    assert_rect(box_by_id(&tree, "b"), [110.0, 0.0, 100.0, 20.0]);
    assert_rect(box_by_id(&tree, "c"), [110.0, 20.0, 100.0, 10.0]);
    assert_rect(box_by_id(&tree, "d"), [220.0, 0.0, 100.0, 10.0]);

    // `left`, `all` and `recto` force no column break; empty blocks are split anywhere.
    let blocks = ["left", "all", "recto"]
        .into_iter()
        .enumerate()
        .map(|(index, value)| {
            let mut block = sized(&format!("k{index}"), 20.0);
            block
                .style
                .push(declaration(P::BreakBefore, keyword(value)));
            block
        });
    let tree = layout_test_tree(columns(
        3.0,
        std::iter::once(sized("k", 20.0)).chain(blocks).collect(),
    ));
    resolved(&tree);
    assert!(close(box_by_id(&tree, "columns").height, 80.0 / 3.0));
    assert_fragments(
        box_by_id(&tree, "k0"),
        &[
            [0.0, 20.0, 100.0, 20.0 / 3.0],
            [110.0, 0.0, 100.0, 40.0 / 3.0],
        ],
    );
    assert_rect(box_by_id(&tree, "k2"), [220.0, 20.0 / 3.0, 100.0, 20.0]);
}

#[test]
fn more_forced_breaks_than_columns_overflow_inline() {
    let mut second = sized("b", 10.0);
    second
        .style
        .push(declaration(P::BreakAfter, keyword("column")));
    let mut fourth = sized("d", 10.0);
    fourth
        .style
        .push(declaration(P::BreakBefore, keyword("column")));
    let tree = layout_test_tree(columns(
        2.0,
        vec![
            sized("a", 30.0),
            second,
            sized("c", 10.0),
            fourth,
            sized("e", 10.0),
        ],
    ));
    resolved(&tree);
    assert_rect(box_by_id(&tree, "columns"), [0.0, 0.0, 320.0, 40.0]);
    assert_rect(box_by_id(&tree, "b"), [0.0, 30.0, 155.0, 10.0]);
    assert_rect(box_by_id(&tree, "c"), [165.0, 0.0, 155.0, 10.0]);
    assert_rect(box_by_id(&tree, "d"), [330.0, 0.0, 155.0, 10.0]);
    assert_rect(box_by_id(&tree, "e"), [330.0, 10.0, 155.0, 10.0]);
}

#[test]
fn break_after_avoid_moves_the_break_and_the_balance() {
    let mut second = sized("b", 20.0);
    second
        .style
        .push(declaration(P::BreakAfter, keyword("avoid")));
    let tree = layout_test_tree(columns(
        2.0,
        vec![sized("a", 20.0), second, sized("c", 20.0), sized("d", 20.0)],
    ));
    resolved(&tree);
    assert_rect(box_by_id(&tree, "columns"), [0.0, 0.0, 320.0, 60.0]);
    assert_rect(box_by_id(&tree, "c"), [0.0, 40.0, 155.0, 20.0]);
    assert_rect(box_by_id(&tree, "d"), [165.0, 0.0, 155.0, 20.0]);
}

#[test]
fn the_first_guess_is_the_content_height_over_the_columns() {
    // 12 + 20 + max(5, 9) + 20 + 20 = 81 over two columns fits at 40.5.
    let mut first = sized("a", 20.0);
    first.style.extend([
        declaration(P::MarginTop, px(12.0)),
        declaration(P::MarginBottom, px(5.0)),
        declaration(P::BreakInside, keyword("avoid")),
    ]);
    let mut second = sized("b", 20.0);
    second.style.extend([
        declaration(P::MarginTop, px(9.0)),
        declaration(P::BreakInside, keyword("avoid")),
    ]);
    let mut third = sized("c", 20.0);
    third
        .style
        .push(declaration(P::BreakInside, keyword("avoid")));
    let mut container = columns(2.0, vec![first, second, third]);
    for property in [
        P::PaddingTop,
        P::PaddingBottom,
        P::PaddingStart,
        P::PaddingEnd,
    ] {
        container.style.push(declaration(property, px(3.0)));
    }
    for (width, style) in [
        (P::BorderTopWidth, P::BorderTopStyle),
        (P::BorderBottomWidth, P::BorderBottomStyle),
        (P::BorderLeftWidth, P::BorderLeftStyle),
        (P::BorderRightWidth, P::BorderRightStyle),
    ] {
        container.style.push(declaration(width, px(1.0)));
        container.style.push(declaration(style, keyword("solid")));
    }
    let tree = layout_test_tree(container);
    resolved(&tree);
    assert_rect(box_by_id(&tree, "columns"), [0.0, 0.0, 328.0, 48.5]);
    assert_rect(box_by_id(&tree, "a"), [4.0, 16.0, 155.0, 20.0]);
    assert_rect(box_by_id(&tree, "b"), [169.0, 4.0, 155.0, 20.0]);
    assert_rect(box_by_id(&tree, "c"), [169.0, 24.0, 155.0, 20.0]);
}

#[test]
fn the_container_s_own_lines_wrap_and_split_at_the_column_width() {
    let tree = layout_test_tree(own_lines(2.0, 5));
    resolved(&tree);
    let container = box_by_id(&tree, "columns");
    assert_rect(container, [0.0, 0.0, 320.0, 60.0]);
    assert_lines(
        container,
        &[
            (0.0, 0.0),
            (0.0, 20.0),
            (0.0, 40.0),
            (165.0, 0.0),
            (165.0, 20.0),
        ],
    );
    // Rules go in the gap between the two columns that have content.
    assert_eq!(
        container.gaps,
        vec![crate::GapSegment {
            axis: crate::GapAxis::Column,
            x: 155.0,
            y: 0.0,
            width: 10.0,
            height: 60.0,
            cells: Vec::new(),
        }]
    );
}

#[test]
fn every_gap_between_filled_columns_is_exported() {
    let tree = layout_test_tree(columns(3.0, vec![lines_block("p", 7)]));
    let gaps = &box_by_id(&tree, "columns").gaps;
    assert_eq!(gaps.len(), 2, "{gaps:?}");
    assert!(
        close(gaps[0].x, 100.0) && close(gaps[1].x, 210.0),
        "{gaps:?}"
    );
    assert!(
        gaps.iter()
            .all(|gap| close(gap.height, 60.0) && close(gap.width, 10.0))
    );
    // A column without content has no rule before it.
    let tree = layout_test_tree(columns(3.0, vec![sized("a", 10.0)]));
    let gaps = &box_by_id(&tree, "columns").gaps;
    assert!(gaps.len() <= 2, "{gaps:?}");
}

#[test]
fn a_definite_height_still_balances() {
    let mut container = own_lines(2.0, 4);
    container.style.extend([
        declaration(P::Height, px(100.0)),
        declaration(P::MinimumLinesBeforeBreak, number(1.0)),
        declaration(P::MinimumLinesAfterBreak, number(1.0)),
    ]);
    let tree = layout_test_tree(container);
    resolved(&tree);
    assert_lines(
        box_by_id(&tree, "columns"),
        &[(0.0, 0.0), (0.0, 20.0), (165.0, 0.0), (165.0, 20.0)],
    );
}

#[test]
fn column_fill_auto_fills_and_overflows_into_more_columns() {
    let mut container = own_lines(2.0, 7);
    container.style.extend([
        declaration(P::Height, px(50.0)),
        declaration(P::ColumnFill, keyword("auto")),
    ]);
    let tree = layout_test_tree(container);
    resolved(&tree);
    // The last break would leave one widow and one orphan: no break is better, so the
    // natural one stays.
    assert_lines(
        box_by_id(&tree, "columns"),
        &[
            (0.0, 0.0),
            (0.0, 20.0),
            (165.0, 0.0),
            (165.0, 20.0),
            (330.0, 0.0),
            (330.0, 20.0),
            (495.0, 0.0),
        ],
    );
}

fn with_column_height(mut container: sm::Element, height: f64) -> sm::Element {
    container.style.extend([
        declaration(P::ColumnHeight, px(height)),
        declaration(P::MinimumLinesBeforeBreak, number(1.0)),
        declaration(P::MinimumLinesAfterBreak, number(1.0)),
    ]);
    container
}

#[test]
fn column_height_wraps_rows_and_balances_the_last_one() {
    let tree = layout_test_tree(with_column_height(own_lines(2.0, 10), 80.0));
    resolved(&tree);
    let container = box_by_id(&tree, "columns");
    assert_rect(container, [0.0, 0.0, 320.0, 176.0]);
    let mut expected: Vec<(f64, f64)> = Vec::new();
    for x in [0.0, 165.0] {
        for y in [0.0, 20.0, 40.0, 60.0] {
            expected.push((x, y));
        }
    }
    expected.extend([(0.0, 96.0), (165.0, 96.0)]);
    assert_lines(container, &expected);
    // One rule per row.
    assert_eq!(container.gaps.len(), 2, "{:?}", container.gaps);
    assert!(close(container.gaps[1].y, 96.0) && close(container.gaps[1].height, 80.0));

    // `column-fill: auto` fills the last row too, and `row-gap` separates the rows.
    let mut filled = with_column_height(own_lines(2.0, 10), 80.0);
    filled
        .style
        .push(declaration(P::ColumnFill, keyword("auto")));
    filled.style.push(declaration(P::RowGap, px(4.0)));
    let tree = layout_test_tree(filled);
    let lines = line_corners(box_by_id(&tree, "columns"));
    assert_eq!(&lines[8..], &[(0.0, 84.0), (0.0, 104.0)]);
}

#[test]
fn column_wrap_nowrap_overflows_inline() {
    let mut container = with_column_height(own_lines(2.0, 10), 40.0);
    container
        .style
        .push(declaration(P::ColumnWrap, keyword("nowrap")));
    let tree = layout_test_tree(container);
    resolved(&tree);
    let container = box_by_id(&tree, "columns");
    assert_rect(container, [0.0, 0.0, 320.0, 40.0]);
    let tops: Vec<f64> = line_corners(container).iter().map(|(x, _)| *x).collect();
    assert_eq!(
        tops,
        [
            0.0, 0.0, 165.0, 165.0, 330.0, 330.0, 495.0, 495.0, 660.0, 660.0
        ]
    );
}

#[test]
fn a_spanner_splits_the_columns_into_sets_without_collapsing_margins() {
    let mut spanner = sized("s", 10.0);
    spanner.style.extend([
        declaration(P::ColumnSpan, keyword("all")),
        declaration(P::MarginTop, px(8.0)),
        declaration(P::MarginBottom, px(8.0)),
    ]);
    let mut after = lines_block("b", 5);
    after.style.push(declaration(P::MarginTop, px(6.0)));
    let mut container = columns(2.0, vec![lines_block("a", 3), spanner, after]);
    container.style.extend([
        declaration(P::MinimumLinesBeforeBreak, number(1.0)),
        declaration(P::MinimumLinesAfterBreak, number(1.0)),
    ]);
    let tree = layout_test_tree(container);
    resolved(&tree);
    assert_rect(box_by_id(&tree, "columns"), [0.0, 0.0, 320.0, 126.0]);
    assert_fragments(
        box_by_id(&tree, "a"),
        &[[0.0, 0.0, 155.0, 40.0], [165.0, 0.0, 155.0, 20.0]],
    );
    assert_rect(box_by_id(&tree, "s"), [0.0, 48.0, 320.0, 10.0]);
    let after = box_by_id(&tree, "b");
    assert_rect(after, [0.0, 66.0, 320.0, 60.0]);
    assert_fragments(
        after,
        &[[0.0, 72.0, 155.0, 54.0], [165.0, 66.0, 155.0, 60.0]],
    );
    assert_lines(
        after,
        &[
            (0.0, 72.0),
            (0.0, 92.0),
            (165.0, 66.0),
            (165.0, 86.0),
            (165.0, 106.0),
        ],
    );
    // Each column set has its own rule.
    let gaps = &box_by_id(&tree, "columns").gaps;
    assert_eq!(gaps.len(), 2, "{gaps:?}");
    assert!(
        close(gaps[1].y, 66.0) && close(gaps[1].height, 60.0),
        "{gaps:?}"
    );
}

#[test]
fn a_bottom_margin_before_a_spanner_is_truncated() {
    let mut before = lines_block("a", 3);
    before.style.push(declaration(P::MarginBottom, px(7.0)));
    let mut spanner = sized("s", 10.0);
    spanner
        .style
        .push(declaration(P::ColumnSpan, keyword("all")));
    let mut container = columns(2.0, vec![before, spanner, lines_block("b", 1)]);
    container.style.extend([
        declaration(P::MinimumLinesBeforeBreak, number(1.0)),
        declaration(P::MinimumLinesAfterBreak, number(1.0)),
    ]);
    let tree = layout_test_tree(container);
    resolved(&tree);
    assert_rect(box_by_id(&tree, "columns"), [0.0, 0.0, 320.0, 70.0]);
    assert_rect(box_by_id(&tree, "s"), [0.0, 40.0, 320.0, 10.0]);
}

fn edged(mut block: sm::Element, clone: bool) -> sm::Element {
    for property in [
        P::PaddingTop,
        P::PaddingBottom,
        P::PaddingStart,
        P::PaddingEnd,
    ] {
        block.style.push(declaration(property, px(5.0)));
    }
    for (width, style) in [
        (P::BorderTopWidth, P::BorderTopStyle),
        (P::BorderBottomWidth, P::BorderBottomStyle),
        (P::BorderLeftWidth, P::BorderLeftStyle),
        (P::BorderRightWidth, P::BorderRightStyle),
    ] {
        block.style.push(declaration(width, px(2.0)));
        block.style.push(declaration(style, keyword("solid")));
    }
    if clone {
        block
            .style
            .push(declaration(P::BoxDecorationBreak, keyword("clone")));
    }
    block
}

#[test]
fn a_cloned_block_repeats_its_edges_in_every_column_and_keeps_room_for_them() {
    let tree = layout_test_tree(columns(3.0, vec![edged(lines_block("p", 7), true)]));
    resolved(&tree);
    assert_rect(box_by_id(&tree, "columns"), [0.0, 0.0, 320.0, 74.0]);
    let block = box_by_id(&tree, "p");
    assert_fragments(
        block,
        &[
            [0.0, 0.0, 100.0, 74.0],
            [110.0, 0.0, 100.0, 74.0],
            [220.0, 0.0, 100.0, 54.0],
        ],
    );
    assert_lines(
        block,
        &[
            (7.0, 7.0),
            (7.0, 27.0),
            (7.0, 47.0),
            (117.0, 7.0),
            (117.0, 27.0),
            (227.0, 7.0),
            (227.0, 27.0),
        ],
    );

    let mut container = columns(3.0, vec![edged(lines_block("p", 7), true)]);
    container.style.extend([
        declaration(P::MinimumLinesBeforeBreak, number(1.0)),
        declaration(P::MinimumLinesAfterBreak, number(1.0)),
    ]);
    let tree = layout_test_tree(container);
    resolved(&tree);
    assert_fragments(
        box_by_id(&tree, "p"),
        &[
            [0.0, 0.0, 100.0, 74.0],
            [110.0, 0.0, 100.0, 74.0],
            [220.0, 0.0, 100.0, 34.0],
        ],
    );
}

// Review fixes. Expected values were measured in Chrome 160 (headless shell 1260) with the
// same structures, 20px lines, a 320px container and a 10px gap unless stated otherwise.

fn percent(value: f64) -> sm::StyleValue {
    sm::StyleValue::Length {
        value,
        unit: sm::LengthUnit::Percent,
    }
}

#[test]
fn a_break_that_would_leave_an_orphan_stretches_the_balance() {
    // 2 lines in 2 columns stay together at height 40, not one line per column.
    let tree = layout_test_tree(columns(2.0, vec![lines_block("p", 2)]));
    resolved(&tree);
    let container = box_by_id(&tree, "columns");
    assert!(close(container.height, 40.0), "{container:?}");
    let p = box_by_id(&tree, "p");
    assert_rect(p, [0.0, 0.0, 155.0, 40.0]);
    assert!(p.block_fragments.len() <= 1, "{:?}", p.block_fragments);
    // 3 lines in 3 columns: height 40 as 2 + 1.
    let tree = layout_test_tree(columns(3.0, vec![lines_block("p", 3)]));
    resolved(&tree);
    assert!(close(box_by_id(&tree, "columns").height, 40.0));
    assert_lines(
        box_by_id(&tree, "p"),
        &[(0.0, 0.0), (0.0, 20.0), (110.0, 0.0)],
    );
    // An avoided break between two 20px boxes keeps both in one column of 40.
    let mut second = sized("b", 20.0);
    second
        .style
        .push(declaration(P::BreakBefore, keyword("avoid")));
    let tree = layout_test_tree(columns(2.0, vec![sized("a", 20.0), second]));
    resolved(&tree);
    assert!(close(box_by_id(&tree, "columns").height, 40.0));
    assert_rect(box_by_id(&tree, "b"), [0.0, 20.0, 155.0, 20.0]);
}

#[test]
fn widows_give_way_when_a_paragraph_is_too_short_for_both() {
    // Three 3-line paragraphs: height 100, the second split 2|1.
    let tree = layout_test_tree(columns(
        2.0,
        vec![
            lines_block("p1", 3),
            lines_block("p2", 3),
            lines_block("p3", 3),
        ],
    ));
    resolved(&tree);
    assert!(close(box_by_id(&tree, "columns").height, 100.0));
    assert_lines(
        box_by_id(&tree, "p2"),
        &[(0.0, 60.0), (0.0, 80.0), (165.0, 0.0)],
    );
    assert_rect(box_by_id(&tree, "p3"), [165.0, 20.0, 155.0, 60.0]);
    // column-fill: auto with a 90px height: the 3-line paragraph after a 2-line one
    // breaks 2|1, not whole into the next column.
    let mut container = columns(2.0, vec![lines_block("p1", 2), lines_block("p2", 3)]);
    container.style.extend([
        declaration(P::ColumnFill, keyword("auto")),
        declaration(P::Height, px(90.0)),
    ]);
    let tree = layout_test_tree(container);
    resolved(&tree);
    assert_fragments(
        box_by_id(&tree, "p2"),
        &[[0.0, 40.0, 155.0, 50.0], [165.0, 0.0, 155.0, 20.0]],
    );
}

#[test]
fn an_overflow_hidden_box_is_not_split() {
    let mut card = element("card", "div", vec![sm::Node::Element(lines_block("p", 8))]);
    card.style
        .push(declaration(P::OverflowY, keyword("hidden")));
    card.style
        .push(declaration(P::OverflowX, keyword("hidden")));
    let tree = layout_test_tree(columns(2.0, vec![card]));
    resolved(&tree);
    assert!(close(box_by_id(&tree, "columns").height, 160.0));
    let card = box_by_id(&tree, "card");
    assert_rect(card, [0.0, 0.0, 155.0, 160.0]);
    assert!(
        card.block_fragments.is_empty(),
        "{:?}",
        card.block_fragments
    );
}

#[test]
fn the_last_bottom_margin_is_in_the_balanced_height() {
    let mut p = lines_block("p", 4);
    p.style.push(declaration(P::MarginBottom, px(16.0)));
    let tree = layout_test_tree(columns(2.0, vec![p]));
    resolved(&tree);
    assert!(close(box_by_id(&tree, "columns").height, 48.0));
    assert_fragments(
        box_by_id(&tree, "p"),
        &[[0.0, 0.0, 155.0, 48.0], [165.0, 0.0, 155.0, 40.0]],
    );
    // The margin is a first guess, not content that must fit: one line stays at 20.
    let mut p = lines_block("p", 1);
    p.style.push(declaration(P::MarginBottom, px(16.0)));
    let tree = layout_test_tree(columns(2.0, vec![p]));
    resolved(&tree);
    assert!(close(box_by_id(&tree, "columns").height, 20.0));
}

#[test]
fn percentages_and_auto_margins_resolve_against_the_column() {
    let half = |id: &str| {
        let mut block = sized(id, 20.0);
        block.style.push(declaration(P::Width, percent(50.0)));
        block
    };
    let tree = layout_test_tree(columns(2.0, vec![half("a"), half("b")]));
    resolved(&tree);
    assert_rect(box_by_id(&tree, "a"), [0.0, 0.0, 77.5, 20.0]);
    assert_rect(box_by_id(&tree, "b"), [165.0, 0.0, 77.5, 20.0]);
    let centred = |id: &str| {
        let mut block = sized(id, 20.0);
        block.style.extend([
            declaration(P::Width, px(55.0)),
            declaration(P::MarginStart, keyword("auto")),
            declaration(P::MarginEnd, keyword("auto")),
        ]);
        block
    };
    let tree = layout_test_tree(columns(2.0, vec![centred("a"), centred("b")]));
    resolved(&tree);
    assert_rect(box_by_id(&tree, "a"), [50.0, 0.0, 55.0, 20.0]);
    assert_rect(box_by_id(&tree, "b"), [215.0, 0.0, 55.0, 20.0]);
    let mut padded = element("pad", "div", vec![sm::Node::Element(sized("inner", 20.0))]);
    padded.style.extend([
        declaration(P::PaddingStart, percent(10.0)),
        declaration(P::PaddingEnd, percent(10.0)),
    ]);
    let tree = layout_test_tree(columns(2.0, vec![padded]));
    resolved(&tree);
    // The empty 20px box is split over both columns; its first fragment shows the padding.
    let inner = box_by_id(&tree, "inner");
    let first = inner.block_fragments.first().expect("fragments");
    assert!(
        close(inner.x + first.x, 15.5) && close(first.width, 124.0),
        "{inner:?}"
    );
}

#[test]
fn a_forced_break_keeps_the_top_margin_after_it() {
    let mut q = lines_block("q", 2);
    q.style.extend([
        declaration(P::MarginTop, px(16.0)),
        declaration(P::BreakBefore, keyword("column")),
    ]);
    let tree = layout_test_tree(columns(2.0, vec![lines_block("p", 2), q]));
    resolved(&tree);
    assert!(close(box_by_id(&tree, "columns").height, 56.0));
    assert_rect(box_by_id(&tree, "q"), [165.0, 16.0, 155.0, 40.0]);
    let mut p = lines_block("p", 2);
    p.style.push(declaration(P::BreakAfter, keyword("column")));
    let mut q = lines_block("q", 2);
    q.style.push(declaration(P::MarginTop, px(8.0)));
    let tree = layout_test_tree(columns(2.0, vec![p, q]));
    resolved(&tree);
    assert!(close(box_by_id(&tree, "columns").height, 48.0));
    assert_rect(box_by_id(&tree, "q"), [165.0, 8.0, 155.0, 40.0]);
}

#[test]
fn an_absolutely_positioned_container_of_definite_width_fragments_its_content() {
    // Not shrink-to-fit, so its columns are those of an in-flow container
    // (picture style.minimumLinesBeforeBreak--2 in Chrome 160).
    let mut container = columns(2.0, vec![sized("a", 30.0), lines_block("b", 6)]);
    container.style.extend([
        declaration(P::Position, keyword("absolute")),
        declaration(P::Left, px(0.0)),
        declaration(P::ColumnFill, keyword("auto")),
        declaration(P::Height, px(80.0)),
    ]);
    let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(container)]));
    assert_fragments(
        box_by_id(&tree, "b"),
        &[[0.0, 30.0, 155.0, 50.0], [165.0, 0.0, 155.0, 80.0]],
    );
}

#[test]
fn a_max_height_makes_more_columns_of_that_height() {
    // Chrome 160: ten lines under `max-height: 60px` are columns of 3, 3, 3 and 1 lines at
    // x 0, 165, 330 and 495, and nothing is below the box.
    let mut container = own_lines(2.0, 10);
    container.style.extend([
        declaration(P::MaxHeight, px(60.0)),
        declaration(P::MinimumLinesBeforeBreak, number(1.0)),
        declaration(P::MinimumLinesAfterBreak, number(1.0)),
    ]);
    let tree = layout_test_tree(container);
    resolved(&tree);
    let node = box_by_id(&tree, "columns");
    assert_rect(node, [0.0, 0.0, 320.0, 60.0]);
    let corners = line_corners(node);
    let columns: Vec<f64> = corners.iter().map(|corner| corner.0).collect();
    assert_eq!(
        columns,
        [
            0.0, 0.0, 0.0, 165.0, 165.0, 165.0, 330.0, 330.0, 330.0, 495.0
        ],
        "{corners:?}"
    );
    assert!(corners.iter().all(|corner| corner.1 < 60.0), "{corners:?}");
}

#[test]
fn a_max_height_that_does_not_hold_the_box_changes_nothing() {
    let mut container = own_lines(2.0, 4);
    container.style.extend([
        declaration(P::MaxHeight, px(300.0)),
        declaration(P::MinimumLinesBeforeBreak, number(1.0)),
        declaration(P::MinimumLinesAfterBreak, number(1.0)),
    ]);
    let tree = layout_test_tree(container);
    resolved(&tree);
    assert_rect(box_by_id(&tree, "columns"), [0.0, 0.0, 320.0, 40.0]);
}

#[test]
fn the_rule_of_the_last_column_set_runs_to_the_content_bottom() {
    // Chrome 160, a 4px rule with a definite or a minimum height of 100px: the rule of the
    // set before the spanner is 20px, the one after it runs from 30 to 100.
    for height in [P::Height, P::MinHeight] {
        let mut spanner = sized("s", 10.0);
        spanner
            .style
            .push(declaration(P::ColumnSpan, keyword("all")));
        let mut container = columns(2.0, vec![lines_block("a", 2), spanner, lines_block("b", 4)]);
        container.style.extend([
            declaration(height, px(100.0)),
            declaration(P::MinimumLinesBeforeBreak, number(1.0)),
            declaration(P::MinimumLinesAfterBreak, number(1.0)),
        ]);
        let tree = layout_test_tree(container);
        resolved(&tree);
        let gaps: Vec<(f64, f64)> = box_by_id(&tree, "columns")
            .gaps
            .iter()
            .map(|gap| (gap.y, gap.height))
            .collect();
        assert_eq!(gaps, [(0.0, 20.0), (30.0, 70.0)], "{height:?}");
    }
}

fn spanner(id: &str, margin: f64) -> sm::Element {
    let mut spanner = sized(id, 10.0);
    spanner.style.extend([
        declaration(P::ColumnSpan, keyword("all")),
        declaration(P::MarginTop, px(margin)),
        declaration(P::MarginBottom, px(margin)),
    ]);
    spanner
}

#[test]
fn a_margin_that_collapses_out_of_the_first_box_after_a_spanner_stays() {
    // Chrome 160: the 16px top margin of the paragraph in the wrapper collapses through it
    // and keeps the content 16px below the spanner, at 66; the second column starts at the
    // top of the set, and the container is 106px tall.
    let mut inner = lines_block("p", 4);
    inner.style.push(declaration(P::MarginTop, px(16.0)));
    let wrapper = element("w", "div", vec![sm::Node::Element(inner)]);
    let container = columns(2.0, vec![lines_block("a", 2), spanner("s", 0.0), wrapper]);
    let tree = layout_test_tree(container);
    resolved(&tree);
    assert_rect(box_by_id(&tree, "s"), [0.0, 40.0, 320.0, 10.0]);
    assert_lines(
        box_by_id(&tree, "p"),
        &[(0.0, 66.0), (0.0, 86.0), (165.0, 50.0), (165.0, 70.0)],
    );
    assert_rect(box_by_id(&tree, "columns"), [0.0, 0.0, 320.0, 106.0]);
}

#[test]
fn the_margins_of_adjacent_spanners_collapse() {
    // Chrome 160: spanners with 10px margins between two 4-line paragraphs are at 50 and 70,
    // the second paragraph at 90, and the container is 130px tall.
    let container = columns(
        2.0,
        vec![
            lines_block("a", 4),
            spanner("s1", 10.0),
            spanner("s2", 10.0),
            lines_block("b", 4),
        ],
    );
    let tree = layout_test_tree(container);
    resolved(&tree);
    assert_rect(box_by_id(&tree, "s1"), [0.0, 50.0, 320.0, 10.0]);
    assert_rect(box_by_id(&tree, "s2"), [0.0, 70.0, 320.0, 10.0]);
    assert_eq!(line_corners(box_by_id(&tree, "b"))[0], (0.0, 90.0));
    assert_rect(box_by_id(&tree, "columns"), [0.0, 0.0, 320.0, 130.0]);
}

#[test]
fn an_absolutely_positioned_box_in_the_lines_of_a_column_is_reported() {
    // Chrome 160 keeps such a box at its containing block, which the line layout in columns
    // does not do yet; it must not move with a line silently.
    let mut abs = sized("abs", 10.0);
    abs.style.extend([
        declaration(P::Position, keyword("absolute")),
        declaration(P::Top, px(0.0)),
        declaration(P::Right, px(0.0)),
        declaration(P::Width, px(10.0)),
    ]);
    let mut paragraph = lines_block("p", 4);
    paragraph.children.push(sm::Node::Element(abs));
    let container = columns(2.0, vec![lines_block("a", 4), paragraph]);
    let tree = layout_test_tree(container);
    let node = box_by_id(&tree, "columns");
    assert!(
        node.unresolved
            .iter()
            .any(|reason| reason.contains("positioned boxes inside columns")),
        "{:?}",
        node.unresolved
    );
}

fn avoiding(mut element: sm::Element) -> sm::Element {
    element
        .style
        .push(declaration(P::BreakInside, keyword("avoid")));
    element
}

#[test]
fn an_avoid_box_taller_than_its_column_starts_a_column_and_is_split() {
    // All positions as Chrome 161 gives them.
    let in_columns_of_60 = |children| {
        let mut container = columns(2.0, children);
        container.style.push(declaration(P::Height, px(60.0)));
        layout_test_tree(container)
    };
    let first = |height| sized("a", height);
    let tall = || avoiding(sized("tall", 110.0));
    let tree = in_columns_of_60(vec![first(20.0), tall(), sized("b", 20.0)]);
    resolved(&tree);
    assert_fragments(
        box_by_id(&tree, "tall"),
        &[[165.0, 0.0, 155.0, 60.0], [330.0, 0.0, 155.0, 50.0]],
    );
    assert_fragments(
        box_by_id(&tree, "b"),
        &[[330.0, 50.0, 155.0, 10.0], [495.0, 0.0, 155.0, 10.0]],
    );
    // The columns are as tall as they may be, not balanced to 55.
    let tree = in_columns_of_60(vec![tall()]);
    assert_fragments(
        box_by_id(&tree, "tall"),
        &[[0.0, 0.0, 155.0, 60.0], [165.0, 0.0, 155.0, 50.0]],
    );
    // A kept box inside a kept box moves once more.
    let mut outer = sized("outer", 100.0);
    outer.children = vec![
        sm::Node::Element(sized("x", 20.0)),
        sm::Node::Element(avoiding(sized("y", 80.0))),
    ];
    let tree = in_columns_of_60(vec![first(10.0), avoiding(outer)]);
    resolved(&tree);
    assert_rect(box_by_id(&tree, "x"), [165.0, 0.0, 155.0, 20.0]);
    assert_fragments(
        box_by_id(&tree, "y"),
        &[[330.0, 0.0, 155.0, 60.0], [495.0, 0.0, 155.0, 20.0]],
    );
    // In rows of columns a box that goes on in the last row is balanced there.
    let mut container = columns(2.0, vec![first(20.0), tall(), sized("b", 20.0)]);
    container.style.extend([
        declaration(P::ColumnHeight, px(60.0)),
        declaration(P::RowGap, px(4.0)),
    ]);
    let tree = layout_test_tree(container);
    resolved(&tree);
    assert_fragments(
        box_by_id(&tree, "tall"),
        &[
            [165.0, 0.0, 155.0, 60.0],
            [0.0, 64.0, 155.0, 35.0],
            [165.0, 64.0, 155.0, 15.0],
        ],
    );
}

#[test]
fn an_avoid_box_of_the_height_of_its_column_is_kept_whole() {
    let mut short = sized("short", 50.0);
    short
        .style
        .push(declaration(P::BreakInside, keyword("avoid")));
    let mut container = columns(2.0, vec![lines_block("a", 1), short]);
    container.style.push(declaration(P::Height, px(60.0)));
    let tree = layout_test_tree(container);
    resolved(&tree);
    assert_fragments(box_by_id(&tree, "short"), &[]);
}

fn multicol_card(id: &str, height: f64, avoid: bool) -> sm::Node {
    let mut card = element(id, "div", vec![text(&format!("{id}-text"), "card")]);
    card.style
        .push(declaration(sm::StyleProperty::Height, px(height)));
    if avoid {
        card.style.push(declaration(
            sm::StyleProperty::BreakInside,
            keyword("avoid"),
        ));
    }
    sm::Node::Element(card)
}

#[test]
fn multicol_balances_whole_break_inside_avoid_boxes_in_flow_order() {
    let mut container = element(
        "columns",
        "div",
        vec![
            multicol_card("card-1", 100.0, true),
            multicol_card("card-2", 120.0, true),
            multicol_card("card-3", 80.0, true),
            multicol_card("card-4", 60.0, true),
            multicol_card("card-5", 40.0, true),
        ],
    );
    container.style.push(declaration(
        sm::StyleProperty::ColumnCount,
        sm::StyleValue::Number { value: 3.0 },
    ));
    container
        .style
        .push(declaration(sm::StyleProperty::ColumnGap, px(10.0)));
    let tree = layout_test_tree(container);
    let container_box = box_by_id(&tree, "columns");
    assert!(
        (container_box.height - 180.0).abs() < 0.5,
        "{container_box:?}"
    );
    let expected = [
        ("card-1", 0.0, 0.0),
        ("card-2", 170.0, 0.0),
        ("card-3", 340.0, 0.0),
        ("card-4", 340.0, 80.0),
        ("card-5", 340.0, 140.0),
    ];
    for (id, x, y) in expected {
        let card = box_by_id(&tree, id);
        assert!(
            (card.x - x).abs() < 0.5 && (card.y - y).abs() < 0.5,
            "{id}: expected ({x},{y}), got ({},{})",
            card.x,
            card.y
        );
        assert!((card.width - 160.0).abs() < 0.5, "{id}: {}", card.width);
        let line = card.text_lines.first().expect("card text line");
        assert!(
            line.x.abs() < 0.5 && line.y.abs() < 0.5 && line.baseline > 0.0,
            "{id} node-relative line: {line:?}"
        );
    }
}

#[test]
fn multicol_balance_counts_margins_inside_columns_and_truncates_them_at_breaks() {
    let children = [100.0, 120.0, 80.0, 60.0, 40.0]
        .iter()
        .enumerate()
        .map(|(index, height)| {
            let mut card = element(&format!("margin-card-{}", index + 1), "div", Vec::new());
            card.style
                .push(declaration(sm::StyleProperty::Height, px(*height)));
            card.style
                .push(declaration(sm::StyleProperty::MarginBottom, px(12.0)));
            card.style.push(declaration(
                sm::StyleProperty::BreakInside,
                keyword("avoid"),
            ));
            sm::Node::Element(card)
        })
        .collect();
    let mut container = element("margin-columns", "div", children);
    container.style.push(declaration(
        sm::StyleProperty::ColumnCount,
        sm::StyleValue::Number { value: 3.0 },
    ));
    container
        .style
        .push(declaration(sm::StyleProperty::ColumnGap, px(10.0)));
    let tree = layout_test_tree(container);
    let container_box = box_by_id(&tree, "margin-columns");
    assert!(
        (container_box.height - 204.0).abs() < 0.5,
        "{container_box:?}"
    );
    for (id, x, y) in [
        ("margin-card-1", 0.0, 0.0),
        ("margin-card-2", 170.0, 0.0),
        ("margin-card-3", 340.0, 0.0),
        ("margin-card-4", 340.0, 92.0),
        ("margin-card-5", 340.0, 164.0),
    ] {
        let card = box_by_id(&tree, id);
        assert!(
            (card.x - x).abs() < 0.5 && (card.y - y).abs() < 0.5,
            "{id}: expected ({x},{y}), got ({},{})",
            card.x,
            card.y
        );
    }
}

#[test]
fn multicol_column_fill_auto_uses_the_definite_column_height() {
    let children = [40.0, 50.0, 30.0]
        .iter()
        .enumerate()
        .map(|(index, height)| {
            let mut card = element(&format!("fill-card-{}", index + 1), "div", Vec::new());
            card.style
                .push(declaration(sm::StyleProperty::Height, px(*height)));
            card.style.push(declaration(
                sm::StyleProperty::BreakInside,
                keyword("avoid"),
            ));
            sm::Node::Element(card)
        })
        .collect();
    let mut container = element("fill-columns", "div", children);
    container.style.extend([
        declaration(
            sm::StyleProperty::ColumnCount,
            sm::StyleValue::Number { value: 2.0 },
        ),
        declaration(sm::StyleProperty::ColumnFill, keyword("auto")),
        declaration(sm::StyleProperty::ColumnGap, px(10.0)),
        declaration(sm::StyleProperty::Height, px(100.0)),
    ]);
    let tree = layout_test_tree(container);
    assert!(
        (box_by_id(&tree, "fill-columns").height - 100.0).abs() < 0.5,
        "{tree:#?}"
    );
    for (id, x, y) in [
        ("fill-card-1", 0.0, 0.0),
        ("fill-card-2", 0.0, 40.0),
        ("fill-card-3", 255.0, 0.0),
    ] {
        let card = box_by_id(&tree, id);
        assert!(
            (card.x - x).abs() < 0.5 && (card.y - y).abs() < 0.5,
            "{id}: expected ({x},{y}), got ({},{})",
            card.x,
            card.y
        );
    }
}

#[test]
fn multicol_column_width_drives_used_count_and_width() {
    let children = (1..=4)
        .map(|index| multicol_card(&format!("width-card-{index}"), 20.0, true))
        .collect();
    let mut container = element("width-columns", "div", children);
    container
        .style
        .push(declaration(sm::StyleProperty::ColumnWidth, px(100.0)));
    container
        .style
        .push(declaration(sm::StyleProperty::ColumnGap, px(10.0)));
    let tree = layout_test_tree(container);
    let first = box_by_id(&tree, "width-card-1");
    let fourth = box_by_id(&tree, "width-card-4");
    assert!((first.width - 117.5).abs() < 0.75, "{}", first.width);
    assert!((fourth.x - 382.5).abs() < 0.75, "{}", fourth.x);
}

#[test]
fn multicol_single_breakable_child_splits_after_its_line() {
    // Chrome 159: a 50px block with one line in two columns of a 500px container is cut
    // in the empty space after the line, 25px in each column.
    let mut container = element(
        "single-breakable-columns",
        "div",
        vec![multicol_card("single-breakable", 50.0, false)],
    );
    container.style.push(declaration(
        sm::StyleProperty::ColumnCount,
        sm::StyleValue::Number { value: 2.0 },
    ));
    let tree = layout_test_tree(container);
    let columns = box_by_id(&tree, "single-breakable-columns");
    assert!(columns.unresolved.is_empty(), "{columns:?}");
    assert!((columns.height - 25.0).abs() < 0.01, "{columns:?}");
    let card = box_by_id(&tree, "single-breakable");
    let fragments: Vec<_> = card
        .block_fragments
        .iter()
        .map(|f| (card.x + f.x, card.y + f.y, f.width, f.height))
        .collect();
    assert_eq!(
        fragments,
        vec![(0.0, 0.0, 242.0, 25.0), (258.0, 0.0, 242.0, 25.0)],
        "{card:?}"
    );
}

#[test]
fn multicol_floating_children_stay_explicitly_unresolved() {
    let mut floating = element("floating", "div", Vec::new());
    floating
        .style
        .push(declaration(sm::StyleProperty::Float, keyword("left")));
    let mut container = element(
        "unresolved-columns",
        "div",
        vec![
            multicol_card("breakable", 50.0, false),
            sm::Node::Element(floating),
        ],
    );
    container.style.push(declaration(
        sm::StyleProperty::ColumnCount,
        sm::StyleValue::Number { value: 2.0 },
    ));
    let tree = layout_test_tree(container);
    let container_box = box_by_id(&tree, "unresolved-columns");
    assert!(
        container_box
            .unresolved
            .iter()
            .any(|entry| entry.contains("multicol unresolved")),
        "{container_box:?}"
    );
    let floating = box_by_id(&tree, "floating");
    assert!(
        floating
            .unresolved
            .iter()
            .any(|entry| entry.contains("non-floating")),
        "{floating:?}"
    );
}
