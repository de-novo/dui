//! Lays atomic inline boxes out again when their containing block gets its size.

use super::{
    height_basis::{
        AtomicOuterHeightBasis, atomic_containing_block_height_basis,
        atomic_root_has_percentage_height_input,
    },
    probe::{
        AtomicInlineProbeInput, apply_resolved_atomic_child_heights, inline_atomic_subtree_probe,
        refresh_atomic_container_token,
    },
};
use crate::{
    engine::{
        atomic_baseline, container_units::length_evidence::container_property_name,
        element_style::compute_element_style,
        inline::item_bounds::inline_item_inside_laid_out_subtree, output::LayoutError,
        tree_build::builder::Builder,
    },
    style::{ComputedStyle, LayoutEnvironment},
};
use dui_core::source_model as sm;
use std::collections::BTreeMap;
use taffy::{AvailableSpace, NodeId, prelude::Size};

// Atomic inline containers are measured before the parent line's containing
// width is known. Replay their independent formatting context with the used
// inline containing width, then measure the parent line again. This is the
// same shrink-to-fit/percentage basis CSS gives the atomic box; viewport units
// still come from the original layout environment.
pub(in crate::engine) fn replay_inline_atomic_contexts(
    builder: &mut Builder<'_>,
    root: NodeId,
    available: Size<AvailableSpace>,
) -> Result<(), LayoutError> {
    struct Job {
        record_index: usize,
        item_index: usize,
        element: sm::Element,
        inherited: ComputedStyle,
        env: LayoutEnvironment,
        display: String,
        width_basis: f64,
        fallback_width: Option<f64>,
    }

    let mut converged = false;
    for _pass in 0..6 {
        let mut jobs = Vec::new();
        for (record_index, record) in builder.records.iter().enumerate() {
            if !record.inline_items.iter().enumerate().any(|(index, item)| {
                item.subtree
                    .as_ref()
                    .is_some_and(|subtree| subtree.root.is_some())
                    && !inline_item_inside_laid_out_subtree(&record.inline_items, index)
            }) {
                continue;
            }
            let layout = builder
                .tree
                .layout(record.taffy)
                .map_err(|error| LayoutError(error.to_string()))?;
            let content_width = (f64::from(layout.size.width)
                - f64::from(layout.border.left)
                - f64::from(layout.border.right)
                - f64::from(layout.padding.left)
                - f64::from(layout.padding.right))
            .max(0.0);
            for (item_index, item) in record.inline_items.iter().enumerate() {
                if inline_item_inside_laid_out_subtree(&record.inline_items, item_index) {
                    continue;
                }
                let Some(subtree) = item.subtree.as_ref() else {
                    continue;
                };
                if subtree.root.is_none() || (subtree.width_basis - content_width).abs() <= 0.01 {
                    continue;
                }
                let mut element = subtree.element.clone();
                apply_resolved_atomic_child_heights(&mut element, &record.inline_items);
                let fallback_width = record
                    .inline_tokens
                    .iter()
                    .find(|token| {
                        token
                            .segments
                            .iter()
                            .any(|segment| segment.item == Some(item_index))
                    })
                    .map(|token| token.width.max(0.0));
                jobs.push(Job {
                    record_index,
                    item_index,
                    element,
                    inherited: subtree.inherited.clone(),
                    env: subtree.env,
                    display: item.display.clone(),
                    width_basis: content_width,
                    fallback_width,
                });
            }
        }
        if jobs.is_empty() {
            converged = true;
            break;
        }

        let mut results = Vec::new();
        for job in jobs {
            let computed = compute_element_style(&job.element, &job.inherited, job.env);
            let outcome = inline_atomic_subtree_probe(
                AtomicInlineProbeInput {
                    element: &job.element,
                    style: &computed,
                    inherited: &job.inherited,
                    env: job.env,
                    display: &job.display,
                },
                Some(job.width_basis),
                job.fallback_width,
                AtomicOuterHeightBasis::Unproven,
                &mut *builder.measurer,
            );
            results.push((job, outcome));
        }

        for (job, outcome) in results {
            match outcome {
                Ok((root_box, facts, transforms)) => {
                    let record = &mut builder.records[job.record_index];
                    let Some(item) = record.inline_items.get_mut(job.item_index) else {
                        continue;
                    };
                    if root_box.width.is_finite() {
                        item.border_box_width = Some(root_box.width);
                    }
                    if root_box.height.is_finite() {
                        item.border_box_height = Some(root_box.height);
                    }
                    if let Some(subtree) = item.subtree.as_mut() {
                        subtree.width_basis = job.width_basis;
                        subtree.root = Some(Box::new(root_box));
                        subtree.facts = facts;
                        subtree.transforms = transforms;
                    }
                    atomic_baseline::apply(item);
                    let item = item.clone();
                    let tokens = {
                        if let Some(token) = record.inline_tokens.iter_mut().find(|token| {
                            token
                                .segments
                                .iter()
                                .any(|segment| segment.item == Some(job.item_index))
                        }) {
                            refresh_atomic_container_token(token, &item, job.item_index);
                        }
                        record.inline_tokens.clone()
                    };
                    if let Some(context) = builder.tree.get_node_context_mut(record.taffy) {
                        context.inline_tokens = tokens;
                    }
                    builder
                        .tree
                        .mark_dirty(record.taffy)
                        .map_err(|error| LayoutError(error.to_string()))?;
                }
                Err(_) => {
                    let record = &mut builder.records[job.record_index];
                    if let Some(item) = record.inline_items.get_mut(job.item_index) {
                        let reason =
                            "inline atomic contents: nested layout is not proven".to_owned();
                        if !item.unresolved.contains(&reason) {
                            item.unresolved.push(reason);
                        }
                        if let Some(subtree) = item.subtree.as_mut() {
                            subtree.width_basis = job.width_basis;
                        }
                    }
                }
            }
        }
        builder.compute_layout(root, available)?;
    }

    if !converged {
        let reason = "inline atomic contents: containing-width replay did not converge".to_owned();
        for record in &mut builder.records {
            for item in &mut record.inline_items {
                if item
                    .subtree
                    .as_ref()
                    .is_some_and(|subtree| subtree.root.is_some())
                    && !item.unresolved.contains(&reason)
                {
                    item.unresolved.push(reason.clone());
                }
            }
        }
    }
    Ok(())
}

/// Resolve percentage heights of atomic inline roots after flex/grid negotiation.
/// This deliberately does not run another outer sizing pass: the established
/// stretched, flexed or grid-area size is the input to the required content
/// relayout, not a result that may be recomputed circularly from that relayout.
pub(in crate::engine) fn resolve_inline_atomic_percentage_heights(
    builder: &mut Builder<'_>,
) -> Result<(), LayoutError> {
    struct Job {
        record_index: usize,
        item_index: usize,
        element: sm::Element,
        computed: ComputedStyle,
        inherited: ComputedStyle,
        env: LayoutEnvironment,
        display: String,
        width_basis: f64,
        height_basis: AtomicOuterHeightBasis,
        fallback_width: Option<f64>,
    }

    let indices: BTreeMap<_, _> = builder
        .records
        .iter()
        .enumerate()
        .map(|(index, record)| (u64::from(record.taffy), index))
        .collect();
    let mut jobs = Vec::new();
    for record_index in 0..builder.records.len() {
        let record = &builder.records[record_index];
        let mut candidates = Vec::new();
        for (item_index, item) in record.inline_items.iter().enumerate() {
            if inline_item_inside_laid_out_subtree(&record.inline_items, item_index)
                || matches!(item.position.as_deref(), Some("absolute" | "fixed"))
            {
                continue;
            }
            let Some(subtree) = item.subtree.as_ref() else {
                continue;
            };
            if subtree.root.is_none() {
                continue;
            }
            let mut element = subtree.element.clone();
            apply_resolved_atomic_child_heights(&mut element, &record.inline_items);
            let computed = compute_element_style(&element, &subtree.inherited, subtree.env);
            if !atomic_root_has_percentage_height_input(&computed) {
                continue;
            }
            let fallback_width = record
                .inline_tokens
                .iter()
                .find(|token| {
                    token
                        .segments
                        .iter()
                        .any(|segment| segment.item == Some(item_index))
                })
                .map(|token| token.width.max(0.0));
            candidates.push(Job {
                record_index,
                item_index,
                element,
                computed,
                inherited: subtree.inherited.clone(),
                env: subtree.env,
                display: item.display.clone(),
                width_basis: subtree.width_basis,
                height_basis: AtomicOuterHeightBasis::Unproven,
                fallback_width,
            });
        }
        if candidates.is_empty() {
            continue;
        }
        let height_basis =
            atomic_containing_block_height_basis(builder, &indices, record_index, 0)?;
        if height_basis == AtomicOuterHeightBasis::Unproven {
            continue;
        }
        for mut job in candidates {
            job.height_basis = height_basis;
            jobs.push(job);
        }
    }

    for job in jobs {
        let outcome = inline_atomic_subtree_probe(
            AtomicInlineProbeInput {
                element: &job.element,
                style: &job.computed,
                inherited: &job.inherited,
                env: job.env,
                display: &job.display,
            },
            Some(job.width_basis),
            job.fallback_width,
            job.height_basis,
            &mut *builder.measurer,
        );
        let Ok((root_box, facts, transforms)) = outcome else {
            continue;
        };
        let record = &mut builder.records[job.record_index];
        let Some(item) = record.inline_items.get_mut(job.item_index) else {
            continue;
        };
        if root_box.width.is_finite() {
            item.border_box_width = Some(root_box.width);
        }
        if root_box.height.is_finite() {
            item.border_box_height = Some(root_box.height);
        }
        for property in [
            sm::StyleProperty::Height,
            sm::StyleProperty::MinHeight,
            sm::StyleProperty::MaxHeight,
        ] {
            let reason = format!(
                "{}: atomic inline percentage height basis is not proven",
                container_property_name(property)
            );
            item.unresolved.retain(|entry| entry != &reason);
        }
        if let Some(subtree) = item.subtree.as_mut() {
            subtree.root = Some(Box::new(root_box));
            subtree.facts = facts;
            subtree.transforms = transforms;
        }
        atomic_baseline::apply(item);
        let item = item.clone();
        let tokens = {
            if let Some(token) = record.inline_tokens.iter_mut().find(|token| {
                token
                    .segments
                    .iter()
                    .any(|segment| segment.item == Some(job.item_index))
            }) {
                refresh_atomic_container_token(token, &item, job.item_index);
            }
            record.inline_tokens.clone()
        };
        if let Some(context) = builder.tree.get_node_context_mut(record.taffy) {
            context.inline_tokens = tokens;
        }
    }
    Ok(())
}
