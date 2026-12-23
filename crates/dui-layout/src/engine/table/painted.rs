//! What tables paint: the borders they collapse, and the part their captions leave.

use super::{
    super::{
        output::{BoxNode, LayoutError},
        tree_build::builder::Builder,
    },
    BoxArea, CollapsedBorder, Table, borders,
};
use std::collections::BTreeMap;
use taffy::{Direction, NodeId};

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
pub(in crate::engine) fn finish(
    builder: &Builder<'_>,
    tree: &mut BoxNode,
) -> Result<(), LayoutError> {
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
    if let Some(area) = areas.remove(&node.id) {
        node.decoration_area = Some(area);
    }
    if let Some(lines) = shared.remove(&node.id) {
        node.collapsed_borders = Some(lines);
    }
    for child in &mut node.children {
        attach(child, shared, areas);
    }
}
