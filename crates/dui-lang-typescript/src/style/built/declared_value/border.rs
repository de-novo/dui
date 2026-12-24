//! Owns typing the width, color and style that a border declaration gives a side.

use super::Declared;
use crate::style::{P, V, color, size_value};
use dui_css::properties::{BORDER_STYLES, EDGES, alpha_mix};

#[derive(Clone, Copy)]
enum Role {
    Width,
    Color,
    Style,
}

impl Role {
    const ALL: [Self; 3] = [Self::Width, Self::Color, Self::Style];

    /// The role of a border property, and whether it stands for all four sides.
    fn of(property: P) -> Option<(Self, bool)> {
        let role = |properties: &[P]| {
            properties
                .iter()
                .position(|candidate| *candidate == property)
                .map(|index| Self::ALL[index])
        };
        role(&[P::BorderWidth, P::BorderColor, P::BorderStyle])
            .map(|role| (role, true))
            .or_else(|| {
                EDGES
                    .iter()
                    .find_map(|(_, properties)| role(properties))
                    .map(|role| (role, false))
            })
    }
}

/// `declared.name` is a border declaration.
pub(super) fn part(declared: &Declared<'_>) -> Option<V> {
    let (role, all_sides) = Role::of(declared.property)?;
    let (name, raw) = (declared.name, declared.raw);
    if all_sides && EDGES.iter().any(|(side, _)| name.starts_with(side)) {
        return None;
    }
    if name.ends_with("-width") {
        return size_value(P::BorderWidth, raw);
    }
    if name.ends_with("-color") {
        return color(raw).or_else(|| alpha_mix(raw, declared.vars));
    }
    if name.ends_with("-style") {
        return declared.keyword(BORDER_STYLES);
    }
    shorthand_part(declared, role)
}

fn shorthand_part(declared: &Declared<'_>, role: Role) -> Option<V> {
    let mut width = None;
    let mut style = None;
    let (words, mut ink) = match declared.raw.split_once("color-mix(") {
        Some((words, mix)) => {
            let mix = alpha_mix(&format!("color-mix({mix}"), declared.vars)?;
            (words, Some(mix))
        }
        None => (declared.raw, None),
    };
    for word in words.split_ascii_whitespace() {
        let word = declared.word(word)?;
        let repeated = if let Some(value) = color(word) {
            ink.replace(value).is_some()
        } else if BORDER_STYLES.contains(&word) {
            style.replace(word).is_some()
        } else {
            width.replace(size_value(P::BorderWidth, word)?).is_some()
        };
        if repeated {
            return None;
        }
    }
    match role {
        Role::Width => width,
        Role::Color => ink,
        Role::Style => Some(V::Keyword {
            value: style.unwrap_or("none").into(),
        }),
    }
}
