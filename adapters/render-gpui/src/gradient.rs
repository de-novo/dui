//! Gradient fills: geometry, stop placement and colour interpolation, sampled per device
//! pixel. GPUI's own gradient has two stops and one geometry, so every gradient is drawn
//! from here.
use crate::{RenderEnv, fill_length_px, parse_fill_color, ripple};
use serde_json::Value;
use std::{cell::RefCell, collections::BTreeMap, sync::Arc};

pub(crate) mod mesh;

type Channels = [f32; 4];

/// Whether a paint is drawn from here.
pub(crate) fn is_gradient(kind: Option<&str>) -> bool {
    matches!(
        kind,
        Some("linearGradient" | "radialGradient" | "conicGradient" | "meshGradient")
    )
}

#[derive(Clone, Copy)]
struct Stop {
    position: f32,
    color: [f32; 4],
    /// Fraction of the way to the next stop where the halfway colour falls.
    middle: f32,
}

#[derive(Clone, Copy)]
enum Geometry {
    /// Unit direction and full length of the gradient line through the tile's centre.
    Line {
        direction: (f32, f32),
        length: f32,
        center: (f32, f32),
    },
    Ellipse {
        center: (f32, f32),
        radius: (f32, f32),
    },
    Turn {
        center: (f32, f32),
        from: f32,
    },
}

impl Geometry {
    fn position(self, x: f32, y: f32) -> f32 {
        match self {
            Self::Line {
                direction,
                length,
                center,
            } => {
                ((x - center.0) * direction.0 + (y - center.1) * direction.1) / length.max(1e-6)
                    + 0.5
            }
            Self::Ellipse { center, radius } => {
                ((x - center.0) / radius.0.max(1e-6)).hypot((y - center.1) / radius.1.max(1e-6))
            }
            Self::Turn { center, from } => {
                let degrees = (y - center.1).atan2(x - center.0).to_degrees() + 90.0 - from;
                degrees.rem_euclid(360.0) / 360.0
            }
        }
    }

    /// The length that absolute stop positions are measured against.
    fn length(self) -> f32 {
        match self {
            Self::Line { length, .. } => length,
            Self::Ellipse { radius, .. } => radius.0,
            Self::Turn { .. } => 1.0,
        }
    }
}

pub(crate) fn center(paint: &Value, width: f32, height: f32, env: &RenderEnv) -> (f32, f32) {
    let axis = |name: &str, size: f32| {
        let axis = paint.get("center").and_then(|center| center.get(name));
        let alignment = axis
            .and_then(|axis| axis.get("alignment"))
            .and_then(Value::as_f64)
            .unwrap_or(0.5) as f32;
        size * alignment + fill_length_px(axis.and_then(|axis| axis.get("offset")), size, env)
    };
    (axis("x", width), axis("y", height))
}

fn geometry(paint: &Value, width: f32, height: f32, env: &RenderEnv) -> Option<Geometry> {
    match paint.get("kind").and_then(Value::as_str)? {
        "linearGradient" => {
            // A corner line is perpendicular to the diagonal between its neighbours.
            let direction = match paint.get("corner").and_then(Value::as_str) {
                Some(corner) => {
                    let x = if corner.ends_with("Right") { 1.0 } else { -1.0 };
                    let y = if corner.starts_with("bottom") {
                        1.0
                    } else {
                        -1.0
                    };
                    let length = width.hypot(height).max(1e-6);
                    (x * height / length, y * width / length)
                }
                None => {
                    let angle = paint.get("angle").and_then(Value::as_f64)?.to_radians();
                    (angle.sin() as f32, -angle.cos() as f32)
                }
            };
            Some(Geometry::Line {
                direction,
                length: width * direction.0.abs() + height * direction.1.abs(),
                center: (width / 2.0, height / 2.0),
            })
        }
        "radialGradient" => {
            let center = center(paint, width, height, env);
            let circle = paint.get("shape").and_then(Value::as_str) == Some("circle");
            if let Some(radius) = paint.get("radius") {
                return Some(Geometry::Ellipse {
                    center,
                    radius: (
                        fill_length_px(radius.get("x"), width, env).max(0.0),
                        fill_length_px(radius.get("y"), height, env).max(0.0),
                    ),
                });
            }
            let extent = paint.get("extent").and_then(Value::as_str)?;
            let far = extent.starts_with("farthest");
            let side = |position: f32, size: f32| {
                let (start, end) = (position.abs(), (size - position).abs());
                if far { start.max(end) } else { start.min(end) }
            };
            let (x, y) = (side(center.0, width), side(center.1, height));
            let radius = match (circle, extent.ends_with("Corner")) {
                (true, true) => (x.hypot(y), x.hypot(y)),
                (true, false) => {
                    let radius = if far { x.max(y) } else { x.min(y) };
                    (radius, radius)
                }
                // Same aspect ratio as the matching side ellipse, through the corner.
                (false, true) => (x * std::f32::consts::SQRT_2, y * std::f32::consts::SQRT_2),
                (false, false) => (x, y),
            };
            Some(Geometry::Ellipse { center, radius })
        }
        "conicGradient" => Some(Geometry::Turn {
            center: center(paint, width, height, env),
            from: paint
                .get("fromAngle")
                .and_then(Value::as_f64)
                .unwrap_or(0.0) as f32,
        }),
        _ => None,
    }
}

/// CSS Images 4 §3.5.3 stop fix-up: missing ends are 0 and 1, positions never decrease,
/// and runs without a position are evenly spaced.
fn stops(paint: &Value, length: f32, env: &RenderEnv) -> Option<Vec<Stop>> {
    let position = |value: Option<&Value>| {
        value.map(|value| fill_length_px(Some(value), length, env) / length.max(1e-6))
    };
    let mut raw: Vec<(Option<f32>, [f32; 4], Option<f32>)> = Vec::new();
    for stop in paint.get("stops").and_then(Value::as_array)? {
        let (red, green, blue, alpha) = stop
            .get("color")
            .and_then(Value::as_str)
            .and_then(parse_fill_color)?;
        let color = [red, green, blue, alpha].map(|channel| f32::from(channel) / 255.0);
        let hint = position(stop.get("hint"));
        match (position(stop.get("start")), position(stop.get("end"))) {
            (start, Some(end)) => {
                raw.push((start.or(Some(end)), color, None));
                raw.push((Some(end), color, hint));
            }
            (start, None) => raw.push((start, color, hint)),
        }
    }
    if raw.len() < 2 {
        return None;
    }
    let last = raw.len() - 1;
    raw[0].0.get_or_insert(0.0);
    raw[last].0.get_or_insert(1.0);
    let mut floor = f32::NEG_INFINITY;
    for (position, _, hint) in &mut raw {
        if let Some(position) = position {
            *position = position.max(floor);
            floor = *position;
        }
        if let Some(hint) = hint {
            *hint = hint.max(floor);
            floor = *hint;
        }
    }
    let mut out: Vec<Stop> = Vec::with_capacity(raw.len());
    let mut index = 0;
    while index < raw.len() {
        let (position, color, _) = raw[index];
        if let Some(position) = position {
            out.push(Stop {
                position,
                color,
                middle: 0.5,
            });
            index += 1;
            continue;
        }
        let end = (index..raw.len()).find(|&next| raw[next].0.is_some())?;
        let (from, to) = (out.last()?.position, raw[end].0?);
        let gaps = (end - index + 1) as f32;
        for (step, stop) in raw[index..end].iter().enumerate() {
            out.push(Stop {
                position: from + (to - from) * (step + 1) as f32 / gaps,
                color: stop.1,
                middle: 0.5,
            });
        }
        index = end;
    }
    for index in 0..last {
        if let Some(hint) = raw[index].2 {
            let span = out[index + 1].position - out[index].position;
            if span > 0.0 {
                out[index].middle = ((hint - out[index].position) / span).clamp(0.0, 1.0);
            }
        }
    }
    Some(out)
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Space {
    Srgb,
    SrgbLinear,
    DisplayP3,
    A98,
    Prophoto,
    Rec2020,
    Lab,
    Oklab,
    Lch,
    Oklch,
    Hsl,
    Hwb,
}

#[derive(Clone, Copy)]
enum Hue {
    Shorter,
    Longer,
    Increasing,
    Decreasing,
}

type Matrix = [[f32; 3]; 3];

fn multiply(matrix: &Matrix, v: [f32; 3]) -> [f32; 3] {
    matrix.map(|row| row[0] * v[0] + row[1] * v[1] + row[2] * v[2])
}

fn signed(value: f32, transfer: impl Fn(f32) -> f32) -> f32 {
    transfer(value.abs()).copysign(value)
}

/// sRGB to linear light.
pub(crate) fn decode(value: f32) -> f32 {
    signed(value, |value| {
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    })
}

/// Linear light to sRGB.
pub(crate) fn encode(value: f32) -> f32 {
    signed(value, |value| {
        if value <= 0.0031308 {
            value * 12.92
        } else {
            1.055 * value.powf(1.0 / 2.4) - 0.055
        }
    })
}

// CSS Color 4 §18 matrices, combined into one step from or to linear-light sRGB.
const TO_P3: Matrix = [
    [0.822_461_97, 0.177_538_03, 0.0],
    [0.033_194_2, 0.966_805_8, 0.0],
    [0.017_082_63, 0.072_397_44, 0.910_519_93],
];
const FROM_P3: Matrix = [
    [1.224_940_2, -0.224_940_18, 0.0],
    [-0.042_056_955, 1.042_057, 0.0],
    [-0.019_637_555, -0.078_636_05, 1.098_273_6],
];

/// An sRGB color in Display P3.
pub(crate) fn to_display_p3(color: [f32; 3]) -> [f32; 3] {
    multiply(&TO_P3, color.map(decode)).map(encode)
}

/// A Display P3 color in sRGB; a channel may lie outside `[0, 1]`.
pub(crate) fn from_display_p3(color: [f32; 3]) -> [f32; 3] {
    multiply(&FROM_P3, color.map(decode)).map(encode)
}

const TO_A98: Matrix = [
    [0.715_125_6, 0.284_874_4, 0.0],
    [0.0, 1.0, 0.0],
    [0.0, 0.041_161_945, 0.958_838_05],
];
const FROM_A98: Matrix = [
    [1.398_355_7, -0.398_355_74, 0.0],
    [0.0, 1.0, 0.0],
    [0.0, -0.042_928_99, 1.042_929],
];
const TO_REC2020: Matrix = [
    [0.627_403_9, 0.329_283_03, 0.043_313_066],
    [0.069_097_29, 0.919_540_4, 0.011_362_316],
    [0.016_391_44, 0.088_013_306, 0.895_595_25],
];
const FROM_REC2020: Matrix = [
    [1.660_491, -0.587_641_1, -0.072_849_86],
    [-0.124_550_48, 1.132_899_9, -0.008_349_423],
    [-0.018_150_763, -0.100_578_9, 1.118_729_7],
];
const TO_XYZ_D50: Matrix = [
    [0.436_065_75, 0.385_151_5, 0.143_078_42],
    [0.222_493_18, 0.716_887_1, 0.060_616_91],
    [0.013_923_922, 0.097_081_32, 0.714_099_35],
];
const FROM_XYZ_D50: Matrix = [
    [3.134_136, -1.617_386_3, -0.490_662_22],
    [-0.978_795_5, 1.916_254_4, 0.033_442_874],
    [0.071_955_39, -0.228_976_76, 1.405_386_1],
];
const PROPHOTO_FROM_XYZ_D50: Matrix = [
    [1.345_798_8, -0.255_580_1, -0.051_106_285],
    [-0.544_622_5, 1.508_232_7, 0.020_536_033],
    [0.0, 0.0, 1.211_967_5],
];
const PROPHOTO_TO_XYZ_D50: Matrix = [
    [0.797_766_6, 0.135_181_3, 0.031_347_734],
    [0.288_074_82, 0.711_835_2, 0.000_089_936_94],
    [0.0, 0.0, 0.825_104_6],
];
const D50: [f32; 3] = [0.964_295_7, 1.0, 0.825_104_6];

fn lab_from_linear(linear: [f32; 3]) -> [f32; 3] {
    let xyz = multiply(&TO_XYZ_D50, linear);
    let f = |value: f32| {
        if value > 216.0 / 24389.0 {
            value.cbrt()
        } else {
            (24389.0 / 27.0 * value + 16.0) / 116.0
        }
    };
    let [x, y, z] = [f(xyz[0] / D50[0]), f(xyz[1] / D50[1]), f(xyz[2] / D50[2])];
    [116.0 * y - 16.0, 500.0 * (x - y), 200.0 * (y - z)]
}

fn linear_from_lab([lightness, a, b]: [f32; 3]) -> [f32; 3] {
    let y = (lightness + 16.0) / 116.0;
    let f = |value: f32| {
        if value.powi(3) > 216.0 / 24389.0 {
            value.powi(3)
        } else {
            (116.0 * value - 16.0) * 27.0 / 24389.0
        }
    };
    multiply(
        &FROM_XYZ_D50,
        [
            f(y + a / 500.0) * D50[0],
            f(y) * D50[1],
            f(y - b / 200.0) * D50[2],
        ],
    )
}

/// The cube roots of the cone responses, which the axes of Oklab mix.
fn cones_from_linear(linear: [f32; 3]) -> [f32; 3] {
    multiply(
        &[
            [0.412_221_46, 0.536_332_55, 0.051_445_995],
            [0.211_903_5, 0.680_699_5, 0.107_396_96],
            [0.088_302_46, 0.281_718_85, 0.629_978_7],
        ],
        linear,
    )
    .map(f32::cbrt)
}

fn oklab_from_linear(linear: [f32; 3]) -> [f32; 3] {
    multiply(
        &[
            [0.210_454_26, 0.793_617_8, -0.004_072_047],
            [1.977_998_5, -2.428_592_2, 0.450_593_7],
            [0.025_904_037, 0.782_771_77, -0.808_675_77],
        ],
        cones_from_linear(linear),
    )
}

fn linear_from_oklab(lab: [f32; 3]) -> [f32; 3] {
    linear_from_cones(multiply(
        &[
            [1.0, 0.396_337_78, 0.215_803_76],
            [1.0, -0.105_561_346, -0.063_854_17],
            [1.0, -0.089_484_18, -1.291_485_5],
        ],
        lab,
    ))
}

fn linear_from_cones(roots: [f32; 3]) -> [f32; 3] {
    multiply(
        &[
            [4.076_741_7, -3.307_711_6, 0.230_969_94],
            [-1.268_438, 2.609_757_4, -0.341_319_4],
            [-0.004_196_086_3, -0.703_418_6, 1.707_614_7],
        ],
        roots.map(|root| root.powi(3)),
    )
}

/// Rectangular `[lightness, a, b]` as `[lightness, chroma, hue]`; the hue is missing for a
/// colour without chroma.
fn polar([lightness, a, b]: [f32; 3], epsilon: f32) -> [f32; 3] {
    let chroma = a.hypot(b);
    let hue = if chroma <= epsilon {
        f32::NAN
    } else {
        b.atan2(a).to_degrees().rem_euclid(360.0)
    };
    [lightness, chroma, hue]
}

fn rectangular([lightness, chroma, hue]: [f32; 3]) -> [f32; 3] {
    let hue = hue.to_radians();
    [lightness, chroma * hue.cos(), chroma * hue.sin()]
}

fn hsl_from_srgb([red, green, blue]: [f32; 3]) -> [f32; 3] {
    let max = red.max(green).max(blue);
    let min = red.min(green).min(blue);
    let delta = max - min;
    let lightness = (max + min) / 2.0;
    if delta <= 1e-5 {
        return [f32::NAN, 0.0, lightness];
    }
    let saturation = delta / (1.0 - (2.0 * lightness - 1.0).abs()).max(1e-6);
    let hue = if max == red {
        (green - blue) / delta
    } else if max == green {
        (blue - red) / delta + 2.0
    } else {
        (red - green) / delta + 4.0
    };
    [(hue * 60.0).rem_euclid(360.0), saturation, lightness]
}

fn srgb_from_hsl([hue, saturation, lightness]: [f32; 3]) -> [f32; 3] {
    let amplitude = saturation * lightness.min(1.0 - lightness);
    [0.0, 8.0, 4.0].map(|n| {
        let k = (n + hue.rem_euclid(360.0) / 30.0) % 12.0;
        lightness - amplitude * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)
    })
}

impl Space {
    fn read(paint: &Value) -> Option<(Self, Hue)> {
        let interpolation = paint.get("interpolation");
        let space = match interpolation
            .and_then(|value| value.get("space"))
            .and_then(Value::as_str)
        {
            None | Some("srgb") => Self::Srgb,
            Some("srgbLinear") => Self::SrgbLinear,
            Some("displayP3") => Self::DisplayP3,
            Some("a98Rgb") => Self::A98,
            Some("prophotoRgb") => Self::Prophoto,
            Some("rec2020") => Self::Rec2020,
            Some("lab") => Self::Lab,
            Some("oklab") => Self::Oklab,
            Some("lch") => Self::Lch,
            Some("oklch") => Self::Oklch,
            Some("hsl") => Self::Hsl,
            Some("hwb") => Self::Hwb,
            Some(_) => return None,
        };
        let hue = match interpolation
            .and_then(|value| value.get("hue"))
            .and_then(Value::as_str)
        {
            None | Some("shorter") => Hue::Shorter,
            Some("longer") => Hue::Longer,
            Some("increasing") => Hue::Increasing,
            Some("decreasing") => Hue::Decreasing,
            Some(_) => return None,
        };
        Some((space, hue))
    }

    fn hue_channel(self) -> Option<usize> {
        match self {
            Self::Lch | Self::Oklch => Some(2),
            Self::Hsl | Self::Hwb => Some(0),
            Self::Srgb
            | Self::SrgbLinear
            | Self::DisplayP3
            | Self::A98
            | Self::Prophoto
            | Self::Rec2020
            | Self::Lab
            | Self::Oklab => None,
        }
    }

    fn encode(self, srgb: [f32; 3]) -> [f32; 3] {
        let linear = || srgb.map(decode);
        match self {
            Self::Srgb => srgb,
            Self::SrgbLinear => linear(),
            Self::DisplayP3 => to_display_p3(srgb),
            Self::A98 => multiply(&TO_A98, linear()).map(|v| signed(v, |v| v.powf(256.0 / 563.0))),
            Self::Prophoto => multiply(&PROPHOTO_FROM_XYZ_D50, multiply(&TO_XYZ_D50, linear()))
                .map(|v| {
                    signed(v, |v| {
                        if v >= 1.0 / 512.0 {
                            v.powf(1.0 / 1.8)
                        } else {
                            16.0 * v
                        }
                    })
                }),
            Self::Rec2020 => multiply(&TO_REC2020, linear()).map(|v| {
                signed(v, |v| {
                    if v > 0.018_053_97 {
                        1.099_296_8 * v.powf(0.45) - 0.099_296_8
                    } else {
                        4.5 * v
                    }
                })
            }),
            Self::Lab => lab_from_linear(linear()),
            Self::Oklab => oklab_from_linear(linear()),
            Self::Lch => polar(lab_from_linear(linear()), 0.02),
            Self::Oklch => polar(oklab_from_linear(linear()), 0.000_1),
            Self::Hsl => hsl_from_srgb(srgb),
            Self::Hwb => {
                let [hue, _, _] = hsl_from_srgb(srgb);
                let [red, green, blue] = srgb;
                [
                    hue,
                    red.min(green).min(blue),
                    1.0 - red.max(green).max(blue),
                ]
            }
        }
    }

    fn decode(self, value: [f32; 3]) -> [f32; 3] {
        let from = |matrix: &Matrix, linear: [f32; 3]| multiply(matrix, linear).map(encode);
        match self {
            Self::Srgb => value,
            Self::SrgbLinear => value.map(encode),
            Self::DisplayP3 => from_display_p3(value),
            Self::A98 => from(
                &FROM_A98,
                value.map(|v| signed(v, |v| v.powf(563.0 / 256.0))),
            ),
            Self::Prophoto => {
                let linear = value.map(|v| {
                    signed(v, |v| {
                        if v <= 16.0 / 512.0 {
                            v / 16.0
                        } else {
                            v.powf(1.8)
                        }
                    })
                });
                from(&FROM_XYZ_D50, multiply(&PROPHOTO_TO_XYZ_D50, linear))
            }
            Self::Rec2020 => {
                let linear = value.map(|v| {
                    signed(v, |v| {
                        if v < 0.018_053_97 * 4.5 {
                            v / 4.5
                        } else {
                            ((v + 0.099_296_8) / 1.099_296_8).powf(1.0 / 0.45)
                        }
                    })
                });
                from(&FROM_REC2020, linear)
            }
            Self::Lab => linear_from_lab(value).map(encode),
            Self::Oklab => linear_from_oklab(value).map(encode),
            Self::Lch => linear_from_lab(rectangular(value)).map(encode),
            Self::Oklch => linear_from_oklab(rectangular(value)).map(encode),
            Self::Hsl => srgb_from_hsl(value),
            Self::Hwb => {
                let [hue, white, black] = value;
                if white + black >= 1.0 {
                    return [white / (white + black); 3];
                }
                srgb_from_hsl([hue, 1.0, 0.5]).map(|v| v * (1.0 - white - black) + white)
            }
        }
    }
}

/// One segment between two stops, ready to interpolate with premultiplied alpha.
struct Segment {
    start: f32,
    end: f32,
    exponent: Option<f32>,
    from: Channels,
    to: Channels,
}

struct Ramp {
    space: Space,
    first: Channels,
    last: Channels,
    start: f32,
    end: f32,
    repeating: bool,
    segments: Vec<Segment>,
}

impl Ramp {
    fn new(paint: &Value, length: f32, env: &RenderEnv) -> Option<Self> {
        let stops = stops(paint, length, env)?;
        let (space, direction) = Space::read(paint)?;
        let hue = space.hue_channel();
        let encoded = stops
            .iter()
            .map(|stop| {
                let [red, green, blue, alpha] = stop.color;
                let [first, second, third] = space.encode([red, green, blue]);
                [first, second, third, alpha]
            })
            .collect::<Vec<Channels>>();
        let mut segments = Vec::with_capacity(stops.len() - 1);
        for (index, pair) in stops.windows(2).enumerate() {
            let (mut from, mut to) = (encoded[index], encoded[index + 1]);
            if let Some(hue) = hue {
                // A missing hue takes the other colour's hue (CSS Color 4 §12.2).
                if from[hue].is_nan() {
                    from[hue] = if to[hue].is_nan() { 0.0 } else { to[hue] };
                }
                if to[hue].is_nan() {
                    to[hue] = from[hue];
                }
                let delta = to[hue] - from[hue];
                match direction {
                    Hue::Shorter if delta > 180.0 => from[hue] += 360.0,
                    Hue::Shorter if delta < -180.0 => to[hue] += 360.0,
                    Hue::Longer if delta > 0.0 && delta < 180.0 => from[hue] += 360.0,
                    Hue::Longer if delta > -180.0 && delta <= 0.0 => to[hue] += 360.0,
                    Hue::Increasing if delta < 0.0 => to[hue] += 360.0,
                    Hue::Decreasing if delta > 0.0 => from[hue] += 360.0,
                    Hue::Shorter | Hue::Longer | Hue::Increasing | Hue::Decreasing => {}
                }
            }
            for color in [&mut from, &mut to] {
                let alpha = color[3];
                for (index, channel) in color[..3].iter_mut().enumerate() {
                    if hue != Some(index) {
                        *channel *= alpha;
                    }
                }
            }
            segments.push(Segment {
                start: pair[0].position,
                end: pair[1].position,
                exponent: (pair[0].middle != 0.5)
                    .then(|| 0.5_f32.ln() / pair[0].middle.clamp(1e-4, 1.0 - 1e-4).ln()),
                from,
                to,
            });
        }
        Some(Self {
            space,
            first: stops.first()?.color,
            last: stops.last()?.color,
            start: stops.first()?.position,
            end: stops.last()?.position,
            repeating: paint.get("repeating").and_then(Value::as_bool) == Some(true),
            segments,
        })
    }

    fn color(&self, mut position: f32) -> Channels {
        if self.repeating {
            let span = self.end - self.start;
            if span <= 0.0 {
                return self.last;
            }
            position = self.start + (position - self.start).rem_euclid(span);
        }
        if position < self.start {
            return self.first;
        }
        if position >= self.end {
            return self.last;
        }
        let Some(segment) = self
            .segments
            .iter()
            .find(|segment| position >= segment.start && position < segment.end)
        else {
            return self.last;
        };
        let mut t = (position - segment.start) / (segment.end - segment.start);
        if let Some(exponent) = segment.exponent {
            t = t.powf(exponent);
        }
        let mut mixed = [0.0; 4];
        for (index, value) in mixed.iter_mut().enumerate() {
            *value = segment.from[index] + (segment.to[index] - segment.from[index]) * t;
        }
        let alpha = mixed[3];
        if alpha <= 0.0 {
            return [0.0; 4];
        }
        let hue = self.space.hue_channel();
        for (index, value) in mixed.iter_mut().take(3).enumerate() {
            if hue != Some(index) {
                *value /= alpha;
            }
        }
        let [red, green, blue] = self.space.decode([mixed[0], mixed[1], mixed[2]]);
        [red, green, blue, alpha]
    }
}

/// The colours of a gradient over one tile.
enum Colors {
    Ramp(Geometry, Ramp),
    Mesh(mesh::Mesh),
    Ripple(PointColor),
}

fn is_mesh(paint: &Value) -> bool {
    paint.get("kind").and_then(Value::as_str) == Some("meshGradient")
}

impl Colors {
    fn new(paint: &Value, width: f32, height: f32, env: &RenderEnv) -> Option<Self> {
        if is_mesh(paint) {
            return mesh::Mesh::new(paint, width, height).map(Self::Mesh);
        }
        if ripple::is_ripple(paint) {
            let color = ripple::sampler(paint, width, height, env)?;
            return Some(Self::Ripple(Box::new(color)));
        }
        let geometry = geometry(paint, width, height, env)?;
        let ramp = Ramp::new(paint, geometry.length(), env)?;
        Some(Self::Ramp(geometry, ramp))
    }

    fn at(&self, x: f32, y: f32) -> Channels {
        let color = match self {
            Self::Ramp(geometry, ramp) => ramp.color(geometry.position(x, y)),
            Self::Mesh(mesh) => mesh.color(x, y),
            Self::Ripple(color) => color(x, y),
        };
        color.map(|channel| channel.clamp(0.0, 1.0))
    }
}

pub(crate) fn unsupported_reason(paint: &Value, env: &RenderEnv) -> Option<&'static str> {
    if is_mesh(paint) {
        return mesh::Mesh::new(paint, 1.0, 1.0)
            .is_none()
            .then_some("mesh gradient has no usable grid of colors");
    }
    if Space::read(paint).is_none() {
        return Some("gradient fill has an unknown interpolation space");
    }
    if Ramp::new(paint, 1.0, env).is_none() {
        return Some("gradient fill has fewer than two usable color stops");
    }
    None
}

/// The straight-alpha colour at a point of a tile.
pub(crate) type PointColor = Box<dyn Fn(f32, f32) -> [f32; 4]>;

/// The straight-alpha colour of the gradient or the ripple at a point of a `width` × `height`
/// tile, for painters that composite on the CPU.
pub(crate) fn sampler(
    paint: &Value,
    width: f32,
    height: f32,
    env: &RenderEnv,
) -> Option<PointColor> {
    let colors = Colors::new(paint, width, height, env)?;
    Some(Box::new(move |x: f32, y: f32| colors.at(x, y)))
}

/// Straight-alpha BGRA samples of the whole tile at `columns` × `rows`.
pub(crate) fn sample(
    paint: &Value,
    (width, height): (f32, f32),
    (columns, rows): (u32, u32),
    env: &RenderEnv,
) -> Option<Vec<u8>> {
    let color = sampler(paint, width, height, env)?;
    let mut data = Vec::with_capacity(columns as usize * rows as usize * 4);
    for row in 0..rows {
        let y = (row as f32 + 0.5) * height / rows as f32;
        for column in 0..columns {
            let x = (column as f32 + 0.5) * width / columns as f32;
            let [red, green, blue, alpha] =
                color(x, y).map(|channel| (channel * 255.0).round() as u8);
            data.extend_from_slice(&[blue, green, red, alpha]);
        }
    }
    Some(data)
}

const MAX_SIDE: f32 = 4096.0;
const MAX_PIXELS: f32 = 8.0 * 1024.0 * 1024.0;

/// The tile's device size, bounded for very large tiles. A sprite is never narrowed along
/// an axis the gradient does not change on: stretching it blends in its atlas neighbours.
fn resolution(width: f32, height: f32, scale: f32) -> (u32, u32) {
    let columns = (width * scale).round().max(1.0);
    let rows = (height * scale).round().max(1.0);
    let shrink = (MAX_SIDE / columns)
        .min(MAX_SIDE / rows)
        .min((MAX_PIXELS / (columns * rows)).sqrt())
        .min(1.0);
    (
        (columns * shrink).round().max(1.0) as u32,
        (rows * shrink).round().max(1.0) as u32,
    )
}

type Cached = (u64, Arc<gpui::RenderImage>);

thread_local! {
    static CACHE: RefCell<BTreeMap<String, Cached>> = const { RefCell::new(BTreeMap::new()) };
    static TICK: RefCell<u64> = const { RefCell::new(0) };
}

const CACHED_IMAGES: usize = 64;

/// The gradient rasterized for one tile, reused while the same tile is painted again.
pub(crate) fn image(
    paint: &Value,
    width: f32,
    height: f32,
    opacity: f32,
    env: &RenderEnv,
    window: &mut gpui::Window,
) -> Option<Arc<gpui::RenderImage>> {
    let size = resolution(width, height, window.scale_factor());
    // Lengths may depend on the viewport and the root font size.
    let key = format!(
        "{width}x{height}@{size:?}*{opacity}/{}x{}/{}:{paint}",
        env.width, env.height, env.root_font_size
    );
    let tick = TICK.with(|tick| {
        *tick.borrow_mut() += 1;
        *tick.borrow()
    });
    if let Some(image) = CACHE.with(|cache| {
        cache.borrow_mut().get_mut(&key).map(|entry| {
            entry.0 = tick;
            entry.1.clone()
        })
    }) {
        return Some(image);
    }
    let mut data = sample(paint, (width, height), size, env)?;
    if opacity < 1.0 {
        for alpha in data.iter_mut().skip(3).step_by(4) {
            *alpha = (f32::from(*alpha) * opacity).round() as u8;
        }
    }
    let buffer = image::RgbaImage::from_raw(size.0, size.1, data)?;
    let image = Arc::new(gpui::RenderImage::new(smallvec::SmallVec::from_elem(
        image::Frame::new(buffer),
        1,
    )));
    let evicted = CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        let evicted = if cache.len() >= CACHED_IMAGES {
            cache
                .iter()
                .min_by_key(|(_, entry)| entry.0)
                .map(|(key, _)| key.clone())
                .and_then(|key| cache.remove(&key))
        } else {
            None
        };
        cache.insert(key, (tick, image.clone()));
        evicted
    });
    if let Some((_, image)) = evicted {
        let _ = window.drop_image(image);
    }
    Some(image)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// One row of colours as `[red, green, blue, alpha]`.
    fn row(paint: Value, width: u32) -> Vec<[u8; 4]> {
        let env = RenderEnv::default();
        sample(&paint, (width as f32, 1.0), (width, 1), &env)
            .expect("gradient")
            .chunks(4)
            .map(|pixel| [pixel[2], pixel[1], pixel[0], pixel[3]])
            .collect()
    }

    fn line(stops: Value, extra: Value) -> Value {
        let mut paint = json!({"kind":"linearGradient","angle":90,"stops":stops});
        for (name, value) in extra.as_object().into_iter().flatten() {
            paint[name] = value.clone();
        }
        paint
    }

    #[test]
    fn stops_are_fixed_up_and_measured_in_pixels() {
        let px = |value: f64| json!({"value": value, "unit": "px"});
        let hard = line(
            json!([{"color":"#ff0000","start":px(0.),"end":px(4.)},
                {"color":"#0000ff","start":px(2.)}]),
            json!({}),
        );
        let row_ = row(hard, 8);
        assert_eq!(row_[3], [255, 0, 0, 255]);
        assert_eq!(row_[4], [0, 0, 255, 255]);
        let repeated = line(
            json!([{"color":"#ff0000","start":px(0.),"end":px(1.)},{"color":"#0000ff","start":px(1.),"end":px(2.)}]),
            json!({"repeating":true}),
        );
        let row_ = row(repeated, 6);
        for (index, pixel) in row_.iter().enumerate() {
            assert_eq!(pixel[0], if index % 2 == 0 { 255 } else { 0 }, "{index}");
        }
    }

    #[test]
    fn unplaced_stops_spread_evenly_and_hints_move_the_middle() {
        let even = row(
            line(
                json!([{"color":"#000000"},{"color":"#ffffff"},{"color":"#000000"}]),
                json!({}),
            ),
            101,
        );
        assert_eq!(even[50][0], 255);
        assert_eq!(even[25][0], even[75][0]);
        let hinted = row(
            line(
                json!([{"color":"#000000","hint":{"value":25,"unit":"percent"}},{"color":"#ffffff"}]),
                json!({}),
            ),
            100,
        );
        assert!(hinted[24][0].abs_diff(127) <= 2, "{:?}", hinted[24]);
    }

    #[test]
    fn transparent_ends_keep_the_neighbour_colour() {
        // Premultiplied interpolation does not darken through transparent black.
        let row = row(
            line(
                json!([{"color":"#ff0000"},{"color":"#00000000"}]),
                json!({}),
            ),
            3,
        );
        assert_eq!(row[1], [255, 0, 0, 128]);
    }

    #[test]
    fn spaces_round_trip() {
        for name in [
            "srgb",
            "srgbLinear",
            "displayP3",
            "a98Rgb",
            "prophotoRgb",
            "rec2020",
            "lab",
            "oklab",
            "lch",
            "oklch",
            "hsl",
            "hwb",
        ] {
            let paint = json!({"interpolation":{"space":name}});
            let (space, _) = Space::read(&paint).expect("space");
            for color in [[0.2, 0.4, 0.8], [1.0, 0.0, 0.0], [0.02, 0.9, 0.5]] {
                let back = space.decode(space.encode(color));
                for (left, right) in color.iter().zip(back) {
                    assert!((left - right).abs() < 0.002, "{name}: {color:?} {back:?}");
                }
            }
        }
    }

    #[test]
    fn hue_directions_go_around_the_circle() {
        let middle = |hue: Value| {
            row(
                line(
                    json!([{"color":"#ff0000"},{"color":"#00ff00"}]),
                    json!({"interpolation":{"space":"hsl","hue":hue}}),
                ),
                3,
            )[1]
        };
        assert_eq!(middle(json!("shorter")), [255, 255, 0, 255]);
        assert_eq!(middle(json!("longer")), [0, 0, 255, 255]);
        assert_eq!(middle(json!("increasing")), [255, 255, 0, 255]);
        assert_eq!(middle(json!("decreasing")), [0, 0, 255, 255]);
    }

    #[test]
    fn corners_and_radii_follow_the_tile() {
        let env = RenderEnv::default();
        let corner = json!({"kind":"linearGradient","angle":135,"corner":"bottomRight",
            "stops":[{"color":"#000000"},{"color":"#ffffff"}]});
        let shape = geometry(&corner, 200.0, 50.0, &env).expect("geometry");
        for (x, y, expected) in [
            (0.0, 0.0, 0.0),
            (200.0, 0.0, 0.5),
            (0.0, 50.0, 0.5),
            (200.0, 50.0, 1.0),
        ] {
            assert!((shape.position(x, y) - expected).abs() < 1e-4, "{x},{y}");
        }
        let radial = |extent: &str, shape: &str| {
            let paint = json!({"kind":"radialGradient","shape":shape,"extent":extent,
                "center":{"x":{"alignment":0.25},"y":{"alignment":0.5}}});
            match geometry(&paint, 80.0, 40.0, &env) {
                Some(Geometry::Ellipse { radius, .. }) => radius,
                _ => (0.0, 0.0),
            }
        };
        assert_eq!(radial("closestSide", "circle"), (20.0, 20.0));
        assert_eq!(radial("farthestSide", "circle"), (60.0, 60.0));
        assert_eq!(radial("farthestSide", "ellipse"), (60.0, 20.0));
        assert_eq!(radial("farthestCorner", "circle"), {
            let radius = 60.0_f32.hypot(20.0);
            (radius, radius)
        });
        let (x, y) = radial("farthestCorner", "ellipse");
        assert!((x / y - 3.0).abs() < 1e-4 && (x - 60.0 * 2.0_f32.sqrt()).abs() < 1e-3);
    }

    #[test]
    fn huge_tiles_are_bounded() {
        assert_eq!(resolution(300.0, 200.0, 2.0), (600, 400));
        assert_eq!(resolution(0.2, 200.0, 1.0), (1, 200));
        let (columns, rows) = resolution(1440.0, 9000.0, 2.0);
        assert!(columns as f32 * rows as f32 <= MAX_PIXELS * 1.01 && rows as f32 <= MAX_SIDE);
    }
}
