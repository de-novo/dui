//! The placements that move or mark boxes of the laid-out tree: boxes grown into the safe
//! area, popover arrows, pixel-snapped boxes, wheel and lens placement, and repeated copies.
//! Each one is owned by its own module; this one only runs them in order.

use super::{BoxNode, output::Size2, safe_area, tree_build::builder::Builder};
use dui_core::source_model as sm;
use std::collections::BTreeMap;

/// Runs the placements on the laid-out tree; the safe area applies only to the outermost
/// layout, whose viewport is the screen.
pub(super) fn apply(
    builder: &Builder<'_>,
    root_box: &mut BoxNode,
    model: &sm::SourceModel,
    viewport: Size2,
    outermost: bool,
) {
    if outermost {
        safe_area::apply(
            root_box,
            &builder.safe_area_ignores,
            model
                .environment
                .as_ref()
                .and_then(|environment| environment.safe_area)
                .unwrap_or_default(),
            viewport,
        );
    }
    let anchors: BTreeMap<String, String> = builder
        .records
        .iter()
        .filter_map(|record| Some((record.model_id.clone(), record.placement_anchor.clone()?)))
        .collect();
    crate::popover_arrow::apply(
        root_box,
        &crate::popover_arrow::Arrows {
            wanted: &builder.popover_arrows,
            anchors: &anchors,
        },
    );
    crate::pixel_snapping::mark(root_box, &builder.pixel_snapping);
    crate::wheel::apply(root_box, &builder.wheels);
    crate::repeated_copies::apply(root_box, &builder.replicators);
}
