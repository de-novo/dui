//! Gradients interpolated in linear light (SVG 1.1 §12.7.4 `color-interpolation:
//! linearRGB`, which Chrome honors on gradients). The rasterizer interpolates in sRGB only,
//! so the serializer writes the stops of such a gradient again with samples taken in
//! linear light between them; between two samples sRGB interpolation stays within one
//! level of the curve.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use super::SvgWalk;

/// Samples written between two stops.
const SAMPLES: usize = 16;

/// One gradient stop as the serializer wrote it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Stop {
    offset: f64,
    /// Red, green and blue in 0..=1 sRGB, and the stop opacity.
    color: [f64; 4],
}

/// Whether an element and its children interpolate in linear light, from its own
/// `color-interpolation` or what it inherits.
pub(crate) fn inherit(attrs: &BTreeMap<String, String>, inherited: bool) -> bool {
    match attrs.get("color-interpolation").map(|value| value.trim()) {
        Some("linearRGB") => true,
        Some("sRGB" | "auto") => false,
        _ => inherited,
    }
}

/// The stop an element's attributes describe, or `None` when its color is not known here.
pub(crate) fn stop(attrs: &BTreeMap<String, String>, previous: Option<f64>) -> Option<Stop> {
    let offset = match attrs.get("offset").map(|value| value.trim()) {
        None => 0.0,
        Some(text) => match text.strip_suffix('%') {
            Some(percent) => percent.trim().parse::<f64>().ok()? / 100.0,
            None => text.parse::<f64>().ok()?,
        },
    };
    // SVG 1.1 §13.2.4: offsets are clamped and never go back.
    let offset = offset.clamp(0.0, 1.0).max(previous.unwrap_or(0.0));
    let rgba = match attrs.get("stop-color").map(|value| value.trim()) {
        None => 0x0000_00ff,
        Some(text) => crate::parse_color(text)?,
    };
    let opacity = match attrs.get("stop-opacity") {
        None => 1.0,
        Some(text) => text.trim().parse::<f64>().ok()?.clamp(0.0, 1.0),
    };
    let channel = |shift: u32| f64::from((rgba >> shift) & 0xff) / 255.0;
    Some(Stop {
        offset,
        color: [channel(24), channel(16), channel(8), channel(0) * opacity],
    })
}

/// Starts collecting the stops of a gradient drawn in linear light, returning where its
/// children begin in `out`.
pub(crate) fn begin(tag: &str, linear: bool, walk: &mut SvgWalk, out: &str) -> Option<usize> {
    if !(linear && matches!(tag, "linearGradient" | "radialGradient")) {
        return None;
    }
    walk.stops = Some(Vec::new());
    Some(out.len())
}

/// Records a stop of the gradient being collected.
pub(crate) fn record(tag: &str, attrs: &BTreeMap<String, String>, walk: &mut SvgWalk) {
    if tag != "stop" {
        return;
    }
    if let Some(stops) = walk.stops.as_mut() {
        let previous = stops
            .iter()
            .rev()
            .find_map(|stop| stop.map(|stop| stop.offset));
        stops.push(stop(attrs, previous));
    }
}

/// Writes the collected stops again in place of the gradient's children from `start`.
pub(crate) fn finish(start: Option<usize>, out: &mut String, walk: &mut SvgWalk) {
    let (Some(start), Some(stops)) = (start, walk.stops.take()) else {
        return;
    };
    let unsupported = |walk: &mut SvgWalk, reason: &str| {
        walk.issues
            .push(("vectorColorInterpolation".into(), reason.to_owned()));
    };
    match stops.into_iter().collect::<Option<Vec<_>>>() {
        Some(stops) if stops.len() >= 2 => {
            out.truncate(start);
            out.push_str(&markup(&stops));
        }
        // One stop is one color, which needs no interpolation.
        Some(stops) if stops.len() == 1 => {}
        Some(_) => unsupported(
            walk,
            "the stops of a referenced gradient are interpolated in sRGB",
        ),
        None => unsupported(walk, "a stop color is not known to the serializer"),
    }
}

/// The stops again, with samples interpolated in linear light between each pair.
pub(crate) fn markup(stops: &[Stop]) -> String {
    let mut out = String::new();
    let mut write = |offset: f64, [r, g, b, a]: [f64; 4]| {
        let byte = |value: f64| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
        let _ = write!(
            out,
            "<stop offset=\"{offset}\" stop-color=\"#{:02x}{:02x}{:02x}\" stop-opacity=\"{a}\"/>",
            byte(r),
            byte(g),
            byte(b)
        );
    };
    for pair in stops.windows(2) {
        let [from, to] = [pair[0], pair[1]];
        for sample in 0..SAMPLES {
            let t = sample as f64 / SAMPLES as f64;
            let mix = |index: usize| {
                let (a, b) = (from.color[index], to.color[index]);
                if index == 3 {
                    a + (b - a) * t
                } else {
                    encode(decode(a) + (decode(b) - decode(a)) * t)
                }
            };
            write(
                from.offset + (to.offset - from.offset) * t,
                [mix(0), mix(1), mix(2), mix(3)],
            );
        }
    }
    if let Some(last) = stops.last() {
        write(last.offset, last.color);
    }
    out
}

/// sRGB to linear light (IEC 61966-2-1).
fn decode(value: f64) -> f64 {
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

/// Linear light to sRGB.
fn encode(value: f64) -> f64 {
    if value <= 0.003_130_8 {
        value * 12.92
    } else {
        1.055 * value.powf(1.0 / 2.4) - 0.055
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attrs(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect()
    }

    #[test]
    fn the_middle_of_red_to_green_is_mixed_in_linear_light() {
        let red = stop(&attrs(&[("offset", "0"), ("stop-color", "#ff0000")]), None);
        let green = stop(
            &attrs(&[("offset", "100%"), ("stop-color", "#00ff00")]),
            Some(0.0),
        );
        let stops = [red, green].map(|stop| stop.expect("stop"));
        let written = markup(&stops);
        // Half of each channel in linear light is 188 in sRGB, not 128.
        assert!(
            written.contains("<stop offset=\"0.5\" stop-color=\"#bcbc00\" stop-opacity=\"1\"/>"),
            "{written}"
        );
        assert_eq!(written.matches("<stop").count(), SAMPLES + 1);
    }

    #[test]
    fn offsets_never_go_back_and_unknown_colors_are_not_guessed() {
        let later = stop(&attrs(&[("offset", "0.2")]), Some(0.6)).expect("stop");
        assert_eq!(later.offset, 0.6);
        assert_eq!(stop(&attrs(&[("stop-color", "teal")]), None), None);
    }

    #[test]
    fn color_interpolation_is_inherited_until_an_element_sets_it() {
        assert!(inherit(&attrs(&[]), true));
        assert!(inherit(
            &attrs(&[("color-interpolation", "linearRGB")]),
            false
        ));
        assert!(!inherit(&attrs(&[("color-interpolation", "sRGB")]), true));
    }
}
