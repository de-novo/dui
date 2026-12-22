//! Finds container query lengths in styles and marks the ones a pass must resolve later.

use crate::style::{ComputedStyle, container_query_unit};
use dui_core::source_model as sm;

const CONTAINER_QUERY_LENGTH_REASON: &str =
    "container query length requires query-container layout";

pub(super) fn container_layout_property(property: sm::StyleProperty) -> bool {
    use sm::StyleProperty as P;
    matches!(
        property,
        P::Width
            | P::Height
            | P::MinWidth
            | P::MaxWidth
            | P::MinHeight
            | P::MaxHeight
            | P::Top
            | P::Right
            | P::Bottom
            | P::Left
            | P::PaddingTop
            | P::PaddingBottom
            | P::PaddingStart
            | P::PaddingEnd
            | P::MarginTop
            | P::MarginBottom
            | P::MarginStart
            | P::MarginEnd
            | P::Gap
            | P::RowGap
            | P::ColumnGap
            | P::FlexBasis
            | P::ColumnWidth
            | P::BorderWidth
            | P::BorderTopWidth
            | P::BorderRightWidth
            | P::BorderBottomWidth
            | P::BorderLeftWidth
            | P::GridTemplateColumns
            | P::GridColumnMinimum
            | P::GridTemplateRows
            | P::GridAutoColumns
            | P::GridAutoRows
    )
}

pub(in crate::engine) fn sum_has_container_query(length: &sm::LengthSum) -> bool {
    length.terms().iter().any(length_has_container_query)
}

pub(super) fn length_has_container_query(length: &sm::Length) -> bool {
    container_query_unit(length.unit)
}

pub(super) fn grid_track_container_property(property: sm::StyleProperty) -> bool {
    use sm::StyleProperty as P;
    matches!(
        property,
        P::GridTemplateColumns | P::GridTemplateRows | P::GridAutoColumns | P::GridAutoRows
    )
}

fn track_has_container_query(track: &sm::GridTrack) -> bool {
    match track {
        sm::GridTrack::Length(length) => sum_has_container_query(length),
        sm::GridTrack::MinMax(track) => {
            track_has_container_query(&track.min) || track_has_container_query(&track.max)
        }
        sm::GridTrack::Fraction(_) | sm::GridTrack::Keyword(_) => false,
    }
}

pub(in crate::engine) fn value_has_container_query(value: &sm::StyleValue) -> bool {
    match value {
        sm::StyleValue::Length { value, unit } => length_has_container_query(&sm::Length {
            value: *value,
            unit: *unit,
        }),
        sm::StyleValue::Clamp {
            min,
            preferred,
            max,
        } => {
            length_has_container_query(min)
                || length_has_container_query(preferred)
                || length_has_container_query(max)
        }
        sm::StyleValue::LengthExpression { expression } => {
            let mut found = false;
            expression.dimensions(&mut |_, unit| {
                found |= container_query_unit(unit);
            });
            found
        }
        sm::StyleValue::BorderSpacing {
            horizontal,
            vertical,
        } => {
            let mut found = false;
            for expression in [horizontal, vertical] {
                expression.dimensions(&mut |_, unit| {
                    found |= container_query_unit(unit);
                });
            }
            found
        }
        sm::StyleValue::TextShadows { layers } => layers.iter().any(|layer| {
            [&layer.x, &layer.y, &layer.blur]
                .into_iter()
                .any(sum_has_container_query)
        }),
        sm::StyleValue::Token { resolved, .. } => {
            resolved.as_deref().is_some_and(value_has_container_query)
        }
        sm::StyleValue::Unresolved { refinement, .. } => {
            refinement.as_deref().is_some_and(value_has_container_query)
        }
        sm::StyleValue::Tracks { tracks } => tracks.iter().any(track_has_container_query),
        sm::StyleValue::Color { .. }
        | sm::StyleValue::Number { .. }
        | sm::StyleValue::Keyword { .. }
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
        | sm::StyleValue::Position { .. } => false,
    }
}

/// Container-query lengths are layout-dependent even when their cascade winner is exact.
/// Remove them from the first solver pass just like unknown font metrics, keeping the typed
/// value as evidence for the container resolution pass below.
pub(in crate::engine) fn mark_container_query_lengths(style: &mut ComputedStyle) {
    let pending = style
        .values
        .iter()
        .filter(|(property, value)| {
            container_layout_property(**property) && value_has_container_query(value)
        })
        .map(|(property, _)| *property)
        .collect::<Vec<_>>();
    for property in pending {
        let Some(value) = style.values.remove(&property) else {
            continue;
        };
        let name = serde_json::to_string(&property)
            .unwrap_or_else(|_| "style".to_owned())
            .trim_matches('"')
            .to_owned();
        style.unresolved_values.insert(property, value);
        let message = format!("{name}: {CONTAINER_QUERY_LENGTH_REASON}");
        if !style.unresolved.contains(&message) {
            style.unresolved.push(message);
        }
    }
}

pub(in crate::engine) fn container_property_name(property: sm::StyleProperty) -> String {
    serde_json::to_string(&property)
        .unwrap_or_else(|_| "style".to_owned())
        .trim_matches('"')
        .to_owned()
}
