//! The parts of the `font` shorthand.

use super::vars::resolve_embedded_vars;
use dui_core::source_model::StyleValue as V;
use std::collections::BTreeMap;

pub fn valid_font_family(part: &str) -> bool {
    let part = part.trim();
    if part.is_empty() {
        return false;
    }
    let mut chars = part.char_indices();
    let Some((_, mark @ ('"' | '\''))) = chars.next() else {
        return !part.chars().any(|c| {
            c.is_control() || matches!(c, ',' | ';' | '{' | '}' | '(' | ')' | '"' | '\'')
        });
    };
    let mut escaped = false;
    for (index, c) in chars {
        if escaped {
            escaped = false;
        } else if c == '\\' {
            escaped = true;
        } else if c == mark {
            return part[index + c.len_utf8()..].trim().is_empty();
        }
    }
    false
}

pub fn valid_font_family_list(raw: &str) -> bool {
    let mut parts = 0usize;
    let mut start = 0usize;
    let mut quote = None;
    let mut escaped = false;
    let mut valid = true;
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
            ',' => {
                parts += 1;
                valid = valid && valid_font_family(&raw[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    quote.is_none() && valid && valid_font_family(&raw[start..]) && parts + 1 > 0
}

pub struct FontShorthand<'a> {
    pub size: &'a str,
    pub line_height: Option<&'a str>,
    pub family: &'a str,
    pub weight: Option<&'a str>,
}

pub fn font_size_token(raw: &str) -> bool {
    crate::value::numeric_length(raw).is_some()
        || matches!(
            raw,
            "xx-small"
                | "x-small"
                | "small"
                | "medium"
                | "large"
                | "x-large"
                | "xx-large"
                | "xxx-large"
                | "smaller"
                | "larger"
                | "math"
        )
}

pub fn font_weight_token(raw: &str) -> bool {
    matches!(raw, "normal" | "bold" | "bolder" | "lighter")
        || matches!(raw.parse::<u32>(), Ok(value) if (100..=900).contains(&value) && value % 100 == 0)
}

pub fn parse_font_shorthand(raw: &str) -> Option<FontShorthand<'_>> {
    let mut words = Vec::new();
    let mut offset = 0usize;
    for word in raw.split_ascii_whitespace() {
        let start = raw[offset..].find(word)? + offset;
        let end = start + word.len();
        words.push((word, start, end));
        offset = end;
    }
    for (index, (word, _, end)) in words.iter().enumerate() {
        let (size, line_height) = word.split_once('/').map_or((*word, None), |(size, line)| {
            (size, (!line.is_empty()).then_some(line))
        });
        if !font_size_token(size) {
            continue;
        }
        let family = raw[*end..].trim();
        if family.is_empty() || !valid_font_family_list(family) {
            return None;
        }
        // Style, variant and stretch keywords may precede the size. Weight is the
        // only one represented in the model; when omitted the shorthand resets it
        // to normal.
        let weight = words[..index]
            .iter()
            .rev()
            .find_map(|(word, _, _)| font_weight_token(word).then_some(*word));
        return Some(FontShorthand {
            size,
            line_height,
            family,
            weight,
        });
    }
    None
}

pub fn font_family_value(raw: &str, vars: &BTreeMap<&str, Option<&str>>) -> Option<V> {
    let resolved = resolve_embedded_vars(raw, vars, 0)?;
    let resolved = resolved.trim();
    valid_font_family_list(resolved).then(|| V::Keyword {
        value: resolved.into(),
    })
}
