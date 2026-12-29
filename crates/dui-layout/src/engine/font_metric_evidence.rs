//! Marks lengths whose font metric the measurer does not know.

use crate::style::{ComputedStyle, FontUnitMetrics, RootFontUnits};
use dui_core::source_model as sm;

fn length_metric_unknown(length: &sm::Length, font: FontUnitMetrics) -> bool {
    match length.unit {
        sm::LengthUnit::Ch => font.ch.is_none(),
        sm::LengthUnit::Ex => font.ex.is_none(),
        sm::LengthUnit::Cap => font.cap.is_none(),
        sm::LengthUnit::Ic => font.ic.is_none(),
        sm::LengthUnit::Lh => font.lh.is_none(),
        sm::LengthUnit::Rlh => font.rlh.is_none(),
        sm::LengthUnit::Rex => font.root.ex.is_none(),
        sm::LengthUnit::Rch => font.root.ch.is_none(),
        sm::LengthUnit::Rcap => font.root.cap.is_none(),
        sm::LengthUnit::Ric => font.root.ic.is_none(),
        sm::LengthUnit::Vw
        | sm::LengthUnit::Svw
        | sm::LengthUnit::Lvw
        | sm::LengthUnit::Dvw
        | sm::LengthUnit::Vmin
        | sm::LengthUnit::Vmax => font.viewport_width_unproven,
        sm::LengthUnit::Vh
        | sm::LengthUnit::Svh
        | sm::LengthUnit::Lvh
        | sm::LengthUnit::Dvh
        | sm::LengthUnit::Px
        | sm::LengthUnit::Rem
        | sm::LengthUnit::Em
        | sm::LengthUnit::Percent
        | sm::LengthUnit::Pt
        | sm::LengthUnit::Dp
        | sm::LengthUnit::Sp => false,
        sm::LengthUnit::Cqw | sm::LengthUnit::Cqi => font.cqi.is_none(),
        sm::LengthUnit::Cqh | sm::LengthUnit::Cqb => font.cqb.is_none(),
        sm::LengthUnit::Cqmin | sm::LengthUnit::Cqmax => font.cqi.is_none() || font.cqb.is_none(),
    }
}

fn track_has_unknown_font_metric(track: &sm::GridTrack, font: FontUnitMetrics) -> bool {
    match track {
        sm::GridTrack::Length(length) => sum_metric_unknown(length, font),
        sm::GridTrack::Fraction(_) | sm::GridTrack::Keyword(_) => false,
        sm::GridTrack::MinMax(track) => {
            track_has_unknown_font_metric(&track.min, font)
                || track_has_unknown_font_metric(&track.max, font)
        }
    }
}

fn value_has_unknown_font_metric(value: &sm::StyleValue, font: FontUnitMetrics) -> bool {
    match value {
        sm::StyleValue::Length { value, unit } => length_metric_unknown(
            &sm::Length {
                value: *value,
                unit: *unit,
            },
            font,
        ),
        sm::StyleValue::Clamp {
            min,
            preferred,
            max,
        } => {
            length_metric_unknown(min, font)
                || length_metric_unknown(preferred, font)
                || length_metric_unknown(max, font)
        }
        sm::StyleValue::LengthExpression { expression } => {
            let mut unknown = false;
            expression.dimensions(&mut |value, unit| {
                unknown |= length_metric_unknown(&sm::Length { value, unit }, font);
            });
            unknown
        }
        sm::StyleValue::BorderSpacing {
            horizontal,
            vertical,
        } => {
            let mut unknown = false;
            for expression in [horizontal, vertical] {
                expression.dimensions(&mut |value, unit| {
                    unknown |= length_metric_unknown(&sm::Length { value, unit }, font);
                });
            }
            unknown
        }
        sm::StyleValue::Token { resolved, .. } => resolved
            .as_deref()
            .is_some_and(|value| value_has_unknown_font_metric(value, font)),
        sm::StyleValue::Unresolved { refinement, .. } => refinement
            .as_deref()
            .is_some_and(|value| value_has_unknown_font_metric(value, font)),
        sm::StyleValue::Tracks { tracks } => tracks
            .iter()
            .any(|track| track_has_unknown_font_metric(track, font)),
        sm::StyleValue::Transforms { operations } => {
            operations.iter().any(|operation| match operation {
                sm::TransformOperation::Translate(translate) => {
                    length_metric_unknown(&translate.translate.x, font)
                        || length_metric_unknown(&translate.translate.y, font)
                        || translate
                            .translate
                            .z
                            .as_ref()
                            .is_some_and(|z| length_metric_unknown(z, font))
                }
                sm::TransformOperation::Perspective(perspective) => perspective
                    .perspective
                    .distance
                    .as_ref()
                    .is_some_and(|distance| length_metric_unknown(distance, font)),
                sm::TransformOperation::Scale(_)
                | sm::TransformOperation::Rotate(_)
                | sm::TransformOperation::Skew(_)
                | sm::TransformOperation::Matrix(_)
                | sm::TransformOperation::Rotate3d(_)
                | sm::TransformOperation::Matrix3d(_)
                | sm::TransformOperation::Offset(_)
                | sm::TransformOperation::TranslateInContainer(_) => false,
            })
        }
        sm::StyleValue::ClipShape { clips } => clips
            .iter()
            .any(|clip| clip_has_unknown_font_metric(clip, font)),
        sm::StyleValue::TextShadows { layers } => layers.iter().any(|layer| {
            [&layer.x, &layer.y, &layer.blur]
                .into_iter()
                .any(|length| sum_metric_unknown(length, font))
        }),
        sm::StyleValue::DashPattern { dashes } => {
            dashes.iter().any(|dash| sum_metric_unknown(dash, font))
        }
        sm::StyleValue::Reflection { offset, mask, .. } => {
            length_metric_unknown(offset, font)
                || mask
                    .as_deref()
                    .is_some_and(|mask| value_has_unknown_font_metric(mask, font))
        }
        sm::StyleValue::NineSlice { width, outset, .. } => {
            width
                .iter()
                .chain(outset.iter())
                .any(|amount| match amount {
                    sm::NineSliceAmount::Length(length) => sum_metric_unknown(length, font),
                    sm::NineSliceAmount::Number(_) | sm::NineSliceAmount::Keyword(_) => false,
                })
        }
        // A slice is a number or a percentage.
        sm::StyleValue::ImageSlice { .. } => false,
        sm::StyleValue::Position { x, y } => [x, y].into_iter().any(|axis| {
            axis.offset
                .as_ref()
                .is_some_and(|offset| sum_metric_unknown(offset, font))
        }),
        sm::StyleValue::FillLayers { .. }
        | sm::StyleValue::Filters { .. }
        | sm::StyleValue::Image { .. }
        | sm::StyleValue::Color { .. }
        | sm::StyleValue::ScrollbarColor { .. }
        | sm::StyleValue::Keyword { .. }
        | sm::StyleValue::Number { .. }
        | sm::StyleValue::GridAreas { .. }
        | sm::StyleValue::GridLine { .. }
        | sm::StyleValue::FontFeatures { .. }
        | sm::StyleValue::FontVariationAxes { .. } => false,
    }
}

fn sum_metric_unknown(length: &sm::LengthSum, font: FontUnitMetrics) -> bool {
    length
        .terms()
        .iter()
        .any(|term| length_metric_unknown(term, font))
}

fn clip_center_has_unknown_font_metric(
    center: &sm::ClipShapeCenter,
    font: FontUnitMetrics,
) -> bool {
    [&center.x, &center.y].into_iter().any(|axis| {
        axis.offset
            .as_ref()
            .is_some_and(|offset| sum_metric_unknown(offset, font))
    })
}

fn clip_corners_has_unknown_font_metric(
    corners: &sm::ClipShapeCorners,
    font: FontUnitMetrics,
) -> bool {
    [
        &corners.top_left,
        &corners.top_right,
        &corners.bottom_right,
        &corners.bottom_left,
    ]
    .into_iter()
    .any(|corner| sum_metric_unknown(&corner.x, font) || sum_metric_unknown(&corner.y, font))
}

fn clip_radius_has_unknown_font_metric(
    radius: &sm::ClipShapeRadius,
    font: FontUnitMetrics,
) -> bool {
    match radius {
        sm::ClipShapeRadius::Length(length) => sum_metric_unknown(length, font),
        sm::ClipShapeRadius::Extent(_) => false,
    }
}

fn clip_has_unknown_font_metric(clip: &sm::ClipShapeClip, font: FontUnitMetrics) -> bool {
    match &clip.shape {
        sm::ClipShape::Inset(inset) => {
            [
                &inset.inset.top,
                &inset.inset.right,
                &inset.inset.bottom,
                &inset.inset.left,
            ]
            .into_iter()
            .any(|length| sum_metric_unknown(length, font))
                || inset.inset.round.as_ref().is_some_and(|round| {
                    clip_corners_has_unknown_font_metric(round, font)
                })
        }
        sm::ClipShape::Xywh(xywh) => {
            [
                &xywh.xywh.x,
                &xywh.xywh.y,
                &xywh.xywh.width,
                &xywh.xywh.height,
            ]
            .into_iter()
            .any(|length| sum_metric_unknown(length, font))
                || xywh.xywh.round.as_ref().is_some_and(|round| {
                    clip_corners_has_unknown_font_metric(round, font)
                })
        }
        sm::ClipShape::Rect(rect) => {
            [
                &rect.rect.top,
                &rect.rect.right,
                &rect.rect.bottom,
                &rect.rect.left,
            ]
            .into_iter()
            .any(|edge| {
                matches!(edge, sm::ClipShapeRectEdge::Length(length) if sum_metric_unknown(length, font))
            })
                || rect.rect.round.as_ref().is_some_and(|round| {
                    clip_corners_has_unknown_font_metric(round, font)
                })
        }
        sm::ClipShape::Circle(circle) => {
            circle
                .circle
                .radius
                .as_ref()
                .is_some_and(|radius| clip_radius_has_unknown_font_metric(radius, font))
                || circle.circle.center.as_ref().is_some_and(|center| {
                    clip_center_has_unknown_font_metric(center, font)
                })
        }
        sm::ClipShape::Ellipse(ellipse) => {
            [&ellipse.ellipse.radius_x, &ellipse.ellipse.radius_y]
                .into_iter()
                .flatten()
                .any(|radius| clip_radius_has_unknown_font_metric(radius, font))
                || ellipse.ellipse.center.as_ref().is_some_and(|center| {
                    clip_center_has_unknown_font_metric(center, font)
                })
        }
        sm::ClipShape::Polygon(polygon) => {
            polygon
                .polygon
                .points
                .iter()
                .any(|point| {
                    sum_metric_unknown(&point.x, font)
                        || sum_metric_unknown(&point.y, font)
                })
                || polygon
                    .polygon
                    .round
                    .as_ref()
                    .is_some_and(|round| sum_metric_unknown(round, font))
        }
        sm::ClipShape::Box(_) | sm::ClipShape::Path(_) => false,
        sm::ClipShape::BoxPath(path) => path
            .box_path
            .segments
            .iter()
            .flat_map(sm::BoxPathSegment::lengths)
            .any(|(length, _)| sum_metric_unknown(length, font)),
        sm::ClipShape::Ray(ray) => ray
            .ray
            .center
            .as_ref()
            .is_some_and(|center| clip_center_has_unknown_font_metric(center, font)),
    }
}

fn unknown_unit_name(value: &sm::StyleValue, font: FontUnitMetrics) -> Option<&'static str> {
    fn length_unit(length: &sm::Length, font: FontUnitMetrics) -> Option<&'static str> {
        if !length_metric_unknown(length, font) {
            return None;
        }
        Some(match length.unit {
            sm::LengthUnit::Ch => "ch",
            sm::LengthUnit::Ex => "ex",
            sm::LengthUnit::Cap => "cap",
            sm::LengthUnit::Ic => "ic",
            sm::LengthUnit::Lh => "lh",
            sm::LengthUnit::Rlh => "rlh",
            sm::LengthUnit::Rex => "rex",
            sm::LengthUnit::Rch => "rch",
            sm::LengthUnit::Rcap => "rcap",
            sm::LengthUnit::Ric => "ric",
            sm::LengthUnit::Vw
            | sm::LengthUnit::Vh
            | sm::LengthUnit::Svw
            | sm::LengthUnit::Svh
            | sm::LengthUnit::Lvw
            | sm::LengthUnit::Lvh
            | sm::LengthUnit::Dvw
            | sm::LengthUnit::Dvh
            | sm::LengthUnit::Vmin
            | sm::LengthUnit::Vmax
            | sm::LengthUnit::Cqw
            | sm::LengthUnit::Cqh
            | sm::LengthUnit::Cqi
            | sm::LengthUnit::Cqb
            | sm::LengthUnit::Cqmin
            | sm::LengthUnit::Cqmax
            | sm::LengthUnit::Px
            | sm::LengthUnit::Rem
            | sm::LengthUnit::Em
            | sm::LengthUnit::Percent
            | sm::LengthUnit::Pt
            | sm::LengthUnit::Dp
            | sm::LengthUnit::Sp => return None,
        })
    }
    match value {
        sm::StyleValue::Length { value, unit } => length_unit(
            &sm::Length {
                value: *value,
                unit: *unit,
            },
            font,
        ),
        sm::StyleValue::Clamp {
            min,
            preferred,
            max,
        } => length_unit(min, font)
            .or_else(|| length_unit(preferred, font))
            .or_else(|| length_unit(max, font)),
        sm::StyleValue::LengthExpression { expression } => {
            let mut unknown = None;
            expression.dimensions(&mut |value, unit| {
                if unknown.is_none() {
                    unknown = length_unit(&sm::Length { value, unit }, font);
                }
            });
            unknown
        }
        sm::StyleValue::Token { resolved, .. } => resolved
            .as_deref()
            .and_then(|value| unknown_unit_name(value, font)),
        sm::StyleValue::Unresolved { refinement, .. } => refinement
            .as_deref()
            .and_then(|value| unknown_unit_name(value, font)),
        sm::StyleValue::Tracks { .. }
        | sm::StyleValue::Transforms { .. }
        | sm::StyleValue::ClipShape { .. }
        | sm::StyleValue::DashPattern { .. }
        | sm::StyleValue::NineSlice { .. }
        | sm::StyleValue::ImageSlice { .. }
        | sm::StyleValue::Reflection { .. }
        | sm::StyleValue::TextShadows { .. }
        | sm::StyleValue::BorderSpacing { .. }
        | sm::StyleValue::Position { .. } => {
            // Compound values are rejected as a whole; the exact unit is useful but not
            // essential evidence, so use the generic font-relative label here.
            value_has_unknown_font_metric(value, font).then_some("font-relative")
        }
        sm::StyleValue::FontFeatures { .. } | sm::StyleValue::FontVariationAxes { .. } => None,
        sm::StyleValue::FillLayers { .. }
        | sm::StyleValue::Filters { .. }
        | sm::StyleValue::Image { .. }
        | sm::StyleValue::Color { .. }
        | sm::StyleValue::ScrollbarColor { .. }
        | sm::StyleValue::Keyword { .. }
        | sm::StyleValue::Number { .. }
        | sm::StyleValue::GridAreas { .. }
        | sm::StyleValue::GridLine { .. } => None,
    }
}

pub(super) fn mark_unknown_font_metrics(style: &mut ComputedStyle, font: FontUnitMetrics) {
    let unknown = style
        .values
        .iter()
        .filter(|(_, value)| value_has_unknown_font_metric(value, font))
        .map(|(property, _)| *property)
        .collect::<Vec<_>>();
    for property in unknown {
        let Some(value) = style.values.remove(&property) else {
            continue;
        };
        let name = property_name(property);
        let unit = unknown_unit_name(&value, font).unwrap_or("font-relative");
        style.unresolved_values.insert(property, value);
        let message = format!("{name}: font metric {unit} is unknown");
        if !style.unresolved.contains(&message) {
            style.unresolved.push(message);
        }
    }
}

/// Says which lengths depend on a gutter of the viewport that is not proven. They keep their
/// values, which count from the whole width as the page itself does then.
pub(super) fn note_unproven_viewport_lengths(style: &mut ComputedStyle) {
    let known = Some(1.0);
    let units = FontUnitMetrics {
        ch: known,
        ex: known,
        cap: known,
        ic: known,
        lh: known,
        rlh: known,
        root: RootFontUnits {
            ex: known,
            ch: known,
            cap: known,
            ic: known,
        },
        cqi: known,
        cqb: known,
        viewport_width_unproven: true,
    };
    for (property, value) in &style.values {
        if value_has_unknown_font_metric(value, units) {
            let message = format!(
                "{}: the gutter that viewport units leave out is not proven",
                property_name(*property)
            );
            if !style.unresolved.contains(&message) {
                style.unresolved.push(message);
            }
        }
    }
}

fn property_name(property: sm::StyleProperty) -> String {
    serde_json::to_string(&property)
        .unwrap_or_else(|_| "style".to_owned())
        .trim_matches('"')
        .to_owned()
}
