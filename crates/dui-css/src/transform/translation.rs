//! Offsets that add lengths of two units, such as `calc(50% + 10px)`.
//!
//! A model length has one unit. Translations in a row add up, so each unit of the sum
//! becomes a translation of its own and the drawing stays exact.

use super::operations::{depth, px, translate};
use dui_core::source_model as m;

/// The translations of one function whose offsets need more than one unit.
pub(super) fn function(
    name: &str,
    args: &[&str],
    parse_length: &impl Fn(&str) -> Option<m::Length>,
) -> Option<Vec<m::TransformOperation>> {
    let (x, y, z) = match (name.to_ascii_lowercase().as_str(), args) {
        ("translate" | "translatex", [x]) => (*x, "0px", None),
        ("translate", [x, y]) => (*x, *y, None),
        ("translatey", [y]) => ("0px", *y, None),
        ("translate3d", [x, y, z]) => (*x, *y, Some(*z)),
        _ => return None,
    };
    offsets(x, y, z, parse_length)
}

/// The translations along the axes, one for each unit an axis adds.
pub(super) fn offsets(
    x: &str,
    y: &str,
    z: Option<&str>,
    parse_length: &impl Fn(&str) -> Option<m::Length>,
) -> Option<Vec<m::TransformOperation>> {
    let (x, y) = (terms(x, parse_length)?, terms(y, parse_length)?);
    let mut z = match z {
        Some(z) => Some(depth(z, parse_length)?),
        None => None,
    };
    let part = |axis: &[m::Length], index: usize| axis.get(index).cloned().unwrap_or(px(0.0));
    let count = x.len().max(y.len());
    Some(
        (0..count)
            .map(|index| translate(part(&x, index), part(&y, index), z.take()))
            .collect(),
    )
}

/// The lengths a value adds, one for each unit.
fn terms(raw: &str, parse_length: &impl Fn(&str) -> Option<m::Length>) -> Option<Vec<m::Length>> {
    if let Some(length) = parse_length(raw) {
        return Some(vec![length]);
    }
    let raw = raw.trim();
    let inner = raw.strip_prefix("calc").unwrap_or(raw);
    let inner = inner.strip_prefix('(')?.strip_suffix(')')?;
    let written = summands(inner)?;
    if written.len() < 2 {
        return None;
    }
    let mut sum: Vec<m::Length> = Vec::new();
    for (sign, term) in written {
        let lengths = parse_length(&format!("calc({term})"));
        for length in lengths.map_or_else(|| terms(term, parse_length), |one| Some(vec![one]))? {
            let value = sign * length.value;
            match sum.iter_mut().find(|other| other.unit == length.unit) {
                Some(other) => other.value += value,
                None => sum.push(m::Length { value, ..length }),
            }
        }
    }
    Some(sum)
}

/// The terms of a sum with their signs. CSS Values 4 §10.8: white space surrounds `+` and
/// `-`, which tells them from the sign of a number.
fn summands(sum: &str) -> Option<Vec<(f64, &str)>> {
    let (mut out, mut sign, mut start, mut depth) = (Vec::new(), 1.0, 0, 0_usize);
    let bytes = sum.as_bytes();
    let is_space = |index: usize| bytes.get(index).is_some_and(u8::is_ascii_whitespace);
    for (index, byte) in bytes.iter().enumerate() {
        match byte {
            b'(' => depth += 1,
            b')' => depth = depth.checked_sub(1)?,
            b'+' | b'-'
                if depth == 0 && index > 0 && is_space(index - 1) && is_space(index + 1) =>
            {
                out.push((sign, sum[start..index].trim()));
                sign = if *byte == b'+' { 1.0 } else { -1.0 };
                start = index + 1;
            }
            _ => {}
        }
    }
    out.push((sign, sum[start..].trim()));
    (depth == 0 && out.iter().all(|(_, term)| !term.is_empty())).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::super::operations::{px, translate};
    use super::super::{parse_list, translate_property};
    use crate::declaration::numeric_or_calc_length as length;
    use dui_core::source_model::{Length, LengthUnit, StyleValue, TransformOperation};

    fn percent(value: f64) -> Length {
        Length {
            value,
            unit: LengthUnit::Percent,
        }
    }

    fn operations(value: Option<StyleValue>) -> Vec<TransformOperation> {
        match value {
            Some(StyleValue::Transforms { operations }) => operations,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn each_unit_of_a_sum_is_a_translation() {
        let both = [
            translate(percent(50.0), px(10.0), None),
            translate(px(0.0), percent(25.0), None),
        ];
        let list = operations(parse_list("translate(50%, calc(10px + 25%))", length));
        assert_eq!(list, [both[1].clone(), both[0].clone()]);
        let property = operations(translate_property("50% calc(10px + 25%)", length));
        assert_eq!(property, both);
    }

    #[test]
    fn terms_keep_their_sign_and_join_by_unit() {
        let list = operations(parse_list(
            "translateX(calc(100% - (2 * 4px + 50%) - -3px))",
            length,
        ));
        let sum = [
            translate(px(-5.0), px(0.0), None),
            translate(percent(50.0), px(0.0), None),
        ];
        assert_eq!(list, sum);
    }

    #[test]
    fn a_sum_that_is_no_offset_stays_unread() {
        for raw in [
            "translate(calc(50% + red))",
            "translate(calc(50%+10px))",
            "translate(calc(2 * (50% + 10px)))",
            "translateX(calc(50% + 10px), 0)",
            "scale(calc(50% + 10px))",
        ] {
            assert!(parse_list(raw, length).is_none(), "{raw}");
        }
    }
}
