//! Numbers as JavaScript writes them (`String(value)`, ECMA-262 Number::toString): the tables
//! name constants by that text, such as `"0.5"` or `"1e-7"`.

/// The text of a finite number as JavaScript writes it.
pub fn js_text(value: f64) -> String {
    if value == 0.0 {
        return "0".to_owned();
    }
    if !value.is_finite() {
        return if value.is_nan() {
            "NaN"
        } else if value > 0.0 {
            "Infinity"
        } else {
            "-Infinity"
        }
        .to_owned();
    }
    let sign = if value < 0.0 { "-" } else { "" };
    // Rust's `{:e}` writes the shortest digits that read back as the same number, as JavaScript does.
    let written = format!("{:e}", value.abs());
    let (mantissa, exponent) = written.split_once('e').unwrap_or((written.as_str(), "0"));
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let exponent: i32 = exponent.parse().unwrap_or(0);
    // `n` of the specification: the place of the decimal point after the first digit.
    let point = exponent + 1;
    let count = digits.len() as i32;
    let text = if count <= point && point <= 21 {
        format!("{digits}{}", "0".repeat((point - count) as usize))
    } else if 0 < point && point <= 21 {
        let (whole, fraction) = digits.split_at(point as usize);
        format!("{whole}.{fraction}")
    } else if -6 < point && point <= 0 {
        format!("0.{}{digits}", "0".repeat((-point) as usize))
    } else {
        let power = point - 1;
        let sign = if power < 0 { "-" } else { "+" };
        let (first, rest) = digits.split_at(1);
        let fraction = if rest.is_empty() {
            String::new()
        } else {
            format!(".{rest}")
        };
        format!("{first}{fraction}e{sign}{}", power.abs())
    };
    format!("{sign}{text}")
}

/// The nearest millionth, with exact ties away from zero as in toFixed(6).
pub fn six_decimals(n: f64) -> f64 {
    fixed(n, 1e6)
}

pub fn four_decimals(n: f64) -> f64 {
    fixed(n, 1e4)
}

pub(crate) fn fixed(n: f64, scale: f64) -> f64 {
    if n.abs() >= 1e16 / scale {
        return n;
    }
    let scaled = n.abs() * scale;
    let mut result = scaled.round();
    if scaled.fract() == 0.5 && n.abs().mul_add(scale, -scaled) < 0.0 {
        result -= 1.0
    }
    (result / scale).copysign(n) + 0.0
}

#[cfg(test)]
mod tests {
    use super::js_text;

    #[test]
    fn numbers_are_written_as_javascript_writes_them() {
        for (value, text) in [
            (0.0, "0"),
            (-0.0, "0"),
            (1.0, "1"),
            (0.5, "0.5"),
            (-2.25, "-2.25"),
            (100.0, "100"),
            (1e21, "1e+21"),
            (123456789012345680000.0, "123456789012345680000"),
            (1e-7, "1e-7"),
            (0.000001, "0.000001"),
            (1.5e-9, "1.5e-9"),
            (0.1 + 0.2, "0.30000000000000004"),
        ] {
            assert_eq!(js_text(value), text, "{value}");
        }
    }
}
