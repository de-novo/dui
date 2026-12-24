//! The nearest query container of a box and the sizes its units refer to.

use super::{
    axis::ContainerAxis,
    sizing_proof::{
        container_axis_input_independent, container_dimension_proven,
        container_display_supports_size_containment, container_type_establishes,
        writing_mode_axis_unproven,
    },
};
use crate::{
    engine::{
        content_box::{layout_content_height, layout_content_width},
        font_size,
        output::LayoutError,
        tree_build::{builder::Builder, record::Record},
        zoom::positive_zoom,
    },
    style::{ContainerUnitBases, QueryContainerAxis, QueryContainers},
};
use std::collections::BTreeMap;

fn container_axis_basis(
    builder: &Builder<'_>,
    indices: &BTreeMap<u64, usize>,
    index: usize,
    axis: ContainerAxis,
) -> Result<Option<f64>, LayoutError> {
    let mut uncertain_container_type = false;
    let mut parent = builder.records[index].parent;
    while let Some(taffy) = parent {
        let Some(&parent_index) = indices.get(&u64::from(taffy)) else {
            break;
        };
        let candidate = &builder.records[parent_index];
        if container_type_establishes(candidate.container_type.as_deref(), axis) {
            return container_unit(builder, indices, parent_index, axis);
        }
        if candidate.container_type_unknown {
            uncertain_container_type = true;
        }
        parent = candidate.parent;
    }
    if uncertain_container_type || writing_mode_axis_unproven(builder, index) {
        Ok(None)
    } else {
        let outer = font_size::container_bases(builder.outer_containers, builder.env);
        Ok(match axis {
            ContainerAxis::Inline => outer.inline,
            ContainerAxis::Block => outer.block,
        })
    }
}

/// A hundredth of the content box of a query container, or `None` when its size is not
/// proven to be independent of its contents.
fn container_unit(
    builder: &Builder<'_>,
    indices: &BTreeMap<u64, usize>,
    index: usize,
    axis: ContainerAxis,
) -> Result<Option<f64>, LayoutError> {
    let candidate = &builder.records[index];
    if writing_mode_axis_unproven(builder, index)
        || !container_display_supports_size_containment(candidate.display.as_deref())
        || !container_dimension_proven(candidate, axis)
        || !container_axis_input_independent(builder, indices, index, axis, 0)
    {
        return Ok(None);
    }
    let layout = builder
        .tree
        .layout(candidate.taffy)
        .map_err(|error| LayoutError(error.to_string()))?;
    let content = match axis {
        ContainerAxis::Inline => layout_content_width(layout),
        ContainerAxis::Block => layout_content_height(layout),
    };
    // Container queries and container-query units use the unscaled CSS-pixel
    // size of the query container. The solver's content box is scaled, so
    // remove the container's own effective zoom before deriving one unit;
    // the consuming element's effective zoom is applied separately later.
    let unscaled_content = content / positive_zoom(candidate.effective_zoom);
    (unscaled_content.is_finite())
        .then_some(Some(unscaled_content / 100.0))
        .ok_or_else(|| LayoutError("non-finite query-container content box".to_owned()))
}

/// What a laid-out query container is for its descendants. `None` for other boxes and for
/// a container without a proven axis.
pub(in crate::engine) fn sized_container(
    builder: &Builder<'_>,
    indices: &BTreeMap<u64, usize>,
    index: usize,
) -> Option<QueryContainers> {
    let kind = builder.records[index].container_type.as_deref();
    let axis = |axis| {
        container_type_establishes(kind, axis)
            .then(|| container_unit(builder, indices, index, axis).ok().flatten())
            .flatten()
            .map_or(QueryContainerAxis::None, QueryContainerAxis::Sized)
    };
    let known = QueryContainers {
        inline: axis(ContainerAxis::Inline),
        block: axis(ContainerAxis::Block),
    };
    (known != QueryContainers::default()).then_some(known)
}

pub(in crate::engine) fn container_unit_bases(
    builder: &Builder<'_>,
    indices: &BTreeMap<u64, usize>,
    index: usize,
) -> Result<ContainerUnitBases, LayoutError> {
    Ok(ContainerUnitBases {
        inline: container_axis_basis(builder, indices, index, ContainerAxis::Inline)?,
        block: container_axis_basis(builder, indices, index, ContainerAxis::Block)?,
    })
}

pub(super) fn container_axis_type_unknown(
    records: &[Record],
    indices: &BTreeMap<u64, usize>,
    index: usize,
    axis: ContainerAxis,
) -> bool {
    let mut parent = records[index].parent;
    while let Some(taffy) = parent {
        let Some(&parent_index) = indices.get(&u64::from(taffy)) else {
            break;
        };
        let candidate = &records[parent_index];
        if container_type_establishes(candidate.container_type.as_deref(), axis) {
            return false;
        }
        if candidate.container_type_unknown {
            return true;
        }
        parent = candidate.parent;
    }
    false
}
