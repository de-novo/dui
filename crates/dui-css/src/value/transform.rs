//! Transform functions, their origin and the individual transform properties.

use super::length::{css_components, length};
use dui_core::source_model as m;
use dui_core::source_model::StyleValue as V;

pub fn transform_origin(raw: &str) -> Option<(V, V)> {
    let percent50 = || V::Length {
        value: 50.0,
        unit: m::LengthUnit::Percent,
    };
    let css_wide = match raw.trim().to_ascii_lowercase().as_str() {
        "initial" | "unset" => Some(Some(percent50())),
        "inherit" => Some(None),
        _ => None,
    };
    if let Some(initial) = css_wide {
        let value = initial.unwrap_or(V::Keyword {
            value: "inherit".into(),
        });
        return Some((value.clone(), value));
    }

    enum Part {
        Horizontal(V),
        Vertical(V),
        Center,
        Length(V),
    }

    let percent = |value: f64| V::Length {
        value,
        unit: m::LengthUnit::Percent,
    };
    let center = || percent(50.0);
    let length_component = |part: &str| {
        length(part).or_else(|| {
            crate::evaluation::calc_length(part, &std::collections::BTreeMap::new()).map(|length| {
                V::Length {
                    value: length.value,
                    unit: length.unit,
                }
            })
        })
    };
    let classify = |part: &str| -> Option<Part> {
        match part.to_ascii_lowercase().as_str() {
            "left" => Some(Part::Horizontal(percent(0.0))),
            "right" => Some(Part::Horizontal(percent(100.0))),
            "top" => Some(Part::Vertical(percent(0.0))),
            "bottom" => Some(Part::Vertical(percent(100.0))),
            "center" => Some(Part::Center),
            _ => length_component(part).map(Part::Length),
        }
    };
    let axis_value = |part: &Part, horizontal: bool| -> Option<V> {
        match part {
            Part::Horizontal(value) if horizontal => Some(value.clone()),
            Part::Vertical(value) if !horizontal => Some(value.clone()),
            Part::Center => Some(center()),
            Part::Length(value) => Some(value.clone()),
            _ => None,
        }
    };
    let horizontal_only = |part: &Part| matches!(part, Part::Horizontal(_));
    let vertical_only = |part: &Part| matches!(part, Part::Vertical(_));
    let xy = |first: &str, second: &str| -> Option<(V, V)> {
        let first = classify(first)?;
        let second = classify(second)?;
        if horizontal_only(&first) || horizontal_only(&second) {
            if horizontal_only(&first) && horizontal_only(&second) {
                return None;
            }
            let (horizontal, other, horizontal_first) = if horizontal_only(&first) {
                (&first, &second, true)
            } else {
                (&second, &first, false)
            };
            if horizontal_only(other) || (!horizontal_first && matches!(other, Part::Length(_))) {
                return None;
            }
            return Some((axis_value(horizontal, true)?, axis_value(other, false)?));
        }
        if vertical_only(&first) || vertical_only(&second) {
            if vertical_only(&first) && vertical_only(&second) {
                return None;
            }
            let (vertical, other, vertical_first) = if vertical_only(&first) {
                (&first, &second, true)
            } else {
                (&second, &first, false)
            };
            if vertical_only(other) || (vertical_first && matches!(other, Part::Length(_))) {
                return None;
            }
            return Some((axis_value(other, true)?, axis_value(vertical, false)?));
        }
        Some((axis_value(&first, true)?, axis_value(&second, false)?))
    };
    let z_length = |part: &str| {
        let not_percent = |length: &m::Length| length.unit != m::LengthUnit::Percent;
        match length_component(part)? {
            V::Length { value, unit } => not_percent(&m::Length { value, unit }).then_some(()),
            V::Clamp {
                min,
                preferred,
                max,
            } => (not_percent(&min) && not_percent(&preferred) && not_percent(&max)).then_some(()),
            _ => None,
        }
    };

    let parts = css_components(raw.trim())?;
    match parts.as_slice() {
        [one] => {
            let one = classify(one)?;
            match one {
                Part::Vertical(value) => Some((center(), value)),
                part => Some((axis_value(&part, true)?, center())),
            }
        }
        [first, second] => xy(first, second),
        [first, second, z] => {
            z_length(z)?;
            xy(first, second)
        }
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
