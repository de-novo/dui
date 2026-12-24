//! `flexShareRounding`: the shares of a flex container that growing children take are rounded
//! down to device pixels, and what is left over stays free at the end.
//!
//! Measured in Compose: `ShortNavigationBar` of 320dp with three items gives each 106dp at 1x
//! (golden `tab-bar.short-compose`), where a `Row` with weights hands out the last pixels too.

use super::{output::LayoutError, placed_children, tree_build::builder::Builder};
use taffy::{
    AvailableSpace, NodeId,
    prelude::{Dimension, Size},
    style::{FlexDirection, Position},
};

/// Round the shares in every container that asks for it.
pub(super) fn apply(
    builder: &mut Builder<'_>,
    root: NodeId,
    available: Size<AvailableSpace>,
) -> Result<(), LayoutError> {
    let containers: Vec<(NodeId, f64)> = builder
        .records
        .iter()
        .filter_map(|record| {
            let unit = builder.box_rules.get(&record.model_id)?.share_unit?;
            Some((record.taffy, unit))
        })
        .collect();
    for &(container, unit) in &containers {
        // The shares follow from the size of the container, which one around it may have changed.
        round_down(builder, container, unit)?;
        builder.compute_layout(root, available)?;
    }
    Ok(())
}

fn round_down(builder: &mut Builder<'_>, container: NodeId, unit: f64) -> Result<(), LayoutError> {
    let direction = builder.tree.style(container)?.flex_direction;
    let axis = match direction {
        FlexDirection::Row | FlexDirection::RowReverse => 0,
        FlexDirection::Column | FlexDirection::ColumnReverse => 1,
    };
    let children = builder.tree.children(container)?;
    for index in 0..builder.records.len() {
        let node = builder.records[index].taffy;
        if !children.contains(&node) {
            continue;
        }
        let mut style = builder.tree.style(node)?.clone();
        if style.flex_grow <= 0.0 || style.position == Position::Absolute {
            continue;
        }
        let share = placed_children::measured(builder, index)?[axis];
        (style.flex_grow, style.flex_shrink) = (0.0, 0.0);
        style.flex_basis = Dimension::auto();
        builder.tree.set_style(node, style)?;
        let mut sizes = [None, None];
        // The solver keeps sizes in single precision, so a whole share may be a hair under.
        sizes[axis] = Some((share / unit + 1e-3).floor() * unit);
        placed_children::set_size(builder, index, sizes)?;
    }
    Ok(())
}
