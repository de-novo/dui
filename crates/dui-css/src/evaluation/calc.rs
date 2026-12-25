//! `calc()`, `min()`, `max()` and `clamp()` of plain numbers and lengths.

use super::vars::resolved_value_text;
use dui_core::source_model as m;
use dui_core::source_model::calculation::{self, LENGTH_LIMIT, NUMBER_LIMIT, result_within};
use std::collections::BTreeMap;

pub fn length_operand<'a>(
    raw: &'a str,
    vars: &BTreeMap<&'a str, Option<&'a str>>,
) -> Option<m::Length> {
    let raw = resolved_value_text(raw.trim(), vars);
    if raw.starts_with("calc(") {
        return calc_length(raw, vars);
    }
    crate::value::numeric_length(raw)
}

#[derive(Clone, Debug)]
pub enum CalcValue {
    Number(f64),
    Length(m::Length),
}

impl CalcValue {
    /// The result of the outermost function, which is always finite. The limit counts in
    /// pixels, so an infinite length in another unit has no plain value.
    fn within_limits(self) -> Option<Self> {
        match self {
            Self::Number(value) => Some(Self::Number(result_within(value, NUMBER_LIMIT))),
            Self::Length(length) => {
                (length.unit == m::LengthUnit::Px || !length.value.is_infinite()).then(|| {
                    Self::Length(m::Length {
                        value: result_within(length.value, LENGTH_LIMIT),
                        ..length
                    })
                })
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum CalcToken {
    Operand(String),
    Operator(char),
    Function(String),
    Open,
    Close,
    Comma,
}

/// The length of the constant that `text` starts with, such as `infinity`.
fn constant_length(text: &str) -> Option<usize> {
    let sign = usize::from(text.starts_with('-'));
    let name = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '(');
    let end = (text[sign..].find(|c| !name(c))).map_or(text.len(), |end| end + sign);
    calculation::constant(&text[..end].to_ascii_lowercase()).map(|_| end)
}

pub fn calc_tokens(inner: &str) -> Option<Vec<CalcToken>> {
    let bytes = inner.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        let c = bytes[i] as char;
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '(' {
            tokens.push(CalcToken::Open);
            i += 1;
            continue;
        }
        if c == ')' {
            tokens.push(CalcToken::Close);
            i += 1;
            continue;
        }
        if c == ',' {
            tokens.push(CalcToken::Comma);
            i += 1;
            continue;
        }
        if matches!(c, '+' | '-' | '*' | '/') {
            let unary_sign = matches!(c, '+' | '-')
                && i + 1 < bytes.len()
                && matches!(bytes[i + 1] as char, '0'..='9' | '.')
                && matches!(
                    tokens.last(),
                    None | Some(CalcToken::Operator(_) | CalcToken::Open | CalcToken::Comma)
                );
            if let Some(length) = constant_length(&inner[i..]).filter(|_| c == '-') {
                tokens.push(CalcToken::Operand(
                    inner[i..i + length].to_ascii_lowercase(),
                ));
                i += length;
                continue;
            }
            if !unary_sign {
                tokens.push(CalcToken::Operator(c));
                i += 1;
                continue;
            }
        }
        if let Some(length) = constant_length(&inner[i..]) {
            tokens.push(CalcToken::Operand(
                inner[i..i + length].to_ascii_lowercase(),
            ));
            i += length;
            continue;
        }
        if c.is_ascii_alphabetic() {
            let start = i;
            while i < bytes.len() && (bytes[i] as char).is_ascii_alphabetic() {
                i += 1;
            }
            let function = inner[start..i].to_ascii_lowercase();
            if !matches!(function.as_str(), "calc" | "min" | "max" | "clamp") {
                return None;
            }
            while i < bytes.len() && (bytes[i] as char).is_whitespace() {
                i += 1;
            }
            if bytes.get(i).copied() != Some(b'(') {
                return None;
            }
            tokens.push(CalcToken::Function(function));
            tokens.push(CalcToken::Open);
            i += 1;
            continue;
        }
        if c.is_ascii_digit() || c == '.' || matches!(c, '+' | '-') {
            let start = i;
            if matches!(c, '+' | '-') {
                i += 1;
            }
            while i < bytes.len() {
                let c = bytes[i] as char;
                if c.is_ascii_alphanumeric() || matches!(c, '.' | '%') {
                    i += 1;
                } else {
                    break;
                }
            }
            if start == i || (start + 1 == i && matches!(&inner[start..i], "+" | "-")) {
                return None;
            }
            tokens.push(CalcToken::Operand(inner[start..i].to_owned()));
            continue;
        }
        return None;
    }
    Some(tokens)
}

pub struct CalcParser<'a> {
    pub(super) tokens: &'a [CalcToken],
    pub(super) index: usize,
}

fn calc_function_value(function: &str, args: Vec<CalcValue>) -> Option<CalcValue> {
    if function == "calc" {
        return args.into_iter().next();
    }
    if function == "clamp" {
        return calc_clamp_value(args);
    }
    if args.is_empty() {
        return None;
    }
    let mut iter = args.into_iter();
    let first = iter.next()?;
    match first {
        CalcValue::Number(mut result) => {
            for value in iter {
                let CalcValue::Number(value) = value else {
                    return None;
                };
                result = match function {
                    "min" => calculation::least(result, value),
                    "max" => calculation::greatest(result, value),
                    _ => return None,
                };
            }
            Some(CalcValue::Number(result))
        }
        CalcValue::Length(mut result) => {
            for value in iter {
                let CalcValue::Length(mut value) = value else {
                    return None;
                };
                if !convert_length_unit(&mut result, &mut value) {
                    return None;
                }
                result.value = match function {
                    "min" => calculation::least(result.value, value.value),
                    "max" => calculation::greatest(result.value, value.value),
                    _ => return None,
                };
            }
            Some(CalcValue::Length(result))
        }
    }
}

fn calc_clamp_value(mut args: Vec<CalcValue>) -> Option<CalcValue> {
    if args.len() != 3 {
        return None;
    }
    let max = args.pop()?;
    let preferred = args.pop()?;
    let min = args.pop()?;
    match (min, preferred, max) {
        (
            CalcValue::Length(mut min),
            CalcValue::Length(mut preferred),
            CalcValue::Length(mut max),
        ) => {
            if !convert_length_unit(&mut preferred, &mut min)
                || !convert_length_unit(&mut preferred, &mut max)
            {
                return None;
            }
            preferred.value = calculation::between(min.value, preferred.value, max.value);
            Some(CalcValue::Length(preferred))
        }
        (CalcValue::Number(min), CalcValue::Number(preferred), CalcValue::Number(max)) => {
            let value = calculation::between(min, preferred, max);
            Some(CalcValue::Number(value))
        }
        _ => None,
    }
}

impl CalcParser<'_> {
    pub(super) fn peek(&self) -> Option<&CalcToken> {
        self.tokens.get(self.index)
    }

    fn take_operator(&mut self, operators: &[char]) -> Option<char> {
        if let Some(CalcToken::Operator(operator)) = self.peek()
            && operators.contains(operator)
        {
            let operator = *operator;
            self.index += 1;
            return Some(operator);
        }
        None
    }

    fn expression(&mut self) -> Option<CalcValue> {
        let mut left = self.term()?;
        while let Some(operator) = self.take_operator(&['+', '-']) {
            let right = self.term()?;
            left = calc_add(left, right, operator)?;
        }
        Some(left)
    }

    fn term(&mut self) -> Option<CalcValue> {
        let mut left = self.factor()?;
        while let Some(operator) = self.take_operator(&['*', '/']) {
            let right = self.factor()?;
            left = calc_multiply_or_divide(left, right, operator)?;
        }
        Some(left)
    }

    fn factor(&mut self) -> Option<CalcValue> {
        match self.peek()? {
            CalcToken::Function(function) => {
                let function = function.clone();
                self.index += 1;
                if self.peek() != Some(&CalcToken::Open) {
                    return None;
                }
                self.index += 1;
                if function == "calc" {
                    let value = self.expression()?;
                    if self.peek() != Some(&CalcToken::Close) {
                        return None;
                    }
                    self.index += 1;
                    return Some(value);
                }
                let mut args = Vec::new();
                loop {
                    args.push(self.expression()?);
                    if self.peek() == Some(&CalcToken::Comma) {
                        self.index += 1;
                        continue;
                    }
                    if self.peek() == Some(&CalcToken::Close) {
                        self.index += 1;
                        break;
                    }
                    return None;
                }
                if function == "clamp" {
                    return calc_clamp_value(args);
                }
                calc_function_value(&function, args)
            }
            CalcToken::Operand(raw) => {
                let raw = raw.clone();
                self.index += 1;
                // A zero without a unit is a number here, not a length (§10.8).
                calculation::constant(&raw)
                    .or_else(|| raw.parse::<f64>().ok().filter(|n| n.is_finite()))
                    .map(CalcValue::Number)
                    .or_else(|| crate::value::numeric_length(&raw).map(CalcValue::Length))
            }
            CalcToken::Open => {
                self.index += 1;
                let value = self.expression()?;
                if self.peek() != Some(&CalcToken::Close) {
                    return None;
                }
                self.index += 1;
                Some(value)
            }
            CalcToken::Operator(_) | CalcToken::Close | CalcToken::Comma => None,
        }
    }
}

pub fn convert_length_unit(left: &mut m::Length, right: &mut m::Length) -> bool {
    if left.unit == right.unit {
        return true;
    }
    use m::LengthUnit as U;
    match (left.unit, right.unit) {
        (U::Rem, U::Px) => right.value /= 16.,
        (U::Px, U::Rem) => right.value *= 16.,
        _ => return false,
    }
    right.unit = left.unit;
    true
}

pub fn calc_add(left: CalcValue, right: CalcValue, operator: char) -> Option<CalcValue> {
    match (left, right) {
        (CalcValue::Number(mut left), CalcValue::Number(right)) => {
            match operator {
                '+' => left += right,
                '-' => left -= right,
                _ => return None,
            }
            Some(CalcValue::Number(left))
        }
        (CalcValue::Length(mut left), CalcValue::Length(mut right)) => {
            if !convert_length_unit(&mut left, &mut right) {
                return None;
            }
            match operator {
                '+' => left.value += right.value,
                '-' => left.value -= right.value,
                _ => return None,
            }
            Some(CalcValue::Length(left))
        }
        _ => None,
    }
}

pub fn calc_multiply_or_divide(
    left: CalcValue,
    right: CalcValue,
    operator: char,
) -> Option<CalcValue> {
    match (left, right, operator) {
        (CalcValue::Number(left), CalcValue::Number(right), '*') => {
            Some(CalcValue::Number(left * right))
        }
        (CalcValue::Number(left), CalcValue::Number(right), '/') => {
            Some(CalcValue::Number(left / right))
        }
        (CalcValue::Length(mut length), CalcValue::Number(number), '*')
        | (CalcValue::Number(number), CalcValue::Length(mut length), '*') => {
            length.value *= number;
            Some(CalcValue::Length(length))
        }
        (CalcValue::Length(mut length), CalcValue::Number(number), '/') => {
            length.value /= number;
            Some(CalcValue::Length(length))
        }
        _ => None,
    }
}

pub fn calc_value<'a>(
    raw: &'a str,
    vars: &BTreeMap<&'a str, Option<&'a str>>,
) -> Option<CalcValue> {
    let raw = resolved_value_text(raw.trim(), vars);
    if ["calc(", "min(", "max(", "clamp("]
        .iter()
        .any(|prefix| raw.starts_with(prefix))
    {
        let tokens = calc_tokens(raw)?;
        let mut parser = CalcParser {
            tokens: &tokens,
            index: 0,
        };
        let value = parser.expression()?;
        return (value.within_limits()).filter(|_| parser.index == tokens.len());
    }
    if let Some(length) = crate::value::numeric_length(raw) {
        return Some(CalcValue::Length(length));
    }
    raw.parse::<f64>()
        .ok()
        .filter(|n| n.is_finite())
        .map(CalcValue::Number)
}

pub fn calc_length<'a>(
    raw: &'a str,
    vars: &BTreeMap<&'a str, Option<&'a str>>,
) -> Option<m::Length> {
    match calc_value(raw, vars)? {
        CalcValue::Length(length) => Some(length),
        CalcValue::Number(_) => None,
    }
}

pub fn numeric_calc(raw: &str) -> Option<f64> {
    match calc_value(raw, &BTreeMap::new())? {
        CalcValue::Number(value) => Some(value),
        CalcValue::Length(_) => None,
    }
}
