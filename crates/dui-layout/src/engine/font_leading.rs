//! `fontLeading` and `fallbackFontSpacing`: how much room the fonts of a line keep.
//!
//! - `fontLeading: none` leaves the line gap of the font out. Measured with TextKit on macOS
//!   26 (`NSLayoutManager.usesFontLeading = false`): the line of nine families at 13, 16 and
//!   40 points is the rounded ascent and the rounded descent, without the gap.
//! - `tight` and `loose` are the variants of a text style. Core Text gives every text style a
//!   gap 2 points smaller or larger there, on macOS and in UIKit.
//! - `fallbackFontSpacing: none` keeps the lines as high as the first font makes them, however
//!   tall the glyphs of another font are (Android `TextView.setFallbackLineSpacing(false)`).
//!
//! `none` applies where `lineHeight` is `normal`: an explicit line height has no gap in it.

use super::style_values::keyword;
use crate::{
    measure::{TextMeasurer, TextStyle},
    style::ComputedStyle,
};
use dui_core::source_model as sm;

/// How far `tight` and `loose` move two lines, in CSS pixels.
const STEP: f64 = 2.0;

/// The line height the first font gives on its own (CSS pixels before zoom), when one of the
/// two properties asks for it. `probe` is the element's text with a normal line height, which
/// the measurer makes `normal` high.
pub(super) fn natural_line_height(
    style: &ComputedStyle,
    probe: &TextStyle,
    normal: Option<f64>,
    measurer: &mut dyn TextMeasurer,
) -> Option<f64> {
    if keyword(&style.values, sm::StyleProperty::FontLeading) == Some("none") {
        let (ascent, descent) = measurer.first_available_font_metrics(probe)?;
        return Some(ascent.round() + descent.round());
    }
    (keyword(&style.values, sm::StyleProperty::FallbackFontSpacing) == Some("none"))
        .then_some(normal)
        .flatten()
}

/// Records the line height that `natural_line_height` found.
pub(super) fn record(style: &mut ComputedStyle, natural: Option<f64>) {
    style.font_state.natural_line_height = natural;
}

/// The used line height at `zoom` where `lineHeight` is `normal`.
pub(super) fn used(style: &ComputedStyle, zoom: f64) -> Option<f64> {
    let normal = match style.values.get(&sm::StyleProperty::LineHeight) {
        None => true,
        Some(sm::StyleValue::Keyword { value }) => value == "normal",
        Some(_) => false,
    };
    style
        .font_state
        .natural_line_height
        .filter(|_| normal)
        .map(|height| height * zoom)
}

/// What the variant of the font adds between two lines.
pub(super) fn between_lines(style: &ComputedStyle, zoom: f64) -> f64 {
    match keyword(&style.values, sm::StyleProperty::FontLeading) {
        Some("tight") => -STEP * zoom,
        Some("loose") => STEP * zoom,
        Some(_) | None => 0.0,
    }
}
