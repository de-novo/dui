//! CSS math-function parsing into the source model's typed length expression.
//!
//! The parser implements the calc()/min()/max()/clamp() slice of CSS Values and
//! Units 4 §10. It keeps basis-dependent units symbolic; only type checking is
//! performed here. Unsupported functions, units and keywords are errors with
//! evidence text rather than partial evaluation.

use dui_core::source_model::{LengthExpressionNode as Node, LengthUnit, RoundStrategy};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MathError {
    reason: String,
}

impl MathError {
    fn new(reason: impl Into<String>) -> Self {
        Self {
            reason: reason.into(),
        }
    }

    pub fn reason(&self) -> &str {
        &self.reason
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Token {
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

fn tokenize(input: &str) -> Result<Vec<Token>, MathError> {
    let bytes = input.as_bytes();
    let mut tokens = Vec::new();
    let mut at = 0usize;
    while at < bytes.len() {
        let space_before = skip_ws_and_comments(input, &mut at)?;
        if at >= bytes.len() {
            break;
        }
        let byte = bytes[at];
        if matches!(byte, b'+' | b'-') && numeric_start(bytes, at + 1) {
            let mut end = at;
            let value = scan_number(input, &mut end)
                .ok_or_else(|| MathError::new("CSS math contains an invalid number"))?;
            at = end;
            if bytes.get(at) == Some(&b'%') {
                at += 1;
                tokens.push(Token::Percentage(value));
                continue;
            }
            let unit_start = at;
            if let Some(unit) = scan_ident(input, &mut at) {
                let Some(unit) = length_unit(&unit) else {
                    let unit = &input[unit_start..at];
                    return Err(MathError::new(format!(
                        "CSS math unit `{unit}` is not representable as a length expression dimension"
                    )));
                };
                tokens.push(Token::Dimension(value, unit));
            } else {
                tokens.push(Token::Number(value));
            }
            continue;
        }
        if byte.is_ascii_digit() || byte == b'.' {
            let mut end = at;
            let Some(value) = scan_number(input, &mut end) else {
                return Err(MathError::new("CSS math contains an invalid number"));
            };
            at = end;
            if bytes.get(at) == Some(&b'%') {
                at += 1;
                tokens.push(Token::Percentage(value));
                continue;
            }
            let unit_start = at;
            if let Some(unit) = scan_ident(input, &mut at) {
                let Some(unit) = length_unit(&unit) else {
                    let unit = &input[unit_start..at];
                    return Err(MathError::new(format!(
                        "CSS math unit `{unit}` is not representable as a length expression dimension"
                    )));
                };
                tokens.push(Token::Dimension(value, unit));
            } else {
                tokens.push(Token::Number(value));
            }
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
            let mut end = at;
            let ident = scan_ident(input, &mut end)
                .ok_or_else(|| MathError::new("CSS math contains an invalid identifier"))?;
            at = end;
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

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum BaseType {
    Length,
    Percent,
}

#[derive(Clone, Debug, PartialEq)]
struct NumericType {
    powers: BTreeMap<BaseType, i32>,
    percent_hint: Option<BaseType>,
}

impl NumericType {
    fn number() -> Self {
        Self {
            powers: BTreeMap::new(),
            percent_hint: None,
        }
    }

    fn length() -> Self {
        Self {
            powers: BTreeMap::from([(BaseType::Length, 1)]),
            percent_hint: None,
        }
    }

    fn percentage_in_length_context() -> Self {
        Self {
            powers: BTreeMap::from([(BaseType::Length, 1)]),
            percent_hint: Some(BaseType::Length),
        }
    }

    fn nonzero(&self) -> impl Iterator<Item = (&BaseType, &i32)> {
        self.powers.iter().filter(|(_, power)| **power != 0)
    }

    fn same_powers(left: &Self, right: &Self) -> bool {
        left.nonzero().eq(right.nonzero())
    }

    fn apply_percent_hint(&mut self, hint: BaseType) {
        self.powers.entry(hint).or_insert(0);
        if let Some(percent) = self.powers.get(&BaseType::Percent).copied() {
            *self.powers.entry(hint).or_insert(0) += percent;
            self.powers.insert(BaseType::Percent, 0);
        }
        self.percent_hint = Some(hint);
    }

    fn add(left: &Self, right: &Self) -> Option<Self> {
        let mut left = left.clone();
        let mut right = right.clone();
        if let (Some(a), Some(b)) = (left.percent_hint, right.percent_hint)
            && a != b
        {
            return None;
        }
        if let Some(hint) = left.percent_hint.filter(|_| right.percent_hint.is_none()) {
            right.apply_percent_hint(hint);
        } else if let Some(hint) = right.percent_hint.filter(|_| left.percent_hint.is_none()) {
            left.apply_percent_hint(hint);
        }
        if Self::same_powers(&left, &right) {
            let mut powers = left.powers.clone();
            for (base, power) in right.powers {
                powers.entry(base).or_insert(power);
            }
            return Some(Self {
                powers,
                percent_hint: left.percent_hint,
            });
        }
        let left_percent = left
            .powers
            .get(&BaseType::Percent)
            .is_some_and(|power| *power != 0);
        let right_percent = right
            .powers
            .get(&BaseType::Percent)
            .is_some_and(|power| *power != 0);
        let left_other = left
            .powers
            .iter()
            .any(|(base, power)| *base != BaseType::Percent && *power != 0);
        let right_other = right
            .powers
            .iter()
            .any(|(base, power)| *base != BaseType::Percent && *power != 0);
        if (left_percent || right_percent) && (left_other || right_other) {
            for hint in [BaseType::Length] {
                let mut hinted_left = left.clone();
                let mut hinted_right = right.clone();
                hinted_left.apply_percent_hint(hint);
                hinted_right.apply_percent_hint(hint);
                if Self::same_powers(&hinted_left, &hinted_right) {
                    let mut powers = hinted_left.powers.clone();
                    for (base, power) in hinted_right.powers {
                        powers.entry(base).or_insert(power);
                    }
                    return Some(Self {
                        powers,
                        percent_hint: Some(hint),
                    });
                }
            }
        }
        None
    }

    fn multiply(left: &Self, right: &Self) -> Option<Self> {
        let mut left = left.clone();
        let mut right = right.clone();
        if let (Some(a), Some(b)) = (left.percent_hint, right.percent_hint)
            && a != b
        {
            return None;
        }
        if let Some(hint) = left.percent_hint.filter(|_| right.percent_hint.is_none()) {
            right.apply_percent_hint(hint);
        } else if let Some(hint) = right.percent_hint.filter(|_| left.percent_hint.is_none()) {
            left.apply_percent_hint(hint);
        }
        let mut powers = left.powers.clone();
        for (base, power) in right.powers {
            *powers.entry(base).or_insert(0) += power;
        }
        Some(Self {
            powers,
            percent_hint: left.percent_hint,
        })
    }

    fn invert(&self) -> Self {
        Self {
            powers: self
                .powers
                .iter()
                .map(|(base, power)| (*base, -*power))
                .collect(),
            percent_hint: self.percent_hint,
        }
    }

    fn matches_length_percentage(&self) -> bool {
        let mut entries = self.nonzero();
        let Some((base, power)) = entries.next() else {
            return false;
        };
        entries.next().is_none()
            && *power == 1
            && matches!(base, BaseType::Length | BaseType::Percent)
    }

    fn matches_number(&self) -> bool {
        self.nonzero().next().is_none()
    }

    fn describe(&self) -> String {
        let mut parts = self
            .nonzero()
            .map(|(base, power)| {
                let name = match base {
                    BaseType::Length => "length",
                    BaseType::Percent => "percent",
                };
                if *power == 1 {
                    name.to_owned()
                } else {
                    format!("{name}^{power}")
                }
            })
            .collect::<Vec<_>>();
        if parts.is_empty() {
            "number".to_owned()
        } else {
            if self.percent_hint.is_some() {
                parts.push("with a percentage".to_owned());
            }
            parts.join(" * ")
        }
    }
}

fn type_error_add(left: &NumericType, right: &NumericType) -> MathError {
    MathError::new(format!(
        "CSS math type mismatch: cannot add {} to {}",
        right.describe(),
        left.describe()
    ))
}

fn expression_type(node: &Node) -> Result<NumericType, MathError> {
    match node {
        Node::Dimension { unit, .. } => Ok(if *unit == LengthUnit::Percent {
            NumericType::percentage_in_length_context()
        } else {
            NumericType::length()
        }),
        Node::Number { .. } => Ok(NumericType::number()),
        Node::Sum { terms } => {
            let mut iter = terms.iter();
            let Some(first) = iter.next() else {
                return Err(MathError::new("CSS math sum has no terms"));
            };
            let mut result = expression_type(first)?;
            for term in iter {
                let right = expression_type(term)?;
                result = NumericType::add(&result, &right)
                    .ok_or_else(|| type_error_add(&result, &right))?;
            }
            Ok(result)
        }
        Node::Negate { value } => expression_type(value),
        Node::Product { factors } => {
            let mut iter = factors.iter();
            let Some(first) = iter.next() else {
                return Err(MathError::new("CSS math product has no factors"));
            };
            let mut result = expression_type(first)?;
            for factor in iter {
                let right = expression_type(factor)?;
                result = NumericType::multiply(&result, &right).ok_or_else(|| {
                    MathError::new(format!(
                        "CSS math type mismatch: cannot multiply {} by {}",
                        result.describe(),
                        right.describe()
                    ))
                })?;
            }
            Ok(result)
        }
        Node::Invert { value } => Ok(expression_type(value)?.invert()),
        Node::Min { values } | Node::Max { values } => {
            let mut iter = values.iter();
            let Some(first) = iter.next() else {
                return Err(MathError::new("CSS math min/max has no arguments"));
            };
            let mut result = expression_type(first)?;
            for value in iter {
                let right = expression_type(value)?;
                result = NumericType::add(&result, &right)
                    .ok_or_else(|| type_error_add(&result, &right))?;
            }
            Ok(result)
        }
        Node::Clamp {
            min,
            preferred,
            max,
        } => {
            let min_type = expression_type(min)?;
            let preferred_type = expression_type(preferred)?;
            let max_type = expression_type(max)?;
            let result = NumericType::add(&min_type, &preferred_type)
                .ok_or_else(|| type_error_add(&min_type, &preferred_type))?;
            NumericType::add(&result, &max_type).ok_or_else(|| type_error_add(&result, &max_type))
        }
        Node::Round { value, step, .. } => {
            let (value, step) = (expression_type(value)?, expression_type(step)?);
            NumericType::add(&value, &step).ok_or_else(|| type_error_add(&value, &step))
        }
        // CSS Anchor Positioning 1 §3.2 and §4.1: both functions resolve to a length.
        Node::Anchor { .. } => Ok(NumericType::length()),
    }
}

struct Parser<'a> {
    tokens: &'a [Token],
    at: usize,
    depth: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.at)
    }

    fn take(&mut self) -> Option<&Token> {
        let tokens = self.tokens;
        let token = tokens.get(self.at)?;
        self.at += 1;
        Some(token)
    }

    fn close(&mut self) -> bool {
        if self.peek() == Some(&Token::Close) {
            self.at += 1;
            return true;
        }
        false
    }

    fn sum(&mut self) -> Result<Node, MathError> {
        if self.depth > 96 {
            return Err(MathError::new(
                "CSS math exceeds the supported nesting depth",
            ));
        }
        self.depth += 1;
        let first = self.product()?;
        let mut terms = vec![first];
        while let Some(Token::Operator {
            operator,
            space_before,
            space_after,
        }) = self.peek()
        {
            if !matches!(operator, '+' | '-') {
                break;
            }
            if !space_before || !space_after {
                self.depth -= 1;
                return Err(MathError::new(
                    "CSS math + and - operators require whitespace on both sides",
                ));
            }
            let operator = *operator;
            self.at += 1;
            let right = self.product()?;
            terms.push(if operator == '-' {
                Node::Negate {
                    value: Box::new(right),
                }
            } else {
                right
            });
            if terms.len() > 256 {
                self.depth -= 1;
                return Err(MathError::new("CSS math exceeds the supported term count"));
            }
        }
        self.depth -= 1;
        Ok(if terms.len() == 1 {
            terms.pop().unwrap_or_else(|| unreachable!())
        } else {
            Node::Sum { terms }
        })
    }

    fn product(&mut self) -> Result<Node, MathError> {
        let first = self.value()?;
        let mut factors = vec![first];
        while let Some(Token::Operator { operator, .. }) = self.peek() {
            if !matches!(operator, '*' | '/') {
                break;
            }
            let operator = *operator;
            self.at += 1;
            let right = self.value()?;
            factors.push(if operator == '/' {
                Node::Invert {
                    value: Box::new(right),
                }
            } else {
                right
            });
            if factors.len() > 256 {
                return Err(MathError::new(
                    "CSS math exceeds the supported factor count",
                ));
            }
        }
        Ok(if factors.len() == 1 {
            factors.pop().unwrap_or_else(|| unreachable!())
        } else {
            Node::Product { factors }
        })
    }

    fn comma_sums(&mut self) -> Result<Vec<Node>, MathError> {
        let mut values = vec![self.sum()?];
        while self.peek() == Some(&Token::Comma) {
            self.at += 1;
            values.push(self.sum()?);
            if values.len() > 256 {
                return Err(MathError::new(
                    "CSS math exceeds the supported argument count",
                ));
            }
        }
        if !self.close() {
            return Err(MathError::new(
                "CSS math function is missing a closing parenthesis",
            ));
        }
        Ok(values)
    }

    /// `anchor( <anchor-name>? && <anchor-side>, <length-percentage>? )` and
    /// `anchor-size( <anchor-name>? || <anchor-size>, <length-percentage>? )`
    /// (CSS Anchor Positioning 1 §3.2 and §4.1).
    fn anchor(&mut self, size: bool) -> Result<Node, MathError> {
        let mut name = None;
        let mut side: Option<String> = None;
        loop {
            match self.peek() {
                Some(Token::Ident(word)) if word.starts_with("--") && name.is_none() => {
                    name = Some(word.clone());
                }
                Some(Token::Ident(word)) if side.is_none() => side = Some(word.clone()),
                Some(Token::Percentage(value)) if !size && side.is_none() => {
                    side = Some(format!("{value}%"));
                }
                _ => break,
            }
            self.at += 1;
        }
        let fallback = if self.peek() == Some(&Token::Comma) {
            self.at += 1;
            Some(Box::new(self.sum()?))
        } else {
            None
        };
        if !self.close() {
            return Err(MathError::new(
                "anchor() or anchor-size() is missing a closing parenthesis",
            ));
        }
        let side = side.unwrap_or_default();
        if !dui_core::source_model::anchor_side_valid(size, &side) {
            return Err(MathError::new(format!(
                "anchor side `{side}` is outside CSS Anchor Positioning 1"
            )));
        }
        Ok(Node::Anchor {
            size,
            name,
            side,
            fallback,
        })
    }

    /// `round( <rounding-strategy>?, <calc-sum>, <calc-sum>? )` (CSS Values 4 §10.3).
    fn round(&mut self) -> Result<Node, MathError> {
        let strategy = match self.peek() {
            Some(Token::Ident(word)) => match word.as_str() {
                "nearest" => Some(RoundStrategy::Nearest),
                "up" => Some(RoundStrategy::Up),
                "down" => Some(RoundStrategy::Down),
                "to-zero" => Some(RoundStrategy::ToZero),
                _ => None,
            },
            _ => None,
        };
        if strategy.is_some() {
            self.at += 1;
            if self.take() != Some(&Token::Comma) {
                return Err(MathError::new("round() needs a value after its strategy"));
            }
        }
        let mut values = self.comma_sums()?.into_iter();
        let (Some(value), step, None) = (values.next(), values.next(), values.next()) else {
            return Err(MathError::new("round() takes a value and a step"));
        };
        let step = match step {
            Some(step) => step,
            // Only a plain number has a step of its own, which is one.
            None if expression_type(&value)?.matches_number() => Node::Number { value: 1.0 },
            None => return Err(MathError::new("round() of a length needs a step")),
        };
        Ok(Node::Round {
            strategy: strategy.unwrap_or(RoundStrategy::Nearest),
            value: Box::new(value),
            step: Box::new(step),
        })
    }

    fn function(&mut self, name: &str) -> Result<Node, MathError> {
        match name {
            "calc" => {
                let value = self.sum()?;
                if !self.close() {
                    return Err(MathError::new("calc() is missing a closing parenthesis"));
                }
                Ok(value)
            }
            "min" | "max" => {
                let values = self.comma_sums()?;
                if values.len() == 1 {
                    return Ok(if name == "min" {
                        Node::Min { values }
                    } else {
                        Node::Max { values }
                    });
                }
                Ok(if name == "min" {
                    Node::Min { values }
                } else {
                    Node::Max { values }
                })
            }
            "clamp" => {
                let values = self.comma_sums()?;
                let [min, preferred, max] = values.as_slice() else {
                    return Err(MathError::new(
                        "clamp() requires exactly three calculations",
                    ));
                };
                Ok(Node::Clamp {
                    min: Box::new(min.clone()),
                    preferred: Box::new(preferred.clone()),
                    max: Box::new(max.clone()),
                })
            }
            "round" => self.round(),
            "anchor" | "anchor-size" => self.anchor(name == "anchor-size"),
            "attr" => Err(MathError::new(
                "CSS attr() in a math function requires element attribute evaluation",
            )),
            _ => Err(MathError::new(format!(
                "CSS math function `{name}()` is outside the representable calc/min/max/clamp/round set"
            ))),
        }
    }

    fn value(&mut self) -> Result<Node, MathError> {
        match self.take() {
            Some(Token::Number(value)) => Ok(Node::Number { value: *value }),
            Some(Token::Dimension(value, unit)) => Ok(Node::Dimension {
                value: *value,
                unit: *unit,
            }),
            Some(Token::Percentage(value)) => Ok(Node::Dimension {
                value: *value,
                unit: LengthUnit::Percent,
            }),
            Some(Token::Ident(ident)) => match ident.as_str() {
                "pi" => Ok(Node::Number {
                    value: std::f64::consts::PI,
                }),
                "e" => Ok(Node::Number {
                    value: std::f64::consts::E,
                }),
                "infinity" | "-infinity" | "nan" => Err(MathError::new(
                    "CSS math constants infinity and NaN are not representable in finite schema numbers",
                )),
                _ => Err(MathError::new(format!(
                    "CSS math keyword `{ident}` is unsupported"
                ))),
            },
            Some(Token::Function(function)) => {
                let function = function.clone();
                self.function(&function)
            }
            Some(Token::Open) => {
                let value = self.sum()?;
                if !self.close() {
                    return Err(MathError::new(
                        "CSS math parenthesis is missing a closing parenthesis",
                    ));
                }
                Ok(value)
            }
            Some(Token::Close | Token::Comma) | None => Err(MathError::new(
                "CSS math expects a number, dimension, percentage or nested calculation",
            )),
            Some(Token::Operator { operator, .. }) => Err(MathError::new(format!(
                "CSS math operator `{operator}` has no left operand"
            ))),
        }
    }
}

/// Whether the complete value text starts with one of the modeled math functions.
pub fn math_function_value(raw: &str) -> bool {
    let lower = raw.trim_start().to_ascii_lowercase();
    [
        "calc(",
        "min(",
        "max(",
        "clamp(",
        "round(",
        "anchor(",
        "anchor-size(",
    ]
    .iter()
    .any(|prefix| lower.starts_with(prefix))
}

/// Whether the text is exactly one top-level math function. Multi-component
/// values such as border spacing may begin with calc() without being one length.
pub fn complete_math_function_value(raw: &str) -> bool {
    if !math_function_value(raw) {
        return false;
    }
    let Ok(tokens) = tokenize(raw) else {
        // A tokenization failure cannot prove trailing components. Treat the text as
        // one candidate calculation so its precise math error survives.
        return true;
    };
    let mut depth = 0usize;
    for (index, token) in tokens.iter().enumerate() {
        match token {
            Token::Function(_) | Token::Open => depth += 1,
            Token::Close => {
                if depth == 0 {
                    return false;
                }
                depth -= 1;
                if depth == 0 {
                    return index + 1 == tokens.len();
                }
            }
            _ => {}
        }
    }
    false
}

/// The numeric result type a consuming property's grammar expects from a math
/// function. CSS Values and Units 4 §10.9 types calculations independently of
/// the property; the expectation only decides which results are acceptable.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MathTypeExpectation {
    /// `<length>` or `<length-percentage>`: a length or a percentage that
    /// resolves against a length basis.
    LengthPercentage,
    /// `<number>` or `<integer>`: a dimensionless number. The type algebra does
    /// not distinguish integers; `<integer>` consumers round the numeric result
    /// at the end of the conversion per CSS Values and Units 4 §10.9.
    Number,
}

/// Parse one complete calc(), min(), max() or clamp() value as a length-percentage
/// calculation. Type checking follows CSS Values and Units 4 §10.9 with percentages
/// resolving to lengths, as they do in length-percentage properties.
pub fn length_expression(raw: &str) -> Result<Node, MathError> {
    typed_expression(raw, MathTypeExpectation::LengthPercentage)
}

/// Parse one complete calc(), min(), max() or clamp() value, type checking the
/// calculation against the consuming property grammar's numeric expectation.
pub fn typed_expression(raw: &str, expectation: MathTypeExpectation) -> Result<Node, MathError> {
    let trimmed = raw.trim();
    if trimmed
        .as_bytes()
        .windows(5)
        .any(|window| window.eq_ignore_ascii_case(b"attr("))
    {
        return Err(MathError::new(
            "CSS attr() in a math function requires element attribute evaluation",
        ));
    }
    let tokens = tokenize(trimmed)?;
    if tokens.is_empty() {
        return Err(MathError::new("CSS math value is empty"));
    }
    if !matches!(tokens.first(), Some(Token::Function(_))) {
        return Err(MathError::new(
            "CSS math value must be one complete math function",
        ));
    }
    let mut parser = Parser {
        tokens: &tokens,
        at: 0,
        depth: 0,
    };
    let node = parser.value()?;
    if parser.at != tokens.len() {
        return Err(MathError::new(
            "CSS math has trailing tokens after the complete function",
        ));
    }
    let result_type = expression_type(&node)?;
    let (matches, expected) = match expectation {
        MathTypeExpectation::LengthPercentage => (
            result_type.matches_length_percentage(),
            "a length or length-resolving percentage",
        ),
        MathTypeExpectation::Number => (result_type.matches_number(), "a number"),
    };
    if !matches {
        return Err(MathError::new(format!(
            "CSS math type mismatch: expected {expected}, got {}",
            result_type.describe()
        )));
    }
    Ok(node)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(raw: &str) -> Node {
        length_expression(raw).expect(raw)
    }

    #[test]
    fn parses_nested_math_functions() {
        let node = parse("min(16rem, calc(calc((100vw - 100%) / 2) - clamp(1rem, 2rem, 3rem)))");
        let Node::Min { values } = node else {
            panic!("expected min");
        };
        assert_eq!(values.len(), 2);
    }

    #[test]
    fn represents_subtraction_and_division_with_operator_nodes() {
        let node = parse("calc((100vw - 100%) / 2)");
        let Node::Product { factors } = node else {
            panic!("expected product, got {node:?}");
        };
        assert!(matches!(factors[1], Node::Invert { .. }));
    }

    #[test]
    fn parses_anchor_functions_with_names_sides_and_fallbacks() {
        let Node::Anchor {
            size,
            name,
            side,
            fallback,
        } = parse("anchor(--Tip bottom, 7px)")
        else {
            panic!("expected anchor");
        };
        assert!(!size);
        assert_eq!(name.as_deref(), Some("--Tip"));
        assert_eq!(side, "bottom");
        assert!(matches!(fallback.as_deref(), Some(Node::Dimension { .. })));
        assert!(matches!(
            parse("anchor-size(width)"),
            Node::Anchor {
                size: true,
                name: None,
                ..
            }
        ));
        assert!(matches!(
            parse("anchor-size()"),
            Node::Anchor { size: true, .. }
        ));
        assert!(matches!(
            parse("anchor(25%)"),
            Node::Anchor { size: false, .. }
        ));
        assert!(matches!(
            parse("calc(anchor(top) - 10px)"),
            Node::Sum { .. }
        ));
        assert!(length_expression("anchor(width)").is_err());
        assert!(length_expression("anchor-size(top)").is_err());
        assert!(length_expression("anchor()").is_err());
    }

    #[test]
    fn parses_round_with_and_without_a_strategy() {
        for (raw, wanted) in [
            ("round(down, 100% / 3, 1px)", RoundStrategy::Down),
            ("round(to-zero, 5px, 2px)", RoundStrategy::ToZero),
            ("round(5px, 2px)", RoundStrategy::Nearest),
            ("calc(1px * round(up, 2.2))", RoundStrategy::Up),
        ] {
            let node = match parse(raw) {
                Node::Product { factors } => factors[1].clone(),
                node => node,
            };
            let Node::Round { strategy, .. } = node else {
                panic!("{raw} is {node:?}");
            };
            assert_eq!(strategy, wanted, "{raw}");
        }
        for raw in [
            "round(5px)",
            "round(5px, 2)",
            "round(down 5px, 2px)",
            "round(up)",
        ] {
            assert!(length_expression(raw).is_err(), "{raw}");
        }
    }

    #[test]
    fn requires_whitespace_around_additive_operators() {
        assert!(length_expression("calc(1px+2px)").is_err());
        assert!(length_expression("calc(1px + 2px)").is_ok());
    }

    #[test]
    fn rejects_type_mismatches() {
        let error = length_expression("calc(1px + 2)").expect_err("type mismatch");
        assert!(error.reason().contains("type mismatch"), "{error:?}");
    }

    #[test]
    fn rejects_unsupported_units_and_functions() {
        assert!(
            length_expression("calc(1in + 1px)")
                .expect_err("unsupported unit")
                .reason()
                .contains("`in`")
        );
        assert!(
            length_expression("mod(5px, 2px)")
                .expect_err("unsupported function")
                .reason()
                .contains("mod")
        );
        assert!(
            length_expression("calc(attr(data-width type(<number>)) * 1px)")
                .expect_err("attr")
                .reason()
                .contains("attr()")
        );
    }

    #[test]
    fn permits_type_algebra_that_cancels_to_length() {
        assert!(length_expression("calc(1px * 2px / 1px)").is_ok());
        assert!(length_expression("calc(100% / 2)").is_ok());
    }
}
