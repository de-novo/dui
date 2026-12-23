//! `var()` references and their fallbacks.

use std::collections::BTreeMap;

pub fn split_var_inner(inner: &str) -> Option<(&str, Option<&str>)> {
    let mut depth = 0usize;
    let mut quote = None;
    let mut escaped = false;
    for (index, c) in inner.char_indices() {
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
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                return Some((inner[..index].trim(), Some(inner[index + 1..].trim())));
            }
            _ => {}
        }
    }
    (quote.is_none()).then_some((inner.trim(), None))
}

pub fn split_var_argument(raw: &str) -> Option<(&str, Option<&str>)> {
    let inner = raw.strip_prefix("var(")?.strip_suffix(')')?;
    split_var_inner(inner)
}

/// Resolve one whole var() reference. A fallback is used only when the custom property is
/// proven absent or reset to an unusable `initial` value. An uncertain cascade never falls back:
/// whether the property exists is exactly what could not be proven.
pub fn resolved_var<'a>(
    raw: &'a str,
    vars: &BTreeMap<&'a str, Option<&'a str>>,
    depth: usize,
) -> Option<&'a str> {
    if depth >= 8 {
        return None;
    }
    let (name, fallback) = split_var_argument(raw)?;
    match vars.get(name) {
        Some(Some(value)) => {
            if value.eq_ignore_ascii_case("initial") {
                let fallback = fallback?;
                return if fallback.starts_with("var(") {
                    resolved_var(fallback, vars, depth + 1)
                } else {
                    Some(fallback)
                };
            }
            // Theme variables commonly alias another variable (`--default-font-family:
            // var(--font-sans)`). Follow that chain; a cycle or unknown link stays unresolved.
            if value.starts_with("var(") {
                resolved_var(value, vars, depth + 1)
            } else {
                Some(value)
            }
        }
        Some(None) => None,
        None => {
            let fallback = fallback?;
            if fallback.starts_with("var(") {
                resolved_var(fallback, vars, depth + 1)
            } else {
                Some(fallback)
            }
        }
    }
}

pub fn resolved_value_text<'a>(raw: &'a str, vars: &BTreeMap<&'a str, Option<&'a str>>) -> &'a str {
    if raw.starts_with("var(") {
        resolved_var(raw, vars, 0).unwrap_or(raw)
    } else {
        raw
    }
}

pub enum EmbeddedVarResolution {
    Value(String),
    Missing,
    Unknown,
}

pub fn resolve_embedded_var_parts(
    raw: &str,
    vars: &BTreeMap<&str, Option<&str>>,
    depth: usize,
) -> EmbeddedVarResolution {
    if depth >= 8 {
        return EmbeddedVarResolution::Unknown;
    }
    let mut out = String::new();
    let mut pos = 0usize;
    let mut quote = None;
    let mut escaped = false;
    while let Some(c) = raw[pos..].chars().next() {
        if let Some(mark) = quote {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == mark {
                quote = None;
            }
        } else if let Some(inner) = raw[pos..].strip_prefix("var(") {
            let Some(end) = closing_parenthesis(inner) else {
                return EmbeddedVarResolution::Unknown;
            };
            match embedded_var(&inner[..end], vars, depth) {
                EmbeddedVarResolution::Value(replacement) => out.push_str(&replacement),
                missing @ (EmbeddedVarResolution::Missing | EmbeddedVarResolution::Unknown) => {
                    return missing;
                }
            }
            pos += "var(".len() + end + 1;
            continue;
        } else if matches!(c, '"' | '\'') {
            quote = Some(c);
        }
        out.push(c);
        pos += c.len_utf8();
    }
    if quote.is_some() {
        EmbeddedVarResolution::Unknown
    } else {
        EmbeddedVarResolution::Value(out)
    }
}

/// The index of the `)` that closes a parenthesis opened before `text`.
fn closing_parenthesis(text: &str) -> Option<usize> {
    let mut nesting = 1usize;
    let mut quote = None;
    let mut escaped = false;
    for (index, c) in text.char_indices() {
        if escaped {
            escaped = false;
        } else if c == '\\' {
            escaped = true;
        } else if let Some(mark) = quote {
            if c == mark {
                quote = None;
            }
        } else {
            match c {
                '"' | '\'' => quote = Some(c),
                '(' => nesting += 1,
                ')' => {
                    nesting -= 1;
                    if nesting == 0 {
                        return Some(index);
                    }
                }
                _ => {}
            }
        }
    }
    None
}

/// The value of one `var()` with the arguments `inner`, or of its fallback.
fn embedded_var(
    inner: &str,
    vars: &BTreeMap<&str, Option<&str>>,
    depth: usize,
) -> EmbeddedVarResolution {
    let Some((name, fallback)) = split_var_inner(inner) else {
        return EmbeddedVarResolution::Unknown;
    };
    let value = match vars.get(name) {
        Some(Some(value)) if !value.eq_ignore_ascii_case("initial") => {
            resolve_embedded_var_parts(value, vars, depth + 1)
        }
        Some(Some(_)) | None => EmbeddedVarResolution::Missing,
        Some(None) => EmbeddedVarResolution::Unknown,
    };
    match (value, fallback) {
        (EmbeddedVarResolution::Missing, Some(fallback)) => {
            resolve_embedded_var_parts(fallback, vars, depth + 1)
        }
        (value, _) => value,
    }
}

pub fn resolve_embedded_vars(
    raw: &str,
    vars: &BTreeMap<&str, Option<&str>>,
    depth: usize,
) -> Option<String> {
    match resolve_embedded_var_parts(raw, vars, depth) {
        EmbeddedVarResolution::Value(value) => Some(value),
        EmbeddedVarResolution::Missing | EmbeddedVarResolution::Unknown => None,
    }
}
