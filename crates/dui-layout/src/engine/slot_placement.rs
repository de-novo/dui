//! `slotPlacement`: the named slots of a bar where its items sit (SwiftUI
//! `ToolbarItemPlacement`, Android `showAsAction`, UIKit `UINavigationItem` bar items).
//!
//! A parent with a slotted child is a bar. Its slotted children leave the flow, are measured
//! with their content and are placed in its content box, all centered on its height:
//! - `start` items are packed from the start edge and `end` items against the end edge, in
//!   their order, the bar's column gap apart;
//! - a `center` item (the principal item, a navigation bar's title) is centered on the bar,
//!   and moved toward the free side when it would reach the start or end items;
//! - `bottom` items are packed from the start edge along the bottom edge;
//! - `overflow` items are in a closed overflow menu and `keyboard` items in the bar above a
//!   keyboard that is not shown, so they leave the layout, are hidden and are reported;
//! - a `status` item stays in the flow and is reported, because where the status area is
//!   differs by platform.
//!
//! A bar without a fixed height is as tall as its tallest item.

use super::{
    output::LayoutError,
    placed_children::{self, Frame},
    reasons::push_unresolved_once,
    style_values::keyword,
    tree_build::builder::Builder,
};
use dui_core::source_model as sm;
use std::collections::BTreeMap;
use taffy::{
    AvailableSpace, Direction, NodeId,
    prelude::{BoxSizing, Display, LengthPercentageAuto, Size},
};

pub(in crate::engine) const IN_OVERFLOW_MENU: &str =
    "slotPlacement: the item is in the overflow menu, which is closed";
pub(in crate::engine) const NO_KEYBOARD: &str =
    "slotPlacement: the item is in the bar above the keyboard, and no keyboard is shown";
pub(in crate::engine) const STATUS_AREA: &str =
    "slotPlacement: where the status area of a bar is differs by platform";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Slot {
    Start,
    Center,
    End,
    Bottom,
    Overflow,
    Keyboard,
    Status,
}

impl Slot {
    pub(super) fn of(values: &BTreeMap<sm::StyleProperty, sm::StyleValue>) -> Option<Self> {
        Some(match keyword(values, sm::StyleProperty::SlotPlacement)? {
            "start" => Self::Start,
            "center" => Self::Center,
            "end" => Self::End,
            "bottom" => Self::Bottom,
            "overflow" => Self::Overflow,
            "keyboard" => Self::Keyboard,
            "status" => Self::Status,
            _ => return None,
        })
    }
}

/// The slotted children of one bar, as record indices with their slots.
struct Bar {
    parent: usize,
    items: Vec<(usize, Slot)>,
}

/// Place the slotted children of every bar.
pub(super) fn apply(
    builder: &mut Builder<'_>,
    root: NodeId,
    available: Size<AvailableSpace>,
) -> Result<(), LayoutError> {
    let bars = bars(builder);
    if bars.is_empty() {
        return Ok(());
    }
    for bar in &bars {
        hide_or_report(builder, bar)?;
        let placed: Vec<usize> = placed(bar).map(|&(index, _)| index).collect();
        placed_children::take_out_of_flow(builder, bar.parent, &placed)?;
    }
    builder.compute_layout(root, available)?;
    for bar in &bars {
        fit_height(builder, bar)?;
    }
    builder.compute_layout(root, available)?;
    for bar in &bars {
        place(builder, bar)?;
    }
    builder.compute_layout(root, available)
}

fn bars(builder: &Builder<'_>) -> Vec<Bar> {
    let by_node: BTreeMap<u64, usize> = builder
        .records
        .iter()
        .enumerate()
        .map(|(index, record)| (u64::from(record.taffy), index))
        .collect();
    let mut bars: BTreeMap<usize, Vec<(usize, Slot)>> = BTreeMap::new();
    for (index, record) in builder.records.iter().enumerate() {
        let Some(&slot) = builder.slots.get(&record.model_id) else {
            continue;
        };
        let Some(&parent) = record.parent.and_then(|node| by_node.get(&u64::from(node))) else {
            continue;
        };
        bars.entry(parent).or_default().push((index, slot));
    }
    bars.into_iter()
        .map(|(parent, items)| Bar { parent, items })
        .collect()
}

/// The items the bar places itself.
fn placed(bar: &Bar) -> impl Iterator<Item = &(usize, Slot)> {
    bar.items
        .iter()
        .filter(|(_, slot)| matches!(slot, Slot::Start | Slot::Center | Slot::End | Slot::Bottom))
}

fn hide_or_report(builder: &mut Builder<'_>, bar: &Bar) -> Result<(), LayoutError> {
    for &(index, slot) in &bar.items {
        let reason = match slot {
            Slot::Overflow => IN_OVERFLOW_MENU,
            Slot::Keyboard => NO_KEYBOARD,
            Slot::Status => STATUS_AREA,
            Slot::Start | Slot::Center | Slot::End | Slot::Bottom => continue,
        };
        push_unresolved_once(&mut builder.records[index].unresolved, reason);
        if slot != Slot::Status {
            let node = builder.records[index].taffy;
            let mut style = builder.tree.style(node)?.clone();
            style.display = Display::None;
            builder.tree.set_style(node, style)?;
            builder.records[index].placement_hidden = true;
        }
    }
    Ok(())
}

/// Give a bar of automatic height the height of its tallest top-bar item and, below it,
/// its tallest bottom item.
fn fit_height(builder: &mut Builder<'_>, bar: &Bar) -> Result<(), LayoutError> {
    let node = builder.records[bar.parent].taffy;
    let mut style = builder.tree.style(node)?.clone();
    if !style.size.height.is_auto() {
        return Ok(());
    }
    let (mut top, mut bottom) = (0.0_f64, 0.0_f64);
    for &(index, slot) in placed(bar) {
        let height = placed_children::measured(builder, index)?[1];
        if slot == Slot::Bottom {
            bottom = bottom.max(height);
        } else {
            top = top.max(height);
        }
    }
    let mut height = top + bottom;
    if style.box_sizing == BoxSizing::BorderBox {
        let layout = builder.tree.layout(node)?;
        height += f64::from(
            layout.padding.top + layout.padding.bottom + layout.border.top + layout.border.bottom,
        );
    }
    style.min_size.height = LengthPercentageAuto::length(height as f32);
    builder.tree.set_style(node, style)?;
    Ok(())
}

fn place(builder: &mut Builder<'_>, bar: &Bar) -> Result<(), LayoutError> {
    let [width, height] = placed_children::content_box(builder, bar.parent)?;
    let style = builder.tree.style(builder.records[bar.parent].taffy)?;
    let rtl = style.direction == Direction::Rtl;
    let gap = match style.gap.width.expand() {
        taffy::style::ExpandedLengthPercentage::Length(value) => f64::from(value),
        taffy::style::ExpandedLengthPercentage::Percent(fraction) => f64::from(fraction) * width,
        taffy::style::ExpandedLengthPercentage::Calc(_) => 0.0,
    };
    let mut sizes = BTreeMap::new();
    for &(index, _) in placed(bar) {
        sizes.insert(index, placed_children::measured(builder, index)?);
    }
    let of = |slot: Slot| -> Vec<(usize, [f64; 2])> {
        bar.items
            .iter()
            .filter(|(_, own)| *own == slot)
            .filter_map(|(index, _)| sizes.get(index).map(|size| (*index, *size)))
            .collect()
    };
    let bottom_height = of(Slot::Bottom)
        .iter()
        .map(|(_, size)| size[1])
        .fold(0.0, f64::max);
    let top_height = height - bottom_height;
    let mut frames = Vec::new();
    let start_end = pack(&of(Slot::Start), 0.0, gap, top_height, &mut frames);
    let end_items = of(Slot::End);
    let end_length = length(&end_items, gap);
    let end_start = width - end_length;
    pack(&end_items, end_start, gap, top_height, &mut frames);
    let center = of(Slot::Center);
    let center_length = length(&center, gap);
    let lowest = if start_end > 0.0 {
        start_end + gap
    } else {
        0.0
    };
    let highest = if end_length > 0.0 {
        end_start - gap
    } else {
        width
    } - center_length;
    let centered = ((width - center_length) / 2.0).min(highest).max(lowest);
    pack(&center, centered, gap, top_height, &mut frames);
    let bottom = of(Slot::Bottom);
    let mut bottom_frames = Vec::new();
    pack(&bottom, 0.0, gap, bottom_height, &mut bottom_frames);
    frames.extend(bottom_frames.into_iter().map(|(index, mut frame)| {
        frame.y += top_height;
        (index, frame)
    }));
    for (index, mut frame) in frames {
        if rtl {
            frame.x = width - frame.x - frame.width;
        }
        placed_children::set_frame(builder, bar.parent, index, frame)?;
    }
    Ok(())
}

/// The length of `items` in a row, `gap` apart.
fn length(items: &[(usize, [f64; 2])], gap: f64) -> f64 {
    let sizes: f64 = items.iter().map(|(_, size)| size[0]).sum();
    sizes + gap * items.len().saturating_sub(1) as f64
}

/// Pack `items` in a row from `start`, centered on a band `height` tall. Returns the end.
fn pack(
    items: &[(usize, [f64; 2])],
    start: f64,
    gap: f64,
    height: f64,
    out: &mut Vec<(usize, Frame)>,
) -> f64 {
    let mut x = start;
    for (at, &(index, size)) in items.iter().enumerate() {
        if at > 0 {
            x += gap;
        }
        out.push((
            index,
            Frame {
                x,
                y: (height - size[1]) / 2.0,
                width: size[0],
                height: size[1],
            },
        ));
        x += size[0];
    }
    if items.is_empty() { start } else { x }
}
