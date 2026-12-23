//! `textWidthRounding`: what the width that a text takes is rounded up to.
//!
//! Measured on macOS 26 with labels of three fonts: `intrinsicContentSize` of an `NSTextField`
//! is the width of its text rounded up to a device pixel of its window (7.10 becomes 8 at 1x
//! and 7.5 at 2x), and that of an `NSButton` is a whole number of points at both.

use super::style_values::keyword;
use crate::{measure::TextMeasurer, style::ComputedStyle};
use dui_core::source_model as sm;

/// The unit that the style rounds the width of its text up to, in CSS pixels.
pub(super) fn unit(style: &ComputedStyle, measurer: &mut dyn TextMeasurer) -> Option<f64> {
    match keyword(&style.values, sm::StyleProperty::TextWidthRounding) {
        Some("device-pixel") => {
            let device = measurer.device_scale();
            (device.is_finite() && device > 0.0).then(|| device.recip())
        }
        Some("whole") => Some(1.0),
        Some(_) | None => None,
    }
}

/// `width` rounded up to a whole number of `unit`s.
pub(super) fn up(width: f64, unit: f64) -> f64 {
    // A sum of advances that is a whole number of units may lie a little above it.
    (width / unit - 1e-3).ceil() * unit
}

/// The width of a text in a box with this much room. Wrapped text fills its room, which need
/// not be a whole number of units.
pub(super) fn within(width: f64, unit: Option<f64>, room: Option<f64>) -> f64 {
    let Some(unit) = unit else {
        return width;
    };
    let whole = up(width, unit);
    room.filter(|room| width <= *room)
        .map_or(whole, |room| whole.min(room))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_as_wide_as_the_units_that_hold_it() {
        // `Title` in the system font at 13 points: 26.38.
        assert_eq!(within(26.38, None, None), 26.38);
        assert_eq!(within(26.38, Some(1.0), None), 27.0);
        assert_eq!(within(26.38, Some(0.5), None), 26.5);
        assert_eq!(within(26.5, Some(0.5), None), 26.5);
        assert_eq!(within(0.0, Some(1.0), None), 0.0);
        // A room that ends inside a unit still holds the text.
        assert_eq!(within(26.38, Some(1.0), Some(26.7)), 26.7);
        assert_eq!(within(26.38, Some(1.0), Some(20.0)), 27.0);
    }
}
