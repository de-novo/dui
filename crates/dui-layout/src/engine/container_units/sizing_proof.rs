//! Proves that the size of a query container does not depend on its contents.

use super::{
    axis::ContainerAxis,
    grid_columns::{columns_beside_contents, stretched_grid_item},
    stretched_items::{column_item_stretches_inline, row_item_stretches_block},
};
use crate::engine::{
    tree_build::{
        builder::Builder,
        record::{Record, record_geometry_unproven},
    },
    writing_mode::WritingModeOrientation,
};
use dui_core::source_model as sm;
use std::{cell::OnceCell, collections::BTreeMap};
use taffy::{
    NodeId,
    prelude::{Dimension, Display, FlexDirection, FlexWrap, LengthPercentageAuto, Position, Style},
};

/// Unresolved parent properties that decide which flex/grid axis and alignment
/// rule applies. An unrelated width proof does not invalidate the already
/// established cross/main size relayout rule, but an unresolved direction,
/// alignment or track input does.
pub(in crate::engine) fn atomic_parent_context_unproven(record: &Record) -> bool {
    use sm::StyleProperty as P;
    record.unresolved.iter().any(|entry| {
        matches!(
            crate::unresolved_entry_property(entry),
            Some(
                P::Display
                    | P::Direction
                    | P::AlignItems
                    | P::AlignContent
                    | P::Wrap
                    | P::RowGap
                    | P::Gap
                    | P::GridTemplateRows
                    | P::GridTemplateColumns
                    | P::GridTemplateAreas
                    | P::GridAutoRows
                    | P::GridAutoColumns
                    | P::GridAutoFlow
            )
        )
    })
}

pub(super) fn writing_mode_axis_unproven(builder: &Builder<'_>, index: usize) -> bool {
    builder
        .records
        .get(index)
        .and_then(|record| builder.writing_mode_evidence.get(&record.model_id))
        .is_some_and(|orientation| *orientation != WritingModeOrientation::Horizontal)
}

pub(in crate::engine) fn container_dimension_proven(record: &Record, axis: ContainerAxis) -> bool {
    let prefixes: &[&str] = match axis {
        ContainerAxis::Inline => &[
            "width:",
            "minWidth:",
            "maxWidth:",
            "marginStart:",
            "marginEnd:",
            "paddingStart:",
            "paddingEnd:",
            "borderLeftWidth:",
            "borderRightWidth:",
            "borderWidth:",
            "boxSizing:",
            "flexBasis:",
            "display:",
            "position:",
            "float:",
        ],
        ContainerAxis::Block => &[
            "height:",
            "minHeight:",
            "maxHeight:",
            "paddingTop:",
            "paddingBottom:",
            "borderTopWidth:",
            "borderBottomWidth:",
            "borderWidth:",
            "boxSizing:",
            "flexBasis:",
            "display:",
            "position:",
            "float:",
        ],
    };
    !record
        .unresolved
        .iter()
        .any(|entry| prefixes.iter().any(|prefix| entry.starts_with(prefix)))
}

fn container_axis_dimension(style: &Style, axis: ContainerAxis) -> Dimension {
    match axis {
        ContainerAxis::Inline => style.size.width,
        ContainerAxis::Block => style.size.height,
    }
}

fn container_axis_minimum(style: &Style, axis: ContainerAxis) -> LengthPercentageAuto {
    match axis {
        ContainerAxis::Inline => style.min_size.width,
        ContainerAxis::Block => style.min_size.height,
    }
}

fn container_axis_maximum(style: &Style, axis: ContainerAxis) -> LengthPercentageAuto {
    match axis {
        ContainerAxis::Inline => style.max_size.width,
        ContainerAxis::Block => style.max_size.height,
    }
}

fn container_axis_auto(record: &Record, axis: ContainerAxis) -> Option<bool> {
    match axis {
        ContainerAxis::Inline => record.width_auto,
        ContainerAxis::Block => record.height_auto,
    }
}

/// Container units use the content box. Percentage padding can re-enter layout through
/// the containing block (including shrink-to-fit cycles), so the proven subset accepts
/// only absolute padding and border widths on the measured axis.
fn container_axis_insets_absolute(style: &Style, axis: ContainerAxis) -> bool {
    use taffy::style::ExpandedLengthPercentage as LP;
    let (padding, border) = match axis {
        ContainerAxis::Inline => (
            [style.padding.left, style.padding.right],
            [style.border.left, style.border.right],
        ),
        ContainerAxis::Block => (
            [style.padding.top, style.padding.bottom],
            [style.border.top, style.border.bottom],
        ),
    };
    padding
        .into_iter()
        .chain(border)
        .all(|value| matches!(value.expand(), LP::Length(_)))
}

fn container_fill_margins_absolute_or_auto(style: &Style) -> bool {
    use taffy::style::ExpandedLengthPercentageAuto as Auto;
    [style.margin.left, style.margin.right]
        .into_iter()
        .all(|value| matches!(value.expand(), Auto::Length(_) | Auto::Auto))
}

/// A definite preferred size is independent of the element's contents only when no
/// automatic minimum can silently replace it by a content measurement. Flex and grid
/// items have such content-based automatic minima; ordinary block layout treats the
/// automatic minimum as zero. Table layout can grow even a fixed preferred width from
/// contents, so it is outside the proven subset. The automatic minimum of a box whose
/// contents the containment pass took out of its width does not count them either, nor does
/// that of an item in grid columns without an automatic minimum, or that of a flex item
/// across its line (`zero_minimum`). The limits themselves are proven by the caller.
fn container_definite_input_proven(
    builder: &Builder<'_>,
    record: &Record,
    style: &Style,
    (axis, zero_minimum): (ContainerAxis, bool),
) -> bool {
    use taffy::style::ExpandedLengthPercentageAuto as Auto;
    if !container_display_supports_size_containment(record.display.as_deref()) {
        return false;
    }
    let minimum = container_axis_minimum(style, axis).expand();
    let contents_counted =
        !zero_minimum && (axis == ContainerAxis::Block || !builder.detached_inline(record.taffy));
    let sized_by_line = || {
        record.parent.is_some_and(|parent| {
            builder.tree.style(parent).is_ok_and(|parent_style| {
                matches!(parent_style.display, Display::Flex | Display::Grid)
            })
        })
    };
    !(matches!(minimum, Auto::Auto) && contents_counted && sized_by_line())
}

/// The axis along which a flex container lays its items out.
fn main_axis(flex: &Style) -> ContainerAxis {
    match flex.flex_direction {
        FlexDirection::Row | FlexDirection::RowReverse => ContainerAxis::Inline,
        FlexDirection::Column | FlexDirection::ColumnReverse => ContainerAxis::Block,
    }
}

/// The proof that the size of one box along an axis does not depend on its contents.
struct AxisProof<'a, 'b> {
    builder: &'a Builder<'b>,
    indices: &'a BTreeMap<u64, usize>,
    axis: ContainerAxis,
    depth: usize,
    record: &'a Record,
    style: &'a Style,
    /// Asked for by several rules, and an answer of its own walk up the tree.
    parent_independent: OnceCell<bool>,
}

impl AxisProof<'_, '_> {
    fn definite_input(&self) -> bool {
        self.definite_with(self.across_the_line())
    }

    fn definite_with(&self, zero_minimum: bool) -> bool {
        let minimum = (self.axis, zero_minimum);
        self.limits_independent()
            && container_definite_input_proven(self.builder, self.record, self.style, minimum)
    }

    /// Whether the smallest and the largest size are lengths, or parts of a containing block
    /// whose own size is independent of its contents.
    fn limits_independent(&self) -> bool {
        use taffy::style::ExpandedLengthPercentageAuto as Auto;
        let limits = [
            container_axis_minimum(self.style, self.axis),
            container_axis_maximum(self.style, self.axis),
        ];
        limits.into_iter().all(|limit| match limit.expand() {
            Auto::Length(_) | Auto::Auto => true,
            Auto::Percent(_) => self.containing_block_independent(),
            _ => false,
        })
    }

    /// Whether the parent is the containing block and its size does not depend on what is in it.
    fn containing_block_independent(&self) -> bool {
        if matches!(self.record.position.as_deref(), Some("absolute" | "fixed")) {
            return false;
        }
        let Some(parent) = self.record.parent else {
            return false;
        };
        // The area of a grid item is not the content box of the grid, and an auto or
        // content-sized track can feed the item's own contents back into it.
        let in_grid = self
            .builder
            .tree
            .style(parent)
            .is_ok_and(|parent| parent.display == Display::Grid);
        !in_grid && self.parent_independent()
    }

    /// Flexbox §4.5: only on the main axis is the automatic minimum of a flex item one of its
    /// contents.
    fn across_the_line(&self) -> bool {
        let Some(parent) = self.record.parent.and_then(|node| self.record_index(node)) else {
            return false;
        };
        let parent = &self.builder.records[parent];
        parent.display.as_deref() == Some("flex")
            && !record_geometry_unproven(parent)
            && !atomic_parent_context_unproven(parent)
            && self
                .builder
                .tree
                .style(parent.taffy)
                .is_ok_and(|flex| flex.display == Display::Flex && main_axis(flex) != self.axis)
    }

    fn record_index(&self, node: NodeId) -> Option<usize> {
        self.indices.get(&u64::from(node)).copied()
    }

    /// The tree walk is acyclic; the depth bound is only a
    /// defense against malformed anonymous-box parent chains.
    fn parent_independent(&self) -> bool {
        *self.parent_independent.get_or_init(|| {
            let parent = self.record.parent.and_then(|node| self.record_index(node));
            parent.is_some_and(|parent| {
                container_axis_input_independent(
                    self.builder,
                    self.indices,
                    parent,
                    self.axis,
                    self.depth + 1,
                )
            })
        })
    }

    /// On a flex item's main axis, `flex-basis` overrides the preferred size. An absolute
    /// basis is independent of the item's contents. A percentage basis is independent when
    /// the flex container's own main-axis input is proven independent of its contents; it
    /// stays unproven otherwise because an indefinite row can fall back to content sizing.
    /// `auto` falls through to the width or height input and content-based bases stay unproven.
    fn flex_basis_independent(&self) -> Option<bool> {
        let flex = self.builder.tree.style(self.record.parent?).ok()?;
        if flex.display != Display::Flex || self.axis != main_axis(flex) {
            return None;
        }
        match self.style.flex_basis.expand() {
            taffy::style::ExpandedDimension::Auto => None,
            taffy::style::ExpandedDimension::Length(_) => Some(true),
            taffy::style::ExpandedDimension::Percent(_) => Some(self.parent_independent()),
            _ => Some(false),
        }
    }

    /// A length can also be a substituted intrinsic, multicol, or other post-pass
    /// size. Only an explicit non-auto input (or the viewport-sized root inline
    /// box) is a definite input rather than a content-dependent used size.
    fn length_independent(&self) -> bool {
        let explicit = container_axis_auto(self.record, self.axis) == Some(false)
            || (self.axis == ContainerAxis::Inline && self.record.parent.is_none());
        explicit && self.definite_input()
    }

    /// A percentage is definite only when the size of its containing block is independent.
    fn percentage_independent(&self) -> bool {
        self.definite_input()
            && (self.containing_block_independent()
                || (self.record.parent.is_none()
                    && !matches!(self.record.position.as_deref(), Some("absolute" | "fixed"))))
    }

    fn in_columns(&self) -> bool {
        let mut ancestor = self.record.parent;
        while let Some(index) = ancestor.and_then(|node| self.record_index(node)) {
            let record = &self.builder.records[index];
            if record.column_count.is_some() || record.column_width.is_some() {
                return true;
            }
            ancestor = record.parent;
        }
        false
    }

    /// CSS2 §10.3.3: an in-flow block-level box with inline size auto fills the
    /// containing block. That used width does not intrinsically depend on the
    /// box's own contents. The same is not true for floats, atomic inlines,
    /// out-of-flow boxes, tables, or grid items. Column flex items have
    /// a separate stretch proof.
    fn fills_containing_block(&self) -> bool {
        let record = self.record;
        // The root inline box is viewport-sized, so descendant floats cannot narrow it.
        // Other fill-available boxes can be affected by a float in their formatting
        // context; without a same-context proof, any float in the layout tree stays unsafe.
        let beside_float =
            || record.parent.is_some() && self.builder.records.iter().any(|it| it.float.is_some());
        record.width_auto == Some(true)
            && record.float.is_none()
            && self.style.aspect_ratio.is_none()
            && container_fill_margins_absolute_or_auto(self.style)
            && matches!(
                record.position.as_deref(),
                None | Some("static" | "relative" | "sticky")
            )
            && matches!(
                record.display.as_deref(),
                Some("block" | "flow-root" | "list-item" | "flex" | "grid")
            )
            && !self.in_columns()
            && !beside_float()
    }

    fn auto_inline_independent(&self) -> bool {
        let (record, style) = (self.record, self.style);
        if !self.fills_containing_block() {
            return false;
        }
        let Some(parent) = record.parent else {
            return self.definite_input();
        };
        let Some(parent_index) = self.record_index(parent) else {
            return false;
        };
        let Ok(parent_style) = self.builder.tree.style(parent) else {
            return false;
        };
        let parent = &self.builder.records[parent_index];
        let filled = match parent_style.display {
            Display::Flex => column_item_stretches_inline(record, style, parent, parent_style),
            Display::Grid => {
                // CSS Grid §6.6: an item that spans no column with an `auto` minimum has an
                // automatic minimum of zero. In any other column the item has to set a
                // minimum of its own, or its contents count.
                columns_beside_contents(parent_style).is_some_and(|zero_minimum| {
                    self.definite_with(zero_minimum)
                        && stretched_grid_item(
                            self.builder,
                            self.indices,
                            (record, style),
                            (parent, parent_style),
                            zero_minimum,
                        )
                }) && parent.display.as_deref() != Some("inline")
            }
            _ => self.definite_input() && parent.display.as_deref() != Some("inline"),
        };
        filled && self.parent_independent()
    }

    /// Flexbox §9.4: an item that a line of definite height stretches is as high as that line.
    fn auto_block_independent(&self) -> bool {
        let Some(parent) = self.record.parent else {
            return false;
        };
        let Some(index) = self.record_index(parent) else {
            return false;
        };
        self.record.height_auto == Some(true)
            && self.builder.tree.style(parent).is_ok_and(|flex| {
                row_item_stretches_block(self.style, &self.builder.records[index], flex)
            })
            && self.definite_input()
            && self.parent_independent()
    }

    /// Whether the box is the only item of a line and takes all of it. Flexbox §9.7 gives it the
    /// room of the line whatever its contents ask for, because it grows and shrinks as a whole,
    /// and §4.5 gives a scroll container no minimum of its contents.
    fn fills_line_alone(&self) -> bool {
        use taffy::style::ExpandedLengthPercentageAuto as Auto;
        let tree = &self.builder.tree;
        let Some(parent) = self.record.parent else {
            return false;
        };
        let (Ok(flex), Ok(children)) = (tree.style(parent), tree.children(parent)) else {
            return false;
        };
        let margins = match self.axis {
            ContainerAxis::Inline => [self.style.margin.left, self.style.margin.right],
            ContainerAxis::Block => [self.style.margin.top, self.style.margin.bottom],
        };
        let in_line = |node: &NodeId| {
            tree.style(*node).map_or(true, |style| {
                style.position != Position::Absolute && style.display != Display::None
            })
        };
        flex.display == Display::Flex
            && main_axis(flex) == self.axis
            && flex.flex_wrap == FlexWrap::NoWrap
            && self
                .record_index(parent)
                .is_some_and(|index| !atomic_parent_context_unproven(&self.builder.records[index]))
            && children.iter().filter(|node| in_line(node)).count() == 1
            && scrolls_contents(self.record)
            && self.style.position != Position::Absolute
            && self.style.flex_grow >= 1.0
            && self.style.flex_shrink >= 1.0
            && self.style.aspect_ratio.is_none()
            && margins
                .into_iter()
                .all(|margin| matches!(margin.expand(), Auto::Length(_)))
            && self.limits_independent()
            && self.parent_independent()
    }

    fn independent(&self) -> bool {
        use taffy::style::ExpandedDimension;
        if self.fills_line_alone() {
            return true;
        }
        if let Some(basis_proven) = self.flex_basis_independent() {
            return basis_proven && self.definite_input();
        }
        match container_axis_dimension(self.style, self.axis).expand() {
            ExpandedDimension::Length(_) => self.length_independent(),
            ExpandedDimension::Percent(_) => self.percentage_independent(),
            ExpandedDimension::Auto => match self.axis {
                ContainerAxis::Inline => self.auto_inline_independent(),
                ContainerAxis::Block => self.auto_block_independent(),
            },
            _ => false,
        }
    }
}

/// Whether the contents of a box scroll in it on both axes (CSS Overflow 3 §3.1). `clip` makes
/// no scroll container.
fn scrolls_contents(record: &Record) -> bool {
    [&record.overflow_x, &record.overflow_y]
        .into_iter()
        .all(|value| matches!(value.as_deref(), Some("auto" | "scroll" | "hidden")))
}

/// Whether the contents of a scroll container decide nothing about its border box: neither its
/// width nor its height counts them, and they reach no further than its edges. A scrollbar of
/// its own only takes room inside.
pub(in crate::engine) fn scroller_holds_contents(
    builder: &Builder<'_>,
    indices: &BTreeMap<u64, usize>,
    index: usize,
) -> bool {
    let Some(record) = builder.records.get(index) else {
        return false;
    };
    let Ok(style) = builder.tree.style(record.taffy) else {
        return false;
    };
    scrolls_contents(record)
        && [ContainerAxis::Inline, ContainerAxis::Block]
            .into_iter()
            .all(|axis| {
                container_dimension_proven(record, axis)
                    && container_axis_insets_absolute(style, axis)
                    && AxisProof {
                        builder,
                        indices,
                        axis,
                        depth: 0,
                        record,
                        style,
                        parent_independent: OnceCell::new(),
                    }
                    .independent()
            })
}

pub(in crate::engine) fn container_axis_input_independent(
    builder: &Builder<'_>,
    indices: &BTreeMap<u64, usize>,
    index: usize,
    axis: ContainerAxis,
    depth: usize,
) -> bool {
    if depth > 24 {
        return false;
    }
    let Some(record) = builder.records.get(index) else {
        return false;
    };
    // A size, limit or inset that is not decided leaves the size of this box open, and with it
    // the size of everything that is measured by it.
    if !container_dimension_proven(record, axis) {
        return false;
    }
    let gutter_risk = builder.scrollbar_gutter_risks.get(&record.model_id);
    if gutter_risk.copied().unwrap_or_default().axis(axis) {
        return false;
    }
    let Ok(style) = builder.tree.style(record.taffy) else {
        return false;
    };
    if !container_axis_insets_absolute(style, axis) {
        return false;
    }
    // When the containment pass detached this grid, its inline contribution was laid out
    // as empty and then the contents were measured in the final box. That is an actual
    // application of inline-size containment, so the resulting inline geometry may be used.
    if axis == ContainerAxis::Inline && builder.contained.contains(&record.model_id) {
        return true;
    }
    AxisProof {
        builder,
        indices,
        axis,
        depth,
        record,
        style,
        parent_independent: OnceCell::new(),
    }
    .independent()
}

pub(in crate::engine) fn container_type_establishes(
    container_type: Option<&str>,
    axis: ContainerAxis,
) -> bool {
    match container_type {
        Some("size") => true,
        Some("inline-size") => axis == ContainerAxis::Inline,
        _ => false,
    }
}

/// The proof accepts only display values whose validity and principal-box type are
/// both known. CSS has other display forms to which size containment can apply, but
/// an invalid or unsupported keyword must never fall through as if it were a block.
pub(in crate::engine) fn container_display_supports_size_containment(
    display: Option<&str>,
) -> bool {
    matches!(
        display,
        Some(
            "block"
                | "flow-root"
                | "flex"
                | "inline-flex"
                | "grid"
                | "inline-grid"
                | "inline-block"
        )
    )
}
