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

use super::{
    box_tree::absolute_root_box,
    content_box::{layout_content_height, layout_content_width},
    element_style::compute_element_style,
    inline::{
        content::inline_content_for, edges::horizontal_style_px, flow_children::inline_only,
        lines::measure_inline_tokens,
    },
    model_text::literal_expr,
    output::{BoxNode, LayoutError},
    solver::{compute_tree_layout, measure_block_cell},
    style_values::{keyword, non_percent_style_length_px},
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
use serde::{Deserialize, Serialize};
use sm::StyleProperty as P;
use std::collections::{BTreeMap, BTreeSet};
use taffy::{
    AvailableSpace, Direction, MaxTrackSizingFunction, MinTrackSizingFunction, NodeId,
    prelude::{
        AlignItems, BoxSizing, Dimension, Display, FlexDirection, FlexWrap, JustifyContent,
        LengthPercentage, LengthPercentageAuto, Position, Rect, Size, Style,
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
    /// Zero reaches to the end of the row group.
    row_span: usize,
    align: Align,
    spacing: (f64, f64),
    collapse: bool,
    fixed: bool,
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
        measurer: &mut dyn TextMeasurer,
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
            part.padding = [P::PaddingStart, P::PaddingEnd]
                .iter()
                .map(|property| horizontal_style_px(&style.values, *property, env, font))
                .sum();
            part.content = cell_content(element, style, env, measurer);
            // HTML §attributes-common-to-td-and-th-elements.
            part.column_span = span(element, "colspan").unwrap_or(1).clamp(1, 1000);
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
) -> Option<(f64, f64)> {
    if !inline_only(&cell.children, style, env) {
        return None;
    }
    let (_, tokens) = inline_content_for(&cell.children, style, env, measurer);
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
    spacing: (f64, f64),
    borders: Option<borders::Grid>,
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
            let part = builder.table_parts.get(&u64::from(cell));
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
    Ok(out)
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
            });
        }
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

/// Sizes the rows and aligns the content of the cells. Every cell still has its own height
/// when this starts.
pub(super) fn apply_heights(
    builder: &mut Builder<'_>,
    root: NodeId,
    available: Size<AvailableSpace>,
) -> Result<(), LayoutError> {
    let tables = std::mem::take(&mut builder.table_grids);
    for (index, table) in tables.iter().enumerate() {
        table_heights(builder, table, root)?;
        // The cell around a nested table can have another height now.
        if index + 1 == tables.len() || cells_around(builder, table.node) > 0 {
            builder.compute_layout(root, available)?;
        }
    }
    builder.table_grids = tables;
    Ok(())
}

/// How many cells a box is in.
fn cells_around(builder: &Builder<'_>, node: NodeId) -> usize {
    std::iter::successors(builder.tree.parent(node), |node| builder.tree.parent(*node))
        .filter(|node| role(builder, *node) == Some(TableRole::Cell))
        .count()
}

/// The height the rows of a table have to fill, without spacing, borders and captions.
fn wanted_height(builder: &Builder<'_>, table: &Table, part: &Part) -> Result<Wanted, LayoutError> {
    let layout = builder.tree.layout(table.node)?;
    let insets = f64::from(layout.size.height) - layout_content_height(layout);
    let own = |height: f64| {
        if part.border_box {
            height - insets
        } else {
            height
        }
    };
    let style = builder.tree.style(table.node)?;
    let mut captions = 0.0;
    for (caption, _) in &table.captions {
        let layout = builder.tree.layout(*caption)?;
        captions += f64::from(layout.size.height + layout.margin.top + layout.margin.bottom);
    }
    let least = match style.min_size.height.expand() {
        taffy::style::ExpandedLengthPercentageAuto::Length(height) => Some(own(f64::from(height))),
        taffy::style::ExpandedLengthPercentageAuto::Percent(_) => {
            Some(layout_content_height(layout) - captions)
        }
        _ => None,
    };
    let given = match part.height {
        Some(Extent::Px(height)) => Some(own(height)),
        Some(Extent::Percent(_)) | None => None,
    };
    let gaps = table.spacing.1 * (table.rows.len() + 1) as f64;
    // The parent can have stretched the table.
    let used = layout_content_height(layout) - captions;
    let height = [least, given].into_iter().flatten().fold(used, f64::max);
    Ok(Wanted {
        height: (height - gaps).max(0.0),
        definite: least.is_some() || given.is_some(),
    })
}

/// The height the rows of a table have to fill.
#[derive(Clone, Copy, Debug)]
struct Wanted {
    height: f64,
    /// The table itself asks for that height, so percentages have a basis.
    definite: bool,
}

impl Wanted {
    /// The pixels a row, cell or row group asks for.
    fn share(self, height: Option<Extent>) -> Option<f64> {
        match height {
            Some(Extent::Px(height)) => Some(height),
            Some(Extent::Percent(share)) => self.definite.then_some(self.height * share / 100.0),
            None => None,
        }
    }
}

/// What a table box asks for; nothing for an anonymous box.
fn part_of(builder: &Builder<'_>, node: NodeId) -> Part {
    builder
        .table_parts
        .get(&u64::from(node))
        .cloned()
        .unwrap_or_else(Part::anonymous)
}

fn table_heights(
    builder: &mut Builder<'_>,
    table: &Table,
    root: NodeId,
) -> Result<(), LayoutError> {
    let wanted = wanted_height(builder, table, &part_of(builder, table.node))?;
    let (mut rows, mut cells) = own_heights(builder, table, wanted)?;
    natural_heights(builder, table, &mut cells)?;
    baselines(builder, table, root, &mut cells, &mut rows)?;
    grow_for_spanning_cells(builder, table, &mut rows)?;
    grow_groups(builder, table, wanted, &mut rows);
    grow(&mut rows, wanted.height, true);
    for (row, height) in table.rows.iter().zip(&rows) {
        let mut style = builder.tree.style(row.node)?.clone();
        style.align_items = AlignItems::STRETCH;
        style.grid_template_rows = vec![taffy::GridTemplateComponent::Single(
            taffy::style_helpers::length(height.height as f32),
        )];
        builder.tree.set_style(row.node, style)?;
    }
    for (place, cell) in table.cells.iter().zip(&mut cells) {
        let covered = &rows[place.row..place.row + place.rows];
        let height = covered.iter().map(|row| row.height).sum::<f64>()
            + table.spacing.1 * (place.rows - 1) as f64;
        set_cell_height(
            builder,
            place,
            cell,
            wanted.definite,
            (height, covered[0].ascent),
        )?;
    }
    Ok(())
}

/// The heights of the rows for themselves and their own cells, and of the cells.
fn own_heights(
    builder: &Builder<'_>,
    table: &Table,
    wanted: Wanted,
) -> Result<(Vec<RowHeight>, Vec<CellHeight>), LayoutError> {
    let mut rows: Vec<RowHeight> = table
        .rows
        .iter()
        .map(|row| {
            let given = wanted.share(part_of(builder, row.node).height);
            RowHeight {
                height: given.unwrap_or(0.0),
                given: given.is_some(),
                ..RowHeight::default()
            }
        })
        .collect();
    let mut cells = Vec::new();
    for cell in &table.cells {
        let layout = builder.tree.layout(cell.node)?;
        let own = part_of(builder, cell.node);
        let row = &mut rows[cell.row];
        let natural = f64::from(layout.size.height);
        let mut height = natural;
        if cell.rows == 1 {
            if let Some(given) = own.height {
                row.given = true;
                height = height.max(wanted.share(Some(given)).unwrap_or(0.0));
            }
            row.height = row.height.max(height);
        }
        // Without its least height, to place the content in the height of the row.
        cells.push(CellHeight {
            natural,
            align: own.align,
            given: own.height.is_some(),
            baseline: 0.0,
        });
    }
    Ok((rows, cells))
}

/// Makes room for the cells that span rows, those over the fewest rows first.
fn grow_for_spanning_cells(
    builder: &Builder<'_>,
    table: &Table,
    rows: &mut [RowHeight],
) -> Result<(), LayoutError> {
    let gap = table.spacing.1;
    let mut spanning: Vec<usize> = (0..table.cells.len())
        .filter(|index| table.cells[*index].rows > 1)
        .collect();
    spanning.sort_by_key(|index| table.cells[*index].rows);
    for index in spanning {
        let place = &table.cells[index];
        let covered = &mut rows[place.row..place.row + place.rows];
        let least = f64::from(builder.tree.layout(place.node)?.size.height);
        grow(covered, least - gap * (place.rows - 1) as f64, false);
    }
    Ok(())
}

/// Makes the rows of each row group with a height fill it.
fn grow_groups(builder: &Builder<'_>, table: &Table, wanted: Wanted, rows: &mut [RowHeight]) {
    let gap = table.spacing.1;
    let mut from = 0;
    for group in table.rows.chunk_by(|a, b| a.group == b.group) {
        if let Some(height) = group[0]
            .group
            .and_then(|node| wanted.share(part_of(builder, node).height))
        {
            let gaps = gap * (group.len() - 1) as f64;
            let rows = &mut rows[from..from + group.len()];
            grow(rows, height - gaps, true);
            // The rest of the table's height goes to rows without a height.
            rows.iter_mut().for_each(|row| row.given = true);
        }
        from += group.len();
    }
}

/// Makes a cell `height` high and puts its content where the cell aligns it. The shared
/// baseline of its row is `ascent` below its top.
fn set_cell_height(
    builder: &mut Builder<'_>,
    place: &Placed,
    cell: &mut CellHeight,
    definite: bool,
    (height, ascent): (f64, f64),
) -> Result<(), LayoutError> {
    if (definite || cell.given)
        && let Some(natural) = share_height(builder, place.node, height)?
    {
        cell.natural = natural;
    }
    let room = (height - cell.natural).max(0.0);
    let shift = match cell.align {
        Align::Top => 0.0,
        Align::Middle => room / 2.0,
        Align::Bottom => room,
        Align::Baseline => (ascent - cell.baseline).clamp(0.0, room),
    };
    let layout = *builder.tree.layout(place.node)?;
    let mut style = builder.tree.style(place.node)?.clone();
    style.margin = Rect::zero();
    style.min_size.height = LengthPercentageAuto::length(0.0);
    if place.rows > 1 {
        style.align_self = Some(AlignItems::START);
        let insets = match style.box_sizing {
            BoxSizing::BorderBox => 0.0,
            BoxSizing::ContentBox => {
                f64::from(layout.size.height) - layout_content_height(&layout) + room
            }
        };
        style.size.height = Dimension::length((height - insets).max(0.0) as f32);
    }
    // The space beside the content belongs to the cell, like padding.
    style.padding.top = LengthPercentage::length(layout.padding.top + shift as f32);
    style.padding.bottom = LengthPercentage::length(layout.padding.bottom + (room - shift) as f32);
    builder.tree.set_style(place.node, style)?;
    Ok(())
}

/// Gives the children with a share of the cell's height that height. Returns the height of
/// the content then, with padding and borders.
fn share_height(
    builder: &mut Builder<'_>,
    cell: NodeId,
    height: f64,
) -> Result<Option<f64>, LayoutError> {
    let layout = builder.tree.layout(cell)?;
    let inside = height - f64::from(layout.size.height) + layout_content_height(layout);
    let mut found = false;
    for child in builder.tree.children(cell)? {
        let style = builder.tree.style(child)?;
        if matches!(style.position, Position::Absolute | Position::Fixed) {
            continue;
        }
        if let taffy::style::ExpandedDimension::Percent(share) = style.size.height.expand() {
            let mut style = style.clone();
            style.size.height = Dimension::length(share * inside.max(0.0) as f32);
            builder.tree.set_style(child, style)?;
            found = true;
        }
    }
    if !found {
        return Ok(None);
    }
    natural_height(builder, cell).map(Some)
}

#[derive(Clone, Copy, Debug, Default)]
struct RowHeight {
    height: f64,
    /// The row or one of its cells has a height.
    given: bool,
    /// Where the shared baseline is.
    ascent: f64,
}

#[derive(Clone, Copy, Debug)]
struct CellHeight {
    /// The height of the content with padding and borders.
    natural: f64,
    align: Align,
    /// The cell has a height of its own.
    given: bool,
    baseline: f64,
}

/// The height a cell has without a height of its own.
fn natural_height(builder: &mut Builder<'_>, cell: NodeId) -> Result<f64, LayoutError> {
    let style = builder.tree.style(cell)?.clone();
    let width = builder.tree.layout(cell)?.size.width;
    let mut probe = style.clone();
    probe.min_size.height = LengthPercentageAuto::auto();
    probe.box_sizing = BoxSizing::BorderBox;
    probe.size.width = Dimension::length(width);
    builder.tree.set_style(cell, probe)?;
    compute_tree_layout(
        &mut builder.tree,
        cell,
        Size {
            width: AvailableSpace::Definite(width),
            height: AvailableSpace::MaxContent,
        },
        builder.measurer,
    )?;
    let height = f64::from(builder.tree.layout(cell)?.size.height);
    builder.tree.set_style(cell, style)?;
    Ok(height)
}

/// Measures cells whose given height hides the height of their content.
fn natural_heights(
    builder: &mut Builder<'_>,
    table: &Table,
    cells: &mut [CellHeight],
) -> Result<(), LayoutError> {
    for (place, cell) in table.cells.iter().zip(cells) {
        if builder.tree.style(place.node)?.min_size.height.is_auto() {
            continue;
        }
        cell.natural = natural_height(builder, place.node)?;
    }
    Ok(())
}

/// Lines up the first lines of the cells of a row (CSS 2.2 §17.5.3).
fn baselines(
    builder: &Builder<'_>,
    table: &Table,
    root: NodeId,
    cells: &mut [CellHeight],
    rows: &mut [RowHeight],
) -> Result<(), LayoutError> {
    let aligned = |cell: &CellHeight| cell.align == Align::Baseline;
    let mut together = vec![0; rows.len()];
    for (place, _) in table.cells.iter().zip(&*cells).filter(|(_, c)| aligned(c)) {
        together[place.row] += 1;
    }
    // A cell alone on its baseline stays at the top.
    if together.iter().all(|count| *count < 2) {
        return Ok(());
    }
    let ids: BTreeMap<u64, &str> = builder
        .records
        .iter()
        .map(|record| (u64::from(record.taffy), record.model_id.as_str()))
        .collect();
    let tree = absolute_root_box(builder, root)?;
    let mut boxes = BTreeMap::new();
    collect_boxes(&tree, &mut boxes);
    let outside: BTreeSet<&str> = builder
        .records
        .iter()
        .filter(|record| {
            record.float.is_some()
                || matches!(record.position.as_deref(), Some("absolute" | "fixed"))
        })
        .map(|record| record.model_id.as_str())
        .collect();
    for (place, cell) in table.cells.iter().zip(cells.iter_mut()) {
        if !aligned(cell) || together[place.row] < 2 {
            continue;
        }
        cell.baseline = baseline_in(
            builder,
            place.node,
            &|node| {
                ids.get(&u64::from(node))
                    .and_then(|id| boxes.get(id).copied())
            },
            &outside,
        )?
        .unwrap_or_else(|| cell.natural - bottom_inset(builder, place.node));
        rows[place.row].ascent = rows[place.row].ascent.max(cell.baseline);
    }
    for (place, cell) in table.cells.iter().zip(&*cells) {
        if aligned(cell) && together[place.row] > 1 && place.rows == 1 {
            let row = &mut rows[place.row];
            row.height = row.height.max(row.ascent + cell.natural - cell.baseline);
        }
    }
    Ok(())
}

/// The first baseline in a box of the solver, from its top.
fn baseline_in<'a>(
    builder: &Builder<'_>,
    node: NodeId,
    of: &impl Fn(NodeId) -> Option<&'a BoxNode>,
    outside: &BTreeSet<&str>,
) -> Result<Option<f64>, LayoutError> {
    if let Some(node) = of(node) {
        return Ok(first_baseline(node, outside).map(|baseline| baseline - node.y));
    }
    for child in builder.tree.children(node)? {
        if let Some(baseline) = baseline_in(builder, child, of, outside)? {
            let top = f64::from(builder.tree.layout(child)?.location.y);
            return Ok(Some(top + baseline));
        }
    }
    Ok(None)
}

fn bottom_inset(builder: &Builder<'_>, node: NodeId) -> f64 {
    builder.tree.layout(node).map_or(0.0, |layout| {
        f64::from(layout.padding.bottom + layout.border.bottom)
    })
}

fn collect_boxes<'a>(node: &'a BoxNode, out: &mut BTreeMap<&'a str, &'a BoxNode>) {
    out.insert(&node.id, node);
    for child in &node.children {
        collect_boxes(child, out);
    }
}

/// The baseline of the first line in a box, in the coordinates of the tree. Boxes outside
/// the flow have none.
fn first_baseline(node: &BoxNode, outside: &BTreeSet<&str>) -> Option<f64> {
    if outside.contains(node.id.as_str()) {
        return None;
    }
    if let Some(line) = node.text_lines.first() {
        return Some(node.y + line.baseline);
    }
    node.children
        .iter()
        .find_map(|child| first_baseline(child, outside))
}

/// Makes the rows at least `height` high together. Rows without a height grow first when
/// `open_first` is set; each grows in proportion to the height it has.
fn grow(rows: &mut [RowHeight], height: f64, open_first: bool) {
    let excess = height - rows.iter().map(|row| row.height).sum::<f64>();
    if excess <= 0.0 {
        return;
    }
    let share = |rows: &mut [RowHeight], weight: &dyn Fn(&RowHeight) -> f64| {
        let total: f64 = rows.iter().map(weight).sum();
        if total <= 0.0 {
            return false;
        }
        for row in rows {
            row.height += excess * weight(row) / total;
        }
        true
    };
    let open = |row: &RowHeight| if row.given { 0.0 } else { 1.0 };
    let done = open_first && share(rows, &|row| row.height * open(row))
        || share(rows, &|row| row.height)
        || share(rows, &|_| 1.0);
    debug_assert!(done || rows.is_empty());
}

/// Where a box is, from the corner of the table around it.
fn place(builder: &Builder<'_>, node: NodeId, table: NodeId) -> Result<(f64, f64), LayoutError> {
    let (mut x, mut y) = (0.0, 0.0);
    let mut at = node;
    while at != table {
        let layout = builder.tree.layout(at)?;
        x += f64::from(layout.location.x);
        y += f64::from(layout.location.y);
        let Some(parent) = builder.tree.parent(at) else {
            break;
        };
        at = parent;
    }
    Ok((x, y))
}

/// Adds what tables paint to their boxes: the borders they collapse, and the part of a table
/// that its captions leave.
pub(super) fn finish(builder: &Builder<'_>, tree: &mut BoxNode) -> Result<(), LayoutError> {
    let plain = |table: &Table| table.borders.is_none() && table.captions.is_empty();
    if builder.table_grids.iter().all(plain) {
        return Ok(());
    }
    let ids: BTreeMap<u64, &str> = builder
        .records
        .iter()
        .map(|record| (u64::from(record.taffy), record.model_id.as_str()))
        .collect();
    let mut areas = BTreeMap::new();
    for table in &builder.table_grids {
        let Some(id) = ids
            .get(&u64::from(table.node))
            .filter(|_| !table.captions.is_empty())
        else {
            continue;
        };
        areas.insert((*id).to_owned(), rows_area(builder, table)?);
    }
    let mut shared: BTreeMap<String, Vec<CollapsedBorder>> = BTreeMap::new();
    for table in &builder.table_grids {
        let Some(borders) = &table.borders else {
            continue;
        };
        // Without a box for the table its last cell, painted after the others, has the lines.
        let named = |node: NodeId| {
            ids.get(&u64::from(node))
                .filter(|id| !id.starts_with("anonymous-table"))
        };
        let Some(holder) = std::iter::once(table.node)
            .chain(table.cells.iter().rev().map(|cell| cell.node))
            .find(|node| named(*node).is_some())
        else {
            continue;
        };
        let segments = collapsed_borders(builder, table, borders, holder)?;
        if let Some(id) = named(holder) {
            shared.insert((*id).to_owned(), segments);
        }
        for cell in &table.cells {
            if let Some(id) = ids.get(&u64::from(cell.node)) {
                shared.entry((*id).to_owned()).or_default();
            }
        }
    }
    attach(tree, &mut shared, &mut areas);
    Ok(())
}

/// The part of a table that its captions leave.
fn rows_area(builder: &Builder<'_>, table: &Table) -> Result<BoxArea, LayoutError> {
    let layout = builder.tree.layout(table.node)?;
    let mut area = BoxArea {
        x: 0.0,
        y: 0.0,
        width: f64::from(layout.size.width),
        height: f64::from(layout.size.height),
    };
    for (caption, _) in &table.captions {
        let layout = builder.tree.layout(*caption)?;
        let height = f64::from(layout.size.height + layout.margin.top + layout.margin.bottom);
        area.height -= height;
        if !builder.table_caption_bottom.contains(&u64::from(*caption)) {
            area.y += height;
        }
    }
    Ok(area)
}

/// The collapsed borders of a table from the corner of the box `holder` in it.
fn collapsed_borders(
    builder: &Builder<'_>,
    table: &Table,
    borders: &borders::Grid,
    holder: NodeId,
) -> Result<Vec<CollapsedBorder>, LayoutError> {
    let own = place(builder, holder, table.node)?;
    let mut rows = Vec::new();
    for row in &table.rows {
        let layout = builder.tree.layout(row.node)?;
        let (x, y) = place(builder, row.node, table.node)?;
        rows.push((
            x,
            y,
            f64::from(layout.size.width),
            f64::from(layout.size.height),
        ));
    }
    let first = rows[0];
    let rtl = builder.tree.style(table.node)?.direction == Direction::Rtl;
    let mut ys = vec![first.1];
    ys.extend(rows.iter().map(|row| row.1 + row.3));
    let style = builder.tree.style(table.rows[0].node)?;
    let widths = style.grid_template_columns.iter().map(|track| match track {
        taffy::GridTemplateComponent::Single(track) => match track.min.expand() {
            taffy::style::ExpandedMinTrackSizingFunction::Length(width) => f64::from(width),
            _ => 0.0,
        },
        taffy::GridTemplateComponent::Repeat(_) => 0.0,
    });
    let mut x = if rtl { first.0 + first.2 } else { first.0 };
    let mut xs = vec![x];
    for width in widths {
        x += if rtl { -width } else { width };
        xs.push(x);
    }
    Ok(borders
        .segments(&xs, &ys)
        .into_iter()
        .map(|segment| {
            let [x, y, width, height] = segment.area;
            CollapsedBorder {
                x: x - own.0,
                y: y - own.1,
                width,
                height,
                node_id: segment.line.owner,
                side: segment.line.side,
            }
        })
        .collect())
}

fn attach(
    node: &mut BoxNode,
    shared: &mut BTreeMap<String, Vec<CollapsedBorder>>,
    areas: &mut BTreeMap<String, BoxArea>,
) {
    node.decoration_area = areas.remove(&node.id);
    if let Some(lines) = shared.remove(&node.id) {
        node.collapsed_borders = Some(lines);
    }
    for child in &mut node.children {
        attach(child, shared, areas);
    }
}
