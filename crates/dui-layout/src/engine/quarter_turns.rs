//! `layoutQuarterTurns`: a box turned by quarter turns that its parent sees, as Flutter
//! `RotatedBox` does: it "applies its rotation prior to layout, which means the entire rotated
//! box consumes only as much space as required by the rotated child"
//! (api.flutter.dev/flutter/widgets/RotatedBox-class.html).
//!
//! The box is laid out upright and drawn turned around its center. An odd number of turns
//! swaps the room it takes: margins of half the difference of its sides make the room as wide
//! as the box is high and as high as it is wide, with the same center.

use super::{output::LayoutError, placed_children, tree_build::builder::Builder};
use crate::style::ComputedStyle;
use dui_core::source_model as sm;
use std::collections::BTreeMap;
use taffy::{
    AvailableSpace, NodeId,
    prelude::{AlignSelf, Dimension, LengthPercentageAuto, Size, Style},
    style::{ExpandedDimension, ExpandedLengthPercentageAuto},
};

/// The quarter turns of a box, from 0 to 3.
pub(super) fn of(values: &BTreeMap<sm::StyleProperty, sm::StyleValue>) -> u8 {
    match values.get(&sm::StyleProperty::LayoutQuarterTurns) {
        Some(sm::StyleValue::Number { value }) if value.is_finite() => value.rem_euclid(4.0) as u8,
        Some(_) | None => 0,
    }
}

/// Turns the drawn box after its own transform, around its center.
pub(super) fn turn_drawing(style: &mut ComputedStyle) {
    let turns = of(&style.values);
    if turns == 0 {
        return;
    }
    let mut operations = match style.values.remove(&sm::StyleProperty::Transform) {
        Some(sm::StyleValue::Transforms { operations }) => operations,
        Some(_) | None => Vec::new(),
    };
    operations.push(sm::TransformOperation::Rotate(sm::RotateOperation {
        rotate: sm::RotateDegrees {
            degrees: f64::from(turns) * 90.0,
        },
    }));
    style.values.insert(
        sm::StyleProperty::Transform,
        sm::StyleValue::Transforms { operations },
    );
}

/// A box on its side has the size of its content where it declares none: its parent offers it
/// a width where it needs a height.
pub(super) fn free_size(turns: u8, solver: &mut Style) {
    if turns.is_multiple_of(2) {
        return;
    }
    if solver.size.width.is_auto() {
        solver.size.width = Dimension::max_content();
    }
    if solver.size.height.is_auto() {
        solver.align_self.get_or_insert(AlignSelf::START);
    }
}

/// Swap the room of every box on its side, inner boxes first.
pub(super) fn apply(
    builder: &mut Builder<'_>,
    root: NodeId,
    available: Size<AvailableSpace>,
) -> Result<(), LayoutError> {
    // A box comes after the box that holds it, so the reverse order has inner boxes first.
    for index in (0..builder.records.len()).rev() {
        let rules = builder.box_rules.get(&builder.records[index].model_id);
        if rules.is_none_or(|rules| rules.turns.is_multiple_of(2)) {
            continue;
        }
        fit_height(builder, index, root, available)?;
        let [width, height] = placed_children::measured(builder, index)?;
        let across = ((height - width) / 2.0) as f32;
        let node = builder.records[index].taffy;
        let mut style = builder.tree.style(node)?.clone();
        for (margin, by) in [
            (&mut style.margin.left, across),
            (&mut style.margin.right, across),
            (&mut style.margin.top, -across),
            (&mut style.margin.bottom, -across),
        ] {
            // An automatic margin still shares out the free room.
            if let ExpandedLengthPercentageAuto::Length(own) = margin.expand() {
                *margin = LengthPercentageAuto::length(own + by);
            }
        }
        builder.tree.set_style(node, style)?;
        builder.compute_layout(root, available)?;
    }
    Ok(())
}

/// Breaks the lines of a box on its side that are longer than its parent is high, when the
/// parent declares its height.
fn fit_height(
    builder: &mut Builder<'_>,
    index: usize,
    root: NodeId,
    available: Size<AvailableSpace>,
) -> Result<(), LayoutError> {
    let own = builder.tree.style(builder.records[index].taffy)?.size.width;
    let holder = builder.records[index].parent;
    let holder = builder
        .records
        .iter()
        .position(|record| Some(record.taffy) == holder);
    let Some(holder) = holder.filter(|_| own == Dimension::max_content()) else {
        return Ok(());
    };
    let declared = builder.tree.style(builder.records[holder].taffy)?.size;
    if !matches!(declared.height.expand(), ExpandedDimension::Length(_)) {
        return Ok(());
    }
    let [_, room] = placed_children::content_box(builder, holder)?;
    let [width, _] = placed_children::measured(builder, index)?;
    if width > room {
        placed_children::set_size(builder, index, [Some(room), None])?;
        builder.compute_layout(root, available)?;
    }
    Ok(())
}
