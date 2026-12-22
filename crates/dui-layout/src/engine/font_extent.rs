//! Android `includeFontPadding`: the first and last lines of a text keep room for the
//! tallest and lowest glyphs of the font, not only for its ascent and descent.
//!
//! With the padding, `StaticLayout` makes the first line reach `Paint.FontMetrics.top` above
//! its baseline and the last line `bottom` below it, where `top` and `bottom` are the font's
//! bounding box at the text size
//! (https://developer.android.com/reference/android/widget/TextView#attr_android:includeFontPadding,
//! https://developer.android.com/reference/android/graphics/Paint.FontMetrics#top).
//! Android puts line spacing below lines, so its first baseline is then exactly `top` below
//! the top edge; dui's lines may share their leading above the text, so the first baseline
//! is at least `top` down and the last line at least `bottom` below its baseline.

use super::{ComputedStyle, keyword};
use crate::measure::{TextMeasurer, TextStyle};
use dui_core::source_model as sm;

/// Why the font extents are not laid out.
pub(super) const UNKNOWN_BOUNDS: &str =
    "fontExtentPadding: the measurer cannot read the bounding box of the font";

/// How far the font's bounding box reaches above and below the baseline, when the style
/// asks the first and last lines to keep room for it.
pub(super) fn of(
    style: &ComputedStyle,
    text: &TextStyle,
    measurer: &mut dyn TextMeasurer,
) -> Result<Option<(f64, f64)>, &'static str> {
    if keyword(&style.values, sm::StyleProperty::FontExtentPadding) != Some("font-extents") {
        return Ok(None);
    }
    measurer.font_bounds(text).map(Some).ok_or(UNKNOWN_BOUNDS)
}
