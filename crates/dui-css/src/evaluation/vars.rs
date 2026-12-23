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
    while pos < raw.len() {
        let Some(c) = raw[pos..].chars().next() else {
            break;
        };
        if let Some(mark) = quote {
            out.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == mark {
                quote = None;
            }
            pos += c.len_utf8();
            continue;
        }
        if raw[pos..].starts_with("var(") {
            let inner_start = pos + 4;
            let mut cursor = inner_start;
            let mut nesting = 1usize;
            let mut inner_quote = None;
            let mut inner_escaped = false;
            let mut end = None;
            while cursor < raw.len() {
                let Some(inner) = raw[cursor..].chars().next() else {
                    break;
                };
                if inner_escaped {
                    inner_escaped = false;
                } else if inner == '\\' {
                    inner_escaped = true;
                } else if let Some(mark) = inner_quote {
                    if inner == mark {
                        inner_quote = None;
                    }
                } else {
                    match inner {
                        '"' | '\'' => inner_quote = Some(inner),
                        '(' => nesting += 1,
                        ')' => {
                            nesting = nesting.saturating_sub(1);
                            if nesting == 0 {
                                end = Some(cursor);
                                break;
                            }
                        }
                        _ => {}
                    }
                }
                cursor += inner.len_utf8();
            }
            let Some(end) = end else {
                return EmbeddedVarResolution::Unknown;
            };
            let Some((name, fallback)) = split_var_inner(&raw[inner_start..end]) else {
                return EmbeddedVarResolution::Unknown;
            };
            let state = match vars.get(name) {
                Some(Some(value)) if !value.eq_ignore_ascii_case("initial") => {
                    resolve_embedded_var_parts(value, vars, depth + 1)
                }
                Some(Some(_)) | None => EmbeddedVarResolution::Missing,
                Some(None) => EmbeddedVarResolution::Unknown,
            };
            let resolved = match state {
                EmbeddedVarResolution::Value(value) => EmbeddedVarResolution::Value(value),
                EmbeddedVarResolution::Unknown => EmbeddedVarResolution::Unknown,
                EmbeddedVarResolution::Missing => {
                    if let Some(fallback) = fallback {
                        resolve_embedded_var_parts(fallback, vars, depth + 1)
                    } else {
                        EmbeddedVarResolution::Missing
                    }
                }
            };
            match resolved {
                EmbeddedVarResolution::Value(replacement) => out.push_str(&replacement),
                EmbeddedVarResolution::Missing => return EmbeddedVarResolution::Missing,
                EmbeddedVarResolution::Unknown => return EmbeddedVarResolution::Unknown,
            }
            pos = end + 1;
            continue;
        }
        if c == '"' || c == '\'' {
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
