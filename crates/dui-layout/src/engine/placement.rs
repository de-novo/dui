//! Places that neither the solver nor the line builder knows: the contents of a button and of a
//! block with `alignContent`, and the root of a component in the page around it.

use super::{
    box_tree::Origins,
    inline::lines::{InlineMeasureOptions, measure_inline_tokens_with_indent},
    leaf_context::LeafContext,
    output::{BoxNode, LayoutError},
    tree_build::{builder::Builder, record::Record},
    tree_shift::translate_tree,
};
use dui_core::source_model as sm;
use std::collections::BTreeMap;
use taffy::{prelude::*, style::AlignContentKeyword};

/// The part of the free room above the contents of a block container. A button that is not a
/// flex or grid container centers them in its content box (HTML §15.5.5 "button layout"), and
/// `align-content` moves the text of any other block container (CSS Box Alignment 3 §5.1.1).
/// The solver has already moved the boxes in one.
fn share_above(record: &Record, tree: &TaffyTree<LeafContext>) -> f32 {
    if matches!(
        record.display.as_deref(),
        Some(
            "flex"
                | "inline-flex"
                | "grid"
                | "inline-grid"
                | "inline"
                | "table"
                | "inline-table"
                | "none"
                | "contents"
        )
    ) {
        return 0.0;
    }
    let button = record
        .tag
        .as_deref()
        .is_some_and(|tag| tag.eq_ignore_ascii_case("button"));
    let Ok(style) = tree.style(record.taffy) else {
        return 0.0;
    };
    let align = style.align_content.keyword();
    if align == AlignContentKeyword::Normal {
        return if button { 0.5 } else { 0.0 };
    }
    if record.inline_tokens.is_empty() {
        return 0.0;
    }
    // The contents are one thing to align, so there is no room between two of them.
    match align {
        AlignContentKeyword::Center
        | AlignContentKeyword::SpaceAround
        | AlignContentKeyword::SpaceEvenly => 0.5,
        AlignContentKeyword::End | AlignContentKeyword::FlexEnd => 1.0,
        AlignContentKeyword::Normal
        | AlignContentKeyword::Start
        | AlignContentKeyword::FlexStart
        | AlignContentKeyword::Stretch
        | AlignContentKeyword::SpaceBetween => 0.0,
    }
}

/// How far the contents of a block container move down. Contents taller than it start at the
/// top.
fn content_shift(
    record: &Record,
    tree: &TaffyTree<LeafContext>,
    records: &BTreeMap<u64, &Record>,
    children: &[NodeId],
) -> f64 {
    let share = share_above(record, tree);
    let Ok(layout) = tree.layout(record.taffy) else {
        return 0.0;
    };
    if share == 0.0 {
        return 0.0;
    }
    let edges =
        layout.border.top + layout.border.bottom + layout.padding.top + layout.padding.bottom;
    let room = f64::from(layout.size.height - edges);
    let content = if record.inline_tokens.is_empty() {
        let top = layout.border.top + layout.padding.top;
        children
            .iter()
            .filter(|child| {
                records.contains_key(&u64::from(**child))
                    && tree.style(**child).is_ok_and(|style| {
                        !matches!(style.position, Position::Absolute | Position::Fixed)
                    })
            })
            .filter_map(|child| tree.layout(*child).ok())
            .map(|child| {
                f64::from(child.location.y + child.size.height + child.margin.bottom - top)
            })
            .fold(0.0, f64::max)
    } else {
        let context = tree.get_node_context(record.taffy);
        let sides =
            layout.border.left + layout.border.right + layout.padding.left + layout.padding.right;
        measure_inline_tokens_with_indent(
            &record.inline_tokens,
            Some(f64::from(layout.size.width - sides).max(0.0)),
            false,
            record.inline_no_wrap,
            record
                .inline_tokens
                .iter()
                .map(|token| token.line_height)
                .fold(0.0, f64::max),
            context.map_or(&[], |context| context.float_rects.as_slice()),
            InlineMeasureOptions {
                max_lines: record.max_lines,
                strut: Some(record.container_strut),
                ..InlineMeasureOptions::default()
            },
        )
        .1
    };
    ((room - content) * f64::from(share)).max(0.0)
}

/// Moves the in-flow contents of a button, or of a block with `alignContent`, to their place.
pub(super) fn align_block_content(
    out: &mut BoxNode,
    record: &Record,
    tree: &TaffyTree<LeafContext>,
    records: &BTreeMap<u64, &Record>,
    children: &[NodeId],
) {
    let shift = content_shift(record, tree, records, children);
    if shift <= 0.0 {
        return;
    }
    for line in &mut out.text_lines {
        line.y += shift;
        line.baseline += shift;
    }
    for anchor in out
        .inline_ellipses
        .iter_mut()
        .chain(out.block_ellipsis.as_deref_mut())
    {
        anchor.y += shift;
        anchor.baseline += shift;
    }
    let out_of_flow = |id: &str| {
        children.iter().any(|child| {
            records
                .get(&u64::from(*child))
                .is_some_and(|record| record.model_id == id)
                && tree.style(*child).is_ok_and(|style| {
                    matches!(style.position, Position::Absolute | Position::Fixed)
                })
        })
    };
    for child in &mut out.children {
        if !out_of_flow(&child.id) {
            translate_tree(child, 0.0, shift);
        }
    }
}

/// The source text dui-expand gives the direction a mounted component inherits from its
/// document.
const MOUNTED_DOCUMENT_DIRECTION: &str =
    "direction inherited from the document the component is mounted in";

/// Whether the page around a component root is right to left. A direction the expansion
/// wrote from the document the component is mounted in is the page's direction too;
/// otherwise the page takes the `html` element's direction (CSS 2.1 §10.1).
pub(super) fn page_rtl(
    component_root: &sm::Node,
    tree: &TaffyTree<LeafContext>,
    root: NodeId,
    document_direction: Option<&str>,
) -> bool {
    let sm::Node::Element(element) = component_root else {
        return document_direction == Some("rtl");
    };
    let inherited_from_document = element
        .style
        .iter()
        .rev()
        .find(|declaration| declaration.property == sm::StyleProperty::WritingDirection)
        .is_some_and(|declaration| {
            declaration.from.syntax == sm::StyleSyntax::UserAgent
                && declaration.from.text == MOUNTED_DOCUMENT_DIRECTION
        });
    if inherited_from_document {
        tree.style(root)
            .is_ok_and(|style| style.direction == taffy::Direction::Rtl)
    } else {
        document_direction == Some("rtl")
    }
}

/// Moves the root of a component to its place in a page of `width`. The solver
/// starts a right-to-left root at the right edge, but the direction of the page places it
/// (CSS 2.1 §10.3.3), and a right float ends at that edge (§9.5.1).
pub(super) fn place_root(
    out: &mut BoxNode,
    record: &Record,
    tree: &TaffyTree<LeafContext>,
    page_rtl: bool,
    width: f64,
) {
    // The direction of these is the direction of the page (CSS Writing Modes 4 §8).
    let page_box = is_html(record)
        || record
            .tag
            .as_deref()
            .is_some_and(|tag| tag.eq_ignore_ascii_case("body"));
    let (Ok(layout), Ok(style)) = (tree.layout(record.taffy), tree.style(record.taffy)) else {
        return;
    };
    if page_box || matches!(style.position, Position::Absolute | Position::Fixed) {
        return;
    }
    let right = width - out.width - f64::from(layout.margin.right);
    let x = match record.float.as_deref() {
        Some("right") => right,
        Some(_) => f64::from(layout.margin.left),
        None if style.direction == taffy::Direction::Rtl && !page_rtl => {
            f64::from(layout.margin.left)
        }
        // A left-to-right root in a right-to-left page ends at its right edge.
        None if style.direction == taffy::Direction::Ltr && page_rtl => right,
        None => return,
    };
    let shift = x - out.x;
    translate_tree(out, shift, 0.0);
}

/// The page box of a document is not placed by its margins like the blocks in it.
fn is_html(record: &Record) -> bool {
    record
        .tag
        .as_deref()
        .is_some_and(|tag| tag.eq_ignore_ascii_case("html"))
}

/// Whether the block margins of the children of a box can join its own at the `top` or bottom
/// edge (CSS 2.1 §8.3.1).
pub(super) fn joins_children(
    builder: &Builder<'_>,
    node: NodeId,
    top: bool,
) -> Result<bool, LayoutError> {
    let style = builder.tree.style(node)?;
    let layout = builder.tree.layout(node)?;
    let edge = if top {
        layout.border.top + layout.padding.top
    } else {
        layout.border.bottom + layout.padding.bottom
    };
    let multicol = builder.records.iter().any(|record| {
        record.taffy == node && (record.column_count.is_some() || record.column_width.is_some())
    });
    Ok(style.display == Display::Block
        && !matches!(style.position, Position::Absolute | Position::Fixed)
        && style.float == taffy::Float::None
        && !style.overflow.x.is_scroll_container()
        && !style.overflow.y.is_scroll_container()
        && style.align_content.keyword == AlignContentKeyword::Normal
        && !style.contain.establishes_independent_formatting_context()
        && !multicol
        && edge == 0.0
        && (top || (style.size.height == Dimension::auto() && no_least_height(style))))
}

fn no_least_height(style: &Style) -> bool {
    style.min_size.height == LengthPercentageAuto::auto()
        || style.min_size.height == LengthPercentageAuto::length(0.0)
}

/// The boxes whose margins join at one edge of the root, outermost first, with those margins.
fn joined_margins(
    builder: &Builder<'_>,
    root: NodeId,
    top: bool,
) -> Result<Vec<(NodeId, f32)>, LayoutError> {
    let mut joined = Vec::new();
    let mut parent = root;
    while joins_children(builder, parent, top)? {
        let mut in_flow = Vec::new();
        for child in builder.tree.children(parent)? {
            let style = builder.tree.style(child)?;
            if style.display != Display::None
                && style.float == taffy::Float::None
                && !matches!(style.position, Position::Absolute | Position::Fixed)
            {
                in_flow.push(child);
            }
        }
        let Some(child) = (if top { in_flow.first() } else { in_flow.last() }) else {
            break;
        };
        let layout = builder.tree.layout(*child)?;
        // Margins also join through an empty box, which this does not follow.
        if layout.size.height == 0.0 {
            return Ok(Vec::new());
        }
        joined.push((
            *child,
            if top {
                layout.margin.top
            } else {
                layout.margin.bottom
            },
        ));
        parent = *child;
    }
    Ok(joined)
}

/// Where the boxes of the root count from. The solver places boxes whose containing block is
/// the viewport or the initial containing block from the root's position, which a joined
/// margin moves (see [`join_root_margins`]); in the page they count from its origin
/// (CSS 2.1 §10.1; Chrome 159 puts `top: 10px` at 10 under a root moved down by 20).
/// A positioned root holds its absolutely positioned boxes itself, but fixed boxes are still
/// placed from the viewport (Chrome 161 puts a fixed `top: 10px` at 10 under a relative root
/// moved down by 30).
pub(super) fn root_origins(tree: &TaffyTree<LeafContext>, root: NodeId) -> Origins {
    let (Ok(layout), Ok(style)) = (tree.layout(root), tree.style(root)) else {
        return Origins::default();
    };
    let at = (f64::from(layout.location.x), f64::from(layout.location.y));
    Origins {
        parent: (0.0, 0.0),
        absolute: if style.position.is_positioned() {
            (0.0, 0.0)
        } else {
            at
        },
        fixed: at,
        apart: Default::default(),
    }
}

/// Gives the root the margins that its first and last blocks hand up to it. The solver lays a
/// root out as a formatting context of its own, but a component stands in a page, where such
/// a margin moves the root itself (CSS 2.1 §8.3.1). Tells whether a margin moved.
pub(super) fn join_root_margins(
    builder: &mut Builder<'_>,
    root: NodeId,
) -> Result<bool, LayoutError> {
    let block = builder.records.iter().any(|record| {
        record.taffy == root
            && !is_html(record)
            && matches!(record.display.as_deref(), Some("block" | "list-item"))
    });
    if !block {
        return Ok(false);
    }
    let mut moved = false;
    for top in [true, false] {
        let joined = joined_margins(builder, root, top)?;
        if joined.iter().all(|(_, margin)| *margin == 0.0) {
            continue;
        }
        let own = builder.tree.layout(root)?.margin;
        let own = if top { own.top } else { own.bottom };
        let all = || joined.iter().map(|(_, margin)| *margin).chain([own]);
        let collapsed = all().fold(0.0, f32::max) + all().fold(0.0, f32::min);
        for (node, margin) in joined
            .iter()
            .map(|(node, _)| (*node, 0.0))
            .chain([(root, collapsed)])
        {
            let mut style = builder.tree.style(node)?.clone();
            let margin = LengthPercentageAuto::length(margin);
            if top {
                style.margin.top = margin;
            } else {
                style.margin.bottom = margin;
            }
            builder.tree.set_style(node, style)?;
        }
        moved = true;
    }
    Ok(moved)
}
