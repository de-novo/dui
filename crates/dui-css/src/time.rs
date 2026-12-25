//! `<time>` values in milliseconds, with calculations.

use crate::math::{complete_math_function_value, length_expression};
use dui_core::source_model::calculation;
use dui_core::source_model::{LengthExpressionNode as Node, LengthUnit};

/// The milliseconds of a time or a calculation of times.
pub fn milliseconds(raw: &str) -> Option<f64> {
    let raw = raw.trim();
    if complete_math_function_value(raw) {
        return calculated(raw);
    }
    let lower = raw.to_ascii_lowercase();
    let (number, scale) = match lower.strip_suffix("ms") {
        Some(number) => (number, 1.0),
        None => (lower.strip_suffix('s')?, 1000.0),
    };
    let value = number.parse::<f64>().ok()? * scale;
    value.is_finite().then_some(value)
}

/// A calculation has the same rules for every dimension, so the times take part as lengths.
fn calculated(raw: &str) -> Option<f64> {
    let node = length_expression(&times_as_lengths(raw)?).ok()?;
    constant(&node).map(|value| calculation::result_within(value, calculation::NUMBER_LIMIT))
}

/// Writes each time as a length of as many pixels as milliseconds. `None` for text with a
/// dimension that is no time.
fn times_as_lengths(raw: &str) -> Option<String> {
    let mut out = String::new();
    let mut rest = raw;
    while let Some(start) = rest.find(|c: char| c.is_ascii_digit() || c == '.') {
        let (before, tail) = rest.split_at(start);
        out.push_str(before);
        let mut end = tail
            .find(|c: char| !c.is_ascii_digit() && c != '.')
            .unwrap_or(tail.len());
        if let Some(exponent) = exponent_length(&tail[end..]) {
            end += exponent;
        }
        let (number, tail) = tail.split_at(end);
        let unit_end = tail
            .find(|c: char| !c.is_ascii_alphabetic() && c != '%')
            .unwrap_or(tail.len());
        let (unit, tail) = tail.split_at(unit_end);
        match unit.to_ascii_lowercase().as_str() {
            "" => out.push_str(number),
            "ms" => out.push_str(&format!("{number}px")),
            "s" => out.push_str(&format!("{}px", number.parse::<f64>().ok()? * 1000.0)),
            _ => return None,
        }
        rest = tail;
    }
    out.push_str(rest);
    Some(out)
}

/// The length of an exponent such as `e-3` at the start of `text`.
fn exponent_length(text: &str) -> Option<usize> {
    let digits = text.strip_prefix(['e', 'E'])?;
    let unsigned = digits.strip_prefix(['+', '-']).unwrap_or(digits);
    let count = unsigned.chars().take_while(char::is_ascii_digit).count();
    (count > 0).then_some(text.len() - unsigned.len() + count)
}

fn constant(node: &Node) -> Option<f64> {
    let all = |nodes: &[Node]| nodes.iter().map(constant).collect::<Option<Vec<f64>>>();
    Some(match node {
        Node::Dimension { value, unit } => return (*unit == LengthUnit::Px).then_some(*value),
        Node::Number { value } => *value,
        Node::Sum { terms } => all(terms)?.iter().sum(),
        Node::Negate { value } => -constant(value)?,
        Node::Product { factors } => all(factors)?.iter().product(),
        Node::Invert { value } => 1.0 / constant(value)?,
        Node::Min { values } => all(values)?.into_iter().reduce(calculation::least)?,
        Node::Max { values } => all(values)?.into_iter().reduce(calculation::greatest)?,
        Node::Clamp {
            min,
            preferred,
            max,
        } => calculation::between(constant(min)?, constant(preferred)?, constant(max)?),
        Node::Round {
            strategy,
            value,
            step,
        } => strategy.round(constant(value)?, constant(step)?),
        Node::Anchor { .. } => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::{calculation, milliseconds};

    #[test]
    fn times_and_their_calculations_are_milliseconds() {
        for (raw, expected) in [
            ("150ms", Some(150.0)),
            ("-.5S", Some(-500.0)),
            ("1e3ms", Some(1000.0)),
            ("calc(3 * 100ms)", Some(300.0)),
            ("calc(1s - 250ms)", Some(750.0)),
            ("max(0.2s, 100ms)", Some(200.0)),
            ("round(up, 210ms, 100ms)", Some(300.0)),
            ("calc(infinity * 1s)", Some(calculation::NUMBER_LIMIT)),
            ("0", None),
            ("calc(1px + 1s)", None),
            ("calc(2 * 3)", None),
        ] {
            assert_eq!(milliseconds(raw), expected, "{raw}");
        }
    }
}
