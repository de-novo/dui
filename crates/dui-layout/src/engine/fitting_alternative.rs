//! `fittingAlternative`: a container shows only the first of its children whose ideal size
//! fits its room along the named axes, or the last child when none fits (SwiftUI
//! `ViewThatFits(in:)`). A child's ideal size is its max-content size with its margins.
//!
//! The room is the container's content box: its width as laid out, and its height only
//! where the style fixes it, because an automatic height grows with the children being
//! chosen among. Without a fixed height the vertical axis is reported and does not rule a
//! child out. The children not shown leave the layout (`display: none`) and are marked
//! hidden, so the painter leaves them out with everything in them.

use super::{
    output::LayoutError, reasons::push_unresolved_once, solver::compute_tree_layout,
    style_values::keyword, tree_build::builder::Builder,
};
use dui_core::source_model as sm;
use std::collections::BTreeMap;
use taffy::{
    AvailableSpace, NodeId,
    prelude::{Display, Position, Size},
};

/// Why the vertical axis of a container does not rule out a child.
pub(in crate::engine) const NO_HEIGHT: &str = "fittingAlternative: the container's height is \
     automatic, so the room along the vertical axis is not known";

/// The axes a container fits its children along: horizontal, then vertical.
#[derive(Clone, Copy, Debug)]
pub(super) struct Axes([bool; 2]);

impl Axes {
    pub(super) fn of(values: &BTreeMap<sm::StyleProperty, sm::StyleValue>) -> Option<Self> {
        Some(Self(
            match keyword(values, sm::StyleProperty::FittingAlternative)? {
                "horizontal" => [true, false],
                "vertical" => [false, true],
                "both" => [true, true],
                _ => return None,
            },
        ))
    }
}

/// Choose the child each fitting container shows.
pub(super) fn apply(
    builder: &mut Builder<'_>,
    root: NodeId,
    available: Size<AvailableSpace>,
) -> Result<(), LayoutError> {
    let containers: Vec<(usize, Axes)> = builder
        .records
        .iter()
        .enumerate()
        .filter_map(|(index, record)| {
            Some((index, *builder.fitting_alternatives.get(&record.model_id)?))
        })
        .collect();
    if containers.is_empty() {
        return Ok(());
    }
    for (index, axes) in containers {
        choose(builder, index, axes)?;
    }
    builder.compute_layout(root, available)
}

fn choose(builder: &mut Builder<'_>, index: usize, axes: Axes) -> Result<(), LayoutError> {
    let node = builder.records[index].taffy;
    let room = room(builder, index, axes)?;
    let children: Vec<NodeId> = builder
        .tree
        .children(node)?
        .into_iter()
        .filter(|child| {
            builder.tree.style(*child).is_ok_and(|style| {
                style.display != Display::None && style.position != Position::Absolute
            })
        })
        .collect();
    let Some(&last) = children.last() else {
        return Ok(());
    };
    let mut shown = last;
    for &child in &children {
        let ideal = ideal_size(builder, child)?;
        if (0..2).all(|axis| ideal[axis] <= room[axis] + 0.5) {
            shown = child;
            break;
        }
    }
    let records: BTreeMap<u64, usize> = builder
        .records
        .iter()
        .enumerate()
        .map(|(at, record)| (u64::from(record.taffy), at))
        .collect();
    for child in children.into_iter().filter(|child| *child != shown) {
        let mut style = builder.tree.style(child)?.clone();
        style.display = Display::None;
        builder.tree.set_style(child, style)?;
        if let Some(&at) = records.get(&u64::from(child)) {
            builder.records[at].placement_hidden = true;
        }
    }
    Ok(())
}

/// The room of the container along each axis; unbounded along an axis it does not fit on.
fn room(builder: &mut Builder<'_>, index: usize, axes: Axes) -> Result<[f32; 2], LayoutError> {
    let node = builder.records[index].taffy;
    let layout = *builder.tree.layout(node)?;
    let fixed_height = matches!(
        builder.tree.style(node)?.size.height.expand(),
        taffy::style::ExpandedDimension::Length(_)
    );
    let inner = [
        layout.size.width
            - layout.padding.left
            - layout.padding.right
            - layout.border.left
            - layout.border.right,
        layout.size.height
            - layout.padding.top
            - layout.padding.bottom
            - layout.border.top
            - layout.border.bottom,
    ];
    if axes.0[1] && !fixed_height {
        push_unresolved_once(&mut builder.records[index].unresolved, NO_HEIGHT);
    }
    Ok([
        if axes.0[0] { inner[0] } else { f32::INFINITY },
        if axes.0[1] && fixed_height {
            inner[1]
        } else {
            f32::INFINITY
        },
    ])
}

/// The max-content size of a child with its margins, width then height.
fn ideal_size(builder: &mut Builder<'_>, child: NodeId) -> Result<[f32; 2], LayoutError> {
    compute_tree_layout(
        &mut builder.tree,
        child,
        Size {
            width: AvailableSpace::MaxContent,
            height: AvailableSpace::MaxContent,
        },
        builder.measurer,
    )?;
    let layout = builder.tree.layout(child)?;
    Ok([
        layout.size.width + layout.margin.left + layout.margin.right,
        layout.size.height + layout.margin.top + layout.margin.bottom,
    ])
}
