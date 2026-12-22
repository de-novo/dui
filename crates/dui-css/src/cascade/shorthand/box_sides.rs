//! Shorthands of the four sides, two axes and four corners of a box.

use super::expansion::Expansion;
use super::words::{css_words, four_sides};

const SIDES: [&str; 4] = ["top", "right", "bottom", "left"];

/// `padding`, `margin` and `inset`.
pub(super) fn sides(name: &str, expansion: &mut Expansion<'_>) {
    let Some(values) = four_sides(expansion.value) else {
        return expansion.fail_shorthand(name);
    };
    for (side, value) in SIDES.iter().zip(values) {
        if name == "inset" {
            expansion.set(side, value);
        } else {
            expansion.set(&format!("{name}-{side}"), value);
        }
    }
}

/// `padding`, `margin` and `inset` along one logical axis.
pub(super) fn logical_sides(name: &str, expansion: &mut Expansion<'_>) {
    let words = css_words(expansion.value);
    let logical = if name.contains("inline") {
        ["inline-start", "inline-end"]
    } else if name.starts_with("inset") {
        ["block-start", "block-end"]
    } else {
        ["top", "bottom"]
    };
    let base = if name.starts_with("padding") {
        "padding"
    } else if name.starts_with("margin") {
        "margin"
    } else {
        "inset"
    };
    for (index, part) in logical.iter().enumerate() {
        let token = words
            .get(index)
            .copied()
            .or_else(|| words.first().copied())
            .unwrap_or(expansion.value);
        expansion.set(&format!("{base}-{part}"), token);
    }
}

/// `gap` and `overflow`: one value for both axes or one for each.
pub(super) fn axes(name: &str, [first, second]: [&str; 2], expansion: &mut Expansion<'_>) {
    match css_words(expansion.value).as_slice() {
        [both] => {
            expansion.set(first, both);
            expansion.set(second, both);
        }
        [one, other] => {
            expansion.set(first, one);
            expansion.set(second, other);
        }
        _ => expansion.fail_shorthand(name),
    }
}

/// `border-radius`. Only the horizontal radii are kept.
pub(super) fn corners(name: &str, expansion: &mut Expansion<'_>) {
    let value = expansion.value;
    let Some(values) = four_sides(value.split('/').next().unwrap_or(value).trim()) else {
        return expansion.fail_shorthand(name);
    };
    for (corner, value) in ["top-left", "top-right", "bottom-right", "bottom-left"]
        .iter()
        .zip(values)
    {
        expansion.set(&format!("border-{corner}-radius"), value);
    }
}

/// `border-width`, `border-style` and `border-color`: the whole value stays beside the sides.
pub(super) fn border_sides(name: &str, expansion: &mut Expansion<'_>) {
    let value = expansion.value;
    let part = name.strip_prefix("border-").unwrap_or(name);
    expansion.set(name, value);
    for (side, value) in SIDES.iter().zip(four_sides(value).into_iter().flatten()) {
        expansion.set(&format!("border-{side}-{part}"), value);
    }
}
