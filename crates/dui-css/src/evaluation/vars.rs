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
    let mut rest = raw;
    loop {
        let Ok(start) = next_var(rest) else {
            return EmbeddedVarResolution::Unknown;
        };
        let Some(start) = start else {
            push_css_piece(&mut out, rest);
            return EmbeddedVarResolution::Value(out);
        };
        push_css_piece(&mut out, &rest[..start]);
        let Some((inner, after)) = var_arguments(&rest[start..]) else {
            return EmbeddedVarResolution::Unknown;
        };
        match embedded_var(inner, vars, depth) {
            EmbeddedVarResolution::Value(value) => push_css_piece(&mut out, &value),
            missing @ (EmbeddedVarResolution::Missing | EmbeddedVarResolution::Unknown) => {
                return missing;
            }
        }
        rest = after;
    }
}

/// Find a variable function outside strings, comments and URL tokens.
pub fn find_var_call(text: &str) -> Option<usize> {
    next_var(text).ok().flatten()
}

/// Split a function found by `find_var_call` into its arguments and the following text.
pub fn var_arguments(call: &str) -> Option<(&str, &str)> {
    if !call.get(..4)?.eq_ignore_ascii_case("var(") {
        return None;
    }
    let end = crate::syntax::consume_content_function(call, 3)?;
    Some((&call[4..end - 1], &call[end..]))
}

fn next_var(text: &str) -> Result<Option<usize>, ()> {
    use crate::syntax::{
        consume_content_function, consume_content_string, consume_css_escape, is_css_ident_char,
    };
    let mut pos = 0;
    while let Some(c) = text[pos..].chars().next() {
        let tail = &text[pos..];
        if matches!(c, '"' | '\'') {
            pos = consume_content_string(text, pos).ok_or(())?;
        } else if let Some(comment) = tail.strip_prefix("/*") {
            pos += comment.find("*/").ok_or(())? + 4;
        } else if c == '\\' {
            pos = consume_css_escape(text, pos).ok_or(())?;
        } else if let Some(prefix) = tail.get(..4)
            && prefix.eq_ignore_ascii_case("var(")
            && !text[..pos].ends_with(is_css_ident_char)
        {
            return Ok(Some(pos));
        } else if tail
            .get(..4)
            .is_some_and(|s| s.eq_ignore_ascii_case("url("))
            && !text[..pos].ends_with(is_css_ident_char)
        {
            pos = consume_content_function(text, pos + 3).ok_or(())?;
        } else {
            pos += c.len_utf8();
        }
    }
    Ok(None)
}

/// CSS Variables §3 substitutes tokens. Keep adjacent values apart when
/// serializing them for the property parser, including a number and its apparent unit.
pub fn push_css_piece(out: &mut String, piece: &str) {
    use crate::syntax::is_css_ident_char;
    if let (Some(left), Some(right)) = (out.chars().next_back(), piece.chars().next())
        && ((is_css_ident_char(left) && (is_css_ident_char(right) || matches!(right, '(' | '\\')))
            || (left.is_ascii_digit() && matches!(right, '%' | '.'))
            // Shorthand parsers split on whitespace even after a complete percentage.
            || (left == '%' && crate::css_text::scan_number(piece, &mut 0).is_some())
            || (matches!(left, '.' | '+') && right.is_ascii_digit())
            || (matches!(left, '#' | '@') && is_css_ident_char(right))
            || (left == '/' && right == '*'))
    {
        out.push(' ');
    }
    out.push_str(piece);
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

#[test]
fn adjacent_variable_tokens_remain_separate() {
    let vars = BTreeMap::from([
        ("--s", Some("10px")),
        ("--t", Some("40px")),
        ("--n", Some("1")),
    ]);
    for (raw, expected) in [
        ("var(--s)var(--t)", "10px 40px"),
        ("var(--s)solid red", "10px solid red"),
        ("var(--n)px", "1 px"),
        ("var(--s)40px", "10px 40px"),
        ("var(--p,10%)var(--q,.5%)", "10% .5%"),
        ("calc(var(--p,10%)+ 2px)", "calc(10%+ 2px)"),
        (r#""10%40px"var(--t)"#, r#""10%40px"40px"#),
        ("var(--d,.15s)var(--e,ease)", ".15s ease"),
        ("url(data:var(--s))", "url(data:var(--s))"),
        ("myvar(--s)", "myvar(--s)"),
        (r"var(--missing,a\)b)", r"a\)b"),
        (r#""var(--s)"var(--s)"#, r#""var(--s)"10px"#),
        ("url('var(--s)')", "url('var(--s)')"),
        ("var(--s),var(--t)", "10px,40px"),
    ] {
        assert_eq!(
            resolve_embedded_vars(raw, &vars, 0).as_deref(),
            Some(expected)
        );
    }
}
