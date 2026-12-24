//! Container names and the parts of the `container` shorthand.

use crate::cascade::ident::container_name_ident;

pub(super) fn container_name_token_end(query: &str) -> usize {
    let mut end = 0usize;
    while let Some(c) = query.get(end..).and_then(|rest| rest.chars().next()) {
        if c.is_ascii_whitespace() || c == '(' {
            break;
        }
        if c != '\\' {
            end += c.len_utf8();
            continue;
        }
        end += 1;
        let mut hex_digits = 0usize;
        while hex_digits < 6
            && query
                .get(end..)
                .and_then(|rest| rest.chars().next())
                .is_some_and(|next| next.is_ascii_hexdigit())
        {
            end += query[end..].chars().next().map_or(0, char::len_utf8);
            hex_digits += 1;
        }
        if hex_digits > 0 {
            if query[end..].starts_with("\r\n") {
                end += 2;
            } else if let Some(next) = query.get(end..).and_then(|rest| rest.chars().next())
                && next.is_whitespace()
            {
                end += next.len_utf8();
            }
        } else if let Some(next) = query.get(end..).and_then(|rest| rest.chars().next())
            && !matches!(next, '\n' | '\r' | '\u{000c}')
        {
            end += next.len_utf8();
        }
    }
    end
}

/// Decoded custom identifiers in a `container-name` value (CSS Containment 3 §4.1).
/// Returns `None` when the value is not exactly a whitespace-separated ident list;
/// `none` and CSS-wide keywords are keywords rather than name lists and are handled
/// by the typed value parser.
pub fn container_name_idents(raw: &str) -> Option<Vec<String>> {
    let mut out = Vec::new();
    let mut position = 0usize;
    while position < raw.len() {
        while let Some(c) = raw
            .get(position..)
            .and_then(|rest| rest.chars().next())
            .filter(|c| c.is_ascii_whitespace())
        {
            position += c.len_utf8();
        }
        if position >= raw.len() {
            break;
        }
        let end = position + container_name_token_end(&raw[position..]);
        if end == position {
            return None;
        }
        out.push(container_name_ident(&raw[position..end])?);
        position = end;
        if position < raw.len()
            && !raw[position..]
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_whitespace())
        {
            return None;
        }
    }
    (!out.is_empty()).then_some(out)
}

/// The decoded names and container type in a `container` shorthand value
/// (CSS Containment 3 §4.3). An empty name vector is the `none` name value.
/// CSS-wide keywords are not shorthand component values here; callers handle
/// them before using this decomposition.
pub fn container_shorthand_parts(raw: &str) -> Option<(Vec<String>, String)> {
    let (names, type_) = match raw.split_once('/') {
        Some((left, right)) => (left.trim(), Some(right.trim())),
        None => (raw.trim(), None),
    };
    let type_value = match type_ {
        None => "normal",
        Some(keyword) => {
            let keyword = keyword.to_ascii_lowercase();
            match keyword.as_str() {
                "normal" => "normal",
                "size" => "size",
                "inline-size" => "inline-size",
                _ => return None,
            }
        }
    };
    if names.is_empty() {
        return None;
    }
    let names = if names.eq_ignore_ascii_case("none") {
        Vec::new()
    } else {
        container_name_idents(names)?
    };
    Some((names, type_value.to_owned()))
}
