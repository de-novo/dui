//! Puts the laid-out lines and inline boxes of a block into its box.

use super::{
    block_layout::InlineBlockLayout,
    item_bounds::{
        cut_line_parts, inline_item_bounds_and_rects, inline_item_inside_laid_out_subtree,
    },
    items::{InlineItem, InlineSubtree},
    text_fragments::{inline_text_fragments_with_indent, laid_out_inline_text_ids},
};
use crate::engine::{
    atomic_baseline, clone_edges,
    leaf_context::LeafContext,
    multicol,
    output::{BlockEllipsisAnchor, BoxNode, InlineBoxFragment, TextLineFragment},
    percentages::length_evidence::pending_calc_length_evidence,
    relative_offset,
    tree_build::record::Record,
    tree_shift::translate_box_node,
};

/// Where the content of a block is inside its box.
struct ContentArea {
    left: f64,
    top: f64,
    width: f64,
    height: f64,
}

impl ContentArea {
    fn of(node: &BoxNode, record: &Record) -> Self {
        let left = node.border.left + node.padding.left;
        let top = node.border.top + node.padding.top;
        Self {
            left,
            top,
            width: multicol::line_width(record).unwrap_or(
                (node.width
                    - node.border.left
                    - node.border.right
                    - node.padding.left
                    - node.padding.right)
                    .max(0.0),
            ),
            height: (node.height
                - node.border.top
                - node.border.bottom
                - node.padding.top
                - node.padding.bottom)
                .max(0.0),
        }
    }
}

/// The fragments of the lines that are shown, relative to the content area.
fn shown_fragments(record: &Record, lines: InlineBlockLayout<'_>) -> Vec<TextLineFragment> {
    let laid_out_text_ids = laid_out_inline_text_ids(&record.inline_items);
    let mut fragments: Vec<_> = inline_text_fragments_with_indent(&record.inline_tokens, lines)
        .into_iter()
        .filter(|fragment| {
            (atomic_baseline::is_line_mark(fragment)
                || !record.inline_truncations.contains_key(&fragment.line))
                && fragment
                    .node_id
                    .as_ref()
                    .is_none_or(|id| !laid_out_text_ids.contains(id))
        })
        .collect();
    for truncation in record.inline_truncations.values() {
        fragments.extend(truncation.fragments.iter().cloned());
    }
    fragments.sort_by_key(|fragment| fragment.line);
    fragments
}

/// The room the block keeps under its last line, such as that of `fontExtentPadding`. It is
/// negative where `textBoxTrim` takes some of the line away.
fn room_below(record: &Record, layout: InlineBlockLayout<'_>) -> f64 {
    let tokens = layout.prepare(&record.inline_tokens);
    let (_, lines) = layout.aligned_lines(&tokens);
    let shown = record.max_lines.unwrap_or(lines.len()).min(lines.len());
    lines[..shown]
        .iter()
        .rfind(|line| !line.phantom)
        .map_or(0.0, |line| -line.trim_end)
}

fn add_lines(
    out: &mut BoxNode,
    record: &Record,
    content: &ContentArea,
    lines: InlineBlockLayout<'_>,
) {
    let fragments = shown_fragments(record, lines);
    let text_height = fragments
        .iter()
        .map(|fragment| fragment.y + fragment.height)
        .fold(0.0f64, f64::max);
    // Text higher than its flex container overflows both edges in the middle and the top at the
    // end (CSS Box Alignment 3 §5.4, "unsafe" by default).
    let free_height = || content.height - text_height - room_below(record, lines);
    let vertical_shift = match record.inline_vertical_align.as_deref() {
        Some("center") => free_height() / 2.0,
        Some("end") | Some("flex-end") => free_height(),
        _ => 0.0,
    };
    out.text_lines = fragments
        .into_iter()
        .map(|mut fragment| {
            fragment.x += content.left;
            fragment.y += content.top + vertical_shift;
            fragment.baseline += content.top + vertical_shift;
            fragment
        })
        .collect();
    if let Some(limit) = record.max_lines.filter(|_| !record.clamp.clipped) {
        // CSS Overflow 4 §line-clamp-containers: line boxes after the clamp point are
        // visually suppressed.
        out.text_lines.retain(|fragment| fragment.line < limit);
    }
    out.inline_ellipses = record
        .inline_truncations
        .values()
        .filter_map(|truncation| truncation.anchor.clone())
        .map(|mut anchor| {
            anchor.x += content.left;
            anchor.y += content.top + vertical_shift;
            anchor.baseline += content.top + vertical_shift;
            anchor
        })
        .collect();
    let clamped = |anchor: &BlockEllipsisAnchor| {
        record
            .inline_truncations
            .get(&anchor.line)
            .is_some_and(|line| line.clamped)
    };
    out.block_ellipsis = out
        .inline_ellipses
        .iter()
        .position(clamped)
        .map(|at| Box::new(out.inline_ellipses.remove(at)));
}

/// Gives the box of an atomic inline box what its own layout found inside it.
fn add_nested_layout(item_box: &mut BoxNode, subtree: &InlineSubtree) {
    let Some(root) = &subtree.root else {
        return;
    };
    item_box.border = root.border;
    item_box.padding = root.padding;
    item_box.scrollbar = root.scrollbar;
    // The nested layout owns the atomic element's flow geometry. If it
    // resolved a calc that the parent-line probe had only recorded as
    // pending, do not keep that stale evidence beside the proven result.
    item_box.unresolved.retain(|entry| {
        !pending_calc_length_evidence(entry) || root.unresolved.iter().any(|nested| nested == entry)
    });
    for reason in &root.unresolved {
        if !item_box.unresolved.contains(reason) {
            item_box.unresolved.push(reason.clone());
        }
    }
    if (item_box.width - root.width).abs() > 0.01 || (item_box.height - root.height).abs() > 0.01 {
        let reason =
            "inline atomic contents: line-box size differs from independent layout".to_owned();
        if !item_box.unresolved.contains(&reason) {
            item_box.unresolved.push(reason);
        }
    }
    let placed = translate_box_node(root, item_box.x - root.x, item_box.y - root.y);
    item_box.text_lines = placed.text_lines;
    item_box.children = placed.children;
    item_box.scroll_offset = root.scroll_offset;
}

/// The box of an inline item. `bounds` and `parts` are relative to `origin`.
fn item_box(
    item: &InlineItem,
    bounds: (f64, f64, f64, f64),
    parts: &[InlineBoxFragment],
    origin: (f64, f64),
) -> BoxNode {
    let (left, top, right, bottom) = bounds;
    let (x, y) = (origin.0 + left, origin.1 + top);
    let mut out = BoxNode {
        id: item.id.clone(),
        kind: "element".to_owned(),
        tag: item.tag.clone(),
        border: item.edges.border,
        padding: item.edges.padding,
        unresolved: item.unresolved.clone(),
        image_view_box: item.image_view_box,
        contains_positioned: item.contains,
        ..BoxNode::at((x, y), (right - left, bottom - top))
    };
    if let Some(subtree) = &item.subtree {
        add_nested_layout(&mut out, subtree);
    }
    if !item.atomic {
        out.inline_fragments = parts
            .iter()
            .map(|rect| InlineBoxFragment {
                x: rect.x - left,
                y: rect.y - top,
                ..*rect
            })
            .collect();
        cut_line_parts(&mut out.inline_fragments, item.edges.rtl);
    }
    if let Some(positioned) = &item.positioned
        && let Some((root_x, root_y, children)) = &positioned.laid_out
    {
        out.children.extend(
            children
                .iter()
                .map(|child| translate_box_node(child, x - root_x, y - root_y)),
        );
    }
    out
}

fn add_item_boxes(
    out: &mut BoxNode,
    record: &Record,
    content: &ContentArea,
    lines: InlineBlockLayout<'_>,
) {
    let items = &record.inline_items;
    let origin = (
        out.x + out.border.left + out.padding.left,
        out.y + out.border.top + out.padding.top,
    );
    let beside_floats = !lines.floats.is_empty();
    let (bounds, rects) = inline_item_bounds_and_rects(&record.inline_tokens, items, lines);
    for (index, item) in items.iter().enumerate() {
        if inline_item_inside_laid_out_subtree(items, index)
            || record
                .inline_truncations
                .values()
                .any(|truncation| truncation.hidden_items.contains(&index))
        {
            continue;
        }
        if let Some(bounds) = bounds.get(index).copied().flatten() {
            out.children
                .push(item_box(item, bounds, &rects[index], origin));
        }
    }
    let align = record.line_align();
    clone_edges::apply(
        out,
        items,
        content.left,
        content.width,
        align.ltr.all.is_none() && align.ltr.last.is_none() && !record.inline_rtl,
        beside_floats,
    );
}

pub(in crate::engine) fn add_inline_content(
    out: &mut BoxNode,
    record: &Record,
    context: Option<&LeafContext>,
) {
    let content = ContentArea::of(out, record);
    let lines = InlineBlockLayout::of(record, context, content.width);
    add_lines(out, record, &content, lines);
    if !record.inline_items.is_empty() {
        add_item_boxes(out, record, &content, lines);
        relative_offset::move_inline(out, &record.inline_items, &record.inline_tokens);
    }
}
