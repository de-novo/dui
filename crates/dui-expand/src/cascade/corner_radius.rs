//! A winning corner declaration gives the corner a horizontal and a vertical radius.

use super::substituted_value::evaluate_shorthand_components;
use super::value_text::style_value_css_text;
use crate::options::Viewport;
use dui_core::source_model as sm;
use dui_css::corner_radius;
use sm::{StyleProperty as P, StyleValue as V};

/// The value of `property` in the winning declaration of its corner: `None` keeps the
/// winner as it is, `Some(None)` is a corner without a vertical radius of its own.
pub(super) fn project(property: P, winner: &V, viewport: Option<Viewport>) -> Option<Option<V>> {
    let vertical = corner_radius::CORNERS
        .iter()
        .any(|(_, _, vertical)| *vertical == property);
    let corner = corner_radius::CORNERS
        .iter()
        .find(|(_, x, y)| [*x, *y].contains(&property))
        // The shorthand stands for all corners, which have the same radii.
        .or(corner_radius::CORNERS
            .first()
            .filter(|_| property == P::BorderRadius))?;
    let text = style_value_css_text(winner);
    let radii = text.and_then(|text| {
        let text = evaluate_shorthand_components(&text, viewport);
        corner_radius::split(corner.0, &text)
    });
    match radii {
        Some(radii) => {
            let part = usize::from(vertical);
            radii.into_iter().nth(part).map(|(_, value)| Some(value))
        }
        None if vertical && !states_two(winner) => Some(None),
        None => None,
    }
}

/// Whether a value that did not split may still give the vertical radius: that of the parent,
/// or a second one the model cannot read.
fn states_two(winner: &V) -> bool {
    if let V::Unresolved { text, .. } = winner {
        return text.trim().contains(char::is_whitespace);
    }
    matches!(winner, V::Keyword { value } if value == "inherit")
}
