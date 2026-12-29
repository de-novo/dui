//! Reads the CSS colors that a model or a browser writes.

use crate::js;

/// Red, green, blue and alpha, each from 0 to 1.
pub type Color = [f64; 4];

/// The largest channel difference. Alpha counts in 255 steps.
pub fn distance(a: &Color, b: &Color) -> f64 {
    let rgb = (0..3).fold(0., |far, at| js::max(far, (a[at] - b[at]).abs()));
    js::max(rgb, (a[3] - b[3]).abs() * 255.)
}

fn hex(text: &str) -> Option<Color> {
    let digits = text.strip_prefix('#').unwrap_or(text);
    if !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let full: String = match digits.len() {
        3 | 4 => digits.chars().flat_map(|c| [c, c]).collect(),
        6 | 8 => digits.to_owned(),
        _ => return None,
    };
    let channel = |at: usize| {
        let pair = full.get(at..at + 2)?;
        Some(f64::from(u8::from_str_radix(pair, 16).ok()?) / 255.)
    };
    Some([
        channel(0)?,
        channel(2)?,
        channel(4)?,
        channel(6).unwrap_or(1.),
    ])
}

/// What stands between the parentheses of the named function.
fn arguments<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let (head, rest) = text.split_at_checked(name.len())?;
    let inside = rest.strip_prefix('(')?.strip_suffix(')')?;
    (head.eq_ignore_ascii_case(name) && !inside.contains(')')).then_some(inside)
}

fn rgb(text: &str) -> Option<Color> {
    let inside = arguments(text, "rgb").or_else(|| arguments(text, "rgba"))?;
    let parts: Vec<_> = inside
        .split(|c| js::is_space(c) || matches!(c, ',' | '/'))
        .filter(|part| !part.is_empty())
        .collect();
    let [r, g, b, rest @ ..] = parts.as_slice() else {
        return None;
    };
    let channel = |part: &str| {
        let value = js::parse_float(part);
        let value = if part.ends_with('%') {
            value * 255. / 100.
        } else {
            value
        };
        value.is_finite().then_some(value / 255.)
    };
    let alpha = rest.first().map_or(1., |part| js::parse_float(part));
    Some([channel(r)?, channel(g)?, channel(b)?, alpha])
}

fn oklab_channels(lightness: f64, a: f64, b: f64) -> [f64; 3] {
    let l = (lightness + 0.3963377774 * a + 0.2158037573 * b).powi(3);
    let m = (lightness - 0.1055613458 * a - 0.0638541729 * b).powi(3);
    let s = (lightness - 0.0894841775 * a - 1.291485548 * b).powi(3);
    [
        4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
        -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
        -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s,
    ]
    .map(|linear| {
        let size = linear.abs();
        let encoded = if size > 0.0031308 {
            1.055 * size.powf(1. / 2.4) - 0.055
        } else {
            12.92 * size
        };
        (if linear < 0. { -encoded } else { encoded }).clamp(0., 1.)
    })
}

/// Three numbers and an optional alpha after a slash. The last two may be negative
/// where `signed` says so.
fn numbers(text: &str, signed: bool) -> Option<Color> {
    let (channels, alpha) = match text.split_once('/') {
        Some((channels, alpha)) => (channels, Some(js::trim(alpha))),
        None => (text, None),
    };
    let decimal = |text: &str| {
        !text.is_empty()
            && text
                .bytes()
                .all(|byte| byte.is_ascii_digit() || byte == b'.')
    };
    let mut out = [1.; 4];
    let mut words = js::words(channels);
    for (index, channel) in out.iter_mut().take(3).enumerate() {
        let word = words.next()?;
        let unsigned = if signed && index > 0 {
            word.strip_prefix('-').unwrap_or(word)
        } else {
            word
        };
        if !decimal(unsigned) {
            return None;
        }
        *channel = js::parse_float(word);
    }
    if let Some(alpha) = alpha {
        let (digits, scale) = match alpha.strip_suffix('%') {
            Some(digits) => (digits, 100.),
            None => (alpha, 1.),
        };
        if !decimal(digits) {
            return None;
        }
        out[3] = js::parse_float(digits) / scale;
    }
    words.next().is_none().then_some(out)
}

/// `color(srgb …)`, `oklch(…)` and `oklab(…)` as computed values print them.
fn function(text: &str) -> Option<Color> {
    if let Some(inside) = arguments(text, "color") {
        let (space, channels) = inside.split_once(js::is_space)?;
        return space
            .eq_ignore_ascii_case("srgb")
            .then(|| numbers(channels, false))?;
    }
    let [lightness, a, b, alpha] = if let Some(inside) = arguments(text, "oklch") {
        let [lightness, chroma, hue, alpha] = numbers(inside, false)?;
        let hue = hue * std::f64::consts::PI / 180.;
        [lightness, chroma * hue.cos(), chroma * hue.sin(), alpha]
    } else {
        numbers(arguments(text, "oklab")?, true)?
    };
    let [r, g, b] = oklab_channels(lightness, a, b);
    Some([r, g, b, alpha])
}

pub fn parse(text: &str) -> Option<Color> {
    let text = js::trim(text);
    hex(text).or_else(|| rgb(text)).or_else(|| function(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(text: &str) -> Option<[f64; 4]> {
        parse(text).map(|color| color.map(|channel| js::round(channel * 255.)))
    }

    #[test]
    fn every_notation_gives_channels() {
        for (text, expected) in [
            (" #f00 ", [255., 0., 0., 255.]),
            ("#0080ff80", [0., 128., 255., 128.]),
            ("abc", [170., 187., 204., 255.]),
            ("rgba(1, 2, 3, 0)", [1., 2., 3., 0.]),
            ("RGB(100% 0% 50% / 1)", [255., 0., 128., 255.]),
            ("color(srgb 1 0.5 0 / 50%)", [255., 128., 0., 128.]),
            ("oklch(0.627955 0.257683 29.2339)", [255., 0., 0., 255.]),
            (
                "oklab(0.627955 0.224863 0.125846 / 0.2)",
                [255., 0., 0., 51.],
            ),
        ] {
            assert_eq!(bytes(text), Some(expected), "{text}");
        }
        for text in [
            "#12345",
            "rgb(1, 2)",
            "red",
            "",
            "color(srgb 1 1)",
            "oklch(1 -1 1)",
        ] {
            assert_eq!(bytes(text), None, "{text}");
        }
    }
}
