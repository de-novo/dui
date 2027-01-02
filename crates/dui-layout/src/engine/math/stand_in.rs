//! The boxes a formula is laid out as: every part with its size and place declared in px.

use super::super::{atomic_inline::probe::inline_layout_declaration, zoom::unzoomed_used_length};
use dui_core::source_model::{self as sm, StyleProperty as P};

/// Ends the id of a box that is only there for the layout.
const HELPER: char = '\u{1e}';

/// The declarations that decide the size and the place of a box.
const SHAPE: [P; 15] = [
    P::Width,
    P::Height,
    P::MinWidth,
    P::MinHeight,
    P::MaxWidth,
    P::MaxHeight,
    P::BoxSizing,
    P::AspectRatio,
    P::Display,
    P::Position,
    P::Float,
    P::Left,
    P::Right,
    P::Top,
    P::Bottom,
];

pub(super) fn px(value: f64, zoom: f64) -> sm::StyleValue {
    sm::StyleValue::Length {
        value: unzoomed_used_length(value, zoom),
        unit: sm::LengthUnit::Px,
    }
}

pub(super) fn word(value: &str) -> sm::StyleValue {
    sm::StyleValue::Keyword {
        value: value.to_owned(),
    }
}

/// Declares a value in place of what the element declared for the property.
pub(super) fn declare(element: &mut sm::Element, property: P, value: sm::StyleValue) {
    element.style.retain(|entry| entry.property != property);
    let declaration = inline_layout_declaration(property, value, &element.location);
    element.style.push(declaration);
}

/// The element without the declarations that decide its size and place.
pub(super) fn shapeless(element: &sm::Element) -> sm::Element {
    let mut out = element.clone();
    out.style.retain(|entry| !SHAPE.contains(&entry.property));
    out
}

/// A box inside `element` that no element of the formula has.
pub(super) fn helper(element: &sm::Element, tag: &str) -> sm::Element {
    let mut out = element.clone();
    out.id.push(HELPER);
    out.tag = tag.to_owned();
    out.props.clear();
    out.style.clear();
    out.children.clear();
    out.marker = None;
    out
}

pub(super) fn is_helper(id: &str) -> bool {
    id.ends_with(HELPER)
}
