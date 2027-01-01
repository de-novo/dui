//! CSS identifiers and escapes (CSS Syntax 3 §4.3).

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

#[cfg(feature = "sheets")]
pub(super) fn is_container_name(s: &str) -> bool {
    is_css_ident(s)
        && !s.eq_ignore_ascii_case("none")
        && !s.eq_ignore_ascii_case("and")
        && !s.eq_ignore_ascii_case("or")
        && !s.eq_ignore_ascii_case("not")
}
