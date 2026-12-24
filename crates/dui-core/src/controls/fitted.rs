//! Pictures that a control fits into a box of its own, larger or smaller, in their proportions.

use crate::source_model::{
    LengthUnit, Node, StyleDeclaration, StyleProperty as P, StyleValue as V,
};

use super::value::Style;

/// The size of a picture that fills `room` (width and height) as far as its proportions allow.
/// One whose size the app does not say takes the box and keeps its proportions in it.
pub(super) fn fill(node: &mut Node, room: [f64; 2]) -> Option<Style> {
    let Node::Element(element) = node else {
        return None;
    };
    let own = [P::Width, P::Height].map(|side| length_of(&element.style, side));
    let mut style = Style::new();
    let size = if let [Some(width), Some(height)] = own {
        let share = (room[0] / width).min(room[1] / height);
        [width * share, height * share]
    } else {
        let value = "contain".to_owned();
        style.insert(P::ReplacedContentFit, V::Keyword { value });
        room
    };
    for (side, value) in [P::Width, P::Height].into_iter().zip(size) {
        let unit = LengthUnit::Dp;
        style.insert(side, V::Length { value, unit });
        element.style.retain(|one| one.property != side);
    }
    Some(style)
}

fn length_of(style: &[StyleDeclaration], side: P) -> Option<f64> {
    let last = style.iter().rev().find(|one| one.property == side)?;
    let V::Length { value, unit } = &last.value else {
        return None;
    };
    let is_plain = matches!(unit, LengthUnit::Px | LengthUnit::Dp) && last.when.is_none();
    (is_plain && *value > 0.0).then_some(*value)
}
