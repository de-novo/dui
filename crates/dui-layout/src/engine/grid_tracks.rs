//! Turns grid tracks, template areas and item placements into solver values.

use super::style_values::{length, number};
use crate::style::LayoutEnvironment;
use dui_core::source_model as sm;
use std::collections::BTreeMap;
use taffy::{
    GridPlacement, MaxTrackSizingFunction, MinTrackSizingFunction, RepetitionCount,
    TrackSizingFunction,
    prelude::{FromFr, LengthPercentage, Line, TaffyAuto, TaffyMaxContent, TaffyMinContent},
    style_helpers::{flex, line, minmax, repeat, span},
};

fn grid_track_length(
    length: &sm::LengthSum,
    env: LayoutEnvironment,
    font_size: f64,
) -> Option<LengthPercentage> {
    match length.single() {
        Some(sm::Length {
            value,
            unit: sm::LengthUnit::Percent,
        }) => Some(LengthPercentage::percent((value / 100.0) as f32)),
        _ if crate::length_sum::adds_percentage(length) => None,
        _ => crate::length_sum::px(length, env, font_size, 0.0)
            .map(|px| LengthPercentage::length(px.max(0.0) as f32)),
    }
}

fn min_grid_track(
    track: &sm::GridTrack,
    env: LayoutEnvironment,
    font_size: f64,
) -> Option<MinTrackSizingFunction> {
    Some(match track {
        sm::GridTrack::Length(length) => grid_track_length(length, env, font_size)?.into(),
        sm::GridTrack::Keyword(sm::GridTrackKeyword::Auto) => MinTrackSizingFunction::AUTO,
        sm::GridTrack::Keyword(sm::GridTrackKeyword::MinContent) => {
            MinTrackSizingFunction::MIN_CONTENT
        }
        sm::GridTrack::Keyword(sm::GridTrackKeyword::MaxContent) => {
            MinTrackSizingFunction::MAX_CONTENT
        }
        sm::GridTrack::Fraction(_) | sm::GridTrack::MinMax(_) => return None,
    })
}

fn max_grid_track(
    track: &sm::GridTrack,
    env: LayoutEnvironment,
    font_size: f64,
) -> Option<MaxTrackSizingFunction> {
    Some(match track {
        sm::GridTrack::Length(length) => grid_track_length(length, env, font_size)?.into(),
        sm::GridTrack::Fraction(fraction) => MaxTrackSizingFunction::from_fr(fraction.fr),
        sm::GridTrack::Keyword(sm::GridTrackKeyword::Auto) => MaxTrackSizingFunction::AUTO,
        sm::GridTrack::Keyword(sm::GridTrackKeyword::MinContent) => {
            MaxTrackSizingFunction::MIN_CONTENT
        }
        sm::GridTrack::Keyword(sm::GridTrackKeyword::MaxContent) => {
            MaxTrackSizingFunction::MAX_CONTENT
        }
        sm::GridTrack::MinMax(_) => return None,
    })
}

fn grid_track(
    track: &sm::GridTrack,
    env: LayoutEnvironment,
    font_size: f64,
) -> Option<TrackSizingFunction> {
    Some(match track {
        sm::GridTrack::MinMax(minmax_track) => minmax(
            min_grid_track(&minmax_track.min, env, font_size)?,
            max_grid_track(&minmax_track.max, env, font_size)?,
        ),
        // CSS Grid §7.2: a bare flexible track has an automatic minimum.
        // The flex() helper instead gives it a fixed zero minimum.
        sm::GridTrack::Fraction(fraction) => minmax(
            MinTrackSizingFunction::AUTO,
            MaxTrackSizingFunction::from_fr(fraction.fr),
        ),
        sm::GridTrack::Keyword(sm::GridTrackKeyword::Auto) => TrackSizingFunction::AUTO,
        sm::GridTrack::Keyword(sm::GridTrackKeyword::MinContent) => {
            TrackSizingFunction::MIN_CONTENT
        }
        sm::GridTrack::Keyword(sm::GridTrackKeyword::MaxContent) => {
            TrackSizingFunction::MAX_CONTENT
        }
        sm::GridTrack::Length(length) => grid_track_length(length, env, font_size)?.into(),
    })
}

pub(super) fn grid_tracks<T: From<TrackSizingFunction>>(
    value: Option<&sm::StyleValue>,
    env: LayoutEnvironment,
    font_size: f64,
) -> Option<Vec<T>> {
    let sm::StyleValue::Tracks { tracks } = value? else {
        return None;
    };
    tracks
        .iter()
        .map(|track| grid_track(track, env, font_size).map(T::from))
        .collect()
}

pub(super) fn auto_fit_grid_tracks(
    value: Option<&sm::StyleValue>,
    env: LayoutEnvironment,
    font_size: f64,
) -> Option<Vec<taffy::GridTemplateComponent<String>>> {
    match value? {
        sm::StyleValue::Keyword { value } if value == "single" => Some(vec![flex(1.0)]),
        minimum => length(env, font_size, Some(minimum)).map(auto_fit_columns),
    }
}

/// `repeat(auto-fit, minmax(<minimum>, 1fr))`.
pub(super) fn auto_fit_columns(
    minimum: LengthPercentage,
) -> Vec<taffy::GridTemplateComponent<String>> {
    vec![repeat(
        RepetitionCount::AutoFit,
        vec![minmax(minimum.into(), MaxTrackSizingFunction::from_fr(1.0))],
    )]
}

pub(super) fn grid_template_areas_style(
    value: Option<&sm::StyleValue>,
) -> Option<taffy::GridTemplateAreas<String>> {
    match value? {
        sm::StyleValue::GridAreas { rows } => {
            let rects = sm::grid_template_area_rects(rows).ok()?;
            let areas = rects
                .into_iter()
                .map(|(name, bounds)| taffy::GridTemplateArea {
                    name,
                    row_start: bounds.row_start,
                    row_end: bounds.row_end,
                    column_start: bounds.column_start,
                    column_end: bounds.column_end,
                })
                .collect();
            Some(taffy::GridTemplateAreas {
                areas,
                row_count: rows.len() as u16,
                column_count: rows.first().map_or(0, Vec::len) as u16,
            })
        }
        sm::StyleValue::Token { resolved, .. } => grid_template_areas_style(resolved.as_deref()),
        sm::StyleValue::Keyword { .. }
        | sm::StyleValue::Length { .. }
        | sm::StyleValue::Clamp { .. }
        | sm::StyleValue::LengthExpression { .. }
        | sm::StyleValue::Color { .. }
        | sm::StyleValue::Number { .. }
        | sm::StyleValue::Tracks { .. }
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
        | sm::StyleValue::Position { .. }
        | sm::StyleValue::Unresolved { .. } => None,
    }
}

fn grid_placement_from_value(value: Option<&sm::StyleValue>) -> Option<GridPlacement<String>> {
    match value? {
        sm::StyleValue::Number { value } if *value != 0.0 && value.is_finite() => Some(line(
            value.round().clamp(i16::MIN as f64, i16::MAX as f64) as i16,
        )),
        sm::StyleValue::Keyword { value } if value == "auto" => Some(GridPlacement::Auto),
        sm::StyleValue::Keyword { value } => {
            let count = value
                .strip_prefix("span ")
                .and_then(|rest| rest.trim().parse::<u16>().ok())
                .filter(|count| *count >= 1)?;
            Some(span(count))
        }
        sm::StyleValue::GridLine {
            name,
            index,
            span: is_span,
        } => {
            if *is_span {
                let count = index.unwrap_or(1).clamp(1, i32::from(u16::MAX)) as u16;
                Some(GridPlacement::NamedSpan(name.clone(), count))
            } else {
                // Taffy 0.16.1 represents a bare `<custom-ident>` as `NamedLine(name, 0)`:
                // it first resolves `<name>-start` / `<name>-end` from named grid areas,
                // then falls back to the first named line (CSS Grid 1 §8.3).
                let idx = index
                    .unwrap_or(0)
                    .clamp(i32::from(i16::MIN), i32::from(i16::MAX))
                    as i16;
                Some(GridPlacement::NamedLine(name.clone(), idx))
            }
        }
        sm::StyleValue::Token { resolved, .. } => grid_placement_from_value(resolved.as_deref()),
        sm::StyleValue::Length { .. }
        | sm::StyleValue::Clamp { .. }
        | sm::StyleValue::LengthExpression { .. }
        | sm::StyleValue::Color { .. }
        | sm::StyleValue::Number { .. }
        | sm::StyleValue::Tracks { .. }
        | sm::StyleValue::GridAreas { .. }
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
        | sm::StyleValue::Position { .. }
        | sm::StyleValue::Unresolved { .. } => None,
    }
}

pub(super) fn grid_item_placement(
    values: &BTreeMap<sm::StyleProperty, sm::StyleValue>,
    start: sm::StyleProperty,
    end: sm::StyleProperty,
    span_property: sm::StyleProperty,
) -> Line<GridPlacement<String>> {
    let start_placement = grid_placement_from_value(values.get(&start));
    let end_placement = grid_placement_from_value(values.get(&end));
    let start_is_span = matches!(
        start_placement,
        Some(GridPlacement::Span(_) | GridPlacement::NamedSpan(_, _))
    );
    let end_is_span = matches!(
        end_placement,
        Some(GridPlacement::Span(_) | GridPlacement::NamedSpan(_, _))
    );
    let start_is_definite = matches!(
        start_placement,
        Some(GridPlacement::Line(_) | GridPlacement::NamedLine(_, _))
    );
    let end_is_definite = matches!(
        end_placement,
        Some(GridPlacement::Line(_) | GridPlacement::NamedLine(_, _))
    );
    let fallback_span = (!start_is_span && !end_is_span)
        .then(|| {
            number(values, span_property)
                .filter(|span| *span > 0.0 && span.is_finite())
                .map(|span| span.round().clamp(1.0, u16::MAX as f64) as u16)
        })
        .flatten();
    let start_side_span = fallback_span.is_some() && end_is_definite && !start_is_definite;
    let end_side_span =
        fallback_span.is_some() && !start_side_span && !(start_is_definite && end_is_definite);
    Line {
        start: if start_side_span {
            span(fallback_span.unwrap_or(1))
        } else {
            start_placement.unwrap_or(GridPlacement::Auto)
        },
        end: if start_side_span {
            end_placement.unwrap_or(GridPlacement::Auto)
        } else if end_side_span {
            span(fallback_span.unwrap_or(1))
        } else {
            end_placement.unwrap_or(GridPlacement::Auto)
        },
    }
}

#[cfg(test)]
mod tests {
    use super::grid_track;
    use crate::style::{FontUnitMetrics, LayoutEnvironment};
    use dui_core::source_model as sm;
    use taffy::{MaxTrackSizingFunction, MinTrackSizingFunction, style_helpers::minmax};

    #[test]
    fn grid_minmax_tracks_preserve_minimum_and_fraction() {
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            viewport_gutter: 0.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        let track = sm::GridTrack::MinMax(sm::MinMaxTrack {
            min: Box::new(sm::GridTrack::Length(
                sm::Length {
                    value: 120.0,
                    unit: sm::LengthUnit::Px,
                }
                .into(),
            )),
            max: Box::new(sm::GridTrack::Fraction(sm::FractionTrack { fr: 2.0 })),
        });
        let converted = grid_track(&track, env, 16.0).expect("grid track");
        assert_eq!(
            converted,
            minmax(
                MinTrackSizingFunction::length(120.0),
                MaxTrackSizingFunction::fr(2.0),
            )
        );
    }
}
