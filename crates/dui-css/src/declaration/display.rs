//! The `display` grammar and its canonical pairs.

use crate::css_text::css_wide_keyword;
use dui_core::source_model::StyleValue as V;

fn display_comments_as_whitespace(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    let mut escaped = false;
    while let Some(c) = chars.next() {
        if escaped {
            out.push(c);
            escaped = false;
            continue;
        }
        if c == '\\' {
            out.push(c);
            escaped = true;
            continue;
        }
        if c == '/' && chars.peek() == Some(&'*') {
            chars.next();
            out.push(' ');
            let mut prev = '\0';
            for inner in chars.by_ref() {
                if prev == '*' && inner == '/' {
                    break;
                }
                prev = inner;
            }
            continue;
        }
        out.push(c);
    }
    out
}

fn display_tokens(raw: &str) -> Option<Vec<String>> {
    let stripped = display_comments_as_whitespace(raw);
    let mut out = Vec::new();
    for token in stripped.split_ascii_whitespace() {
        if !crate::syntax::is_css_ident_with_escapes(token) {
            return None;
        }
        out.push(crate::syntax::unescape_css(token).to_ascii_lowercase());
    }
    (!out.is_empty() && out.len() <= 3).then_some(out)
}

fn display_outside(token: &str) -> bool {
    matches!(token, "block" | "inline" | "run-in")
}

fn display_inside(token: &str) -> bool {
    matches!(
        token,
        "flow" | "flow-root" | "table" | "flex" | "grid" | "ruby" | "math"
    )
}

fn canonical_display_pair(outside: &str, inside: &str) -> String {
    match (outside, inside) {
        ("block", "flow") => "block".into(),
        ("block", "flow-root") => "flow-root".into(),
        ("inline", "flow") => "inline".into(),
        ("inline", "flow-root") => "inline-block".into(),
        ("run-in", "flow") => "run-in".into(),
        ("block", "flex") => "flex".into(),
        ("inline", "flex") => "inline-flex".into(),
        ("block", "grid") => "grid".into(),
        ("inline", "grid") => "inline-grid".into(),
        ("block", "table") => "table".into(),
        ("inline", "table") => "inline-table".into(),
        ("inline", "ruby") => "ruby".into(),
        ("inline", "math") => "math".into(),
        _ => format!("{outside} {inside}"),
    }
}

fn canonical_list_item_display(outside: &str, inside: &str) -> String {
    let mut parts = Vec::new();
    if outside != "block" {
        parts.push(outside);
    }
    if inside != "flow" {
        parts.push(inside);
    }
    parts.push("list-item");
    parts.join(" ")
}

fn display_keyword(raw: &str) -> Option<String> {
    let tokens = display_tokens(raw)?;
    let single = match tokens.as_slice() {
        [token] => Some(token.as_str()),
        _ => None,
    };
    if let Some(token) = single
        && matches!(token, "-webkit-flex" | "-webkit-inline-flex")
    {
        return Some(
            if token == "-webkit-flex" {
                "flex"
            } else {
                "inline-flex"
            }
            .into(),
        );
    }
    if let Some(token) = single
        && (matches!(
            token,
            "contents"
                | "none"
                | "table-row-group"
                | "table-header-group"
                | "table-footer-group"
                | "table-row"
                | "table-cell"
                | "table-column-group"
                | "table-column"
                | "table-caption"
                | "ruby-base"
                | "ruby-text"
                | "ruby-base-container"
                | "ruby-text-container"
                | "inline-block"
                | "inline-table"
                | "inline-flex"
                | "inline-grid"
        ))
    {
        return Some(token.into());
    }
    if single == Some("list-item") {
        return Some("list-item".into());
    }

    let list_item = tokens
        .iter()
        .filter(|token| token.as_str() == "list-item")
        .count();
    if list_item > 1 {
        return None;
    }
    let mut outside = None;
    let mut inside = None;
    for token in &tokens {
        if token == "list-item" {
            continue;
        }
        if display_outside(token) && outside.is_none() {
            outside = Some(token.as_str());
            continue;
        }
        let list_item_inside = matches!(token.as_str(), "flow" | "flow-root");
        let inside_valid = if list_item == 1 {
            list_item_inside
        } else {
            display_inside(token)
        };
        if inside_valid && inside.is_none() {
            inside = Some(token.as_str());
            continue;
        }
        return None;
    }
    if list_item == 1 {
        let outside = outside.unwrap_or("block");
        let inside = inside.unwrap_or("flow");
        return Some(canonical_list_item_display(outside, inside));
    }
    if single.is_some() {
        let token = single?;
        if display_outside(token) {
            outside = Some(token);
        } else if display_inside(token) {
            inside = Some(token);
        }
    }
    match (outside, inside, tokens.len()) {
        (Some(outside), Some(inside), 2) => Some(canonical_display_pair(outside, inside)),
        (Some(outside), None, 1) => Some(canonical_display_pair(outside, "flow")),
        (None, Some(inside), 1) => {
            let outside = if matches!(inside, "ruby" | "math") {
                "inline"
            } else {
                "block"
            };
            Some(canonical_display_pair(outside, inside))
        }
        _ => None,
    }
}

pub(super) fn display_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword {
            value: keyword.to_owned(),
        };
    }
    if let Some(keyword) = display_keyword(raw) {
        return V::Keyword { value: keyword };
    }
    V::Unresolved {
        text: raw.into(),
        reason: "Unsupported display value".into(),
        refinement: None,
    }
}
