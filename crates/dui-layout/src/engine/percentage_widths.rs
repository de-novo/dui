//! Percentage widths of replaced boxes in a line whose own width is not known.
//!
//! A measurer that cannot tell the average width of a character cannot tell the width of a text
//! field either. A percentage width does not need it, unless the containing block takes its
//! width from what is in it: there the percentage counts as `auto` (CSS Sizing 3 §5.2.1), and
//! the used width depends on the unknown one. So the solver runs with a very small and a very
//! large own width of these boxes. A containing block that keeps its width does not depend on
//! them, and the percentage resolves against it. In any other the width stays unknown.

use super::{
    atomic_inline::contribution::Contribution,
    container_units::{axis::ContainerAxis, sizing_proof::container_dimension_proven},
    inline::{item_bounds::inline_item_inside_laid_out_subtree, tokens::size_replaced_token},
    output::LayoutError,
    reasons::push_unresolved_once,
    replaced::lengths::REPLACED_SIZE_UNKNOWN,
    tree_build::builder::Builder,
};
use std::collections::BTreeMap;
use taffy::{
    AvailableSpace, NodeId,
    prelude::{Dimension, Size},
};

/// Wider than any page, and exact in the numbers of the solver.
const VERY_WIDE: f64 = 1_048_576.0;

const FOLLOWS_ITSELF: &str =
    "width: percentage of a containing block whose width follows the unknown width of the element";
const BASIS_UNPROVEN: &str = "width: percentage of a containing block whose width is not proven";

/// A box in a line: its record and its item there.
#[derive(Clone, Copy)]
struct Place {
    record: usize,
    item: usize,
}

/// Settles which of these boxes have a containing block that does not depend on them.
/// `from_contents` is a root whose definite width was worked out from its contents.
pub(super) fn settle(
    builder: &mut Builder<'_>,
    root: NodeId,
    available: Size<AvailableSpace>,
    from_contents: bool,
) -> Result<(), LayoutError> {
    let places = open_places(builder);
    if places.is_empty() {
        return Ok(());
    }
    let declared = builder.tree.style(root)?.clone();
    let mut space = available;
    if from_contents {
        let mut fitted = declared.clone();
        fitted.size.width = Dimension::auto();
        builder.tree.set_style(root, fitted)?;
        space.width = AvailableSpace::MaxContent;
    }
    let narrow = widths_with(builder, &places, root, space, None)?;
    let wide = widths_with(builder, &places, root, space, Some(VERY_WIDE))?;
    builder.tree.set_style(root, declared)?;
    let indices: BTreeMap<u64, usize> = builder
        .records
        .iter()
        .enumerate()
        .map(|(index, record)| (u64::from(record.taffy), index))
        .collect();
    for (index, place) in places.iter().enumerate() {
        // The columns of a table are divided by their contents in a later step.
        let follows = (narrow[index] - wide[index]).abs() > 0.01
            || ancestors(builder, &indices, place.record)
                .any(|record| builder.table_parts.contains_key(&record));
        if follows {
            leave_unknown(builder, *place);
        } else if !basis_proven(builder, &indices, place.record) {
            let item = &mut builder.records[place.record].inline_items[place.item];
            let reason = format!("{REPLACED_SIZE_UNKNOWN}: {BASIS_UNPROVEN}");
            push_unresolved_once(&mut item.unresolved, &reason);
        }
        ask_for(builder, *place, None)?;
    }
    Ok(())
}

fn open_places(builder: &Builder<'_>) -> Vec<Place> {
    let mut places = Vec::new();
    for (record, inline) in builder.records.iter().enumerate() {
        for (item, own) in inline.inline_items.iter().enumerate() {
            if own.replaced.is_some_and(|box_| box_.own_width_unknown)
                && !inline_item_inside_laid_out_subtree(&inline.inline_items, item)
            {
                places.push(Place { record, item });
            }
        }
    }
    places
}

/// The widths of the containing blocks when every box asks for this own width.
fn widths_with(
    builder: &mut Builder<'_>,
    places: &[Place],
    root: NodeId,
    available: Size<AvailableSpace>,
    own: Option<f64>,
) -> Result<Vec<f32>, LayoutError> {
    for place in places {
        ask_for(builder, *place, own)?;
    }
    builder.compute_layout(root, available)?;
    places
        .iter()
        .map(|place| {
            let node = builder.records[place.record].taffy;
            Ok(builder.tree.layout(node)?.size.width)
        })
        .collect()
}

/// Gives the token of the box this preferred content width in its containing block, inside the
/// limits of the box, or none of its own.
fn ask_for(builder: &mut Builder<'_>, place: Place, own: Option<f64>) -> Result<(), LayoutError> {
    let record = &mut builder.records[place.record];
    for token in &mut record.inline_tokens {
        let Some(replaced) = token.replaced.filter(|_| token.atomic == Some(place.item)) else {
            continue;
        };
        token.contribution = own.map(|own| {
            let widest = replaced.limits.width.1.unwrap_or(f64::INFINITY);
            let more = own.min(widest).max(replaced.width) - replaced.width;
            Contribution::preferring(token.width, token.width + more)
        });
    }
    let node = record.taffy;
    if let Some(context) = builder.tree.get_node_context_mut(node) {
        context.inline_tokens = record.inline_tokens.clone();
    }
    builder.tree.mark_dirty(node)?;
    Ok(())
}

/// The nodes of a record and of the boxes around it, from the inside out.
fn ancestors<'a>(
    builder: &'a Builder<'_>,
    indices: &'a BTreeMap<u64, usize>,
    record: usize,
) -> impl Iterator<Item = u64> + 'a {
    let node = |index: usize| builder.records.get(index).map(|record| record.taffy);
    std::iter::successors(node(record), move |inner| {
        let index = indices.get(&u64::from(*inner))?;
        builder.records[*index].parent
    })
    .map(u64::from)
}

/// Whether nothing undecided is in the widths that the containing block takes its own from: those
/// of the boxes around it up to one with a width in pixels.
fn basis_proven(builder: &Builder<'_>, indices: &BTreeMap<u64, usize>, record: usize) -> bool {
    for node in ancestors(builder, indices, record) {
        let Some(record) = indices.get(&node).map(|index| &builder.records[*index]) else {
            continue;
        };
        if !container_dimension_proven(record, ContainerAxis::Inline) {
            return false;
        }
        let in_pixels = builder
            .tree
            .style(record.taffy)
            .is_ok_and(|style| style.size.width.into_option().is_some());
        if in_pixels && record.width_auto == Some(false) {
            return true;
        }
    }
    true
}

/// A box whose width depends on its unknown own one has its height and no width. Its padding
/// and border alone must not make it look like a box of a known width.
fn leave_unknown(builder: &mut Builder<'_>, place: Place) {
    let record = &mut builder.records[place.record];
    let item = &mut record.inline_items[place.item];
    let Some(mut replaced) = item.replaced else {
        return;
    };
    replaced.percent_width = None;
    replaced.percent_max_width = None;
    replaced.width = 0.0;
    replaced.horizontal_extras = 0.0;
    replaced.width_axis_unproven = true;
    replaced.own_width_unknown = false;
    item.replaced = Some(replaced);
    item.intrinsic = Some((0.0, replaced.height));
    (item.horizontal_start, item.horizontal_end) = (0.0, 0.0);
    for edges in [&mut item.edges.border, &mut item.edges.padding] {
        (edges.left, edges.right) = (0.0, 0.0);
    }
    push_unresolved_once(
        &mut item.unresolved,
        &format!("{REPLACED_SIZE_UNKNOWN}: {FOLLOWS_ITSELF}"),
    );
    for token in &mut record.inline_tokens {
        if token.atomic == Some(place.item) && token.replaced.is_some() {
            token.replaced = Some(replaced);
            size_replaced_token(token, replaced, (0.0, replaced.height));
        }
    }
    push_unresolved_once(
        &mut record.unresolved,
        &format!("inline content: {REPLACED_SIZE_UNKNOWN}"),
    );
}
