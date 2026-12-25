//! Tells spec-valid constructs that `tree-sitter-css` marks as errors from real errors.

use super::ident::{
    is_container_name, is_css_ident_char, is_css_ident_with_escapes, is_escaped_dashed_ident,
};
use super::layers::collect_dotted_layer_ranges;
use super::string::strip_css_comments;
use crate::cascade::{nested_selector, parse_selector, split_selector_list};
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

/// The declaration an error node belongs to.
struct BrokenDeclaration<'a> {
    node: Ast<'a>,
    /// Where its text ends, a `)` the parser left outside included.
    end: usize,
    /// The error is that `)`, a sibling of the declaration in the block.
    error_follows: bool,
}

fn only_whitespace(text: &str) -> bool {
    text.bytes().all(|b| b.is_ascii_whitespace())
}

/// The end of a declaration, or of the stray `)` straight after it.
fn end_with_parenthesis(src: &str, declaration: Ast<'_>) -> usize {
    let end = declaration.end_byte();
    declaration
        .next_sibling()
        .filter(|next| {
            next.is_error()
                && &src[next.byte_range()] == ")"
                && only_whitespace(&src[end..next.start_byte()])
        })
        .map_or(end, |next| next.end_byte())
}

fn broken_declaration<'a>(
    src: &str,
    error: Ast<'a>,
    parent: Ast<'a>,
) -> Option<BrokenDeclaration<'a>> {
    let node = match parent.kind() {
        "declaration" => parent,
        "binary_expression" => parent.parent().filter(|p| p.kind() == "declaration")?,
        "block" if &src[error.byte_range()] == ")" => {
            let node = error.prev_sibling().filter(|previous| {
                previous.kind() == "declaration"
                    && only_whitespace(&src[previous.end_byte()..error.start_byte()])
            })?;
            return Some(BrokenDeclaration {
                node,
                end: error.end_byte(),
                error_follows: true,
            });
        }
        _ => return None,
    };
    Some(BrokenDeclaration {
        node,
        end: end_with_parenthesis(src, node),
        error_follows: false,
    })
}

/// The end of the string or comment that starts at `pos`. Both may lack their end.
fn quoted_end(bytes: &[u8], pos: usize) -> Option<usize> {
    match bytes[pos] {
        quote @ (b'"' | b'\'') => {
            let mut at = pos + 1;
            while at < bytes.len() && bytes[at] != quote {
                at += if bytes[at] == b'\\' { 2 } else { 1 };
            }
            Some((at + 1).min(bytes.len()))
        }
        b'/' if bytes.get(pos + 1) == Some(&b'*') => {
            let body = pos + 2;
            let end = bytes[body..].windows(2).position(|pair| pair == b"*/");
            Some(end.map_or(bytes.len(), |end| body + end + 2))
        }
        _ => None,
    }
}

/// A valid unquoted `url(…)` and the `format(…)` after it, as byte positions of parentheses.
struct UnquotedUrl {
    open: usize,
    close: usize,
    format: Option<(usize, usize)>,
}

fn unquoted_url_at(text: &str, pos: usize) -> Option<UnquotedUrl> {
    let bytes = text.as_bytes();
    let whole_word = |previous: u8| {
        !(previous.is_ascii_alphanumeric()
            || matches!(previous, b'-' | b'_')
            || !previous.is_ascii())
    };
    if !text.get(pos..pos + 4)?.eq_ignore_ascii_case("url(")
        || !pos.checked_sub(1).is_none_or(|at| whole_word(bytes[at]))
    {
        return None;
    }
    let skip_whitespace = |mut at: usize| {
        while bytes.get(at).is_some_and(u8::is_ascii_whitespace) {
            at += 1;
        }
        at
    };
    let start = skip_whitespace(pos + 4);
    let length = text[start..]
        .find(|c: char| {
            c.is_control()
                || c.is_whitespace()
                || matches!(c, '"' | '\'' | '(' | ')' | '\\' | '{' | '}' | ';')
        })
        .filter(|length| *length > 0)?;
    let close = skip_whitespace(start + length);
    (bytes.get(close) == Some(&b')')).then(|| UnquotedUrl {
        open: pos + 3,
        close,
        format: parse_format_after(text, close + 1),
    })
}

impl UnquotedUrl {
    /// Whether the parser marks exactly a part of this valid token as an error.
    fn explains(&self, error: Ast<'_>, error_follows: bool) -> bool {
        let (start, end) = (error.start_byte(), error.end_byte());
        if error_follows {
            let closing = self.format.map_or(self.close, |(_, close)| close);
            return start == closing && end == closing + 1;
        }
        (start == self.open && end <= self.close)
            || (start == self.close && end == self.close + 1)
            || self.format.is_some_and(|(open, close)| {
                (start == self.close && end == open + 1) || (start == close && end == close + 1)
            })
    }

    fn end(&self) -> usize {
        self.format.map_or(self.close, |(_, close)| close) + 1
    }
}

fn unquoted_url_error(src: &str, n: Ast<'_>, parent: Ast<'_>) -> bool {
    let Some(declaration) = broken_declaration(src, n, parent) else {
        return false;
    };
    let node = declaration.node;
    let colon = node.children(&mut node.walk()).find(|c| c.kind() == ":");
    let Some(mut pos) = colon.map(|colon| colon.end_byte()) else {
        return false;
    };
    let text = &src[..declaration.end];
    while pos < text.len() {
        if let Some(end) = quoted_end(text.as_bytes(), pos) {
            pos = end;
        } else if let Some(url) = unquoted_url_at(text, pos) {
            if url.explains(n, declaration.error_follows) {
                return true;
            }
            pos = url.end();
        } else {
            pos += 1;
        }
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

/// Whether `&` starts a compound after a space, as in `.dark &` (CSS Nesting 1), which the
/// grammar does not know. The selector is read with the elements of the outer rule in its place.
fn nesting_after_space(header: &str) -> Option<String> {
    let spaced = header
        .match_indices('&')
        .any(|(at, _)| header[..at].ends_with(|before: char| before.is_ascii_whitespace()));
    spaced.then(|| nested_selector("*", header)).flatten()
}

/// An error before the block of a rule whose selectors dui reads completely itself.
fn selector_error(src: &str, n: Ast<'_>) -> bool {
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
            if header.is_empty() || header.contains(['{', '}', ';']) {
                return false;
            }
            let nested = nesting_after_space(header);
            if nested.is_none() && !has_escaped_attr_in_selector_fn(header) {
                return false;
            }
            let selectors = split_selector_list(nested.as_deref().unwrap_or(header));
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
    matched || selector_error(src, n)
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
