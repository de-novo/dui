//! Owns typing flex factors, gaps, insets, corner radii and block-axis spacing.

use super::Declared;
use crate::style::{P, V, grow_factor, nonnegative_length, spacing_value, uniform_gap};
use dui_css::evaluation::model_length;
use dui_css::properties::{flex_basis, four_sides};

pub(super) fn flex_part(declared: &Declared<'_>) -> Option<V> {
    let parts: Vec<_> = declared.raw.split_ascii_whitespace().collect();
    let (grow, shrink, basis) = match parts.as_slice() {
        ["none"] => ("0", "0", "auto"),
        ["initial"] => ("0", "1", "auto"),
        ["auto"] => ("1", "1", "auto"),
        [grow] if grow_factor(grow).is_some() => (*grow, "1", "0%"),
        [basis] => ("1", "1", *basis),
        [grow, shrink] if grow_factor(shrink).is_some() => (*grow, *shrink, "0%"),
        [grow, basis] => (*grow, "1", *basis),
        [grow, shrink, basis] => (*grow, *shrink, *basis),
        _ => return None,
    };
    let grow = grow_factor(grow)?;
    let shrink = grow_factor(shrink)?;
    let basis = flex_basis(basis)?;
    Some(match declared.property {
        P::Grow => grow,
        P::Shrink => shrink,
        _ => basis,
    })
}

pub(super) fn gap_axis(declared: &Declared<'_>) -> Option<V> {
    let mut parts = declared.raw.split_ascii_whitespace();
    let row = uniform_gap(parts.next()?)?;
    let column = match parts.next() {
        Some(raw) => uniform_gap(raw)?,
        None => row.clone(),
    };
    if parts.next().is_some() {
        return None;
    }
    Some(if declared.property == P::RowGap {
        row
    } else {
        column
    })
}

/// `calc(var(--name) * factor)`, the only computed gap the model can express.
pub(super) fn scaled_gap(declared: &Declared<'_>) -> Option<V> {
    let calc = declared.raw.strip_prefix("calc(")?.strip_suffix(')')?;
    let (variable, factor) = calc.split_once('*')?;
    let factor = factor.trim().parse::<f64>().ok()?;
    let name = variable
        .trim()
        .strip_prefix("var(")?
        .strip_suffix(')')?
        .trim();
    let V::Length { value, unit } = uniform_gap(declared.vars.get(name).copied().flatten()?)?
    else {
        return None;
    };
    let value = value * factor;
    (value.is_finite() && value >= 0.).then_some(V::Length { value, unit })
}

fn resolved_length(declared: &Declared<'_>, raw: &str) -> Option<V> {
    model_length(declared.property, raw, declared.vars)
        .filter(|value| matches!(value, V::Length { .. } | V::Clamp { .. }))
}

pub(super) fn inset(declared: &Declared<'_>) -> Option<V> {
    let side = match declared.property {
        P::Right => 1,
        P::Bottom => 2,
        P::Left => 3,
        _ => 0,
    };
    match declared.name {
        "inset" => resolved_length(declared, four_sides(declared.raw)?[side]),
        "top" | "right" | "bottom" | "left" => resolved_length(declared, declared.raw),
        _ => None,
    }
}

pub(super) fn corner_radius(declared: &Declared<'_>) -> Option<V> {
    let corner = match declared.property {
        P::BorderTopRightRadius => 1,
        P::BorderBottomRightRadius => 2,
        P::BorderBottomLeftRadius => 3,
        _ => 0,
    };
    let raw = if declared.name == "border-radius" {
        four_sides(declared.raw)?[corner]
    } else {
        declared.raw
    };
    resolved_length(declared, raw)
}

/// One side of `padding-block` or `margin-block` in a horizontal writing mode.
pub(super) fn block_side(declared: &Declared<'_>) -> Option<V> {
    let trimmed = declared.raw.trim();
    if trimmed.starts_with("calc(") && trimmed.ends_with(')') {
        let value = model_length(declared.property, trimmed, declared.vars)?;
        return (declared.name.starts_with("margin") || nonnegative_length(&value))
            .then_some(value);
    }
    let mut parts = declared.raw.split_ascii_whitespace();
    let first = parts.next()?;
    let last = parts.next().unwrap_or(first);
    if parts.next().is_some() {
        return None;
    }
    let is_start = matches!(declared.property, P::PaddingTop | P::MarginTop);
    spacing_value(declared.name, if is_start { first } else { last })
}
