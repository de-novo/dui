//! Colours of every CSS colour syntax, converted to hex or kept as typed colours.

use super::named_color::named_color_hex;
use dui_core::source_model::StyleValue as V;
use std::collections::BTreeMap;

pub fn with_alpha(value: &str, fraction: f64) -> Option<V> {
    if !(0.0..=1.0).contains(&fraction) {
        return None;
    }
    let alpha = match value.len() {
        7 => 255,
        9 => u8::from_str_radix(&value[7..], 16).ok()?,
        _ => return None,
    };
    Some(V::Color {
        value: format!(
            "{}{:02x}",
            &value[..7],
            (f64::from(alpha) * fraction).round() as u8
        ),
        css: None,
    })
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum ColorSpace {
    Srgb,
    Oklab,
    Oklch,
}

#[derive(Clone, Copy)]
struct AbsoluteColor {
    space: ColorSpace,
    pub(super) first: f64,
    second: f64,
    third: f64,
    alpha: f64,
}

impl AbsoluteColor {
    fn srgb(red: f64, green: f64, blue: f64, alpha: f64) -> Self {
        Self {
            space: ColorSpace::Srgb,
            first: red,
            second: green,
            third: blue,
            alpha,
        }
    }

    fn oklab(lightness: f64, a: f64, b: f64, alpha: f64) -> Self {
        Self {
            space: ColorSpace::Oklab,
            first: lightness,
            second: a,
            third: b,
            alpha,
        }
    }

    fn oklch(lightness: f64, chroma: f64, hue: f64, alpha: f64) -> Self {
        Self {
            space: ColorSpace::Oklch,
            first: lightness,
            second: chroma,
            third: hue,
            alpha,
        }
    }

    fn to_oklab(self) -> (f64, f64, f64, f64) {
        match self.space {
            ColorSpace::Oklab => (self.first, self.second, self.third, self.alpha),
            ColorSpace::Oklch => {
                let hue = self.third.to_radians();
                (
                    self.first,
                    self.second * hue.cos(),
                    self.second * hue.sin(),
                    self.alpha,
                )
            }
            ColorSpace::Srgb => {
                let red = srgb_linear(self.first);
                let green = srgb_linear(self.second);
                let blue = srgb_linear(self.third);
                let l = 0.4122214708 * red + 0.5363325363 * green + 0.0514459929 * blue;
                let m = 0.2119034982 * red + 0.6806995451 * green + 0.1073969566 * blue;
                let s = 0.0883024619 * red + 0.2817188376 * green + 0.6299787005 * blue;
                let l = l.cbrt();
                let m = m.cbrt();
                let s = s.cbrt();
                (
                    0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
                    1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
                    0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
                    self.alpha,
                )
            }
        }
    }

    fn to_oklch(self) -> (f64, f64, f64, f64) {
        let (lightness, a, b, alpha) = self.to_oklab();
        let chroma = (a * a + b * b).sqrt();
        let hue = if chroma == 0.0 {
            0.0
        } else {
            b.atan2(a).to_degrees().rem_euclid(360.0)
        };
        (lightness, chroma, hue, alpha)
    }

    fn to_srgb(self) -> (f64, f64, f64, f64) {
        if self.space == ColorSpace::Srgb {
            return (self.first, self.second, self.third, self.alpha);
        }
        let (lightness, a, b, alpha) = self.to_oklab();
        let l = (lightness + 0.3963377774 * a + 0.2158037573 * b).powi(3);
        let m = (lightness - 0.1055613458 * a - 0.0638541729 * b).powi(3);
        let s = (lightness - 0.0894841775 * a - 1.291485548 * b).powi(3);
        let linear = [
            4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
            -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
            -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s,
        ];
        (
            srgb_encode(linear[0]),
            srgb_encode(linear[1]),
            srgb_encode(linear[2]),
            alpha,
        )
    }
}

fn srgb_linear(value: f64) -> f64 {
    let sign = value.signum();
    let abs = value.abs();
    sign * if abs <= 0.04045 {
        abs / 12.92
    } else {
        ((abs + 0.055) / 1.055).powf(2.4)
    }
}

fn srgb_encode(value: f64) -> f64 {
    let sign = value.signum();
    let abs = value.abs();
    sign * if abs <= 0.0031308 {
        12.92 * abs
    } else {
        1.055 * abs.powf(1.0 / 2.4) - 0.055
    }
}

fn rgb_channel(raw: &str) -> Option<f64> {
    let raw = raw.trim();
    if let Some(percent) = raw.strip_suffix('%') {
        Some(percent.parse::<f64>().ok()? / 100.0)
    } else {
        Some(raw.parse::<f64>().ok()? / 255.0)
    }
}

/// The number of one component. A missing component, `none`, is drawn as zero (CSS Color 4 §4.4,
/// https://www.w3.org/TR/css-color-4/#missing).
fn component(raw: &str) -> Option<f64> {
    if raw.eq_ignore_ascii_case("none") {
        Some(0.0)
    } else {
        raw.parse().ok()
    }
}

fn alpha_channel(raw: &str) -> Option<f64> {
    let raw = raw.trim();
    if let Some(percent) = raw.strip_suffix('%') {
        Some(percent.parse::<f64>().ok()? / 100.0)
    } else {
        component(raw)
    }
}

fn split_color_args(raw: &str) -> Option<Vec<&str>> {
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (index, c) in raw.char_indices() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                out.push(raw[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
    }
    out.push(raw[start..].trim());
    if out.iter().any(|part| part.is_empty()) {
        None
    } else {
        Some(out)
    }
}

fn rgb_color(s: &str) -> Option<AbsoluteColor> {
    let lower = s.to_ascii_lowercase();
    let name_end = lower.find('(')?;
    if !matches!(&lower[..name_end], "rgb" | "rgba") || !s.ends_with(')') {
        return None;
    }
    let inner = &s[name_end + 1..s.len() - 1];
    let parts: Vec<&str> = if inner.contains(',') {
        inner.split(',').map(str::trim).collect()
    } else {
        let (color, alpha) = inner.split_once('/').unwrap_or((inner, ""));
        let mut parts: Vec<&str> = color.split_ascii_whitespace().collect();
        if !alpha.trim().is_empty() {
            parts.push(alpha.trim());
        }
        parts
    };
    if !(3..=4).contains(&parts.len()) || parts.iter().any(|part| part.is_empty()) {
        return None;
    }
    let alpha = if parts.len() == 4 {
        alpha_channel(parts[3])?
    } else {
        1.0
    };
    if !(0.0..=1.0).contains(&alpha) {
        return None;
    }
    let channels = [
        rgb_channel(parts[0])?,
        rgb_channel(parts[1])?,
        rgb_channel(parts[2])?,
    ];
    if channels
        .iter()
        .any(|v| !v.is_finite() || *v < 0.0 || *v > 1.0)
    {
        return None;
    }
    Some(AbsoluteColor::srgb(
        channels[0],
        channels[1],
        channels[2],
        alpha,
    ))
}

fn hex_color(s: &str) -> Option<AbsoluteColor> {
    let h = s.strip_prefix('#')?;
    if !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let hex = match h.len() {
        3 | 4 => h.chars().flat_map(|c| [c, c]).collect::<String>(),
        6 | 8 => h.to_owned(),
        _ => return None,
    };
    let channel = |range: std::ops::Range<usize>| u8::from_str_radix(&hex[range], 16).ok();
    let alpha = if hex.len() == 8 {
        channel(6..8)? as f64 / 255.0
    } else {
        1.0
    };
    Some(AbsoluteColor::srgb(
        channel(0..2)? as f64 / 255.0,
        channel(2..4)? as f64 / 255.0,
        channel(4..6)? as f64 / 255.0,
        alpha,
    ))
}

fn split_function_alpha(inner: &str) -> Option<(&str, f64)> {
    let mut parts = inner.split('/');
    let color = parts.next()?.trim();
    let alpha = match parts.next().map(str::trim) {
        None => 1.0,
        Some(raw) => alpha_channel(raw)?,
    };
    if parts.next().is_some() || !(0.0..=1.0).contains(&alpha) {
        return None;
    }
    Some((color, alpha))
}

fn parse_lightness(raw: &str) -> Option<f64> {
    if let Some(percent) = raw.strip_suffix('%') {
        Some(percent.parse::<f64>().ok()? / 100.0)
    } else {
        component(raw)
    }
}

fn parse_hue(raw: &str) -> Option<f64> {
    let raw = raw.trim();
    if let Some(value) = raw.strip_suffix("deg") {
        value.parse::<f64>().ok()
    } else if let Some(value) = raw.strip_suffix("turn") {
        Some(value.parse::<f64>().ok()? * 360.0)
    } else if let Some(value) = raw.strip_suffix("rad") {
        Some(value.parse::<f64>().ok()?.to_degrees())
    } else {
        component(raw)
    }
}

fn oklab_color(s: &str) -> Option<AbsoluteColor> {
    let inner = s.strip_prefix("oklab(")?.strip_suffix(')')?;
    let (color, alpha) = split_function_alpha(inner)?;
    let parts: Vec<&str> = color.split_ascii_whitespace().collect();
    if parts.len() != 3 {
        return None;
    }
    let lightness = parse_lightness(parts[0])?;
    let a = component(parts[1])?;
    let b = component(parts[2])?;
    if ![lightness, a, b].iter().all(|v| v.is_finite()) {
        return None;
    }
    Some(AbsoluteColor::oklab(lightness, a, b, alpha))
}

fn oklch_color(s: &str) -> Option<AbsoluteColor> {
    let inner = s.strip_prefix("oklch(")?.strip_suffix(')')?;
    let (color, alpha) = split_function_alpha(inner)?;
    let parts: Vec<&str> = color.split_ascii_whitespace().collect();
    if parts.len() != 3 {
        return None;
    }
    let lightness = parse_lightness(parts[0])?;
    let chroma = component(parts[1])?;
    let hue = parse_hue(parts[2])?;
    if ![lightness, chroma, hue].iter().all(|v| v.is_finite()) {
        return None;
    }
    Some(AbsoluteColor::oklch(lightness, chroma, hue, alpha))
}

// CIE Lab and LCH (CSS Color 4 §8, https://www.w3.org/TR/css-color-4/#lab-colors).
// Lightness is a percentage or a number in [0, 100], clamped at parsed-value time.
// For `a`/`b`, 100% is 125; for LCH chroma, 100% is 150 and negative chroma clamps to 0.
fn lab_lightness(raw: &str) -> Option<f64> {
    let value = match raw.strip_suffix('%') {
        Some(percent) => percent.parse::<f64>().ok()?,
        None => component(raw)?,
    };
    Some(value.clamp(0.0, 100.0))
}

fn lab_component(raw: &str, percent_reference: f64) -> Option<f64> {
    match raw.strip_suffix('%') {
        Some(percent) => Some(percent.parse::<f64>().ok()? / 100.0 * percent_reference),
        None => component(raw),
    }
}

// Lab (D50) -> XYZ D50 -> Bradford chromatic adaptation to D65 -> linear sRGB, using the
// constants of CSS Color 4 §18 (https://www.w3.org/TR/css-color-4/#color-conversion-code).
// Channels stay unclamped so mixes and gamut checks see the exact coordinates.
fn lab_to_srgb(lightness: f64, a: f64, b: f64, alpha: f64) -> AbsoluteColor {
    const KAPPA: f64 = 24389.0 / 27.0;
    const EPSILON: f64 = 216.0 / 24389.0;
    const D50: [f64; 3] = [0.3457 / 0.3585, 1.0, (1.0 - 0.3457 - 0.3585) / 0.3585];
    const D50_TO_D65: [[f64; 3]; 3] = [
        [0.955473421488075, -0.02309845494876471, 0.06325924320057072],
        [
            -0.0283697093338637,
            1.0099953980813041,
            0.021041441191917323,
        ],
        [
            0.012314014864481998,
            -0.020507649298898964,
            1.330365926242124,
        ],
    ];
    const XYZ_D65_TO_LINEAR_SRGB: [[f64; 3]; 3] = [
        [3.2409699419045226, -1.537383177570094, -0.4986107602930034],
        [-0.9692436362808796, 1.8759675015077202, 0.04155505740717559],
        [
            0.05563007969699366,
            -0.20397695888897652,
            1.0569715142428786,
        ],
    ];
    let f1 = (lightness + 16.0) / 116.0;
    let f0 = a / 500.0 + f1;
    let f2 = f1 - b / 200.0;
    let x = if f0.powi(3) > EPSILON {
        f0.powi(3)
    } else {
        (116.0 * f0 - 16.0) / KAPPA
    };
    let y = if lightness > KAPPA * EPSILON {
        f1.powi(3)
    } else {
        lightness / KAPPA
    };
    let z = if f2.powi(3) > EPSILON {
        f2.powi(3)
    } else {
        (116.0 * f2 - 16.0) / KAPPA
    };
    let d50 = [x * D50[0], y * D50[1], z * D50[2]];
    let multiply = |matrix: &[[f64; 3]; 3], v: [f64; 3]| {
        [
            matrix[0][0] * v[0] + matrix[0][1] * v[1] + matrix[0][2] * v[2],
            matrix[1][0] * v[0] + matrix[1][1] * v[1] + matrix[1][2] * v[2],
            matrix[2][0] * v[0] + matrix[2][1] * v[1] + matrix[2][2] * v[2],
        ]
    };
    let linear = multiply(&XYZ_D65_TO_LINEAR_SRGB, multiply(&D50_TO_D65, d50));
    AbsoluteColor::srgb(
        srgb_encode(linear[0]),
        srgb_encode(linear[1]),
        srgb_encode(linear[2]),
        alpha,
    )
}

fn lab_color(s: &str) -> Option<AbsoluteColor> {
    let inner = s.strip_prefix("lab(")?.strip_suffix(')')?;
    let (color, alpha) = split_function_alpha(inner)?;
    let parts: Vec<&str> = color.split_ascii_whitespace().collect();
    if parts.len() != 3 {
        return None;
    }
    let lightness = lab_lightness(parts[0])?;
    let a = lab_component(parts[1], 125.0)?;
    let b = lab_component(parts[2], 125.0)?;
    if ![lightness, a, b].iter().all(|v| v.is_finite()) {
        return None;
    }
    Some(lab_to_srgb(lightness, a, b, alpha))
}

fn lch_color(s: &str) -> Option<AbsoluteColor> {
    let inner = s.strip_prefix("lch(")?.strip_suffix(')')?;
    let (color, alpha) = split_function_alpha(inner)?;
    let parts: Vec<&str> = color.split_ascii_whitespace().collect();
    if parts.len() != 3 {
        return None;
    }
    let lightness = lab_lightness(parts[0])?;
    let chroma = lab_component(parts[1], 150.0)?.max(0.0);
    let hue = parse_hue(parts[2])?;
    if ![lightness, chroma, hue].iter().all(|v| v.is_finite()) {
        return None;
    }
    let hue = hue.to_radians();
    Some(lab_to_srgb(
        lightness,
        chroma * hue.cos(),
        chroma * hue.sin(),
        alpha,
    ))
}

fn absolute_color(s: &str) -> Option<AbsoluteColor> {
    let s = s.trim();
    if s.eq_ignore_ascii_case("transparent") {
        return Some(AbsoluteColor::srgb(0.0, 0.0, 0.0, 0.0));
    }
    if let Some(hex) = named_color_hex(s) {
        return hex_color(hex);
    }
    rgb_color(s)
        .or_else(|| hex_color(s))
        .or_else(|| oklab_color(&s.to_ascii_lowercase()))
        .or_else(|| oklch_color(&s.to_ascii_lowercase()))
        .or_else(|| lab_color(&s.to_ascii_lowercase()))
        .or_else(|| lch_color(&s.to_ascii_lowercase()))
        .or_else(|| {
            crate::colorspace::read(&s.to_ascii_lowercase())
                .map(|([red, green, blue], alpha)| AbsoluteColor::srgb(red, green, blue, alpha))
        })
}

fn color_parts(raw: &str) -> Option<(AbsoluteColor, Option<f64>)> {
    let mut words = raw.split_ascii_whitespace();
    let mut color_text = words.next()?.to_owned();
    // Functional color notation can contain spaces. If the first word opens a
    // function, collect through its closing parenthesis before the percentage.
    if color_text.contains('(') && !color_text.contains(')') {
        for word in words.by_ref() {
            color_text.push(' ');
            color_text.push_str(word);
            if word.contains(')') {
                break;
            }
        }
    }
    let percentage = words.next().and_then(|word| {
        word.strip_suffix('%')
            .and_then(|number| number.parse::<f64>().ok())
    });
    if words.next().is_some() {
        return None;
    }
    let parsed = absolute_color(&color_text)?;
    Some((parsed, percentage))
}

fn hex_fallback(color: AbsoluteColor) -> String {
    let (red, green, blue, alpha) = color.to_srgb();
    let mut out = String::from("#");
    for channel in [red, green, blue] {
        out.push_str(&format!(
            "{:02x}",
            (channel.clamp(0.0, 1.0) * 255.0).round() as u8
        ));
    }
    if alpha < 0.9995 {
        out.push_str(&format!(
            "{:02x}",
            (alpha.clamp(0.0, 1.0) * 255.0).round() as u8
        ));
    }
    out
}

fn css_component(value: f64) -> String {
    let value = if value == 0.0 { 0.0 } else { value };
    let mut out = format!("{value:.8}");
    while out.contains('.') && out.ends_with('0') {
        out.pop();
    }
    if out.ends_with('.') {
        out.pop();
    }
    out
}

fn css_color_serialization(
    space: ColorSpace,
    first: f64,
    second: f64,
    third: f64,
    alpha: f64,
) -> String {
    let (name, first, second, third) = match space {
        ColorSpace::Oklab => ("oklab", first, second, third),
        ColorSpace::Oklch => ("oklch", first, second, third.rem_euclid(360.0)),
        ColorSpace::Srgb => unreachable!("srgb colors use the hex fallback serialization"),
    };
    let mut out = format!(
        "{name}({} {} {}",
        css_component(first),
        css_component(second),
        css_component(third)
    );
    if alpha < 0.999999999 {
        out.push_str(" / ");
        out.push_str(&css_component(alpha));
    }
    out.push(')');
    out
}

fn interpolate_rectangular(
    first: (f64, f64, f64, f64),
    second: (f64, f64, f64, f64),
    progress: f64,
) -> (f64, f64, f64, f64) {
    let alpha = first.3 * (1.0 - progress) + second.3 * progress;
    if alpha <= 0.0 {
        return (0.0, 0.0, 0.0, 0.0);
    }
    let channel =
        |a: f64, b: f64| (a * first.3 * (1.0 - progress) + b * second.3 * progress) / alpha;
    (
        channel(first.0, second.0),
        channel(first.1, second.1),
        channel(first.2, second.2),
        alpha,
    )
}

/// Whether a mix may take a missing component from the other color instead of zero (CSS Color 4
/// §12.2). Only a missing hue of a mix in a space without a hue is known to stay zero.
fn carries_missing(color: &str, space: ColorSpace) -> bool {
    let color = color.to_ascii_lowercase();
    let missing = |text: &str| {
        text.split(|c: char| !c.is_ascii_alphabetic())
            .any(|w| w == "none")
    };
    if !missing(&color) {
        return false;
    }
    let hue_only = ["oklch(", "lch("].iter().any(|name| {
        color.strip_prefix(name).is_some_and(|inner| {
            let mut words = inner.split_ascii_whitespace().enumerate();
            words.all(|(at, word)| at == 2 || !missing(word))
        })
    });
    space == ColorSpace::Oklch || !hue_only
}

fn color_mix(s: &str) -> Option<(AbsoluteColor, String)> {
    let inner = s.strip_prefix("color-mix(")?.strip_suffix(')')?;
    let parts = split_color_args(inner)?;
    if parts.len() != 3 {
        return None;
    }
    let space_text = parts[0].strip_prefix("in ")?.trim().to_ascii_lowercase();
    let (space, hue_method) = match space_text.as_str() {
        "srgb" => (ColorSpace::Srgb, ""),
        "oklab" => (ColorSpace::Oklab, ""),
        "oklch" => (ColorSpace::Oklch, "shorter"),
        "oklch shorter hue" => (ColorSpace::Oklch, "shorter"),
        "oklch longer hue" => (ColorSpace::Oklch, "longer"),
        "oklch increasing hue" => (ColorSpace::Oklch, "increasing"),
        "oklch decreasing hue" => (ColorSpace::Oklch, "decreasing"),
        _ => return None,
    };
    if parts[1..].iter().any(|part| carries_missing(part, space)) {
        return None;
    }
    let (first_color, first_percent) = color_parts(parts[1])?;
    let (second_color, second_percent) = color_parts(parts[2])?;
    let (p1, mut p2) = match (first_percent, second_percent) {
        (Some(a), Some(b)) => (a, b),
        (Some(a), None) => (a, 100.0 - a),
        (None, Some(b)) => (100.0 - b, b),
        (None, None) => (50.0, 50.0),
    };
    if !(0.0..=100.0).contains(&p1) || !(0.0..=100.0).contains(&p2) || p1 + p2 <= 0.0 {
        return None;
    }
    let alpha_multiplier = ((p1 + p2) / 100.0).min(1.0);
    let sum = p1 + p2;
    p2 /= sum;
    let progress = p2;
    let (first, second, third, alpha) = match space {
        ColorSpace::Srgb => {
            let first = {
                let (r, g, b, a) = first_color.to_srgb();
                (r, g, b, a)
            };
            let second = {
                let (r, g, b, a) = second_color.to_srgb();
                (r, g, b, a)
            };
            interpolate_rectangular(first, second, progress)
        }
        ColorSpace::Oklab => {
            interpolate_rectangular(first_color.to_oklab(), second_color.to_oklab(), progress)
        }
        ColorSpace::Oklch => {
            let first = first_color.to_oklch();
            let second = second_color.to_oklch();
            // In a premultiplied interpolation against fully transparent black the
            // transparent endpoint contributes no chroma or hue. Preserve the other
            // endpoint's polar components exactly; general polar interpolation is outside
            // the currently proven subset.
            let transparent_first = first.3 == 0.0;
            let transparent_second = second.3 == 0.0;
            if transparent_first != transparent_second {
                let opaque = if transparent_first { second } else { first };
                (
                    opaque.0,
                    opaque.1,
                    opaque.2,
                    opaque.3
                        * if transparent_first {
                            progress
                        } else {
                            1.0 - progress
                        },
                )
            } else if hue_method == "shorter" && first.3 == 1.0 && second.3 == 1.0 {
                let delta = (second.2 - first.2 + 540.0).rem_euclid(360.0) - 180.0;
                (
                    first.0 * (1.0 - progress) + second.0 * progress,
                    first.1 * (1.0 - progress) + second.1 * progress,
                    first.2 + delta * progress,
                    1.0,
                )
            } else {
                return None;
            }
        }
    };
    let alpha = alpha * alpha_multiplier;
    let mixed = match space {
        ColorSpace::Srgb => AbsoluteColor::srgb(first, second, third, alpha),
        ColorSpace::Oklab => AbsoluteColor::oklab(first, second, third, alpha),
        ColorSpace::Oklch => AbsoluteColor::oklch(first, second, third, alpha),
    };
    let css = if space == ColorSpace::Srgb {
        hex_fallback(mixed)
    } else {
        css_color_serialization(space, first, second, third, alpha)
    };
    Some((mixed, css))
}

/// The two colors of `light-dark()` (CSS Color 5 §light-dark), each a hexadecimal color, a
/// system color or `currentcolor`. Which one applies depends on the color scheme of the
/// element, so the declaration keeps both.
pub fn light_dark(text: &str) -> Option<(String, String)> {
    let text = text.trim();
    let head = text.get(..11)?;
    if !head.eq_ignore_ascii_case("light-dark(") {
        return None;
    }
    let inner = text[11..].strip_suffix(')')?;
    let mut depth = 0_usize;
    let mut comma = None;
    for (index, byte) in inner.bytes().enumerate() {
        match byte {
            b'(' => depth += 1,
            b')' => depth = depth.checked_sub(1)?,
            b',' if depth == 0 && comma.is_some() => return None,
            b',' if depth == 0 => comma = Some(index),
            _ => {}
        }
    }
    let comma = comma?;
    let side = |text: &str| {
        let text = text.trim();
        if text.eq_ignore_ascii_case("currentcolor") {
            return Some("currentcolor".to_owned());
        }
        match color(text) {
            Some(V::Color { value, .. }) => Some(value),
            _ => system_color_keyword(text),
        }
    };
    Some((side(&inner[..comma])?, side(&inner[comma + 1..])?))
}

/// The canonical lowercase form of a CSS Color 4 system color keyword: the
/// §6.2 keywords plus the deprecated §6.3 keywords user agents must keep
/// supporting. The keyword itself is spec-defined; its used color is
/// user-agent-defined and therefore resolves later through measured engine
/// data, never here.
pub fn system_color_keyword(s: &str) -> Option<String> {
    let lower = s.trim().to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "canvas"
            | "canvastext"
            | "linktext"
            | "visitedtext"
            | "activetext"
            | "buttonface"
            | "buttontext"
            | "buttonborder"
            | "field"
            | "fieldtext"
            | "highlight"
            | "highlighttext"
            | "selecteditem"
            | "selecteditemtext"
            | "mark"
            | "marktext"
            | "graytext"
            | "accentcolor"
            | "accentcolortext"
            // Not in a specification. The style sheet of Chrome names its focus ring so.
            | "-webkit-focus-ring-color"
            | "activeborder"
            | "activecaption"
            | "appworkspace"
            | "background"
            | "buttonhighlight"
            | "buttonshadow"
            | "captiontext"
            | "inactiveborder"
            | "inactivecaption"
            | "inactivecaptiontext"
            | "infobackground"
            | "infotext"
            | "menu"
            | "menutext"
            | "scrollbar"
            | "threeddarkshadow"
            | "threedface"
            | "threedhighlight"
            | "threedlightshadow"
            | "threedshadow"
            | "window"
            | "windowframe"
            | "windowtext"
    )
    .then_some(lower)
}

pub fn color(s: &str) -> Option<V> {
    let s = s.trim();
    let lower = s.to_ascii_lowercase();
    if let Some((light, dark)) = light_dark(s) {
        return Some(V::Keyword {
            value: format!("light-dark({light}, {dark})"),
        });
    }
    if let Some((mixed, css)) = color_mix(&lower) {
        return Some(V::Color {
            value: hex_fallback(mixed),
            css: (css != hex_fallback(mixed)).then_some(css),
        });
    }
    let color = absolute_color(&lower)?;
    Some(V::Color {
        value: hex_fallback(color),
        css: None,
    })
}

pub fn alpha_mix(raw: &str, vars: &BTreeMap<&str, Option<&str>>) -> Option<V> {
    let mut args = raw
        .strip_prefix("color-mix(")?
        .strip_suffix(')')?
        .split(',')
        .map(str::trim);
    let space = args.next()?;
    if !matches!(space, "in srgb" | "in oklab" | "in oklch") {
        return None;
    }
    let (base, weight) = args.next()?.rsplit_once(' ')?;
    if args.next()? != "transparent" || args.next().is_some() || !weight.ends_with('%') {
        return None;
    }
    let base = if let Some(key) = base.strip_prefix("var(").and_then(|v| v.strip_suffix(')')) {
        vars.get(key)?.as_ref()?
    } else {
        base
    };
    color(&format!("color-mix({space}, {base} {weight}, transparent)"))
}

pub(crate) fn color_like(word: &str) -> bool {
    let lower = word.trim().to_ascii_lowercase();
    if lower == "currentcolor" || system_color_keyword(word).is_some() {
        return true;
    }
    if color(word).is_some() {
        return true;
    }
    for prefix in [
        "rgb(",
        "rgba(",
        "hsl(",
        "hsla(",
        "hwb(",
        "lab(",
        "lch(",
        "oklab(",
        "oklch(",
        "color(",
        "color-mix(",
        "contrast-color(",
        "device-cmyk(",
        "light-dark(",
    ] {
        if lower.starts_with(prefix) && lower.ends_with(')') && lower.len() > prefix.len() {
            return true;
        }
    }
    false
}
