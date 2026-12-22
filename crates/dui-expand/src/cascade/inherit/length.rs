//! Lengths computed where they are declared, before a child inherits them.

use super::font_state::FontSizeState;
use crate::cascade::border_image;
use crate::cascade::property_names::inherited_property_css;
use crate::options::Viewport;
use dui_core::source_model as sm;

/// Units whose computed value depends on the element's own font metrics. A declared value in
/// one of these units must be computed to an absolute length before it is inherited, or each
/// descendant would apply the factor again (CSS Cascade 5 §7.2: inheritance passes the
/// computed value). `rem` and `rlh` refer to the root and resolve identically on every
/// element, so inheriting them as declared does not compound.
pub(super) fn length_unit_compounds_on_inheritance(unit: sm::LengthUnit) -> bool {
    matches!(
        unit,
        sm::LengthUnit::Em
            | sm::LengthUnit::Percent
            | sm::LengthUnit::Ch
            | sm::LengthUnit::Ex
            | sm::LengthUnit::Cap
            | sm::LengthUnit::Ic
            | sm::LengthUnit::Lh
    )
}

pub(super) fn resolve_inherited_length_px(
    length: &sm::Length,
    property: sm::StyleProperty,
    reference_font_size: Option<FontSizeState>,
    root_font_size: Option<FontSizeState>,
    viewport: Option<Viewport>,
) -> Result<Option<f64>, String> {
    let css_name = inherited_property_css(property).unwrap_or("property");
    let font_subject = if property == sm::StyleProperty::FontSize {
        "parent font size"
    } else {
        "element font size"
    };
    let normalize = |px: f64| if px == 0.0 { 0.0 } else { px };
    match length.unit {
        sm::LengthUnit::Px | sm::LengthUnit::Dp => Ok(Some(normalize(length.value))),
        sm::LengthUnit::Pt => Ok(Some(normalize(length.value * 96.0 / 72.0))),
        sm::LengthUnit::Em => reference_font_size
            .map(|font| Some(normalize(length.value * font.specified)))
            .ok_or_else(|| {
                format!(
                    "Cannot resolve inherited {css_name} because the {font_subject} is unresolved"
                )
            }),
        sm::LengthUnit::Percent => reference_font_size
            .map(|font| {
                let reference = if property == sm::StyleProperty::LineHeight {
                    // CSS Inline 3 resolves percentage line-height against the element's
                    // computed font size. This is the only inherited property here whose
                    // percentage base is the clamped computed size.
                    font.computed
                } else {
                    font.specified
                };
                Some(normalize(length.value * reference / 100.0))
            })
            .ok_or_else(|| {
                format!(
                    "Cannot resolve inherited {css_name} because the {font_subject} is unresolved"
                )
            }),
        sm::LengthUnit::Rem => {
            Ok(root_font_size.map(|root| normalize(length.value * root.specified)))
        }
        sm::LengthUnit::Rlh
        | sm::LengthUnit::Rex
        | sm::LengthUnit::Rch
        | sm::LengthUnit::Rcap
        | sm::LengthUnit::Ric => Ok(None),
        sm::LengthUnit::Ch
        | sm::LengthUnit::Ex
        | sm::LengthUnit::Cap
        | sm::LengthUnit::Ic
        | sm::LengthUnit::Lh => Err(format!(
            "Cannot resolve inherited {css_name} because the font-relative unit requires layout font metrics"
        )),
        sm::LengthUnit::Vw | sm::LengthUnit::Svw | sm::LengthUnit::Lvw | sm::LengthUnit::Dvw => {
            Ok(viewport.map(|vp| normalize(length.value * vp.width / 100.0)))
        }
        sm::LengthUnit::Vh | sm::LengthUnit::Svh | sm::LengthUnit::Lvh | sm::LengthUnit::Dvh => {
            Ok(viewport
                .and_then(|vp| vp.height)
                .map(|height| normalize(length.value * height / 100.0)))
        }
        sm::LengthUnit::Vmin => Ok(viewport
            .and_then(|vp| vp.height.map(|height| vp.width.min(height)))
            .map(|edge| normalize(length.value * edge / 100.0))),
        sm::LengthUnit::Vmax => Ok(viewport
            .and_then(|vp| vp.height.map(|height| vp.width.max(height)))
            .map(|edge| normalize(length.value * edge / 100.0))),
        sm::LengthUnit::Sp
        | sm::LengthUnit::Cqw
        | sm::LengthUnit::Cqh
        | sm::LengthUnit::Cqi
        | sm::LengthUnit::Cqb
        | sm::LengthUnit::Cqmin
        | sm::LengthUnit::Cqmax => Ok(None),
    }
}

/// Inherited properties whose computed value is an absolute length even when declared in
/// font-relative units (CSS Fonts 4, CSS Inline 3 `line-height`, CSS Text 3 `letter-spacing`
/// and `tab-size`).
pub(super) fn inherits_font_relative_length(property: sm::StyleProperty) -> bool {
    if let Some(style) = property.simple() {
        return style.inherited && matches!(style.value, sm::SimpleValue::Length { .. });
    }
    matches!(
        property,
        sm::StyleProperty::FontSize
            | sm::StyleProperty::LineHeight
            | sm::StyleProperty::LetterSpacing
            | sm::StyleProperty::WordSpacing
            | sm::StyleProperty::TextShadow
            | sm::StyleProperty::TabSize
            | sm::StyleProperty::TextIndent
            | sm::StyleProperty::TextUnderlineOffset
            | sm::StyleProperty::StrokeWidth
            | sm::StyleProperty::StrokeDashOffset
            | sm::StyleProperty::StrokeDashArray
            // CSS 2.1 §17.6.1: the computed value is two absolute lengths.
            | sm::StyleProperty::BorderSpacing
    )
}

pub(super) fn is_box_length(property: sm::StyleProperty) -> bool {
    use sm::StyleProperty as P;
    matches!(
        property,
        P::Width
            | P::Height
            | P::MarginStart
            | P::MarginEnd
            | P::MarginTop
            | P::MarginBottom
            | P::PaddingStart
            | P::PaddingEnd
            | P::PaddingTop
            | P::PaddingBottom
    )
}

/// Whether passing `value` on as declared would make a descendant resolve it against its own
/// font metrics instead of the declaring element's.
pub(super) fn value_compounds_on_inheritance(
    property: sm::StyleProperty,
    value: &sm::StyleValue,
    depth: usize,
) -> bool {
    if depth > 8 {
        // An unbounded token chain proves nothing about its unit.
        return true;
    }
    if property != sm::StyleProperty::TextDecorationThickness
        && !inherits_font_relative_length(property)
        && !is_box_length(property)
    {
        return false;
    }
    // Percentages on box dimensions and spacing stay percentages at computed-value
    // time, unlike font-relative dimensions that depend on the parent.
    let percent_stays_symbolic = is_box_length(property)
        || matches!(
            property,
            sm::StyleProperty::TextIndent
                | sm::StyleProperty::LetterSpacing
                | sm::StyleProperty::WordSpacing
                | sm::StyleProperty::TextDecorationThickness
                | sm::StyleProperty::TextUnderlineOffset
                | sm::StyleProperty::StrokeWidth
                | sm::StyleProperty::StrokeDashOffset
                | sm::StyleProperty::StrokeDashArray
        );
    let compounds = |unit| {
        length_unit_compounds_on_inheritance(unit)
            && (unit != sm::LengthUnit::Percent || !percent_stays_symbolic)
    };
    match value {
        sm::StyleValue::Token { resolved, .. } => resolved
            .as_deref()
            .is_some_and(|inner| value_compounds_on_inheritance(property, inner, depth + 1)),
        sm::StyleValue::Length { unit, .. } => compounds(*unit),
        sm::StyleValue::Clamp {
            min,
            preferred,
            max,
        } => [min.unit, preferred.unit, max.unit]
            .into_iter()
            .any(compounds),
        sm::StyleValue::TextShadows { layers } => layers.iter().any(|layer| {
            [&layer.x, &layer.y, &layer.blur]
                .into_iter()
                .flat_map(sm::LengthSum::terms)
                .any(|length| compounds(length.unit))
        }),
        sm::StyleValue::DashPattern { dashes } => dashes
            .iter()
            .flat_map(sm::LengthSum::terms)
            .any(|dash| compounds(dash.unit)),
        sm::StyleValue::NineSlice { .. } => border_image::font_relative(value, compounds),
        sm::StyleValue::ImageSlice { .. } => false,
        sm::StyleValue::Reflection { .. } => {
            border_image::reflection_font_relative(value, compounds)
        }
        sm::StyleValue::LengthExpression { expression } => {
            let mut compounds_on_inheritance = false;
            expression.dimensions(&mut |_, unit| {
                compounds_on_inheritance |= compounds(unit);
            });
            compounds_on_inheritance
        }
        sm::StyleValue::BorderSpacing {
            horizontal,
            vertical,
        } => {
            let mut compounds_on_inheritance = false;
            for expression in [horizontal, vertical] {
                expression.dimensions(&mut |_, unit| {
                    compounds_on_inheritance |= compounds(unit);
                });
            }
            compounds_on_inheritance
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
        | sm::StyleValue::Unresolved { .. } => false,
    }
}
