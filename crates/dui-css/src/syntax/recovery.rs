//! Tells spec-valid constructs that `tree-sitter-css` marks as errors from real errors.

use super::ident::{
    is_container_name, is_css_ident_char, is_css_ident_with_escapes, is_escaped_dashed_ident,
};
use super::layers::collect_dotted_layer_ranges;
use super::string::strip_css_comments;
use crate::cascade::{parse_selector, split_selector_list};
use crate::source::children;
use dui_core::source_model as m;
use tree_sitter::Node as Ast;

fn parse_format_after(src: &str, mut pos: usize) -> Option<(usize, usize)> {
    let bytes = src.as_bytes();
    while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
        pos += 1;
    }
    if !src.get(pos..pos + 7)?.eq_ignore_ascii_case("format(") {
        return None;
    }
    let fmt_open = pos + 6;
    pos += 7;
    while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
        pos += 1;
    }
    let quote = *bytes.get(pos)?;
    if !matches!(quote, b'"' | b'\'') {
        return None;
    }
    pos += 1;
    let content_start = pos;
    let mut escaped = false;
    while pos < bytes.len() {
        let b = bytes[pos];
        if escaped {
            escaped = false;
        } else if b == b'\\' {
            escaped = true;
        } else if b == quote {
            break;
        } else if matches!(b, b'\n' | b'\r') {
            return None;
        }
        pos += 1;
    }
    if pos >= bytes.len() || bytes[pos] != quote || pos == content_start {
        return None;
    }
    pos += 1;
    while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
        pos += 1;
    }
    if bytes.get(pos) != Some(&b')') {
        return None;
    }
    Some((fmt_open, pos))
}

fn unquoted_url_error(src: &str, n: Ast<'_>, parent: Ast<'_>) -> bool {
    let (decl, full_end, in_block) = match parent.kind() {
        "declaration" => {
            let mut end = parent.end_byte();
            if let Some(next) = parent.next_sibling()
                && next.is_error()
                && &src[next.byte_range()] == ")"
                && src[parent.end_byte()..next.start_byte()]
                    .bytes()
                    .all(|b| b.is_ascii_whitespace())
            {
                end = next.end_byte();
            }
            (parent, end, false)
        }
        "binary_expression" => {
            let Some(gp) = parent.parent().filter(|p| p.kind() == "declaration") else {
                return false;
            };
            let mut end = gp.end_byte();
            if let Some(next) = gp.next_sibling()
                && next.is_error()
                && &src[next.byte_range()] == ")"
                && src[gp.end_byte()..next.start_byte()]
                    .bytes()
                    .all(|b| b.is_ascii_whitespace())
            {
                end = next.end_byte();
            }
            (gp, end, false)
        }
        "block" if &src[n.byte_range()] == ")" => {
            let Some(prev) = n.prev_sibling() else {
                return false;
            };
            if prev.kind() != "declaration"
                || !src[prev.end_byte()..n.start_byte()]
                    .bytes()
                    .all(|b| b.is_ascii_whitespace())
            {
                return false;
            }
            (prev, n.end_byte(), true)
        }
        _ => return false,
    };
    let Some(value_start) = decl
        .children(&mut decl.walk())
        .find(|c| c.kind() == ":")
        .map(|c| c.end_byte())
    else {
        return false;
    };
    let slice = &src[..full_end];
    let bytes = slice.as_bytes();
    let mut pos = value_start;
    while pos < full_end {
        match bytes[pos] {
            b'"' | b'\'' => {
                let quote = bytes[pos];
                pos += 1;
                let mut escaped = false;
                while pos < full_end {
                    let b = bytes[pos];
                    if escaped {
                        escaped = false;
                    } else if b == b'\\' {
                        escaped = true;
                    } else if b == quote {
                        pos += 1;
                        break;
                    }
                    pos += 1;
                }
                continue;
            }
            b'/' if bytes.get(pos + 1) == Some(&b'*') => {
                pos += 2;
                while pos + 1 < full_end && !(bytes[pos] == b'*' && bytes[pos + 1] == b'/') {
                    pos += 1;
                }
                pos = (pos + 2).min(full_end);
                continue;
            }
            _ => {}
        }
        let boundary = pos == value_start
            || !(bytes[pos - 1].is_ascii_alphanumeric()
                || matches!(bytes[pos - 1], b'-' | b'_')
                || !bytes[pos - 1].is_ascii());
        if boundary
            && slice
                .get(pos..pos + 4)
                .is_some_and(|head| head.eq_ignore_ascii_case("url("))
        {
            let url_open = pos + 3;
            let mut cursor = pos + 4;
            while cursor < full_end && bytes[cursor].is_ascii_whitespace() {
                cursor += 1;
            }
            if cursor < full_end && !matches!(bytes[cursor], b'"' | b'\'') {
                let body_start = cursor;
                while let Some(c) = slice[cursor..].chars().next() {
                    if c.is_control()
                        || c.is_whitespace()
                        || matches!(c, '"' | '\'' | '(' | ')' | '\\' | '{' | '}' | ';')
                    {
                        break;
                    }
                    cursor += c.len_utf8();
                }
                let body_end = cursor;
                while cursor < full_end && bytes[cursor].is_ascii_whitespace() {
                    cursor += 1;
                }
                if body_end > body_start && bytes.get(cursor) == Some(&b')') {
                    let url_close = cursor;
                    let fmt = parse_format_after(slice, url_close + 1);
                    let start = n.start_byte();
                    let end = n.end_byte();
                    if in_block {
                        let closing = fmt.map_or(url_close, |(_, fmt_close)| fmt_close);
                        if start == closing && end == closing + 1 {
                            return true;
                        }
                    } else if (start == url_open && end <= url_close)
                        || (start == url_close && end == url_close + 1)
                        || fmt.is_some_and(|(fmt_open, fmt_close)| {
                            (start == url_close && end == fmt_open + 1)
                                || (start == fmt_close && end == fmt_close + 1)
                        })
                    {
                        return true;
                    }
                    pos = fmt.map_or(url_close + 1, |(_, fmt_close)| fmt_close + 1);
                    continue;
                }
            }
        }
        pos += 1;
    }
    false
}

fn balanced_parentheses(text: &str) -> bool {
    let mut depth = 0usize;
    for c in text.chars() {
        match c {
            '(' => depth += 1,
            ')' => {
                let Some(next) = depth.checked_sub(1) else {
                    return false;
                };
                depth = next;
            }
            _ => {}
        }
    }
    depth == 0
}

fn selector_ast_clean(ast: &m::CssSelectorAst) -> bool {
    if ast.parse_error || ast.compounds.is_empty() {
        return false;
    }
    ast.compounds.iter().all(|compound| {
        compound.pseudo_classes.iter().all(|pseudo| {
            if matches!(pseudo.name.as_str(), "is" | "where" | "not" | "has") {
                !pseudo.selectors.is_empty() && pseudo.selectors.iter().all(selector_ast_clean)
            } else {
                true
            }
        })
    })
}

fn has_escaped_attr_in_selector_fn(header: &str) -> bool {
    let lower = header.to_ascii_lowercase();
    let has_fn = [":not(", ":where(", ":is(", ":has("]
        .iter()
        .any(|needle| lower.contains(needle));
    has_fn && header.contains('[') && header.contains('\\')
}

fn escaped_selector_fn_error(src: &str, n: Ast<'_>) -> bool {
    let mut cur = n.parent();
    while let Some(ancestor) = cur {
        if ancestor.kind() == "rule_set" {
            let Some(block) = children(ancestor)
                .into_iter()
                .find(|c| c.kind() == "block" && !c.is_missing())
            else {
                return false;
            };
            if n.end_byte() > block.start_byte() {
                return false;
            }
            let header = strip_css_comments(&src[ancestor.start_byte()..block.start_byte()]);
            let header = header.trim();
            if header.is_empty()
                || header.contains(['{', '}', ';'])
                || !has_escaped_attr_in_selector_fn(header)
            {
                return false;
            }
            let selectors = split_selector_list(header);
            return !selectors.is_empty()
                && selectors
                    .into_iter()
                    .all(|selector| selector_ast_clean(&parse_selector(selector).0));
        }
        cur = ancestor.parent();
    }
    false
}

fn escaped_custom_property_error(src: &str, n: Ast<'_>, parent: Ast<'_>) -> bool {
    if parent.kind() != "declaration" {
        return false;
    }
    let Some(colon) = parent
        .children(&mut parent.walk())
        .find(|c| c.kind() == ":")
    else {
        return false;
    };
    if n.end_byte() > colon.start_byte() {
        return false;
    }
    let Some(prop_name) = src.get(parent.start_byte()..colon.start_byte()) else {
        return false;
    };
    if !is_escaped_dashed_ident(prop_name.trim()) {
        return false;
    }
    let Some(rest) = src.get(colon.end_byte()..parent.end_byte()) else {
        return false;
    };
    !rest.trim_end_matches(';').trim().is_empty()
}

fn grid_bracket_ident_list_error(src: &str, n: Ast<'_>) -> bool {
    let mut cur = n.parent();
    while let Some(ancestor) = cur {
        if ancestor.kind() == "grid_value" {
            let text = &src[ancestor.byte_range()];
            let Some(inner) = text.strip_prefix('[').and_then(|s| s.strip_suffix(']')) else {
                return false;
            };
            if ancestor
                .children(&mut ancestor.walk())
                .any(|c| c.is_missing())
            {
                return false;
            }
            let parts: Vec<&str> = inner.split_ascii_whitespace().collect();
            return !parts.is_empty() && parts.into_iter().all(is_css_ident_with_escapes);
        }
        if matches!(
            ancestor.kind(),
            "declaration" | "rule_set" | "block" | "stylesheet"
        ) {
            return false;
        }
        cur = ancestor.parent();
    }
    false
}

// The CSS grammar can group the operator and an escaped unquoted value
// into one ERROR node. Only accept a complete identifier between the parsed
// attribute name and a real closing bracket.
fn escaped_attribute_value(src: &str, node: Ast<'_>) -> bool {
    if !node
        .prev_sibling()
        .is_some_and(|n| n.kind() == "attribute_name" && !n.has_error())
        || !node
            .next_sibling()
            .is_some_and(|n| n.kind() == "]" && !n.is_missing())
    {
        return false;
    }
    let text = &src[node.byte_range()];
    ["=", "~=", "|=", "^=", "$=", "*="].iter().any(|op| {
        text.strip_prefix(op).is_some_and(|value| {
            let ident = value.trim_start_matches([' ', '\t', '\n', '\r', '\x0c']);
            ident.contains('\\') && is_css_ident_with_escapes(ident)
        })
    })
}

fn recoverable(src: &str, n: Ast<'_>, dotted_layers: &[(usize, usize)]) -> bool {
    if dotted_layers
        .iter()
        .any(|(start, end)| n.start_byte() >= *start && n.end_byte() <= *end)
    {
        return true;
    }
    if n.is_missing()
        && n.kind() == "important"
        && n.parent().is_some_and(|parent| {
            parent.kind() == "declaration"
                && src[parent.byte_range()]
                    .split_once(':')
                    .is_some_and(|(name, value)| {
                        let name = name.trim();
                        name.starts_with("--")
                            && is_css_ident_with_escapes(name)
                            && value.trim().is_empty()
                    })
        })
    {
        return true;
    }
    if !n.is_error() {
        return false;
    }
    let Some(parent) = n.parent() else {
        return false;
    };
    let text = &src[n.byte_range()];
    let matched = match parent.kind() {
        "parenthesized_query" => {
            !text.contains(['{', '}', ';'])
                && (text.starts_with("<=")
                    || text.starts_with(">=")
                    || text.starts_with('<')
                    || text.starts_with('>'))
        }
        "arguments" => text == ",",
        "at_rule" => {
            !text.contains(['{', '}', ';'])
                && (text.starts_with("content ")
                    || parent.child(0).is_some_and(|kw| {
                        kw.kind() == "at_keyword"
                            && src[kw.byte_range()].eq_ignore_ascii_case("@container")
                            && n.prev_sibling().is_some_and(|prev| prev.id() == kw.id())
                    }) && (is_container_name(text)
                        && src[n.end_byte()..].starts_with(|c: char| c.is_ascii_whitespace())
                        && n.next_sibling()
                            .is_some_and(|next| next.kind().ends_with("_query"))
                        || text.starts_with('(') && balanced_parentheses(text)
                        || text
                            .split_once(|c: char| c.is_ascii_whitespace())
                            .is_some_and(|(name, query)| {
                                is_container_name(name)
                                    && !query.trim().is_empty()
                                    && balanced_parentheses(query)
                            })))
        }
        "declaration" => {
            escaped_custom_property_error(src, n, parent) || unquoted_url_error(src, n, parent)
        }
        "binary_expression" | "block" => {
            unquoted_url_error(src, n, parent) || grid_bracket_ident_list_error(src, n)
        }
        "grid_value" => grid_bracket_ident_list_error(src, n),
        "attribute_selector" if escaped_attribute_value(src, n) => true,
        "attribute_selector" => {
            matches!(text, "i" | "I" | "s" | "S")
                && n.next_sibling()
                    .is_some_and(|next| next.kind() == "]" && !next.is_missing())
                && n.prev_sibling().is_some_and(|prev| {
                    matches!(prev.kind(), "plain_value" | "string_value")
                        && !prev.is_missing()
                        && prev.prev_sibling().is_some_and(|op| {
                            matches!(op.kind(), "=" | "~=" | "|=" | "^=" | "$=" | "*=")
                        })
                })
        }
        "class_name" => !text.is_empty() && text.chars().all(is_css_ident_char) && !text.is_ascii(),
        _ => false,
    };
    matched || escaped_selector_fn_error(src, n)
}

/// Return every non-recoverable `ERROR` or `MISSING` node in `root`, in source order.
pub fn unrecoverable_errors<'a>(src: &str, root: Ast<'a>) -> Vec<Ast<'a>> {
    if !root.has_error() {
        return Vec::new();
    }
    let dotted_layers = collect_dotted_layer_ranges(src, root);
    let mut out = Vec::new();
    let mut pending = vec![root];
    while let Some(n) = pending.pop() {
        if !n.has_error() {
            continue;
        }
        if n.is_error() || n.is_missing() {
            if !recoverable(src, n, &dotted_layers) {
                out.push(n);
            }
            continue;
        }
        let mut cursor = n.walk();
        let kids: Vec<_> = n.children(&mut cursor).collect();
        pending.extend(kids.into_iter().rev());
    }
    out
}

pub fn has_structural_error(src: &str, root: Ast<'_>) -> bool {
    !unrecoverable_errors(src, root).is_empty()
}
