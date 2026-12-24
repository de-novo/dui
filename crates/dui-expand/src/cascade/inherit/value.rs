//! The computed value of any inherited property.

use super::border_spacing::compute_border_spacing_inherited;
use super::computed_math::{ComputedMathContext, computed_length_expression_value};
use super::font_size::{compute_font_size_inherited, unresolved_inherited_value};
use super::font_state::{FontInheritanceEnv, FontSizeState};
use super::length::{
    LengthReference, container_unit, inherits_font_relative_length,
    length_unit_compounds_on_inheritance,
};
use super::text_indent::compute_text_indent_inherited;
use crate::cascade::border_image;
use dui_core::source_model as sm;

/// The value a declaration gives to descendants, and the font size when it sets that.
pub(super) fn compute_declared(
    property: sm::StyleProperty,
    value: &sm::StyleValue,
    from: &sm::StyleSource,
    reference_font_size: Option<FontSizeState>,
    env: FontInheritanceEnv,
) -> (sm::StyleValue, Option<FontSizeState>) {
    if property == sm::StyleProperty::FontSize {
        return compute_font_size_inherited(value, from, reference_font_size, env);
    }
    let lengths = LengthReference::new(property, reference_font_size, env);
    let computed = compute_inherited_value(value, &lengths, 0)
        .unwrap_or_else(|reason| unresolved_inherited_value(from, reason));
    (computed, None)
}

fn compute_inherited_value(
    value: &sm::StyleValue,
    lengths: &LengthReference,
    depth: usize,
) -> Result<sm::StyleValue, String> {
    let property = lengths.property;
    let as_declared = || Ok(value.clone());
    if matches!(
        property,
        sm::StyleProperty::TextIndent | sm::StyleProperty::TextUnderlineOffset
    ) || is_spacing(property)
        && matches!(
            value,
            sm::StyleValue::Length { .. } | sm::StyleValue::Clamp { .. }
        )
    {
        return compute_text_indent_inherited(value, lengths, depth);
    }
    if !inherits_font_relative_length(property) {
        return as_declared();
    }
    if depth > 8 {
        return Err("Token recursion while computing inherited font-relative value".into());
    }
    match value {
        sm::StyleValue::Token { resolved, .. } => match resolved.as_deref() {
            Some(inner) => compute_inherited_value(inner, lengths, depth + 1),
            None => as_declared(),
        },
        sm::StyleValue::Length {
            value: amount,
            unit,
        } => {
            let inherited = lengths.inherited(&sm::Length {
                value: *amount,
                unit: *unit,
            })?;
            Ok(inherited.map_or_else(
                || value.clone(),
                |sm::Length { value, unit }| sm::StyleValue::Length { value, unit },
            ))
        }
        sm::StyleValue::Clamp {
            min,
            preferred,
            max,
        } => Ok(inherited_clamp([min, preferred, max], lengths)?.unwrap_or_else(|| value.clone())),
        sm::StyleValue::TextShadows { layers } => Ok(sm::StyleValue::TextShadows {
            layers: inherited_shadows(layers, lengths)?,
        }),
        sm::StyleValue::DashPattern { dashes } => Ok(inherited_dashes(dashes, lengths)?
            .map_or_else(
                || value.clone(),
                |dashes| sm::StyleValue::DashPattern { dashes },
            )),
        sm::StyleValue::Reflection { .. }
            if border_image::reflection_font_relative(
                value,
                length_unit_compounds_on_inheritance,
            ) =>
        {
            Err(border_image::INHERITED_FONT_RELATIVE.into())
        }
        sm::StyleValue::NineSlice { .. }
            if border_image::font_relative(value, length_unit_compounds_on_inheritance) =>
        {
            Err(border_image::INHERITED_FONT_RELATIVE.into())
        }
        sm::StyleValue::BorderSpacing {
            horizontal,
            vertical,
        } => compute_border_spacing_inherited(horizontal, vertical, lengths),
        sm::StyleValue::LengthExpression { expression } => Ok(computed_length_expression_value(
            expression,
            &expression_context(lengths),
        )
        .unwrap_or_else(|| value.clone())),
        // A slice holds no font-relative length.
        sm::StyleValue::ImageSlice { .. }
        | sm::StyleValue::Reflection { .. }
        | sm::StyleValue::NineSlice { .. }
        | sm::StyleValue::Number { .. }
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
        | sm::StyleValue::Unresolved { .. } => as_declared(),
    }
}

/// CSS Text 4 §7.2, §7.3: percentages of the spacing properties are inherited, and each
/// element counts them from its own font size.
fn is_spacing(property: sm::StyleProperty) -> bool {
    matches!(
        property,
        sm::StyleProperty::LetterSpacing | sm::StyleProperty::WordSpacing
    )
}

/// `em` and percentage terms resolve against the element's reference font size, as those of
/// a plain length do, so the calculation freezes at the declaring element rather than
/// compounding on inheritance.
fn expression_context(lengths: &LengthReference) -> ComputedMathContext {
    ComputedMathContext {
        em_px: lengths.font_size.map(|font| font.specified),
        percent_px: lengths
            .font_size
            .filter(|_| !is_spacing(lengths.property))
            .map(|font| lengths.percentage_base(font)),
        root_px: lengths.root_font_size.map(|root| root.specified),
        viewport: lengths.viewport,
    }
}

/// The one length a font-relative `clamp()` comes to. `None` keeps it as declared.
fn inherited_clamp(
    arguments: [&sm::Length; 3],
    lengths: &LengthReference,
) -> Result<Option<sm::StyleValue>, String> {
    let [min, preferred, max] = arguments;
    let pixels = [lengths.px(min)?, lengths.px(preferred)?, lengths.px(max)?]
        .map(|px| px.filter(|px| px.is_finite()));
    let font_relative = |length: &&sm::Length| length_unit_compounds_on_inheritance(length.unit);
    if !arguments.iter().any(font_relative) {
        return Ok(None);
    }
    let [Some(min), Some(preferred), Some(max)] = pixels else {
        return Err(format!(
            "Cannot resolve inherited {} clamp() with font-relative units",
            lengths.css_name()
        ));
    };
    Ok(Some(sm::StyleValue::Length {
        value: preferred.min(max).max(min),
        unit: sm::LengthUnit::Px,
    }))
}

fn inherited_shadows(
    layers: &[sm::TextShadowLayer],
    lengths: &LengthReference,
) -> Result<Vec<sm::TextShadowLayer>, String> {
    let mut computed = layers.to_vec();
    for layer in &mut computed {
        for length in [&mut layer.x, &mut layer.y, &mut layer.blur] {
            let terms = length.terms().iter();
            let terms: Result<Vec<_>, String> =
                terms.map(|term| shadow_length(term, lengths)).collect();
            *length = sm::LengthSum::of(terms?);
        }
    }
    Ok(computed)
}

fn shadow_length(length: &sm::Length, lengths: &LengthReference) -> Result<sm::Length, String> {
    match lengths.px(length)? {
        Some(px) if (px as f32).is_finite() => Ok(sm::Length {
            value: px,
            unit: sm::LengthUnit::Px,
        }),
        Some(_) => Err("A text-shadow length is not finite".into()),
        None if container_unit(length.unit) => {
            Err("Cannot resolve inherited text-shadow without its query container".into())
        }
        None => Ok(length.clone()),
    }
}

/// `None` keeps the pattern as declared because one dash is unknown here.
fn inherited_dashes(
    dashes: &[sm::LengthSum],
    lengths: &LengthReference,
) -> Result<Option<Vec<sm::LengthSum>>, String> {
    let term = |length: &sm::Length| {
        if length.unit == sm::LengthUnit::Percent {
            Ok(Some(length.clone()))
        } else {
            lengths.inherited(length)
        }
    };
    let dash = |dash: &sm::LengthSum| {
        let terms: Result<Option<Vec<_>>, String> = dash.terms().iter().map(term).collect();
        Ok(terms?.map(sm::LengthSum::of))
    };
    dashes.iter().map(dash).collect()
}
