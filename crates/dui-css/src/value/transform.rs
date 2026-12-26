//! Transform functions, their origin and the individual transform properties.

use super::length::{css_components, length};
use dui_core::source_model as m;
use dui_core::source_model::StyleValue as V;

/// One word of a `transform-origin` position.
enum OriginPart {
    Horizontal(V),
    Vertical(V),
    Center,
    Length(V),
}

impl OriginPart {
    fn parse(part: &str) -> Option<Self> {
        match part.to_ascii_lowercase().as_str() {
            "left" => Some(Self::Horizontal(percent(0.0))),
            "right" => Some(Self::Horizontal(percent(100.0))),
            "top" => Some(Self::Vertical(percent(0.0))),
            "bottom" => Some(Self::Vertical(percent(100.0))),
            "center" => Some(Self::Center),
            _ => origin_length(part).map(Self::Length),
        }
    }

    fn on_x(&self) -> Option<V> {
        match self {
            Self::Horizontal(value) | Self::Length(value) => Some(value.clone()),
            Self::Center => Some(percent(50.0)),
            Self::Vertical(_) => None,
        }
    }

    fn on_y(&self) -> Option<V> {
        match self {
            Self::Vertical(value) | Self::Length(value) => Some(value.clone()),
            Self::Center => Some(percent(50.0)),
            Self::Horizontal(_) => None,
        }
    }
}

/// One component of a perspective origin. A vertical keyword cannot set x or vice versa.
pub(crate) fn perspective_axis(raw: &str, horizontal: bool) -> Option<V> {
    let part = OriginPart::parse(raw)?;
    if horizontal { part.on_x() } else { part.on_y() }
}

fn percent(value: f64) -> V {
    V::Length {
        value,
        unit: m::LengthUnit::Percent,
    }
}

fn origin_length(part: &str) -> Option<V> {
    length(part).or_else(|| {
        crate::evaluation::calc_length(part, &std::collections::BTreeMap::new()).map(|length| {
            V::Length {
                value: length.value,
                unit: length.unit,
            }
        })
    })
}

/// Two words in either order; a length always takes its written axis.
fn origin_pair(first: &str, second: &str) -> Option<(V, V)> {
    let first = OriginPart::parse(first)?;
    let second = OriginPart::parse(second)?;
    let swapped = matches!(first, OriginPart::Vertical(_))
        && !matches!(second, OriginPart::Length(_))
        || matches!(second, OriginPart::Horizontal(_)) && !matches!(first, OriginPart::Length(_));
    let (x, y) = if swapped {
        (&second, &first)
    } else {
        (&first, &second)
    };
    Some((x.on_x()?, y.on_y()?))
}

/// The third value is a length without a percentage.
fn is_origin_depth(part: &str) -> bool {
    let not_percent = |unit: &m::LengthUnit| *unit != m::LengthUnit::Percent;
    match origin_length(part) {
        Some(V::Length { unit, .. }) => not_percent(&unit),
        Some(V::Clamp {
            min,
            preferred,
            max,
        }) => [min, preferred, max]
            .iter()
            .all(|length| not_percent(&length.unit)),
        _ => false,
    }
}

pub fn transform_origin(raw: &str) -> Option<(V, V)> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "initial" | "unset" => return Some((percent(50.0), percent(50.0))),
        "inherit" => {
            let inherit = V::Keyword {
                value: "inherit".into(),
            };
            return Some((inherit.clone(), inherit));
        }
        _ => {}
    }
    let parts = css_components(raw.trim())?;
    match parts.as_slice() {
        [one] => match OriginPart::parse(one)? {
            OriginPart::Vertical(value) => Some((percent(50.0), value)),
            part => Some((part.on_x()?, percent(50.0))),
        },
        [first, second] => origin_pair(first, second),
        [first, second, depth] if is_origin_depth(depth) => origin_pair(first, second),
        _ => None,
    }
}

/// The depth of a `transform-origin` value: its third length, or zero when only two
/// positions are written (CSS Transforms 1 §7). `inherit` stays the keyword.
pub fn transform_origin_depth(raw: &str) -> Option<V> {
    let lower = raw.trim().to_ascii_lowercase();
    if lower == "inherit" {
        return Some(V::Keyword {
            value: "inherit".into(),
        });
    }
    transform_origin(raw)?;
    let parts = css_components(raw.trim())?;
    let zero = V::Length {
        value: 0.0,
        unit: m::LengthUnit::Px,
    };
    let [_, _, z] = parts.as_slice() else {
        return Some(zero);
    };
    let length = length(z).or_else(|| {
        crate::evaluation::calc_length(z, &std::collections::BTreeMap::new()).map(|length| {
            V::Length {
                value: length.value,
                unit: length.unit,
            }
        })
    })?;
    match length {
        V::Length { value, unit } if unit != m::LengthUnit::Percent => {
            Some(V::Length { value, unit })
        }
        _ => None,
    }
}

/// Parse the CSS Transforms 2 `translate` property into the model transform value.
pub fn translate_value(raw: &str, parse_length: impl Fn(&str) -> Option<m::Length>) -> Option<V> {
    crate::transform::translate_property(raw, parse_length)
}

/// Parse the CSS Transforms 2 `scale` property into the model transform value.
/// The grammar is `none | [ <number> | <percentage> ]{1,3}` where a percentage is the
/// same scaling as the number divided by 100, an omitted y defaults to x, and an omitted
/// z defaults to 1. `none` is not a transform at all, so it stays unresolved text here
/// for the cascade's none handling.
pub fn scale_value(raw: &str) -> Option<V> {
    crate::transform::scale_property(raw)
}

/// Parse the CSS Transforms 2 `rotate` property into the model transform value.
/// The grammar is `none | <angle> | [ x | y | z | <number>{3} ] && <angle>`.
/// `none` stays unresolved text here for the cascade's none handling.
pub fn rotate_value(raw: &str) -> Option<V> {
    crate::transform::rotate_property(raw)
}

/// Parse the CSS `transform` property: every CSS Transforms 1 and 2 transform function.
/// A list with any invalid function stays unresolved.
pub fn transform_value(raw: &str, parse_length: impl Fn(&str) -> Option<m::Length>) -> Option<V> {
    crate::transform::parse_list(raw, parse_length)
}

/// Parse the SVG `transform` presentation attribute value. SVG 2 makes the attribute a
/// presentation attribute of the CSS transform property but keeps backward-compatible
/// attribute parsing, where unitless numbers are user units for translations and degrees
/// for rotations; CSS stylesheets instead require units outside zero (SVG 2 §8.4.2).
/// `None` means the attribute is invalid: it has no effect at all.
pub fn svg_transform_attribute_value(raw: &str) -> Option<V> {
    crate::transform::parse_svg_attribute(raw)
}
