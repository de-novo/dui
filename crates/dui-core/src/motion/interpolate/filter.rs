//! Blending filter lists (Filter Effects 1 §12).

use super::Blend;
use super::color;
use super::length::{blend as length, mix};
use crate::source_model::animation::ColorBlend;
use crate::source_model::{FilterOperation as F, Length, LengthUnit};

fn zero() -> Length {
    Length {
        value: 0.0,
        unit: LengthUnit::Px,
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
        F::Blur { .. } => F::Blur { radius: zero() },
        F::DropShadow { color, .. } => F::DropShadow {
            x: zero(),
            y: zero(),
            blur: zero(),
            color: color.as_ref().map(|_| "#00000000".into()),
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
        (F::Blur { radius: a }, F::Blur { radius: b }) => match length(a, b, p) {
            Some(radius) => F::Blur {
                radius: Length {
                    value: radius.value.max(0.0),
                    ..radius
                },
            },
            None => return Blend::Unsupported("a filter blends lengths of two units"),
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
            let parts = [(x, to_x), (y, to_y), (blur, to_blur)].map(|(a, b)| length(a, b, p));
            let [Some(x), Some(y), Some(blur)] = parts else {
                return Blend::Unsupported("a filter blends lengths of two units");
            };
            F::DropShadow {
                x,
                y,
                blur,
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
            radius: Length {
                value,
                unit: LengthUnit::Px,
            },
        };
        let from = [blur(4.0)];
        let to = [blur(8.0), F::Brightness { amount: 3.0 }];
        let Blend::Value(half) = blend(&from, &to, 0.5, None) else {
            panic!("a list");
        };
        assert_eq!(half, [blur(6.0), F::Brightness { amount: 2.0 }]);
        assert!(matches!(
            blend(&from, &[F::Sepia { amount: 1.0 }], 0.5, None),
            Blend::Discrete
        ));
    }
}
