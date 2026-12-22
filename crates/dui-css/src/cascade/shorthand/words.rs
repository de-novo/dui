//! Splits shorthand values into words and sides.

use crate::cascade::typed_value::typed_value;
use dui_core::source_model as m;

pub(super) fn longhand(css_property: &str, raw: &str) -> m::BuiltCssLonghand {
    m::BuiltCssLonghand {
        css_property: css_property.into(),
        value: typed_value(css_property, raw),
    }
}

pub(crate) fn css_words(raw: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = None;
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
            ')' | ']' => depth = depth.saturating_sub(1),
            c if c.is_whitespace() && depth == 0 => {
                if let Some(from) = start.take() {
                    out.push(&raw[from..index]);
                }
            }
            _ => {}
        }
        if !c.is_whitespace() && start.is_none() {
            start = Some(index);
        }
    }
    if let Some(from) = start {
        out.push(&raw[from..]);
    }
    out
}

pub(super) fn four_sides(raw: &str) -> Option<[&str; 4]> {
    match css_words(raw).as_slice() {
        [a] => Some([a, a, a, a]),
        [a, b] => Some([a, b, a, b]),
        [a, b, c] => Some([a, b, c, b]),
        [a, b, c, d] => Some([a, b, c, d]),
        _ => None,
    }
}

fn var_references_stay_inside_functions(raw: &str) -> bool {
    let lower = raw.to_ascii_lowercase();
    if !lower.contains("var(") {
        return false;
    }
    let bytes = lower.as_bytes();
    let mut depth = 0usize;
    let mut quote = None;
    let mut escaped = false;
    let mut index = 0usize;
    while index < bytes.len() {
        let byte = bytes[index];
        if escaped {
            escaped = false;
            index += 1;
            continue;
        }
        if byte == b'\\' {
            escaped = true;
            index += 1;
            continue;
        }
        if let Some(mark) = quote {
            if byte == mark {
                quote = None;
            }
            index += 1;
            continue;
        }
        if matches!(byte, b'"' | b'\'') {
            quote = Some(byte);
            index += 1;
            continue;
        }
        if bytes[index..].starts_with(b"var(") && depth == 0 {
            return false;
        }
        match byte {
            b'(' | b'[' => depth += 1,
            b')' | b']' => depth = depth.saturating_sub(1),
            _ => {}
        }
        index += 1;
    }
    true
}

pub(super) fn fixed_shape_var_shorthand(name: &str, value: &str) -> bool {
    matches!(
        name,
        "padding"
            | "margin"
            | "inset"
            | "padding-inline"
            | "margin-inline"
            | "padding-block"
            | "margin-block"
            | "inset-inline"
            | "inset-block"
    ) && css_words(value).iter().all(|word| {
        !word.to_ascii_lowercase().contains("var(") || var_references_stay_inside_functions(word)
    })
}
