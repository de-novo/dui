//! CSS Images 4 gradient notation (<https://www.w3.org/TR/css-images-4/#gradients>) into
//! the platform-neutral gradient paints. Notation this module cannot read stays
//! unresolved upstream; no stop, angle or colour space is guessed.
use crate::fill::{center_position, parse_position, split_top, words};
use crate::length_sum::{has_percentage, length, length_from_zero};
use crate::value::color;
use dui_core::source_model::{self as m, StyleValue as V};

#[derive(Clone, Copy, Eq, PartialEq)]
enum Shape {
    Linear,
    Radial,
    Conic,
}

/// One gradient function, or `None` when `raw` is not a gradient this module can read.
pub(crate) fn parse(raw: &str) -> Option<m::FillPaint> {
    let (name, rest) = raw.split_once('(')?;
    let inner = rest.strip_suffix(')')?;
    let name = name.trim().to_ascii_lowercase();
    let (repeating, name) = match name.strip_prefix("repeating-") {
        Some(name) => (true, name),
        None => (false, name.as_str()),
    };
    let shape = match name {
        "linear-gradient" => Shape::Linear,
        "radial-gradient" => Shape::Radial,
        "conic-gradient" => Shape::Conic,
        _ => return None,
    };
    let parts = split_top(inner, ',')?;
    let (first, rest) = parts.split_first()?;
    // The first argument is either the geometry prelude or the first colour stop.
    let (prelude, stop_parts) = if parse_stop(first, shape).is_some() {
        (Vec::new(), parts.as_slice())
    } else {
        let prelude = words(first)
            .into_iter()
            .map(|word| word.to_ascii_lowercase())
            .collect::<Vec<_>>();
        if prelude.is_empty() {
            return None;
        }
        (prelude, rest)
    };
    let (geometry, interpolation) = split_interpolation(&prelude)?;
    let (stops, modern) = parse_stops(stop_parts, shape)?;
    // CSS Color 4 §12.1: colours in non-legacy syntax interpolate in Oklab unless the
    // gradient names a space.
    let interpolation = interpolation.or(modern.then_some(m::FillInterpolation {
        space: m::FillColorSpace::Oklab,
        hue: None,
    }));
    match shape {
        Shape::Linear => {
            let (angle, corner) = line_direction(&geometry)?;
            Some(m::FillPaint::LinearGradient {
                angle,
                corner,
                stops,
                repeating,
                interpolation,
            })
        }
        Shape::Radial => {
            let (ending, center) = split_center(&geometry)?;
            let (shape, extent, radius) = radial_ending(ending)?;
            Some(m::FillPaint::RadialGradient {
                shape,
                extent,
                radius,
                center,
                stops,
                repeating,
                interpolation,
            })
        }
        Shape::Conic => {
            let (from, center) = split_center(&geometry)?;
            let from_angle = match from {
                [] => 0.0,
                [keyword, value] if keyword == "from" => angle(value)?,
                _ => return None,
            };
            Some(m::FillPaint::ConicGradient {
                from_angle,
                center,
                stops,
                repeating,
                interpolation,
            })
        }
    }
}

/// `<angle>` in degrees. A unitless zero is accepted, as gradients do.
pub(crate) fn angle(raw: &str) -> Option<f64> {
    let raw = raw.trim().to_ascii_lowercase();
    let degrees = if let Some(value) = raw.strip_suffix("deg") {
        value.parse::<f64>().ok()?
    } else if let Some(value) = raw.strip_suffix("grad") {
        value.parse::<f64>().ok()? * 0.9
    } else if let Some(value) = raw.strip_suffix("rad") {
        value.parse::<f64>().ok()?.to_degrees()
    } else if let Some(value) = raw.strip_suffix("turn") {
        value.parse::<f64>().ok()? * 360.0
    } else if raw.parse::<f64>().ok()? == 0.0 {
        0.0
    } else {
        return None;
    };
    degrees.is_finite().then_some(degrees)
}

fn split_interpolation(prelude: &[String]) -> Option<(Vec<String>, Option<m::FillInterpolation>)> {
    use m::{FillColorSpace as S, FillHueDirection as H};
    let Some(start) = prelude.iter().position(|word| word == "in") else {
        return Some((prelude.to_vec(), None));
    };
    let space = match prelude.get(start + 1)?.as_str() {
        "srgb" => S::Srgb,
        // Every linear-light space blends to the same colours.
        "srgb-linear" | "display-p3-linear" | "xyz" | "xyz-d50" | "xyz-d65" => S::SrgbLinear,
        "display-p3" => S::DisplayP3,
        "a98-rgb" => S::A98Rgb,
        "prophoto-rgb" => S::ProphotoRgb,
        "rec2020" => S::Rec2020,
        "lab" => S::Lab,
        "oklab" => S::Oklab,
        "lch" => S::Lch,
        "oklch" => S::Oklch,
        "hsl" => S::Hsl,
        "hwb" => S::Hwb,
        _ => return None,
    };
    let mut end = start + 2;
    let mut hue = None;
    if prelude.get(end + 1).is_some_and(|word| word == "hue") {
        if !matches!(space, S::Lch | S::Oklch | S::Hsl | S::Hwb) {
            return None;
        }
        hue = Some(match prelude[end].as_str() {
            "shorter" => H::Shorter,
            "longer" => H::Longer,
            "increasing" => H::Increasing,
            "decreasing" => H::Decreasing,
            _ => return None,
        });
        end += 2;
    }
    let mut geometry = prelude[..start].to_vec();
    geometry.extend_from_slice(&prelude[end..]);
    Some((geometry, Some(m::FillInterpolation { space, hue })))
}

fn line_direction(geometry: &[String]) -> Option<(f64, Option<m::FillCorner>)> {
    use m::FillCorner as C;
    match geometry {
        [] => Some((180.0, None)),
        [value] => Some((angle(value)?, None)),
        [to, side] if to == "to" => Some((
            match side.as_str() {
                "top" => 0.0,
                "right" => 90.0,
                "bottom" => 180.0,
                "left" => 270.0,
                _ => return None,
            },
            None,
        )),
        [to, first, second] if to == "to" => {
            let (angle, corner) = match (first.as_str(), second.as_str()) {
                ("top", "right") | ("right", "top") => (45.0, C::TopRight),
                ("bottom", "right") | ("right", "bottom") => (135.0, C::BottomRight),
                ("bottom", "left") | ("left", "bottom") => (225.0, C::BottomLeft),
                ("top", "left") | ("left", "top") => (315.0, C::TopLeft),
                _ => return None,
            };
            Some((angle, Some(corner)))
        }
        _ => None,
    }
}

fn split_center(geometry: &[String]) -> Option<(&[String], m::FillPosition)> {
    match geometry.iter().position(|word| word == "at") {
        Some(at) => Some((
            &geometry[..at],
            parse_position(&geometry[at + 1..].join(" "))?,
        )),
        None => Some((geometry, center_position())),
    }
}

fn radial_ending(
    ending: &[String],
) -> Option<(
    m::FillRadialShape,
    m::FillRadialExtent,
    Option<m::FillRadius>,
)> {
    use m::{FillRadialExtent as E, FillRadialShape as R};
    let mut shape = None;
    let mut extent = None;
    let mut radii = Vec::new();
    for word in ending {
        match word.as_str() {
            "circle" if shape.is_none() => shape = Some(R::Circle),
            "ellipse" if shape.is_none() => shape = Some(R::Ellipse),
            "closest-side" if extent.is_none() => extent = Some(E::ClosestSide),
            "farthest-side" if extent.is_none() => extent = Some(E::FarthestSide),
            "closest-corner" if extent.is_none() => extent = Some(E::ClosestCorner),
            "farthest-corner" if extent.is_none() => extent = Some(E::FarthestCorner),
            _ => {
                let radius = length_from_zero(word)?;
                // Chrome drops a gradient whose radius adds a percentage to a length.
                if has_percentage(&radius) && radius.single().is_none() {
                    return None;
                }
                radii.push(radius);
            }
        }
    }
    if extent.is_some() && !radii.is_empty() {
        return None;
    }
    let (shape, radius) = match (radii.as_slice(), shape) {
        ([], shape) => (shape.unwrap_or(R::Ellipse), None),
        // One length is a circle's radius; a percentage has no single axis to refer to.
        ([radius], None | Some(R::Circle)) if !has_percentage(radius) => (
            R::Circle,
            Some(m::FillRadius {
                x: radius.clone(),
                y: radius.clone(),
            }),
        ),
        ([x, y], None | Some(R::Ellipse)) => (
            R::Ellipse,
            Some(m::FillRadius {
                x: x.clone(),
                y: y.clone(),
            }),
        ),
        _ => return None,
    };
    Some((shape, extent.unwrap_or(E::FarthestCorner), radius))
}

fn stop_position(raw: &str, shape: Shape) -> Option<m::LengthSum> {
    if shape == Shape::Conic {
        if let Some(degrees) = angle(raw) {
            return Some(m::LengthSum::Length(m::Length {
                value: degrees / 3.6,
                unit: m::LengthUnit::Percent,
            }));
        }
        let is_percent = |term: &m::Length| term.unit == m::LengthUnit::Percent;
        return length(raw).filter(|length| length.terms().iter().all(is_percent));
    }
    length(raw)
}

fn parse_stops(parts: &[&str], shape: Shape) -> Option<(Vec<m::FillColorStop>, bool)> {
    let mut stops: Vec<m::FillColorStop> = Vec::new();
    let mut modern = false;
    let mut hint = None;
    for (index, part) in parts.iter().enumerate() {
        let part = part.trim();
        if let Some(position) = stop_position(part, shape) {
            // A hint sits between two colour stops.
            if hint.is_some() || stops.is_empty() || index + 1 == parts.len() {
                return None;
            }
            hint = Some(position);
            continue;
        }
        let (stop, is_modern) = parse_stop(part, shape)?;
        if let (Some(position), Some(previous)) = (hint.take(), stops.last_mut()) {
            previous.hint = Some(position);
        }
        modern |= is_modern;
        stops.push(stop);
    }
    (stops.len() >= 2).then_some((stops, modern))
}

// `<color> && <length-percentage>{1,2}`, in either order. The flag reports a colour
// written outside the legacy sRGB notations.
fn parse_stop(raw: &str, shape: Shape) -> Option<(m::FillColorStop, bool)> {
    let words = words(raw);
    let (color_word, positions) = match words.split_first() {
        Some((first, rest)) if color(first).is_some() => (first, rest),
        _ => words.split_last()?,
    };
    let V::Color { value, .. } = color(color_word)? else {
        return None;
    };
    if positions.len() > 2 {
        return None;
    }
    let positions = positions
        .iter()
        .map(|position| stop_position(position, shape))
        .collect::<Option<Vec<_>>>()?;
    let lower = color_word.to_ascii_lowercase();
    let modern = ["lab(", "lch(", "oklab(", "oklch(", "color("]
        .iter()
        .chain(["color-mix("].iter())
        .any(|prefix| lower.starts_with(prefix));
    let mut positions = positions.into_iter();
    Some((
        m::FillColorStop {
            color: value,
            start: positions.next(),
            end: positions.next(),
            hint: None,
        },
        modern,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn read(raw: &str) -> serde_json::Value {
        serde_json::to_value(parse(raw).unwrap_or_else(|| panic!("unread: {raw}"))).expect("json")
    }

    #[test]
    fn line_directions_and_angle_units() {
        for (raw, angle) in [
            ("red, blue", 180),
            ("to top, red, blue", 0),
            ("to left, red, blue", 270),
            ("0.25turn, red, blue", 90),
            ("50grad, red, blue", 45),
            ("0, red, blue", 0),
            ("-90DEG, red, blue", -90),
        ] {
            assert_eq!(
                read(&format!("linear-gradient({raw})")),
                json!({"kind":"linearGradient","angle":angle,
                    "stops":[{"color":"#ff0000"},{"color":"#0000ff"}]}),
                "{raw}"
            );
        }
        assert_eq!(
            read("Linear-Gradient(to right bottom, red, blue)"),
            json!({"kind":"linearGradient","angle":135,"corner":"bottomRight",
                "stops":[{"color":"#ff0000"},{"color":"#0000ff"}]})
        );
    }

    #[test]
    fn interpolation_is_explicit_or_follows_the_color_notation() {
        assert_eq!(
            read("linear-gradient(to right in oklab, red, blue)")["interpolation"],
            json!({"space":"oklab"})
        );
        assert_eq!(
            read("linear-gradient(in hsl longer hue 45deg, red, blue)"),
            json!({"kind":"linearGradient","angle":45,
                "stops":[{"color":"#ff0000"},{"color":"#0000ff"}],
                "interpolation":{"space":"hsl","hue":"longer"}})
        );
        assert_eq!(
            read("linear-gradient(oklch(50% .1 20), blue)")["interpolation"],
            json!({"space":"oklab"})
        );
        assert_eq!(
            read("linear-gradient(in srgb, oklch(50% .1 20), blue)")["interpolation"],
            json!({"space":"srgb"})
        );
    }

    #[test]
    fn stops_keep_ranges_hints_and_either_order() {
        assert_eq!(
            read("repeating-linear-gradient(rgb(0 0 0 / 50%) 0 4px, 10px, 25% #fff)"),
            json!({"kind":"linearGradient","angle":180,"repeating":true,"stops":[
                {"color":"#00000080","start":{"value":0,"unit":"px"},
                    "end":{"value":4,"unit":"px"},"hint":{"value":10,"unit":"px"}},
                {"color":"#ffffff","start":{"value":25,"unit":"percent"}}]})
        );
    }

    #[test]
    fn radial_sizes_and_conic_angles() {
        let center = json!({"x":{"alignment":0.5},"y":{"alignment":0.5}});
        let stops = json!([{"color":"#ff0000"},{"color":"#0000ff"}]);
        assert_eq!(
            read("radial-gradient(40px at left 10px top 20%, red, blue)"),
            json!({"kind":"radialGradient","shape":"circle","extent":"farthestCorner",
                "radius":{"x":{"value":40,"unit":"px"},"y":{"value":40,"unit":"px"}},
                "center":{"x":{"alignment":0,"offset":{"value":10,"unit":"px"}},
                    "y":{"alignment":0.2}},"stops":stops})
        );
        assert_eq!(
            read("radial-gradient(closest-side circle, red, blue)"),
            json!({"kind":"radialGradient","shape":"circle","extent":"closestSide",
                "center":center,"stops":stops})
        );
        assert_eq!(
            read("radial-gradient(ellipse 50% 10px, red, blue)")["radius"],
            json!({"x":{"value":50,"unit":"percent"},"y":{"value":10,"unit":"px"}})
        );
        assert_eq!(
            read("radial-gradient(calc(1em + 2px) 10px, red calc(50% - 4px), blue)")["stops"][0]["start"],
            json!({"sum":[{"value":50,"unit":"percent"},{"value":-4,"unit":"px"}]})
        );
        assert_eq!(
            read("conic-gradient(from .5turn at 0 0, red 0 90deg, blue 0)"),
            json!({"kind":"conicGradient","fromAngle":180,
                "center":{"x":{"alignment":0,"offset":{"value":0,"unit":"px"}},
                    "y":{"alignment":0,"offset":{"value":0,"unit":"px"}}},
                "stops":[{"color":"#ff0000","start":{"value":0,"unit":"percent"},
                    "end":{"value":25,"unit":"percent"}},
                    {"color":"#0000ff","start":{"value":0,"unit":"percent"}}]})
        );
    }

    #[test]
    fn unreadable_notation_stays_unresolved() {
        for raw in [
            "linear-gradient(red)",
            "linear-gradient(to middle, red, blue)",
            "linear-gradient(10px, red, blue)",
            "linear-gradient(red, 10px, 20px, blue)",
            "linear-gradient(red, blue, 10px)",
            "linear-gradient(in srgb longer hue, red, blue)",
            "linear-gradient(in unknown, red, blue)",
            "linear-gradient(var(--a), red, blue)",
            "linear-gradient(currentcolor, blue)",
            "radial-gradient(circle 10px 20px, red, blue)",
            "radial-gradient(circle 10%, red, blue)",
            "radial-gradient(closest-side 10px, red, blue)",
            "conic-gradient(red 10px, blue)",
            "-webkit-linear-gradient(top, red, blue)",
        ] {
            assert_eq!(parse(raw), None, "{raw}");
        }
    }
}
