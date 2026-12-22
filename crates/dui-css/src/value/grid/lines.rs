//! Grid lines and spans.

use super::tracks::NUMERIC_GRID_SPAN_REASON;
use crate::value::length::css_components;
use dui_core::source_model as m;
use dui_core::source_model::StyleValue as V;

fn unresolved_grid_line(raw: &str, reason: &str) -> V {
    V::Unresolved {
        text: raw.into(),
        reason: reason.into(),
        refinement: None,
    }
}

fn numeric_grid_span_value(_raw: &str, span: i32) -> V {
    V::Keyword {
        value: format!("span {span}"),
    }
}

pub fn numeric_grid_span(value: &V) -> Option<f64> {
    if let V::Keyword { value } = value {
        let span = value.strip_prefix("span ")?.parse::<f64>().ok()?;
        return (span.is_finite() && span.fract() == 0.0 && span >= 1.0).then_some(span);
    }
    let V::Unresolved {
        reason,
        refinement: Some(refinement),
        ..
    } = value
    else {
        return None;
    };
    if reason != NUMERIC_GRID_SPAN_REASON {
        return None;
    }
    let V::Number { value } = refinement.as_ref() else {
        return None;
    };
    (value.is_finite() && value.fract() == 0.0 && *value >= 1.0).then_some(*value)
}

fn grid_ident(raw: &str) -> bool {
    let mut chars = raw.chars().peekable();
    let mut first = true;
    let mut saw = false;
    while let Some(c) = chars.next() {
        saw = true;
        if c == '\\' {
            if chars.next().is_none() {
                return false;
            }
            first = false;
            continue;
        }
        let valid = c.is_ascii_alphabetic() || c == '_' || c == '-' || !c.is_ascii();
        let digit = c.is_ascii_digit();
        if !valid && !digit {
            return false;
        }
        if first && digit {
            return false;
        }
        first = false;
    }
    saw
}

pub(super) fn grid_custom_ident(raw: &str) -> bool {
    m::is_valid_grid_line_name(raw.trim())
}

pub(super) fn split_grid_line_parts(raw: &str) -> Option<Vec<&str>> {
    let mut parts = Vec::new();
    let mut start = 0usize;
    let mut depth = 0usize;
    let mut quote = None;
    let mut escaped = false;
    for (index, c) in raw.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if c == '\\' {
            escaped = true;
            continue;
        }
        if let Some(mark) = quote {
            if c == mark {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.checked_sub(1)?,
            '/' if depth == 0 => {
                parts.push(raw[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
    }
    if depth != 0 || quote.is_some() || escaped {
        return None;
    }
    parts.push(raw[start..].trim());
    if parts.iter().any(|part| part.is_empty()) {
        return None;
    }
    Some(parts)
}

pub fn grid_line_pair(raw: &str) -> Option<[&str; 2]> {
    let parts = split_grid_line_parts(raw)?;
    match parts.as_slice() {
        [start] => Some([
            start,
            if grid_custom_ident(start) {
                start
            } else {
                "auto"
            },
        ]),
        [start, end] => Some([start, end]),
        _ => None,
    }
}

pub fn grid_line_value(raw: &str, allow_negative: bool) -> Option<V> {
    let raw = raw.trim();
    if matches!(
        raw.to_ascii_lowercase().as_str(),
        "auto" | "inherit" | "initial" | "unset" | "revert" | "revert-layer"
    ) {
        return Some(V::Keyword {
            value: raw.to_ascii_lowercase(),
        });
    }
    if raw.is_empty() {
        return None;
    }
    let words = css_components(raw)?;
    let lower: Vec<String> = words.iter().map(|word| word.to_ascii_lowercase()).collect();
    let span_count = lower.iter().filter(|word| word.as_str() == "span").count();
    if span_count > 0 {
        if span_count != 1 {
            return Some(unresolved_grid_line(
                raw,
                "Cannot determine grid line span value",
            ));
        }
        // CSS Grid 1 §8.3: `[ span && [ <integer [1,∞]> || <custom-ident> ] ]`.
        // `span` cannot sit between `<integer>` and `<custom-ident>`.
        if words.len() > 3
            || (words.len() == 3 && lower[0] != "span" && lower[words.len() - 1] != "span")
        {
            return Some(unresolved_grid_line(
                raw,
                "Cannot determine grid line span value",
            ));
        }
        let mut integer = None;
        let mut name: Option<&str> = None;
        let mut escaped_name = false;
        let mut malformed = false;
        for (word, lower) in words.iter().zip(lower.iter()) {
            if lower == "span" {
                continue;
            }
            if let Ok(value) = word.parse::<i32>() {
                if integer.replace(value).is_some() {
                    malformed = true;
                }
            } else if word.contains('\\') && grid_ident(word) {
                escaped_name = true;
            } else if m::is_valid_grid_line_name(word) {
                if name.replace(word).is_some() {
                    malformed = true;
                }
            } else {
                malformed = true;
            }
        }
        if malformed {
            return Some(unresolved_grid_line(
                raw,
                "Cannot determine grid line span value",
            ));
        }
        if escaped_name {
            return Some(unresolved_grid_line(
                raw,
                "Escaped named grid lines are not representable in the model",
            ));
        }
        if let Some(span) = integer
            && span < 1
        {
            return Some(unresolved_grid_line(
                raw,
                "Non-positive grid spans are not representable in the model",
            ));
        }
        return Some(match (integer, name) {
            (None, None) => {
                unresolved_grid_line(raw, "Grid line spans require an integer or named line")
            }
            (Some(span), None) => numeric_grid_span_value(raw, span),
            (index, Some(name)) => V::GridLine {
                name: name.into(),
                index,
                span: true,
            },
        });
    }
    if words.len() == 1 {
        let word = words[0];
        if let Ok(line) = word.parse::<i32>() {
            if line == 0 {
                return Some(unresolved_grid_line(raw, "Grid line zero is invalid"));
            }
            if !allow_negative && line < 0 {
                return Some(unresolved_grid_line(
                    raw,
                    "Negative grid line starts are not representable in the model",
                ));
            }
            return Some(V::Number {
                value: f64::from(line),
            });
        }
        if word.contains('\\') && grid_ident(word) {
            return Some(unresolved_grid_line(
                raw,
                "Escaped named grid lines are not representable in the model",
            ));
        }
        if m::is_valid_grid_line_name(word) {
            return Some(V::GridLine {
                name: word.into(),
                index: None,
                span: false,
            });
        }
        return Some(unresolved_grid_line(
            raw,
            "Cannot determine grid line value",
        ));
    }
    if words.len() == 2 {
        let mut integer = None;
        let mut name: Option<&str> = None;
        let mut escaped_name = false;
        let mut malformed = false;
        for word in &words {
            if let Ok(value) = word.parse::<i32>() {
                if integer.replace(value).is_some() {
                    malformed = true;
                }
            } else if word.contains('\\') && grid_ident(word) {
                escaped_name = true;
            } else if m::is_valid_grid_line_name(word) {
                if name.replace(word).is_some() {
                    malformed = true;
                }
            } else {
                malformed = true;
            }
        }
        if !malformed {
            if escaped_name {
                return Some(unresolved_grid_line(
                    raw,
                    "Escaped named grid lines are not representable in the model",
                ));
            }
            if let (Some(line), Some(name)) = (integer, name) {
                if line == 0 {
                    return Some(unresolved_grid_line(raw, "Grid line zero is invalid"));
                }
                return Some(V::GridLine {
                    name: name.into(),
                    index: Some(line),
                    span: false,
                });
            }
        }
    }
    Some(unresolved_grid_line(
        raw,
        "Cannot determine grid line value",
    ))
}
