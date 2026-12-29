//! Shadow text after substitution and the scalar parts of a single shadow.

use super::calc::LengthContext;
use super::calc::{parse_calc_length, parse_length_text};
use super::color::{parse_color_text, split_top_level_whitespace};
use super::evidence::Decision;
use super::value_text::style_value_css_text;
use dui_core::source_model as sm;

fn split_shadow_layers(text: &str) -> Option<Vec<&str>> {
    let mut layers = Vec::new();
    let mut start = 0usize;
    let mut depth = 0usize;
    for (index, character) in text.char_indices() {
        match character {
            '(' => depth += 1,
            ')' => depth = depth.checked_sub(1)?,
            ',' if depth == 0 => {
                let layer = text[start..index].trim();
                if layer.is_empty() {
                    return None;
                }
                layers.push(layer);
                start = index + 1;
            }
            _ => {}
        }
    }
    if depth != 0 {
        return None;
    }
    let layer = text[start..].trim();
    if layer.is_empty() {
        return None;
    }
    layers.push(layer);
    Some(layers)
}

/// Canonicalize a substituted `box-shadow` list through the same built-CSS grammar
/// `dui-css` applies to compiled rules, so a value resolved through `var()` serializes
/// exactly like one written directly in a built sheet: every layer is an optional
/// `inset`, two to four pixel lengths and one explicit hex color (`#rrggbb` or
/// `#rrggbbaa`), layers joined by `", "`, or the whole value is `none`. Colors must be
/// explicit: an omitted color is `currentcolor`, whose value belongs to a different
/// element property and must not be guessed here. Anything outside that grammar keeps
/// the declaration unresolved rather than dropping or rewriting layers.
pub(super) fn parse_box_shadow_text(text: &str) -> Option<sm::StyleValue> {
    let sm::StyleValue::Keyword { value } =
        dui_css::cascade::typed_value("box-shadow", text.trim())
    else {
        return None;
    };
    // CSS-wide keywords are not shadow lists; a substituted value cannot produce one.
    (!matches!(
        value.as_str(),
        "inherit" | "initial" | "unset" | "revert" | "revert-layer"
    ))
    .then_some(sm::StyleValue::Keyword { value })
}

pub(super) fn declaration_value_without_importance(text: &str) -> &str {
    let trimmed = text.trim();
    if trimmed.len() >= "!important".len()
        && trimmed[trimmed.len() - "!important".len()..].eq_ignore_ascii_case("!important")
    {
        trimmed[..trimmed.len() - "!important".len()].trim_end()
    } else {
        trimmed
    }
}

pub(super) fn parse_backdrop_blur_text(
    text: &str,
    lengths: LengthContext,
) -> Option<sm::StyleValue> {
    let inner = text
        .trim()
        .strip_prefix("blur(")
        .and_then(|value| value.strip_suffix(')'))?;
    parse_length_text(inner)
        .or_else(|| parse_calc_length(inner, lengths))
        .or_else(|| {
            let expression = dui_css::math::length_expression(inner).ok()?;
            (!expression.contains_percentage())
                .then_some(sm::StyleValue::LengthExpression { expression })
        })
}

pub(super) fn typed_math_substitution(
    css_property: &str,
    text: &str,
) -> Option<Result<sm::StyleValue, String>> {
    if !dui_css::math::complete_math_function_value(text) {
        return None;
    }
    Some(
        match dui_css::cascade::typed_value(css_property, text.trim()) {
            sm::StyleValue::Unresolved { reason, .. } => Err(reason),
            value => Ok(value),
        },
    )
}

pub(super) fn shadow_scalar_value(
    property: sm::StyleProperty,
    text: &str,
) -> Option<Option<sm::StyleValue>> {
    use sm::StyleProperty as P;
    if !matches!(
        property,
        P::ShadowX | P::ShadowY | P::ShadowBlur | P::ShadowSpread | P::ShadowColor
    ) {
        return None;
    }
    let typed = parse_box_shadow_text(text)?;
    let sm::StyleValue::Keyword { value: canonical } = typed else {
        return None;
    };
    if canonical.eq_ignore_ascii_case("none") {
        return Some(None);
    }
    let layers = split_shadow_layers(&canonical)?;
    let [layer] = layers.as_slice() else {
        return Some(None);
    };
    if layer
        .split_ascii_whitespace()
        .any(|token| token.eq_ignore_ascii_case("inset"))
    {
        return Some(None);
    }
    // Canonical layer: two to four pixel lengths followed by one hex color.
    let tokens = split_top_level_whitespace(layer);
    let (color, length_tokens) = tokens.split_last()?;
    if !(2..=4).contains(&length_tokens.len()) || !color.starts_with('#') {
        return None;
    }
    let color = match parse_color_text(color) {
        Some(sm::StyleValue::Color { value, .. }) => value,
        _ => return None,
    };
    let mut lengths = Vec::new();
    for token in length_tokens {
        match parse_length_text(token) {
            Some(sm::StyleValue::Length {
                value,
                unit: sm::LengthUnit::Px,
            }) => lengths.push(value),
            _ => return None,
        }
    }
    // Omitted blur and spread are zero (CSS Backgrounds 3 §7.1).
    lengths.resize(4, 0.0);
    let scalar = match property {
        P::ShadowX | P::ShadowY | P::ShadowBlur | P::ShadowSpread => {
            let index = match property {
                P::ShadowX => 0,
                P::ShadowY => 1,
                P::ShadowBlur => 2,
                P::ShadowSpread => 3,
                _ => unreachable!(),
            };
            sm::StyleValue::Length {
                value: lengths[index],
                unit: sm::LengthUnit::Px,
            }
        }
        P::ShadowColor => sm::StyleValue::Color {
            value: color,
            css: None,
        },
        _ => unreachable!(),
    };
    Some(Some(scalar))
}

pub(super) fn derive_shadow_scalar_decision(
    decision: Decision,
    property: sm::StyleProperty,
) -> Decision {
    use sm::StyleProperty as P;
    if !matches!(
        property,
        P::ShadowX | P::ShadowY | P::ShadowBlur | P::ShadowSpread | P::ShadowColor
    ) {
        return decision;
    }
    let Decision::Winner {
        value,
        from,
        rule_id,
        declaration_css_property,
    } = decision
    else {
        return decision;
    };
    if matches!(
        value,
        sm::StyleValue::Length { .. } | sm::StyleValue::Color { .. }
    ) {
        return Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        };
    }
    let Some(text) = style_value_css_text(&value) else {
        return Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        };
    };
    match shadow_scalar_value(property, &text) {
        Some(Some(projected)) => Decision::Winner {
            value: projected,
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
