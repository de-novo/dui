//! Parses the text of a property after its custom properties were substituted.

use super::calc::{parse_calc_length_viewport, parse_length_text};
use super::color::{parse_color_text, split_top_level_whitespace};
use super::value_text::style_value_css_text;
use crate::options::Viewport;
use dui_core::source_model as sm;
use std::collections::BTreeSet;

pub(super) fn parse_substituted_value(
    text: &str,
    viewport: Option<Viewport>,
) -> Option<sm::StyleValue> {
    let text = text.trim();
    if let Some(value) = parse_length_text(text) {
        return Some(value);
    }
    if let Some(value) = parse_calc_length_viewport(text, viewport) {
        return Some(value);
    }
    if let Some(value) = parse_color_text(text) {
        return Some(value);
    }
    if let Ok(value) = text.parse::<f64>()
        && value.is_finite()
    {
        return Some(sm::StyleValue::Number { value });
    }
    if !text.is_empty()
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Some(sm::StyleValue::Keyword {
            value: text.to_owned(),
        });
    }
    None
}

pub(super) fn normalize_font_family_list(raw: &str) -> Option<String> {
    dui_css::value::font_family_list(raw)
}

fn has_top_level_slash(text: &str) -> bool {
    let mut depth = 0usize;
    let mut quote = None;
    let mut escaped = false;
    for character in text.chars() {
        if escaped {
            escaped = false;
            continue;
        }
        if character == '\\' {
            escaped = true;
            continue;
        }
        if let Some(mark) = quote {
            if character == mark {
                quote = None;
            }
            continue;
        }
        match character {
            '"' | '\'' => quote = Some(character),
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            '/' if depth == 0 => return true,
            _ => {}
        }
    }
    false
}

pub(super) fn evaluate_shorthand_components(text: &str, viewport: Option<Viewport>) -> String {
    split_top_level_whitespace(text)
        .into_iter()
        .map(|token| {
            let lower = token.to_ascii_lowercase();
            let math_function = ["calc(", "min(", "max(", "clamp("]
                .iter()
                .any(|prefix| lower.starts_with(prefix));
            if !math_function || has_top_level_slash(token) {
                return token.to_owned();
            }
            parse_substituted_value(token, viewport)
                .filter(|value| {
                    matches!(
                        value,
                        sm::StyleValue::Length { .. } | sm::StyleValue::Number { .. }
                    )
                })
                .and_then(|value| style_value_css_text(&value))
                .unwrap_or_else(|| token.to_owned())
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub(super) fn decomposed_shorthand_value(
    declaration_css_property: &str,
    text: &str,
    css_properties: &BTreeSet<String>,
    from: &sm::StyleSource,
    viewport: Option<Viewport>,
) -> Option<sm::StyleValue> {
    let evaluated = evaluate_shorthand_components(text, viewport);
    let expanded =
        dui_css::expand_declaration(declaration_css_property, &evaluated, false, from.clone());
    expanded
        .longhands
        .iter()
        .find(|longhand| css_properties.contains(&longhand.css_property))
        .or_else(|| {
            expanded
                .omitted_longhand_resets
                .iter()
                .find(|longhand| css_properties.contains(&longhand.css_property))
        })
        .map(|longhand| longhand.value.clone())
}

/// Whether a substituted declaration value is the empty token stream. CSS comments do
/// not produce component values (CSS Syntax 3 §3.1), so a comment-only custom property
/// substitute is empty just like whitespace-only input.
pub(super) fn css_token_stream_empty(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut at = 0usize;
    while at < bytes.len() {
        if bytes[at].is_ascii_whitespace() {
            at += 1;
        } else if bytes[at] == b'/' && bytes.get(at + 1) == Some(&b'*') {
            let mut end = at + 2;
            while end + 1 < bytes.len() && !(bytes[end] == b'*' && bytes[end + 1] == b'/') {
                end += 1;
            }
            if end + 1 >= bytes.len() {
                return false;
            }
            at = end + 2;
        } else {
            return false;
        }
    }
    true
}

/// The ordinary-property value produced by invalid-at-computed-value-time substitution
/// when that value is known locally. CSS Cascading 5 §4.5 makes the property behave as
/// `unset`; for the non-inherited sizing properties here that is the initial value.
pub(super) fn invalid_substitution_value(property: sm::StyleProperty) -> Option<sm::StyleValue> {
    match property {
        sm::StyleProperty::Width | sm::StyleProperty::Height => Some(sm::StyleValue::Keyword {
            value: "auto".into(),
        }),
        _ => None,
    }
}
