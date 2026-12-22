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

const ESCAPED_LINE_NAME: &str = "Escaped named grid lines are not representable in the model";

/// The integer and the name written in one grid line value, in either order.
#[derive(Default)]
struct GridLineWords<'a> {
    integer: Option<i32>,
    name: Option<&'a str>,
    escaped_name: bool,
}

impl<'a> GridLineWords<'a> {
    fn read(words: impl Iterator<Item = &'a str>) -> Option<Self> {
        let mut out = Self::default();
        for word in words {
            let repeated = if let Ok(value) = word.parse::<i32>() {
                out.integer.replace(value).is_some()
            } else if word.contains('\\') && grid_ident(word) {
                out.escaped_name = true;
                false
            } else if m::is_valid_grid_line_name(word) {
                out.name.replace(word).is_some()
            } else {
                return None;
            };
            if repeated {
                return None;
            }
        }
        Some(out)
    }
}

/// CSS Grid 1 §8.3: `[ span && [ <integer [1,∞]> || <custom-ident> ] ]`.
/// `span` cannot sit between `<integer>` and `<custom-ident>`.
fn grid_span(raw: &str, words: &[&str]) -> V {
    let is_span = |word: &&str| word.eq_ignore_ascii_case("span");
    let undetermined = || unresolved_grid_line(raw, "Cannot determine grid line span value");
    let one_span = words.iter().filter(|word| is_span(word)).count() == 1;
    let span_in_the_middle = words.len() == 3 && is_span(&words[1]);
    if !one_span || words.len() > 3 || span_in_the_middle {
        return undetermined();
    }
    let Some(line) = GridLineWords::read(words.iter().copied().filter(|word| !is_span(word)))
    else {
        return undetermined();
    };
    if line.escaped_name {
        return unresolved_grid_line(raw, ESCAPED_LINE_NAME);
    }
    if line.integer.is_some_and(|span| span < 1) {
        return unresolved_grid_line(
            raw,
            "Non-positive grid spans are not representable in the model",
        );
    }
    match (line.integer, line.name) {
        (None, None) => {
            unresolved_grid_line(raw, "Grid line spans require an integer or named line")
        }
        (Some(span), None) => numeric_grid_span_value(raw, span),
        (index, Some(name)) => V::GridLine {
            name: name.into(),
            index,
            span: true,
        },
    }
}

fn numbered_grid_line(raw: &str, line: i32, allow_negative: bool) -> V {
    if line == 0 {
        return unresolved_grid_line(raw, "Grid line zero is invalid");
    }
    if !allow_negative && line < 0 {
        return unresolved_grid_line(
            raw,
            "Negative grid line starts are not representable in the model",
        );
    }
    V::Number {
        value: f64::from(line),
    }
}

fn named_grid_line(raw: &str, name: &str, index: Option<i32>) -> V {
    if index == Some(0) {
        return unresolved_grid_line(raw, "Grid line zero is invalid");
    }
    V::GridLine {
        name: name.into(),
        index,
        span: false,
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
    if words.iter().any(|word| word.eq_ignore_ascii_case("span")) {
        return Some(grid_span(raw, &words));
    }
    let line = (words.len() <= 2)
        .then(|| GridLineWords::read(words.iter().copied()))
        .flatten()
        .unwrap_or_default();
    if line.escaped_name {
        return Some(unresolved_grid_line(raw, ESCAPED_LINE_NAME));
    }
    Some(match (line.integer, line.name) {
        (Some(number), None) => numbered_grid_line(raw, number, allow_negative),
        (index, Some(name)) => named_grid_line(raw, name, index),
        (None, None) => unresolved_grid_line(raw, "Cannot determine grid line value"),
    })
}
