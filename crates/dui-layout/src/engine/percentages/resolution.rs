//! Replaces percentage expressions and percentage heights once their basis is proven.

use super::{
    bases::{
        PercentageBasisAxis, PercentageContainingBases, independent_content_height,
        percentage_basis_axis, percentage_containing_bases,
    },
    flex_items::{flex_main_axis_item, hold_items_around, runs_along},
};
use crate::{
    engine::{
        container_units::{
            bases::container_unit_bases, length_evidence::container_property_name,
            resolution::set_resolved_container_length,
        },
        output::{LayoutError, Size2},
        root_sizing::RootPercentageBases,
        style_values::style_value_length_expression,
        tree_build::{
            builder::Builder,
            record::{Record, StyleOverrideFacts, record_layout_env},
        },
    },
    style::length_expression_px,
};
use dui_core::source_model as sm;
use std::collections::{BTreeMap, BTreeSet};
use taffy::{
    AvailableSpace, NodeId,
    prelude::{Dimension, Display, Size},
};

fn pending_flow_height(record: &Record) -> Option<&sm::LengthExpressionNode> {
    if record.unresolved_values.is_empty()
        || matches!(record.position.as_deref(), Some("absolute" | "fixed"))
        || record
            .unresolved
            .iter()
            .any(|s| s.starts_with("position:") || s.starts_with("display:"))
    {
        return None;
    }
    style_value_length_expression(record.unresolved_values.get(&sm::StyleProperty::Height)?)
        .filter(|expression| expression.contains_percentage())
}

// Records are built children first. Resolve outer heights first so a nested
// calculation can use a resolved height without a speculative layout pass.
pub(in crate::engine) fn resolve_flow_heights(
    builder: &mut Builder<'_>,
) -> Result<BTreeMap<u64, f64>, LayoutError> {
    let mut bases = BTreeMap::new();
    if !builder
        .records
        .iter()
        .any(|record| pending_flow_height(record).is_some())
    {
        return Ok(bases);
    }
    let indices: BTreeMap<_, _> = builder
        .records
        .iter()
        .enumerate()
        .map(|(i, r)| (u64::from(r.taffy), i))
        .collect();
    for i in (0..builder.records.len()).rev() {
        let record = &builder.records[i];
        let Some(text) = pending_flow_height(record) else {
            continue;
        };
        let Some(parent) = record
            .parent
            .and_then(|id| indices.get(&u64::from(id)))
            .map(|&idx| &builder.records[idx])
        else {
            continue;
        };
        let style_for = |r: &Record| {
            builder
                .tree
                .style(r.taffy)
                .map_err(|e| LayoutError(e.to_string()))
        };
        let parent_style = style_for(parent)?;
        let indefinite_flex_main_size = runs_along(parent_style, true);
        // An item of a column with a height has its own only after the layout, and the share
        // would hold it at the height it asks for.
        let negotiated = match parent.parent.map(|column| builder.tree.style(column)) {
            Some(Ok(column)) => runs_along(column, true) && !column.size.height.is_auto(),
            _ => false,
        };
        // A flex/grid ancestor of the parent can stretch or flex the parent away from
        // its specified height. That does not make the specified input circular here:
        // the post-layout check below compares the parent's used content height with
        // this basis and retries with the calculation unresolved if flex negotiation
        // disproved it.
        if parent_style.display == Display::Grid || indefinite_flex_main_size || negotiated {
            continue;
        }
        let Some(basis) = independent_content_height(parent, parent_style) else {
            continue;
        };
        // Suppressed subtrees have no containing box to compare against.
        let mut cursor = Some(record);
        let mut hidden = false;
        while let Some(ancestor) = cursor {
            if style_for(ancestor)?.display == Display::None {
                hidden = true;
                break;
            }
            cursor = ancestor
                .parent
                .and_then(|id| indices.get(&u64::from(id)))
                .map(|&idx| &builder.records[idx]);
        }
        if hidden {
            continue;
        }
        let env = record_layout_env(builder.env, record);
        let Some(px) = length_expression_px(text, env, record.font_size, Some(basis), None) else {
            continue;
        };
        let height = px.max(0.0) as f32;
        if !height.is_finite() {
            continue;
        }
        bases.insert(u64::from(parent.taffy), basis);
        let mut style = style_for(record)?.clone();
        style.size.height = Dimension::length(height);
        builder
            .tree
            .set_style(record.taffy, style)
            .map_err(|e| LayoutError(e.to_string()))?;
        let record = &mut builder.records[i];
        record.height_auto = Some(false);
        record.unresolved_values.remove(&sm::StyleProperty::Height);
        record
            .unresolved
            .retain(|entry| !entry.starts_with("height:"));
    }
    Ok(bases)
}

/// How many boxes with percentage expressions can stand in each other: each pass settles one.
const MOST_PASSES: usize = 32;

struct PercentageExpressionScan {
    updates: Vec<(NodeId, sm::StyleProperty, f64, StyleOverrideFacts, f64)>,
}

/// Whether a property acts on the width of its box; the others act on the height.
fn changes_width(property: sm::StyleProperty) -> bool {
    use sm::StyleProperty as P;
    !matches!(
        property,
        P::Height
            | P::MinHeight
            | P::MaxHeight
            | P::Top
            | P::Bottom
            | P::PaddingTop
            | P::PaddingBottom
            | P::MarginTop
            | P::MarginBottom
            | P::BorderTopWidth
            | P::BorderBottomWidth
            | P::RowGap
    )
}

fn scan_percentage_length_expressions(
    builder: &Builder<'_>,
    viewport: Size2,
    root_bases: RootPercentageBases,
) -> Result<PercentageExpressionScan, LayoutError> {
    let indices: BTreeMap<_, _> = builder
        .records
        .iter()
        .enumerate()
        .map(|(index, record)| (u64::from(record.taffy), index))
        .collect();
    let mut updates = Vec::new();
    let mut changing = BTreeSet::new();
    for (index, record) in builder.records.iter().enumerate() {
        if record.unresolved_values.is_empty() {
            continue;
        }
        let containing = percentage_containing_bases(builder, index, viewport, root_bases)?;
        let container_bases = container_unit_bases(builder, &indices, index)?;
        let env = record_layout_env(builder.env, record);
        for (property, value) in &record.unresolved_values {
            let Some(expression) = style_value_length_expression(value) else {
                continue;
            };
            if !expression.contains_percentage() {
                continue;
            }
            let Some(axis) = percentage_basis_axis(builder, index, *property) else {
                continue;
            };
            let percent_base = match axis {
                PercentageBasisAxis::Width => containing.width,
                PercentageBasisAxis::Height => containing.height,
            };
            let Some(percent_base) = percent_base.filter(|basis| basis.is_finite()) else {
                continue;
            };
            let Some(px) = length_expression_px(
                expression,
                env,
                record.font_size,
                Some(percent_base),
                Some(container_bases),
            ) else {
                continue;
            };
            changing.insert((index, changes_width(*property)));
            updates.push((
                index,
                axis,
                (record.taffy, *property, px, record.overrides, percent_base),
            ));
        }
    }
    // A percentage refers to the size its containing box ends up with, so a box waits for the
    // boxes around it whose own size on that axis is about to change, and for those beside
    // them that share a flex box with them.
    let parent = |index: usize| {
        let parent = builder.records[index].parent?;
        indices.get(&u64::from(parent)).copied()
    };
    let changing_inside: BTreeSet<_> = changing
        .iter()
        .filter_map(|&(index, width)| Some((parent(index)?, width)))
        .collect();
    let unsettled = |above: usize, width: bool| {
        changing.contains(&(above, width))
            || flex_main_axis_item(builder, above, !width)
                && parent(above).is_some_and(|flex| changing_inside.contains(&(flex, width)))
    };
    let updates = updates
        .into_iter()
        .filter(|(index, axis, _)| {
            let width = matches!(axis, PercentageBasisAxis::Width);
            !std::iter::successors(parent(*index), |&above| parent(above))
                .any(|above| unsettled(above, width))
        })
        .map(|(_, _, update)| update)
        .collect();
    Ok(PercentageExpressionScan { updates })
}

fn apply_percentage_expression_scan(
    builder: &mut Builder<'_>,
    scan: PercentageExpressionScan,
    insets: &mut Vec<AppliedInset>,
) -> Result<usize, LayoutError> {
    let mut changed = Vec::new();
    for (taffy, property, ..) in &scan.updates {
        use sm::StyleProperty as P;
        let height = matches!(property, P::Height | P::MinHeight | P::MaxHeight);
        if height || changes_width(*property) {
            hold_items_around(builder, *taffy, height)?;
        }
    }
    for (taffy, property, px, overrides, basis) in scan.updates {
        let mut taffy_style = builder
            .tree
            .style(taffy)
            .cloned()
            .map_err(|error| LayoutError(error.to_string()))?;
        set_resolved_container_length(&mut taffy_style, property, px, overrides);
        builder
            .tree
            .set_style(taffy, taffy_style)
            .map_err(|error| LayoutError(error.to_string()))?;
        changed.push((taffy, property, px, basis));
    }
    let count = changed.len();
    for (taffy, property, px, basis) in changed {
        let Some((index, record)) = builder
            .records
            .iter_mut()
            .enumerate()
            .find(|(_, record)| record.taffy == taffy)
        else {
            continue;
        };
        use sm::StyleProperty as P;
        let value = record.unresolved_values.remove(&property);
        if matches!(property, P::Left | P::Right | P::Top | P::Bottom)
            && matches!(record.position.as_deref(), Some("absolute" | "fixed"))
            && (px as f32).is_finite()
            && let Some(sm::StyleValue::LengthExpression { expression }) = value
        {
            insets.push(AppliedInset {
                index,
                property,
                basis,
                expression,
            });
        }
        let prefix = format!("{}:", container_property_name(property));
        record
            .unresolved
            .retain(|entry| !entry.starts_with(&prefix));
        if property == sm::StyleProperty::ColumnWidth {
            record.column_width = Some(px.max(0.0));
        }
        if property == sm::StyleProperty::ColumnGap
            || (property == sm::StyleProperty::Gap && !record.overrides.column_gap)
        {
            record.column_gap = Some(px.max(0.0));
        }
    }
    Ok(count)
}

struct AppliedInset {
    index: usize,
    property: sm::StyleProperty,
    basis: f64,
    expression: sm::LengthExpressionNode,
}

impl AppliedInset {
    fn still_resolved(&self, bases: PercentageContainingBases) -> bool {
        let current = if changes_width(self.property) {
            bases.width
        } else {
            bases.height
        };
        self.basis.is_finite() && current == Some(self.basis)
    }

    /// The final pass can change the size of the containing block.
    fn record(self, builder: &mut Builder<'_>, viewport: Size2, root_bases: RootPercentageBases) {
        let Ok(bases) = percentage_containing_bases(builder, self.index, viewport, root_bases)
        else {
            return;
        };
        if self.still_resolved(bases) {
            let found = builder.records[self.index]
                .resolved_insets
                .get_or_insert_default();
            std::sync::Arc::make_mut(found).insert(self.property, self.expression);
        }
    }
}

/// Resolve typed length expressions whose percentage basis is proven by CSS2 §10.1,
/// §10.3.7 and §10.5. Resolution is iterative: proving an outer size can prove the
/// containing-block basis of a nested expression. A bounded scan leaves the typed
/// value unresolved when that proof chain does not become available.
pub(in crate::engine) fn resolve_percentage_length_expressions(
    builder: &mut Builder<'_>,
    root: NodeId,
    available: Size<AvailableSpace>,
    viewport: Size2,
    root_bases: RootPercentageBases,
) -> Result<(), LayoutError> {
    let mut insets = Vec::new();
    for _ in 0..MOST_PASSES {
        let scan = scan_percentage_length_expressions(builder, viewport, root_bases)?;
        if scan.updates.is_empty() {
            break;
        }
        apply_percentage_expression_scan(builder, scan, &mut insets)?;
        builder.compute_layout(root, available)?;
    }
    for inset in insets {
        inset.record(builder, viewport, root_bases);
    }
    Ok(())
}

#[test]
fn resolved_insets_require_a_present_unchanged_basis_on_their_own_axis() {
    use sm::StyleProperty as P;
    let mut inset = AppliedInset {
        index: 0,
        property: P::Top,
        basis: 240.0,
        expression: sm::LengthExpressionNode::Dimension {
            value: 25.0,
            unit: sm::LengthUnit::Percent,
        },
    };
    let mut bases = PercentageContainingBases {
        width: Some(240.0),
        height: None,
    };
    assert!(!inset.still_resolved(bases));
    bases.height = Some(160.0);
    assert!(!inset.still_resolved(bases));
    inset.property = P::Right;
    assert!(inset.still_resolved(bases));
    bases.width = None;
    assert!(!inset.still_resolved(bases));
    inset.basis = f64::INFINITY;
    bases.width = Some(f64::INFINITY);
    assert!(!inset.still_resolved(bases));
}
