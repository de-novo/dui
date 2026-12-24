//! `widthStep` and `heightStep`: a box as large as its content, rounded up to a multiple of a
//! step, as Flutter `IntrinsicWidth` sizes its child: "the child's width will be snapped to a
//! multiple of the stepWidth" (api.flutter.dev/flutter/widgets/IntrinsicWidth-class.html).
//!
//! The width is rounded first, because the height follows from it. A size the box declares
//! stays.

use super::{output::LayoutError, placed_children, tree_build::builder::Builder};
use taffy::{AvailableSpace, NodeId, prelude::Size, style::ExpandedDimension};

/// Round the sizes of every box with a step.
pub(super) fn apply(
    builder: &mut Builder<'_>,
    root: NodeId,
    available: Size<AvailableSpace>,
) -> Result<(), LayoutError> {
    for axis in 0..2 {
        let stepped: Vec<(usize, f64)> = builder
            .records
            .iter()
            .enumerate()
            .filter_map(|(index, record)| {
                let step = builder.box_rules.get(&record.model_id)?.steps[axis];
                (step > 0.0).then_some((index, step))
            })
            .collect();
        for &(index, step) in &stepped {
            round_up(builder, index, axis, step)?;
        }
        if !stepped.is_empty() {
            builder.compute_layout(root, available)?;
        }
    }
    Ok(())
}

fn round_up(
    builder: &mut Builder<'_>,
    index: usize,
    axis: usize,
    step: f64,
) -> Result<(), LayoutError> {
    let style = builder.tree.style(builder.records[index].taffy)?;
    let declared = [style.size.width, style.size.height][axis];
    if matches!(declared.expand(), ExpandedDimension::Length(_)) {
        return Ok(());
    }
    let size = placed_children::measured(builder, index)?[axis];
    // The solver keeps sizes in single precision, so a whole multiple may be a hair over.
    let steps = (size / step - 1e-4).ceil().max(0.0);
    let mut sizes = [None, None];
    sizes[axis] = Some(steps * step);
    placed_children::set_size(builder, index, sizes)
}
