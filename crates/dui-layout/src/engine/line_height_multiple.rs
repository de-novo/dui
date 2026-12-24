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

//!
//! `lineHeightMode: between` keeps every line at the normal height and puts what a line height
//! or a multiple adds under each line but the last, as Android `TextView` spaces its lines
//! (`setLineHeight`, `setLineSpacing`; measured with layoutlib, Android 17).

use super::style_values::keyword;
use crate::style::ComputedStyle;
use dui_core::source_model as sm;

/// Records the multiplied line height of an element whose font has the normal line height
/// `normal` (CSS pixels before zoom).
pub(super) fn record(style: &mut ComputedStyle, normal: Option<f64>) {
    let multiplied = factor(style)
        .zip(normal)
        .map(|(factor, normal)| factor * normal);
    let explicit = match style.values.get(&sm::StyleProperty::LineHeight) {
        Some(sm::StyleValue::Length {
            value,
            unit: sm::LengthUnit::Px,
        }) => Some(*value),
        Some(_) | None => None,
    };
    let lines = is_between(style);
    style.font_state.between_lines = explicit
        .or(multiplied)
        .zip(normal)
        .filter(|_| lines)
        .map_or(0.0, |(height, normal)| height - normal);
    style.font_state.between_share = factor(style)
        .filter(|_| lines)
        .map_or(0.0, |factor| factor - 1.0);
    style.font_state.multiplied_line_height = multiplied.filter(|_| !lines);
}

/// What stands between the lines of a block, in whole pixels of the screen.
pub(super) struct Between {
    pub(super) lines: f64,
    /// More under the first line: the padding of the font over it is multiplied too.
    pub(super) under_first: f64,
}

pub(super) fn between(style: &ComputedStyle, padding: f64, (zoom, device): (f64, f64)) -> Between {
    let device = if device.is_finite() && device > 0.0 {
        device
    } else {
        1.0
    };
    let whole = |length: f64| (length * device).round() / device;
    let raw = style.font_state.between_lines * zoom;
    let lines = whole(raw);
    Between {
        lines,
        under_first: whole(raw + style.font_state.between_share * padding) - lines,
    }
}

/// Whether the lines keep their normal height and the rest stands between them.
pub(super) fn is_between(style: &ComputedStyle) -> bool {
    keyword(&style.values, sm::StyleProperty::LineHeightMode) == Some("between")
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
