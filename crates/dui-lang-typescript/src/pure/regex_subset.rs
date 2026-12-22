//! Owns the regular expressions that JavaScript and the evaluator read alike.

use dui_core::source_model as m;
use std::collections::BTreeMap;

/// Validate the bounded JavaScript regular-expression subset accepted for `RegExp.test`.
/// The subset is deliberately regular-only: ASCII literals and `.`, character classes,
/// `\s`/``\d`/`\w` and negations, anchors, plain or non-capturing groups, alternation,
/// and simple quantifiers. Look-around, backreferences, Unicode modes, properties, and
/// every other construct stay unproven. Escaped syntax characters are literal in both
/// JavaScript and Rust for exactly the spellings accepted here.
fn test_regex_subset(pattern: &str) -> Option<()> {
    if !pattern.is_ascii() || pattern.is_empty() {
        return None;
    }
    let bytes = pattern.as_bytes();
    let mut index = 0;
    let mut depth = 0usize;
    let mut class = false;
    let mut class_start = false;
    while index < bytes.len() {
        let c = bytes[index] as char;
        if class {
            if class_start && c == '^' {
                class_start = false;
                index += 1;
                continue;
            }
            class_start = false;
            match c {
                '\\' => {
                    let escaped = (*bytes.get(index + 1)?) as char;
                    if !matches!(escaped, 's' | 'S' | 'd' | 'D' | 'w' | 'W')
                        && !"\\/[]{}()^$*+?.|-".contains(escaped)
                    {
                        return None;
                    }
                    index += 2;
                }
                ']' => {
                    class = false;
                    index += 1;
                }
                '[' => return None,
                _ => index += 1,
            }
            continue;
        }
        match c {
            '\\' => {
                let escaped = (*bytes.get(index + 1)?) as char;
                if !matches!(escaped, 's' | 'S' | 'd' | 'D' | 'w' | 'W')
                    && !"\\/[]{}()^$*+?.|-".contains(escaped)
                {
                    return None;
                }
                index += 2;
            }
            '[' => {
                class = true;
                class_start = true;
                index += 1;
            }
            ']' | '{' | '}' => return None,
            '(' => {
                if bytes.get(index + 1) == Some(&b'?') {
                    if bytes.get(index + 2) != Some(&b':') {
                        return None;
                    }
                    index += 3;
                } else {
                    index += 1;
                }
                depth += 1;
            }
            ')' => {
                depth = depth.checked_sub(1)?;
                index += 1;
            }
            '*' | '+' | '?' => index += 1,
            '^' | '$' | '.' | '|' => index += 1,
            _ if !c.is_ascii_control() => index += 1,
            _ => return None,
        }
        // A following `{m}`, `{m,}` or `{m,n}` is a simple quantifier. Validate its
        // exact bounded spelling rather than treating braces as literals.
        if bytes.get(index) == Some(&b'{') {
            let mut cursor = index + 1;
            let mut first = 0usize;
            while bytes.get(cursor).is_some_and(u8::is_ascii_digit) {
                first += 1;
                cursor += 1;
            }
            if first == 0 {
                return None;
            }
            if bytes.get(cursor) == Some(&b',') {
                cursor += 1;
                while bytes.get(cursor).is_some_and(u8::is_ascii_digit) {
                    cursor += 1;
                }
            }
            if bytes.get(cursor) != Some(&b'}') {
                return None;
            }
            index = cursor + 1;
            if bytes.get(index) == Some(&b'?') {
                index += 1;
            }
        }
    }
    (!class && depth == 0).then_some(())
}

pub(super) fn regex_test_object(pattern: &str, flags: &str) -> Option<m::Expr> {
    test_regex_subset(pattern)?;
    if flags.chars().any(|flag| flag != 'g') {
        return None;
    }
    let mut properties = BTreeMap::new();
    properties.insert(
        "$duiPureRegex".into(),
        m::Expr::Literal { value: true.into() },
    );
    properties.insert(
        "pattern".into(),
        m::Expr::Literal {
            value: pattern.into(),
        },
    );
    properties.insert(
        "global".into(),
        m::Expr::Literal {
            value: (flags == "g").into(),
        },
    );
    Some(m::Expr::Object { properties })
}
