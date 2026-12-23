//! The optical size of a font (`fontOpticalSize`): its `opsz` axis. A length sets the axis to
//! its CSS pixels, and `auto` leaves the axis to the font size. A model that has the axes of
//! the font (`fontVariationAxes`) has the optical size among them.

use crate::style::{ComputedStyle, LayoutEnvironment, value_length_px};
use dui_core::source_model::{
    FontVariationAxis, FontVariationAxisOrigin, StyleProperty, StyleValue,
};

/// The variation axes of a text of `size`, whose percentages are of the size `specified`.
pub(super) fn variation_axes(
    style: &ComputedStyle,
    env: LayoutEnvironment,
    (specified, size, zoom): (f64, f64, f64),
) -> Vec<FontVariationAxis> {
    if let Some(StyleValue::FontVariationAxes { axes }) =
        style.values.get(&StyleProperty::FontVariationAxes)
    {
        return axes.clone();
    }
    style
        .values
        .get(&StyleProperty::FontOpticalSize)
        .and_then(|value| value_length_px(value, env, specified, size))
        .map(|length| FontVariationAxis {
            tag: "opsz".to_owned(),
            value: length / zoom,
            origin: FontVariationAxisOrigin::OpticalSizing,
        })
        .into_iter()
        .collect()
}
