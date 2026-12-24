//! `anchorPlacement`: the side of its anchor where a native popup, menu or tooltip prefers to
//! sit (Compose `MenuAnchorPosition`, Flutter `Tooltip.preferBelow`, GTK `Popover` position,
//! WinUI `FlyoutPlacementMode`, Android `overlapAnchor`).
//!
//! The side is the CSS `position-area` that puts a box there, with the try tactic that flips
//! it to the other side when that one has no room. A side above, below or beside the anchor
//! spans all three tracks across it, as `position-area: top` does, so the popup centers on
//! the anchor and is shifted back into its containing block when it would overflow.
//! `over` starts at the anchor's top start corner and covers it. The offset is the box's
//! margin on the side toward the anchor. A `placementArea` or `placementFallbacks` of the
//! box wins over the side, and `placementFallbacks: none` keeps the box on it.

use super::P;
use crate::engine::style_values::keyword;
use dui_core::source_model as sm;
use std::collections::BTreeMap;

/// The model `placementArea` and `placementFallbacks` of a preferred side.
pub(super) fn area_and_fallbacks(
    values: &BTreeMap<P, sm::StyleValue>,
) -> Option<(&'static str, &'static str)> {
    Some(match keyword(values, P::AnchorPlacement)? {
        "top" => ("top span-all", "flip-block"),
        "bottom" => ("bottom span-all", "flip-block"),
        "left" => ("span-all left", "flip-inline"),
        "right" => ("span-all right", "flip-inline"),
        "start" => ("span-all inline-start", "flip-inline"),
        "end" => ("span-all inline-end", "flip-inline"),
        "over" => ("span-bottom span-inline-end", "flip-block"),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn side(word: &str) -> Option<(&'static str, &'static str)> {
        let values = BTreeMap::from([(
            P::AnchorPlacement,
            sm::StyleValue::Keyword {
                value: word.to_owned(),
            },
        )]);
        area_and_fallbacks(&values)
    }

    #[test]
    fn sides_are_areas_that_flip_to_the_other_side() {
        assert_eq!(side("bottom"), Some(("bottom span-all", "flip-block")));
        assert_eq!(side("end"), Some(("span-all inline-end", "flip-inline")));
        assert_eq!(
            side("over").map(|(area, _)| area),
            Some("span-bottom span-inline-end")
        );
        assert_eq!(side("auto"), None);
    }
}
