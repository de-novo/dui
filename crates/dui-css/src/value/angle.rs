//! Angles, `calc()` included.

fn parse_angle_literal_degrees(raw: &str) -> Option<f64> {
    let raw = raw.trim();
    let lower = raw.to_ascii_lowercase();
    let (number, factor) = if let Some(num) = lower.strip_suffix("turn") {
        (num, 360.0)
    } else if let Some(num) = lower.strip_suffix("grad") {
        (num, 0.9)
    } else if let Some(num) = lower.strip_suffix("deg") {
        (num, 1.0)
    } else {
        (lower.strip_suffix("rad")?, 180.0 / std::f64::consts::PI)
    };
    let value = number
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())?;
    let degrees = value * factor;
    degrees
        .is_finite()
        .then_some(if degrees == 0.0 { 0.0 } else { degrees })
}

#[derive(Clone, Copy)]
enum AngleCalcValue {
    Angle(f64),
    Number(f64),
}

#[derive(Clone, Debug)]
enum AngleCalcToken {
    Angle(f64),
    Number(f64),
    Op(char),
    LParen,
    RParen,
}

fn tokenize_angle_calc(inner: &str) -> Option<Vec<AngleCalcToken>> {
    let bytes = inner.as_bytes();
    let mut index = 0;
    let mut tokens = Vec::new();
    while index < bytes.len() {
        let byte = bytes[index];
        if byte.is_ascii_whitespace() {
            index += 1;
            continue;
        }
        if byte == b'(' {
            tokens.push(AngleCalcToken::LParen);
            index += 1;
            continue;
        }
        if byte == b')' {
            tokens.push(AngleCalcToken::RParen);
            index += 1;
            continue;
        }
        let unary_position = matches!(
            tokens.last(),
            None | Some(AngleCalcToken::Op(_)) | Some(AngleCalcToken::LParen)
        );
        if matches!(byte, b'+' | b'-' | b'*' | b'/') {
            let signed_number = matches!(byte, b'+' | b'-')
                && unary_position
                && bytes
                    .get(index + 1)
                    .is_some_and(|next| next.is_ascii_digit() || *next == b'.');
            if !signed_number {
                tokens.push(AngleCalcToken::Op(byte as char));
                index += 1;
                continue;
            }
        }
        let start = index;
        if matches!(bytes[index], b'+' | b'-') {
            index += 1;
        }
        while index < bytes.len()
            && !bytes[index].is_ascii_whitespace()
            && !matches!(bytes[index], b'(' | b')' | b'*' | b'/')
        {
            if index > start
                && matches!(bytes[index], b'+' | b'-')
                && !matches!(bytes[index - 1], b'e' | b'E')
            {
                break;
            }
            index += 1;
        }
        let word = &inner[start..index];
        if word.eq_ignore_ascii_case("calc") && bytes.get(index) == Some(&b'(') {
            continue;
        }
        if let Some(degrees) = parse_angle_literal_degrees(word) {
            tokens.push(AngleCalcToken::Angle(degrees));
        } else if let Ok(number) = word.parse::<f64>()
            && number.is_finite()
        {
            tokens.push(AngleCalcToken::Number(number));
        } else {
            return None;
        }
    }
    Some(tokens)
}

fn eval_angle_calc_expr(tokens: &[AngleCalcToken], pos: &mut usize) -> Option<AngleCalcValue> {
    let mut left = eval_angle_calc_term(tokens, pos)?;
    while let Some(AngleCalcToken::Op(op @ ('+' | '-'))) = tokens.get(*pos) {
        *pos += 1;
        let right = eval_angle_calc_term(tokens, pos)?;
        let sign = if *op == '+' { 1.0 } else { -1.0 };
        left = match (left, right) {
            (AngleCalcValue::Angle(a), AngleCalcValue::Angle(b)) => {
                let sum = a + sign * b;
                sum.is_finite().then_some(AngleCalcValue::Angle(sum))?
            }
            (AngleCalcValue::Number(a), AngleCalcValue::Number(b)) => {
                let sum = a + sign * b;
                sum.is_finite().then_some(AngleCalcValue::Number(sum))?
            }
            (AngleCalcValue::Angle(_), AngleCalcValue::Number(_))
            | (AngleCalcValue::Number(_), AngleCalcValue::Angle(_)) => return None,
        };
    }
    Some(left)
}

fn eval_angle_calc_term(tokens: &[AngleCalcToken], pos: &mut usize) -> Option<AngleCalcValue> {
    let mut left = eval_angle_calc_factor(tokens, pos)?;
    while let Some(AngleCalcToken::Op(op @ ('*' | '/'))) = tokens.get(*pos) {
        *pos += 1;
        let right = eval_angle_calc_factor(tokens, pos)?;
        left = match (*op, left, right) {
            ('*', AngleCalcValue::Angle(a), AngleCalcValue::Number(n))
            | ('*', AngleCalcValue::Number(n), AngleCalcValue::Angle(a)) => {
                let prod = a * n;
                prod.is_finite().then_some(AngleCalcValue::Angle(prod))?
            }
            ('*', AngleCalcValue::Number(a), AngleCalcValue::Number(b)) => {
                let prod = a * b;
                prod.is_finite().then_some(AngleCalcValue::Number(prod))?
            }
            ('/', AngleCalcValue::Angle(a), AngleCalcValue::Number(n)) if n != 0.0 => {
                let quot = a / n;
                quot.is_finite().then_some(AngleCalcValue::Angle(quot))?
            }
            ('/', AngleCalcValue::Angle(a), AngleCalcValue::Angle(b)) if b != 0.0 => {
                let quot = a / b;
                quot.is_finite().then_some(AngleCalcValue::Number(quot))?
            }
            ('/', AngleCalcValue::Number(a), AngleCalcValue::Number(b)) if b != 0.0 => {
                let quot = a / b;
                quot.is_finite().then_some(AngleCalcValue::Number(quot))?
            }
            _ => return None,
        };
    }
    Some(left)
}

fn eval_angle_calc_factor(tokens: &[AngleCalcToken], pos: &mut usize) -> Option<AngleCalcValue> {
    match tokens.get(*pos)? {
        AngleCalcToken::Op('+') => {
            *pos += 1;
            eval_angle_calc_factor(tokens, pos)
        }
        AngleCalcToken::Op('-') => {
            *pos += 1;
            match eval_angle_calc_factor(tokens, pos)? {
                AngleCalcValue::Angle(a) => Some(AngleCalcValue::Angle(-a)),
                AngleCalcValue::Number(n) => Some(AngleCalcValue::Number(-n)),
            }
        }
        AngleCalcToken::LParen => {
            *pos += 1;
            let value = eval_angle_calc_expr(tokens, pos)?;
            if !matches!(tokens.get(*pos), Some(AngleCalcToken::RParen)) {
                return None;
            }
            *pos += 1;
            Some(value)
        }
        AngleCalcToken::Angle(degrees) => {
            *pos += 1;
            Some(AngleCalcValue::Angle(*degrees))
        }
        AngleCalcToken::Number(number) => {
            *pos += 1;
            Some(AngleCalcValue::Number(*number))
        }
        AngleCalcToken::Op('*' | '/') | AngleCalcToken::RParen => None,
        AngleCalcToken::Op(_) => None,
    }
}

/// An `<angle>` in degrees, including `calc()`; unitless numbers are not angles.
pub(crate) fn angle_degrees_public(raw: &str) -> Option<f64> {
    angle_degrees(raw)
}

fn angle_degrees(raw: &str) -> Option<f64> {
    let raw = raw.trim();
    if let Some(degrees) = parse_angle_literal_degrees(raw) {
        return Some(degrees);
    }
    let inner = raw
        .strip_prefix("calc(")
        .or_else(|| raw.strip_prefix("CALC("))
        .and_then(|rest| rest.strip_suffix(')'))?;
    let tokens = tokenize_angle_calc(inner)?;
    let mut pos = 0;
    let value = eval_angle_calc_expr(&tokens, &mut pos)?;
    if pos != tokens.len() {
        return None;
    }
    match value {
        AngleCalcValue::Angle(degrees) if degrees.is_finite() => {
            Some(if degrees == 0.0 { 0.0 } else { degrees })
        }
        AngleCalcValue::Angle(_) | AngleCalcValue::Number(_) => None,
    }
}

/// `<angle>` in degrees. A unitless zero is accepted, as gradients do.
pub(crate) fn angle_or_zero(raw: &str) -> Option<f64> {
    let raw = raw.trim().to_ascii_lowercase();
    let degrees = if let Some(value) = raw.strip_suffix("deg") {
        value.parse::<f64>().ok()?
    } else if let Some(value) = raw.strip_suffix("grad") {
        value.parse::<f64>().ok()? * 0.9
    } else if let Some(value) = raw.strip_suffix("rad") {
        value.parse::<f64>().ok()?.to_degrees()
    } else if let Some(value) = raw.strip_suffix("turn") {
        value.parse::<f64>().ok()? * 360.0
    } else if raw.parse::<f64>().ok()? == 0.0 {
        0.0
    } else {
        return None;
    };
    degrees.is_finite().then_some(degrees)
}
