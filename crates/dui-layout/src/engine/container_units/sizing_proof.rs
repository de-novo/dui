//! Proves that the size of a query container does not depend on its contents.

use super::axis::ContainerAxis;
use crate::engine::{
    tree_build::{
        builder::Builder,
        record::{Record, record_geometry_unproven},
    },
    writing_mode::WritingModeOrientation,
};
use dui_core::source_model as sm;
use std::collections::BTreeMap;
use taffy::{
    NodeId,
    prelude::{
        Dimension, Display, FlexDirection, FlexWrap, GridAutoFlow, LengthPercentageAuto, Style,
    },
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
/// across its line (`zero_minimum`).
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
    let maximum = container_axis_maximum(style, axis).expand();
    if !matches!(minimum, Auto::Length(_) | Auto::Auto)
        || !matches!(maximum, Auto::Length(_) | Auto::Auto)
    {
        return false;
    }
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

/// On a flex item's main axis, `flex-basis` overrides the preferred size. An absolute
/// basis is independent of the item's contents. A percentage basis is independent when
/// the flex container's own main-axis input is proven independent of its contents; it
/// stays unproven otherwise because an indefinite row can fall back to content sizing.
/// `auto` falls through to the width or height input and content-based bases stay unproven.
fn container_flex_basis_override(
    builder: &Builder<'_>,
    indices: &BTreeMap<u64, usize>,
    index: usize,
    axis: ContainerAxis,
    depth: usize,
) -> Option<bool> {
    let record = builder.records.get(index)?;
    let parent = record.parent?;
    let parent_style = builder.tree.style(parent).ok()?;
    if parent_style.display != Display::Flex {
        return None;
    }
    if axis != main_axis(parent_style) {
        return None;
    }
    let style = builder.tree.style(record.taffy).ok()?;
    match style.flex_basis.expand() {
        taffy::style::ExpandedDimension::Auto => None,
        taffy::style::ExpandedDimension::Length(_) => Some(true),
        taffy::style::ExpandedDimension::Percent(_) => {
            indices.get(&u64::from(parent)).map(|&parent_index| {
                container_axis_input_independent(builder, indices, parent_index, axis, depth + 1)
            })
        }
        _ => Some(false),
    }
}

/// Flexbox §§4.5, 9.4: a single line takes the definite cross size of its
/// container. Stretch fills that line minus fixed margins, clamped by the
/// item's limits. The content-based automatic minimum applies only on the
/// main axis. Never use the measured line itself to prove its input.
fn column_item_stretches_inline(
    record: &Record,
    style: &Style,
    parent: &Record,
    flex: &Style,
) -> bool {
    use taffy::style::{AlignItemsKeyword, ExpandedLengthPercentageAuto as Auto};
    matches!(
        flex.flex_direction,
        FlexDirection::Column | FlexDirection::ColumnReverse
    ) && flex.flex_wrap == FlexWrap::NoWrap
        && matches!(
            style.align_self.unwrap_or(flex.align_items).keyword(),
            AlignItemsKeyword::Stretch | AlignItemsKeyword::Normal
        )
        && [style.margin.left, style.margin.right]
            .into_iter()
            .all(|v| matches!(v.expand(), Auto::Length(_)))
        && [style.min_size.width, style.max_size.width]
            .into_iter()
            .all(|v| matches!(v.expand(), Auto::Auto | Auto::Length(_)))
        // With no ratio or inline gutter feedback, the item's block limits
        // cannot change the single line's definite cross size (Flexbox §9.4).
        // The caller has already rejected inline scrollbar risk.
        && !record.unresolved.iter().any(|entry| {
            use sm::StyleProperty as P;
            match crate::unresolved_entry_property(entry) {
                Some(P::Height | P::MinHeight | P::MaxHeight) if style.aspect_ratio.is_none() => false,
                property => property.is_none_or(crate::property_affects_geometry),
            }
        })
        && !record_geometry_unproven(parent)
        && !atomic_parent_context_unproven(parent)
        && parent.display.as_deref() == Some("flex")
        && flex.aspect_ratio.is_none()
}

/// Grid §§7.2, 8.5, 12.7: auto placement in row order cannot create
/// implicit columns here. With a definite grid width, fixed gaps and zero
/// track minima, no item's intrinsic contribution can change its area.
fn stretched_fractional_grid_item(
    builder: &Builder<'_>,
    indices: &BTreeMap<u64, usize>,
    item: &Record,
    style: &Style,
    parent: &Record,
    grid: &Style,
) -> bool {
    use taffy::style::{AlignItemsKeyword, ExpandedLengthPercentageAuto as Auto};
    grid.grid_auto_flow == GridAutoFlow::Row
        && grid.grid_template_areas.is_none()
        && !grid.grid_template_columns.is_empty()
        && grid
            .grid_template_columns
            .iter()
            .all(|track| *track == taffy::style_helpers::flex(1.))
        && matches!(
            grid.gap.width.expand(),
            taffy::style::ExpandedLengthPercentage::Length(_)
        )
        && matches!(
            style.justify_self.unwrap_or(grid.justify_items).keyword(),
            AlignItemsKeyword::Stretch | AlignItemsKeyword::Normal
        )
        && [style.margin.left, style.margin.right]
            .into_iter()
            .all(|v| matches!(v.expand(), Auto::Length(_)))
        && container_dimension_proven(item, ContainerAxis::Inline)
        && container_dimension_proven(parent, ContainerAxis::Inline)
        && !record_geometry_unproven(parent)
        && !record_geometry_unproven(item)
        && !atomic_parent_context_unproven(parent)
        && builder.tree.children(parent.taffy).is_ok_and(|children| {
            children.into_iter().all(|child| {
                indices
                    .get(&u64::from(child))
                    .is_some_and(|&i| !record_geometry_unproven(&builder.records[i]))
                    && builder.tree.style(child).is_ok_and(|s| {
                        s.grid_column == Default::default() && s.grid_row == Default::default()
                    })
            })
        })
}

/// The proof that the size of one box along an axis does not depend on its contents.
struct AxisProof<'a, 'b> {
    builder: &'a Builder<'b>,
    indices: &'a BTreeMap<u64, usize>,
    axis: ContainerAxis,
    depth: usize,
    record: &'a Record,
    style: &'a Style,
}

impl AxisProof<'_, '_> {
    fn definite_input(&self) -> bool {
        let minimum = (self.axis, self.across_the_line());
        container_definite_input_proven(self.builder, self.record, self.style, minimum)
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
    fn parent_independent(&self, parent_index: usize) -> bool {
        container_axis_input_independent(
            self.builder,
            self.indices,
            parent_index,
            self.axis,
            self.depth + 1,
        )
    }

    /// A length can also be a substituted intrinsic, multicol, or other post-pass
    /// size. Only an explicit non-auto input (or the viewport-sized root inline
    /// box) is a definite input rather than a content-dependent used size.
    fn length_independent(&self) -> bool {
        let explicit = container_axis_auto(self.record, self.axis) == Some(false)
            || (self.axis == ContainerAxis::Inline && self.record.parent.is_none());
        explicit && self.definite_input()
    }

    fn percentage_independent(&self) -> bool {
        let record = self.record;
        if matches!(record.position.as_deref(), Some("absolute" | "fixed")) {
            return false;
        }
        let definite = self.definite_input();
        let Some(parent) = record.parent else {
            return definite;
        };
        let Some(parent_index) = self.record_index(parent) else {
            return false;
        };
        let parent_style = self.builder.tree.style(parent).ok();
        if !definite {
            return false;
        }
        // Grid item percentages resolve against their grid area, not simply the grid
        // container's content box. An auto or content-sized track can feed the item's
        // own contents back into that area, so only a separately proven track sizing
        // rule could use this input. That proof does not exist yet.
        if parent_style.is_some_and(|parent_style| parent_style.display == Display::Grid) {
            return false;
        }
        // A percentage input is definite only when the containing block's axis is
        // itself independent.
        self.parent_independent(parent_index)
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
                // automatic minimum of zero, and these columns all have a minimum of zero.
                container_definite_input_proven(self.builder, record, style, (self.axis, true))
                    && stretched_fractional_grid_item(
                        self.builder,
                        self.indices,
                        record,
                        style,
                        parent,
                        parent_style,
                    )
                    && parent.display.as_deref() != Some("inline")
            }
            _ => self.definite_input() && parent.display.as_deref() != Some("inline"),
        };
        filled && self.parent_independent(parent_index)
    }
}

pub(in crate::engine) fn container_axis_input_independent(
    builder: &Builder<'_>,
    indices: &BTreeMap<u64, usize>,
    index: usize,
    axis: ContainerAxis,
    depth: usize,
) -> bool {
    use taffy::style::ExpandedDimension;
    if depth > 24 {
        return false;
    }
    let Some(record) = builder.records.get(index) else {
        return false;
    };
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
    let proof = AxisProof {
        builder,
        indices,
        axis,
        depth,
        record,
        style,
    };
    if let Some(basis_proven) = container_flex_basis_override(builder, indices, index, axis, depth)
    {
        return basis_proven && proof.definite_input();
    }
    match container_axis_dimension(style, axis).expand() {
        ExpandedDimension::Length(_) => proof.length_independent(),
        ExpandedDimension::Percent(_) => proof.percentage_independent(),
        ExpandedDimension::Auto if axis == ContainerAxis::Inline => proof.auto_inline_independent(),
        _ => false,
    }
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
