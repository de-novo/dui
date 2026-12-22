//! Platform-neutral CSS scalar, shorthand, and alignment value parsing.

use dui_core::source_model::{self as m, StyleProperty as P, StyleValue as V};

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
    first: f64,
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

fn alpha_channel(raw: &str) -> Option<f64> {
    let raw = raw.trim();
    if let Some(percent) = raw.strip_suffix('%') {
        Some(percent.parse::<f64>().ok()? / 100.0)
    } else {
        raw.parse::<f64>().ok()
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
        raw.parse::<f64>().ok()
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
        raw.parse::<f64>().ok()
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
    let a = parts[1].parse::<f64>().ok()?;
    let b = parts[2].parse::<f64>().ok()?;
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
    let chroma = parts[1].parse::<f64>().ok()?;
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
        None => raw.parse::<f64>().ok()?,
    };
    Some(value.clamp(0.0, 100.0))
}

fn lab_component(raw: &str, percent_reference: f64) -> Option<f64> {
    match raw.strip_suffix('%') {
        Some(percent) => Some(percent.parse::<f64>().ok()? / 100.0 * percent_reference),
        None => raw.parse::<f64>().ok(),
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

// CSS Color 4 opaque sRGB coordinates (https://www.w3.org/TR/css-color-4/#named-colors).
// The caller folds ASCII case. System colors and currentColor need external evidence.
fn named_color_hex(lower: &str) -> Option<&'static str> {
    Some(match lower {
        "aliceblue" => "#f0f8ff",
        "antiquewhite" => "#faebd7",
        "aqua" | "cyan" => "#00ffff",
        "aquamarine" => "#7fffd4",
        "azure" => "#f0ffff",
        "beige" => "#f5f5dc",
        "bisque" => "#ffe4c4",
        "black" => "#000000",
        "blanchedalmond" => "#ffebcd",
        "blue" => "#0000ff",
        "blueviolet" => "#8a2be2",
        "brown" => "#a52a2a",
        "burlywood" => "#deb887",
        "cadetblue" => "#5f9ea0",
        "chartreuse" => "#7fff00",
        "chocolate" => "#d2691e",
        "coral" => "#ff7f50",
        "cornflowerblue" => "#6495ed",
        "cornsilk" => "#fff8dc",
        "crimson" => "#dc143c",
        "darkblue" => "#00008b",
        "darkcyan" => "#008b8b",
        "darkgoldenrod" => "#b8860b",
        "darkgray" | "darkgrey" => "#a9a9a9",
        "darkgreen" => "#006400",
        "darkkhaki" => "#bdb76b",
        "darkmagenta" => "#8b008b",
        "darkolivegreen" => "#556b2f",
        "darkorange" => "#ff8c00",
        "darkorchid" => "#9932cc",
        "darkred" => "#8b0000",
        "darksalmon" => "#e9967a",
        "darkseagreen" => "#8fbc8f",
        "darkslateblue" => "#483d8b",
        "darkslategray" | "darkslategrey" => "#2f4f4f",
        "darkturquoise" => "#00ced1",
        "darkviolet" => "#9400d3",
        "deeppink" => "#ff1493",
        "deepskyblue" => "#00bfff",
        "dimgray" | "dimgrey" => "#696969",
        "dodgerblue" => "#1e90ff",
        "firebrick" => "#b22222",
        "floralwhite" => "#fffaf0",
        "forestgreen" => "#228b22",
        "fuchsia" | "magenta" => "#ff00ff",
        "gainsboro" => "#dcdcdc",
        "ghostwhite" => "#f8f8ff",
        "gold" => "#ffd700",
        "goldenrod" => "#daa520",
        "gray" | "grey" => "#808080",
        "green" => "#008000",
        "greenyellow" => "#adff2f",
        "honeydew" => "#f0fff0",
        "hotpink" => "#ff69b4",
        "indianred" => "#cd5c5c",
        "indigo" => "#4b0082",
        "ivory" => "#fffff0",
        "khaki" => "#f0e68c",
        "lavender" => "#e6e6fa",
        "lavenderblush" => "#fff0f5",
        "lawngreen" => "#7cfc00",
        "lemonchiffon" => "#fffacd",
        "lightblue" => "#add8e6",
        "lightcoral" => "#f08080",
        "lightcyan" => "#e0ffff",
        "lightgoldenrodyellow" => "#fafad2",
        "lightgray" | "lightgrey" => "#d3d3d3",
        "lightgreen" => "#90ee90",
        "lightpink" => "#ffb6c1",
        "lightsalmon" => "#ffa07a",
        "lightseagreen" => "#20b2aa",
        "lightskyblue" => "#87cefa",
        "lightslategray" | "lightslategrey" => "#778899",
        "lightsteelblue" => "#b0c4de",
        "lightyellow" => "#ffffe0",
        "lime" => "#00ff00",
        "limegreen" => "#32cd32",
        "linen" => "#faf0e6",
        "maroon" => "#800000",
        "mediumaquamarine" => "#66cdaa",
        "mediumblue" => "#0000cd",
        "mediumorchid" => "#ba55d3",
        "mediumpurple" => "#9370db",
        "mediumseagreen" => "#3cb371",
        "mediumslateblue" => "#7b68ee",
        "mediumspringgreen" => "#00fa9a",
        "mediumturquoise" => "#48d1cc",
        "mediumvioletred" => "#c71585",
        "midnightblue" => "#191970",
        "mintcream" => "#f5fffa",
        "mistyrose" => "#ffe4e1",
        "moccasin" => "#ffe4b5",
        "navajowhite" => "#ffdead",
        "navy" => "#000080",
        "oldlace" => "#fdf5e6",
        "olive" => "#808000",
        "olivedrab" => "#6b8e23",
        "orange" => "#ffa500",
        "orangered" => "#ff4500",
        "orchid" => "#da70d6",
        "palegoldenrod" => "#eee8aa",
        "palegreen" => "#98fb98",
        "paleturquoise" => "#afeeee",
        "palevioletred" => "#db7093",
        "papayawhip" => "#ffefd5",
        "peachpuff" => "#ffdab9",
        "peru" => "#cd853f",
        "pink" => "#ffc0cb",
        "plum" => "#dda0dd",
        "powderblue" => "#b0e0e6",
        "purple" => "#800080",
        "rebeccapurple" => "#663399",
        "red" => "#ff0000",
        "rosybrown" => "#bc8f8f",
        "royalblue" => "#4169e1",
        "saddlebrown" => "#8b4513",
        "salmon" => "#fa8072",
        "sandybrown" => "#f4a460",
        "seagreen" => "#2e8b57",
        "seashell" => "#fff5ee",
        "sienna" => "#a0522d",
        "silver" => "#c0c0c0",
        "skyblue" => "#87ceeb",
        "slateblue" => "#6a5acd",
        "slategray" | "slategrey" => "#708090",
        "snow" => "#fffafa",
        "springgreen" => "#00ff7f",
        "steelblue" => "#4682b4",
        "tan" => "#d2b48c",
        "teal" => "#008080",
        "thistle" => "#d8bfd8",
        "tomato" => "#ff6347",
        "turquoise" => "#40e0d0",
        "violet" => "#ee82ee",
        "wheat" => "#f5deb3",
        "white" => "#ffffff",
        "whitesmoke" => "#f5f5f5",
        "yellow" => "#ffff00",
        "yellowgreen" => "#9acd32",
        _ => return None,
    })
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
fn border_spacing_dimension(length: &m::Length) -> Option<m::LengthExpressionNode> {
    (length.value.is_finite() && length.value >= 0.0 && length.unit != m::LengthUnit::Percent)
        .then_some(m::LengthExpressionNode::Dimension {
            value: length.value,
            unit: length.unit,
        })
}

fn border_spacing_component(raw: &str) -> Option<m::LengthExpressionNode> {
    let is_math = crate::math::math_function_value(raw.trim());
    let value = length(raw)?;
    let expression = match value {
        V::Length { value, unit } => {
            if is_math && value.is_finite() && value < 0.0 && unit != m::LengthUnit::Percent {
                // CSS Values 4 §10.12: out-of-range results inside a math function
                // clamp to the property range rather than invalidating the declaration.
                m::LengthExpressionNode::Dimension {
                    value: 0.0,
                    unit: m::LengthUnit::Px,
                }
            } else {
                border_spacing_dimension(&m::Length { value, unit })?
            }
        }
        V::Clamp {
            min,
            preferred,
            max,
        } => m::LengthExpressionNode::Clamp {
            min: Box::new(border_spacing_dimension(&min)?),
            preferred: Box::new(border_spacing_dimension(&preferred)?),
            max: Box::new(border_spacing_dimension(&max)?),
        },
        V::LengthExpression { expression } => {
            if expression.contains_percentage() {
                return None;
            }
            expression
        }
        V::Color { .. }
        | V::Number { .. }
        | V::Keyword { .. }
        | V::Tracks { .. }
        | V::GridAreas { .. }
        | V::GridLine { .. }
        | V::Transforms { .. }
        | V::FillLayers { .. }
        | V::Filters { .. }
        | V::Image { .. }
        | V::ClipShape { .. }
        | V::ScrollbarColor { .. }
        | V::FontFeatures { .. }
        | V::FontVariationAxes { .. }
        | V::TextShadows { .. }
        | V::BorderSpacing { .. }
        | V::DashPattern { .. }
        | V::NineSlice { .. }
        | V::Position { .. }
        | V::Token { .. }
        | V::Unresolved { .. } => return None,
    };
    Some(expression)
}

/// CSS 2.1 §17.6.1 `border-spacing`: one length supplies both axes; two lengths
/// are horizontal then vertical. Percentages and negative lengths are not part of
/// the property grammar, and CSS-wide keywords stay keywords for cascade expansion.
pub fn border_spacing(raw: &str) -> Option<V> {
    let trimmed = raw.trim();
    let lower = trimmed.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "initial" | "inherit" | "unset" | "revert" | "revert-layer"
    ) {
        return Some(V::Keyword { value: lower });
    }
    let parts = css_components(trimmed)?;
    let (horizontal, vertical) = match parts.as_slice() {
        [only] => (*only, *only),
        [horizontal, vertical] => (*horizontal, *vertical),
        _ => return None,
    };
    Some(V::BorderSpacing {
        horizontal: border_spacing_component(horizontal)?,
        vertical: border_spacing_component(vertical)?,
    })
}

pub fn numeric_length(s: &str) -> Option<m::Length> {
    let s = s.trim();
    if s == "0" {
        return Some(m::Length {
            value: 0.,
            unit: m::LengthUnit::Px,
        });
    }
    for (suffix, unit) in [
        ("svw", m::LengthUnit::Svw),
        ("svh", m::LengthUnit::Svh),
        ("lvw", m::LengthUnit::Lvw),
        ("lvh", m::LengthUnit::Lvh),
        ("dvw", m::LengthUnit::Dvw),
        ("dvh", m::LengthUnit::Dvh),
        ("vmin", m::LengthUnit::Vmin),
        ("vmax", m::LengthUnit::Vmax),
        ("cqmin", m::LengthUnit::Cqmin),
        ("cqmax", m::LengthUnit::Cqmax),
        ("cqw", m::LengthUnit::Cqw),
        ("cqh", m::LengthUnit::Cqh),
        ("cqi", m::LengthUnit::Cqi),
        ("cqb", m::LengthUnit::Cqb),
        ("vw", m::LengthUnit::Vw),
        ("vh", m::LengthUnit::Vh),
        ("rem", m::LengthUnit::Rem),
        ("rlh", m::LengthUnit::Rlh),
        ("em", m::LengthUnit::Em),
        ("cap", m::LengthUnit::Cap),
        ("ch", m::LengthUnit::Ch),
        ("ex", m::LengthUnit::Ex),
        ("ic", m::LengthUnit::Ic),
        ("lh", m::LengthUnit::Lh),
        ("px", m::LengthUnit::Px),
        ("%", m::LengthUnit::Percent),
    ] {
        if let Some(value) = s
            .strip_suffix(suffix)
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|n| n.is_finite())
        {
            return Some(m::Length { value, unit });
        }
    }
    None
}

// Parse a bounded clamp() of three literal lengths. Nested or calculated expressions stay unsupported.
fn clamp_length(s: &str) -> Option<V> {
    let inner = s.trim().strip_prefix("clamp(")?.strip_suffix(')')?;
    let parts: Vec<_> = inner.split(',').collect();
    let [min, preferred, max] = parts.as_slice() else {
        return None;
    };
    Some(V::Clamp {
        min: numeric_length(min)?,
        preferred: numeric_length(preferred)?,
        max: numeric_length(max)?,
    })
}

pub fn length(s: &str) -> Option<V> {
    let raw = s.trim();
    if raw
        .get(..6)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("clamp("))
        && let Some(value) = clamp_length(raw)
    {
        return Some(value);
    }
    if let Some(length) = numeric_length(raw) {
        return Some(V::Length {
            value: length.value,
            unit: length.unit,
        });
    }
    if crate::math::math_function_value(raw) {
        if let Some(length) =
            crate::evaluation::calc_length(raw, &std::collections::BTreeMap::new())
        {
            return Some(V::Length {
                value: length.value,
                unit: length.unit,
            });
        }
        return crate::math::length_expression(raw)
            .ok()
            .map(|expression| V::LengthExpression { expression });
    }
    None
}

fn viewport_unit(unit: m::LengthUnit) -> bool {
    matches!(
        unit,
        m::LengthUnit::Vw
            | m::LengthUnit::Vh
            | m::LengthUnit::Svw
            | m::LengthUnit::Svh
            | m::LengthUnit::Lvw
            | m::LengthUnit::Lvh
            | m::LengthUnit::Dvw
            | m::LengthUnit::Dvh
            | m::LengthUnit::Vmin
            | m::LengthUnit::Vmax
    )
}

fn needs_refinement(value: &V) -> bool {
    match value {
        V::Length { unit, .. } => viewport_unit(*unit),
        V::Clamp { .. } | V::LengthExpression { .. } => true,
        V::Color { .. }
        | V::Number { .. }
        | V::Keyword { .. }
        | V::Tracks { .. }
        | V::GridAreas { .. }
        | V::GridLine { .. }
        | V::Transforms { .. }
        | V::FillLayers { .. }
        | V::Filters { .. }
        | V::Image { .. }
        | V::ClipShape { .. }
        | V::ScrollbarColor { .. }
        | V::FontFeatures { .. }
        | V::FontVariationAxes { .. }
        | V::DashPattern { .. }
        | V::NineSlice { .. }
        | V::TextShadows { .. }
        | V::BorderSpacing { .. }
        | V::Position { .. }
        | V::Token { .. }
        | V::Unresolved { .. } => false,
    }
}

// New v1 value shapes stay optional refinements beside the unresolved fallback so
// consumers written before the shapes existed keep the fallback they already handled.
pub fn export_value(value: V, text: &str) -> V {
    if !needs_refinement(&value) {
        return value;
    }
    V::Unresolved {
        text: text.into(),
        reason: "Viewport or clamp length is only available as a typed refinement".into(),
        refinement: Some(Box::new(value)),
    }
}

/// Split a CSS component value on whitespace, keeping parenthesized calc()/var() contents intact.
pub fn css_components(raw: &str) -> Option<Vec<&str>> {
    let mut parts = Vec::new();
    let mut start = None;
    let mut depth = 0usize;
    for (index, c) in raw.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                if depth == 0 {
                    return None;
                }
                depth -= 1;
            }
            c if c.is_whitespace() && depth == 0 => {
                if let Some(first) = start.take() {
                    parts.push(&raw[first..index]);
                }
            }
            _ => {
                if start.is_none() {
                    start = Some(index);
                }
            }
        }
    }
    if depth != 0 {
        return None;
    }
    if let Some(first) = start {
        parts.push(&raw[first..]);
    }
    Some(parts)
}

/// Fold additive tracks without assuming a root font size or percentage basis.
/// Keep CSS's required whitespace around binary signs through tokenization.
pub(crate) fn grid_length(raw: &str) -> Option<m::Length> {
    let Some(inner) = raw.strip_prefix("calc(").and_then(|v| v.strip_suffix(')')) else {
        return numeric_length(raw);
    };
    // Unitless zero is a number inside a calculation, even in a length context.
    let length = |s: &str| if s == "0" { None } else { numeric_length(s) };
    let mut terms = inner.split_ascii_whitespace();
    let mut total = length(terms.next()?)?;
    for _ in 0..64 {
        let Some(sign) = terms.next() else {
            return (total.value >= 0.0 && total.value.is_finite()).then_some(total);
        };
        let term = length(terms.next()?)?;
        if term.unit != total.unit {
            return None;
        }
        match sign {
            "+" => total.value += term.value,
            "-" => total.value -= term.value,
            _ => return None,
        }
    }
    None
}

fn grid_track(raw: &str) -> Option<m::GridTrack> {
    let raw = raw.trim();
    if let Some(inner) = raw
        .strip_prefix("minmax(")
        .and_then(|inner| inner.strip_suffix(')'))
    {
        let (min, max) = inner.split_once(',')?;
        let min = grid_breadth(min.trim())?;
        if matches!(min, m::GridTrack::Fraction(_)) {
            return None;
        }
        return Some(m::GridTrack::MinMax(m::MinMaxTrack {
            min: Box::new(min),
            max: Box::new(grid_breadth(max.trim())?),
        }));
    }
    grid_breadth(raw)
}

// A minmax bound is a single breadth, never another track function.
fn grid_breadth(raw: &str) -> Option<m::GridTrack> {
    if raw.eq_ignore_ascii_case("auto") {
        return Some(m::GridTrack::Keyword(m::GridTrackKeyword::Auto));
    }
    if raw.eq_ignore_ascii_case("min-content") {
        return Some(m::GridTrack::Keyword(m::GridTrackKeyword::MinContent));
    }
    if raw.eq_ignore_ascii_case("max-content") {
        return Some(m::GridTrack::Keyword(m::GridTrackKeyword::MaxContent));
    }
    if let Some(fraction) = raw.strip_suffix("fr") {
        let fr = fraction.parse::<f64>().ok()?;
        return (fr.is_finite() && fr >= 0.)
            .then_some(m::GridTrack::Fraction(m::FractionTrack { fr }));
    }
    let length = grid_length(raw)?;
    (length.value >= 0.).then_some(m::GridTrack::Length(length))
}

pub fn grid_tracks(raw: &str) -> Option<V> {
    let parts = css_components(raw.trim())?;
    if parts.is_empty() {
        return None;
    }
    Some(V::Tracks {
        tracks: parts
            .into_iter()
            .map(grid_track)
            .collect::<Option<Vec<_>>>()?,
    })
}

pub const NUMERIC_GRID_SPAN_REASON: &str =
    "Numeric grid span requires start and end placement composition";

fn unresolved_grid_line(raw: &str, reason: &str) -> V {
    V::Unresolved {
        text: raw.into(),
        reason: reason.into(),
        refinement: None,
    }
}

fn numeric_grid_span_value(_raw: &str, span: i32) -> V {
    V::Keyword {
        value: format!("span {span}"),
    }
}

pub fn numeric_grid_span(value: &V) -> Option<f64> {
    if let V::Keyword { value } = value {
        let span = value.strip_prefix("span ")?.parse::<f64>().ok()?;
        return (span.is_finite() && span.fract() == 0.0 && span >= 1.0).then_some(span);
    }
    let V::Unresolved {
        reason,
        refinement: Some(refinement),
        ..
    } = value
    else {
        return None;
    };
    if reason != NUMERIC_GRID_SPAN_REASON {
        return None;
    }
    let V::Number { value } = refinement.as_ref() else {
        return None;
    };
    (value.is_finite() && value.fract() == 0.0 && *value >= 1.0).then_some(*value)
}

fn grid_ident(raw: &str) -> bool {
    let mut chars = raw.chars().peekable();
    let mut first = true;
    let mut saw = false;
    while let Some(c) = chars.next() {
        saw = true;
        if c == '\\' {
            if chars.next().is_none() {
                return false;
            }
            first = false;
            continue;
        }
        let valid = c.is_ascii_alphabetic() || c == '_' || c == '-' || !c.is_ascii();
        let digit = c.is_ascii_digit();
        if !valid && !digit {
            return false;
        }
        if first && digit {
            return false;
        }
        first = false;
    }
    saw
}

fn grid_custom_ident(raw: &str) -> bool {
    m::is_valid_grid_line_name(raw.trim())
}

fn split_grid_line_parts(raw: &str) -> Option<Vec<&str>> {
    let mut parts = Vec::new();
    let mut start = 0usize;
    let mut depth = 0usize;
    let mut quote = None;
    let mut escaped = false;
    for (index, c) in raw.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if c == '\\' {
            escaped = true;
            continue;
        }
        if let Some(mark) = quote {
            if c == mark {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.checked_sub(1)?,
            '/' if depth == 0 => {
                parts.push(raw[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
    }
    if depth != 0 || quote.is_some() || escaped {
        return None;
    }
    parts.push(raw[start..].trim());
    if parts.iter().any(|part| part.is_empty()) {
        return None;
    }
    Some(parts)
}

pub fn grid_line_pair(raw: &str) -> Option<[&str; 2]> {
    let parts = split_grid_line_parts(raw)?;
    match parts.as_slice() {
        [start] => Some([
            start,
            if grid_custom_ident(start) {
                start
            } else {
                "auto"
            },
        ]),
        [start, end] => Some([start, end]),
        _ => None,
    }
}

pub fn grid_line_value(raw: &str, allow_negative: bool) -> Option<V> {
    let raw = raw.trim();
    if matches!(
        raw.to_ascii_lowercase().as_str(),
        "auto" | "inherit" | "initial" | "unset" | "revert" | "revert-layer"
    ) {
        return Some(V::Keyword {
            value: raw.to_ascii_lowercase(),
        });
    }
    if raw.is_empty() {
        return None;
    }
    let words = css_components(raw)?;
    let lower: Vec<String> = words.iter().map(|word| word.to_ascii_lowercase()).collect();
    let span_count = lower.iter().filter(|word| word.as_str() == "span").count();
    if span_count > 0 {
        if span_count != 1 {
            return Some(unresolved_grid_line(
                raw,
                "Cannot determine grid line span value",
            ));
        }
        // CSS Grid 1 §8.3: `[ span && [ <integer [1,∞]> || <custom-ident> ] ]`.
        // `span` cannot sit between `<integer>` and `<custom-ident>`.
        if words.len() > 3
            || (words.len() == 3 && lower[0] != "span" && lower[words.len() - 1] != "span")
        {
            return Some(unresolved_grid_line(
                raw,
                "Cannot determine grid line span value",
            ));
        }
        let mut integer = None;
        let mut name: Option<&str> = None;
        let mut escaped_name = false;
        let mut malformed = false;
        for (word, lower) in words.iter().zip(lower.iter()) {
            if lower == "span" {
                continue;
            }
            if let Ok(value) = word.parse::<i32>() {
                if integer.replace(value).is_some() {
                    malformed = true;
                }
            } else if word.contains('\\') && grid_ident(word) {
                escaped_name = true;
            } else if m::is_valid_grid_line_name(word) {
                if name.replace(word).is_some() {
                    malformed = true;
                }
            } else {
                malformed = true;
            }
        }
        if malformed {
            return Some(unresolved_grid_line(
                raw,
                "Cannot determine grid line span value",
            ));
        }
        if escaped_name {
            return Some(unresolved_grid_line(
                raw,
                "Escaped named grid lines are not representable in the model",
            ));
        }
        if let Some(span) = integer
            && span < 1
        {
            return Some(unresolved_grid_line(
                raw,
                "Non-positive grid spans are not representable in the model",
            ));
        }
        return Some(match (integer, name) {
            (None, None) => {
                unresolved_grid_line(raw, "Grid line spans require an integer or named line")
            }
            (Some(span), None) => numeric_grid_span_value(raw, span),
            (index, Some(name)) => V::GridLine {
                name: name.into(),
                index,
                span: true,
            },
        });
    }
    if words.len() == 1 {
        let word = words[0];
        if let Ok(line) = word.parse::<i32>() {
            if line == 0 {
                return Some(unresolved_grid_line(raw, "Grid line zero is invalid"));
            }
            if !allow_negative && line < 0 {
                return Some(unresolved_grid_line(
                    raw,
                    "Negative grid line starts are not representable in the model",
                ));
            }
            return Some(V::Number {
                value: f64::from(line),
            });
        }
        if word.contains('\\') && grid_ident(word) {
            return Some(unresolved_grid_line(
                raw,
                "Escaped named grid lines are not representable in the model",
            ));
        }
        if m::is_valid_grid_line_name(word) {
            return Some(V::GridLine {
                name: word.into(),
                index: None,
                span: false,
            });
        }
        return Some(unresolved_grid_line(
            raw,
            "Cannot determine grid line value",
        ));
    }
    if words.len() == 2 {
        let mut integer = None;
        let mut name: Option<&str> = None;
        let mut escaped_name = false;
        let mut malformed = false;
        for word in &words {
            if let Ok(value) = word.parse::<i32>() {
                if integer.replace(value).is_some() {
                    malformed = true;
                }
            } else if word.contains('\\') && grid_ident(word) {
                escaped_name = true;
            } else if m::is_valid_grid_line_name(word) {
                if name.replace(word).is_some() {
                    malformed = true;
                }
            } else {
                malformed = true;
            }
        }
        if !malformed {
            if escaped_name {
                return Some(unresolved_grid_line(
                    raw,
                    "Escaped named grid lines are not representable in the model",
                ));
            }
            if let (Some(line), Some(name)) = (integer, name) {
                if line == 0 {
                    return Some(unresolved_grid_line(raw, "Grid line zero is invalid"));
                }
                return Some(V::GridLine {
                    name: name.into(),
                    index: Some(line),
                    span: false,
                });
            }
        }
    }
    Some(unresolved_grid_line(
        raw,
        "Cannot determine grid line value",
    ))
}

const MAX_GRID_TEMPLATE_AREA_BYTES: usize = 65_536;
const MAX_GRID_TEMPLATE_AREA_CELLS: usize = 4_096;

fn is_css_whitespace(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0c')
}

fn trim_css_whitespace_start(mut input: &str) -> &str {
    loop {
        while let Some(c) = input.chars().next() {
            if is_css_whitespace(c) {
                input = &input[c.len_utf8()..];
            } else {
                break;
            }
        }
        if let Some(after) = input.strip_prefix("/*")
            && let Some((_, tail)) = after.split_once("*/")
        {
            input = tail;
            continue;
        }
        break;
    }
    input
}

/// Consume one CSS `<string-token>` starting at `input[0]` (CSS Syntax 3 §4.3.5).
fn parse_css_string_token(input: &str) -> Result<(String, &str), &'static str> {
    let mut chars = input.char_indices().peekable();
    let Some((_, quote)) = chars.next() else {
        return Err("Expected quoted row string in grid-template-areas");
    };
    if !matches!(quote, '"' | '\'') {
        return Err("Expected quoted row string in grid-template-areas");
    }
    let mut out = String::new();
    while let Some((index, c)) = chars.next() {
        if c == quote {
            return Ok((out, &input[index + c.len_utf8()..]));
        }
        if matches!(c, '\n' | '\r' | '\x0c') {
            return Err("Unescaped newline in grid-template-areas string");
        }
        if c == '\\' {
            let Some((_, next)) = chars.next() else {
                return Err("Unterminated string in grid-template-areas");
            };
            if next == '\r' {
                if let Some(&(_, '\n')) = chars.peek() {
                    chars.next();
                }
                continue;
            }
            if matches!(next, '\n' | '\x0c') {
                continue;
            }
            if next.is_ascii_hexdigit() {
                let mut hex = String::new();
                hex.push(next);
                for _ in 0..5 {
                    if let Some(&(_, d)) = chars.peek()
                        && d.is_ascii_hexdigit()
                    {
                        hex.push(d);
                        chars.next();
                    } else {
                        break;
                    }
                }
                if let Some(&(_, ws)) = chars.peek()
                    && is_css_whitespace(ws)
                {
                    chars.next();
                    if ws == '\r'
                        && let Some(&(_, '\n')) = chars.peek()
                    {
                        chars.next();
                    }
                }
                let code = u32::from_str_radix(&hex, 16).unwrap_or(0);
                let decoded = if code == 0 || code > 0x10_FFFF {
                    '\u{FFFD}'
                } else {
                    char::from_u32(code).unwrap_or('\u{FFFD}')
                };
                out.push(decoded);
            } else {
                out.push(next);
            }
        } else {
            out.push(c);
        }
    }
    Err("Unterminated string in grid-template-areas")
}

/// Tokenize one `grid-template-areas` row string per CSS Grid 1 §7.3.
fn tokenize_grid_area_row(row: &str) -> Result<Vec<Option<String>>, &'static str> {
    let mut cells = Vec::new();
    let mut chars = row.chars().peekable();
    while let Some(&c) = chars.peek() {
        if is_css_whitespace(c) {
            chars.next();
            continue;
        }
        if c == '.' {
            while let Some(&'.') = chars.peek() {
                chars.next();
            }
            cells.push(None);
            continue;
        }
        if c.is_ascii_alphanumeric() || matches!(c, '_' | '-') || !c.is_ascii() {
            let mut name = String::new();
            while let Some(&ch) = chars.peek() {
                if ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-') || !ch.is_ascii() {
                    name.push(ch);
                    chars.next();
                } else {
                    break;
                }
            }
            cells.push(Some(name));
            continue;
        }
        return Err("Invalid token in grid-template-areas string");
    }
    if cells.is_empty() {
        return Err("Empty row string in grid-template-areas");
    }
    Ok(cells)
}

fn build_grid_areas_value(row_strings: Vec<String>, raw_len: usize) -> Result<V, &'static str> {
    if raw_len > MAX_GRID_TEMPLATE_AREA_BYTES {
        return Err("grid-template-areas exceeds model size limit");
    }
    if row_strings.is_empty() {
        return Err("grid-template-areas requires at least one row");
    }
    let mut rows = Vec::with_capacity(row_strings.len());
    for row_str in row_strings {
        rows.push(tokenize_grid_area_row(&row_str)?);
    }
    let cols = rows[0].len();
    if rows
        .len()
        .checked_mul(cols)
        .is_none_or(|cells| cells > MAX_GRID_TEMPLATE_AREA_CELLS)
    {
        return Err("grid-template-areas exceeds model size limit");
    }
    m::grid_template_area_rects(&rows)?;
    Ok(V::GridAreas { rows })
}

/// Parse a `grid-template-areas` declaration per CSS Grid 1 §7.3.
/// Invalid non-rectangular, ragged, empty, or malformed matrices are rejected
/// and preserved as `StyleValue::Unresolved` with a precise reason.
pub fn grid_template_areas(raw: &str) -> V {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return V::Unresolved {
            text: raw.into(),
            reason: "Empty grid-template-areas value".into(),
            refinement: None,
        };
    }
    let lower = trimmed.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "none" | "inherit" | "initial" | "unset" | "revert" | "revert-layer"
    ) {
        return V::Keyword { value: lower };
    }
    if trimmed.len() > MAX_GRID_TEMPLATE_AREA_BYTES {
        return V::Unresolved {
            text: raw.into(),
            reason: "grid-template-areas exceeds model size limit".into(),
            refinement: None,
        };
    }
    let mut rest = trimmed;
    let mut row_strings = Vec::new();
    while !rest.is_empty() {
        rest = trim_css_whitespace_start(rest);
        if rest.is_empty() {
            break;
        }
        match parse_css_string_token(rest) {
            Ok((content, tail)) => {
                row_strings.push(content);
                rest = tail;
            }
            Err(reason) => {
                return V::Unresolved {
                    text: raw.into(),
                    reason: reason.into(),
                    refinement: None,
                };
            }
        }
    }
    match build_grid_areas_value(row_strings, trimmed.len()) {
        Ok(value) => value,
        Err(reason) => V::Unresolved {
            text: raw.into(),
            reason: reason.into(),
            refinement: None,
        },
    }
}

/// Returns `true` only when top-level `<string>` tokens in a `grid-template-areas`,
/// `grid-template`, or `grid` declaration definitely violate CSS Grid 1 §7.3 area matrix
/// validity (empty row string, invalid cell token, mismatched column count, or
/// non-rectangular named grid area). Returns `false` for size limits or any syntax
/// ambiguity so valid declarations are never dropped at parse time.
pub(crate) fn grid_template_areas_matrix_invalid(raw: &str) -> bool {
    let mut row_strings = Vec::new();
    let mut rest = raw;
    let mut depth = 0usize;
    while !rest.is_empty() {
        rest = trim_css_whitespace_start(rest);
        let Some(c) = rest.chars().next() else {
            break;
        };
        match c {
            '"' | '\'' if depth == 0 => {
                let Ok((content, tail)) = parse_css_string_token(rest) else {
                    return false;
                };
                row_strings.push(content);
                rest = tail;
            }
            '"' | '\'' => {
                let Ok((_, tail)) = parse_css_string_token(rest) else {
                    return false;
                };
                rest = tail;
            }
            '(' | '[' => {
                depth += 1;
                rest = &rest[1..];
            }
            ')' | ']' => {
                depth = depth.saturating_sub(1);
                rest = &rest[1..];
            }
            _ => {
                rest = &rest[c.len_utf8()..];
            }
        }
    }
    if row_strings.is_empty() {
        return false;
    }
    let mut rows = Vec::with_capacity(row_strings.len());
    for row_str in row_strings {
        match tokenize_grid_area_row(&row_str) {
            Ok(cells) => rows.push(cells),
            Err(_) => return true,
        }
    }
    matches!(
        m::grid_template_area_rects(&rows),
        Err("Empty row string in grid-template-areas"
            | "Mismatched column count in grid-template-areas"
            | "Invalid named cell token in grid-template-areas"
            | "Non-rectangular named grid area in grid-template-areas")
    )
}

/// Decomposed longhand values for the CSS Grid 1 §7.4 `grid-template` shorthand.
#[derive(Clone, Debug, PartialEq)]
pub struct GridTemplateParts {
    pub columns: V,
    pub rows: V,
    pub areas: V,
}

/// Decomposed longhand values for the CSS Grid 1 §7.5 `grid` shorthand.
#[derive(Clone, Debug, PartialEq)]
pub struct GridShorthandParts {
    pub columns: V,
    pub rows: V,
    pub areas: V,
    pub auto_flow: V,
    pub auto_columns: V,
    pub auto_rows: V,
}

fn has_top_level_brackets(raw: &str) -> bool {
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for c in raw.chars() {
        if escaped {
            escaped = false;
            continue;
        }
        if c == '\\' {
            escaped = true;
            continue;
        }
        if let Some(mark) = quote {
            if c == mark {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '[' | ']' => return true,
            _ => {}
        }
    }
    false
}

fn has_top_level_string(raw: &str) -> bool {
    let mut depth = 0usize;
    let mut escaped = false;
    for c in raw.chars() {
        if escaped {
            escaped = false;
            continue;
        }
        if c == '\\' {
            escaped = true;
            continue;
        }
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            '"' | '\'' if depth == 0 => return true,
            _ => {}
        }
    }
    false
}

fn consume_track_token(input: &str) -> Result<(&str, &str), &'static str> {
    let mut depth = 0usize;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for (index, c) in input.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if c == '\\' {
            escaped = true;
            continue;
        }
        if let Some(mark) = quote {
            if c == mark {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' if depth == 0 => {
                if index == 0 {
                    return Err("Expected track size token in grid-template shorthand");
                }
                return Ok((&input[..index], &input[index..]));
            }
            '"' | '\'' => quote = Some(c),
            '(' | '[' => depth += 1,
            ')' | ']' => {
                depth = depth
                    .checked_sub(1)
                    .ok_or("Unbalanced delimiter in grid-template shorthand")?;
            }
            ch if is_css_whitespace(ch) && depth == 0 => {
                return Ok((&input[..index], &input[index..]));
            }
            _ => {}
        }
    }
    if depth != 0 || quote.is_some() || escaped {
        return Err("Unterminated token in grid-template shorthand");
    }
    Ok((input, ""))
}

fn parse_grid_template_axis(raw: &str) -> Result<V, &'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Empty track list in grid-template shorthand");
    }
    if trimmed.eq_ignore_ascii_case("none") {
        return Ok(V::Keyword {
            value: "none".into(),
        });
    }
    if trimmed.to_ascii_lowercase().starts_with("subgrid")
        || trimmed.to_ascii_lowercase().starts_with("masonry")
    {
        return Err("Unsupported grid-template track list");
    }
    crate::declaration::grid_tracks(&trimmed.to_ascii_lowercase())
        .ok_or("Unsupported track list in grid-template shorthand")
}

/// Decompose the CSS Grid 1 §7.4 `grid-template` shorthand into its three
/// longhands (`grid-template-columns`, `grid-template-rows`, `grid-template-areas`).
pub fn grid_template_shorthand(raw: &str) -> Result<GridTemplateParts, &'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Empty grid-template value");
    }
    if trimmed.eq_ignore_ascii_case("none") {
        let none = V::Keyword {
            value: "none".into(),
        };
        return Ok(GridTemplateParts {
            columns: none.clone(),
            rows: none.clone(),
            areas: none,
        });
    }
    if has_top_level_brackets(trimmed) {
        return Err(
            "Explicit bracketed grid line names in grid-template are not representable in the model",
        );
    }
    let parts = split_grid_line_parts(trimmed).ok_or("Invalid grid-template shorthand syntax")?;
    if parts.len() > 2 {
        return Err("Invalid grid-template shorthand syntax");
    }
    let left = parts[0];
    let right = parts.get(1).copied();

    if has_top_level_string(left) {
        // CSS Grid 1 §7.4: `[ <line-names>? <string> <track-size>? <line-names>? ]+ [ / <explicit-track-list> ]?`
        let mut rest = left;
        let mut row_strings = Vec::new();
        let mut row_tracks = Vec::new();
        while !rest.is_empty() {
            rest = trim_css_whitespace_start(rest);
            if rest.is_empty() {
                break;
            }
            let first = rest
                .chars()
                .next()
                .ok_or("Invalid grid-template shorthand syntax")?;
            if !matches!(first, '"' | '\'') {
                return Err("Invalid row track list in grid-template shorthand");
            }
            let (content, tail) = parse_css_string_token(rest)?;
            row_strings.push(content);
            rest = trim_css_whitespace_start(tail);
            if let Some(next) = rest.chars().next()
                && !matches!(next, '"' | '\'')
            {
                let (token, after) = consume_track_token(rest)?;
                let track = grid_track(&token.to_ascii_lowercase())
                    .ok_or("Unsupported row track size in grid-template shorthand")?;
                row_tracks.push(track);
                rest = after;
            } else {
                // CSS Grid 1 §7.4: an omitted `<track-size>` defaults to `auto`.
                row_tracks.push(m::GridTrack::Keyword(m::GridTrackKeyword::Auto));
            }
        }
        let areas = build_grid_areas_value(row_strings, trimmed.len())?;
        let rows = V::Tracks { tracks: row_tracks };
        let columns = match right {
            Some(cols_raw) => grid_tracks(&cols_raw.to_ascii_lowercase())
                .ok_or("Unsupported column track list in grid-template shorthand")?,
            None => V::Keyword {
                value: "none".into(),
            },
        };
        return Ok(GridTemplateParts {
            columns,
            rows,
            areas,
        });
    }

    // CSS Grid 1 §7.4: `<'grid-template-rows'> / <'grid-template-columns'>`
    let Some(cols_raw) = right else {
        return Err("Invalid grid-template shorthand syntax");
    };
    let rows = parse_grid_template_axis(left)?;
    let columns = parse_grid_template_axis(cols_raw)?;
    Ok(GridTemplateParts {
        columns,
        rows,
        areas: V::Keyword {
            value: "none".into(),
        },
    })
}

fn auto_track_list() -> V {
    V::Tracks {
        tracks: vec![m::GridTrack::Keyword(m::GridTrackKeyword::Auto)],
    }
}

fn parse_grid_auto_flow_clause(raw: &str) -> Result<Option<V>, &'static str> {
    let words = css_components(raw.trim()).ok_or("Invalid grid shorthand syntax")?;
    if words.is_empty() {
        return Ok(None);
    }
    let first = words[0].to_ascii_lowercase();
    let second = words.get(1).map(|w| w.to_ascii_lowercase());
    let (prefix_len, dense) = if first == "auto-flow" {
        if second.as_deref() == Some("dense") {
            (2, true)
        } else {
            (1, false)
        }
    } else if first == "dense" && second.as_deref() == Some("auto-flow") {
        (2, true)
    } else {
        return Ok(None);
    };
    if dense {
        return Err("Dense grid auto-flow packing is not representable in the model");
    }
    let remaining = &words[prefix_len..];
    if remaining.is_empty() {
        return Ok(Some(auto_track_list()));
    }
    let joined = remaining.join(" ");
    let tracks = grid_tracks(&joined.to_ascii_lowercase())
        .ok_or("Unsupported auto track list in grid shorthand")?;
    Ok(Some(tracks))
}

/// Decompose the CSS Grid 1 §7.5 `grid` shorthand into all six grid template and
/// auto-placement longhands (`grid-template-columns`, `grid-template-rows`,
/// `grid-template-areas`, `grid-auto-flow`, `grid-auto-columns`, `grid-auto-rows`).
pub fn grid_shorthand(raw: &str) -> Result<GridShorthandParts, &'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Empty grid value");
    }
    if has_top_level_brackets(trimmed) {
        return Err(
            "Explicit bracketed grid line names in grid shorthand are not representable in the model",
        );
    }
    if !has_top_level_string(trimmed)
        && let Some(parts) = split_grid_line_parts(trimmed)
        && parts.len() == 2
    {
        let left_auto = parse_grid_auto_flow_clause(parts[0])?;
        let right_auto = parse_grid_auto_flow_clause(parts[1])?;
        match (left_auto, right_auto) {
            (Some(_), Some(_)) => return Err("Invalid grid shorthand syntax"),
            (Some(auto_rows), None) => {
                let columns = parse_grid_template_axis(parts[1])?;
                let none = V::Keyword {
                    value: "none".into(),
                };
                return Ok(GridShorthandParts {
                    columns,
                    rows: none.clone(),
                    areas: none,
                    auto_flow: V::Keyword {
                        value: "row".into(),
                    },
                    auto_columns: auto_track_list(),
                    auto_rows,
                });
            }
            (None, Some(auto_columns)) => {
                let rows = parse_grid_template_axis(parts[0])?;
                let none = V::Keyword {
                    value: "none".into(),
                };
                return Ok(GridShorthandParts {
                    columns: none.clone(),
                    rows,
                    areas: none,
                    auto_flow: V::Keyword {
                        value: "column".into(),
                    },
                    auto_columns,
                    auto_rows: auto_track_list(),
                });
            }
            (None, None) => {}
        }
    }
    let template = grid_template_shorthand(trimmed)?;
    Ok(GridShorthandParts {
        columns: template.columns,
        rows: template.rows,
        areas: template.areas,
        auto_flow: V::Keyword {
            value: "row".into(),
        },
        auto_columns: auto_track_list(),
        auto_rows: auto_track_list(),
    })
}

pub fn grid_area_lines(raw: &str) -> Option<[&str; 4]> {
    let parts = split_grid_line_parts(raw)?;
    if parts.is_empty() || parts.len() > 4 {
        return None;
    }
    let row_start = parts[0];
    let row_start_omitted = if grid_custom_ident(row_start) {
        row_start
    } else {
        "auto"
    };
    let column_start = parts.get(1).copied().unwrap_or(row_start_omitted);
    let row_end = parts.get(2).copied().unwrap_or(row_start_omitted);
    let column_end = parts
        .get(3)
        .copied()
        .unwrap_or(if grid_custom_ident(column_start) {
            column_start
        } else {
            "auto"
        });
    Some([row_start, column_start, row_end, column_end])
}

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

// A zero depth translation has the same matrix as a two-dimensional translation.
// Keep an explicit operation even for the identity: transform still creates a
// containing block. Percentages are not valid on the depth axis.
fn zero_depth(text: &str) -> bool {
    // A nonzero exponent literal can underflow when parsed as f64.
    !text.bytes().any(|b| b.is_ascii_digit() && b != b'0')
        && numeric_length(text)
            .is_some_and(|length| length.value == 0. && length.unit != m::LengthUnit::Percent)
}

/// Parse the bounded two-dimensional CSS `translate` property into the model transform value.
pub fn translate_value(raw: &str, parse_length: impl Fn(&str) -> Option<m::Length>) -> Option<V> {
    let parts = css_components(raw.trim())?;
    let zero = || m::Length {
        value: 0.,
        unit: m::LengthUnit::Px,
    };
    let (x, y) = match parts.as_slice() {
        [x] => (parse_length(x)?, zero()),
        [x, y] => (parse_length(x)?, parse_length(y)?),
        [x, y, z] if zero_depth(z) => (parse_length(x)?, parse_length(y)?),
        _ => return None,
    };
    Some(V::Transforms {
        operations: vec![m::TransformOperation::Translate(m::TranslateOperation {
            translate: m::TranslateAxes { x, y },
        })],
    })
}

/// Parse the CSS Transforms 2 `scale` property into the model transform value.
/// The grammar is `none | [ <number> | <percentage> ]{1,3}` where a percentage is the
/// same scaling as the number divided by 100, an omitted y defaults to x, and an omitted
/// z defaults to 1. `none` is not a transform at all, so it stays unresolved text here
/// for the cascade's none handling; a z other than exactly 1 is a 3d scaling the
/// two-dimensional model cannot represent.
pub fn scale_value(raw: &str) -> Option<V> {
    let parts = css_components(raw.trim())?;
    if parts.is_empty() || parts.len() > 3 {
        return None;
    }
    let mut numbers = Vec::with_capacity(parts.len());
    for part in parts {
        // A percentage is the same scaling as the number divided by 100, so percentage
        // calculations evaluate against the number type in this property's context.
        let value = if let Some(percent) = part.strip_suffix('%') {
            percent
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())?
                / 100.0
        } else if let Some(number) = crate::evaluation::numeric_calc(part) {
            number
        } else {
            match crate::evaluation::calc_value(part, &std::collections::BTreeMap::new()) {
                Some(crate::evaluation::CalcValue::Length(m::Length {
                    value,
                    unit: m::LengthUnit::Percent,
                })) if value.is_finite() => value / 100.0,
                _ => return None,
            }
        };
        numbers.push(value);
    }
    let x = numbers[0];
    let y = numbers.get(1).copied().unwrap_or(x);
    let z = numbers.get(2).copied().unwrap_or(1.0);
    if z != 1.0 {
        return None;
    }
    Some(V::Transforms {
        operations: vec![m::TransformOperation::Scale(m::ScaleOperation {
            scale: m::ScaleAxes { x, y },
        })],
    })
}

fn parse_angle_literal_degrees(raw: &str) -> Option<f64> {
    let raw = raw.trim();
    let lower = raw.to_ascii_lowercase();
    let (number, factor) = if let Some(num) = lower.strip_suffix("turn") {
        (num, 360.0)
    } else if let Some(num) = lower.strip_suffix("grad") {
        (num, 0.9)
    } else if let Some(num) = lower.strip_suffix("deg") {
        (num, 1.0)
    } else {
        (lower.strip_suffix("rad")?, 180.0 / std::f64::consts::PI)
    };
    let value = number
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())?;
    let degrees = value * factor;
    degrees
        .is_finite()
        .then_some(if degrees == 0.0 { 0.0 } else { degrees })
}

#[derive(Clone, Copy)]
enum AngleCalcValue {
    Angle(f64),
    Number(f64),
}

#[derive(Clone, Debug)]
enum AngleCalcToken {
    Angle(f64),
    Number(f64),
    Op(char),
    LParen,
    RParen,
}

fn tokenize_angle_calc(inner: &str) -> Option<Vec<AngleCalcToken>> {
    let bytes = inner.as_bytes();
    let mut index = 0;
    let mut tokens = Vec::new();
    while index < bytes.len() {
        let byte = bytes[index];
        if byte.is_ascii_whitespace() {
            index += 1;
            continue;
        }
        if byte == b'(' {
            tokens.push(AngleCalcToken::LParen);
            index += 1;
            continue;
        }
        if byte == b')' {
            tokens.push(AngleCalcToken::RParen);
            index += 1;
            continue;
        }
        let unary_position = matches!(
            tokens.last(),
            None | Some(AngleCalcToken::Op(_)) | Some(AngleCalcToken::LParen)
        );
        if matches!(byte, b'+' | b'-' | b'*' | b'/') {
            let signed_number = matches!(byte, b'+' | b'-')
                && unary_position
                && bytes
                    .get(index + 1)
                    .is_some_and(|next| next.is_ascii_digit() || *next == b'.');
            if !signed_number {
                tokens.push(AngleCalcToken::Op(byte as char));
                index += 1;
                continue;
            }
        }
        let start = index;
        if matches!(bytes[index], b'+' | b'-') {
            index += 1;
        }
        while index < bytes.len()
            && !bytes[index].is_ascii_whitespace()
            && !matches!(bytes[index], b'(' | b')' | b'*' | b'/')
        {
            if index > start
                && matches!(bytes[index], b'+' | b'-')
                && !matches!(bytes[index - 1], b'e' | b'E')
            {
                break;
            }
            index += 1;
        }
        let word = &inner[start..index];
        if word.eq_ignore_ascii_case("calc") && bytes.get(index) == Some(&b'(') {
            continue;
        }
        if let Some(degrees) = parse_angle_literal_degrees(word) {
            tokens.push(AngleCalcToken::Angle(degrees));
        } else if let Ok(number) = word.parse::<f64>()
            && number.is_finite()
        {
            tokens.push(AngleCalcToken::Number(number));
        } else {
            return None;
        }
    }
    Some(tokens)
}

fn eval_angle_calc_expr(tokens: &[AngleCalcToken], pos: &mut usize) -> Option<AngleCalcValue> {
    let mut left = eval_angle_calc_term(tokens, pos)?;
    while let Some(AngleCalcToken::Op(op @ ('+' | '-'))) = tokens.get(*pos) {
        *pos += 1;
        let right = eval_angle_calc_term(tokens, pos)?;
        let sign = if *op == '+' { 1.0 } else { -1.0 };
        left = match (left, right) {
            (AngleCalcValue::Angle(a), AngleCalcValue::Angle(b)) => {
                let sum = a + sign * b;
                sum.is_finite().then_some(AngleCalcValue::Angle(sum))?
            }
            (AngleCalcValue::Number(a), AngleCalcValue::Number(b)) => {
                let sum = a + sign * b;
                sum.is_finite().then_some(AngleCalcValue::Number(sum))?
            }
            (AngleCalcValue::Angle(_), AngleCalcValue::Number(_))
            | (AngleCalcValue::Number(_), AngleCalcValue::Angle(_)) => return None,
        };
    }
    Some(left)
}

fn eval_angle_calc_term(tokens: &[AngleCalcToken], pos: &mut usize) -> Option<AngleCalcValue> {
    let mut left = eval_angle_calc_factor(tokens, pos)?;
    while let Some(AngleCalcToken::Op(op @ ('*' | '/'))) = tokens.get(*pos) {
        *pos += 1;
        let right = eval_angle_calc_factor(tokens, pos)?;
        left = match (*op, left, right) {
            ('*', AngleCalcValue::Angle(a), AngleCalcValue::Number(n))
            | ('*', AngleCalcValue::Number(n), AngleCalcValue::Angle(a)) => {
                let prod = a * n;
                prod.is_finite().then_some(AngleCalcValue::Angle(prod))?
            }
            ('*', AngleCalcValue::Number(a), AngleCalcValue::Number(b)) => {
                let prod = a * b;
                prod.is_finite().then_some(AngleCalcValue::Number(prod))?
            }
            ('/', AngleCalcValue::Angle(a), AngleCalcValue::Number(n)) if n != 0.0 => {
                let quot = a / n;
                quot.is_finite().then_some(AngleCalcValue::Angle(quot))?
            }
            ('/', AngleCalcValue::Angle(a), AngleCalcValue::Angle(b)) if b != 0.0 => {
                let quot = a / b;
                quot.is_finite().then_some(AngleCalcValue::Number(quot))?
            }
            ('/', AngleCalcValue::Number(a), AngleCalcValue::Number(b)) if b != 0.0 => {
                let quot = a / b;
                quot.is_finite().then_some(AngleCalcValue::Number(quot))?
            }
            _ => return None,
        };
    }
    Some(left)
}

fn eval_angle_calc_factor(tokens: &[AngleCalcToken], pos: &mut usize) -> Option<AngleCalcValue> {
    match tokens.get(*pos)? {
        AngleCalcToken::Op('+') => {
            *pos += 1;
            eval_angle_calc_factor(tokens, pos)
        }
        AngleCalcToken::Op('-') => {
            *pos += 1;
            match eval_angle_calc_factor(tokens, pos)? {
                AngleCalcValue::Angle(a) => Some(AngleCalcValue::Angle(-a)),
                AngleCalcValue::Number(n) => Some(AngleCalcValue::Number(-n)),
            }
        }
        AngleCalcToken::LParen => {
            *pos += 1;
            let value = eval_angle_calc_expr(tokens, pos)?;
            if !matches!(tokens.get(*pos), Some(AngleCalcToken::RParen)) {
                return None;
            }
            *pos += 1;
            Some(value)
        }
        AngleCalcToken::Angle(degrees) => {
            *pos += 1;
            Some(AngleCalcValue::Angle(*degrees))
        }
        AngleCalcToken::Number(number) => {
            *pos += 1;
            Some(AngleCalcValue::Number(*number))
        }
        AngleCalcToken::Op('*' | '/') | AngleCalcToken::RParen => None,
        AngleCalcToken::Op(_) => None,
    }
}

fn angle_degrees(raw: &str) -> Option<f64> {
    let raw = raw.trim();
    if let Some(degrees) = parse_angle_literal_degrees(raw) {
        return Some(degrees);
    }
    let inner = raw
        .strip_prefix("calc(")
        .or_else(|| raw.strip_prefix("CALC("))
        .and_then(|rest| rest.strip_suffix(')'))?;
    let tokens = tokenize_angle_calc(inner)?;
    let mut pos = 0;
    let value = eval_angle_calc_expr(&tokens, &mut pos)?;
    if pos != tokens.len() {
        return None;
    }
    match value {
        AngleCalcValue::Angle(degrees) if degrees.is_finite() => {
            Some(if degrees == 0.0 { 0.0 } else { degrees })
        }
        AngleCalcValue::Angle(_) | AngleCalcValue::Number(_) => None,
    }
}

/// Parse the CSS Transforms 2 `rotate` property into the two-dimensional model transform value.
/// The grammar is `none | <angle> | [ x | y | z | <number>{3} ] && <angle>`.
/// `none` stays unresolved text here for the cascade's none handling; 3D axis rotations
/// outside the Z axis cannot be represented in two dimensions and stay unresolved.
pub fn rotate_value(raw: &str) -> Option<V> {
    let parts = css_components(raw.trim())?;
    let z_axis_sign = |a: &str, b: &str, c: &str| -> Option<f64> {
        let nx = a.parse::<f64>().ok().filter(|v| v.is_finite())?;
        let ny = b.parse::<f64>().ok().filter(|v| v.is_finite())?;
        let nz = c.parse::<f64>().ok().filter(|v| v.is_finite())?;
        if nx == 0.0 && ny == 0.0 && nz != 0.0 {
            Some(if nz > 0.0 { 1.0 } else { -1.0 })
        } else {
            None
        }
    };
    let degrees = match parts.as_slice() {
        [angle] => angle_degrees(angle)?,
        [first, second] if first.eq_ignore_ascii_case("z") => angle_degrees(second)?,
        [first, second] if second.eq_ignore_ascii_case("z") => angle_degrees(first)?,
        [a, b, c, d] => {
            if let Some(sign) = z_axis_sign(a, b, c) {
                sign * angle_degrees(d)?
            } else {
                z_axis_sign(b, c, d)? * angle_degrees(a)?
            }
        }
        _ => return None,
    };
    let degrees = if degrees == 0.0 { 0.0 } else { degrees };
    Some(V::Transforms {
        operations: vec![m::TransformOperation::Rotate(m::RotateOperation {
            rotate: m::RotateDegrees { degrees },
        })],
    })
}

/// Parse the bounded CSS `transform` shorthand for two-dimensional translate, scale and
/// rotate functions. Functions outside that closed subset stay unresolved.
pub fn transform_value(raw: &str, parse_length: impl Fn(&str) -> Option<m::Length>) -> Option<V> {
    parse_transform_list(raw, parse_length, true)
}

fn parse_transform_list(
    raw: &str,
    parse_length: impl Fn(&str) -> Option<m::Length>,
    css: bool,
) -> Option<V> {
    let raw = raw.trim();
    if raw.is_empty() || raw.eq_ignore_ascii_case("none") {
        return None;
    }
    let parts = css_components(raw)?;
    let mut operations = Vec::new();
    for part in parts {
        let open = part.find('(')?;
        if !part.ends_with(')') {
            return None;
        }
        let name = &part[..open];
        let inner = &part[open + 1..part.len() - 1];
        let args: Vec<&str> = if inner.contains(',') {
            inner.split(',').map(str::trim).collect()
        } else {
            inner.split_ascii_whitespace().collect()
        };
        let operation = match (name, args.as_slice()) {
            ("translate", [x]) | ("translate", [x, _]) if args.len() <= 2 => {
                let y = if args.len() == 2 {
                    parse_length(args[1])?
                } else {
                    m::Length {
                        value: 0.,
                        unit: m::LengthUnit::Px,
                    }
                };
                m::TransformOperation::Translate(m::TranslateOperation {
                    translate: m::TranslateAxes {
                        x: parse_length(x)?,
                        y,
                    },
                })
            }
            ("translate3d", [x, y, z]) if css && inner.contains(',') && zero_depth(z) => {
                m::TransformOperation::Translate(m::TranslateOperation {
                    translate: m::TranslateAxes {
                        x: parse_length(x)?,
                        y: parse_length(y)?,
                    },
                })
            }
            ("translateZ", [z]) if css && zero_depth(z) => {
                m::TransformOperation::Translate(m::TranslateOperation {
                    translate: m::TranslateAxes {
                        x: m::Length {
                            value: 0.,
                            unit: m::LengthUnit::Px,
                        },
                        y: m::Length {
                            value: 0.,
                            unit: m::LengthUnit::Px,
                        },
                    },
                })
            }
            ("translateX", [x]) | ("translateY", [x]) => {
                let zero = m::Length {
                    value: 0.,
                    unit: m::LengthUnit::Px,
                };
                let (x, y) = if name == "translateX" {
                    (parse_length(x)?, zero)
                } else {
                    (zero, parse_length(x)?)
                };
                m::TransformOperation::Translate(m::TranslateOperation {
                    translate: m::TranslateAxes { x, y },
                })
            }
            ("scale", [x]) | ("scale", [x, _]) if args.len() <= 2 => {
                let x = x.trim().parse::<f64>().ok().filter(|v| v.is_finite())?;
                let y = if args.len() == 2 {
                    args[1]
                        .trim()
                        .parse::<f64>()
                        .ok()
                        .filter(|v| v.is_finite())?
                } else {
                    x
                };
                m::TransformOperation::Scale(m::ScaleOperation {
                    scale: m::ScaleAxes { x, y },
                })
            }
            ("scaleX", [x]) | ("scaleY", [x]) => {
                let value = x.trim().parse::<f64>().ok().filter(|v| v.is_finite())?;
                let (x, y) = if name == "scaleX" {
                    (value, 1.0)
                } else {
                    (1.0, value)
                };
                m::TransformOperation::Scale(m::ScaleOperation {
                    scale: m::ScaleAxes { x, y },
                })
            }
            ("rotate", [degrees]) => {
                let degrees = degrees
                    .strip_suffix("deg")
                    .unwrap_or(degrees)
                    .trim()
                    .parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite())?;
                m::TransformOperation::Rotate(m::RotateOperation {
                    rotate: m::RotateDegrees { degrees },
                })
            }
            // CSS Transforms 1 §10.1: a zero-angle skew is the identity transform
            // function. The model has no skew operation, so only this exactly
            // representable identity form may be dropped; non-zero skews stay unsupported.
            ("skew", [x]) | ("skew", [x, _]) if args.len() <= 2 => {
                let zero = |text: &str| {
                    text.strip_suffix("deg")
                        .unwrap_or(text)
                        .trim()
                        .parse::<f64>()
                        .ok()
                        .is_some_and(|value| value == 0.0)
                };
                if !zero(x) || (args.len() == 2 && !zero(args[1])) {
                    return None;
                }
                continue;
            }
            ("skewX", [x]) | ("skewY", [x]) => {
                let zero = x
                    .strip_suffix("deg")
                    .unwrap_or(x)
                    .trim()
                    .parse::<f64>()
                    .ok()
                    .is_some_and(|value| value == 0.0);
                if !zero {
                    return None;
                }
                continue;
            }
            _ => return None,
        };
        operations.push(operation);
    }
    // CSS transform lists apply right-to-left to the painted point, so the model's
    // paint-time order is the reverse of the written order.
    operations.reverse();
    (!operations.is_empty()).then_some(V::Transforms { operations })
}

/// Parse the SVG `transform` presentation attribute value. SVG 2 makes the attribute a
/// presentation attribute of the CSS transform property but keeps backward-compatible
/// attribute parsing, where unitless numbers are user units for translations and degrees
/// for rotations; CSS stylesheets instead require units outside zero (SVG 2 §8.4.2).
pub fn svg_transform_attribute_value(raw: &str) -> Option<V> {
    parse_transform_list(
        raw,
        |part| {
            numeric_length(part).or_else(|| {
                part.trim()
                    .parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite())
                    .map(|value| m::Length {
                        value,
                        unit: m::LengthUnit::Px,
                    })
            })
        },
        false,
    )
}

/// Parse CSS Box Sizing `aspect-ratio` into its positive width/height quotient.
/// `auto` alone is the initial keyword; `auto <ratio>` keeps the ratio because it is
/// the preferred fallback when no intrinsic ratio exists. Other grammar stays unsupported.
pub fn aspect_ratio(raw: &str) -> Option<V> {
    let words: Vec<&str> = raw.split_ascii_whitespace().collect();
    let (has_auto, ratio_words) = match words.as_slice() {
        [one] if one.eq_ignore_ascii_case("auto") => {
            return Some(V::Keyword {
                value: "auto".into(),
            });
        }
        [first, rest @ ..] if first.eq_ignore_ascii_case("auto") => (true, rest),
        rest => (false, rest),
    };
    let mut ratio_text: String = ratio_words.concat();
    if ratio_text.is_empty() {
        return None;
    }
    if has_auto && ratio_text.starts_with('/') {
        ratio_text.remove(0);
    }
    let ratio = if let Some((width, height)) = ratio_text.split_once('/') {
        let width = width.parse::<f64>().ok()?;
        let height = height.parse::<f64>().ok()?;
        if width > 0.0 && height > 0.0 {
            width / height
        } else {
            return None;
        }
    } else {
        ratio_text.parse::<f64>().ok()?
    };
    (ratio.is_finite() && ratio > 0.0).then_some(V::Number { value: ratio })
}

pub fn border_width_keyword_px(raw: &str) -> Option<f64> {
    if raw.eq_ignore_ascii_case("thin") {
        Some(1.0)
    } else if raw.eq_ignore_ascii_case("medium") {
        Some(3.0)
    } else if raw.eq_ignore_ascii_case("thick") {
        Some(5.0)
    } else {
        None
    }
}

pub fn nonnegative_length(value: &V) -> bool {
    match value {
        V::Length { value, .. } => *value >= 0.,
        V::Clamp {
            min,
            preferred,
            max,
        } => min.value >= 0. && preferred.value >= 0. && max.value >= 0.,
        V::LengthExpression { .. }
        | V::Color { .. }
        | V::Number { .. }
        | V::Keyword { .. }
        | V::Tracks { .. }
        | V::GridAreas { .. }
        | V::GridLine { .. }
        | V::Transforms { .. }
        | V::FillLayers { .. }
        | V::Filters { .. }
        | V::Image { .. }
        | V::ClipShape { .. }
        | V::ScrollbarColor { .. }
        | V::FontFeatures { .. }
        | V::FontVariationAxes { .. }
        | V::DashPattern { .. }
        | V::NineSlice { .. }
        | V::TextShadows { .. }
        | V::BorderSpacing { .. }
        | V::Position { .. }
        | V::Token { .. }
        | V::Unresolved { .. } => false,
    }
}
/// Percentages need a measured space advance, not a containing block.
pub fn word_spacing(raw: &str) -> Option<V> {
    if raw.trim().eq_ignore_ascii_case("normal") {
        return Some(V::Keyword {
            value: "normal".into(),
        });
    }
    if raw.contains('%') {
        return None;
    }
    letter_spacing(raw)
}

pub fn letter_spacing(raw: &str) -> Option<V> {
    let raw = raw.trim();
    if raw.parse::<f64>().ok() == Some(0.) {
        return Some(V::Length {
            value: 0.,
            unit: m::LengthUnit::Px,
        });
    }
    length(raw)
}

pub fn line_height(raw: &str) -> Option<V> {
    let raw = raw.trim();
    if let Ok(value) = raw.parse::<f64>() {
        return (value.is_finite() && value >= 0.).then_some(V::Number { value });
    }
    length(raw).filter(nonnegative_length)
}

pub fn size_property(name: &str) -> Option<P> {
    Some(match name {
        "width" => P::Width,
        "height" => P::Height,
        "border-width" => P::BorderWidth,
        "min-width" => P::MinWidth,
        "max-width" => P::MaxWidth,
        "min-height" => P::MinHeight,
        "max-height" => P::MaxHeight,
        _ => return None,
    })
}
pub fn size_value(property: P, raw: &str) -> Option<V> {
    let raw = raw.trim();
    if property == P::BorderWidth {
        return uniform_length(raw, 4, false);
    }
    if raw.eq_ignore_ascii_case("fit-content")
        && matches!(property, P::Width | P::Height | P::MinWidth)
    {
        return Some(V::Keyword {
            value: "fit".into(),
        });
    }
    // CSS Sizing 3 §4.1: the intrinsic size keywords are union-model size
    // vocabulary under their specification spellings.
    if matches!(
        raw.to_ascii_lowercase().as_str(),
        "max-content" | "min-content"
    ) {
        return Some(V::Keyword {
            value: raw.to_ascii_lowercase(),
        });
    }
    if raw.eq_ignore_ascii_case("auto") && !matches!(property, P::MaxWidth | P::MaxHeight) {
        return Some(V::Keyword {
            value: "auto".into(),
        });
    }
    if raw.eq_ignore_ascii_case("none") && matches!(property, P::MaxWidth | P::MaxHeight) {
        return Some(V::Keyword {
            value: "none".into(),
        });
    }
    if raw.parse::<f64>().ok() == Some(0.) {
        return Some(V::Length {
            value: 0.,
            unit: m::LengthUnit::Px,
        });
    }
    length(raw).filter(nonnegative_length)
}
pub fn grow_factor(raw: &str) -> Option<V> {
    raw.trim()
        .parse::<f64>()
        .ok()
        .filter(|n| n.is_finite() && *n >= 0.)
        .map(|value| V::Number { value })
}

// A scalar model property can preserve shorthand only if all sides agree.
fn uniform_length(raw: &str, max_values: usize, allow_percent: bool) -> Option<V> {
    let parse = |word: &str| {
        if word.parse::<f64>().ok() == Some(0.) {
            return Some(V::Length {
                value: 0.,
                unit: m::LengthUnit::Px,
            });
        }
        length(word).filter(|v| {
            nonnegative_length(v)
                && (allow_percent
                    || !matches!(v, V::Length { unit, .. } if *unit == m::LengthUnit::Percent))
        })
    };
    let mut words = raw.split_ascii_whitespace();
    let first = parse(words.next()?)?;
    for (index, word) in words.enumerate() {
        if index + 1 >= max_values || parse(word)? != first {
            return None;
        }
    }
    Some(first)
}

pub fn uniform_gap(raw: &str) -> Option<V> {
    uniform_length(raw, 2, true)
}

pub const PADDING: &[P] = &[
    P::PaddingTop,
    P::PaddingEnd,
    P::PaddingBottom,
    P::PaddingStart,
];
// Both spellings use CSS property names here. Start/end stay logical, including in RTL.
pub fn spacing(name: &str) -> Option<&'static [P]> {
    Some(match name {
        "padding" => PADDING,
        "padding-inline" => &[P::PaddingStart, P::PaddingEnd],
        "padding-block" => &[P::PaddingTop, P::PaddingBottom],
        "padding-top" => &[P::PaddingTop],
        "padding-bottom" => &[P::PaddingBottom],
        "padding-inline-start" => &[P::PaddingStart],
        "padding-inline-end" => &[P::PaddingEnd],
        "margin" => &[P::MarginTop, P::MarginEnd, P::MarginBottom, P::MarginStart],
        "margin-inline" => &[P::MarginStart, P::MarginEnd],
        "margin-block" => &[P::MarginTop, P::MarginBottom],
        "margin-top" => &[P::MarginTop],
        "margin-bottom" => &[P::MarginBottom],
        "margin-inline-start" => &[P::MarginStart],
        "margin-inline-end" => &[P::MarginEnd],
        _ => return None,
    })
}

pub fn spacing_value(name: &str, raw: &str) -> Option<V> {
    if name.starts_with("margin") && raw == "auto" {
        return Some(V::Keyword {
            value: "auto".into(),
        });
    }
    let value = if raw == "0" {
        V::Length {
            value: 0.,
            unit: m::LengthUnit::Px,
        }
    } else {
        length(raw)?
    };
    if name.starts_with("padding") && !nonnegative_length(&value) {
        return None;
    }
    Some(value)
}

/// Two-value `gap` as axis longhands (CSS Box Alignment 3 §8.1). Only for the built-CSS
/// cascade table, where later `row-gap`/`column-gap` declarations compete by source order;
/// static extraction paths without that cascade keep their scalar `gap` handling.
pub fn gap_shorthand(name: &str, raw: &str) -> Option<Vec<(P, V)>> {
    if !matches!(name, "gap" | "grid-gap") {
        return None;
    }
    let values = raw
        .split_ascii_whitespace()
        .map(length)
        .collect::<Option<Vec<V>>>()?;
    match values.as_slice() {
        // Equal axes keep the scalar `gap` first, as extraction has always emitted it;
        // the axis longhands follow so the per-axis cascade can still compete.
        [one] => Some(vec![
            (P::Gap, one.clone()),
            (P::RowGap, one.clone()),
            (P::ColumnGap, one.clone()),
        ]),
        [row, column] if row == column => Some(vec![
            (P::Gap, row.clone()),
            (P::RowGap, row.clone()),
            (P::ColumnGap, column.clone()),
        ]),
        [row, column] => Some(vec![
            (P::RowGap, row.clone()),
            (P::ColumnGap, column.clone()),
        ]),
        _ => None,
    }
}

/// Decompose the CSS Multi-column `columns` shorthand (CSS Multi-column 1 §3.3):
/// `<column-width> || <column-count>`. An omitted longhand resets to its initial `auto`.
pub fn columns_shorthand(name: &str, raw: &str) -> Option<Vec<(P, V)>> {
    if name != "columns" {
        return None;
    }
    let words: Vec<&str> = raw.split_ascii_whitespace().collect();
    if words.is_empty() || words.len() > 2 {
        return None;
    }
    let mut width = None;
    let mut count = None;
    for word in words {
        if word.eq_ignore_ascii_case("auto") {
            if width.is_none() {
                width = Some(V::Keyword {
                    value: "auto".into(),
                });
            } else if count.is_none() {
                count = Some(V::Keyword {
                    value: "auto".into(),
                });
            } else {
                return None;
            }
        } else if let Ok(number) = word.parse::<f64>()
            && number.is_finite()
            && number >= 1.0
            && number.fract() == 0.0
        {
            if count.replace(V::Number { value: number }).is_some() {
                return None;
            }
        } else {
            let value = length(word).filter(nonnegative_length)?;
            if width.replace(value).is_some() {
                return None;
            }
        }
    }
    let auto = || V::Keyword {
        value: "auto".into(),
    };
    Some(vec![
        (P::ColumnWidth, width.unwrap_or_else(auto)),
        (P::ColumnCount, count.unwrap_or_else(auto)),
    ])
}

const FLEX_FLOW_PROPERTY: &str = "flex-flow";

/// Read `flex-flow`: the CSS text of its direction and of its wrap mode, where given.
pub fn flex_flow(raw: &str) -> Option<(Option<&'static str>, Option<&'static str>)> {
    let mut direction = None;
    let mut wrap = Vec::new();
    let words = raw.to_ascii_lowercase();
    for word in words.split_ascii_whitespace() {
        let known = ["row", "row-reverse", "column", "column-reverse"]
            .into_iter()
            .find(|known| *known == word);
        match known {
            Some(_) if direction.is_some() => return None,
            Some(known) => direction = Some(known),
            None => wrap.push(word),
        }
    }
    let wrap = match wrap.as_slice() {
        [] => None,
        words => Some(match flex_wrap(words)? {
            "balance-reverse" => "wrap-reverse balance",
            same => same,
        }),
    };
    (direction.is_some() || wrap.is_some()).then_some((direction, wrap))
}

/// The model keyword of a CSS Flexbox 2 `flex-wrap` value:
/// `nowrap | [ wrap | wrap-reverse ] || balance`.
fn flex_wrap(words: &[&str]) -> Option<&'static str> {
    Some(match words {
        ["nowrap"] => "nowrap",
        ["wrap"] => "wrap",
        ["wrap-reverse"] => "wrap-reverse",
        ["balance"] | ["wrap", "balance"] | ["balance", "wrap"] => "balance",
        ["wrap-reverse", "balance"] | ["balance", "wrap-reverse"] => "balance-reverse",
        _ => return None,
    })
}

// Physical left/right only have a direction-independent logical mapping when equal.
pub fn shorthand(name: &str, raw: &str) -> Option<Vec<(P, V)>> {
    if let Some(parts) = columns_shorthand(name, raw) {
        return Some(parts);
    }
    if name == FLEX_FLOW_PROPERTY {
        let (direction, wrap) = flex_flow(raw)?;
        let dir_value = flex_keyword(
            "flex-direction",
            Some(direction.unwrap_or("row")),
            direction.unwrap_or("row"),
        )?
        .1;
        let wrap_value = flex_keyword(
            "flex-wrap",
            Some(wrap.unwrap_or("nowrap")),
            wrap.unwrap_or("nowrap"),
        )?
        .1;
        return Some(vec![(P::Direction, dir_value), (P::Wrap, wrap_value)]);
    }
    if name == "transform-origin" {
        let (x, y) = transform_origin(raw)?;
        return Some(vec![(P::TransformOriginX, x), (P::TransformOriginY, y)]);
    }
    if matches!(
        name,
        "padding-inline" | "margin-inline" | "padding-block" | "margin-block"
    ) && raw.trim().starts_with("calc(")
        && raw.trim().ends_with(')')
    {
        let value = spacing_value(name, raw.trim())?;
        return Some(
            spacing(name)?
                .iter()
                .copied()
                .map(|p| (p, value.clone()))
                .collect(),
        );
    }
    if matches!(
        name,
        "padding-inline" | "margin-inline" | "padding-block" | "margin-block"
    ) {
        let mut words = raw.split_ascii_whitespace();
        let start = spacing_value(name, words.next()?)?;
        let end = match words.next() {
            Some(word) => spacing_value(name, word)?,
            None => start.clone(),
        };
        if words.next().is_some() {
            return None;
        }
        return Some(spacing(name)?.iter().copied().zip([start, end]).collect());
    }
    if !matches!(name, "margin" | "padding") {
        return None;
    }
    let values: Vec<_> = raw
        .split_ascii_whitespace()
        .map(|word| spacing_value(name, word))
        .collect::<Option<_>>()?;
    let sides = match values.as_slice() {
        [vertical, horizontal] => [vertical, horizontal, vertical, horizontal],
        [top, horizontal, bottom] => [top, horizontal, bottom, horizontal],
        [top, right, bottom, left] if right == left => [top, right, bottom, left],
        _ => return None,
    };
    Some(
        spacing(name)?
            .iter()
            .copied()
            .zip(sides.into_iter().cloned())
            .collect(),
    )
}

pub fn alignment_keyword(name: &str, value: &str) -> Option<&'static str> {
    match (name, value) {
        (
            "align-items" | "justify-items" | "align-self" | "justify-self",
            "start" | "flex-start",
        ) => Some("start"),
        ("align-items" | "justify-items" | "align-self" | "justify-self", "end" | "flex-end") => {
            Some("end")
        }
        ("align-items" | "justify-items" | "align-self" | "justify-self", "center") => {
            Some("center")
        }
        ("align-items" | "justify-items" | "align-self" | "justify-self", "stretch") => {
            Some("stretch")
        }
        ("align-items" | "justify-items" | "align-self" | "justify-self", "baseline") => {
            Some("baseline")
        }
        ("align-self" | "justify-self", "auto") => Some("auto"),
        // CSS Anchor Positioning 1 §3.3.1: center on the anchor of an anchored box.
        ("align-self" | "justify-self", "anchor-center") => Some("anchorCenter"),
        ("justify-content" | "align-content", "start" | "flex-start") => Some("start"),
        ("justify-content" | "align-content", "end" | "flex-end") => Some("end"),
        ("justify-content" | "align-content", "center") => Some("center"),
        ("justify-content" | "align-content", "stretch") => Some("stretch"),
        ("align-content", "baseline") => Some("baseline"),
        ("justify-content" | "align-content", "space-between") => Some("spaceBetween"),
        ("justify-content" | "align-content", "space-around") => Some("spaceAround"),
        ("justify-content" | "align-content", "space-evenly") => Some("spaceEvenly"),
        _ => None,
    }
}

pub fn flex_keyword(name: &str, literal: Option<&str>, source: &str) -> Option<(Vec<P>, V)> {
    let property = match name {
        "align-items" => P::AlignItems,
        "justify-items" => P::JustifyItems,
        "justify-self" => P::JustifySelf,
        "align-self" => P::AlignSelf,
        "align-content" => P::AlignContent,
        "justify-content" => P::JustifyContent,
        "flex-direction" => P::Direction,
        "flex-wrap" => P::Wrap,
        _ => return None,
    };
    let value = literal.map(str::trim).map(str::to_ascii_lowercase);
    let keyword = match name {
        "flex-direction" => match value.as_deref() {
            Some(v @ ("row" | "column" | "row-reverse" | "column-reverse")) => Some(v),
            _ => None,
        },
        "flex-wrap" => value
            .as_deref()
            .and_then(|v| flex_wrap(&v.split_ascii_whitespace().collect::<Vec<_>>())),
        _ => value.as_deref().and_then(|v| alignment_keyword(name, v)),
    };
    let value = match keyword {
        Some(v) => V::Keyword { value: v.into() },
        None => V::Unresolved {
            text: source.into(),
            reason: "Unsupported flex layout value".into(),
            refinement: None,
        },
    };
    Some((vec![property], value))
}

pub fn unresolved_alignment(raw: &str) -> V {
    V::Unresolved {
        text: raw.into(),
        reason: "Unsupported alignment shorthand value".into(),
        refinement: None,
    }
}

/// Decompose the CSS place-* shorthands. A missing second value repeats the first.
/// Values outside the simple keyword subset stay unresolved on both longhands rather
/// than guessing how multi-keyword baseline or overflow-position grammar splits.
pub fn alignment_shorthand(name: &str, raw: &str) -> Option<Vec<(P, V)>> {
    let (first, second) = match name {
        "place-items" => (P::AlignItems, P::JustifyItems),
        "place-self" => (P::AlignSelf, P::JustifySelf),
        "place-content" => (P::AlignContent, P::JustifyContent),
        _ => return None,
    };
    let first_css = match name {
        "place-items" => "align-items",
        "place-self" => "align-self",
        _ => "align-content",
    };
    let second_css = match name {
        "place-items" => "justify-items",
        "place-self" => "justify-self",
        _ => "justify-content",
    };
    let words: Vec<_> = raw.split_ascii_whitespace().collect();
    let parsed = match words.as_slice() {
        [one] => Some((*one, *one)),
        [first_value, second_value] => Some((*first_value, *second_value)),
        _ => None,
    }
    .filter(|(a, b)| {
        alignment_keyword(first_css, a).is_some() && alignment_keyword(second_css, b).is_some()
    });
    if let Some((a, b)) = parsed {
        return Some(vec![
            (
                first,
                V::Keyword {
                    value: alignment_keyword(first_css, a)?.into(),
                },
            ),
            (
                second,
                V::Keyword {
                    value: alignment_keyword(second_css, b)?.into(),
                },
            ),
        ]);
    }
    let unresolved = unresolved_alignment(raw);
    Some(vec![(first, unresolved.clone()), (second, unresolved)])
}

pub fn css_ident(raw: &str) -> Option<String> {
    let mut out = String::new();
    let mut index = 0;
    while index < raw.len() {
        let c = raw[index..].chars().next()?;
        if c != '\\' {
            out.push(c);
            index += c.len_utf8();
            continue;
        }
        index += 1;
        let first = raw[index..].chars().next()?;
        if matches!(first, '\n' | '\r' | '\x0c') {
            return None;
        }
        if first.is_ascii_hexdigit() {
            let digits_start = index;
            let mut digits = 0;
            while digits < 6 {
                let Some(c) = raw[index..].chars().next() else {
                    break;
                };
                if !c.is_ascii_hexdigit() {
                    break;
                }
                index += c.len_utf8();
                digits += 1;
            }
            let value = u32::from_str_radix(&raw[digits_start..index], 16).ok()?;
            out.push(if value == 0 {
                '\u{fffd}'
            } else {
                char::from_u32(value).unwrap_or('\u{fffd}')
            });
            let mut chars = raw[index..].chars();
            match chars.next() {
                Some('\r') => {
                    index += 1;
                    if chars.next() == Some('\n') {
                        index += 1;
                    }
                }
                Some(c) if c.is_ascii_whitespace() => index += c.len_utf8(),
                _ => {}
            }
        } else {
            out.push(first);
            index += first.len_utf8();
        }
    }
    (!out.is_empty()).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flex_wrap_keeps_direction_and_balance_apart() {
        for (raw, expected) in [
            ("wrap balance", Some("balance")),
            ("BALANCE", Some("balance")),
            ("balance wrap-reverse", Some("balance-reverse")),
            ("wrap-reverse", Some("wrap-reverse")),
            ("nowrap balance", None),
            ("balance balance", None),
        ] {
            let words = raw.to_ascii_lowercase();
            let words: Vec<_> = words.split(' ').collect();
            assert_eq!(flex_wrap(&words), expected, "{raw}");
        }
        assert_eq!(
            flex_flow("wrap-reverse column balance"),
            Some((Some("column"), Some("wrap-reverse balance")))
        );
        assert_eq!(flex_flow("row row"), None);
        assert_eq!(flex_flow(""), None);
    }

    #[test]
    fn length_prefix_check_is_safe_on_multibyte_text() {
        // A value whose sixth byte falls inside a multi-byte code point must not
        // panic; it is simply not a length.
        for raw in ["12\u{fe0e}\u{fe0e}", "ab\u{1f642}x", "\u{e9}\u{e9}\u{e9}"] {
            assert!(length(raw).is_none(), "{raw:?}");
        }
    }

    #[test]
    fn unequal_gap_decomposes_to_axis_longhands_without_scalar_gap() {
        let parts = gap_shorthand("gap", "4px 6px").expect("gap shorthand");
        assert_eq!(
            parts,
            vec![
                (
                    P::RowGap,
                    V::Length {
                        value: 4.0,
                        unit: m::LengthUnit::Px
                    }
                ),
                (
                    P::ColumnGap,
                    V::Length {
                        value: 6.0,
                        unit: m::LengthUnit::Px
                    }
                ),
            ]
        );
    }

    #[test]
    fn named_colors_match_their_srgb_coordinates_and_remain_context_free() {
        for (name, hex) in [
            ("WhItE", "#ffffff"),
            ("  black ", "#000000"),
            ("Green", "#008000"),
            ("lime", "#00ff00"),
            ("aqua", "#00ffff"),
            ("cyan", "#00ffff"),
            ("RebeccaPurple", "#663399"),
            ("LightSlateGray", "#778899"),
            ("lightslategrey", "#778899"),
            ("yellowgreen", "#9acd32"),
            ("transparent", "#00000000"),
        ] {
            assert_eq!(
                color(name),
                Some(V::Color {
                    value: hex.into(),
                    css: None
                }),
                "{name}"
            );
        }
        for invalid in [
            "currentColor",
            "CanvasText",
            "inherit",
            "var(--ink)",
            "white smoke",
            "red()",
            "blueish",
            "Ｗhite",
        ] {
            assert!(color(invalid).is_none(), "{invalid}");
        }
        assert_eq!(
            color("color-mix(in srgb, RED 50%, DodgerBlue)"),
            color("color-mix(in srgb, #ff0000 50%, #1e90ff)")
        );
    }

    #[test]
    fn cie_lab_and_lch_convert_to_the_srgb_a_compiler_emits_as_fallback() {
        // CSS compilers emit an sRGB fallback before an `@supports (color: lab(...))`
        // override. Each pair below is such a fallback and its Lab form; converting the
        // Lab form through CSS Color 4 must reproduce the fallback hex exactly.
        for (lab, hex) in [
            ("lab(90.952% 0 -.0000119209)", "#e5e5e5"),
            ("lab(35.7244% 0 -.00000596046)", "#545454"),
            ("lab(88.3966% -1.20768 -3.51993)", "#d9dfe4"),
            ("lab(27.8806% .774384 -11.0783)", "#3c4253"),
            ("lab(100% 0 0/.1)", "#ffffff1a"),
            ("lab(0% 0 0)", "#000000"),
            ("LAB(100 0 0)", "#ffffff"),
        ] {
            assert_eq!(
                color(lab),
                Some(V::Color {
                    value: hex.into(),
                    css: None
                }),
                "{lab}"
            );
        }
        // LCH is the polar form of the same space: hue does not matter at zero chroma,
        // and 100% chroma is 150.
        assert_eq!(color("lch(90.952% 0 270deg)"), color("lab(90.952% 0 0)"));
        assert_eq!(
            color("lch(50% 100% 0)"),
            color("lab(50% 150 0)"),
            "percentage chroma"
        );
        assert_eq!(
            color("lch(50% 40 90deg)").map(|v| format!("{v:?}")),
            color("lab(50% 0 40)").map(|v| format!("{v:?}"))
        );
        // Lightness clamps at parsed-value time; malformed input is not a color.
        assert_eq!(color("lab(120% 0 0)"), color("lab(100% 0 0)"));
        assert_eq!(color("lab(50% 0)"), None);
        assert_eq!(color("lab(50% 0 0 0)"), None);
        assert_eq!(color("lch(50% 10 nonsense)"), None);
    }

    #[test]
    fn color_mix_uses_premultiplied_alpha_against_transparent() {
        let value = color("color-mix(in srgb, #d4d4d4 70%, transparent)").expect("color mix");
        let V::Color { value, .. } = value else {
            panic!("expected color")
        };
        assert!(value.starts_with("#d4d4d4"), "{value}");
        assert!(value.len() == 9, "{value}");
        assert!(
            !value.ends_with("94"),
            "channels must not be darkened: {value}"
        );
    }

    #[test]
    fn oklab_color_mix_with_transparent_keeps_interpolation_space_and_scales_alpha() {
        let value = color("color-mix(in oklab, #ffffff 6%, transparent)").expect("color mix");
        let V::Color { value, css } = value else {
            panic!("expected color")
        };
        assert_eq!(value, "#ffffff0f");
        let css = css.expect("oklab color-mix keeps its interpolation space");
        assert!(css.starts_with("oklab("), "{css}");
        assert!(css.ends_with(" / 0.06)"), "{css}");
    }

    #[test]
    fn oklab_color_mix_preserves_exact_oklch_input_components() {
        let value = color("color-mix(in oklab, oklch(96.8% .007 247.896) 25%, transparent)")
            .expect("color mix");
        assert_eq!(
            value,
            V::Color {
                value: "#f1f5f940".into(),
                css: Some("oklab(0.968 -0.00263402 -0.00648552 / 0.25)".into())
            }
        );
    }

    fn origin_pair(raw: &str) -> (V, V) {
        transform_origin(raw).expect("transform-origin must parse")
    }

    fn length_value(value: &V) -> (f64, m::LengthUnit) {
        let V::Length { value, unit } = value else {
            panic!("expected length: {value:?}")
        };
        (*value, *unit)
    }

    #[test]
    fn transform_origin_parses_keyword_percentage_and_length_forms() {
        let (x, y) = origin_pair("left");
        assert_eq!(length_value(&x), (0.0, m::LengthUnit::Percent));
        assert_eq!(length_value(&y), (50.0, m::LengthUnit::Percent));

        let (x, y) = origin_pair("top");
        assert_eq!(length_value(&x), (50.0, m::LengthUnit::Percent));
        assert_eq!(length_value(&y), (0.0, m::LengthUnit::Percent));

        let (x, y) = origin_pair("10px top");
        assert_eq!(length_value(&x), (10.0, m::LengthUnit::Px));
        assert_eq!(length_value(&y), (0.0, m::LengthUnit::Percent));

        let (x, y) = origin_pair("right 20%");
        assert_eq!(length_value(&x), (100.0, m::LengthUnit::Percent));
        assert_eq!(length_value(&y), (20.0, m::LengthUnit::Percent));

        let (x, y) = origin_pair("center right");
        assert_eq!(length_value(&x), (100.0, m::LengthUnit::Percent));
        assert_eq!(length_value(&y), (50.0, m::LengthUnit::Percent));

        let (x, y) = origin_pair("initial");
        assert_eq!(length_value(&x), (50.0, m::LengthUnit::Percent));
        assert_eq!(length_value(&y), (50.0, m::LengthUnit::Percent));
        let (x, y) = origin_pair("unset");
        assert_eq!(length_value(&x), (50.0, m::LengthUnit::Percent));
        assert_eq!(length_value(&y), (50.0, m::LengthUnit::Percent));
        assert!(matches!(
            origin_pair("inherit"),
            (V::Keyword { .. }, V::Keyword { .. })
        ));
        assert!(transform_origin("revert").is_none());
        assert!(transform_origin("revert-layer").is_none());
    }

    #[test]
    fn numeric_length_parses_container_query_units() {
        for (text, value, unit) in [
            ("10cqw", 10.0, m::LengthUnit::Cqw),
            ("2.5cqh", 2.5, m::LengthUnit::Cqh),
            ("7cqi", 7.0, m::LengthUnit::Cqi),
            ("3cqb", 3.0, m::LengthUnit::Cqb),
            ("1cqmin", 1.0, m::LengthUnit::Cqmin),
            ("12cqmax", 12.0, m::LengthUnit::Cqmax),
        ] {
            assert_eq!(
                numeric_length(text),
                Some(m::Length { value, unit }),
                "{text}"
            );
        }
        // `cqmin`/`cqmax` must win over a `cq` prefix parse; invalid suffixes stay rejected.
        assert!(numeric_length("10cq").is_none());
        assert!(numeric_length("10cqx").is_none());
        assert!(numeric_length("10cqww").is_none());
    }

    #[test]
    fn container_query_lengths_export_as_plain_typed_lengths() {
        // Unlike viewport units the container query units are representable in the model
        // as-is, so they do not need the unresolved-with-refinement wrapper.
        let value = length("4cqh").expect("length");
        assert_eq!(
            value,
            V::Length {
                value: 4.0,
                unit: m::LengthUnit::Cqh
            }
        );
        assert!(!needs_refinement(&value));
        assert_eq!(export_value(value.clone(), "4cqh"), value);
    }

    #[test]
    fn transform_origin_accepts_a_lenient_non_percent_z_component() {
        let (x, y) = origin_pair("left 20% 5px");
        assert_eq!(length_value(&x), (0.0, m::LengthUnit::Percent));
        assert_eq!(length_value(&y), (20.0, m::LengthUnit::Percent));
        assert!(transform_origin("left top 5%").is_none());
        assert!(transform_origin("left right").is_none());
        assert!(transform_origin("top bottom").is_none());
        assert!(transform_origin("10px left").is_none());
        assert!(transform_origin("bottom 10px").is_none());
        assert!(transform_origin("left 10px").is_some());
        assert!(transform_origin("10px bottom").is_some());
        assert!(transform_origin("bottom left").is_some());
    }

    #[test]
    fn transform_origin_keeps_math_functions_as_single_components() {
        let (x, y) = origin_pair("clamp(1px, 2px, 3px) bottom");
        assert!(matches!(x, V::Clamp { .. }));
        assert_eq!(length_value(&y), (100.0, m::LengthUnit::Percent));
        let (x, _) = origin_pair("calc(10px + 2px) bottom");
        assert_eq!(length_value(&x), (12.0, m::LengthUnit::Px));
        let (x, _) = origin_pair("calc(100% - 10px) bottom");
        assert!(matches!(x, V::LengthExpression { .. }));
    }

    #[test]
    fn planar_translations_keep_an_operation_and_preserve_composition() {
        let identity = transform_value("translate(0,0)", numeric_length);
        assert!(identity.is_some());
        for text in ["translateZ(0)", "translateZ(0px)", "translate3d(0,0,0rem)"] {
            assert_eq!(transform_value(text, numeric_length), identity);
        }
        assert_eq!(
            transform_value("scale(2) translate3d(50%, -1rem, 0)", numeric_length),
            transform_value("scale(2) translate(50%, -1rem)", numeric_length)
        );
        assert_eq!(
            translate_value("50% -1rem 0px", numeric_length),
            translate_value("50% -1rem", numeric_length)
        );
        for text in [
            "translateZ(1px)",
            "translateZ(0%)",
            "translateZ(1e-900px)",
            "translate3d(1px 0 0)",
            "translate3d(1px,0,1px)",
            "translateZ(var(--z))",
        ] {
            assert!(transform_value(text, numeric_length).is_none(), "{text}");
        }
        assert!(translate_value("0 0 1px", numeric_length).is_none());
        assert!(svg_transform_attribute_value("translate3d(1,2,0)").is_none());
        assert!(svg_transform_attribute_value("translateZ(0)").is_none());
    }

    #[test]
    fn transform_parses_bounded_translate_scale_and_rotate() {
        let Some(V::Transforms { operations }) =
            transform_value("translate(-50%, 1rem)", numeric_length)
        else {
            panic!("translate transform");
        };
        assert_eq!(operations.len(), 1);
        let Some(V::Transforms { operations }) =
            transform_value("scale(2) rotate(15deg)", numeric_length)
        else {
            panic!("scale rotate transform");
        };
        assert_eq!(operations.len(), 2);
        assert!(transform_value("matrix(1, 0, 0, 1, 0, 0)", numeric_length).is_none());
        assert!(transform_value("none", numeric_length).is_none());
    }
}

/// Validated family names in declaration order, retaining quotes and escaped commas.
pub fn font_family_parts(raw: &str) -> Option<Vec<String>> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut quote = None;
    let mut escaped = false;
    for c in raw.trim().chars() {
        if escaped {
            current.push(c);
            escaped = false;
            continue;
        }
        if c == '\\' {
            current.push(c);
            escaped = true;
            continue;
        }
        if let Some(mark) = quote {
            if c == mark {
                quote = None;
            }
            current.push(c);
            continue;
        }
        match c {
            '"' | '\'' => {
                quote = Some(c);
                current.push(c);
            }
            ',' => {
                parts.push(current.trim().to_owned());
                current.clear();
            }
            _ => current.push(c),
        }
    }
    if quote.is_some() {
        return None;
    }
    parts.push(current.trim().to_owned());
    if parts.iter().any(|part| part.is_empty()) {
        return None;
    }
    fn valid_unquoted_identifiers(part: &str) -> bool {
        part.split_ascii_whitespace().all(|word| {
            let mut chars = word.chars();
            let Some(first) = chars.next() else {
                return false;
            };
            let valid_start = |c: char| c.is_ascii_alphabetic() || c == '_' || !c.is_ascii();
            let valid_continue =
                |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_') || !c.is_ascii();
            (valid_start(first) || first == '-' && chars.clone().next().is_some_and(valid_start))
                && chars.all(valid_continue)
        })
    }
    fn valid_quoted_family(part: &str) -> bool {
        let Some(mark) = part.chars().next().filter(|c| matches!(c, '"' | '\'')) else {
            return false;
        };
        let mut escaped = false;
        for (index, c) in part.char_indices().skip(1) {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == mark {
                return part[index + c.len_utf8()..].trim().is_empty();
            }
        }
        false
    }
    for part in parts.iter() {
        if matches!(
            part.to_ascii_lowercase().as_str(),
            "initial" | "inherit" | "unset" | "revert" | "revert-layer" | "default"
        ) {
            return None;
        }
        let valid = if part.starts_with('"') || part.starts_with('\'') {
            valid_quoted_family(part)
        } else {
            valid_unquoted_identifiers(part)
        };
        if !valid {
            return None;
        }
    }
    Some(parts)
}

pub fn font_family_list(raw: &str) -> Option<String> {
    let parts = font_family_parts(raw)?;
    let parts: Vec<String> = parts
        .into_iter()
        .map(|part| {
            if part == "BlinkMacSystemFont" {
                "\"system-ui\"".into()
            } else if !part.starts_with('"')
                && !part.starts_with('\'')
                && part.split_ascii_whitespace().count() > 1
            {
                format!("\"{part}\"")
            } else {
                part
            }
        })
        .collect();
    Some(parts.join(", "))
}

#[cfg(test)]
mod font_family_tests {
    #[test]
    fn font_family_list_uses_browser_canonical_multiword_quoting() {
        assert_eq!(
            super::font_family_list(
                "-apple-system, BlinkMacSystemFont, Segoe UI, Roboto, Helvetica Neue, Arial, sans-serif"
            ),
            Some(
                "-apple-system, \"system-ui\", \"Segoe UI\", Roboto, \"Helvetica Neue\", Arial, sans-serif"
                    .into()
            )
        );
        assert_eq!(
            super::font_family_list("\"Already Quoted\", monospace"),
            Some("\"Already Quoted\", monospace".into())
        );
    }
}
