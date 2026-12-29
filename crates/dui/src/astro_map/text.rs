//! Text rules shared by the built pages and the Astro templates: white space, character
//! references and the order of paths. They follow ECMAScript, so models and saved source
//! states from earlier versions stay comparable.

use regex::Regex;
use std::{cmp::Ordering, sync::LazyLock};

/// The members of ECMAScript's `\s`, for use inside a character class.
macro_rules! space {
    () => {
        r"\t\n\x0B\x0C\r \u{A0}\u{1680}\u{2000}-\u{200A}\u{2028}\u{2029}\u{202F}\u{205F}\u{3000}\u{FEFF}"
    };
}
pub(super) use space;

pub(super) fn is_space(c: char) -> bool {
    c == '\u{FEFF}' || (c.is_whitespace() && c != '\u{85}')
}

/// ECMAScript orders strings by UTF-16 code unit.
pub(super) fn order(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

/// A character reference names one half of a surrogate pair without the other. Such text has no
/// UTF-8 form, so only a model that would show it fails.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct UnpairedSurrogate;

pub(super) type Decoded = Result<String, UnpairedSurrogate>;

static REFERENCE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"&(#x?[0-9a-fA-F]+|[a-zA-Z][a-zA-Z0-9]*);").expect("valid character reference")
});

/// Decodes numeric references and the few named ones a built page commonly has.
/// Unknown names stay as written.
pub(super) fn decode_entities(text: &str) -> Result<Decoded, String> {
    if !text.contains('&') {
        return Ok(Ok(text.to_owned()));
    }
    let mut out: Vec<u16> = Vec::with_capacity(text.len());
    let mut last = 0;
    for found in REFERENCE.captures_iter(text) {
        let (Some(all), Some(body)) = (found.get(0), found.get(1)) else {
            continue;
        };
        out.extend(text[last..all.start()].encode_utf16());
        last = all.end();
        if let Some(number) = body.as_str().strip_prefix('#') {
            match code_point(number) {
                Some(code) => push_code_point(&mut out, code)?,
                None => out.extend(all.as_str().encode_utf16()),
            }
        } else {
            let value = match body.as_str() {
                "amp" => "&",
                "lt" => "<",
                "gt" => ">",
                "quot" => "\"",
                "apos" => "'",
                "nbsp" => "\u{a0}",
                _ => all.as_str(),
            };
            out.extend(value.encode_utf16());
        }
    }
    out.extend(text[last..].encode_utf16());
    Ok(String::from_utf16(&out).map_err(|_| UnpairedSurrogate))
}

/// Reads digits up to the first that the base does not have, as `parseInt` does.
fn code_point(number: &str) -> Option<f64> {
    let (digits, base) = match number.strip_prefix('x') {
        Some(hex) => (hex, 16),
        None => (number, 10),
    };
    let mut value = None;
    for digit in digits.chars().map_while(|c| c.to_digit(base)) {
        value = Some(value.unwrap_or(0.0) * f64::from(base) + f64::from(digit));
    }
    value.filter(|value| value.is_finite())
}

fn push_code_point(out: &mut Vec<u16>, code: f64) -> Result<(), String> {
    if code > f64::from(u32::from(char::MAX)) {
        return Err(format!("Invalid code point {code}"));
    }
    let code = code as u32;
    match char::from_u32(code) {
        Some(c) => out.extend(c.encode_utf16(&mut [0; 2]).iter()),
        // Half of a pair. The next reference may bring the other half.
        None => out.extend(u16::try_from(code)),
    }
    Ok(())
}

/// Decoded text with each run of white space as one space and none at the ends.
pub(super) fn normalized(text: &str) -> Result<Decoded, String> {
    Ok(decode_entities(text)?.map(|text| {
        text.split(is_space)
            .filter(|word| !word.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    }))
}

pub(super) fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#x27;")
}
