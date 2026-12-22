//! Padding, margins and gaps.

use super::length::{length, nonnegative_length};
use dui_core::source_model as m;
use dui_core::source_model::{StyleProperty as P, StyleValue as V};

// A scalar model property can preserve shorthand only if all sides agree.
pub(super) fn uniform_length(raw: &str, max_values: usize, allow_percent: bool) -> Option<V> {
    let parse = |word: &str| {
        if word.parse::<f64>().ok() == Some(0.) {
            return Some(V::Length {
                value: 0.,
                unit: m::LengthUnit::Px,
            });
        }
        length(word).filter(|v| {
            nonnegative_length(v)
                && (allow_percent
                    || !matches!(v, V::Length { unit, .. } if *unit == m::LengthUnit::Percent))
        })
    };
    let mut words = raw.split_ascii_whitespace();
    let first = parse(words.next()?)?;
    for (index, word) in words.enumerate() {
        if index + 1 >= max_values || parse(word)? != first {
            return None;
        }
    }
    Some(first)
}

pub fn uniform_gap(raw: &str) -> Option<V> {
    uniform_length(raw, 2, true)
}

pub const PADDING: &[P] = &[
    P::PaddingTop,
    P::PaddingEnd,
    P::PaddingBottom,
    P::PaddingStart,
];

// Both spellings use CSS property names here. Start/end stay logical, including in RTL.
pub fn spacing(name: &str) -> Option<&'static [P]> {
    Some(match name {
        "padding" => PADDING,
        "padding-inline" => &[P::PaddingStart, P::PaddingEnd],
        "padding-block" => &[P::PaddingTop, P::PaddingBottom],
        "padding-top" => &[P::PaddingTop],
        "padding-bottom" => &[P::PaddingBottom],
        "padding-inline-start" => &[P::PaddingStart],
        "padding-inline-end" => &[P::PaddingEnd],
        "margin" => &[P::MarginTop, P::MarginEnd, P::MarginBottom, P::MarginStart],
        "margin-inline" => &[P::MarginStart, P::MarginEnd],
        "margin-block" => &[P::MarginTop, P::MarginBottom],
        "margin-top" => &[P::MarginTop],
        "margin-bottom" => &[P::MarginBottom],
        "margin-inline-start" => &[P::MarginStart],
        "margin-inline-end" => &[P::MarginEnd],
        _ => return None,
    })
}

pub fn spacing_value(name: &str, raw: &str) -> Option<V> {
    if name.starts_with("margin") && raw == "auto" {
        return Some(V::Keyword {
            value: "auto".into(),
        });
    }
    let value = if raw == "0" {
        V::Length {
            value: 0.,
            unit: m::LengthUnit::Px,
        }
    } else {
        length(raw)?
    };
    if name.starts_with("padding") && !nonnegative_length(&value) {
        return None;
    }
    Some(value)
}

/// Two-value `gap` as axis longhands (CSS Box Alignment 3 §8.1). Only for the built-CSS
/// cascade table, where later `row-gap`/`column-gap` declarations compete by source order;
/// static extraction paths without that cascade keep their scalar `gap` handling.
pub fn gap_shorthand(name: &str, raw: &str) -> Option<Vec<(P, V)>> {
    if !matches!(name, "gap" | "grid-gap") {
        return None;
    }
    let values = raw
        .split_ascii_whitespace()
        .map(length)
        .collect::<Option<Vec<V>>>()?;
    match values.as_slice() {
        // Equal axes keep the scalar `gap` first, as extraction has always emitted it;
        // the axis longhands follow so the per-axis cascade can still compete.
        [one] => Some(vec![
            (P::Gap, one.clone()),
            (P::RowGap, one.clone()),
            (P::ColumnGap, one.clone()),
        ]),
        [row, column] if row == column => Some(vec![
            (P::Gap, row.clone()),
            (P::RowGap, row.clone()),
            (P::ColumnGap, column.clone()),
        ]),
        [row, column] => Some(vec![
            (P::RowGap, row.clone()),
            (P::ColumnGap, column.clone()),
        ]),
        _ => None,
    }
}
