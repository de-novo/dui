//! `marginTrim` (CSS Box 4 §margin-trim), as Chrome 159 lays it out.
//!
//! A block container with `block-start` drops every margin that adjoins its content-box start
//! edge: the top margin of its first in-flow child, the margins that collapse through that
//! child into it, and both margins of empty children before it. `block-end` does the same at
//! the end edge. The container's own padding and border do not stop it. Floats and
//! positioned boxes are not in flow and keep their margins. Chrome trims nothing in flex and
//! grid containers, so neither does this.

use super::{
    output::LayoutError, placement::joins_children, style_values::keyword,
    tree_build::builder::Builder,
};
use dui_core::source_model as sm;
use std::collections::BTreeMap;
use taffy::{
    NodeId,
    prelude::{Display, LengthPercentageAuto, Position},
};

/// The edges a container trims.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Trim {
    start: bool,
    end: bool,
}

impl Trim {
    /// The computed `marginTrim` of an element, if it trims an edge.
    pub(super) fn of(values: &BTreeMap<sm::StyleProperty, sm::StyleValue>) -> Option<Self> {
        let words = keyword(values, sm::StyleProperty::MarginTrim)?;
        let trim = Self {
            start: words.split(' ').any(|word| word == "block-start"),
            end: words.split(' ').any(|word| word == "block-end"),
        };
        (trim.start || trim.end).then_some(trim)
    }
}

/// Trim the margins at the edges of every trimming block container. Reads the layout of the
/// solver pass before it, which says which children are empty. Tells whether a margin
/// changed, so that the caller lays the tree out again.
pub(super) fn apply(builder: &mut Builder<'_>) -> Result<bool, LayoutError> {
    let mut changed = false;
    for index in 0..builder.margin_trims.len() {
        let (node, trim) = builder.margin_trims[index];
        if !matches!(
            builder.tree.style(node)?.display,
            Display::Block | Display::FlowRoot
        ) {
            continue;
        }
        for (top, applies) in [(true, trim.start), (false, trim.end)] {
            if !applies {
                continue;
            }
            for (child, side) in adjoining(builder, node, top)? {
                changed |= zero_margin(builder, child, side)?;
            }
        }
    }
    Ok(changed)
}

/// The margins that adjoin the start (`top`) or end edge of the content box of `container`,
/// as (box, top side).
fn adjoining(
    builder: &Builder<'_>,
    container: NodeId,
    top: bool,
) -> Result<Vec<(NodeId, bool)>, LayoutError> {
    let mut out = Vec::new();
    let mut parent = container;
    'descend: loop {
        let mut children = in_flow(builder, parent)?;
        if !top {
            children.reverse();
        }
        for child in children {
            out.push((child, top));
            // An empty box lets the margins after it adjoin the edge too.
            if builder.tree.layout(child)?.size.height == 0.0 {
                out.push((child, !top));
                continue;
            }
            if joins_children(builder, child, top)? {
                parent = child;
                continue 'descend;
            }
            break 'descend;
        }
        break;
    }
    Ok(out)
}

/// The in-flow children of a box, in order: not hidden, floated or positioned out of flow.
fn in_flow(builder: &Builder<'_>, parent: NodeId) -> Result<Vec<NodeId>, LayoutError> {
    let mut out = Vec::new();
    for child in builder.tree.children(parent)? {
        let style = builder.tree.style(child)?;
        if style.display != Display::None
            && style.float == taffy::Float::None
            && !matches!(style.position, Position::Absolute | Position::Fixed)
        {
            out.push(child);
        }
    }
    Ok(out)
}

/// Set one block margin of a box to zero; tells whether it was not zero.
fn zero_margin(builder: &mut Builder<'_>, node: NodeId, top: bool) -> Result<bool, LayoutError> {
    let mut style = builder.tree.style(node)?.clone();
    let margin = if top {
        &mut style.margin.top
    } else {
        &mut style.margin.bottom
    };
    let zero = LengthPercentageAuto::length(0.0);
    if *margin == zero {
        return Ok(false);
    }
    *margin = zero;
    builder.tree.set_style(node, style)?;
    Ok(true)
}
