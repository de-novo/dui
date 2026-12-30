//! Step 4 of a table: the heights of its rows and where its cells put their content.

use super::{
    super::{
        atomic_baseline::is_line_mark,
        box_tree::absolute_root_box,
        content_box::layout_content_height,
        output::{BoxNode, CellEnd, LayoutError},
        solver::compute_tree_layout,
        tree_build::builder::Builder,
    },
    Align, Extent, Part, Placed, Table, cells_around,
};
use std::collections::{BTreeMap, BTreeSet};
use taffy::{
    AvailableSpace, NodeId,
    prelude::{
        AlignItems, BoxSizing, Dimension, LengthPercentage, LengthPercentageAuto, Position, Rect,
        Size,
    },
};

/// Sizes the rows and aligns the content of the cells. Every cell still has its own height
/// when this starts.
pub(in crate::engine) fn apply_heights(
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
    let end = CellEnd {
        on_baseline: cell.align == Align::Baseline,
        below: bottom_inset(builder, place.node),
    };
    builder.cell_ends.insert(u64::from(place.node), end);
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
    let mut lines = node.text_lines.iter();
    if let Some(line) = lines.find(|line| is_line_mark(line)) {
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
