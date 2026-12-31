//! Turns solver results into the tree of absolutely placed boxes.

use super::{
    decoration_area, html_boxes,
    inline::placed_content::add_inline_content,
    leaf_context::LeafContext,
    list_marker_box::finish_list_marker_box,
    output::{BoxNode, EdgeSizes, LayoutError},
    placement,
    reasons::{INLINE_STATIC_POSITION_UNKNOWN, push_unresolved_once},
    static_position, table,
    tree_build::{builder::Builder, interactive_area, record::Record},
};
use std::collections::BTreeMap;
use taffy::{
    NodeId,
    prelude::{Display, Position, Rect, Style, TaffyTree},
};

/// The page positions that box locations are relative to. An in-flow box counts from its
/// parent, and an absolutely positioned or fixed box from the box that holds it.
#[derive(Clone, Copy, Default)]
pub(super) struct Origins {
    pub(super) parent: (f64, f64),
    pub(super) absolute: (f64, f64),
    pub(super) fixed: (f64, f64),
    /// The box around them that is laid out apart, when it does not hold the absolutely
    /// positioned or the fixed boxes in it. One without insets counts from it.
    pub(super) apart: Apart,
}

#[derive(Clone, Copy, Default)]
pub(super) struct Apart {
    absolute: Option<(f64, f64)>,
    fixed: Option<(f64, f64)>,
}

impl Origins {
    fn of(self, style: &Style) -> (f64, f64) {
        let Rect {
            left,
            right,
            top,
            bottom,
        } = style.inset;
        let written_in = |apart: Option<(f64, f64)>| {
            let inset = [left, right, top, bottom].iter().any(|one| !one.is_auto());
            apart.filter(|_| !inset)
        };
        match style.position {
            Position::Absolute => written_in(self.apart.absolute).unwrap_or(self.absolute),
            Position::Fixed => written_in(self.apart.fixed).unwrap_or(self.fixed),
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
            apart: Apart {
                absolute: self.apart.absolute.filter(|_| !position.is_positioned()),
                fixed: self.apart.fixed,
            },
        }
    }

    /// The same around the contents of a box at `at` that are laid out apart.
    fn laid_out_apart(mut self, at: (f64, f64)) -> Self {
        self.apart = Apart {
            absolute: Some(at),
            fixed: Some(at),
        };
        self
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
    // Anonymous table boxes and the frame of a minimum interactive size are not drawn: their
    // children are placed in their place.
    if record.kind.starts_with("anonymous-table") || record.kind == interactive_area::KIND {
        let layout = tree
            .layout(record.taffy)
            .expect("layout a passed-through box");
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
        .chain(out.block_ellipsis.as_deref_mut())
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
    let style = tree.style(record.taffy).expect("style of a recorded node");
    let position = style.position;
    // The place of the root is in the page already, also when it is fixed.
    let origin = if record.parent.is_none() {
        origins.parent
    } else {
        origins.of(style)
    };
    // Transforms do not move the layout box; `BoxNode::transform` carries them.
    let x = origin.0 + f64::from(layout.location.x);
    let y = origin.1 + f64::from(layout.location.y);
    let mut out = BoxNode {
        id: record.model_id.clone(),
        kind: record.kind.clone(),
        tag: record.tag.clone(),
        border: edge_sizes(layout.border),
        padding: edge_sizes(layout.padding),
        scrollbar: record.scrollbar,
        unresolved: record.unresolved.clone(),
        image_view_box: record.image_view_box,
        contains_positioned: record.contains,
        placement_hidden: record.placement_hidden,
        gaps: crate::gaps::grid_gaps(tree.detailed_layout_info(record.taffy), (x, y)),
        ..BoxNode::at(
            (x, y),
            (f64::from(layout.size.width), f64::from(layout.size.height)),
        )
    };
    let own_children = children
        .get(&u64::from(record.taffy))
        .map_or(&[][..], Vec::as_slice);
    if !own_children.is_empty() {
        let mut inside = origins.inside(position, (x, y));
        if record.contents_apart {
            inside = inside.laid_out_apart((x, y));
        }
        for child in own_children {
            append_child_box(records, tree, *child, inside, children, &mut out.children);
        }
        if only_inline_content_in_flow(records, tree, own_children) {
            adopt_anonymous_lines(&mut out);
        }
    }
    if !record.inline_tokens.is_empty() {
        add_inline_content(&mut out, record, tree.get_node_context(record.taffy));
    }
    if let Some(marker) = &record.list_marker {
        finish_list_marker_box(&mut out, marker);
    }
    placement::align_block_content(&mut out, record, tree, records, own_children);
    if style.display == Display::None {
        hide_box_content(&mut out);
    }
    if let Some(spec) = &record.decoration_area {
        decoration_area::place(&mut out, spec);
    }
    if let Some(spec) = &record.edge_cutout {
        crate::edge_cutout::place(&mut out, spec);
    }
    out
}

fn edge_sizes(rect: Rect<f32>) -> EdgeSizes {
    EdgeSizes {
        left: f64::from(rect.left),
        top: f64::from(rect.top),
        right: f64::from(rect.right),
        bottom: f64::from(rect.bottom),
    }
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
