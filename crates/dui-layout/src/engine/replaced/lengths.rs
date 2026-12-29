//! Reads the declared sizes of replaced elements and says which are unproven.

use crate::{
    engine::{
        model_text::literal_expr, style_values::percentless_length_expression_px,
        zoom::positive_zoom,
    },
    style::{ComputedStyle, LayoutEnvironment, value_length_px},
};
use dui_core::source_model as sm;

pub(in crate::engine) const REPLACED_SIZE_UNKNOWN: &str = "replaced element size is unknown";

pub(super) enum ReplacedLength {
    Auto,
    Px(f64),
    Percent(f64),
    Unknown,
}

impl ReplacedLength {
    /// CSS lengths coming from presentational dimension attributes enter the same
    /// used-length zoom step as an equivalent CSS declaration. Percentages are the
    /// specified zoom exception and stay unchanged.
    pub(in crate::engine) fn zoomed(self, zoom: f64) -> Self {
        match self {
            Self::Px(px) => Self::Px(px * positive_zoom(zoom)),
            Self::Auto | Self::Percent(_) | Self::Unknown => self,
        }
    }
}

/// A calc with no percentage operand is definite once the element's font metrics and the
/// viewport are known (CSS Values 4 §10). Keep percentage-bearing expressions symbolic:
/// even a branch that wins at a zero basis can lose at the real containing-block basis.
pub(super) fn replaced_length(
    value: Option<&sm::StyleValue>,
    env: LayoutEnvironment,
    font_size: f64,
) -> ReplacedLength {
    match value {
        None => ReplacedLength::Auto,
        Some(sm::StyleValue::Keyword { value }) if matches!(value.as_str(), "auto" | "none") => {
            ReplacedLength::Auto
        }
        Some(sm::StyleValue::Length {
            value,
            unit: sm::LengthUnit::Percent,
        }) if value.is_finite() && *value >= 0.0 => ReplacedLength::Percent(value / 100.0),
        Some(sm::StyleValue::Token {
            resolved: Some(resolved),
            ..
        }) => replaced_length(Some(resolved), env, font_size),
        Some(sm::StyleValue::Clamp {
            min,
            preferred,
            max,
        }) if [min, preferred, max]
            .iter()
            .any(|length| length.unit == sm::LengthUnit::Percent) =>
        {
            ReplacedLength::Unknown
        }
        Some(value @ (sm::StyleValue::Length { .. } | sm::StyleValue::Clamp { .. })) => {
            value_length_px(value, env, font_size, 0.0)
                .filter(|px| px.is_finite() && *px >= 0.0)
                .map_or(ReplacedLength::Unknown, ReplacedLength::Px)
        }
        Some(value @ sm::StyleValue::LengthExpression { .. }) => {
            percentless_length_expression_px(value, env, font_size)
                .filter(|px| px.is_finite() && *px >= 0.0)
                .map_or(ReplacedLength::Unknown, ReplacedLength::Px)
        }
        Some(sm::StyleValue::Unresolved { .. }) => ReplacedLength::Unknown,
        Some(sm::StyleValue::Number { value }) if *value == 0.0 => ReplacedLength::Px(0.0),
        Some(_) => ReplacedLength::Unknown,
    }
}

/// An HTML dimension attribute (`width`/`height` on `img`) maps to the CSS size when the
/// author style leaves that size unset.
pub(super) fn dimension_attribute(element: &sm::Element, name: &str) -> ReplacedLength {
    let Some(expr) = element.props.get(name) else {
        return ReplacedLength::Auto;
    };
    match literal_expr(expr).and_then(|value| value.trim().parse::<f64>().ok()) {
        Some(value) if value.is_finite() && value >= 0.0 => ReplacedLength::Px(value),
        _ => ReplacedLength::Unknown,
    }
}

/// An outer-SVG `width`/`height` presentation attribute is a CSS geometry property value
/// (SVG 2 §8.12); unitless user units are CSS pixels (SVG 2 §8.3/§8.9). Percentages stay
/// symbolic for the same containing-block resolution as a CSS percentage width.
pub(super) fn svg_dimension_attribute(
    element: &sm::Element,
    name: &str,
    env: LayoutEnvironment,
    font_size: f64,
) -> ReplacedLength {
    let Some(expr) = element.props.get(name) else {
        return ReplacedLength::Auto;
    };
    let Some(raw) = literal_expr(expr) else {
        return ReplacedLength::Unknown;
    };
    let text = raw.trim();
    if text.eq_ignore_ascii_case("auto") {
        return ReplacedLength::Auto;
    }
    let split = text.find(|ch: char| ch.is_ascii_alphabetic() || ch == '%');
    let (number, unit) = match split {
        Some(index) => (&text[..index], &text[index..]),
        None => (text, "px"),
    };
    let Ok(value) = number.parse::<f64>() else {
        return ReplacedLength::Unknown;
    };
    if !value.is_finite() || value < 0.0 {
        return ReplacedLength::Unknown;
    }
    match unit.to_ascii_lowercase().as_str() {
        "" | "px" => ReplacedLength::Px(value),
        "%" => ReplacedLength::Percent(value / 100.0),
        "em" => ReplacedLength::Px(value * font_size),
        "rem" => ReplacedLength::Px(value * env.root_font_size),
        "pt" => ReplacedLength::Px(value * 96.0 / 72.0),
        "pc" => ReplacedLength::Px(value * 16.0),
        "in" => ReplacedLength::Px(value * 96.0),
        "cm" => ReplacedLength::Px(value * 96.0 / 2.54),
        "mm" => ReplacedLength::Px(value * 96.0 / 25.4),
        "q" => ReplacedLength::Px(value * 96.0 / 101.6),
        _ => ReplacedLength::Unknown,
    }
}

pub(super) fn positive_pair(width: Option<f64>, height: Option<f64>) -> Option<(f64, f64)> {
    match (width, height) {
        (Some(width), Some(height))
            if width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0 =>
        {
            Some((width, height))
        }
        _ => None,
    }
}

fn replaced_dimension_missing(
    element: &sm::Element,
    style: &ComputedStyle,
    property: sm::StyleProperty,
    attribute: &str,
    env: LayoutEnvironment,
    font_size: f64,
) -> bool {
    let length = match style.values.get(&property) {
        Some(value) => replaced_length(Some(value), env, font_size),
        None if matches!(element.tag.as_str(), "img" | "svg") => {
            if element.tag == "svg" {
                svg_dimension_attribute(element, attribute, env, font_size)
            } else {
                dimension_attribute(element, attribute)
            }
        }
        None => ReplacedLength::Auto,
    };
    matches!(length, ReplacedLength::Auto | ReplacedLength::Unknown)
}

/// A winning but unproven sizing declaration is not the same as no sizing declaration.
/// Falling back to intrinsic/default dimensions would invent a concrete size that the
/// cascade explicitly failed to prove, so the replaced size stays unknown instead.
pub(in crate::engine) fn unproven_replaced_size_reason(
    element: &sm::Element,
    style: &ComputedStyle,
    env: LayoutEnvironment,
    font_size: f64,
) -> Option<String> {
    for (property, name) in [
        (sm::StyleProperty::Width, "width"),
        (sm::StyleProperty::Height, "height"),
        (sm::StyleProperty::MinWidth, "min-width"),
        (sm::StyleProperty::MaxWidth, "max-width"),
        (sm::StyleProperty::MinHeight, "min-height"),
        (sm::StyleProperty::MaxHeight, "max-height"),
    ] {
        if let Some(value) = style.unresolved_values.get(&property)
            && matches!(
                replaced_length(Some(value), env, font_size),
                ReplacedLength::Unknown
            )
        {
            return Some(format!("{name} is not a proven length"));
        }
    }
    if style
        .unresolved_values
        .contains_key(&sm::StyleProperty::AspectRatio)
        && (replaced_dimension_missing(
            element,
            style,
            sm::StyleProperty::Width,
            "width",
            env,
            font_size,
        ) || replaced_dimension_missing(
            element,
            style,
            sm::StyleProperty::Height,
            "height",
            env,
            font_size,
        ))
    {
        return Some("aspect-ratio is not proven".to_owned());
    }
    None
}

/// Layout trees represent an unknown replaced size with a zero box plus an explicit
/// unresolved reason. Never use an unproven sizing constraint as though it were absent:
/// neutralize every sizing input so intrinsic dimensions, aspect ratios, min/max constraints,
/// or containing-block negotiation cannot invent a fallback size on any layout path.
pub(in crate::engine) fn neutralize_replaced_size(style: &mut ComputedStyle, reason: &str) {
    let reason = format!("{REPLACED_SIZE_UNKNOWN}: {reason}");
    if !style.unresolved.contains(&reason) {
        style.unresolved.push(reason);
    }
    for property in [
        sm::StyleProperty::Width,
        sm::StyleProperty::Height,
        sm::StyleProperty::MinWidth,
        sm::StyleProperty::MaxWidth,
        sm::StyleProperty::MinHeight,
        sm::StyleProperty::MaxHeight,
    ] {
        style.values.insert(
            property,
            sm::StyleValue::Length {
                value: 0.0,
                unit: sm::LengthUnit::Px,
            },
        );
    }
    style.values.remove(&sm::StyleProperty::AspectRatio);
}

/// Definite min/max constraints interact with ratio-preserving size transfer after the
/// percentage width is known. Keep those rarer cases unknown instead of reusing the
/// unconstrained result; an unconstrained `max-width` percentage is symbolic in
/// `ReplacedInline` and is resolved with the width above.
pub(super) fn definite_extreme_size_constraint(style: &ComputedStyle) -> bool {
    [
        sm::StyleProperty::MinWidth,
        sm::StyleProperty::MinHeight,
        sm::StyleProperty::MaxHeight,
    ]
    .iter()
    .any(|property| style.values.contains_key(property))
        || style
            .values
            .get(&sm::StyleProperty::MaxWidth)
            .is_some_and(|value| {
                !matches!(
                    value,
                    sm::StyleValue::Length {
                        unit: sm::LengthUnit::Percent,
                        ..
                    } | sm::StyleValue::Keyword { .. }
                )
            })
}

#[cfg(test)]
mod tests {
    use super::{ReplacedLength, replaced_length};
    use crate::{
        engine::tests::{math_dimension, math_expression, math_sum},
        style::{FontUnitMetrics, LayoutEnvironment},
    };
    use dui_core::source_model as sm;

    #[test]
    fn percentless_expression_replaced_length_resolves_mixed_font_and_root_units() {
        let env = LayoutEnvironment {
            width: 1440.0,
            height: 920.0,
            viewport_gutter: 0.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        let value = math_expression(math_sum(vec![
            math_dimension(1.5, sm::LengthUnit::Em),
            math_dimension(0.5, sm::LengthUnit::Rem),
            sm::LengthExpressionNode::Product {
                factors: vec![
                    math_dimension(1.0, sm::LengthUnit::Px),
                    sm::LengthExpressionNode::Number { value: 2.0 },
                ],
            },
        ]));
        let ReplacedLength::Px(px) = replaced_length(Some(&value), env, 14.0) else {
            panic!("expected a resolved replaced length")
        };
        assert!((px - 31.0).abs() < 0.001, "{px}");
    }
}
