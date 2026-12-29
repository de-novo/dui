//! String and comment tokens and the text they hold.

use super::content::consume_content_string;
use super::ident::{consume_css_escape, unescape_css};
use std::borrow::Cow;

pub(super) fn consume_comment_token(src: &str, start: usize) -> usize {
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

pub(super) fn consume_string_token(src: &str, start: usize) -> usize {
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

#[cfg(feature = "sheets")]
pub(crate) fn find_subslice(bytes: &[u8], from: usize, needle: &[u8]) -> Option<usize> {
    bytes
        .get(from..)?
        .windows(needle.len())
        .position(|window| window == needle)
        .map(|offset| from + offset)
}

#[cfg(feature = "sheets")]
/// The index just past a string token that starts after its opening `quote`. A newline ends a
/// bad string; an escaped character, including an escaped newline, stays inside.
pub(crate) fn skip_string(bytes: &[u8], mut i: usize, quote: u8) -> usize {
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'\n' | b'\r' | b'\x0c' => return i,
            byte if byte == quote => return i + 1,
            _ => i += 1,
        }
    }
    bytes.len()
}
