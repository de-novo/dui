//! Lays atomic inline boxes out again when their containing block gets its size.

use super::{
    height_basis::{
        AtomicOuterHeightBasis, atomic_containing_block_height_basis,
        atomic_root_has_percentage_height_input,
    },
    known::KnownLayouts,
    probe::{
        AtomicInlineProbeInput, AtomicLayout, apply_resolved_atomic_child_heights,
        inline_atomic_subtree_probe, refresh_atomic_container_token,
    },
};
use crate::{
    engine::{
        atomic_baseline,
        container_units::length_evidence::container_property_name,
        element_style::compute_element_style,
        inline::{
            item_bounds::inline_item_inside_laid_out_subtree,
            items::{InlineItem, InlineSubtree, InlineToken},
        },
        output::LayoutError,
        reasons::push_unresolved_once,
        tree_build::{builder::Builder, record::Record},
    },
    measure::TextMeasurer,
    style::{ComputedStyle, LayoutEnvironment},
};
use dui_core::source_model as sm;
use std::collections::{BTreeMap, BTreeSet};
use taffy::{AvailableSpace, NodeId, prelude::Size};

/// An atomic inline box to lay out again.
struct Job {
    record_index: usize,
    item_index: usize,
    element: sm::Element,
    computed: ComputedStyle,
    inherited: ComputedStyle,
    env: LayoutEnvironment,
    display: String,
    width_basis: f64,
    fallback_width: Option<f64>,
}

type Outcome = Result<AtomicLayout, LayoutError>;

fn holds_item(token: &InlineToken, item_index: usize) -> bool {
    token
        .segments
        .iter()
        .any(|segment| segment.item == Some(item_index))
}

impl Job {
    /// The job of an item that has a layout of its own. `width_basis` is the width its
    /// percentages resolve against.
    fn of(
        record: &Record,
        (record_index, item_index): (usize, usize),
        subtree: &InlineSubtree,
        width_basis: f64,
    ) -> Self {
        let mut element = subtree.element.clone();
        apply_resolved_atomic_child_heights(&mut element, &record.inline_items);
        let fallback_width = record
            .inline_tokens
            .iter()
            .find(|token| holds_item(token, item_index))
            .map(|token| token.width.max(0.0));
        Self {
            record_index,
            item_index,
            computed: compute_element_style(&element, &subtree.inherited, subtree.env),
            element,
            inherited: subtree.inherited.clone(),
            env: subtree.env,
            display: record.inline_items[item_index].display.clone(),
            width_basis,
            fallback_width,
        }
    }

    fn layout(
        &self,
        height_basis: AtomicOuterHeightBasis,
        measurer: &mut dyn TextMeasurer,
        known: &KnownLayouts,
    ) -> Outcome {
        inline_atomic_subtree_probe(
            AtomicInlineProbeInput {
                element: &self.element,
                style: &self.computed,
                inherited: &self.inherited,
                env: self.env,
                display: &self.display,
            },
            Some(self.width_basis),
            self.fallback_width,
            height_basis,
            measurer,
            known,
        )
    }
}

/// The items of a record whose contents have a layout of their own that no other item holds.
fn laid_out_items(record: &Record) -> impl Iterator<Item = (usize, &InlineItem, &InlineSubtree)> {
    let items = &record.inline_items;
    items.iter().enumerate().filter_map(|(index, item)| {
        let subtree = item.subtree.as_ref()?;
        (subtree.root.is_some() && !inline_item_inside_laid_out_subtree(items, index))
            .then_some((index, item, subtree))
    })
}

/// Gives an item and its token the size of its new layout. Returns the new tokens of the
/// record.
fn keep_layout(record: &mut Record, job: &Job, layout: AtomicLayout) -> Option<Vec<InlineToken>> {
    let AtomicLayout {
        root: root_box,
        facts,
        transforms,
        widths: _,
    } = layout;
    let item = record.inline_items.get_mut(job.item_index)?;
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
    if let Some(token) = record
        .inline_tokens
        .iter_mut()
        .find(|token| holds_item(token, job.item_index))
    {
        refresh_atomic_container_token(token, item, job.item_index);
    }
    Some(record.inline_tokens.clone())
}

/// The nodes of the solver that a replay is for.
type Part = BTreeSet<u64>;

/// The boxes whose containing block is not as wide as in their layout.
fn width_jobs(builder: &Builder<'_>, part: Option<&Part>) -> Result<Vec<Job>, LayoutError> {
    let mut jobs = Vec::new();
    for (record_index, record) in builder.records.iter().enumerate() {
        let left_out = part.is_some_and(|part| !part.contains(&u64::from(record.taffy)));
        if left_out || laid_out_items(record).next().is_none() {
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
        for (item_index, _, subtree) in laid_out_items(record) {
            if (subtree.width_basis - content_width).abs() > 0.01 {
                let place = (record_index, item_index);
                jobs.push(Job::of(record, place, subtree, content_width));
            }
        }
    }
    Ok(jobs)
}

fn keep_width_layout(
    builder: &mut Builder<'_>,
    job: &Job,
    outcome: Outcome,
) -> Result<(), LayoutError> {
    let record = &mut builder.records[job.record_index];
    let Ok(outcome) = outcome else {
        if let Some(item) = record.inline_items.get_mut(job.item_index) {
            push_unresolved_once(
                &mut item.unresolved,
                "inline atomic contents: nested layout is not proven",
            );
            if let Some(subtree) = item.subtree.as_mut() {
                subtree.width_basis = job.width_basis;
            }
        }
        return Ok(());
    };
    let Some(tokens) = keep_layout(record, job, outcome) else {
        return Ok(());
    };
    if let Some(context) = builder.tree.get_node_context_mut(record.taffy) {
        context.inline_tokens = tokens;
    }
    builder
        .tree
        .mark_dirty(record.taffy)
        .map_err(|error| LayoutError(error.to_string()))
}

/// Replays the contexts of `part`, or all of them, until the widths stay. Whether they do.
fn replay(
    builder: &mut Builder<'_>,
    root: NodeId,
    available: Size<AvailableSpace>,
    part: Option<&Part>,
) -> Result<bool, LayoutError> {
    for _pass in 0..6 {
        let jobs = width_jobs(builder, part)?;
        if jobs.is_empty() {
            return Ok(true);
        }
        let mut results = Vec::new();
        for job in jobs {
            let outcome = job.layout(
                AtomicOuterHeightBasis::Unproven,
                &mut *builder.measurer,
                builder.known,
            );
            results.push((job, outcome));
        }
        for (job, outcome) in results {
            keep_width_layout(builder, &job, outcome)?;
        }
        builder.compute_layout(root, available)?;
    }
    Ok(false)
}

/// Replays the contexts inside tables. The rows take their heights from the cells, and a cell
/// has its height only when the boxes on its lines have the width of its column.
pub(in crate::engine) fn replay_inside_tables(
    builder: &mut Builder<'_>,
    root: NodeId,
    available: Size<AvailableSpace>,
) -> Result<(), LayoutError> {
    let mut part = Part::new();
    let mut open: Vec<NodeId> = builder
        .table_grids
        .iter()
        .map(|table| table.node())
        .collect();
    while let Some(node) = open.pop() {
        if part.insert(u64::from(node)) {
            open.extend(builder.tree.children(node)?);
        }
    }
    // The replay of the whole tree reports what does not converge.
    replay(builder, root, available, Some(&part)).map(|_| ())
}

/// Atomic inline containers are measured before the parent line's containing
/// width is known. Replay their independent formatting context with the used
/// inline containing width, then measure the parent line again. This is the
/// same shrink-to-fit/percentage basis CSS gives the atomic box; viewport units
/// still come from the original layout environment.
pub(in crate::engine) fn replay_inline_atomic_contexts(
    builder: &mut Builder<'_>,
    root: NodeId,
    available: Size<AvailableSpace>,
) -> Result<(), LayoutError> {
    if replay(builder, root, available, None)? {
        return Ok(());
    }
    for record in &mut builder.records {
        for item in &mut record.inline_items {
            if item
                .subtree
                .as_ref()
                .is_some_and(|subtree| subtree.root.is_some())
            {
                push_unresolved_once(
                    &mut item.unresolved,
                    "inline atomic contents: containing-width replay did not converge",
                );
            }
        }
    }
    Ok(())
}

/// The boxes of a record with a percentage height.
fn percentage_height_jobs(record: &Record, record_index: usize) -> Vec<Job> {
    laid_out_items(record)
        .filter(|(_, item, _)| !matches!(item.position.as_deref(), Some("absolute" | "fixed")))
        .map(|(item_index, _, subtree)| {
            let place = (record_index, item_index);
            Job::of(record, place, subtree, subtree.width_basis)
        })
        .filter(|job| atomic_root_has_percentage_height_input(&job.computed))
        .collect()
}

/// Resolve percentage heights of atomic inline roots after flex/grid negotiation.
/// This deliberately does not run another outer sizing pass: the established
/// stretched, flexed or grid-area size is the input to the required content
/// relayout, not a result that may be recomputed circularly from that relayout.
pub(in crate::engine) fn resolve_inline_atomic_percentage_heights(
    builder: &mut Builder<'_>,
) -> Result<(), LayoutError> {
    let indices: BTreeMap<_, _> = builder
        .records
        .iter()
        .enumerate()
        .map(|(index, record)| (u64::from(record.taffy), index))
        .collect();
    let mut jobs = Vec::new();
    for (record_index, record) in builder.records.iter().enumerate() {
        let candidates = percentage_height_jobs(record, record_index);
        if candidates.is_empty() {
            continue;
        }
        let height_basis =
            atomic_containing_block_height_basis(builder, &indices, record_index, 0)?;
        if height_basis != AtomicOuterHeightBasis::Unproven {
            jobs.extend(candidates.into_iter().map(|job| (job, height_basis)));
        }
    }
    for (job, height_basis) in jobs {
        let Ok(outcome) = job.layout(height_basis, &mut *builder.measurer, builder.known) else {
            continue;
        };
        let record = &mut builder.records[job.record_index];
        let Some(tokens) = keep_layout(record, &job, outcome) else {
            continue;
        };
        for property in [
            sm::StyleProperty::Height,
            sm::StyleProperty::MinHeight,
            sm::StyleProperty::MaxHeight,
        ] {
            let reason = format!(
                "{}: atomic inline percentage height basis is not proven",
                container_property_name(property)
            );
            record.inline_items[job.item_index]
                .unresolved
                .retain(|entry| entry != &reason);
        }
        if let Some(context) = builder.tree.get_node_context_mut(record.taffy) {
            context.inline_tokens = tokens;
        }
    }
    Ok(())
}
