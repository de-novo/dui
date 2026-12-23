//! `grid-template-areas` strings.

use dui_core::source_model as m;
use dui_core::source_model::StyleValue as V;

const MAX_GRID_TEMPLATE_AREA_BYTES: usize = 65_536;

const MAX_GRID_TEMPLATE_AREA_CELLS: usize = 4_096;

pub(super) fn is_css_whitespace(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0c')
}

pub(super) fn trim_css_whitespace_start(mut input: &str) -> &str {
    loop {
        while let Some(c) = input.chars().next() {
            if is_css_whitespace(c) {
                input = &input[c.len_utf8()..];
            } else {
                break;
            }
        }
        if let Some(after) = input.strip_prefix("/*")
            && let Some((_, tail)) = after.split_once("*/")
        {
            input = tail;
            continue;
        }
        break;
    }
    input
}

/// Consume one CSS `<string-token>` starting at `input[0]` (CSS Syntax 3 §4.3.5).
pub(super) fn parse_css_string_token(input: &str) -> Result<(String, &str), &'static str> {
    let mut chars = input.char_indices().peekable();
    let Some((_, quote)) = chars.next() else {
        return Err("Expected quoted row string in grid-template-areas");
    };
    if !matches!(quote, '"' | '\'') {
        return Err("Expected quoted row string in grid-template-areas");
    }
    let mut out = String::new();
    while let Some((index, c)) = chars.next() {
        if c == quote {
            return Ok((out, &input[index + c.len_utf8()..]));
        }
        if matches!(c, '\n' | '\r' | '\x0c') {
            return Err("Unescaped newline in grid-template-areas string");
        }
        if c == '\\' {
            let Some((_, next)) = chars.next() else {
                return Err("Unterminated string in grid-template-areas");
            };
            if next == '\r' {
                if let Some(&(_, '\n')) = chars.peek() {
                    chars.next();
                }
                continue;
            }
            if matches!(next, '\n' | '\x0c') {
                continue;
            }
            if next.is_ascii_hexdigit() {
                let mut hex = String::new();
                hex.push(next);
                for _ in 0..5 {
                    if let Some(&(_, d)) = chars.peek()
                        && d.is_ascii_hexdigit()
                    {
                        hex.push(d);
                        chars.next();
                    } else {
                        break;
                    }
                }
                if let Some(&(_, ws)) = chars.peek()
                    && is_css_whitespace(ws)
                {
                    chars.next();
                    if ws == '\r'
                        && let Some(&(_, '\n')) = chars.peek()
                    {
                        chars.next();
                    }
                }
                let code = u32::from_str_radix(&hex, 16).unwrap_or(0);
                let decoded = if code == 0 || code > 0x10_FFFF {
                    '\u{FFFD}'
                } else {
                    char::from_u32(code).unwrap_or('\u{FFFD}')
                };
                out.push(decoded);
            } else {
                out.push(next);
            }
        } else {
            out.push(c);
        }
    }
    Err("Unterminated string in grid-template-areas")
}

/// Tokenize one `grid-template-areas` row string per CSS Grid 1 §7.3.
fn tokenize_grid_area_row(row: &str) -> Result<Vec<Option<String>>, &'static str> {
    let mut cells = Vec::new();
    let mut chars = row.chars().peekable();
    while let Some(&c) = chars.peek() {
        if is_css_whitespace(c) {
            chars.next();
            continue;
        }
        if c == '.' {
            while let Some(&'.') = chars.peek() {
                chars.next();
            }
            cells.push(None);
            continue;
        }
        if c.is_ascii_alphanumeric() || matches!(c, '_' | '-') || !c.is_ascii() {
            let mut name = String::new();
            while let Some(&ch) = chars.peek() {
                if ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-') || !ch.is_ascii() {
                    name.push(ch);
                    chars.next();
                } else {
                    break;
                }
            }
            cells.push(Some(name));
            continue;
        }
        return Err("Invalid token in grid-template-areas string");
    }
    if cells.is_empty() {
        return Err("Empty row string in grid-template-areas");
    }
    Ok(cells)
}

pub(super) fn build_grid_areas_value(
    row_strings: Vec<String>,
    raw_len: usize,
) -> Result<V, &'static str> {
    if raw_len > MAX_GRID_TEMPLATE_AREA_BYTES {
        return Err("grid-template-areas exceeds model size limit");
    }
    if row_strings.is_empty() {
        return Err("grid-template-areas requires at least one row");
    }
    let mut rows = Vec::with_capacity(row_strings.len());
    for row_str in row_strings {
        rows.push(tokenize_grid_area_row(&row_str)?);
    }
    let cols = rows[0].len();
    if rows
        .len()
        .checked_mul(cols)
        .is_none_or(|cells| cells > MAX_GRID_TEMPLATE_AREA_CELLS)
    {
        return Err("grid-template-areas exceeds model size limit");
    }
    m::grid_template_area_rects(&rows)?;
    Ok(V::GridAreas { rows })
}

/// Parse a `grid-template-areas` declaration per CSS Grid 1 §7.3.
/// Invalid non-rectangular, ragged, empty, or malformed matrices are rejected
/// and preserved as `StyleValue::Unresolved` with a precise reason.
pub fn grid_template_areas(raw: &str) -> V {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return V::Unresolved {
            text: raw.into(),
            reason: "Empty grid-template-areas value".into(),
            refinement: None,
        };
    }
    let lower = trimmed.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "none" | "inherit" | "initial" | "unset" | "revert" | "revert-layer"
    ) {
        return V::Keyword { value: lower };
    }
    if trimmed.len() > MAX_GRID_TEMPLATE_AREA_BYTES {
        return V::Unresolved {
            text: raw.into(),
            reason: "grid-template-areas exceeds model size limit".into(),
            refinement: None,
        };
    }
    let mut rest = trimmed;
    let mut row_strings = Vec::new();
    while !rest.is_empty() {
        rest = trim_css_whitespace_start(rest);
        if rest.is_empty() {
            break;
        }
        match parse_css_string_token(rest) {
            Ok((content, tail)) => {
                row_strings.push(content);
                rest = tail;
            }
            Err(reason) => {
                return V::Unresolved {
                    text: raw.into(),
                    reason: reason.into(),
                    refinement: None,
                };
            }
        }
    }
    match build_grid_areas_value(row_strings, trimmed.len()) {
        Ok(value) => value,
        Err(reason) => V::Unresolved {
            text: raw.into(),
            reason: reason.into(),
            refinement: None,
        },
    }
}

/// Returns `true` only when top-level `<string>` tokens in a `grid-template-areas`,
/// `grid-template`, or `grid` declaration definitely violate CSS Grid 1 §7.3 area matrix
/// validity (empty row string, invalid cell token, mismatched column count, or
/// non-rectangular named grid area). Returns `false` for size limits or any syntax
/// ambiguity so valid declarations are never dropped at parse time.
pub(crate) fn grid_template_areas_matrix_invalid(raw: &str) -> bool {
    let mut row_strings = Vec::new();
    let mut rest = raw;
    let mut depth = 0usize;
    while !rest.is_empty() {
        rest = trim_css_whitespace_start(rest);
        let Some(c) = rest.chars().next() else {
            break;
        };
        match c {
            '"' | '\'' if depth == 0 => {
                let Ok((content, tail)) = parse_css_string_token(rest) else {
                    return false;
                };
                row_strings.push(content);
                rest = tail;
            }
            '"' | '\'' => {
                let Ok((_, tail)) = parse_css_string_token(rest) else {
                    return false;
                };
                rest = tail;
            }
            '(' | '[' => {
                depth += 1;
                rest = &rest[1..];
            }
            ')' | ']' => {
                depth = depth.saturating_sub(1);
                rest = &rest[1..];
            }
            _ => {
                rest = &rest[c.len_utf8()..];
            }
        }
    }
    if row_strings.is_empty() {
        return false;
    }
    let mut rows = Vec::with_capacity(row_strings.len());
    for row_str in row_strings {
        match tokenize_grid_area_row(&row_str) {
            Ok(cells) => rows.push(cells),
            Err(_) => return true,
        }
    }
    matches!(
        m::grid_template_area_rects(&rows),
        Err("Empty row string in grid-template-areas"
            | "Mismatched column count in grid-template-areas"
            | "Invalid named cell token in grid-template-areas"
            | "Non-rectangular named grid area in grid-template-areas")
    )
}
