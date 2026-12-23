//! CSS Color 4 notations outside the Lab family
//! (<https://www.w3.org/TR/css-color-4/>): `hsl()`, `hwb()` and `color()`.
//! Each reader returns gamma-encoded sRGB channels; values outside the sRGB gamut stay
//! unclamped so mixes keep the exact coordinates.

type Rgb = [f64; 3];
type Matrix = [Rgb; 3];

// Linear-light RGB to linear-light sRGB: the product of the CSS Color 4 §18 matrices.
const DISPLAY_P3: Matrix = [
    [1.2249401762805598, -0.22494017628055996, 0.0],
    [-0.04205695470968816, 1.042_056_954_709_688, 0.0],
    [
        -0.019637554590334432,
        -0.07863604555063188,
        1.0982736001409663,
    ],
];
const A98_RGB: Matrix = [
    [1.3983557439607783, -0.398_355_743_960_778_3, 0.0],
    [0.0, 1.0, 0.0],
    [0.0, -0.04292898929447326, 1.0429289892944733],
];
const REC2020: Matrix = [
    [
        1.6604910021084345,
        -0.587_641_138_788_549_5,
        -0.072_849_863_319_884_88,
    ],
    [
        -0.12455047452159074,
        1.1328998971259603,
        -0.008_349_422_604_369_477,
    ],
    [
        -0.018150763354905303,
        -0.10057889800800739,
        1.1187296613629127,
    ],
];
const XYZ_D65: Matrix = [
    [3.2409699419045226, -1.537383177570094, -0.4986107602930034],
    [-0.9692436362808796, 1.8759675015077202, 0.04155505740717559],
    [
        0.05563007969699366,
        -0.20397695888897652,
        1.0569715142428786,
    ],
];
const D50_TO_D65: Matrix = [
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
const PROPHOTO_TO_XYZ_D50: Matrix = [
    [0.7977666449006423, 0.13518129740053308, 0.0313477341283922],
    [0.2880748288194013, 0.711835234241873, 0.00008993693872564],
    [0.0, 0.0, 0.8251046025104602],
];

fn multiply(matrix: &Matrix, v: Rgb) -> Rgb {
    matrix.map(|row| row[0] * v[0] + row[1] * v[1] + row[2] * v[2])
}

fn signed(value: f64, transfer: impl Fn(f64) -> f64) -> f64 {
    transfer(value.abs()).copysign(value)
}

fn srgb_decode(value: f64) -> f64 {
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

fn srgb_encode(value: f64) -> f64 {
    if value <= 0.0031308 {
        value * 12.92
    } else {
        1.055 * value.powf(1.0 / 2.4) - 0.055
    }
}

fn encode(linear: Rgb) -> Rgb {
    linear.map(|value| signed(value, srgb_encode))
}

/// Channels of one non-Lab colour function, with its alpha.
pub(crate) fn read(raw: &str) -> Option<(Rgb, f64)> {
    let (name, rest) = raw.split_once('(')?;
    let inner = rest.strip_suffix(')')?;
    let (channels, alpha) = split_channels(inner)?;
    let rgb = match name {
        "hsl" | "hsla" => {
            let [hue, saturation, lightness] = channels.as_slice() else {
                return None;
            };
            hsl(
                hue_degrees(hue)?,
                percent(saturation)?.max(0.0),
                percent(lightness)?,
            )
        }
        "hwb" => {
            let [hue, white, black] = channels.as_slice() else {
                return None;
            };
            hwb(hue_degrees(hue)?, percent(white)?, percent(black)?)
        }
        "color" => {
            let [space, first, second, third] = channels.as_slice() else {
                return None;
            };
            let values = [channel(first)?, channel(second)?, channel(third)?];
            match *space {
                "srgb" => values,
                "srgb-linear" => encode(values),
                "display-p3" => encode(multiply(
                    &DISPLAY_P3,
                    values.map(|v| signed(v, srgb_decode)),
                )),
                "a98-rgb" => encode(multiply(
                    &A98_RGB,
                    values.map(|v| signed(v, |v| v.powf(563.0 / 256.0))),
                )),
                "rec2020" => {
                    let decode = |value: f64| {
                        const ALPHA: f64 = 1.09929682680944;
                        const BETA: f64 = 0.018053968510807;
                        if value < BETA * 4.5 {
                            value / 4.5
                        } else {
                            ((value + ALPHA - 1.0) / ALPHA).powf(1.0 / 0.45)
                        }
                    };
                    encode(multiply(&REC2020, values.map(|v| signed(v, decode))))
                }
                "prophoto-rgb" => {
                    let decode = |value: f64| {
                        if value <= 16.0 / 512.0 {
                            value / 16.0
                        } else {
                            value.powf(1.8)
                        }
                    };
                    let xyz = multiply(&PROPHOTO_TO_XYZ_D50, values.map(|v| signed(v, decode)));
                    encode(multiply(&XYZ_D65, multiply(&D50_TO_D65, xyz)))
                }
                "xyz" | "xyz-d65" => encode(multiply(&XYZ_D65, values)),
                "xyz-d50" => encode(multiply(&XYZ_D65, multiply(&D50_TO_D65, values))),
                _ => return None,
            }
        }
        _ => return None,
    };
    rgb.iter()
        .all(|value| value.is_finite())
        .then_some((rgb, alpha))
}

// Legacy comma syntax and modern space syntax with an optional `/ alpha`.
fn split_channels(inner: &str) -> Option<(Vec<&str>, f64)> {
    let mut channels: Vec<&str>;
    let alpha;
    if inner.contains(',') {
        channels = inner.split(',').map(str::trim).collect();
        alpha = (channels.len() == 4).then(|| channels.pop()).flatten();
    } else {
        let (color, tail) = match inner.split_once('/') {
            Some((color, tail)) => (color, Some(tail.trim())),
            None => (inner, None),
        };
        channels = color.split_ascii_whitespace().collect();
        alpha = tail;
    }
    if channels.iter().any(|channel| channel.is_empty()) {
        return None;
    }
    let alpha = match alpha {
        Some(alpha) => channel(alpha)?.clamp(0.0, 1.0),
        None => 1.0,
    };
    Some((channels, alpha))
}

fn channel(raw: &str) -> Option<f64> {
    if raw == "none" {
        return Some(0.0);
    }
    match raw.strip_suffix('%') {
        Some(value) => Some(value.parse::<f64>().ok()? / 100.0),
        None => raw.parse().ok(),
    }
}

// `hsl()` and `hwb()` percentages; the modern syntax also takes the bare number.
fn percent(raw: &str) -> Option<f64> {
    if raw == "none" {
        return Some(0.0);
    }
    Some(raw.strip_suffix('%').unwrap_or(raw).parse::<f64>().ok()? / 100.0)
}

fn hue_degrees(raw: &str) -> Option<f64> {
    if raw == "none" {
        return Some(0.0);
    }
    raw.parse::<f64>()
        .ok()
        .or_else(|| crate::value::angle_or_zero(raw))
}

fn hsl(hue: f64, saturation: f64, lightness: f64) -> Rgb {
    let hue = hue.rem_euclid(360.0);
    let amplitude = saturation * lightness.min(1.0 - lightness);
    [0.0, 8.0, 4.0].map(|n| {
        let k = (n + hue / 30.0) % 12.0;
        lightness - amplitude * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)
    })
}

fn hwb(hue: f64, white: f64, black: f64) -> Rgb {
    if white + black >= 1.0 {
        return [white / (white + black); 3];
    }
    hsl(hue, 1.0, 0.5).map(|value| value * (1.0 - white - black) + white)
}
