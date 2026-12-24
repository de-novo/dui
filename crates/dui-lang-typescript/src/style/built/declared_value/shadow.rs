//! Owns typing the parts of a single `box-shadow` layer.

use super::Declared;
use crate::style::{P, V, color, spacing_value};
use dui_core::source_model as m;

/// Read a single local layer back from the canonical keyword. Splitting the authored text on
/// whitespace drops every layer once a color function or a comma appears, and it would accept
/// `rem` / `currentcolor` that the model keeps unresolved. A multi-layer list stays on
/// `boxShadow` alone.
pub(super) fn part(declared: &Declared<'_>) -> Option<V> {
    let V::Keyword { value } = dui_css::cascade::typed_value("box-shadow", declared.raw) else {
        return None;
    };
    if value.contains(',') {
        return None;
    }
    let parts: Vec<_> = value
        .split_ascii_whitespace()
        .filter(|token| *token != "inset")
        .collect();
    let (ink, lengths) = parts.split_last()?;
    let ink = color(ink)?;
    let (x, y, blur, spread) = match lengths {
        [x, y] => (*x, *y, "0", "0"),
        [x, y, blur] => (*x, *y, *blur, "0"),
        [x, y, blur, spread] => (*x, *y, *blur, *spread),
        _ => return None,
    };
    let offset = |raw| {
        spacing_value("margin", raw)
            .filter(|v| matches!(v, V::Length { unit, .. } if *unit != m::LengthUnit::Percent))
    };
    let (x, y, blur, spread) = (offset(x)?, offset(y)?, offset(blur)?, offset(spread)?);
    if matches!(blur, V::Length { value, .. } if value < 0.) {
        return None;
    }
    match declared.property {
        P::ShadowX => Some(x),
        P::ShadowY => Some(y),
        P::ShadowBlur => Some(blur),
        P::ShadowSpread => Some(spread),
        P::ShadowColor => Some(ink),
        _ => None,
    }
}
