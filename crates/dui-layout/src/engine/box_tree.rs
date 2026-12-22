//! Turns solver results into the tree of absolutely placed boxes.

use super::{
    atomic_baseline, clone_edges, html_boxes,
    inline::{
        item_bounds::{
            InlineBlockLayout, cut_line_parts, inline_item_bounds_and_rects,
            inline_item_inside_laid_out_subtree,
        },
        text_fragments::{inline_text_fragments_with_indent, laid_out_inline_text_ids},
    },
    leaf_context::LeafContext,
    list_marker_box::finish_list_marker_box,
    multicol,
    output::{BlockEllipsisAnchor, BoxNode, EdgeSizes, InlineBoxFragment, LayoutError},
    percentages::length_evidence::pending_calc_length_evidence,
    placement,
    reasons::{INLINE_STATIC_POSITION_UNKNOWN, push_unresolved_once},
    static_position, table,
    tree_build::{builder::Builder, record::Record},
    tree_shift::translate_box_node,
};
use std::collections::BTreeMap;
use taffy::{
    NodeId,
    prelude::{Display, Position, TaffyTree},
};

/// The page positions that box locations are relative to. An in-flow box counts from its
/// parent, and an absolutely positioned or fixed box from the box that holds it.
#[derive(Clone, Copy, Default)]
pub(super) struct Origins {
    pub(super) parent: (f64, f64),
    pub(super) absolute: (f64, f64),
    pub(super) fixed: (f64, f64),
}

impl Origins {
    fn of(self, position: Position) -> (f64, f64) {
        match position {
            Position::Absolute => self.absolute,
            Position::Fixed => self.fixed,
            Position::Static | Position::Relative | Position::Sticky => self.parent,
        }
    }

    /// The origins for the children of a box at `at`.
    fn inside(self, position: Position, at: (f64, f64)) -> Self {
        Self {
            parent: at,
            absolute: if position.is_positioned() {
                at
            } else {
                self.absolute
            },
            fixed: self.fixed,
        }
    }
}

fn append_child_box(
    records: &BTreeMap<u64, &Record>,
    tree: &TaffyTree<LeafContext>,
    child: NodeId,
    origins: Origins,
    children: &BTreeMap<u64, Vec<NodeId>>,
    out: &mut Vec<BoxNode>,
) {
    let Some(record) = records.get(&u64::from(child)).copied() else {
        return;
    };
    if record.kind.starts_with("anonymous-table") {
        let layout = tree
            .layout(record.taffy)
            .expect("layout anonymous table row");
        let at = (
            origins.parent.0 + f64::from(layout.location.x),
            origins.parent.1 + f64::from(layout.location.y),
        );
        let inside = origins.inside(Position::Static, at);
        if let Some(ids) = children.get(&u64::from(record.taffy)) {
            for grandchild in ids {
                append_child_box(records, tree, *grandchild, inside, children, out);
            }
        }
    } else {
        out.push(absolute_box(records, tree, record, origins, children));
    }
}

/// Whether a block's in-flow content is one run of inline content. Such a block has no
/// anonymous block box in CSS (CSS 2.1 §9.2.1.1): out-of-flow boxes do not need one. The
/// layout tree still uses one, because a measured leaf cannot have children.
fn only_inline_content_in_flow(
    records: &BTreeMap<u64, &Record>,
    tree: &TaffyTree<LeafContext>,
    children: &[NodeId],
) -> bool {
    let mut lines = 0;
    for child in children {
        if records
            .get(&u64::from(*child))
            .is_some_and(|record| record.kind == "anonymous-block")
        {
            lines += 1;
        } else if !tree.style(*child).is_ok_and(|style| {
            style.display == Display::None
                || matches!(style.position, Position::Absolute | Position::Fixed)
        }) {
            return false;
        }
    }
    lines == 1
}

/// Move the lines and inline boxes of a block's only anonymous child to the block.
fn adopt_anonymous_lines(out: &mut BoxNode) {
    let Some(index) = out
        .children
        .iter()
        .position(|child| child.kind == "anonymous-block")
    else {
        return;
    };
    let lines = out.children.remove(index);
    let (dx, dy) = (lines.x - out.x, lines.y - out.y);
    out.text_lines = lines.text_lines;
    for line in &mut out.text_lines {
        line.x += dx;
        line.y += dy;
        line.baseline += dy;
        if let Some(marker) = &mut line.marker_symbol {
            marker.x += dx;
            marker.y += dy;
        }
    }
    out.inline_ellipses = lines.inline_ellipses;
    out.block_ellipsis = lines.block_ellipsis;
    for anchor in out
        .inline_ellipses
        .iter_mut()
        .chain(&mut out.block_ellipsis)
    {
        anchor.x += dx;
        anchor.y += dy;
        anchor.baseline += dy;
    }
    for reason in &lines.unresolved {
        push_unresolved_once(&mut out.unresolved, reason);
    }
    out.children.splice(index..index, lines.children);
}

fn absolute_box(
    records: &BTreeMap<u64, &Record>,
    tree: &TaffyTree<LeafContext>,
    record: &Record,
    origins: Origins,
    children: &BTreeMap<u64, Vec<NodeId>>,
) -> BoxNode {
    let layout = tree.layout(record.taffy).expect("layout recorded node");
    let width = f64::from(layout.size.width);
    let height = f64::from(layout.size.height);
    let position = tree
        .style(record.taffy)
        .expect("style of a recorded node")
        .position;
    let origin = origins.of(position);
    // Transforms do not move the layout box; `BoxNode::transform` carries them.
    let x = origin.0 + f64::from(layout.location.x);
    let y = origin.1 + f64::from(layout.location.y);
    let mut out = BoxNode {
        id: record.model_id.clone(),
        kind: record.kind.clone(),
        tag: record.tag.clone(),
        x,
        y,
        width,
        height,
        border: EdgeSizes {
            left: f64::from(layout.border.left),
            top: f64::from(layout.border.top),
            right: f64::from(layout.border.right),
            bottom: f64::from(layout.border.bottom),
        },
        padding: EdgeSizes {
            left: f64::from(layout.padding.left),
            top: f64::from(layout.padding.top),
            right: f64::from(layout.padding.right),
            bottom: f64::from(layout.padding.bottom),
        },
        scrollbar: record.scrollbar,
        unresolved: record.unresolved.clone(),
        text_lines: Vec::new(),
        block_ellipsis: None,
        inline_ellipses: Vec::new(),
        inline_fragments: Vec::new(),
        collapsed_borders: None,
        decoration_area: None,
        image_view_box: record.image_view_box,
        block_fragments: Vec::new(),
        contains_positioned: record.contains,
        scroll_offset: None,
        scroll_shift: None,
        placement_hidden: record.placement_hidden,
        popover_arrow: None,
        pixel_snapped: false,
        scroll_indicators: None,
        gaps: crate::gaps::grid_gaps(tree.detailed_layout_info(record.taffy), (x, y)),
        children: Vec::new(),
        transform: None,
    };
    if let Some(ids) = children.get(&u64::from(record.taffy)) {
        let inside = origins.inside(position, (x, y));
        for child in ids {
            append_child_box(records, tree, *child, inside, children, &mut out.children);
        }
        if only_inline_content_in_flow(records, tree, ids) {
            adopt_anonymous_lines(&mut out);
        }
    }
    if !record.inline_tokens.is_empty() {
        let border_left = f64::from(layout.border.left);
        let border_top = f64::from(layout.border.top);
        let padding_left = f64::from(layout.padding.left);
        let padding_top = f64::from(layout.padding.top);
        let content_x = x + border_left + padding_left;
        let content_y = y + border_top + padding_top;
        let content_width = multicol::line_width(record).unwrap_or(
            (out.width
                - border_left
                - f64::from(layout.border.right)
                - padding_left
                - f64::from(layout.padding.right))
            .max(0.0),
        );
        let container_line_height = record.container_strut.line_height();
        let content_height = (out.height
            - border_top
            - f64::from(layout.border.bottom)
            - padding_top
            - f64::from(layout.padding.bottom))
        .max(0.0);
        let fragment_x = border_left + padding_left;
        let fragment_y = border_top + padding_top;
        let first_line_indent = tree
            .get_node_context(record.taffy)
            .and_then(|context| {
                context
                    .text_indent
                    .as_ref()
                    .and_then(|indent| indent.px(Some(content_width), false))
            })
            .unwrap_or(0.0);
        let text_lines = inline_text_fragments_with_indent(
            &record.inline_tokens,
            InlineBlockLayout {
                width: content_width,
                container_line_height,
                align: record.line_align(),
                no_wrap: record.inline_no_wrap,
                floats: tree
                    .get_node_context(record.taffy)
                    .map(|context| context.float_rects.as_slice())
                    .unwrap_or(&[]),
                first_line_indent,
                strut: Some(record.container_strut),
            },
        );
        let laid_out_text_ids = laid_out_inline_text_ids(&record.inline_items);
        let mut text_lines: Vec<_> = text_lines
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
            text_lines.extend(truncation.fragments.iter().cloned());
        }
        text_lines.sort_by_key(|fragment| fragment.line);
        let text_height = text_lines
            .iter()
            .map(|fragment| fragment.y + fragment.height)
            .fold(0.0f64, f64::max);
        let free_height = (content_height - text_height).max(0.0);
        let vertical_shift = match record.inline_vertical_align.as_deref() {
            Some("center") => free_height / 2.0,
            Some("end") | Some("flex-end") => free_height,
            _ => 0.0,
        };
        out.text_lines = text_lines
            .into_iter()
            .map(|mut fragment| {
                fragment.x += fragment_x;
                fragment.y += fragment_y + vertical_shift;
                fragment.baseline += fragment_y + vertical_shift;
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
                anchor.x += fragment_x;
                anchor.y += fragment_y + vertical_shift;
                anchor.baseline += fragment_y + vertical_shift;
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
            .map(|at| out.inline_ellipses.remove(at));
        if !record.inline_items.is_empty() {
            let (bounds, rects) = inline_item_bounds_and_rects(
                &record.inline_tokens,
                &record.inline_items,
                InlineBlockLayout {
                    width: content_width,
                    container_line_height,
                    align: record.line_align(),
                    no_wrap: record.inline_no_wrap,
                    floats: tree
                        .get_node_context(record.taffy)
                        .map(|context| context.float_rects.as_slice())
                        .unwrap_or(&[]),
                    first_line_indent,
                    strut: Some(record.container_strut),
                },
            );
            for (index, item) in record.inline_items.iter().enumerate() {
                if inline_item_inside_laid_out_subtree(&record.inline_items, index)
                    || record
                        .inline_truncations
                        .values()
                        .any(|truncation| truncation.hidden_items.contains(&index))
                {
                    continue;
                }
                if let Some((left, top, right, bottom)) = bounds.get(index).copied().flatten() {
                    let x = content_x + left;
                    let y = content_y + top;
                    let mut item_box = BoxNode {
                        id: item.id.clone(),
                        kind: "element".to_owned(),
                        tag: item.tag.clone(),
                        x,
                        y,
                        width: right - left,
                        height: bottom - top,
                        border: item.edges.border,
                        padding: item.edges.padding,
                        scrollbar: EdgeSizes::default(),
                        unresolved: item.unresolved.clone(),
                        text_lines: Vec::new(),
                        block_ellipsis: None,
                        inline_ellipses: Vec::new(),
                        inline_fragments: Vec::new(),
                        collapsed_borders: None,
                        decoration_area: None,
                        image_view_box: item.image_view_box,
                        block_fragments: Vec::new(),
                        contains_positioned: item.contains,
                        scroll_offset: None,
                        scroll_shift: None,
                        popover_arrow: None,
                        pixel_snapped: false,
                        scroll_indicators: None,
                        placement_hidden: false,
                        gaps: Vec::new(),
                        children: Vec::new(),
                        transform: None,
                    };
                    if let Some(subtree) = &item.subtree
                        && let Some(root) = &subtree.root
                    {
                        item_box.border = root.border;
                        item_box.padding = root.padding;
                        item_box.scrollbar = root.scrollbar;
                        // The nested layout owns the atomic element's flow geometry. If it
                        // resolved a calc that the parent-line probe had only recorded as
                        // pending, do not keep that stale evidence beside the proven result.
                        item_box.unresolved.retain(|entry| {
                            !pending_calc_length_evidence(entry)
                                || root.unresolved.iter().any(|nested| nested == entry)
                        });
                        for reason in &root.unresolved {
                            if !item_box.unresolved.contains(reason) {
                                item_box.unresolved.push(reason.clone());
                            }
                        }
                        if (item_box.width - root.width).abs() > 0.01
                            || (item_box.height - root.height).abs() > 0.01
                        {
                            let reason = "inline atomic contents: line-box size differs from independent layout".to_owned();
                            if !item_box.unresolved.contains(&reason) {
                                item_box.unresolved.push(reason);
                            }
                        }
                        let placed = translate_box_node(root, x - root.x, y - root.y);
                        item_box.text_lines = placed.text_lines;
                        item_box.children = placed.children;
                        item_box.scroll_offset = root.scroll_offset;
                    }
                    if !item.atomic {
                        item_box.inline_fragments = rects[index]
                            .iter()
                            .map(|rect| InlineBoxFragment {
                                x: rect.x - left,
                                y: rect.y - top,
                                ..*rect
                            })
                            .collect();
                        cut_line_parts(&mut item_box.inline_fragments, item.edges.rtl);
                    }
                    if let Some(positioned) = &item.positioned
                        && let Some((root_x, root_y, children)) = &positioned.laid_out
                    {
                        item_box.children.extend(
                            children
                                .iter()
                                .map(|child| translate_box_node(child, x - root_x, y - root_y)),
                        );
                    }
                    out.children.push(item_box);
                }
            }
            let align = record.line_align();
            clone_edges::apply(
                &mut out,
                &record.inline_items,
                fragment_x,
                content_width,
                align.ltr.all.is_none() && align.ltr.last.is_none() && !record.inline_rtl,
                tree.get_node_context(record.taffy)
                    .is_some_and(|context| !context.float_rects.is_empty()),
            );
        }
    }
    if let Some(marker) = &record.list_marker {
        finish_list_marker_box(&mut out, marker);
    }
    let own_children = children.get(&u64::from(record.taffy));
    placement::center_button_content(
        &mut out,
        record,
        tree,
        records,
        own_children.map_or(&[], Vec::as_slice),
    );
    let not_displayed = tree
        .style(record.taffy)
        .is_ok_and(|style| style.display == Display::None);
    if not_displayed {
        hide_box_content(&mut out);
    }
    out
}

/// Nothing inside a `display: none` box is drawn or has a size.
fn hide_box_content(node: &mut BoxNode) {
    node.text_lines.clear();
    node.block_ellipsis = None;
    node.inline_ellipses.clear();
    node.inline_fragments.clear();
    for child in &mut node.children {
        (child.x, child.y) = (node.x, node.y);
        (child.width, child.height) = (0.0, 0.0);
        child.border = EdgeSizes::default();
        child.padding = EdgeSizes::default();
        hide_box_content(child);
    }
}

pub(super) fn absolute_root_box(
    builder: &Builder<'_>,
    root: NodeId,
) -> Result<BoxNode, LayoutError> {
    let mut by_id = BTreeMap::new();
    let mut children: BTreeMap<u64, Vec<NodeId>> = BTreeMap::new();
    for record in &builder.records {
        by_id.insert(u64::from(record.taffy), record);
        if let Some(parent) = record.parent {
            children
                .entry(u64::from(parent))
                .or_default()
                .push(record.taffy);
        }
    }
    let Some(root_record) = by_id.get(&u64::from(root)).copied() else {
        return Err(LayoutError("root layout record missing".to_owned()));
    };
    let mut out = absolute_box(
        &by_id,
        &builder.tree,
        root_record,
        placement::root_origins(&builder.tree, root),
        &children,
    );
    table::finish(builder, &mut out)?;
    html_boxes::place_borders(&mut out);
    static_position::apply(
        &mut out,
        &builder.inline_static,
        INLINE_STATIC_POSITION_UNKNOWN,
    );
    Ok(out)
}

pub(super) fn find_box<'n>(node: &'n BoxNode, id: &str) -> Option<&'n BoxNode> {
    if node.id == id {
        return Some(node);
    }
    node.children.iter().find_map(|child| find_box(child, id))
}
