//! Lays out positioned boxes whose containing block is inside inline content.

use super::{
    atomic_inline::probe::{inline_subtree_input, inline_subtree_model, specified_px},
    inline::{
        block_layout::InlineBlockLayout,
        item_bounds::inline_item_bounds_with_items_and_indent,
        items::{InlineItem, TransformStyles},
    },
    layout_pass::{Layout, layout_impl},
    output::{BoxNode, LayoutError, LayoutFacts, LayoutInput},
    reasons::push_unresolved_once,
    root_sizing::RootSizing,
    tree_build::builder::Builder,
    units,
};
use crate::style::{ComputedStyle, LayoutEnvironment};
use dui_core::source_model as sm;
use std::collections::BTreeSet;

/// Boxes that are laid out in the box of an inline item.
struct Job {
    record_index: usize,
    item_index: usize,
    model: sm::SourceModel,
    input: LayoutInput,
    inherited: ComputedStyle,
    env: LayoutEnvironment,
    /// The boxes are the positioned children of a non-atomic inline box, not floats in an
    /// atomic one.
    positioned: bool,
}

/// The model and input of a job, and what its root inherits.
type JobLayout = (
    sm::SourceModel,
    LayoutInput,
    ComputedStyle,
    LayoutEnvironment,
);

/// Lays the positioned children of a non-atomic inline box out against its rectangle.
fn positioned_children(item: &InlineItem, width: f64, height: f64) -> Option<JobLayout> {
    let positioned = item
        .positioned
        .as_ref()
        .filter(|_| item.holds_positioned_children())?;
    let env = positioned.env;
    let keyword = |value: &str| sm::StyleValue::Keyword {
        value: value.to_owned(),
    };
    let model = inline_subtree_model(
        positioned.element.clone(),
        vec![
            (sm::StyleProperty::Display, keyword("block")),
            (sm::StyleProperty::BoxSizing, keyword("border-box")),
            (
                sm::StyleProperty::Width,
                specified_px(width.max(0.0), env.zoom),
            ),
            (
                sm::StyleProperty::Height,
                specified_px(height.max(0.0), env.zoom),
            ),
        ],
    );
    let input = inline_subtree_input(env, positioned.inherited_zoom);
    Some((model, input, positioned.inherited.clone(), env))
}

/// Lays the floats taken out of an atomic inline box out in a box of its size.
fn extracted_floats(item: &InlineItem, width: f64, height: f64) -> Option<JobLayout> {
    let subtree = item
        .subtree
        .as_ref()
        .filter(|subtree| !subtree.out_of_flow.is_empty() && subtree.root.is_none())?;
    let env = subtree.env;
    let specified = |border_box: f64, extras: f64| {
        let border_box = border_box.max(0.0);
        let px = if subtree.content_box {
            (border_box - extras).max(0.0)
        } else {
            border_box
        };
        specified_px(px, env.zoom)
    };
    let mut element = subtree.element.clone();
    element.children = subtree.out_of_flow.clone();
    let model = inline_subtree_model(
        element,
        vec![
            (
                sm::StyleProperty::Width,
                specified(width, item.horizontal_start + item.horizontal_end),
            ),
            (
                sm::StyleProperty::Height,
                specified(height, item.vertical_start + item.vertical_end),
            ),
        ],
    );
    let input = inline_subtree_input(env, subtree.inherited_zoom);
    Some((model, input, subtree.inherited.clone(), env))
}

/// The jobs of the items of one record.
fn jobs_of(
    builder: &Builder<'_>,
    record_index: usize,
    jobs: &mut Vec<Job>,
) -> Result<(), LayoutError> {
    let record = &builder.records[record_index];
    let has_job = |item: &InlineItem| {
        item.subtree
            .as_ref()
            .is_some_and(|subtree| !subtree.out_of_flow.is_empty())
            || item.holds_positioned_children()
    };
    if !record.inline_items.iter().any(has_job) {
        return Ok(());
    }
    let layout = builder
        .tree
        .layout(record.taffy)
        .map_err(|error| LayoutError(error.to_string()))?;
    let context = builder.tree.get_node_context(record.taffy);
    let bounds = inline_item_bounds_with_items_and_indent(
        &record.inline_tokens,
        &record.inline_items,
        InlineBlockLayout::in_solved_box(record, context, layout),
    );
    for (item_index, item) in record.inline_items.iter().enumerate() {
        let Some((left, top, right, bottom)) = bounds.get(item_index).copied().flatten() else {
            continue;
        };
        let (width, height) = (right - left, bottom - top);
        let positioned = positioned_children(item, width, height);
        let is_positioned = positioned.is_some();
        let Some((model, input, inherited, env)) =
            positioned.or_else(|| extracted_floats(item, width, height))
        else {
            continue;
        };
        jobs.push(Job {
            record_index,
            item_index,
            model,
            input,
            inherited,
            env,
            positioned: is_positioned,
        });
    }
    Ok(())
}

fn keep_positioned(item: Option<&mut InlineItem>, root: BoxNode, mut transforms: TransformStyles) {
    if let Some(positioned) = item.and_then(|item| item.positioned.as_mut()) {
        // The root stands in for the inline box, which takes no transform.
        transforms.remove(&root.id);
        positioned.transforms = transforms;
        positioned.laid_out = Some((root.x, root.y, root.children));
    }
}

fn keep_floats(
    item: Option<&mut InlineItem>,
    root: BoxNode,
    facts: &LayoutFacts,
    transforms: TransformStyles,
) {
    // Extracted floats are removed from the inline contents before the atomic box is
    // measured. That is sound only while they do not increase the box's automatic or
    // min-height bottom; otherwise the independent formatting context would have been
    // taller (CSS 2.1 §10.6.7) and the measured size used for the subtree was wrong.
    let float_overflows = root.children.iter().any(|child| {
        facts.get(&child.id).is_some_and(|fact| {
            fact.float.is_some()
                && child.y + child.height + fact.margin.bottom > root.y + root.height + 0.01
        })
    });
    if let Some(item) = item
        && let Some(subtree) = item.subtree.as_mut()
    {
        if float_overflows {
            push_unresolved_once(
                &mut item.unresolved,
                "float: float height inside an atomic inline box is not proven",
            );
        }
        subtree.root = Some(Box::new(root));
        subtree.transforms = transforms;
    }
}

pub(super) fn prepare_inline_out_of_flow(builder: &mut Builder<'_>) -> Result<(), LayoutError> {
    let mut jobs = Vec::new();
    for record_index in 0..builder.records.len() {
        jobs_of(builder, record_index, &mut jobs)?;
    }
    for job in jobs {
        let Layout {
            tree,
            facts,
            transforms,
        } = crate::turns::finish(layout_impl(
            &job.model,
            &job.input,
            &mut *builder.measurer,
            &BTreeSet::new(),
            true,
            RootSizing {
                outer: Some(units::Outer::of(&job.inherited, job.env)),
                width_from_contents: true,
                known: Some(builder.known),
                ..RootSizing::viewport(&job.input)
            },
        ))?;
        let item = builder
            .records
            .get_mut(job.record_index)
            .and_then(|record| record.inline_items.get_mut(job.item_index));
        if job.positioned {
            keep_positioned(item, tree.root, transforms);
        } else {
            keep_floats(item, tree.root, &facts, transforms);
        }
        builder.inline_facts.extend(facts);
    }
    Ok(())
}
