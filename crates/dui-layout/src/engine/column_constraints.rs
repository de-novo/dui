//! Narrows the contents of multi-column boxes to their columns and balances the heights.

use super::{
    box_tree::{absolute_root_box, find_box},
    content_box::layout_content_width,
    multicol,
    multicol::multicol_column_count_width,
    output::{BoxNode, LayoutError},
    reasons::push_unresolved_once,
    tree_build::{
        builder::Builder,
        record::{Record, record_unresolved},
    },
};
use taffy::{NodeId, prelude::Dimension};

fn multicol_child_support_reason(child: &Record) -> Option<String> {
    if child.column_count.is_some() || child.column_width.is_some() {
        return Some("multicol unresolved: nested multi-column layout".to_owned());
    }
    if child.float.is_some() || child.positioned {
        return Some(
            "multicol unresolved: only static in-flow non-floating children are proven".to_owned(),
        );
    }
    if child.width_auto.is_none() {
        return Some("multicol unresolved: child inline size is unknown".to_owned());
    }
    // What is inside the child is checked on its laid-out boxes (`multicol::plan`).
    None
}

fn multicol_support_reason(
    builder: &Builder<'_>,
    container: &Record,
    children: &[Record],
) -> Option<String> {
    if children.is_empty() && container.inline_tokens.is_empty() {
        return None;
    }
    if matches!(
        container.display.as_deref(),
        Some("flex" | "inline-flex" | "grid" | "inline-grid" | "inline" | "contents" | "none")
    ) {
        return Some("multicol unresolved: container is not a proven block container".to_owned());
    }
    if container.width_auto.is_none() || container.height_auto.is_none() {
        return Some("multicol unresolved: container size is unknown".to_owned());
    }
    // A float or a positioned box of definite width is not shrink-to-fit: its columns are
    // as wide as in flow.
    if (container.float.is_some() || container.positioned) && container.width_auto != Some(false) {
        return Some("multicol unresolved: shrink-to-fit containers are not proven".to_owned());
    }
    for child in children {
        if let Some(reason) = multicol_child_support_reason(child) {
            return Some(reason);
        }
        if let Ok(layout) = builder.tree.layout(child.taffy)
            && (layout.margin.top < 0.0 || layout.margin.bottom < 0.0)
        {
            return Some(
                "multicol unresolved: negative vertical child margins are not proven".to_owned(),
            );
        }
    }
    None
}

fn multicol_children(builder: &Builder<'_>, container: NodeId) -> Vec<Record> {
    builder
        .records
        .iter()
        .filter(|record| record.parent == Some(container))
        .cloned()
        .collect()
}

fn multicol_layout_input(
    builder: &Builder<'_>,
    container: &Record,
) -> Option<(usize, f64, f64, Vec<Record>)> {
    let layout = builder.tree.layout(container.taffy).ok()?;
    let gap = container.column_gap.unwrap_or(16.0).max(0.0);
    let (count, width) = multicol_column_count_width(
        layout_content_width(layout),
        container.column_count,
        container.column_width,
        gap,
    )?;
    let children = multicol_children(builder, container.taffy);
    Some((count, width, gap, children))
}

pub(super) fn constrain_multicol_widths(builder: &mut Builder<'_>) -> Result<bool, LayoutError> {
    let containers: Vec<NodeId> = builder
        .records
        .iter()
        .filter(|record| record.column_count.is_some() || record.column_width.is_some())
        .map(|record| record.taffy)
        .collect();
    let mut changed = false;
    for container_id in containers {
        let Some(container_index) = builder
            .records
            .iter()
            .position(|record| record.taffy == container_id)
        else {
            continue;
        };
        let container = builder.records[container_index].clone();
        let Some((column_count, column_width, _gap, children)) =
            multicol_layout_input(builder, &container)
        else {
            continue;
        };
        if column_count <= 1 || (children.is_empty() && container.inline_tokens.is_empty()) {
            continue;
        }
        if !container.inline_tokens.is_empty() {
            // The container's own lines are laid out in one column of the column width.
            builder.records[container_index].fragmentation.line_width = Some(column_width);
        }
        if let Some(reason) = multicol_support_reason(builder, &container, &children) {
            record_unresolved(&mut builder.records[container_index], &reason);
            for child in children {
                if let Some(index) = builder
                    .records
                    .iter()
                    .position(|record| record.taffy == child.taffy)
                {
                    let child_reason =
                        multicol_child_support_reason(&child).unwrap_or_else(|| reason.clone());
                    record_unresolved(&mut builder.records[index], &child_reason);
                }
            }
            continue;
        }
        for child in children {
            if child.column_span.as_deref() == Some("all") {
                // A spanner is as wide as the container.
                continue;
            }
            let Some(width_auto) = child.width_auto else {
                if let Some(index) = builder
                    .records
                    .iter()
                    .position(|record| record.taffy == child.taffy)
                {
                    record_unresolved(
                        &mut builder.records[index],
                        "multicol unresolved: child inline size is unknown",
                    );
                }
                continue;
            };
            let mut style = builder
                .tree
                .style(child.taffy)
                .cloned()
                .map_err(|error| LayoutError(error.to_string()))?;
            let before = style.clone();
            if let Err(reason) = multicol::fit_child_to_column(
                &mut style,
                column_width as f32,
                width_auto,
                child.border_box,
            ) {
                if let Some(index) = builder
                    .records
                    .iter()
                    .position(|record| record.taffy == child.taffy)
                {
                    record_unresolved(&mut builder.records[index], &reason);
                }
                continue;
            }
            if style != before {
                builder
                    .tree
                    .set_style(child.taffy, style)
                    .map_err(|error| LayoutError(error.to_string()))?;
                changed = true;
            }
        }
    }
    Ok(changed)
}

pub(super) fn constrain_multicol_heights(
    builder: &mut Builder<'_>,
    root: NodeId,
) -> Result<bool, LayoutError> {
    let containers: Vec<NodeId> = builder
        .records
        .iter()
        .filter(|record| record.column_count.is_some() || record.column_width.is_some())
        .map(|record| record.taffy)
        .collect();
    if containers.is_empty() {
        return Ok(false);
    }
    let preliminary = absolute_root_box(builder, root)?;
    let facts = multicol::node_facts(builder);
    let mut changed = false;
    for container_id in containers {
        let Some(container_index) = builder
            .records
            .iter()
            .position(|record| record.taffy == container_id)
        else {
            continue;
        };
        let container = builder.records[container_index].clone();
        let Some((column_count, _column_width, _gap, children)) =
            multicol_layout_input(builder, &container)
        else {
            continue;
        };
        if column_count <= 1 || (children.is_empty() && container.inline_tokens.is_empty()) {
            continue;
        }
        if multicol_support_reason(builder, &container, &children).is_some() {
            continue;
        }
        let Some(node) = find_box(&preliminary, &container.model_id) else {
            continue;
        };
        let plan = match multicol::layout_container(node, &facts) {
            None => continue,
            Some(Ok(plan)) => plan,
            Some(Err(reason)) => {
                record_unresolved(&mut builder.records[container_index], &reason);
                continue;
            }
        };
        if container.height_auto != Some(true) {
            continue;
        }
        let Ok(container_layout) = builder.tree.layout(container.taffy) else {
            continue;
        };
        let vertical_extras = if container.border_box {
            f64::from(container_layout.padding.top)
                + f64::from(container_layout.padding.bottom)
                + f64::from(container_layout.border.top)
                + f64::from(container_layout.border.bottom)
        } else {
            0.0
        };
        let css_height = plan.height + vertical_extras;
        let mut style = builder
            .tree
            .style(container.taffy)
            .cloned()
            .map_err(|error| LayoutError(error.to_string()))?;
        let next = Dimension::length(css_height as f32);
        if style.size.height != next {
            style.size.height = next;
            builder
                .tree
                .set_style(container.taffy, style)
                .map_err(|error| LayoutError(error.to_string()))?;
            changed = true;
        }
    }
    Ok(changed)
}

/// Move the content of multi-column containers into their columns ([`multicol`]).
pub(super) fn apply_multicol_postprocess(node: &mut BoxNode, facts: &multicol::Facts) {
    for child in &mut node.children {
        apply_multicol_postprocess(child, facts);
    }
    if node
        .unresolved
        .iter()
        .any(|entry| entry.contains("multicol unresolved"))
    {
        return;
    }
    match multicol::layout_container(node, facts) {
        None => {}
        Some(Ok(plan)) => multicol::apply(node, &plan),
        Some(Err(reason)) => push_unresolved_once(&mut node.unresolved, &reason),
    }
}
