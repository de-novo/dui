//! `fontLeading` and `fallbackFontSpacing`: how much room the fonts of a line keep.
//!
//! - `fontLeading: none` leaves the line gap of the font out. Measured with TextKit on macOS
//!   26 (`NSLayoutManager.usesFontLeading = false`): the line of nine families at 13, 16 and
//!   40 points is the rounded ascent and the rounded descent, without the gap.
//! - `below` keeps the whole gap under each line, where TextKit has it: `auto` rounds it and
//!   puts a half of it above, as the reference engine does.
//! - `tight` and `loose` are the variants of a text style. Core Text gives every text style a
//!   gap 2 points smaller or larger there, on macOS and in UIKit.
//! - A length is the gap itself, between two lines only. The system font has no gap in its
//!   file, but each text style gives it one: 17 points of `body` are 20 high and 22 apart
//!   (`UIFont.leading`, 1.9868), and `UILabel` and SwiftUI keep the gap between lines.
//! - `fallbackFontSpacing: none` keeps the lines as high as the first font makes them, however
//!   tall the glyphs of another font are (Android `TextView.setFallbackLineSpacing(false)`).
//!
//! `none` applies where `lineHeight` is `normal`: an explicit line height has no gap in it.

use super::style_values::keyword;
use crate::style::ComputedStyle;
use dui_core::source_model as sm;

/// How far `tight` and `loose` move two lines, in CSS pixels.
const STEP: f64 = 2.0;

/// Whether the lines leave out the line gap of their fonts. The measurer does it, because it
/// knows every font of a line: a taller fallback font still makes the line higher, by its own
/// ascent and descent (measured with TextKit for Thai and Devanagari in three families).
pub(super) fn without_line_gap(style: &ComputedStyle) -> bool {
    match style.values.get(&sm::StyleProperty::FontLeading) {
        Some(sm::StyleValue::Keyword { value }) => value == "none",
        // A length stands in for the gap of the font.
        Some(sm::StyleValue::Length { .. }) => true,
        Some(_) | None => false,
    }
}

/// Whether the whole gap lies under each line.
pub(super) fn line_gap_below(style: &ComputedStyle) -> bool {
    keyword(&style.values, sm::StyleProperty::FontLeading) == Some("below")
}

/// The line height the first font gives on its own (CSS pixels before zoom), when
/// `fallbackFontSpacing` asks for it. A line of that font alone is `normal` high.
pub(super) fn natural_line_height(style: &ComputedStyle, normal: Option<f64>) -> Option<f64> {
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

/// What the text style or the variant of the font adds between two lines. `given` is the
/// length that `fontLeading` holds, 0 where it holds a keyword.
pub(super) fn between_lines(style: &ComputedStyle, given: f64, zoom: f64) -> f64 {
    match keyword(&style.values, sm::StyleProperty::FontLeading) {
        Some("tight") => -STEP * zoom,
        Some("loose") => STEP * zoom,
        Some(_) | None => given,
    }
}
