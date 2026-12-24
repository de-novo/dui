//! The tokens of a math function.

use super::MathError;
use dui_core::source_model::LengthUnit;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Token {
    Number(f64),
    Dimension(f64, LengthUnit),
    Percentage(f64),
    Operator {
        operator: char,
        space_before: bool,
        space_after: bool,
    },
    Function(String),
    Ident(String),
    Open,
    Close,
    Comma,
}

/// The only constant that starts with a sign (CSS Values 4 §10.7.2).
const INFINITY: &[u8] = b"-infinity";

fn ident_byte(byte: &u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_')
}

fn ascii_whitespace(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | 0x0c)
}

fn skip_ws_and_comments(input: &str, at: &mut usize) -> Result<bool, MathError> {
    let bytes = input.as_bytes();
    let mut skipped = false;
    loop {
        while *at < bytes.len() && ascii_whitespace(bytes[*at]) {
            skipped = true;
            *at += 1;
        }
        if bytes.get(*at) == Some(&b'/') && bytes.get(*at + 1) == Some(&b'*') {
            skipped = true;
            let mut end = *at + 2;
            while end + 1 < bytes.len() && !(bytes[end] == b'*' && bytes[end + 1] == b'/') {
                end += 1;
            }
            if end + 1 >= bytes.len() {
                return Err(MathError::new("CSS math contains an unterminated comment"));
            }
            *at = end + 2;
            continue;
        }
        return Ok(skipped);
    }
}

fn numeric_start(bytes: &[u8], at: usize) -> bool {
    bytes.get(at).is_some_and(|byte| byte.is_ascii_digit())
        || (bytes.get(at) == Some(&b'.')
            && bytes.get(at + 1).is_some_and(|byte| byte.is_ascii_digit()))
}

fn scan_number(input: &str, at: &mut usize) -> Option<f64> {
    let bytes = input.as_bytes();
    let start = *at;
    if matches!(bytes.get(*at), Some(b'+') | Some(b'-')) {
        *at += 1;
    }
    let mut digits = false;
    while bytes.get(*at).is_some_and(|byte| byte.is_ascii_digit()) {
        digits = true;
        *at += 1;
    }
    if bytes.get(*at) == Some(&b'.') && bytes.get(*at + 1).is_some_and(|byte| byte.is_ascii_digit())
    {
        *at += 1;
        while bytes.get(*at).is_some_and(|byte| byte.is_ascii_digit()) {
            digits = true;
            *at += 1;
        }
    }
    if !digits {
        *at = start;
        return None;
    }
    if matches!(bytes.get(*at), Some(b'e') | Some(b'E')) {
        let exponent = *at;
        let mut end = *at + 1;
        if matches!(bytes.get(end), Some(b'+') | Some(b'-')) {
            end += 1;
        }
        let exponent_digits = end;
        while bytes.get(end).is_some_and(|byte| byte.is_ascii_digit()) {
            end += 1;
        }
        if end > exponent_digits {
            *at = end;
        } else {
            debug_assert_eq!(*at, exponent);
        }
    }
    input[start..*at]
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite())
}

fn scan_ident(input: &str, at: &mut usize) -> Option<String> {
    let bytes = input.as_bytes();
    let start = *at;
    if !bytes
        .get(*at)
        .is_some_and(|byte| byte.is_ascii_alphabetic() || matches!(byte, b'_'))
    {
        return None;
    }
    while bytes
        .get(*at)
        .is_some_and(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        *at += 1;
    }
    Some(input[start..*at].to_ascii_lowercase())
}

fn length_unit(unit: &str) -> Option<LengthUnit> {
    Some(match unit {
        "svw" => LengthUnit::Svw,
        "svh" => LengthUnit::Svh,
        "lvw" => LengthUnit::Lvw,
        "lvh" => LengthUnit::Lvh,
        "dvw" => LengthUnit::Dvw,
        "dvh" => LengthUnit::Dvh,
        "vmin" => LengthUnit::Vmin,
        "vmax" => LengthUnit::Vmax,
        "cqmin" => LengthUnit::Cqmin,
        "cqmax" => LengthUnit::Cqmax,
        "cqw" => LengthUnit::Cqw,
        "cqh" => LengthUnit::Cqh,
        "cqi" => LengthUnit::Cqi,
        "cqb" => LengthUnit::Cqb,
        "vw" => LengthUnit::Vw,
        "vh" => LengthUnit::Vh,
        "rem" => LengthUnit::Rem,
        "rlh" => LengthUnit::Rlh,
        "rex" => LengthUnit::Rex,
        "rch" => LengthUnit::Rch,
        "rcap" => LengthUnit::Rcap,
        "ric" => LengthUnit::Ric,
        "em" => LengthUnit::Em,
        "cap" => LengthUnit::Cap,
        "ch" => LengthUnit::Ch,
        "ex" => LengthUnit::Ex,
        "ic" => LengthUnit::Ic,
        "lh" => LengthUnit::Lh,
        "px" => LengthUnit::Px,
        "pt" => LengthUnit::Pt,
        "dp" => LengthUnit::Dp,
        "sp" => LengthUnit::Sp,
        _ => return None,
    })
}

pub(super) fn tokenize(input: &str) -> Result<Vec<Token>, MathError> {
    let bytes = input.as_bytes();
    let mut tokens = Vec::new();
    let mut at = 0usize;
    while at < bytes.len() {
        let space_before = skip_ws_and_comments(input, &mut at)?;
        if at >= bytes.len() {
            break;
        }
        let byte = bytes[at];
        let infinity = bytes[at..]
            .get(..INFINITY.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(INFINITY));
        if infinity && !bytes.get(at + INFINITY.len()).is_some_and(ident_byte) {
            at += INFINITY.len();
            tokens.push(Token::Ident("-infinity".into()));
            continue;
        }
        let signed = matches!(byte, b'+' | b'-') && numeric_start(bytes, at + 1);
        if signed || byte.is_ascii_digit() || byte == b'.' {
            tokens.push(numeric_token(input, &mut at)?);
            continue;
        }
        // A dashed identifier names an anchor (CSS Anchor Positioning 1 §2.1). Names are
        // case-sensitive.
        if bytes[at..].starts_with(b"--")
            && bytes
                .get(at + 2)
                .is_some_and(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        {
            let start = at;
            at += 2;
            while bytes
                .get(at)
                .is_some_and(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
            {
                at += 1;
            }
            tokens.push(Token::Ident(input[start..at].to_owned()));
            continue;
        }
        if byte.is_ascii_alphabetic() || byte == b'_' {
            let ident = scan_ident(input, &mut at)
                .ok_or_else(|| MathError::new("CSS math contains an invalid identifier"))?;
            if bytes.get(at) == Some(&b'(') {
                at += 1;
                tokens.push(Token::Function(ident));
            } else {
                tokens.push(Token::Ident(ident));
            }
            continue;
        }
        match byte {
            b'+' | b'-' => {
                at += 1;
                let mut after = at;
                let space_after = skip_ws_and_comments(input, &mut after)?;
                tokens.push(Token::Operator {
                    operator: byte as char,
                    space_before,
                    space_after,
                });
            }
            b'*' | b'/' => {
                tokens.push(Token::Operator {
                    operator: byte as char,
                    space_before,
                    space_after: false,
                });
                at += 1;
            }
            b'(' => {
                tokens.push(Token::Open);
                at += 1;
            }
            b')' => {
                tokens.push(Token::Close);
                at += 1;
            }
            b',' => {
                tokens.push(Token::Comma);
                at += 1;
            }
            _ => {
                return Err(MathError::new(format!(
                    "CSS math contains unsupported token `{}`",
                    byte as char
                )));
            }
        }
    }
    Ok(tokens)
}

/// A number with the unit or the percent sign right behind it.
fn numeric_token(input: &str, at: &mut usize) -> Result<Token, MathError> {
    let value = scan_number(input, at)
        .ok_or_else(|| MathError::new("CSS math contains an invalid number"))?;
    if input.as_bytes().get(*at) == Some(&b'%') {
        *at += 1;
        return Ok(Token::Percentage(value));
    }
    let unit_start = *at;
    let Some(unit) = scan_ident(input, at) else {
        return Ok(Token::Number(value));
    };
    let unit = length_unit(&unit).ok_or_else(|| {
        let unit = &input[unit_start..*at];
        MathError::new(format!(
            "CSS math unit `{unit}` is not representable as a length expression dimension"
        ))
    })?;
    Ok(Token::Dimension(value, unit))
}
