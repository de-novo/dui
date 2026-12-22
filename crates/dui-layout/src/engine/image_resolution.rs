//! `imageResolution`: image pixels per layout unit of a content image (UIKit `scale`, Core
//! Animation `contentsScale`). The natural size of an `img` is its pixel size divided by
//! it, as Chrome sizes an image chosen with a density descriptor (`srcset="a.png 2x"`).
//! Other replaced elements are laid out at their own size, so the value is reported there.

use crate::style::ComputedStyle;
use dui_core::source_model as sm;

pub(super) const OTHER_ELEMENT: &str = "imageResolution: only an img's natural size is scaled; this element is laid out at its own size";

/// The pixels per layout unit of `style`, 1 when it has none.
pub(super) fn of(style: &ComputedStyle) -> f64 {
    match style.values.get(&sm::StyleProperty::ImageResolution) {
        Some(sm::StyleValue::Number { value }) if value.is_finite() && *value > 0.0 => *value,
        Some(_) | None => 1.0,
    }
}

/// Report a resolution other than 1 on a replaced element that is not an `img`.
pub(super) fn check(element: &sm::Element, style: &ComputedStyle, unresolved: &mut Vec<String>) {
    if element.tag != "img" && of(style) != 1.0 {
        unresolved.push(OTHER_ELEMENT.to_owned());
    }
}
