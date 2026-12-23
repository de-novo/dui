//! `gridAutoFlow: row-lanes` and `column-lanes`: a grid whose items stack in lanes without
//! rows across them (Compose `LazyVerticalStaggeredGrid` and `LazyHorizontalStaggeredGrid`).
//!
//! The lanes are the tracks of the template, which the grid solver sizes. Each item then goes
//! to the lane that ends first, the earlier one of two that end alike, one gap behind the
//! item before it. An item across several lanes starts behind the longest of them. Items keep
//! their own size along the lanes. A grid of automatic size is as long as its longest lane.

use super::{
    output::LayoutError,
    placed_children::{self, Frame},
    style_values::keyword,
    tree_build::builder::Builder,
};
use crate::{
    gap_cells::Area,
    gaps::{Track, tracks},
};
use dui_core::source_model as sm;
use std::{collections::BTreeMap, ops::Range};
use taffy::{
    AvailableSpace, DetailedLayoutInfo, Direction, NodeId,
    prelude::{AlignSelf, BoxSizing, Display, LengthPercentageAuto, Position, Size},
};

/// The axis along which items stack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stack {
    Down,
    Along,
}

impl Stack {
    pub(super) fn of(values: &BTreeMap<sm::StyleProperty, sm::StyleValue>) -> Option<Self> {
        let grid = matches!(
            keyword(values, sm::StyleProperty::Display),
            Some("grid" | "inline-grid")
        );
        match keyword(values, sm::StyleProperty::GridAutoFlow) {
            Some("row-lanes") if grid => Some(Self::Down),
            Some("column-lanes") if grid => Some(Self::Along),
            _ => None,
        }
    }
}

struct Grid {
    parent: usize,
    stack: Stack,
    items: Vec<usize>,
}

/// An item as the grid solver placed it, in the content box of the grid.
struct Item {
    frame: Frame,
    lanes: Range<usize>,
    /// The margins before and after the item along the lanes.
    margins: [f64; 2],
}

/// Stack the items of every grid with lanes.
pub(super) fn apply(
    builder: &mut Builder<'_>,
    root: NodeId,
    available: Size<AvailableSpace>,
) -> Result<(), LayoutError> {
    let grids = grids(builder)?;
    if grids.is_empty() {
        return Ok(());
    }
    for grid in &grids {
        keep_own_length(builder, grid)?;
    }
    builder.compute_layout(root, available)?;
    for grid in &grids {
        place(builder, grid)?;
    }
    builder.compute_layout(root, available)
}

fn grids(builder: &Builder<'_>) -> Result<Vec<Grid>, LayoutError> {
    let mut grids = Vec::new();
    for (parent, record) in builder.records.iter().enumerate() {
        let Some(&stack) = builder.lane_grids.get(&record.model_id) else {
            continue;
        };
        let children = builder.tree.children(record.taffy)?;
        let mut items = Vec::new();
        for (index, child) in builder.records.iter().enumerate() {
            if !children.contains(&child.taffy) {
                continue;
            }
            let style = builder.tree.style(child.taffy)?;
            if style.position != Position::Absolute && style.display != Display::None {
                items.push(index);
            }
        }
        grids.push(Grid {
            parent,
            stack,
            items,
        });
    }
    Ok(grids)
}

/// Without rows across the lanes there is nothing for an item to stretch to.
fn keep_own_length(builder: &mut Builder<'_>, grid: &Grid) -> Result<(), LayoutError> {
    for &index in &grid.items {
        let node = builder.records[index].taffy;
        let mut style = builder.tree.style(node)?.clone();
        match grid.stack {
            Stack::Down => style.align_self = Some(AlignSelf::START),
            Stack::Along => style.justify_self = Some(AlignSelf::START),
        }
        builder.tree.set_style(node, style)?;
    }
    Ok(())
}

fn place(builder: &mut Builder<'_>, grid: &Grid) -> Result<(), LayoutError> {
    let node = builder.records[grid.parent].taffy;
    let DetailedLayoutInfo::Grid(info) = builder.tree.detailed_layout_info(node) else {
        return Ok(());
    };
    let areas: Vec<Area> = info.items.iter().map(Area::of).collect();
    let mut lanes = tracks(match grid.stack {
        Stack::Down => &info.columns,
        Stack::Along => &info.rows,
    });
    lanes.sort_by_key(|lane| lane.index);
    let mut items = Vec::new();
    for (&index, area) in grid.items.iter().zip(areas) {
        let across = match grid.stack {
            Stack::Down => area.columns,
            Stack::Along => area.rows,
        };
        items.push(item(builder, grid, index, across)?);
    }
    let [width, height] = placed_children::content_box(builder, grid.parent)?;
    let style = builder.tree.style(node)?;
    let gap = placed_children::gap_length(style, grid.stack == Stack::Along, [width, height]);
    let backwards = grid.stack == Stack::Along && style.direction == Direction::Rtl;
    let length = stack(&mut items, &lanes, grid.stack, gap);
    if backwards {
        let room = width.max(length);
        for item in &mut items {
            item.frame.x = room - item.frame.x - item.frame.width;
        }
    }
    placed_children::take_out_of_flow(builder, grid.parent, &grid.items)?;
    for (&index, item) in grid.items.iter().zip(&items) {
        placed_children::set_frame(builder, grid.parent, index, item.frame)?;
    }
    fit(builder, grid, length)
}

fn item(
    builder: &Builder<'_>,
    grid: &Grid,
    index: usize,
    lanes: Range<usize>,
) -> Result<Item, LayoutError> {
    let parent = builder.tree.layout(builder.records[grid.parent].taffy)?;
    let layout = builder.tree.layout(builder.records[index].taffy)?;
    let (left, top) = (
        parent.border.left + parent.padding.left,
        parent.border.top + parent.padding.top,
    );
    let margins = match grid.stack {
        Stack::Down => [layout.margin.top, layout.margin.bottom],
        Stack::Along => [layout.margin.left, layout.margin.right],
    };
    Ok(Item {
        frame: Frame {
            x: f64::from(layout.location.x - left),
            y: f64::from(layout.location.y - top),
            width: f64::from(layout.size.width),
            height: f64::from(layout.size.height),
        },
        lanes,
        margins: margins.map(f64::from),
    })
}

/// Move every item to its lane and along it, counted from the start. Returns the length of
/// the longest lane.
fn stack(items: &mut [Item], lanes: &[Track], stack: Stack, gap: f64) -> f64 {
    // Where the next item of each lane starts.
    let mut next = vec![0.0_f64; lanes.len()];
    let mut length = 0.0_f64;
    for item in items {
        let mut range = item.lanes.clone();
        range.end = range.end.min(lanes.len());
        if range.len() == 1 {
            let first = (0..lanes.len()).fold(
                0,
                |best, lane| {
                    if next[lane] < next[best] { lane } else { best }
                },
            );
            let moved = lanes[first].start - lanes[range.start].start;
            match stack {
                Stack::Down => item.frame.x += moved,
                Stack::Along => item.frame.y += moved,
            }
            range = first..first + 1;
        }
        let from = next[range.clone()].iter().copied().fold(0.0, f64::max) + item.margins[0];
        let size = match stack {
            Stack::Down => {
                item.frame.y = from;
                item.frame.height
            }
            Stack::Along => {
                item.frame.x = from;
                item.frame.width
            }
        };
        let end = from + size + item.margins[1];
        next[range].fill(end + gap);
        length = length.max(end);
    }
    length
}

/// Give a grid of automatic length the length of its lanes.
fn fit(builder: &mut Builder<'_>, grid: &Grid, length: f64) -> Result<(), LayoutError> {
    let node = builder.records[grid.parent].taffy;
    let mut style = builder.tree.style(node)?.clone();
    let layout = builder.tree.layout(node)?;
    let edges = match grid.stack {
        Stack::Down => {
            layout.padding.top + layout.padding.bottom + layout.border.top + layout.border.bottom
        }
        Stack::Along => {
            layout.padding.left + layout.padding.right + layout.border.left + layout.border.right
        }
    };
    let outer = if style.box_sizing == BoxSizing::BorderBox {
        length + f64::from(edges)
    } else {
        length
    };
    let (size, least) = match grid.stack {
        Stack::Down => (style.size.height, &mut style.min_size.height),
        Stack::Along => (style.size.width, &mut style.min_size.width),
    };
    if size.is_auto() && least.is_auto() {
        *least = LengthPercentageAuto::length(outer as f32);
    }
    builder.tree.set_style(node, style)?;
    Ok(())
}
