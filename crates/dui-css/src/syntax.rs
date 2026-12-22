//! Shared CSS syntax helpers: cascade layer ordering (CSS Cascade 5), dotted `@layer` AST
//! recovery, and classification of spec-valid constructs that `tree-sitter-css` marks as errors.
use crate::cascade::{parse_selector, split_selector_list};
use crate::source::children;
use dui_core::source_model as m;
use std::borrow::Cow;
use tree_sitter::Node as Ast;

pub fn is_css_ident_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_' || (!c.is_ascii() && !c.is_whitespace() && !c.is_control())
}

pub fn is_css_ident_char(c: char) -> bool {
    c.is_ascii_alphanumeric()
        || matches!(c, '-' | '_')
        || (!c.is_ascii() && !c.is_whitespace() && !c.is_control())
}

pub fn is_css_ident(s: &str) -> bool {
    let rest = if let Some(rest) = s.strip_prefix("--") {
        return !rest.is_empty() && rest.chars().all(is_css_ident_char);
    } else if let Some(rest) = s.strip_prefix('-') {
        rest
    } else {
        s
    };
    let mut chars = rest.chars();
    chars.next().is_some_and(is_css_ident_start) && chars.all(is_css_ident_char)
}

/// Consume one CSS escape sequence starting at `\` and return the byte offset immediately after it.
pub fn consume_css_escape(s: &str, backslash: usize) -> Option<usize> {
    let after = backslash + 1;
    let first = s.get(after..)?.chars().next()?;
    if matches!(first, '\n' | '\r' | '\x0c') {
        return None;
    }
    if first.is_ascii_hexdigit() {
        let mut pos = after;
        let mut count = 0usize;
        while count < 6
            && let Some(c) = s.get(pos..).and_then(|rest| rest.chars().next())
            && c.is_ascii_hexdigit()
        {
            pos += c.len_utf8();
            count += 1;
        }
        if let Some(c) = s.get(pos..).and_then(|rest| rest.chars().next()) {
            if c == '\r' && s.as_bytes().get(pos + 1) == Some(&b'\n') {
                pos += 2;
            } else if matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0c') {
                pos += 1;
            }
        }
        Some(pos)
    } else {
        Some(after + first.len_utf8())
    }
}

/// Validate a CSS `<ident-token>` that may contain CSS escape sequences.
pub fn is_css_ident_with_escapes(s: &str) -> bool {
    if s.is_empty() {
        return false;
    }
    let mut pos = 0usize;
    if let Some(rest) = s.strip_prefix("--") {
        if rest.is_empty() {
            return false;
        }
        pos = 2;
    } else {
        if s.starts_with('-') {
            pos = 1;
        }
        let Some(first) = s.get(pos..).and_then(|rest| rest.chars().next()) else {
            return false;
        };
        if first == '\\' {
            let Some(next) = consume_css_escape(s, pos) else {
                return false;
            };
            pos = next;
        } else if is_css_ident_start(first) {
            pos += first.len_utf8();
        } else {
            return false;
        }
    }
    while pos < s.len() {
        let Some(c) = s.get(pos..).and_then(|rest| rest.chars().next()) else {
            return false;
        };
        if c == '\\' {
            let Some(next) = consume_css_escape(s, pos) else {
                return false;
            };
            pos = next;
        } else if is_css_ident_char(c) {
            pos += c.len_utf8();
        } else {
            return false;
        }
    }
    true
}

/// Decode CSS escape sequences in an identifier or other token text.
pub fn unescape_css(raw: &str) -> String {
    let mut out = String::new();
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        let mut hex = String::new();
        while hex.len() < 6 && chars.peek().is_some_and(|next| next.is_ascii_hexdigit()) {
            if let Some(next) = chars.next() {
                hex.push(next);
            }
        }
        if hex.is_empty() {
            if let Some(next) = chars.next()
                && !matches!(next, '\n' | '\r' | '\x0c')
            {
                out.push(next);
            }
            continue;
        }
        if let Ok(code) = u32::from_str_radix(&hex, 16)
            && let Some(decoded) = char::from_u32(if code == 0 { 0xfffd } else { code })
        {
            out.push(decoded);
        }
        if chars.peek() == Some(&'\r') {
            chars.next();
            if chars.peek() == Some(&'\n') {
                chars.next();
            }
        } else if chars.peek().is_some_and(|next| next.is_whitespace()) {
            chars.next();
        }
    }
    out
}

/// Whether `s` is a valid CSS `<dashed-ident>` containing at least one CSS escape sequence.
pub fn is_escaped_dashed_ident(s: &str) -> bool {
    s.starts_with("--") && s.contains('\\') && is_css_ident_with_escapes(s)
}

enum ImportanceToken {
    Bang { start: usize },
    Ident { text: String },
    Other,
}

fn consume_comment_token(src: &str, start: usize) -> usize {
    let mut pos = start + 2;
    while pos < src.len() {
        if src[pos..].starts_with("*/") {
            return pos + 2;
        }
        let Some(c) = src[pos..].chars().next() else {
            break;
        };
        pos += c.len_utf8();
    }
    pos
}

/// Accept one complete CSS string token. Quotes, counters, images, adjacent
/// strings and alternatives require separate generated-content semantics.
pub fn literal_content(raw: &str) -> Option<String> {
    let raw = raw.trim_matches([' ', '\t', '\r', '\n', '\x0c']);
    let quote = raw.chars().next()?;
    if !matches!(quote, '\'' | '"') || raw.len() > 4096 {
        return None;
    }
    let mut text = String::new();
    let mut pos = 1;
    while pos < raw.len() {
        let c = raw[pos..].chars().next()?;
        if c == quote {
            return (pos + 1 == raw.len() && !text.is_empty() && text.len() <= 512).then_some(text);
        }
        if matches!(c, '\0' | '\n' | '\r' | '\x0c') {
            return None;
        }
        if c == '\\' {
            let end = consume_css_escape(raw, pos)?;
            let escape = &raw[pos + 1..end];
            let first = escape.chars().next()?;
            if first.is_ascii_hexdigit() {
                let code = u32::from_str_radix(escape.trim_end(), 16).ok()?;
                text.push(
                    char::from_u32(code)
                        .filter(|&c| c != '\0')
                        .unwrap_or('\u{fffd}'),
                );
            } else if first == '\0' {
                return None;
            } else {
                text.push(first);
            }
            pos = end;
        } else {
            text.push(c);
            pos += c.len_utf8();
        }
    }
    None
}

/// Decode one complete CSS string token, quotes included (CSS Syntax 3 §4.3.5).
pub(crate) fn decode_string_token(raw: &str) -> Option<String> {
    let quote = raw.chars().next().filter(|c| matches!(c, '\'' | '"'))?;
    if raw.len() < 2 || consume_content_string(raw, 0)? != raw.len() {
        return None;
    }
    let body = raw.get(1..raw.len() - quote.len_utf8())?;
    let mut text = String::new();
    let mut pos = 0;
    while let Some(c) = body[pos..].chars().next() {
        if c != '\\' {
            text.push(c);
            pos += c.len_utf8();
            continue;
        }
        // An escaped newline continues the string and adds nothing.
        let after = &body[pos + 1..];
        if let Some(newline) = ["\r\n", "\n", "\r", "\x0c"]
            .into_iter()
            .find(|newline| after.starts_with(newline))
        {
            pos += 1 + newline.len();
            continue;
        }
        let end = consume_css_escape(body, pos)?;
        text.push_str(&unescape_css(&body[pos..end]));
        pos = end;
    }
    Some(text)
}

fn consume_string_token(src: &str, start: usize) -> usize {
    let Some(quote) = src[start..].chars().next() else {
        return src.len();
    };
    let mut pos = start + quote.len_utf8();
    while pos < src.len() {
        let Some(c) = src[pos..].chars().next() else {
            break;
        };
        pos += c.len_utf8();
        if c == '\\' {
            if let Some(next) = src[pos..].chars().next() {
                pos += next.len_utf8();
            }
            continue;
        }
        if c == quote || matches!(c, '\n' | '\r' | '\x0c') {
            break;
        }
    }
    pos
}

pub(crate) fn consume_ident_token(src: &str, start: usize) -> Option<usize> {
    let mut pos = start;
    if src[pos..].starts_with("--") {
        pos += 2;
    } else {
        if src[pos..].starts_with('-') {
            pos += 1;
        }
        let c = src.get(pos..)?.chars().next()?;
        if c == '\\' {
            pos = consume_css_escape(src, pos)?;
        } else if is_css_ident_start(c) {
            pos += c.len_utf8();
        } else {
            return None;
        }
    }
    while pos < src.len() {
        let Some(c) = src[pos..].chars().next() else {
            break;
        };
        if c == '\\' {
            pos = consume_css_escape(src, pos)?;
        } else if is_css_ident_char(c) {
            pos += c.len_utf8();
        } else {
            break;
        }
    }
    Some(pos)
}

fn importance_tokens(src: &str) -> Option<Vec<ImportanceToken>> {
    let mut tokens = Vec::new();
    let mut pos = 0usize;
    while pos < src.len() {
        let c = src[pos..].chars().next()?;
        if c.is_ascii_whitespace() {
            pos += c.len_utf8();
            continue;
        }
        if src[pos..].starts_with("/*") {
            pos = consume_comment_token(src, pos);
            continue;
        }
        if matches!(c, '"' | '\'') {
            pos = consume_string_token(src, pos);
            tokens.push(ImportanceToken::Other);
            continue;
        }
        if c == '!' {
            tokens.push(ImportanceToken::Bang { start: pos });
            pos += 1;
            continue;
        }
        if let Some(end) = consume_ident_token(src, pos) {
            let raw = &src[pos..end];
            if src[end..].starts_with('(') {
                tokens.push(ImportanceToken::Other);
            } else {
                tokens.push(ImportanceToken::Ident {
                    text: unescape_css(raw),
                });
            }
            pos = end;
            continue;
        }
        tokens.push(ImportanceToken::Other);
        pos += c.len_utf8();
    }
    Some(tokens)
}

/// Decode a list of literal keywords, excluding an optional importance suffix.
/// Functions, including pending substitutions, are never literal lists.
pub(crate) fn declaration_keywords(value: &str) -> Option<Vec<String>> {
    let mut tokens = importance_tokens(value)?;
    if matches!(tokens.as_slice(), [.., ImportanceToken::Bang { .. }, ImportanceToken::Ident { text }]
        if text.eq_ignore_ascii_case("important"))
    {
        tokens.truncate(tokens.len() - 2);
    }
    tokens
        .into_iter()
        .map(|token| match token {
            ImportanceToken::Ident { text } => Some(text.to_ascii_lowercase()),
            ImportanceToken::Bang { .. } | ImportanceToken::Other => None,
        })
        .collect()
}

/// Whether a `content` value can contain one of the four quote keywords.
/// `Unknown` is deliberately conservative: callers may use `No` as a negative
/// proof, but must never use `Yes` as positive generated-text evidence.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ContentQuoteUse {
    No,
    Yes,
    Unknown,
}

impl ContentQuoteUse {
    pub fn creates_quote(self) -> bool {
        !matches!(self, Self::No)
    }
}

fn quote_ident_use(ident: &str) -> ContentQuoteUse {
    match ident.to_ascii_lowercase().as_str() {
        // `no-*` inserts no mark itself, but it still changes the quote nesting
        // depth and can therefore change the text of a later open/close quote.
        "open-quote" | "close-quote" | "no-open-quote" | "no-close-quote" => ContentQuoteUse::Yes,
        // `content` is not inherited (CSS Content 3 §1), so `unset` is its
        // initial value. Explicit inheritance and reversion still depend on
        // evidence outside this one declaration.
        "normal" | "none" | "contents" | "initial" | "unset" => ContentQuoteUse::No,
        _ => ContentQuoteUse::Unknown,
    }
}

pub(crate) fn consume_content_string(src: &str, start: usize) -> Option<usize> {
    let quote = src.get(start..)?.chars().next()?;
    let mut pos = start + quote.len_utf8();
    while pos < src.len() {
        let c = src[pos..].chars().next()?;
        if c == quote {
            return Some(pos + quote.len_utf8());
        }
        if matches!(c, '\0' | '\n' | '\r' | '\x0c') {
            return None;
        }
        if c == '\\' {
            let after = pos + 1;
            let next = src.get(after..).and_then(|rest| rest.chars().next())?;
            if next == '\n' || next == '\r' || next == '\x0c' {
                pos = after + next.len_utf8();
                if next == '\r' && src.as_bytes().get(pos) == Some(&b'\n') {
                    pos += 1;
                }
            } else {
                pos = consume_css_escape(src, pos)?;
            }
        } else {
            pos += c.len_utf8();
        }
    }
    None
}

pub(crate) fn consume_content_function(src: &str, open: usize) -> Option<usize> {
    let mut pos = open + 1;
    let mut depth = 1usize;
    while pos < src.len() {
        let c = src[pos..].chars().next()?;
        match c {
            '(' => {
                depth += 1;
                pos += 1;
            }
            ')' => {
                depth -= 1;
                pos += 1;
                if depth == 0 {
                    return Some(pos);
                }
            }
            '"' | '\'' => pos = consume_content_string(src, pos)?,
            '/' if src[pos..].starts_with("/*") => {
                let end = src[pos + 2..].find("*/")?;
                pos += 2 + end + 2;
            }
            _ => pos += c.len_utf8(),
        }
    }
    None
}

/// Bare identifiers at the top level of a content value. Strings, counters,
/// attributes and images do not interpret their contents as quote keywords,
/// so their inner text is deliberately not returned.
fn content_idents(raw: &str) -> Option<Vec<String>> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos < raw.len() {
        let c = raw[pos..].chars().next()?;
        if c.is_whitespace() || c == ',' || c == '/' && !raw[pos..].starts_with("/*") {
            pos += c.len_utf8();
            continue;
        }
        if c == '/' && raw[pos..].starts_with("/*") {
            let end = raw[pos + 2..].find("*/")?;
            pos += 2 + end + 2;
            continue;
        }
        if matches!(c, '\u{22}' | '\u{27}') {
            pos = consume_content_string(raw, pos)?;
            continue;
        }
        if let Some(end) = consume_ident_token(raw, pos) {
            let token = &raw[pos..end];
            let name = unescape_css(token).to_ascii_lowercase();
            pos = end;
            if raw[pos..].starts_with('(') {
                // var() substitution happens before content parsing and can
                // introduce any component sequence. env() is not a content
                // primitive whose result this proof can bound either.
                if matches!(name.as_str(), "var" | "env") {
                    return None;
                }
                pos = consume_content_function(raw, pos)?;
                continue;
            }
            out.push(name);
            continue;
        }
        // An unrecognized token makes the local content grammar unknown. It
        // cannot be dismissed as quote-free merely because it did not spell a
        // recognized keyword in this partial lexer.
        return None;
    }
    Some(out)
}

/// Classify a raw `content` declaration value for quote-keyword evidence
/// (CSS Content 3 §2.4). The lexer is only precise enough to protect the
/// negative proof; unknown or invalid constructs are never treated as absent.
pub fn content_quote_use(raw: &str) -> ContentQuoteUse {
    let Some(idents) = content_idents(raw) else {
        return ContentQuoteUse::Unknown;
    };
    let mut unknown = false;
    for ident in idents {
        match quote_ident_use(&ident) {
            ContentQuoteUse::Yes => return ContentQuoteUse::Yes,
            ContentQuoteUse::Unknown => unknown = true,
            ContentQuoteUse::No => {}
        }
    }
    if unknown {
        ContentQuoteUse::Unknown
    } else {
        ContentQuoteUse::No
    }
}

/// Split a parsed CSS declaration value into its value part and proven importance.
/// CSS Cascade counts the last two non-whitespace tokens `!` and `important`
/// (ASCII case-insensitive, after CSS escape decoding) as declaration metadata.
/// `None` for the importance means the token stream could not be proven.
pub fn split_declaration_importance(value: &str) -> (&str, Option<bool>) {
    let Some(tokens) = importance_tokens(value) else {
        return (value, None);
    };
    enum Tail<'a> {
        Bang { start: usize },
        Ident(&'a str),
        Other,
    }
    let mut significant = tokens.iter().rev().map(|token| match token {
        ImportanceToken::Bang { start } => Tail::Bang { start: *start },
        ImportanceToken::Ident { text, .. } => Tail::Ident(text),
        ImportanceToken::Other => Tail::Other,
    });
    let Some(Tail::Ident(ident)) = significant.next() else {
        return (value, Some(false));
    };
    if !ident.eq_ignore_ascii_case("important") {
        return (value, Some(false));
    }
    let Some(Tail::Bang { start: bang_start }) = significant.next() else {
        return (value, Some(false));
    };
    (value[..bang_start].trim_end(), Some(true))
}

/// Reason for a style-object value (a script object handed to a UI runtime, not CSS
/// text) whose string ends in `!important`. CSS importance is declaration syntax; a
/// runtime that assigns the value through the CSSOM may drop it as invalid, and another
/// may strip the suffix and apply it as important. Which one happens is not a CSS fact.
pub const STYLE_OBJECT_IMPORTANT_REASON: &str = "a style-object value ending in !important is applied by the UI runtime, which may drop it or apply it as important";

/// Reason for an inline value whose CSS property is only one input of a model value. The
/// other inputs cascade on their own, so expansion composes them with the rule winners.
pub const INLINE_COMPOSITION_REASON: &str =
    "an inline declaration is composed with the other CSS properties of its model value";

pub fn strip_css_comments(src: &str) -> Cow<'_, str> {
    if !src.contains("/*") {
        return Cow::Borrowed(src);
    }
    let mut out = String::with_capacity(src.len());
    let mut chars = src.chars().peekable();
    let mut quote = None;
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
        if let Some(mark) = quote {
            out.push(c);
            if c == mark {
                quote = None;
            }
            continue;
        }
        if matches!(c, '"' | '\'') {
            quote = Some(c);
            out.push(c);
            continue;
        }
        if c == '/' && chars.peek() == Some(&'*') {
            chars.next();
            let mut prev = '\0';
            for inner in chars.by_ref() {
                if prev == '*' && inner == '/' {
                    break;
                }
                prev = inner;
            }
            out.push(' ');
        } else {
            out.push(c);
        }
    }
    Cow::Owned(out)
}

/// CSS Cascading and Inheritance Level 5 layer tree.
///
/// Layers are ordered by first appearance within their parent, and every nested sub-layer has
/// lower normal-cascade priority than unlayered rules directly inside its parent layer
/// (depth-first post-order).
#[derive(Default)]
pub struct LayerTree {
    roots: Vec<LayerNode>,
    next_id: usize,
    next_anonymous: usize,
}

struct LayerNode {
    id: usize,
    segment: String,
    full_name: String,
    children: Vec<LayerNode>,
}

impl LayerTree {
    /// Register a `<layer-name>` (single or dot-separated) relative to `parent`, returning its
    /// stable layer ID and full canonical name.
    pub fn register(&mut self, parent: Option<&str>, name: &str) -> (usize, String) {
        let mut segments: Vec<&str> = Vec::new();
        if let Some(parent) = parent {
            segments.extend(parent.split('.').filter(|s| !s.is_empty()));
        }
        segments.extend(name.split('.').filter(|s| !s.is_empty()));
        self.register_segments(&segments)
    }

    /// Register a unique anonymous layer (`@layer { ... }`) under `parent`.
    pub fn register_anonymous(&mut self, parent: Option<&str>) -> (usize, String) {
        let token = format!("<anonymous#{}>", self.next_anonymous);
        self.next_anonymous += 1;
        let mut segments: Vec<&str> = Vec::new();
        if let Some(parent) = parent {
            segments.extend(parent.split('.').filter(|s| !s.is_empty()));
        }
        segments.push(&token);
        self.register_segments(&segments)
    }

    fn register_segments(&mut self, segments: &[&str]) -> (usize, String) {
        let mut prefix = String::new();
        let mut current = &mut self.roots;
        let mut last_id = 0usize;
        let mut last_full = String::new();
        for segment in segments {
            if !prefix.is_empty() {
                prefix.push('.');
            }
            prefix.push_str(segment);
            let pos = if let Some(pos) = current.iter().position(|node| node.segment == *segment) {
                pos
            } else {
                let id = self.next_id;
                self.next_id += 1;
                current.push(LayerNode {
                    id,
                    segment: (*segment).to_owned(),
                    full_name: prefix.clone(),
                    children: Vec::new(),
                });
                current.len() - 1
            };
            last_id = current[pos].id;
            last_full = current[pos].full_name.clone();
            current = &mut current[pos].children;
        }
        (last_id, last_full)
    }

    /// Emit all registered layer names in CSS Cascade 5 priority order (lowest priority first).
    pub fn ordered_names(&self) -> Vec<String> {
        let mut out = Vec::with_capacity(self.next_id);
        fn visit(nodes: &[LayerNode], out: &mut Vec<String>) {
            for node in nodes {
                visit(&node.children, out);
                out.push(node.full_name.clone());
            }
        }
        visit(&self.roots, &mut out);
        out
    }

    /// Map each layer `id` returned by `register*` to its CSS Cascade 5 post-order rank.
    pub fn post_order_ranks(&self) -> Vec<usize> {
        let mut ranks = vec![0usize; self.next_id];
        let mut order = 0usize;
        fn visit(nodes: &[LayerNode], ranks: &mut [usize], order: &mut usize) {
            for node in nodes {
                visit(&node.children, ranks, order);
                ranks[node.id] = *order;
                *order += 1;
            }
        }
        visit(&self.roots, &mut ranks, &mut order);
        ranks
    }
}

/// Validate a CSS Cascade 5 `<layer-name>`: `<ident> [ '.' <ident> ]*` with no internal whitespace.
pub fn is_layer_name(name: &str) -> bool {
    !name.is_empty() && name.split('.').all(is_css_ident_with_escapes)
}

/// Result of recovering a dotted `@layer` rule split across sibling AST nodes by `tree-sitter-css`.
pub enum DottedLayer<'a> {
    Statement {
        names: Vec<String>,
        next_index: usize,
        range: (usize, usize),
        /// When a following rule (e.g. `[attr]{...}` or `.foo{...}`) immediately follows
        /// `@layer a.b;`, `tree-sitter-css` may merge `.b;` into that rule's selector list.
        /// `(rule_node, selector_start_byte)` preserves that following rule intact.
        trailing_rule: Option<(Ast<'a>, usize)>,
    },
    Block {
        name: String,
        block: Ast<'a>,
        next_index: usize,
        header_range: (usize, usize),
    },
}

fn skip_ws_and_comments(src: &str, mut pos: usize) -> usize {
    let bytes = src.as_bytes();
    while pos < bytes.len() {
        if bytes[pos].is_ascii_whitespace() {
            pos += 1;
        } else if bytes[pos] == b'/' && bytes.get(pos + 1) == Some(&b'*') {
            pos += 2;
            while pos + 1 < bytes.len() && !(bytes[pos] == b'*' && bytes[pos + 1] == b'/') {
                pos += 1;
            }
            pos = (pos + 2).min(bytes.len());
        } else {
            break;
        }
    }
    pos
}

fn parse_layer_name_at(src: &str, start: usize) -> Option<(String, usize)> {
    let bytes = src.as_bytes();
    let mut pos = start;
    while pos < bytes.len() {
        let c = src[pos..].chars().next()?;
        if c == '\\' {
            pos = consume_css_escape(src, pos)?;
        } else if is_css_ident_char(c) || c == '.' {
            pos += c.len_utf8();
        } else {
            break;
        }
    }
    let slice = &src[start..pos];
    if is_layer_name(slice) {
        Some((slice.to_owned(), pos))
    } else {
        None
    }
}

/// Attempt to recover a dotted `@layer` statement or block starting at `kids[index]`.
///
/// `tree-sitter-css` does not allow `.` inside `@layer` names, so it ends the `at_rule` with a
/// `MISSING ";"` before the first `.` and parses `.sub;` as an `ERROR` node or `.sub { ... }` as
/// a following `rule_set`. This helper reassembles the spec-valid `@layer` rule without consuming
/// any unrelated syntax after `;` or `{`.
pub fn parse_dotted_layer_at<'a>(
    src: &str,
    kids: &[Ast<'a>],
    index: usize,
) -> Option<DottedLayer<'a>> {
    let first = *kids.get(index)?;
    if first.kind() != "at_rule" {
        return None;
    }
    let head = src.get(first.start_byte()..first.end_byte())?;
    let after_kw = head.get(..6)?;
    if !after_kw.eq_ignore_ascii_case("@layer") {
        return None;
    }
    if !src
        .as_bytes()
        .get(first.start_byte() + 6)
        .is_some_and(|b| b.is_ascii_whitespace() || *b == b'/')
    {
        return None;
    }
    if children(first).iter().any(|c| c.kind() == "block") {
        return None;
    }
    let mut cursor = first.walk();
    let has_missing_semi = first
        .children(&mut cursor)
        .any(|c| c.is_missing() && c.kind() == ";");
    if !has_missing_semi {
        return None;
    }
    let mut pos = skip_ws_and_comments(src, first.start_byte() + 6);
    let mut names = Vec::new();
    let mut saw_dot = false;
    loop {
        let (name, next) = parse_layer_name_at(src, pos)?;
        if name.contains('.') {
            saw_dot = true;
        }
        names.push(name);
        pos = skip_ws_and_comments(src, next);
        match src.as_bytes().get(pos) {
            Some(b',') => {
                pos = skip_ws_and_comments(src, pos + 1);
            }
            Some(b';') if saw_dot => {
                let end = pos + 1;
                let mut end_idx = index;
                while let Some(next_node) = kids.get(end_idx + 1) {
                    if next_node.start_byte() < end {
                        end_idx += 1;
                    } else {
                        break;
                    }
                }
                if kids[end_idx].end_byte() == end {
                    return Some(DottedLayer::Statement {
                        names,
                        next_index: end_idx + 1,
                        range: (first.start_byte(), end),
                        trailing_rule: None,
                    });
                }
                if kids[end_idx].kind() == "rule_set"
                    && let Some(block) = children(kids[end_idx])
                        .into_iter()
                        .find(|c| c.kind() == "block")
                    && block.start_byte() > end
                {
                    return Some(DottedLayer::Statement {
                        names,
                        next_index: end_idx + 1,
                        range: (first.start_byte(), end),
                        trailing_rule: Some((kids[end_idx], end)),
                    });
                }
                return None;
            }
            Some(b'{') if saw_dot && names.len() == 1 => {
                let brace = pos;
                let mut j = index + 1;
                while let Some(candidate) = kids.get(j) {
                    if candidate.start_byte() > brace {
                        return None;
                    }
                    if candidate.kind() == "rule_set"
                        && let Some(block) = children(*candidate)
                            .into_iter()
                            .find(|c| c.kind() == "block" && c.start_byte() == brace)
                    {
                        return Some(DottedLayer::Block {
                            name: names.into_iter().next()?,
                            block,
                            next_index: j + 1,
                            header_range: (first.start_byte(), brace),
                        });
                    }
                    if candidate.end_byte() > brace {
                        return None;
                    }
                    j += 1;
                }
                return None;
            }
            _ => return None,
        }
    }
}

fn collect_dotted_layer_ranges(src: &str, root: Ast<'_>) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        if !node.has_error() {
            continue;
        }
        let kids = children(node);
        if matches!(node.kind(), "stylesheet" | "block") {
            let mut i = 0usize;
            while i < kids.len() {
                match parse_dotted_layer_at(src, &kids, i) {
                    Some(DottedLayer::Statement {
                        next_index,
                        range,
                        trailing_rule,
                        ..
                    }) => {
                        ranges.push(range);
                        if let Some((rule_node, _)) = trailing_rule
                            && let Some(block) = children(rule_node)
                                .into_iter()
                                .find(|c| c.kind() == "block")
                        {
                            pending.push(block);
                        }
                        i = next_index;
                    }
                    Some(DottedLayer::Block {
                        block,
                        next_index,
                        header_range,
                        ..
                    }) => {
                        ranges.push(header_range);
                        pending.push(block);
                        i = next_index;
                    }
                    None => {
                        pending.push(kids[i]);
                        i += 1;
                    }
                }
            }
        } else {
            pending.extend(kids);
        }
    }
    ranges
}

fn is_container_name(s: &str) -> bool {
    is_css_ident(s)
        && !s.eq_ignore_ascii_case("none")
        && !s.eq_ignore_ascii_case("and")
        && !s.eq_ignore_ascii_case("or")
        && !s.eq_ignore_ascii_case("not")
}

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

#[cfg(test)]
mod importance_tests {
    use super::split_declaration_importance;

    #[test]
    fn declaration_importance_uses_css_tokens() {
        assert_eq!(
            split_declaration_importance("red !important"),
            ("red", Some(true))
        );
        assert_eq!(
            split_declaration_importance("red! IMPORTANT"),
            ("red", Some(true))
        );
        assert_eq!(
            split_declaration_importance("red !/**/important"),
            ("red", Some(true))
        );
        assert_eq!(
            split_declaration_importance("red !\\69 mportant"),
            ("red", Some(true))
        );
        assert_eq!(
            split_declaration_importance("red !important solid"),
            ("red !important solid", Some(false))
        );
        assert_eq!(
            split_declaration_importance("red !important 0"),
            ("red !important 0", Some(false))
        );
        assert_eq!(split_declaration_importance("red"), ("red", Some(false)));
    }
}

#[cfg(test)]
mod content_quote_tests {
    use super::{ContentQuoteUse, content_quote_use};

    #[test]
    fn quote_keywords_are_detected_only_as_top_level_content_idents() {
        for (raw, expected) in [
            ("open-quote", ContentQuoteUse::Yes),
            ("'x' close-quote / 'alt'", ContentQuoteUse::Yes),
            (r"\6f pen-quote", ContentQuoteUse::Yes),
            ("'open-quote'", ContentQuoteUse::No),
            (r#""open-quote""#, ContentQuoteUse::No),
            ("counter(open-quote)", ContentQuoteUse::No),
            ("contents", ContentQuoteUse::No),
            ("none", ContentQuoteUse::No),
            ("var(--content)", ContentQuoteUse::Unknown),
            ("env(safe-area-inset-top)", ContentQuoteUse::Unknown),
            ("inherit", ContentQuoteUse::Unknown),
            ("unknown-keyword", ContentQuoteUse::Unknown),
        ] {
            assert_eq!(content_quote_use(raw), expected, "{raw}");
        }
    }
}

#[cfg(test)]
mod generated_string_tests {
    use super::literal_content;

    #[test]
    fn decodes_one_css_string_and_bounds_decoded_bytes() {
        for (raw, expected) in [
            (r#""\000041 B""#, "AB"),
            (r#""\110000""#, "\u{fffd}"),
            (r#"'\0' "#, "\u{fffd}"),
            (r#""가\"나""#, "가\"나"),
            (r#""\41 B""#, "A\u{a0}B"),
            ("' '", " "),
        ] {
            assert_eq!(literal_content(raw).as_deref(), Some(expected));
        }
        for raw in [
            "",
            "''",
            "'abc",
            "'a' 'b'",
            "var(--word)",
            "'a\nb'",
            "'a' / 'alt'",
            "'\\'",
        ] {
            assert!(literal_content(raw).is_none(), "{raw:?}");
        }
        assert!(literal_content(&format!("'{}'", "é".repeat(256))).is_some());
        assert!(literal_content(&format!("'{}'", "é".repeat(257))).is_none());
    }
}
