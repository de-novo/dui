//! Four-sided and two-axis shorthands of the model.

use super::alignment::flex_keyword;
use super::columns::columns_shorthand;
use super::flex::{FLEX_FLOW_PROPERTY, flex_flow};
use super::spacing::{spacing, spacing_value};
use super::transform::{transform_origin, transform_origin_depth};
use dui_core::source_model::{StyleProperty as P, StyleValue as V};

// Physical left/right only have a direction-independent logical mapping when equal.
pub fn shorthand(name: &str, raw: &str) -> Option<Vec<(P, V)>> {
    if let Some(parts) = columns_shorthand(name, raw) {
        return Some(parts);
    }
    if name == FLEX_FLOW_PROPERTY {
        let (direction, wrap) = flex_flow(raw)?;
        let dir_value = flex_keyword(
            "flex-direction",
            Some(direction.unwrap_or("row")),
            direction.unwrap_or("row"),
        )?
        .1;
        let wrap_value = flex_keyword(
            "flex-wrap",
            Some(wrap.unwrap_or("nowrap")),
            wrap.unwrap_or("nowrap"),
        )?
        .1;
        return Some(vec![(P::Direction, dir_value), (P::Wrap, wrap_value)]);
    }
    if name == "transform-origin" {
        let (x, y) = transform_origin(raw)?;
        let z = transform_origin_depth(raw)?;
        return Some(vec![
            (P::TransformOriginX, x),
            (P::TransformOriginY, y),
            (P::TransformOriginZ, z),
        ]);
    }
    if matches!(
        name,
        "padding-inline" | "margin-inline" | "padding-block" | "margin-block"
    ) && raw.trim().starts_with("calc(")
        && raw.trim().ends_with(')')
    {
        let value = spacing_value(name, raw.trim())?;
        return Some(
            spacing(name)?
                .iter()
                .copied()
                .map(|p| (p, value.clone()))
                .collect(),
        );
    }
    if matches!(
        name,
        "padding-inline" | "margin-inline" | "padding-block" | "margin-block"
    ) {
        let mut words = raw.split_ascii_whitespace();
        let start = spacing_value(name, words.next()?)?;
        let end = match words.next() {
            Some(word) => spacing_value(name, word)?,
            None => start.clone(),
        };
        if words.next().is_some() {
            return None;
        }
        return Some(spacing(name)?.iter().copied().zip([start, end]).collect());
    }
    if !matches!(name, "margin" | "padding") {
        return None;
    }
    let values: Vec<_> = raw
        .split_ascii_whitespace()
        .map(|word| spacing_value(name, word))
        .collect::<Option<_>>()?;
    let sides = match values.as_slice() {
        [vertical, horizontal] => [vertical, horizontal, vertical, horizontal],
        [top, horizontal, bottom] => [top, horizontal, bottom, horizontal],
        [top, right, bottom, left] if right == left => [top, right, bottom, left],
        _ => return None,
    };
    Some(
        spacing(name)?
            .iter()
            .copied()
            .zip(sides.into_iter().cloned())
            .collect(),
    )
}
