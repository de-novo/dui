//! Blending filter lists (Filter Effects 1 §12).

use super::Blend;
use super::color;
use super::length::{mix, sum, sum_from_zero};
use crate::source_model::animation::ColorBlend;
use crate::source_model::{FilterOperation as F, Length, LengthSum, LengthUnit};

fn zero() -> LengthSum {
    LengthSum::px(0.0)
}

/// A blur by one length.
pub(super) fn blur(value: f64, unit: LengthUnit) -> F {
    F::Blur {
        radius: LengthSum::Length(Length { value, unit }),
    }
}

/// The function of the same kind that changes nothing.
fn identity_of(op: &F) -> F {
    match op {
        F::Brightness { .. } => F::Brightness { amount: 1.0 },
        F::Contrast { .. } => F::Contrast { amount: 1.0 },
        F::Opacity { .. } => F::Opacity { amount: 1.0 },
        F::Saturate { .. } => F::Saturate { amount: 1.0 },
        F::Grayscale { .. } => F::Grayscale { amount: 0.0 },
        F::Invert { .. } => F::Invert { amount: 0.0 },
        F::Sepia { .. } => F::Sepia { amount: 0.0 },
        F::HueRotate { .. } => F::HueRotate { degrees: 0.0 },
        F::ColorMatrix { .. } => F::ColorMatrix {
            values: (0..20).map(|at| f64::from(u8::from(at % 6 == 0))).collect(),
        },
        // No threshold leaves its input alone; `pair` never blends one.
        F::AlphaThreshold { .. } => op.clone(),
        F::Blur { .. } => F::Blur { radius: zero() },
        F::DropShadow { color, .. } => F::DropShadow {
            x: zero(),
            y: zero(),
            blur: zero(),
            color: color.as_ref().map(|_| "#00000000".into()),
        },
        F::EdgeStretch { .. } => F::EdgeStretch { x: 0.0, y: 0.0 },
        F::EdgeExtend { .. } => F::EdgeExtend {
            top: zero(),
            right: zero(),
            bottom: zero(),
            left: zero(),
        },
    }
}

fn pair(a: &F, b: &F, p: f64, how: Option<ColorBlend>) -> Blend<F> {
    // Amounts cannot be negative; these four end at 1.
    let amount = |a: f64, b: f64| mix(a, b, p).max(0.0);
    let share = |a: f64, b: f64| mix(a, b, p).clamp(0.0, 1.0);
    let value = match (a, b) {
        (F::Brightness { amount: a }, F::Brightness { amount: b }) => F::Brightness {
            amount: amount(*a, *b),
        },
        (F::Contrast { amount: a }, F::Contrast { amount: b }) => F::Contrast {
            amount: amount(*a, *b),
        },
        (F::Saturate { amount: a }, F::Saturate { amount: b }) => F::Saturate {
            amount: amount(*a, *b),
        },
        (F::Opacity { amount: a }, F::Opacity { amount: b }) => F::Opacity {
            amount: share(*a, *b),
        },
        (F::Grayscale { amount: a }, F::Grayscale { amount: b }) => F::Grayscale {
            amount: share(*a, *b),
        },
        (F::Invert { amount: a }, F::Invert { amount: b }) => F::Invert {
            amount: share(*a, *b),
        },
        (F::Sepia { amount: a }, F::Sepia { amount: b }) => F::Sepia {
            amount: share(*a, *b),
        },
        (F::HueRotate { degrees: a }, F::HueRotate { degrees: b }) => F::HueRotate {
            degrees: mix(*a, *b, p),
        },
        (F::ColorMatrix { values: a }, F::ColorMatrix { values: b }) => F::ColorMatrix {
            values: a.iter().zip(b).map(|(a, b)| mix(*a, *b, p)).collect(),
        },
        (F::Blur { radius: a }, F::Blur { radius: b }) => F::Blur {
            radius: sum_from_zero(a, b, p),
        },
        (F::EdgeStretch { x, y }, F::EdgeStretch { x: to_x, y: to_y }) => {
            let [x, y] = [(x, to_x), (y, to_y)].map(|(a, b)| mix(*a, *b, p).clamp(-1.0, 1.0));
            F::EdgeStretch { x, y }
        }
        (
            F::EdgeExtend {
                top,
                right,
                bottom,
                left,
            },
            F::EdgeExtend {
                top: to_top,
                right: to_right,
                bottom: to_bottom,
                left: to_left,
            },
        ) => F::EdgeExtend {
            top: sum_from_zero(top, to_top, p),
            right: sum_from_zero(right, to_right, p),
            bottom: sum_from_zero(bottom, to_bottom, p),
            left: sum_from_zero(left, to_left, p),
        },
        (
            F::DropShadow { x, y, blur, color },
            F::DropShadow {
                x: to_x,
                y: to_y,
                blur: to_blur,
                color: to_color,
            },
        ) => {
            let ink = match (color, to_color) {
                (None, None) => None,
                (Some(a), Some(b)) => {
                    let blended = color::parse(a)
                        .zip(color::parse(b))
                        .and_then(|(a, b)| color::blend(a, b, p, how));
                    match blended {
                        Some(color) => Some(color::print(color)),
                        None => return Blend::Unsupported("a color space the blend cannot use"),
                    }
                }
                _ => {
                    return Blend::Unsupported(
                        "a shadow blends between a color and the text color",
                    );
                }
            };
            F::DropShadow {
                x: sum(x, to_x, p),
                y: sum(y, to_y, p),
                blur: sum_from_zero(blur, to_blur, p),
                color: ink,
            }
        }
        _ => return Blend::Discrete,
    };
    Blend::Value(value)
}

pub(super) fn blend(from: &[F], to: &[F], p: f64, how: Option<ColorBlend>) -> Blend<Vec<F>> {
    let mut out = Vec::new();
    for index in 0..from.len().max(to.len()) {
        let result = match (from.get(index), to.get(index)) {
            (Some(a), Some(b)) => pair(a, b, p, how),
            (Some(a), None) => pair(a, &identity_of(a), p, how),
            (None, Some(b)) => pair(&identity_of(b), b, p, how),
            (None, None) => continue,
        };
        match result {
            Blend::Value(op) => out.push(op),
            Blend::Discrete => return Blend::Discrete,
            Blend::Unsupported(reason) => return Blend::Unsupported(reason),
        }
    }
    Blend::Value(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn functions_pair_up_and_missing_ones_fade_in() {
        let blur = |value: f64| F::Blur {
            radius: LengthSum::px(value),
        };
        let from = [blur(4.0)];
        let to = [blur(8.0), F::Brightness { amount: 3.0 }];
        let Blend::Value(half) = blend(&from, &to, 0.5, None) else {
            panic!("a list");
        };
        assert_eq!(half, [blur(6.0), F::Brightness { amount: 2.0 }]);
        let stretch = |y: f64| [F::EdgeStretch { x: 0.0, y }];
        let Blend::Value(half) = blend(&stretch(-0.5), &[], 0.5, None) else {
            panic!("a list");
        };
        assert_eq!(half, stretch(-0.25));
        let extend = |left: f64| {
            let [top, right, bottom] = [0.0; 3].map(LengthSum::px);
            [F::EdgeExtend {
                top,
                right,
                bottom,
                left: LengthSum::px(left),
            }]
        };
        let Blend::Value(half) = blend(&[], &extend(80.0), 0.25, None) else {
            panic!("a list");
        };
        assert_eq!(half, extend(20.0));
        assert!(matches!(
            blend(&from, &[F::Sepia { amount: 1.0 }], 0.5, None),
            Blend::Discrete
        ));
    }
}
