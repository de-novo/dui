//! The computed value of any inherited property.

use super::border_spacing::compute_border_spacing_inherited;
use super::computed_math::{ComputedMathContext, computed_length_expression_value};
use super::font_size::compute_font_size_inherited;
use super::font_state::{FontInheritanceEnv, FontSizeState};
use super::length::{
    inherits_font_relative_length, length_unit_compounds_on_inheritance,
    resolve_inherited_length_px,
};
use super::text_indent::compute_text_indent_inherited;
use crate::cascade::border_image;
use crate::cascade::property_names::inherited_property_css;
use dui_core::source_model as sm;

pub(super) fn compute_inherited_value(
    property: sm::StyleProperty,
    value: &sm::StyleValue,
    from: &sm::StyleSource,
    reference_font_size: Option<FontSizeState>,
    env: FontInheritanceEnv,
    depth: usize,
) -> (sm::StyleValue, Option<f64>) {
    let FontInheritanceEnv {
        root_font_size,
        viewport,
        ..
    } = env;
    // CSS Text 4 §7.2, §7.3: percentages of the spacing properties are inherited, and each
    // element counts them from its own font size.
    let spacing = matches!(
        property,
        sm::StyleProperty::LetterSpacing | sm::StyleProperty::WordSpacing
    );
    if matches!(
        property,
        sm::StyleProperty::TextIndent | sm::StyleProperty::TextUnderlineOffset
    ) || spacing
        && matches!(
            value,
            sm::StyleValue::Length { .. } | sm::StyleValue::Clamp { .. }
        )
    {
        return compute_text_indent_inherited(
            property,
            value,
            from,
            reference_font_size,
            root_font_size,
            viewport,
            depth,
        );
    }
    if !inherits_font_relative_length(property) {
        return (value.clone(), None);
    }
    if depth > 8 {
        return (
            sm::StyleValue::Unresolved {
                text: from.text.clone(),
                reason: "Token recursion while computing inherited font-relative value".into(),
                refinement: None,
            },
            None,
        );
    }
    match value {
        sm::StyleValue::Token { resolved, .. } => match resolved.as_deref() {
            Some(inner) => {
                compute_inherited_value(property, inner, from, reference_font_size, env, depth + 1)
            }
            None => (value.clone(), None),
        },
        sm::StyleValue::Keyword { .. } if property == sm::StyleProperty::FontSize => {
            let (computed, state) =
                compute_font_size_inherited(value, from, reference_font_size, env, depth);
            (computed, state.map(|state| state.computed))
        }
        sm::StyleValue::Length {
            value: amount,
            unit,
        } => {
            let length = sm::Length {
                value: *amount,
                unit: *unit,
            };
            match resolve_inherited_length_px(
                &length,
                property,
                reference_font_size,
                root_font_size,
                viewport,
            ) {
                Ok(Some(px)) if px.is_finite() => {
                    if length_unit_compounds_on_inheritance(*unit) {
                        (
                            sm::StyleValue::Length {
                                value: px,
                                unit: sm::LengthUnit::Px,
                            },
                            Some(px),
                        )
                    } else {
                        (value.clone(), Some(px))
                    }
                }
                Ok(_) => (value.clone(), None),
                Err(reason) => (
                    sm::StyleValue::Unresolved {
                        text: from.text.clone(),
                        reason,
                        refinement: None,
                    },
                    None,
                ),
            }
        }
        sm::StyleValue::Clamp {
            min,
            preferred,
            max,
        } => {
            let has_font_relative = length_unit_compounds_on_inheritance(min.unit)
                || length_unit_compounds_on_inheritance(preferred.unit)
                || length_unit_compounds_on_inheritance(max.unit);
            let resolved_min = resolve_inherited_length_px(
                min,
                property,
                reference_font_size,
                root_font_size,
                viewport,
            );
            let resolved_pref = resolve_inherited_length_px(
                preferred,
                property,
                reference_font_size,
                root_font_size,
                viewport,
            );
            let resolved_max = resolve_inherited_length_px(
                max,
                property,
                reference_font_size,
                root_font_size,
                viewport,
            );
            match (resolved_min, resolved_pref, resolved_max) {
                (Ok(Some(lo)), Ok(Some(mid)), Ok(Some(hi)))
                    if lo.is_finite() && mid.is_finite() && hi.is_finite() =>
                {
                    let px = mid.min(hi).max(lo);
                    if has_font_relative {
                        (
                            sm::StyleValue::Length {
                                value: px,
                                unit: sm::LengthUnit::Px,
                            },
                            Some(px),
                        )
                    } else {
                        (value.clone(), Some(px))
                    }
                }
                (Err(reason), _, _) | (_, Err(reason), _) | (_, _, Err(reason)) => (
                    sm::StyleValue::Unresolved {
                        text: from.text.clone(),
                        reason,
                        refinement: None,
                    },
                    None,
                ),
                _ if has_font_relative => {
                    let css_name = inherited_property_css(property).unwrap_or("property");
                    (
                        sm::StyleValue::Unresolved {
                            text: from.text.clone(),
                            reason: format!(
                                "Cannot resolve inherited {css_name} clamp() with font-relative units"
                            ),
                            refinement: None,
                        },
                        None,
                    )
                }
                _ => (value.clone(), None),
            }
        }
        sm::StyleValue::TextShadows { layers } => {
            let mut computed = layers.clone();
            for layer in &mut computed {
                let lengths = [&mut layer.x, &mut layer.y, &mut layer.blur];
                for length in lengths.into_iter().flat_map(sm::LengthSum::terms_mut) {
                    let result = resolve_inherited_length_px(
                        length,
                        property,
                        reference_font_size,
                        root_font_size,
                        viewport,
                    );
                    let reason = match result {
                        Ok(Some(px)) if (px as f32).is_finite() => {
                            *length = sm::Length {
                                value: px,
                                unit: sm::LengthUnit::Px,
                            };
                            continue;
                        }
                        Ok(None)
                            if matches!(
                                length.unit,
                                sm::LengthUnit::Cqw
                                    | sm::LengthUnit::Cqh
                                    | sm::LengthUnit::Cqi
                                    | sm::LengthUnit::Cqb
                                    | sm::LengthUnit::Cqmin
                                    | sm::LengthUnit::Cqmax
                            ) =>
                        {
                            "Cannot resolve inherited text-shadow without its query container"
                                .into()
                        }
                        Ok(None) => continue,
                        Ok(Some(_)) => "A text-shadow length is not finite".into(),
                        Err(reason) => reason,
                    };
                    return (
                        sm::StyleValue::Unresolved {
                            text: from.text.clone(),
                            reason,
                            refinement: None,
                        },
                        None,
                    );
                }
            }
            for layer in &mut computed {
                for length in [&mut layer.x, &mut layer.y, &mut layer.blur] {
                    *length = sm::LengthSum::of(length.terms().iter().cloned());
                }
            }
            (sm::StyleValue::TextShadows { layers: computed }, None)
        }
        sm::StyleValue::DashPattern { dashes } => {
            if depth > 8 {
                return (
                    sm::StyleValue::Unresolved {
                        text: from.text.clone(),
                        reason: "Token recursion while computing inherited dash pattern".into(),
                        refinement: None,
                    },
                    None,
                );
            }
            let mut first_px = None;
            let mut term = |length: &sm::Length| -> Result<Option<sm::Length>, String> {
                if length.unit == sm::LengthUnit::Percent {
                    return Ok(Some(length.clone()));
                }
                let px = resolve_inherited_length_px(
                    length,
                    property,
                    reference_font_size,
                    root_font_size,
                    viewport,
                )?;
                let Some(px) = px.filter(|px| px.is_finite()) else {
                    return Ok(None);
                };
                first_px.get_or_insert(px);
                Ok(Some(if length_unit_compounds_on_inheritance(length.unit) {
                    sm::Length {
                        value: px,
                        unit: sm::LengthUnit::Px,
                    }
                } else {
                    length.clone()
                }))
            };
            let mut computed = Vec::with_capacity(dashes.len());
            for dash in dashes {
                let terms = dash
                    .terms()
                    .iter()
                    .map(&mut term)
                    .collect::<Result<Option<Vec<_>>, String>>();
                match terms.map(|terms| terms.map(sm::LengthSum::of)) {
                    Ok(Some(dash)) => computed.push(dash),
                    Ok(None) => return (value.clone(), None),
                    Err(reason) => {
                        return (
                            sm::StyleValue::Unresolved {
                                text: from.text.clone(),
                                reason,
                                refinement: None,
                            },
                            None,
                        );
                    }
                }
            }
            (sm::StyleValue::DashPattern { dashes: computed }, first_px)
        }
        sm::StyleValue::Reflection { .. } => {
            if border_image::reflection_font_relative(value, length_unit_compounds_on_inheritance) {
                (
                    sm::StyleValue::Unresolved {
                        text: from.text.clone(),
                        reason: border_image::INHERITED_FONT_RELATIVE.into(),
                        refinement: None,
                    },
                    None,
                )
            } else {
                (value.clone(), None)
            }
        }
        sm::StyleValue::NineSlice { .. } => {
            if border_image::font_relative(value, length_unit_compounds_on_inheritance) {
                (
                    sm::StyleValue::Unresolved {
                        text: from.text.clone(),
                        reason: border_image::INHERITED_FONT_RELATIVE.into(),
                        refinement: None,
                    },
                    None,
                )
            } else {
                (value.clone(), None)
            }
        }
        // A slice holds no font-relative length.
        sm::StyleValue::ImageSlice { .. } => (value.clone(), None),
        sm::StyleValue::BorderSpacing {
            horizontal,
            vertical,
        } => compute_border_spacing_inherited(
            horizontal,
            vertical,
            value,
            from,
            reference_font_size,
            root_font_size,
            viewport,
        ),
        sm::StyleValue::LengthExpression { expression } => {
            // These inherited properties are font-relative: `em` and percentage
            // terms resolve against the element's reference font size, mirroring
            // resolve_inherited_length_px, so the computed calculation freezes
            // at the declaring element rather than compounding on inheritance.
            let context = ComputedMathContext {
                em_px: reference_font_size.map(|font| font.specified),
                percent_px: reference_font_size.filter(|_| !spacing).map(|font| {
                    if property == sm::StyleProperty::LineHeight {
                        font.computed
                    } else {
                        font.specified
                    }
                }),
                root_px: root_font_size.map(|root| root.specified),
                viewport,
            };
            match computed_length_expression_value(expression, &context) {
                Some(
                    evaluated @ sm::StyleValue::Length {
                        value: px,
                        unit: sm::LengthUnit::Px,
                    },
                ) => (evaluated, Some(px)),
                Some(evaluated) => (evaluated, None),
                None => (value.clone(), None),
            }
        }
        sm::StyleValue::Number { .. }
        | sm::StyleValue::Keyword { .. }
        | sm::StyleValue::Color { .. }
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
        | sm::StyleValue::Position { .. }
        | sm::StyleValue::Unresolved { .. } => (value.clone(), None),
    }
}
