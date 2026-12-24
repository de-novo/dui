//! `scrollbarPlacement`: the side of a scroll area where the vertical scrollbar sits, then
//! that of the horizontal one (Android `verticalScrollbarPosition`, Flutter
//! `ScrollbarOrientation`, GTK `window-placement`). Without a side the vertical bar sits at
//! the inline end, the left in right-to-left text as in Chrome, and the horizontal bar at
//! the bottom.
//!
//! Layout reserves a classic gutter on the chosen sides. Taffy reserves its gutters on the
//! right and at the bottom, so content beside a gutter on the other side is moved over by
//! the gutter.

use super::style_values::keyword;
use dui_core::source_model as sm;
use std::collections::BTreeMap;

/// The physical sides of a scroll area's scrollbars.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Sides {
    pub(super) vertical_left: bool,
    pub(super) horizontal_top: bool,
}

impl Sides {
    pub(super) fn of(values: &BTreeMap<sm::StyleProperty, sm::StyleValue>, rtl: bool) -> Self {
        let mut sides = Self {
            vertical_left: rtl,
            horizontal_top: false,
        };
        let words = keyword(values, sm::StyleProperty::ScrollbarPlacement).unwrap_or("auto");
        for word in words.split(' ') {
            match word {
                "left" => sides.vertical_left = true,
                "right" => sides.vertical_left = false,
                "start" => sides.vertical_left = !rtl,
                "end" => sides.vertical_left = rtl,
                "top" => sides.horizontal_top = true,
                "bottom" => sides.horizontal_top = false,
                _ => {}
            }
        }
        sides
    }

    /// How far content moves for gutters of `vertical` and `horizontal` thickness, away
    /// from where taffy reserves them. In right-to-left text a left gutter is where layout
    /// already lays content out from, so only a right one moves it.
    pub(super) fn content_shift(self, rtl: bool, vertical: f64, horizontal: f64) -> (f64, f64) {
        let dx = match (self.vertical_left, rtl) {
            (true, false) => vertical,
            (false, true) => -vertical,
            (true, true) | (false, false) => 0.0,
        };
        let dy = if self.horizontal_top { horizontal } else { 0.0 };
        (dx, dy)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sides(words: &str, rtl: bool) -> Sides {
        let values = BTreeMap::from([(
            sm::StyleProperty::ScrollbarPlacement,
            sm::StyleValue::Keyword {
                value: words.to_owned(),
            },
        )]);
        Sides::of(&values, rtl)
    }

    #[test]
    fn sides_follow_the_words_and_the_direction() {
        assert!(sides("auto", true).vertical_left);
        assert_eq!(
            sides("start top", false),
            Sides {
                vertical_left: true,
                horizontal_top: true
            }
        );
        assert!(sides("end", true).vertical_left);
        assert_eq!(
            sides("left", false).content_shift(false, 15.0, 15.0),
            (15.0, 0.0)
        );
        assert_eq!(
            sides("right top", true).content_shift(true, 15.0, 11.0),
            (-15.0, 11.0)
        );
    }
}
