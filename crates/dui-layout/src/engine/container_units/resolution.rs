//! Replaces container query lengths with pixels once their containers have a proven size.

use super::{
    axis::ContainerAxis,
    bases::{container_axis_type_unknown, container_unit_bases},
    length_evidence::{
        container_layout_property, container_property_name, grid_track_container_property,
        length_has_container_query, value_has_container_query,
    },
};
use crate::{
    engine::{
        grid_tracks::{auto_fit_columns, grid_tracks},
        output::LayoutError,
        text_style::border_width_px,
        tree_build::{
            builder::Builder,
            record::{StyleOverrideFacts, record_layout_env},
        },
        zoom::positive_zoom,
    },
    style::{
        ContainerUnitBases, LayoutEnvironment, container_query_unit, length_expression_px,
        value_length_px,
    },
};
use dui_core::source_model as sm;
use std::collections::BTreeMap;
use taffy::{
    AvailableSpace, Direction, NodeId,
    prelude::{Dimension, LengthPercentage, LengthPercentageAuto, Size},
};

fn resolve_container_length(
    length: &sm::Length,
    env: LayoutEnvironment,
    font_size: f64,
    bases: ContainerUnitBases,
) -> Option<f64> {
    if container_query_unit(length.unit) {
        return Some(length.value * bases.unit(length.unit)?);
    }
    if length.unit == sm::LengthUnit::Percent {
        // Percentage bases differ by property and layout state. The existing percentage
        // calculation passes own those cases; do not turn an unknown basis into zero here.
        return None;
    }
    value_length_px(
        &sm::StyleValue::Length {
            value: length.value,
            unit: length.unit,
        },
        env,
        font_size,
        0.0,
    )
}

pub(in crate::engine) fn resolve_container_value(
    value: &sm::StyleValue,
    env: LayoutEnvironment,
    font_size: f64,
    bases: ContainerUnitBases,
) -> Option<f64> {
    match value {
        sm::StyleValue::Length { value, unit } => resolve_container_length(
            &sm::Length {
                value: *value,
                unit: *unit,
            },
            env,
            font_size,
            bases,
        ),
        sm::StyleValue::Clamp {
            min,
            preferred,
            max,
        } => Some(
            resolve_container_length(preferred, env, font_size, bases)?.clamp(
                resolve_container_length(min, env, font_size, bases)?,
                resolve_container_length(max, env, font_size, bases)?,
            ),
        ),
        sm::StyleValue::LengthExpression { expression } => {
            length_expression_px(expression, env, font_size, Some(0.0), Some(bases))
        }
        sm::StyleValue::Token { resolved, .. } => resolved
            .as_deref()
            .and_then(|value| resolve_container_value(value, env, font_size, bases)),
        sm::StyleValue::Unresolved { refinement, .. } => refinement
            .as_deref()
            .and_then(|value| resolve_container_value(value, env, font_size, bases)),
        sm::StyleValue::Color { .. }
        | sm::StyleValue::Number { .. }
        | sm::StyleValue::Keyword { .. }
        | sm::StyleValue::Tracks { .. }
        | sm::StyleValue::GridAreas { .. }
        | sm::StyleValue::GridLine { .. }
        | sm::StyleValue::Transforms { .. }
        | sm::StyleValue::FillLayers { .. }
        | sm::StyleValue::Filters { .. }
        | sm::StyleValue::Image { .. }
        | sm::StyleValue::ClipShape { .. }
        | sm::StyleValue::ScrollbarColor { .. }
        | sm::StyleValue::FontFeatures { .. }
        | sm::StyleValue::FontVariationAxes { .. }
        | sm::StyleValue::DashPattern { .. }
        | sm::StyleValue::NineSlice { .. }
        | sm::StyleValue::ImageSlice { .. }
        | sm::StyleValue::Reflection { .. }
        | sm::StyleValue::TextShadows { .. }
        | sm::StyleValue::BorderSpacing { .. }
        | sm::StyleValue::Position { .. } => None,
    }
}

/// Substitute each container-query track length with its resolved pixel length, keeping
/// fractions, percentages, keywords and other units symbolic for the solver. One
/// unresolvable container length fails the whole track list: a partially substituted
/// template would silently change every track's meaning.
fn resolve_container_tracks(
    value: &sm::StyleValue,
    env: LayoutEnvironment,
    font_size: f64,
    bases: ContainerUnitBases,
) -> Option<Vec<sm::GridTrack>> {
    fn substitute(
        track: &sm::GridTrack,
        env: LayoutEnvironment,
        font_size: f64,
        bases: ContainerUnitBases,
    ) -> Option<sm::GridTrack> {
        Some(match track {
            sm::GridTrack::Length(length) if length_has_container_query(length) => {
                sm::GridTrack::Length(sm::Length {
                    value: resolve_container_length(length, env, font_size, bases)?,
                    unit: sm::LengthUnit::Px,
                })
            }
            sm::GridTrack::Length(length) => sm::GridTrack::Length(length.clone()),
            sm::GridTrack::MinMax(minmax) => sm::GridTrack::MinMax(sm::MinMaxTrack {
                min: Box::new(substitute(&minmax.min, env, font_size, bases)?),
                max: Box::new(substitute(&minmax.max, env, font_size, bases)?),
            }),
            sm::GridTrack::Fraction(fraction) => sm::GridTrack::Fraction(fraction.clone()),
            sm::GridTrack::Keyword(keyword) => sm::GridTrack::Keyword(*keyword),
        })
    }
    let sm::StyleValue::Tracks { tracks } = value else {
        return None;
    };
    tracks
        .iter()
        .map(|track| substitute(track, env, font_size, bases))
        .collect()
}

fn nonpositive_container_length_allowed(property: sm::StyleProperty) -> bool {
    use sm::StyleProperty as P;
    matches!(
        property,
        P::MarginTop
            | P::MarginBottom
            | P::MarginStart
            | P::MarginEnd
            | P::Top
            | P::Right
            | P::Bottom
            | P::Left
    )
}

pub(in crate::engine) fn set_resolved_container_length(
    taffy_style: &mut taffy::Style,
    property: sm::StyleProperty,
    px: f64,
    overrides: StyleOverrideFacts,
) {
    use sm::StyleProperty as P;
    let signed = px as f32;
    let positive = if nonpositive_container_length_allowed(property) {
        signed
    } else {
        px.max(0.0) as f32
    };
    match property {
        P::Width => taffy_style.size.width = Dimension::length(positive),
        P::Height => taffy_style.size.height = Dimension::length(positive),
        P::MinWidth => taffy_style.min_size.width = LengthPercentageAuto::length(positive),
        P::MinHeight => taffy_style.min_size.height = LengthPercentageAuto::length(positive),
        P::MaxWidth => taffy_style.max_size.width = LengthPercentageAuto::length(positive),
        P::MaxHeight => taffy_style.max_size.height = LengthPercentageAuto::length(positive),
        P::FlexBasis => taffy_style.flex_basis = Dimension::length(positive),
        P::GridColumnMinimum if !overrides.grid_template_columns => {
            taffy_style.grid_template_columns =
                auto_fit_columns(LengthPercentage::length(positive));
        }
        P::Top => taffy_style.inset.top = LengthPercentageAuto::length(signed),
        P::Right => taffy_style.inset.right = LengthPercentageAuto::length(signed),
        P::Bottom => taffy_style.inset.bottom = LengthPercentageAuto::length(signed),
        P::Left => taffy_style.inset.left = LengthPercentageAuto::length(signed),
        P::PaddingTop => taffy_style.padding.top = LengthPercentage::length(positive),
        P::PaddingBottom => taffy_style.padding.bottom = LengthPercentage::length(positive),
        P::PaddingStart => {
            if taffy_style.direction == Direction::Rtl {
                taffy_style.padding.right = LengthPercentage::length(positive);
            } else {
                taffy_style.padding.left = LengthPercentage::length(positive);
            }
        }
        P::PaddingEnd => {
            if taffy_style.direction == Direction::Rtl {
                taffy_style.padding.left = LengthPercentage::length(positive);
            } else {
                taffy_style.padding.right = LengthPercentage::length(positive);
            }
        }
        P::MarginTop => taffy_style.margin.top = LengthPercentageAuto::length(signed),
        P::MarginBottom => taffy_style.margin.bottom = LengthPercentageAuto::length(signed),
        P::MarginStart => {
            if taffy_style.direction == Direction::Rtl {
                taffy_style.margin.right = LengthPercentageAuto::length(signed);
            } else {
                taffy_style.margin.left = LengthPercentageAuto::length(signed);
            }
        }
        P::MarginEnd => {
            if taffy_style.direction == Direction::Rtl {
                taffy_style.margin.left = LengthPercentageAuto::length(signed);
            } else {
                taffy_style.margin.right = LengthPercentageAuto::length(signed);
            }
        }
        P::RowGap => taffy_style.gap.height = LengthPercentage::length(positive),
        P::ColumnGap => taffy_style.gap.width = LengthPercentage::length(positive),
        P::Gap => {
            if !overrides.row_gap {
                taffy_style.gap.height = LengthPercentage::length(positive);
            }
            if !overrides.column_gap {
                taffy_style.gap.width = LengthPercentage::length(positive);
            }
        }
        P::BorderWidth => {
            if !overrides.border_top_width {
                taffy_style.border.top =
                    LengthPercentage::length(border_width_px(f64::from(positive)) as f32);
            }
            if !overrides.border_right_width {
                taffy_style.border.right =
                    LengthPercentage::length(border_width_px(f64::from(positive)) as f32);
            }
            if !overrides.border_bottom_width {
                taffy_style.border.bottom =
                    LengthPercentage::length(border_width_px(f64::from(positive)) as f32);
            }
            if !overrides.border_left_width {
                taffy_style.border.left =
                    LengthPercentage::length(border_width_px(f64::from(positive)) as f32);
            }
        }
        P::BorderTopWidth => {
            taffy_style.border.top =
                LengthPercentage::length(border_width_px(f64::from(positive)) as f32)
        }
        P::BorderRightWidth => {
            taffy_style.border.right =
                LengthPercentage::length(border_width_px(f64::from(positive)) as f32)
        }
        P::BorderBottomWidth => {
            taffy_style.border.bottom =
                LengthPercentage::length(border_width_px(f64::from(positive)) as f32)
        }
        P::BorderLeftWidth => {
            taffy_style.border.left =
                LengthPercentage::length(border_width_px(f64::from(positive)) as f32)
        }
        P::ColumnWidth => {}
        _ => {}
    }
}

enum ContainerScanUpdate {
    Length(f64),
    Tracks(Vec<sm::GridTrack>),
}

struct ContainerScan {
    updates: Vec<(
        NodeId,
        sm::StyleProperty,
        ContainerScanUpdate,
        StyleOverrideFacts,
    )>,
}

fn scan_container_query_lengths(builder: &Builder<'_>) -> Result<ContainerScan, LayoutError> {
    let indices: BTreeMap<_, _> = builder
        .records
        .iter()
        .enumerate()
        .map(|(index, record)| (u64::from(record.taffy), index))
        .collect();
    let mut updates = Vec::new();
    for (index, record) in builder.records.iter().enumerate() {
        if record.unresolved_values.is_empty() {
            continue;
        }
        let bases = container_unit_bases(builder, &indices, index)?;
        let env = record_layout_env(builder.env, record);
        let computed_env = env.without_zoom();
        for (property, value) in &record.unresolved_values {
            if !container_layout_property(*property) || !value_has_container_query(value) {
                continue;
            }
            let update = if grid_track_container_property(*property) {
                // Track substitution keeps computed pixels; grid track conversion below
                // applies the element's zoom together with every other track length.
                resolve_container_tracks(value, computed_env, record.font_size, bases)
                    .map(ContainerScanUpdate::Tracks)
            } else {
                // A substituted stand-alone length is installed directly as a used length,
                // so apply zoom once here. Percentage calc terms are outside this proven subset.
                // The typed length-expression arm inside resolve_container_value subsumes
                // calc evaluation; a zoom-less env keeps the resolution in computed space.
                resolve_container_value(value, computed_env, record.font_size, bases)
                    .map(|px| px * positive_zoom(env.zoom))
                    .filter(|px| px.is_finite())
                    .map(ContainerScanUpdate::Length)
            };
            if let Some(update) = update {
                updates.push((record.taffy, *property, update, record.overrides));
            }
        }
    }
    Ok(ContainerScan { updates })
}

fn apply_container_scan(
    builder: &mut Builder<'_>,
    scan: ContainerScan,
) -> Result<usize, LayoutError> {
    let mut changed = Vec::new();
    for (taffy, property, update, overrides) in scan.updates {
        let mut taffy_style = builder
            .tree
            .style(taffy)
            .cloned()
            .map_err(|error| LayoutError(error.to_string()))?;
        let px = match update {
            ContainerScanUpdate::Length(px) => {
                set_resolved_container_length(&mut taffy_style, property, px, overrides);
                Some(px)
            }
            ContainerScanUpdate::Tracks(tracks) => {
                let Some(record) = builder.records.iter().find(|record| record.taffy == taffy)
                else {
                    continue;
                };
                let env = record_layout_env(builder.env, record);
                let value = sm::StyleValue::Tracks { tracks };
                match property {
                    sm::StyleProperty::GridTemplateColumns => {
                        let Some(converted) = grid_tracks(Some(&value), env, record.font_size)
                        else {
                            continue;
                        };
                        taffy_style.grid_template_columns = converted;
                    }
                    sm::StyleProperty::GridTemplateRows => {
                        let Some(converted) = grid_tracks(Some(&value), env, record.font_size)
                        else {
                            continue;
                        };
                        taffy_style.grid_template_rows = converted;
                    }
                    sm::StyleProperty::GridAutoColumns => {
                        let Some(converted) = grid_tracks(Some(&value), env, record.font_size)
                        else {
                            continue;
                        };
                        taffy_style.grid_auto_columns = converted;
                    }
                    sm::StyleProperty::GridAutoRows => {
                        let Some(converted) = grid_tracks(Some(&value), env, record.font_size)
                        else {
                            continue;
                        };
                        taffy_style.grid_auto_rows = converted;
                    }
                    _ => continue,
                }
                None
            }
        };
        builder
            .tree
            .set_style(taffy, taffy_style)
            .map_err(|error| LayoutError(error.to_string()))?;
        changed.push((taffy, property, px));
    }
    let count = changed.len();
    for (taffy, property, px) in changed {
        let Some(record) = builder
            .records
            .iter_mut()
            .find(|record| record.taffy == taffy)
        else {
            continue;
        };
        record.unresolved_values.remove(&property);
        let prefix = format!("{}:", container_property_name(property));
        record
            .unresolved
            .retain(|entry| !entry.starts_with(&prefix));
        let Some(px) = px else {
            continue;
        };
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

fn mark_unproven_container_query_lengths(builder: &mut Builder<'_>) {
    let indices: BTreeMap<_, _> = builder
        .records
        .iter()
        .enumerate()
        .map(|(index, record)| (u64::from(record.taffy), index))
        .collect();
    let type_unknown: Vec<_> = (0..builder.records.len())
        .map(|index| {
            container_axis_type_unknown(&builder.records, &indices, index, ContainerAxis::Inline)
                || container_axis_type_unknown(
                    &builder.records,
                    &indices,
                    index,
                    ContainerAxis::Block,
                )
        })
        .collect();
    for (record, type_unknown) in builder.records.iter_mut().zip(type_unknown) {
        let pending: Vec<_> = record
            .unresolved_values
            .iter()
            .filter(|(property, value)| {
                container_layout_property(**property) && value_has_container_query(value)
            })
            .map(|(property, _)| *property)
            .collect();
        if pending.is_empty() {
            continue;
        }
        let suffix = if type_unknown {
            "an ancestor container-type is unresolved"
        } else {
            "the query-container geometry is not proven"
        };
        for property in pending {
            let message = format!(
                "{}: container query length is unresolved because {suffix}",
                container_property_name(property)
            );
            if !record.unresolved.contains(&message) {
                record.unresolved.push(message);
            }
        }
    }
}

/// Resolve container-query lengths after a first solver pass has produced query-container
/// content boxes. Resolution is iterative because a container's own padding or border can use
/// units relative to an outer container; each successful outer resolution can prove the next
/// nested container's content box. The bounded loop leaves unresolved evidence in place when
/// that proof chain does not converge.
pub(in crate::engine) fn resolve_container_query_lengths(
    builder: &mut Builder<'_>,
    root: NodeId,
    available: Size<AvailableSpace>,
) -> Result<(), LayoutError> {
    for _ in 0..8 {
        let scan = scan_container_query_lengths(builder)?;
        if scan.updates.is_empty() {
            break;
        }
        apply_container_scan(builder, scan)?;
        builder.compute_layout(root, available)?;
    }
    mark_unproven_container_query_lengths(builder);
    Ok(())
}
