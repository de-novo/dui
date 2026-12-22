//! Lengths, clamped lengths and values that need a later refinement.

use dui_core::source_model as m;
use dui_core::source_model::StyleValue as V;

fn border_spacing_dimension(length: &m::Length) -> Option<m::LengthExpressionNode> {
    (length.value.is_finite() && length.value >= 0.0 && length.unit != m::LengthUnit::Percent)
        .then_some(m::LengthExpressionNode::Dimension {
            value: length.value,
            unit: length.unit,
        })
}

fn border_spacing_component(raw: &str) -> Option<m::LengthExpressionNode> {
    let is_math = crate::math::math_function_value(raw.trim());
    let value = length(raw)?;
    let expression = match value {
        V::Length { value, unit } => {
            if is_math && value.is_finite() && value < 0.0 && unit != m::LengthUnit::Percent {
                // CSS Values 4 §10.12: out-of-range results inside a math function
                // clamp to the property range rather than invalidating the declaration.
                m::LengthExpressionNode::Dimension {
                    value: 0.0,
                    unit: m::LengthUnit::Px,
                }
            } else {
                border_spacing_dimension(&m::Length { value, unit })?
            }
        }
        V::Clamp {
            min,
            preferred,
            max,
        } => m::LengthExpressionNode::Clamp {
            min: Box::new(border_spacing_dimension(&min)?),
            preferred: Box::new(border_spacing_dimension(&preferred)?),
            max: Box::new(border_spacing_dimension(&max)?),
        },
        V::LengthExpression { expression } => {
            if expression.contains_percentage() {
                return None;
            }
            expression
        }
        V::Color { .. }
        | V::Number { .. }
        | V::Keyword { .. }
        | V::Tracks { .. }
        | V::GridAreas { .. }
        | V::GridLine { .. }
        | V::Transforms { .. }
        | V::FillLayers { .. }
        | V::Filters { .. }
        | V::Image { .. }
        | V::ClipShape { .. }
        | V::ScrollbarColor { .. }
        | V::FontFeatures { .. }
        | V::FontVariationAxes { .. }
        | V::TextShadows { .. }
        | V::BorderSpacing { .. }
        | V::DashPattern { .. }
        | V::NineSlice { .. }
        | V::ImageSlice { .. }
        | V::Reflection { .. }
        | V::Position { .. }
        | V::Token { .. }
        | V::Unresolved { .. } => return None,
    };
    Some(expression)
}

/// CSS 2.1 §17.6.1 `border-spacing`: one length supplies both axes; two lengths
/// are horizontal then vertical. Percentages and negative lengths are not part of
/// the property grammar, and CSS-wide keywords stay keywords for cascade expansion.
pub fn border_spacing(raw: &str) -> Option<V> {
    let trimmed = raw.trim();
    let lower = trimmed.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "initial" | "inherit" | "unset" | "revert" | "revert-layer"
    ) {
        return Some(V::Keyword { value: lower });
    }
    let parts = css_components(trimmed)?;
    let (horizontal, vertical) = match parts.as_slice() {
        [only] => (*only, *only),
        [horizontal, vertical] => (*horizontal, *vertical),
        _ => return None,
    };
    Some(V::BorderSpacing {
        horizontal: border_spacing_component(horizontal)?,
        vertical: border_spacing_component(vertical)?,
    })
}

pub fn numeric_length(s: &str) -> Option<m::Length> {
    let s = s.trim();
    if s == "0" {
        return Some(m::Length {
            value: 0.,
            unit: m::LengthUnit::Px,
        });
    }
    for (suffix, unit) in [
        ("svw", m::LengthUnit::Svw),
        ("svh", m::LengthUnit::Svh),
        ("lvw", m::LengthUnit::Lvw),
        ("lvh", m::LengthUnit::Lvh),
        ("dvw", m::LengthUnit::Dvw),
        ("dvh", m::LengthUnit::Dvh),
        ("vmin", m::LengthUnit::Vmin),
        ("vmax", m::LengthUnit::Vmax),
        ("cqmin", m::LengthUnit::Cqmin),
        ("cqmax", m::LengthUnit::Cqmax),
        ("cqw", m::LengthUnit::Cqw),
        ("cqh", m::LengthUnit::Cqh),
        ("cqi", m::LengthUnit::Cqi),
        ("cqb", m::LengthUnit::Cqb),
        ("vw", m::LengthUnit::Vw),
        ("vh", m::LengthUnit::Vh),
        ("rem", m::LengthUnit::Rem),
        ("rlh", m::LengthUnit::Rlh),
        ("rex", m::LengthUnit::Rex),
        ("rch", m::LengthUnit::Rch),
        ("rcap", m::LengthUnit::Rcap),
        ("ric", m::LengthUnit::Ric),
        ("em", m::LengthUnit::Em),
        ("cap", m::LengthUnit::Cap),
        ("ch", m::LengthUnit::Ch),
        ("ex", m::LengthUnit::Ex),
        ("ic", m::LengthUnit::Ic),
        ("lh", m::LengthUnit::Lh),
        ("px", m::LengthUnit::Px),
        ("%", m::LengthUnit::Percent),
    ] {
        if let Some(value) = s
            .strip_suffix(suffix)
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|n| n.is_finite())
        {
            return Some(m::Length { value, unit });
        }
    }
    None
}

// Parse a bounded clamp() of three literal lengths. Nested or calculated expressions stay unsupported.
fn clamp_length(s: &str) -> Option<V> {
    let inner = s.trim().strip_prefix("clamp(")?.strip_suffix(')')?;
    let parts: Vec<_> = inner.split(',').collect();
    let [min, preferred, max] = parts.as_slice() else {
        return None;
    };
    Some(V::Clamp {
        min: numeric_length(min)?,
        preferred: numeric_length(preferred)?,
        max: numeric_length(max)?,
    })
}

pub fn length(s: &str) -> Option<V> {
    let raw = s.trim();
    if raw
        .get(..6)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("clamp("))
        && let Some(value) = clamp_length(raw)
    {
        return Some(value);
    }
    if let Some(length) = numeric_length(raw) {
        return Some(V::Length {
            value: length.value,
            unit: length.unit,
        });
    }
    if crate::math::math_function_value(raw) {
        if let Some(length) =
            crate::evaluation::calc_length(raw, &std::collections::BTreeMap::new())
        {
            return Some(V::Length {
                value: length.value,
                unit: length.unit,
            });
        }
        return crate::math::length_expression(raw)
            .ok()
            .map(|expression| V::LengthExpression { expression });
    }
    None
}

fn viewport_unit(unit: m::LengthUnit) -> bool {
    matches!(
        unit,
        m::LengthUnit::Vw
            | m::LengthUnit::Vh
            | m::LengthUnit::Svw
            | m::LengthUnit::Svh
            | m::LengthUnit::Lvw
            | m::LengthUnit::Lvh
            | m::LengthUnit::Dvw
            | m::LengthUnit::Dvh
            | m::LengthUnit::Vmin
            | m::LengthUnit::Vmax
    )
}

pub(super) fn needs_refinement(value: &V) -> bool {
    match value {
        V::Length { unit, .. } => viewport_unit(*unit),
        V::Clamp { .. } | V::LengthExpression { .. } => true,
        V::Color { .. }
        | V::Number { .. }
        | V::Keyword { .. }
        | V::Tracks { .. }
        | V::GridAreas { .. }
        | V::GridLine { .. }
        | V::Transforms { .. }
        | V::FillLayers { .. }
        | V::Filters { .. }
        | V::Image { .. }
        | V::ClipShape { .. }
        | V::ScrollbarColor { .. }
        | V::FontFeatures { .. }
        | V::FontVariationAxes { .. }
        | V::DashPattern { .. }
        | V::NineSlice { .. }
        | V::ImageSlice { .. }
        | V::Reflection { .. }
        | V::TextShadows { .. }
        | V::BorderSpacing { .. }
        | V::Position { .. }
        | V::Token { .. }
        | V::Unresolved { .. } => false,
    }
}

// New v1 value shapes stay optional refinements beside the unresolved fallback so
// consumers written before the shapes existed keep the fallback they already handled.
pub fn export_value(value: V, text: &str) -> V {
    if !needs_refinement(&value) {
        return value;
    }
    V::Unresolved {
        text: text.into(),
        reason: "Viewport or clamp length is only available as a typed refinement".into(),
        refinement: Some(Box::new(value)),
    }
}

/// Split a CSS component value on whitespace, keeping parenthesized calc()/var() contents intact.
pub fn css_components(raw: &str) -> Option<Vec<&str>> {
    let mut parts = Vec::new();
    let mut start = None;
    let mut depth = 0usize;
    for (index, c) in raw.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                if depth == 0 {
                    return None;
                }
                depth -= 1;
            }
            c if c.is_whitespace() && depth == 0 => {
                if let Some(first) = start.take() {
                    parts.push(&raw[first..index]);
                }
            }
            _ => {
                if start.is_none() {
                    start = Some(index);
                }
            }
        }
    }
    if depth != 0 {
        return None;
    }
    if let Some(first) = start {
        parts.push(&raw[first..]);
    }
    Some(parts)
}

pub fn border_width_keyword_px(raw: &str) -> Option<f64> {
    if raw.eq_ignore_ascii_case("thin") {
        Some(1.0)
    } else if raw.eq_ignore_ascii_case("medium") {
        Some(3.0)
    } else if raw.eq_ignore_ascii_case("thick") {
        Some(5.0)
    } else {
        None
    }
}

pub fn nonnegative_length(value: &V) -> bool {
    match value {
        V::Length { value, .. } => *value >= 0.,
        V::Clamp {
            min,
            preferred,
            max,
        } => min.value >= 0. && preferred.value >= 0. && max.value >= 0.,
        V::LengthExpression { .. }
        | V::Color { .. }
        | V::Number { .. }
        | V::Keyword { .. }
        | V::Tracks { .. }
        | V::GridAreas { .. }
        | V::GridLine { .. }
        | V::Transforms { .. }
        | V::FillLayers { .. }
        | V::Filters { .. }
        | V::Image { .. }
        | V::ClipShape { .. }
        | V::ScrollbarColor { .. }
        | V::FontFeatures { .. }
        | V::FontVariationAxes { .. }
        | V::DashPattern { .. }
        | V::NineSlice { .. }
        | V::ImageSlice { .. }
        | V::Reflection { .. }
        | V::TextShadows { .. }
        | V::BorderSpacing { .. }
        | V::Position { .. }
        | V::Token { .. }
        | V::Unresolved { .. } => false,
    }
}
