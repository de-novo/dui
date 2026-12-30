//! Tables (CSS 2.2 §17, CSS Tables 3). The solver has no table layout: a table is a column
//! of rows, and each row is a grid whose tracks are the columns measured here.
//!
//! 1. While the tree is built, every table box leaves a [`Part`] with what it asks for.
//! 2. [`prepare`] finds the grid of cells, measures the columns and gives the solver their
//!    least and preferred widths.
//! 3. [`apply_widths`] shares the width the table got among the columns.
//! 4. [`apply_heights`] sizes the rows for spanning cells and the height of the table, and
//!    aligns the content of the cells.
use taffy::TraversePartialTree;
mod anonymous;
mod borders;
mod columns;
mod heights;
mod painted;

use super::{
    atomic_inline::known::KnownLayouts,
    content_box::layout_content_width,
    element_style::compute_element_style,
    inline::{
        content::inline_content_for, edges::horizontal_style_px, flow_children::inline_only,
        lines::measure_inline_tokens,
    },
    model_text::literal_expr,
    output::LayoutError,
    solver::measure_block_cell,
    style_values::{keyword, non_percent_style_length_px, number},
    text_style::{specified_font_size_of, use_border_widths},
    tree_build::{
        builder::Builder,
        table_role::{TableRole, table_role},
    },
    zoom::apply_element_zoom,
};
use crate::{
    measure::TextMeasurer,
    style::{ComputedStyle, LayoutEnvironment, length_expression_px},
};
pub(super) use anonymous::{holds_parts, internal};
use borders::{Bordered, Line, Lines, Origin};
pub(super) use columns::Extent;
use columns::Request;
use dui_core::source_model as sm;
pub(super) use heights::apply_heights;
pub(super) use painted::finish;
use serde::{Deserialize, Serialize};
use sm::StyleProperty as P;
use taffy::{
    AvailableSpace, Direction, MaxTrackSizingFunction, MinTrackSizingFunction, NodeId,
    prelude::{
        AlignItems, BoxSizing, Dimension, Display, FlexDirection, FlexWrap, JustifyContent,
        LengthPercentage, LengthPercentageAuto, Rect, Size, Style,
    },
    style_helpers::minmax,
};

/// A side of a box in the output.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BorderSide {
    Top,
    Right,
    Bottom,
    Left,
}

/// A line that the borders of a table with `borderCollapse: collapse` share. Its colour and
/// style are those of one side of one element.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CollapsedBorder {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub node_id: String,
    pub side: BorderSide,
}

/// A part of a box, from its corner.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoxArea {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

const SIDES: [(BorderSide, P, P); 4] = [
    (BorderSide::Top, P::BorderTopWidth, P::BorderTopStyle),
    (BorderSide::Right, P::BorderRightWidth, P::BorderRightStyle),
    (
        BorderSide::Bottom,
        P::BorderBottomWidth,
        P::BorderBottomStyle,
    ),
    (BorderSide::Left, P::BorderLeftWidth, P::BorderLeftStyle),
];

/// Keeps a cell that spans rows from making its first row taller.
const NO_CONTRIBUTION: f32 = -1_000_000.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Align {
    Top,
    #[default]
    Baseline,
    Middle,
    Bottom,
}

/// What a box asks of the table it is in.
#[derive(Clone, Debug, Default)]
pub(super) struct Part {
    lines: Lines,
    width: Option<Extent>,
    height: Option<Extent>,
    min_width: f64,
    max_width: Option<f64>,
    border_box: bool,
    padding: f64,
    /// The width of inline content, without padding and borders.
    content: Option<(f64, f64)>,
    column_span: usize,
    /// Whether the cell takes the whole row of a table with growing columns.
    spans_all: bool,
    /// Zero reaches to the end of the row group.
    row_span: usize,
    align: Align,
    spacing: (f64, f64),
    collapse: bool,
    fixed: bool,
    /// Whether the `grow` of the cells shares the width that their contents leave.
    growing: bool,
    /// The `grow` of a cell.
    grow: f64,
    columns: Vec<(Option<Extent>, Lines)>,
}

fn extent(style: &ComputedStyle, property: P, env: LayoutEnvironment, font: f64) -> Option<Extent> {
    let mut value = style.values.get(&property)?;
    while let sm::StyleValue::Token {
        resolved: Some(resolved),
        ..
    } = value
    {
        value = resolved;
    }
    if let sm::StyleValue::Length {
        value,
        unit: sm::LengthUnit::Percent,
    } = value
    {
        return Some(Extent::Percent(value.max(0.0)));
    }
    non_percent_style_length_px(Some(value), env, font).map(Extent::Px)
}

fn lines(id: &str, style: &ComputedStyle, env: LayoutEnvironment, origin: Origin) -> Lines {
    let font = specified_font_size_of(style, env, env.root_font_size);
    SIDES.map(|(side, width, line)| {
        let line = keyword(&style.values, line)
            .or_else(|| keyword(&style.values, P::BorderStyle))
            .and_then(borders::style_rank)?;
        let width = style
            .values
            .get(&width)
            .or_else(|| style.values.get(&P::BorderWidth));
        Some(Line {
            width: non_percent_style_length_px(width, env, font).unwrap_or(0.0),
            style: line,
            origin,
            owner: id.to_owned(),
            side,
        })
    })
}

fn spacing(style: &ComputedStyle, env: LayoutEnvironment, font: f64) -> (f64, f64) {
    let mut value = style.values.get(&P::BorderSpacing);
    while let Some(sm::StyleValue::Token { resolved, .. }) = value {
        value = resolved.as_deref();
    }
    let Some(sm::StyleValue::BorderSpacing {
        horizontal,
        vertical,
    }) = value
    else {
        // CSS 2.2 §17.6.1: the initial value is zero.
        return (0.0, 0.0);
    };
    let axis = |expression| {
        length_expression_px(expression, env, font, None, None)
            .filter(|px| (*px as f32).is_finite())
            .map_or(0.0, |px| px.max(0.0))
    };
    (axis(horizontal), axis(vertical))
}

fn span(element: &sm::Element, name: &str) -> Option<usize> {
    element
        .props
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .and_then(|(_, value)| literal_expr(value))
        .and_then(|value| value.trim().parse().ok())
}

impl Part {
    /// `style` is the computed style of the box and `env` its own environment.
    pub(super) fn of(
        element: &sm::Element,
        style: &ComputedStyle,
        env: LayoutEnvironment,
        role: TableRole,
        (measurer, known): (&mut dyn TextMeasurer, &KnownLayouts),
    ) -> Self {
        let font = specified_font_size_of(style, env, env.root_font_size);
        let mut part = Self {
            lines: lines(
                &element.id,
                style,
                env,
                match role {
                    TableRole::Table | TableRole::Caption => Origin::Table,
                    TableRole::HeaderGroup | TableRole::RowGroup | TableRole::FooterGroup => {
                        Origin::Group
                    }
                    TableRole::Column => Origin::Column,
                    TableRole::Row => Origin::Row,
                    TableRole::Cell => Origin::Cell,
                },
            ),
            width: extent(style, P::Width, env, font),
            height: extent(style, P::Height, env, font),
            border_box: keyword(&style.values, P::BoxSizing) == Some("border-box"),
            column_span: 1,
            row_span: 1,
            ..Self::default()
        };
        if role == TableRole::Cell {
            let px = |property| match extent(style, property, env, font) {
                Some(Extent::Px(px)) => Some(px),
                Some(Extent::Percent(_)) | None => None,
            };
            part.min_width = px(P::MinWidth).unwrap_or(0.0);
            part.max_width = px(P::MaxWidth);
            part.grow = number(&style.values, P::Grow).unwrap_or(0.0).max(0.0);
            part.padding = [P::PaddingStart, P::PaddingEnd]
                .iter()
                .map(|property| horizontal_style_px(&style.values, *property, env, font))
                .sum();
            part.content = cell_content(element, style, env, measurer, known);
            // HTML §attributes-common-to-td-and-th-elements.
            part.column_span = span(element, "colspan").unwrap_or(1).clamp(1, 1000);
            part.spans_all = keyword(&style.values, P::ColumnSpan) == Some("all");
            part.row_span = span(element, "rowspan").unwrap_or(1).min(65534);
            part.align = match keyword(&style.values, P::VerticalAlign) {
                Some("top") => Align::Top,
                Some("middle") => Align::Middle,
                Some("bottom") => Align::Bottom,
                _ => Align::Baseline,
            };
        }
        if role == TableRole::Table {
            part.take_table_style(style, env, font);
            part.columns = column_boxes(element, style, env);
        }
        part
    }

    /// A table that wraps rows or cells without one.
    pub(super) fn anonymous_table(style: &ComputedStyle, env: LayoutEnvironment) -> Self {
        let mut part = Self::anonymous();
        let font = specified_font_size_of(style, env, env.root_font_size);
        part.take_table_style(style, env, font);
        part.fixed = false;
        part.growing = false;
        part
    }

    pub(super) fn anonymous() -> Self {
        Self {
            column_span: 1,
            row_span: 1,
            ..Self::default()
        }
    }

    fn take_table_style(&mut self, style: &ComputedStyle, env: LayoutEnvironment, font: f64) {
        self.collapse = keyword(&style.values, P::BorderCollapse) == Some("collapse");
        if !self.collapse {
            self.spacing = spacing(style, env, font);
        }
        // CSS 2.2 §17.5.2: without a width the automatic algorithm is used.
        self.fixed =
            keyword(&style.values, P::TableLayout) == Some("fixed") && self.width.is_some();
        self.growing = keyword(&style.values, P::TableLayout) == Some("grow");
    }

    /// The least and preferred outer width of a cell, and the width it asks for. `extras` is
    /// its padding and borders.
    fn request(&self, content: (f64, f64), extras: f64) -> (f64, f64, Option<Extent>) {
        let outer = |width: f64| {
            if self.border_box {
                width.max(extras)
            } else {
                width + extras
            }
        };
        let limit = |width: f64| {
            let width = self
                .max_width
                .map_or(width, |limit| width.min(outer(limit)));
            width.max(outer(self.min_width))
        };
        (
            limit(content.0 + extras),
            limit(content.1 + extras),
            self.width.map(|width| match width {
                Extent::Px(width) => Extent::Px(limit(outer(width))),
                Extent::Percent(_) => width,
            }),
        )
    }
}

/// The least and preferred width of a cell with inline content only. A cell with blocks is
/// measured once its boxes are built.
pub(super) fn cell_content(
    cell: &sm::Element,
    style: &ComputedStyle,
    env: LayoutEnvironment,
    measurer: &mut dyn TextMeasurer,
    known: &KnownLayouts,
) -> Option<(f64, f64)> {
    if !inline_only(&cell.children, style, env) {
        return None;
    }
    let (_, tokens) = inline_content_for(&cell.children, style, env, measurer, known);
    let no_wrap = matches!(
        keyword(&style.values, P::WhiteSpace),
        Some("pre" | "nowrap")
    );
    let width = |min| measure_inline_tokens(&tokens, None, min, no_wrap, 0.0, &[]).0;
    Some((width(true), width(false)))
}

/// What `col` and `colgroup` boxes ask for, one entry for each column.
fn column_boxes(
    table: &sm::Element,
    inherited: &ComputedStyle,
    env: LayoutEnvironment,
) -> Vec<(Option<Extent>, Lines)> {
    fn collect(
        parent: &sm::Element,
        inherited: &ComputedStyle,
        env: LayoutEnvironment,
        out: &mut Vec<(Option<Extent>, Lines)>,
    ) {
        for child in &parent.children {
            let sm::Node::Element(child) = child else {
                continue;
            };
            let mut style = compute_element_style(child, inherited, env);
            if table_role(child, &style) != Some(TableRole::Column) {
                continue;
            }
            let own_env = apply_element_zoom(&mut style, env);
            use_border_widths(&mut style, own_env);
            let from = out.len();
            collect(child, &style, own_env, out);
            if out.len() > from {
                continue;
            }
            let font = specified_font_size_of(&style, own_env, own_env.root_font_size);
            let entry = (
                extent(&style, P::Width, own_env, font),
                lines(&child.id, &style, own_env, Origin::Column),
            );
            let count = span(child, "span").unwrap_or(1).clamp(1, 1000);
            out.extend(std::iter::repeat_n(entry, count));
        }
    }
    let mut out = Vec::new();
    collect(table, inherited, env, &mut out);
    out
}

/// A cell in the grid of its table.
#[derive(Clone, Debug)]
struct Placed {
    node: NodeId,
    column: usize,
    row: usize,
    columns: usize,
    rows: usize,
}

#[derive(Clone, Debug)]
struct Row {
    node: NodeId,
    group: Option<NodeId>,
}

/// A table whose columns are measured.
#[derive(Clone, Debug)]
pub(super) struct Table {
    node: NodeId,
    rows: Vec<Row>,
    cells: Vec<Placed>,
    captions: Vec<(NodeId, Style)>,
    columns: Vec<columns::Column>,
    /// The first row and the column boxes of `table-layout: fixed`.
    fixed: Option<(Vec<Option<Extent>>, Vec<Request>)>,
    growing: bool,
    spacing: (f64, f64),
    borders: Option<borders::Grid>,
}

impl Table {
    /// The node of the solver that holds the whole table.
    pub(super) fn node(&self) -> NodeId {
        self.node
    }
}

fn role(builder: &Builder<'_>, node: NodeId) -> Option<TableRole> {
    builder.table_roles.get(&u64::from(node)).copied()
}

/// Finds the rows and places the cells (HTML §forming-a-table).
fn grid(builder: &Builder<'_>, table: NodeId) -> Result<Table, LayoutError> {
    let mut out = Table {
        node: table,
        rows: Vec::new(),
        cells: Vec::new(),
        captions: Vec::new(),
        columns: Vec::new(),
        fixed: None,
        growing: false,
        spacing: (0.0, 0.0),
        borders: None,
    };
    for child in builder.tree.children(table)? {
        match role(builder, child) {
            Some(TableRole::Caption) => {
                let style = builder.tree.style(child)?.clone();
                out.captions.push((child, style));
            }
            Some(TableRole::Row) => out.rows.push(Row {
                node: child,
                group: None,
            }),
            Some(TableRole::HeaderGroup | TableRole::RowGroup | TableRole::FooterGroup) => {
                for row in builder.tree.children(child)? {
                    if role(builder, row) == Some(TableRole::Row) {
                        out.rows.push(Row {
                            node: row,
                            group: Some(child),
                        });
                    }
                }
            }
            Some(TableRole::Table | TableRole::Cell | TableRole::Column) | None => {}
        }
    }
    // How many more rows each column is taken for.
    let mut taken: Vec<usize> = Vec::new();
    for (row, place) in out.rows.iter().enumerate() {
        let group_rows = out.rows[row..]
            .iter()
            .take_while(|other| other.group == place.group)
            .count();
        let mut column = 0;
        let mut next = vec![0; taken.len()];
        for (slot, rows) in taken.iter().enumerate() {
            next[slot] = rows.saturating_sub(1);
        }
        for cell in builder.tree.children(place.node)? {
            if role(builder, cell) != Some(TableRole::Cell) {
                continue;
            }
            let part = part_of(builder, cell);
            let columns = part.map_or(1, |part| part.column_span.max(1));
            let rows = match part.map_or(1, |part| part.row_span) {
                0 => group_rows,
                rows => rows.min(group_rows),
            };
            while taken.get(column).is_some_and(|rows| *rows > 0) {
                column += 1;
            }
            if next.len() < column + columns {
                next.resize(column + columns, 0);
            }
            for slot in &mut next[column..column + columns] {
                *slot = (*slot).max(rows - 1);
            }
            out.cells.push(Placed {
                node: cell,
                column,
                row,
                columns,
                rows,
            });
            column += columns;
        }
        taken = next;
    }
    if part_of(builder, table).is_some_and(|part| part.growing) {
        span_whole_rows(builder, &mut out.cells);
    }
    Ok(out)
}

fn part_of<'a>(builder: &'a Builder<'_>, node: NodeId) -> Option<&'a Part> {
    builder.table_parts.get(&u64::from(node))
}

/// Gives the cells with `columnSpan: all` every column of the other rows.
fn span_whole_rows(builder: &Builder<'_>, cells: &mut [Placed]) {
    let spans_all = |cell: &Placed| part_of(builder, cell.node).is_some_and(|part| part.spans_all);
    let count = cells
        .iter()
        .filter(|cell| !spans_all(cell))
        .map(|cell| cell.column + cell.columns)
        .max()
        .unwrap_or(1);
    for cell in cells.iter_mut().filter(|cell| spans_all(cell)) {
        cell.columns = count.saturating_sub(cell.column).max(1);
    }
}

fn all_auto() -> Size<LengthPercentageAuto> {
    Size {
        width: LengthPercentageAuto::auto(),
        height: LengthPercentageAuto::auto(),
    }
}

/// The borders that meet, and the widths each box keeps for its half of them.
fn collapse(
    builder: &mut Builder<'_>,
    table: &Table,
    part: &Part,
    count: usize,
) -> Result<borders::Grid, LayoutError> {
    let none = Part::anonymous();
    let rows = table.rows.len();
    let rtl = builder.tree.style(table.node)?.direction == Direction::Rtl;
    // The grid knows only the start and the end of a row.
    let along = |[top, right, bottom, left]: &Lines| {
        let (end, start) = if rtl { (left, right) } else { (right, left) };
        [top.clone(), end.clone(), bottom.clone(), start.clone()]
    };
    let of = |node: NodeId| {
        along(
            &builder
                .table_parts
                .get(&u64::from(node))
                .unwrap_or(&none)
                .lines,
        )
    };
    let mut boxes = Vec::new();
    for cell in &table.cells {
        boxes.push(Bordered {
            cell: true,
            x: cell.column,
            y: cell.row,
            width: cell.columns,
            height: cell.rows,
            lines: of(cell.node),
        });
    }
    for (y, row) in table.rows.iter().enumerate() {
        boxes.push(Bordered {
            cell: false,
            x: 0,
            y,
            width: count,
            height: 1,
            lines: of(row.node),
        });
    }
    let mut y = 0;
    for rows in table.rows.chunk_by(|a, b| a.group == b.group) {
        if let Some(group) = rows[0].group {
            boxes.push(Bordered {
                cell: false,
                x: 0,
                y,
                width: count,
                height: rows.len(),
                lines: of(group),
            });
        }
        y += rows.len();
    }
    for (x, (_, lines)) in part.columns.iter().enumerate() {
        boxes.push(Bordered {
            cell: false,
            x,
            y: 0,
            width: 1,
            height: rows,
            lines: along(lines),
        });
    }
    boxes.push(Bordered {
        cell: false,
        x: 0,
        y: 0,
        width: count,
        height: rows,
        lines: along(&part.lines),
    });
    let grid = borders::Grid::new(count, rows, &boxes);
    let halves = |[top, end, bottom, start]: [f64; 4]| Rect {
        left: LengthPercentage::length(if rtl { end } else { start } as f32),
        right: LengthPercentage::length(if rtl { start } else { end } as f32),
        top: LengthPercentage::length(top as f32),
        bottom: LengthPercentage::length(bottom as f32),
    };
    for cell in &table.cells {
        let mut style = builder.tree.style(cell.node)?.clone();
        style.border = halves(grid.halves(cell.column, cell.row, cell.columns, cell.rows));
        builder.tree.set_style(cell.node, style)?;
    }
    let mut style = builder.tree.style(table.node)?.clone();
    style.border = halves(grid.halves(0, 0, count, rows));
    // CSS 2.2 §17.6.2: such a table has no padding.
    style.padding = Rect::zero();
    builder.tree.set_style(table.node, style)?;
    Ok(grid)
}

/// Measures the columns and gives every box the style the solver needs. Tables are recorded
/// inside out, so a nested table has its columns before the cell around it is measured.
pub(super) fn prepare(builder: &mut Builder<'_>) -> Result<(), LayoutError> {
    let mut tables = Vec::new();
    for node in std::mem::take(&mut builder.tables) {
        let mut table = grid(builder, node)?;
        if table.rows.is_empty() {
            continue;
        }
        let part = builder
            .table_parts
            .get(&u64::from(node))
            .cloned()
            .unwrap_or_else(Part::anonymous);
        let count = table
            .cells
            .iter()
            .map(|cell| cell.column + cell.columns)
            .max()
            .unwrap_or(0)
            .max(part.columns.len());
        table.spacing = part.spacing;
        if part.collapse {
            table.borders = Some(collapse(builder, &table, &part, count)?);
        }
        let mut requests = Vec::new();
        for cell in &table.cells {
            let own = builder
                .table_parts
                .get(&u64::from(cell.node))
                .cloned()
                .unwrap_or_else(Part::anonymous);
            let mut style = builder.tree.style(cell.node)?.clone();
            style.size.width = Dimension::auto();
            style.min_size.width = LengthPercentageAuto::length(0.0);
            style.max_size.width = LengthPercentageAuto::auto();
            style.margin = Rect::zero();
            style.grid_column = taffy::Line {
                start: taffy::style_helpers::line(cell.column as i16 + 1),
                end: taffy::style_helpers::span(cell.columns as u16),
            };
            style.grid_row = taffy::style_helpers::line(1);
            // CSS 2.2 §17.5.3: the height of a cell is a least height.
            style.size.height = Dimension::auto();
            if let Some(Extent::Px(height)) = own.height {
                style.min_size.height = LengthPercentageAuto::length(height as f32);
            }
            if cell.rows > 1 {
                style.margin.bottom = LengthPercentageAuto::length(NO_CONTRIBUTION);
            }
            let extras = own.padding
                + f64::from(length_px(style.border.left) + length_px(style.border.right));
            builder.tree.set_style(cell.node, style)?;
            let content = match own.content {
                Some(content) if builder.tree.child_count(cell.node) == 0 => content,
                _ => {
                    let outer = measure_block_cell(&mut builder.tree, cell.node, builder.measurer)?;
                    ((outer.0 - extras).max(0.0), (outer.1 - extras).max(0.0))
                }
            };
            let (min, max, width) = own.request(content, extras);
            requests.push(Request {
                column: cell.column,
                span: cell.columns,
                min,
                max,
                width,
                grow: own.grow,
            });
        }
        table.growing = part.growing;
        let boxes: Vec<_> = part.columns.iter().map(|(width, _)| *width).collect();
        if part.fixed {
            let first = table
                .cells
                .iter()
                .zip(&requests)
                .filter(|(cell, _)| cell.row == 0)
                .map(|(_, request)| *request)
                .collect();
            table.columns = vec![columns::Column::default(); count];
            table.fixed = Some((boxes, first));
        } else {
            table.columns = columns::measure(count, &boxes, &requests, part.spacing.0);
        }
        set_styles(builder, &table)?;
        tables.push(table);
    }
    builder.table_grids = tables;
    Ok(())
}

/// Gives the boxes of a table the styles that make the solver lay its grid out.
fn set_styles(builder: &mut Builder<'_>, table: &Table) -> Result<(), LayoutError> {
    let mut style = builder.tree.style(table.node)?.clone();
    // CSS 2.2 §17.5: the table's direction orders its columns; a row group or row with
    // another direction keeps it for its cells' content only (measured in Chrome).
    let direction = style.direction;
    make_column(&mut style);
    builder.tree.set_style(table.node, style)?;
    for (caption, _) in &table.captions {
        // A caption does not make its table wider than its longest word.
        let mut style = builder.tree.style(*caption)?.clone();
        style.flex_shrink = 0.0;
        if style.size.width.is_auto() {
            style.size.width = Dimension::min_content();
        }
        builder.tree.set_style(*caption, style)?;
    }
    let style = builder.tree.style(table.node)?;
    let insets = [
        (style.padding.top, style.border.top),
        (style.padding.right, style.border.right),
        (style.padding.bottom, style.border.bottom),
        (style.padding.left, style.border.left),
    ]
    .map(|(padding, border)| length_px(padding) + length_px(border));
    place_captions(builder, table, insets)?;
    set_row_styles(builder, table, direction, &column_tracks(&table.columns))
}

/// Makes the box of a table a column of its captions and rows, at least as high as asked.
fn make_column(style: &mut Style) {
    style.display = Display::Flex;
    style.flex_direction = FlexDirection::Column;
    style.flex_wrap = FlexWrap::NoWrap;
    style.align_items = AlignItems::STRETCH;
    style.justify_content = JustifyContent::START;
    style.gap = Size::zero();
    if style.size.height.into_option().is_some() {
        // CSS 2.2 §17.5.3: the height of a table is a least height, shared by its rows.
        style.size.height = Dimension::auto();
    } else if !style.size.height.is_auto() {
        style.min_size.height = LengthPercentageAuto::percent(1.0);
        if let taffy::style::ExpandedDimension::Percent(share) = style.size.height.expand() {
            style.min_size.height = LengthPercentageAuto::percent(share);
        }
        style.size.height = Dimension::auto();
    }
}

/// The grid tracks of a row. The last one takes what the table is wider than its columns.
fn column_tracks(columns: &[columns::Column]) -> Vec<taffy::GridTemplateComponent<String>> {
    let (min, max) = columns::bounds(columns);
    let extra = max - columns.iter().map(|column| column.max).sum::<f64>();
    debug_assert!(min <= max);
    let last = columns.len().saturating_sub(1);
    columns
        .iter()
        .enumerate()
        .map(|(index, column)| {
            let max = column.max + if index == last { extra } else { 0.0 };
            minmax(
                MinTrackSizingFunction::length(column.min as f32),
                MaxTrackSizingFunction::length(max as f32),
            )
        })
        .collect()
}

/// Makes the row groups columns and the rows grids with `tracks`, with the border spacing
/// between them as margins.
fn set_row_styles(
    builder: &mut Builder<'_>,
    table: &Table,
    direction: Direction,
    tracks: &[taffy::GridTemplateComponent<String>],
) -> Result<(), LayoutError> {
    let (x, y) = table.spacing;
    let (x, y) = (x as f32, y as f32);
    let mut outer = None;
    for (index, row) in table.rows.iter().enumerate() {
        let top = LengthPercentageAuto::length(y);
        let bottom = if index + 1 == table.rows.len() {
            top
        } else {
            LengthPercentageAuto::length(0.0)
        };
        let sides = LengthPercentageAuto::length(x);
        let first = row.group.is_none() || row.group != outer;
        if let Some(group) = row.group
            && first
        {
            let mut style = plain_box(builder.tree.style(group)?);
            style.direction = direction;
            style.display = Display::Flex;
            style.flex_direction = FlexDirection::Column;
            style.align_items = AlignItems::STRETCH;
            style.margin = Rect {
                left: sides,
                right: sides,
                top,
                bottom: if table.rows.last().and_then(|row| row.group) == Some(group) {
                    LengthPercentageAuto::length(y)
                } else {
                    LengthPercentageAuto::length(0.0)
                },
            };
            builder.tree.set_style(group, style)?;
        }
        outer = row.group;
        let mut style = plain_box(builder.tree.style(row.node)?);
        style.direction = direction;
        style.display = Display::Grid;
        style.margin = if row.group.is_none() {
            Rect {
                left: sides,
                right: sides,
                top,
                bottom,
            }
        } else {
            Rect {
                left: LengthPercentageAuto::length(0.0),
                right: LengthPercentageAuto::length(0.0),
                top: if first {
                    LengthPercentageAuto::length(0.0)
                } else {
                    top
                },
                bottom: LengthPercentageAuto::length(0.0),
            }
        };
        style.gap = Size {
            width: LengthPercentage::length(x),
            height: LengthPercentage::length(0.0),
        };
        style.grid_template_columns = tracks.to_vec();
        // Cells keep their own height until the heights of the rows are known.
        style.align_items = AlignItems::START;
        style.justify_content = JustifyContent::START;
        builder.tree.set_style(row.node, style)?;
    }
    Ok(())
}

fn length_px(length: LengthPercentage) -> f32 {
    match length.expand() {
        taffy::style::ExpandedLengthPercentage::Length(px) => px,
        _ => 0.0,
    }
}

/// Captions are outside the padding and borders of their table (CSS 2.2 §17.4). `insets` are
/// those at the top, right, bottom and left.
fn place_captions(
    builder: &mut Builder<'_>,
    table: &Table,
    [top, right, bottom, left]: [f32; 4],
) -> Result<(), LayoutError> {
    let below = |node: NodeId| builder.table_caption_bottom.contains(&u64::from(node));
    let count = table.captions.len();
    let first_below = table
        .captions
        .iter()
        .position(|(node, _)| below(*node))
        .unwrap_or(count);
    for (index, (node, original)) in table.captions.iter().enumerate() {
        let add = |side: LengthPercentageAuto, more: f32| match side.expand() {
            taffy::style::ExpandedLengthPercentageAuto::Length(px) => {
                LengthPercentageAuto::length(px + more)
            }
            _ => side,
        };
        let when = |place: usize, inset: f32| if index == place { inset } else { 0.0 };
        let (above, under) = if index < first_below {
            (-when(0, top), when(first_below - 1, top))
        } else {
            (when(first_below, bottom), -when(count - 1, bottom))
        };
        let mut style = builder.tree.style(*node)?.clone();
        style.margin = Rect {
            left: add(original.margin.left, -left),
            right: add(original.margin.right, -right),
            top: add(original.margin.top, above),
            bottom: add(original.margin.bottom, under),
        };
        builder.tree.set_style(*node, style)?;
    }
    Ok(())
}

/// Rows and row groups have no padding, borders or size limits of their own.
fn plain_box(style: &Style) -> Style {
    let mut style = style.clone();
    style.size = Size::auto();
    style.min_size = all_auto();
    style.max_size = all_auto();
    style.padding = Rect::zero();
    style.border = Rect::zero();
    style.gap = Size::zero();
    style.flex_shrink = 0.0;
    style
}

/// Shares the width each table got in the first layout among its columns.
pub(super) fn apply_widths(
    builder: &mut Builder<'_>,
    root: NodeId,
    available: Size<AvailableSpace>,
) -> Result<(), LayoutError> {
    let tables = std::mem::take(&mut builder.table_grids);
    // A table inside a cell gets its width from the column of the cell.
    let depths: Vec<_> = tables
        .iter()
        .map(|table| cells_around(builder, table.node))
        .collect();
    for depth in 0..=depths.iter().copied().max().unwrap_or(0) {
        for (table, _) in tables.iter().zip(&depths).filter(|(_, own)| **own == depth) {
            table_widths(builder, table)?;
        }
        builder.compute_layout(root, available)?;
    }
    builder.table_grids = tables;
    Ok(())
}

/// Whether the platform of this table gives its columns whole points.
fn whole_points(builder: &Builder<'_>, table: NodeId) -> bool {
    let mut records = builder.records.iter();
    records
        .find(|record| record.taffy == table)
        .and_then(|record| builder.pixel_snapping.get(&record.model_id))
        .is_some_and(|snapping| snapping.whole_points())
}

fn table_widths(builder: &mut Builder<'_>, table: &Table) -> Result<(), LayoutError> {
    let layout = *builder.tree.layout(table.node)?;
    let gap = table.spacing.0;
    let gaps = if table.columns.is_empty() {
        0.0
    } else {
        gap * (table.columns.len() + 1) as f64
    };
    let content = layout_content_width(&layout);
    let available = (content - gaps).max(0.0);
    let widths = match &table.fixed {
        Some((boxes, first)) => columns::fixed(table.columns.len(), boxes, first, available, gap),
        None if table.growing => {
            columns::growing(&table.columns, available, whole_points(builder, table.node))
        }
        None => columns::widths(&table.columns, available),
    };
    let used = widths.iter().sum::<f64>() + gaps;
    let mut style = builder.tree.style(table.node)?.clone();
    let insets = if style.box_sizing == BoxSizing::BorderBox {
        f64::from(layout.size.width) - content
    } else {
        0.0
    };
    if used > content + 0.01 {
        style.min_size.width = LengthPercentageAuto::length((used + insets) as f32);
    }
    if !table.captions.is_empty() {
        style.size.width = Dimension::length((used.max(content) + insets) as f32);
        for (caption, original) in &table.captions {
            let mut original = original.clone();
            original.flex_shrink = 0.0;
            builder.tree.set_style(*caption, original)?;
        }
        place_captions(
            builder,
            table,
            [
                layout.padding.top + layout.border.top,
                layout.padding.right + layout.border.right,
                layout.padding.bottom + layout.border.bottom,
                layout.padding.left + layout.border.left,
            ],
        )?;
    }
    builder.tree.set_style(table.node, style)?;
    let tracks: Vec<_> = widths
        .iter()
        .map(|width| {
            taffy::GridTemplateComponent::Single(taffy::style_helpers::length(*width as f32))
        })
        .collect();
    for row in &table.rows {
        let mut style = builder.tree.style(row.node)?.clone();
        style.grid_template_columns.clone_from(&tracks);
        builder.tree.set_style(row.node, style)?;
    }
    Ok(())
}

/// How many cells a box is in.
fn cells_around(builder: &Builder<'_>, node: NodeId) -> usize {
    std::iter::successors(builder.tree.parent(node), |node| builder.tree.parent(*node))
        .filter(|node| role(builder, *node) == Some(TableRole::Cell))
        .count()
}
