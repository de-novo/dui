//! `lineHeightMultiple`: a line height that is a multiple of the font's own normal line
//! height. `NSParagraphStyle.lineHeightMultiple` (developer.apple.com/documentation/uikit/
//! nsparagraphstyle/lineheightmultiple): "The framework multiplies the natural line height of
//! the receiver by this factor (if positive), and constrains the resulting value by the
//! minimum and maximum line height."
//!
//! It applies where `lineHeight` is `normal`: an explicit `lineHeight` already fixes the
//! height. The computed `lineHeight` stays `normal`, so each descendant multiplies the normal
//! line height of its own font. `minLineBoxHeight` and `maxLineBoxHeight` bound the result
//! like any other line height.

use crate::style::ComputedStyle;
use dui_core::source_model as sm;

/// Records the multiplied line height of an element whose font has the normal line height
/// `normal` (CSS pixels before zoom).
pub(super) fn record(style: &mut ComputedStyle, normal: Option<f64>) {
    style.font_state.multiplied_line_height = factor(style)
        .zip(normal)
        .map(|(factor, normal)| factor * normal);
}

/// The used line height that `lineHeightMultiple` gives, at `zoom`.
pub(super) fn used(style: &ComputedStyle, zoom: f64) -> Option<f64> {
    factor(style)?;
    style
        .font_state
        .multiplied_line_height
        .map(|height| height * zoom)
}

/// The factor, when `lineHeight` is `normal` and the factor is a positive number.
fn factor(style: &ComputedStyle) -> Option<f64> {
    let normal = match style.values.get(&sm::StyleProperty::LineHeight) {
        None => true,
        Some(sm::StyleValue::Keyword { value }) => value == "normal",
        Some(_) => false,
    };
    match style.values.get(&sm::StyleProperty::LineHeightMultiple) {
        Some(sm::StyleValue::Number { value }) if normal && *value > 0.0 => Some(*value),
        _ => None,
    }
}
