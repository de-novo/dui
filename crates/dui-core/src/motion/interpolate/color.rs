//! Blending two colors (CSS Color 4 §12).

use crate::source_model::animation::ColorBlend;
use crate::source_model::{FillColorSpace, FillHueDirection, FillInterpolation};

/// Red, green, blue and alpha of gamma-encoded sRGB, each from 0 to 1.
pub(super) type Rgba = [f64; 4];

/// Reads `#rrggbb` or `#rrggbbaa`.
pub(super) fn parse(hex: &str) -> Option<Rgba> {
    let digits = hex.strip_prefix('#')?;
    if !matches!(digits.len(), 6 | 8) || !digits.is_ascii() {
        return None;
    }
    let channel = |at: usize| {
        digits
            .get(at..at + 2)
            .and_then(|pair| u8::from_str_radix(pair, 16).ok())
            .map(|value| f64::from(value) / 255.0)
    };
    let alpha = if digits.len() == 8 { channel(6)? } else { 1.0 };
    Some([channel(0)?, channel(2)?, channel(4)?, alpha])
}

/// A color of the model. Its exact form says more than its sRGB value: a color outside sRGB
/// keeps its place there, with channels that leave the range from 0 to 1.
pub(super) fn read(value: &str, css: &Option<String>) -> Option<Rgba> {
    let exact = css.as_deref().and_then(parse_oklab);
    exact.or_else(|| parse(value))
}

/// Reads the computed form `oklab(L a b)` or `oklab(L a b / A)`.
fn parse_oklab(css: &str) -> Option<Rgba> {
    let inner = css.strip_prefix("oklab(")?.strip_suffix(')')?;
    let (values, alpha) = match inner.split_once(" / ") {
        Some((values, alpha)) => (values, alpha.parse().ok()?),
        None => (inner, 1.0),
    };
    let values: Vec<f64> = (values.split(' ').map(str::parse))
        .collect::<Result<_, _>>()
        .ok()?;
    let [red, green, blue] = from_oklab(<[f64; 3]>::try_from(values).ok()?);
    Some([red, green, blue, alpha])
}

pub(super) fn print(color: Rgba) -> String {
    let byte = |value: f64| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    let [red, green, blue, alpha] = color.map(byte);
    if alpha == 255 {
        format!("#{red:02x}{green:02x}{blue:02x}")
    } else {
        format!("#{red:02x}{green:02x}{blue:02x}{alpha:02x}")
    }
}

/// The color `p` of the way, or `None` for a space this module cannot convert to.
pub(super) fn blend(from: Rgba, to: Rgba, p: f64, how: Option<ColorBlend>) -> Option<Rgba> {
    let how = how.unwrap_or(ColorBlend {
        space: FillInterpolation {
            space: FillColorSpace::Srgb,
            hue: None,
        },
        separate_alpha: false,
        gamma: None,
    });
    let space = how.space.space;
    if let Some(gamma) = how.gamma {
        return (space == FillColorSpace::Srgb && gamma > 0.0)
            .then(|| powered(from, to, p, gamma, how.separate_alpha));
    }
    let mut a = into(space, [from[0], from[1], from[2]])?;
    let mut b = into(space, [to[0], to[1], to[2]])?;
    let hue = hue_index(space);
    if let Some(hue) = hue {
        // A color without colour has no hue; it takes the other one's (CSS Color 4 §12.2).
        if from[3] == 0.0 || is_grey(from) {
            a[hue] = b[hue];
        } else if to[3] == 0.0 || is_grey(to) {
            b[hue] = a[hue];
        }
        let direction = how.space.hue.unwrap_or(FillHueDirection::Shorter);
        (a[hue], b[hue]) = fix_hues(a[hue], b[hue], direction);
    }
    let alpha = (from[3] + (to[3] - from[3]) * p).clamp(0.0, 1.0);
    let (weight_a, weight_b, total) = if how.separate_alpha {
        (1.0, 1.0, 1.0)
    } else {
        (from[3], to[3], alpha)
    };
    if total == 0.0 {
        return Some([0.0; 4]);
    }
    let mut out = [0.0; 3];
    for (index, value) in out.iter_mut().enumerate() {
        *value = if Some(index) == hue {
            a[index] + (b[index] - a[index]) * p
        } else {
            let (a, b) = (a[index] * weight_a, b[index] * weight_b);
            (a + (b - a) * p) / total
        };
    }
    let [red, green, blue] = out_of(space, out)?;
    Some([red, green, blue, alpha])
}

/// The channels blend raised to `gamma` and come back by its inverse (Android's
/// `ArgbEvaluator`, with 2.2 and the alpha apart).
fn powered(from: Rgba, to: Rgba, p: f64, gamma: f64, separate_alpha: bool) -> Rgba {
    let alpha = (from[3] + (to[3] - from[3]) * p).clamp(0.0, 1.0);
    let (weight_a, weight_b, total) = if separate_alpha {
        (1.0, 1.0, 1.0)
    } else {
        (from[3], to[3], alpha)
    };
    if total == 0.0 {
        return [0.0; 4];
    }
    let channel = |index: usize| {
        let (a, b) = (
            from[index].powf(gamma) * weight_a,
            to[index].powf(gamma) * weight_b,
        );
        ((a + (b - a) * p) / total).max(0.0).powf(1.0 / gamma)
    };
    [channel(0), channel(1), channel(2), alpha]
}

fn is_grey(color: Rgba) -> bool {
    let [red, green, blue, _] = color;
    (red - green).abs() < 1e-4 && (green - blue).abs() < 1e-4
}

fn hue_index(space: FillColorSpace) -> Option<usize> {
    match space {
        FillColorSpace::Hsl | FillColorSpace::Hwb => Some(0),
        FillColorSpace::Lch | FillColorSpace::Oklch => Some(2),
        FillColorSpace::Srgb
        | FillColorSpace::SrgbLinear
        | FillColorSpace::DisplayP3
        | FillColorSpace::A98Rgb
        | FillColorSpace::ProphotoRgb
        | FillColorSpace::Rec2020
        | FillColorSpace::Lab
        | FillColorSpace::Oklab => None,
    }
}

/// CSS Color 4 §12.4.
fn fix_hues(a: f64, b: f64, direction: FillHueDirection) -> (f64, f64) {
    let (mut a, mut b) = (a.rem_euclid(360.0), b.rem_euclid(360.0));
    let turn = b - a;
    match direction {
        FillHueDirection::Shorter if turn > 180.0 => a += 360.0,
        FillHueDirection::Shorter if turn < -180.0 => b += 360.0,
        FillHueDirection::Longer if turn > 0.0 && turn < 180.0 => a += 360.0,
        FillHueDirection::Longer if turn > -180.0 && turn <= 0.0 => b += 360.0,
        FillHueDirection::Increasing if turn < 0.0 => b += 360.0,
        FillHueDirection::Decreasing if turn > 0.0 => a += 360.0,
        FillHueDirection::Shorter
        | FillHueDirection::Longer
        | FillHueDirection::Increasing
        | FillHueDirection::Decreasing => {}
    }
    (a, b)
}

type Matrix = [[f64; 3]; 3];

fn multiply(matrix: &Matrix, v: [f64; 3]) -> [f64; 3] {
    matrix.map(|row| row[0] * v[0] + row[1] * v[1] + row[2] * v[2])
}

fn decode(value: f64) -> f64 {
    let size = value.abs();
    let linear = if size <= 0.04045 {
        size / 12.92
    } else {
        ((size + 0.055) / 1.055).powf(2.4)
    };
    linear.copysign(value)
}

fn encode(value: f64) -> f64 {
    let size = value.abs();
    let encoded = if size <= 0.003_130_8 {
        size * 12.92
    } else {
        1.055 * size.powf(1.0 / 2.4) - 0.055
    };
    encoded.copysign(value)
}

// The matrices of CSS Color 4 §18 "Sample code for color conversions".
const LINEAR_TO_XYZ: Matrix = [
    [
        0.412_390_799_265_959_34,
        0.357_584_339_383_878,
        0.180_480_788_401_834_3,
    ],
    [
        0.212_639_005_871_510_27,
        0.715_168_678_767_756,
        0.072_192_315_360_733_71,
    ],
    [
        0.019_330_818_715_591_82,
        0.119_194_779_794_625_98,
        0.950_532_152_249_660_7,
    ],
];
const XYZ_TO_LINEAR: Matrix = [
    [
        3.240_969_941_904_522_6,
        -1.537_383_177_570_094,
        -0.498_610_760_293_003_4,
    ],
    [
        -0.969_243_636_280_879_6,
        1.875_967_501_507_720_2,
        0.041_555_057_407_175_59,
    ],
    [
        0.055_630_079_696_993_66,
        -0.203_976_958_888_976_52,
        1.056_971_514_242_878_6,
    ],
];
const XYZ_TO_LMS: Matrix = [
    [
        0.819_022_437_996_703,
        0.361_906_260_052_890_4,
        -0.128_873_781_520_987_9,
    ],
    [
        0.032_983_653_932_388_5,
        0.929_286_861_586_343_4,
        0.036_144_666_350_642_4,
    ],
    [
        0.048_177_189_359_624_2,
        0.264_239_531_752_730_8,
        0.633_547_828_469_430_9,
    ],
];
const LMS_TO_XYZ: Matrix = [
    [
        1.226_879_875_845_924_3,
        -0.557_814_994_460_217_1,
        0.281_391_045_665_964_7,
    ],
    [
        -0.040_575_745_214_800_8,
        1.112_286_803_280_317,
        -0.071_711_058_065_516_4,
    ],
    [
        -0.076_372_936_674_660_1,
        -0.421_493_332_402_243_2,
        1.586_924_019_836_781_6,
    ],
];
const LMS_TO_OKLAB: Matrix = [
    [
        0.210_454_268_309_314,
        0.793_617_774_702_305_4,
        -0.004_072_043_011_619_3,
    ],
    [
        1.977_998_532_431_168_4,
        -2.428_592_242_048_58,
        0.450_593_709_617_411,
    ],
    [
        0.025_904_042_465_547_8,
        0.782_771_712_457_529_6,
        -0.808_675_754_923_077_4,
    ],
];
const OKLAB_TO_LMS: Matrix = [
    [1.0, 0.396_337_777_376_174_9, 0.215_803_757_309_913_6],
    [1.0, -0.105_561_345_815_658_6, -0.063_854_172_825_813_3],
    [1.0, -0.089_484_177_529_811_9, -1.291_485_548_019_409_2],
];
const D65_TO_D50: Matrix = [
    [
        1.047_929_820_840_548_8,
        0.022_946_793_341_019_088,
        -0.050_192_229_543_135_57,
    ],
    [
        0.029_627_815_688_159_344,
        0.990_434_484_573_249,
        -0.017_073_825_029_385_14,
    ],
    [
        -0.009_243_058_152_591_178,
        0.015_055_144_896_577_895,
        0.751_874_289_958_000_8,
    ],
];
const D50_TO_D65: Matrix = [
    [
        0.955_473_452_704_218_2,
        -0.023_098_536_874_261_423,
        0.063_259_308_661_021_7,
    ],
    [
        -0.028_369_706_963_208_136,
        1.009_995_458_005_822_6,
        0.021_041_398_966_943_008,
    ],
    [
        0.012_314_001_688_319_899,
        -0.020_507_696_433_477_912,
        1.330_365_936_608_075_3,
    ],
];
/// The D50 white of CSS `lab()`.
const WHITE: [f64; 3] = [0.964_295_676_429_567_7, 1.0, 0.825_104_602_510_460_2];
const EPSILON: f64 = 216.0 / 24389.0;
const KAPPA: f64 = 24389.0 / 27.0;

fn to_xyz(rgb: [f64; 3]) -> [f64; 3] {
    multiply(&LINEAR_TO_XYZ, rgb.map(decode))
}

fn from_xyz(xyz: [f64; 3]) -> [f64; 3] {
    multiply(&XYZ_TO_LINEAR, xyz).map(encode)
}

fn oklab(rgb: [f64; 3]) -> [f64; 3] {
    multiply(
        &LMS_TO_OKLAB,
        multiply(&XYZ_TO_LMS, to_xyz(rgb)).map(f64::cbrt),
    )
}

fn from_oklab(lab: [f64; 3]) -> [f64; 3] {
    from_xyz(multiply(
        &LMS_TO_XYZ,
        multiply(&OKLAB_TO_LMS, lab).map(|v| v * v * v),
    ))
}

fn lab(rgb: [f64; 3]) -> [f64; 3] {
    let xyz = multiply(&D65_TO_D50, to_xyz(rgb));
    let f = [0, 1, 2].map(|i| {
        let value = xyz[i] / WHITE[i];
        if value > EPSILON {
            value.cbrt()
        } else {
            (KAPPA * value + 16.0) / 116.0
        }
    });
    [
        116.0 * f[1] - 16.0,
        500.0 * (f[0] - f[1]),
        200.0 * (f[1] - f[2]),
    ]
}

fn from_lab([lightness, a, b]: [f64; 3]) -> [f64; 3] {
    let middle = (lightness + 16.0) / 116.0;
    let axis = |f: f64| {
        let cube = f * f * f;
        if cube > EPSILON {
            cube
        } else {
            (116.0 * f - 16.0) / KAPPA
        }
    };
    let y = if lightness > KAPPA * EPSILON {
        middle * middle * middle
    } else {
        lightness / KAPPA
    };
    let xyz = [
        axis(middle + a / 500.0) * WHITE[0],
        y * WHITE[1],
        axis(middle - b / 200.0) * WHITE[2],
    ];
    from_xyz(multiply(&D50_TO_D65, xyz))
}

fn polar([lightness, a, b]: [f64; 3]) -> [f64; 3] {
    [
        lightness,
        a.hypot(b),
        b.atan2(a).to_degrees().rem_euclid(360.0),
    ]
}

fn rectangular([lightness, chroma, hue]: [f64; 3]) -> [f64; 3] {
    let (sin, cos) = hue.to_radians().sin_cos();
    [lightness, chroma * cos, chroma * sin]
}

fn hue([red, green, blue]: [f64; 3]) -> f64 {
    let (high, low) = (red.max(green).max(blue), red.min(green).min(blue));
    let range = high - low;
    if range == 0.0 {
        return 0.0;
    }
    let sixth = if high == red {
        (green - blue) / range
    } else if high == green {
        (blue - red) / range + 2.0
    } else {
        (red - green) / range + 4.0
    };
    (sixth * 60.0).rem_euclid(360.0)
}

fn hsl(rgb: [f64; 3]) -> [f64; 3] {
    let [red, green, blue] = rgb;
    let (high, low) = (red.max(green).max(blue), red.min(green).min(blue));
    let lightness = (high + low) / 2.0;
    let room = lightness.min(1.0 - lightness);
    let saturation = if room == 0.0 {
        0.0
    } else {
        (high - lightness) / room
    };
    [hue(rgb), saturation, lightness]
}

fn from_hsl([hue, saturation, lightness]: [f64; 3]) -> [f64; 3] {
    let amplitude = saturation * lightness.min(1.0 - lightness);
    [0.0, 8.0, 4.0].map(|n| {
        let k = (n + hue / 30.0).rem_euclid(12.0);
        lightness - amplitude * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)
    })
}

fn into(space: FillColorSpace, rgb: [f64; 3]) -> Option<[f64; 3]> {
    Some(match space {
        FillColorSpace::Srgb => rgb,
        FillColorSpace::SrgbLinear => rgb.map(decode),
        FillColorSpace::Oklab => oklab(rgb),
        FillColorSpace::Oklch => polar(oklab(rgb)),
        FillColorSpace::Lab => lab(rgb),
        FillColorSpace::Lch => polar(lab(rgb)),
        FillColorSpace::Hsl => hsl(rgb),
        FillColorSpace::Hwb => {
            let [red, green, blue] = rgb;
            [
                hue(rgb),
                red.min(green).min(blue),
                1.0 - red.max(green).max(blue),
            ]
        }
        FillColorSpace::DisplayP3
        | FillColorSpace::A98Rgb
        | FillColorSpace::ProphotoRgb
        | FillColorSpace::Rec2020 => return None,
    })
}

fn out_of(space: FillColorSpace, values: [f64; 3]) -> Option<[f64; 3]> {
    Some(match space {
        FillColorSpace::Srgb => values,
        FillColorSpace::SrgbLinear => values.map(encode),
        FillColorSpace::Oklab => from_oklab(values),
        FillColorSpace::Oklch => from_oklab(rectangular(values)),
        FillColorSpace::Lab => from_lab(values),
        FillColorSpace::Lch => from_lab(rectangular(values)),
        FillColorSpace::Hsl => from_hsl(values),
        FillColorSpace::Hwb => {
            let [hue, white, black] = values;
            let sum = white + black;
            if sum >= 1.0 {
                [white / sum; 3]
            } else {
                from_hsl([hue, 1.0, 0.5]).map(|v| v * (1.0 - sum) + white)
            }
        }
        FillColorSpace::DisplayP3
        | FillColorSpace::A98Rgb
        | FillColorSpace::ProphotoRgb
        | FillColorSpace::Rec2020 => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mix(from: &str, to: &str, p: f64, how: Option<ColorBlend>) -> String {
        let read = |hex| parse(hex).expect("color");
        print(blend(read(from), read(to), p, how).expect("space"))
    }

    fn space(space: FillColorSpace, hue: Option<FillHueDirection>) -> Option<ColorBlend> {
        Some(ColorBlend {
            space: FillInterpolation { space, hue },
            separate_alpha: false,
            gamma: None,
        })
    }

    #[test]
    fn legacy_colors_blend_premultiplied_in_srgb() {
        assert_eq!(mix("#ff0000", "#0000ff", 0.5, None), "#800080");
        // Half way from transparent black the color is all red at half opacity.
        assert_eq!(mix("#00000000", "#ff0000", 0.5, None), "#ff000080");
        let separate = Some(ColorBlend {
            space: FillInterpolation {
                space: FillColorSpace::Srgb,
                hue: None,
            },
            separate_alpha: true,
            gamma: None,
        });
        assert_eq!(mix("#00000000", "#ff0000", 0.5, separate), "#80000080");
    }

    /// Android's `ArgbEvaluator` from `#2196f3` to `#ff572240` a twentieth of the way, as the
    /// host recorded it (`vector-argb` in fixtures/native-motion/android.json): 245 71 148 237.
    #[test]
    fn a_gamma_raises_the_channels_before_they_blend() {
        let android = ColorBlend {
            space: FillInterpolation {
                space: FillColorSpace::Srgb,
                hue: None,
            },
            separate_alpha: true,
            gamma: Some(2.2),
        };
        assert_eq!(
            mix("#2196f3", "#ff572240", 0.05, Some(android)),
            "#4794edf5"
        );
        let lab = ColorBlend {
            space: FillInterpolation {
                space: FillColorSpace::Lab,
                hue: None,
            },
            ..android
        };
        assert_eq!(blend([0.0; 4], [1.0; 4], 0.5, Some(lab)), None);
    }

    /// Values of `color-mix(in <space>, red, blue)` in Chrome.
    /// Chrome blends `oklch(0.7 0.2 30)` and `#0000ff` to
    /// `oklab(0.575991 0.0703713 -0.105761)`.
    #[test]
    fn a_color_outside_srgb_blends_from_its_exact_place() {
        let css = Some("oklab(0.7 0.17320508 0.1)".to_owned());
        let from = read("#ff614d", &css).expect("a color");
        assert!(from[0] > 1.0);
        let oklab = space(FillColorSpace::Oklab, None);
        let half = blend(from, parse("#0000ff").expect("blue"), 0.5, oklab).expect("half");
        let expected = parse_oklab("oklab(0.575991 0.0703713 -0.105761)").expect("oklab");
        for (a, b) in half.iter().zip(expected) {
            assert!((a - b).abs() < 1e-3, "{half:?} {expected:?}");
        }
    }

    #[test]
    fn other_spaces_blend_as_color_mix_does() {
        let expected = [
            (FillColorSpace::Oklab, "#8c53a2"),
            (FillColorSpace::SrgbLinear, "#bc00bc"),
            (FillColorSpace::Hsl, "#ff00ff"),
            (FillColorSpace::Hwb, "#ff00ff"),
        ];
        for (name, color) in expected {
            assert_eq!(
                mix("#ff0000", "#0000ff", 0.5, space(name, None)),
                color,
                "{name:?}"
            );
        }
        let longer = space(FillColorSpace::Hsl, Some(FillHueDirection::Longer));
        assert_eq!(mix("#ff0000", "#0000ff", 0.5, longer), "#00ff00");
    }

    #[test]
    fn every_space_converts_back() {
        for name in [
            FillColorSpace::SrgbLinear,
            FillColorSpace::Oklab,
            FillColorSpace::Oklch,
            FillColorSpace::Lab,
            FillColorSpace::Lch,
            FillColorSpace::Hsl,
            FillColorSpace::Hwb,
        ] {
            for color in ["#1e90ff", "#808080", "#ffffff", "#020304"] {
                assert_eq!(
                    mix(color, "#ff0000", 0.0, space(name, None)),
                    color,
                    "{name:?}"
                );
            }
        }
        let wide = space(FillColorSpace::Rec2020, None);
        assert!(blend([0.0; 4], [1.0; 4], 0.5, wide).is_none());
    }
}
