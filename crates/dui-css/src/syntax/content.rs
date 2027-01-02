//! What the quote keywords of a `content` value do.

use super::ident::{consume_css_escape, consume_ident_token, unescape_css};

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
            '\\' => pos = consume_css_escape(src, pos)?,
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
