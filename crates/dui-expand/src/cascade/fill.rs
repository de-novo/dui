//! Backgrounds composed from separately decided longhands.

use super::candidates::Candidates;
use super::element_ctx::ElementCascadeCtx;
use super::evidence::Decision;
use super::fill_geometry::FillGeometry;
use super::longhand::{Longhand, cached_part_decision, decide_longhand};
use super::rule_lookup::inferred_candidate_rule_ids;
use super::value_text::style_value_css_text;
use dui_core::source_model as sm;
use std::collections::BTreeSet;

fn fill_scalar_value(
    property: sm::StyleProperty,
    value: &sm::StyleValue,
) -> Option<Option<sm::StyleValue>> {
    use sm::StyleProperty as P;
    if !matches!(
        property,
        P::DotRadius | P::DotColor | P::TileWidth | P::TileHeight
    ) {
        return None;
    }
    if let sm::StyleValue::Unresolved { text, .. } = value
        && let parsed @ Some(_) = dui_css::fill::size_scalar_text(property, text)
    {
        return parsed;
    }
    if let sm::StyleValue::Keyword { value: keyword } = value
        && matches!(
            keyword.to_ascii_lowercase().as_str(),
            // `contain` and `cover` scale both axes jointly and proportionally
            // (CSS Backgrounds 3 §3.9), so no per-axis scalar exists; the fill
            // layer's own size carries the keyword. Like `auto`, the tile
            // scalars are absent rather than keyword-valued.
            "auto" | "contain" | "cover" | "initial" | "unset"
        )
    {
        return Some(None);
    }
    let sm::StyleValue::FillLayers { layers } = value else {
        return None;
    };
    dui_css::fill::scalar_from_layers(property, layers)
}

pub(super) fn raw_fill_geometry_decision(
    geometry: FillGeometry,
    ctx: ElementCascadeCtx<'_>,
) -> Decision {
    let css_property = geometry.css_property();
    let property = sm::StyleProperty::FillLayers;
    cached_part_decision(ctx, css_property, |rule_ids| {
        if !matches!(geometry, FillGeometry::PositionX | FillGeometry::PositionY) {
            return decide_longhand(ctx, rule_ids, property, css_property);
        }
        // `background-position` is the shorthand of its two axes and competes with each.
        let shorthand = "background-position";
        let shorthand_rule_ids =
            inferred_candidate_rule_ids(ctx.table, ctx.tree.table_identity, shorthand)
                .iter()
                .cloned()
                .collect();
        let properties = BTreeSet::from([css_property.to_owned(), shorthand.to_owned()]);
        let candidates = Candidates {
            extra_rule_ids: Some(&shorthand_rule_ids),
            ..Candidates::listed(rule_ids, &properties)
        };
        Longhand {
            ctx,
            candidates,
            property,
            css_property,
        }
        .decide()
    })
}

/// Gives every layer the declared geometry; none when the value cannot be read as one.
fn apply_declared_geometry(
    geometry: FillGeometry,
    layers: &mut [sm::FillLayer],
    value: &sm::StyleValue,
) -> Option<()> {
    match value {
        sm::StyleValue::FillLayers { layers: from } => {
            if from.is_empty() {
                geometry.apply(layers, geometry.initial())
            } else {
                geometry.copy(layers, from);
                Some(())
            }
        }
        sm::StyleValue::Unresolved { text, .. } => geometry.apply(layers, text),
        sm::StyleValue::Keyword { value: keyword }
            if matches!(
                keyword.to_ascii_lowercase().as_str(),
                "initial" | "unset" | "revert" | "revert-layer"
            ) =>
        {
            geometry.apply(layers, geometry.initial())
        }
        sm::StyleValue::Keyword { .. }
        | sm::StyleValue::Length { .. }
        | sm::StyleValue::Clamp { .. }
        | sm::StyleValue::LengthExpression { .. } => {
            style_value_css_text(value).and_then(|text| geometry.apply(layers, &text))
        }
        sm::StyleValue::Color { .. }
        | sm::StyleValue::Number { .. }
        | sm::StyleValue::Tracks { .. }
        | sm::StyleValue::GridAreas { .. }
        | sm::StyleValue::GridLine { .. }
        | sm::StyleValue::Transforms { .. }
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
        | sm::StyleValue::Token { .. } => None,
    }
}

/// Gives the layers the stylesheet's values of `geometries`. The error is the text and the
/// reason of a value that is not known.
pub(super) fn apply_sheet_geometry(
    layers: &mut [sm::FillLayer],
    geometries: impl IntoIterator<Item = FillGeometry>,
    ctx: ElementCascadeCtx<'_>,
) -> Result<(), (String, String)> {
    if layers.is_empty() {
        return Ok(());
    }
    for geometry in geometries {
        let css_property = geometry.css_property();
        let applied = match raw_fill_geometry_decision(geometry, ctx) {
            Decision::Absent => Some(()),
            Decision::Unresolved { reason, .. } => {
                return Err((format!("{css_property}: {reason}"), reason));
            }
            Decision::Winner {
                value,
                declaration_css_property,
                ..
            } => {
                // The whole-position decision already applied this shorthand.
                if matches!(geometry, FillGeometry::PositionX | FillGeometry::PositionY)
                    && declaration_css_property != css_property
                {
                    continue;
                }
                apply_declared_geometry(geometry, layers, &value)
            }
        };
        if applied.is_none() {
            let reason = format!("{css_property} requires unsupported layered-fill evaluation");
            return Err((format!("{css_property}: {reason}"), reason));
        }
    }
    Ok(())
}

pub(super) fn compose_fill_geometry_decision(
    decision: Decision,
    ctx: ElementCascadeCtx<'_>,
) -> Decision {
    let Decision::Winner {
        value: sm::StyleValue::FillLayers { mut layers },
        from,
        rule_id,
        declaration_css_property,
    } = decision
    else {
        return decision;
    };
    let value = match apply_sheet_geometry(&mut layers, FillGeometry::ALL, ctx) {
        Err((text, reason)) => sm::StyleValue::Unresolved {
            text,
            reason,
            refinement: None,
        },
        Ok(()) => sm::StyleValue::FillLayers { layers },
    };
    Decision::Winner {
        value,
        from,
        rule_id,
        declaration_css_property,
    }
}

pub(super) fn derive_fill_scalar_decision(
    decision: Decision,
    property: sm::StyleProperty,
) -> Decision {
    let Decision::Winner {
        value,
        from,
        rule_id,
        declaration_css_property,
    } = decision
    else {
        return decision;
    };
    match fill_scalar_value(property, &value) {
        Some(Some(value)) => Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        },
        Some(None) => Decision::Absent,
        None => Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        },
    }
}
