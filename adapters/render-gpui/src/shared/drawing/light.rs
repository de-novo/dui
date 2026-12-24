//! The two spaces a drawing mixes colors in: gamma-encoded sRGB and sRGB in linear light
//! (CSS Color 4 §10.3, <https://www.w3.org/TR/css-color-4/#color-conversion-code>).

use crate::{
    gradient::{decode, encode},
    raster::Pixel,
};
use dui_core::source_model::DrawColorSpace as Space;

/// The straight color `[red, green, blue, alpha]` moved from one space to the other.
pub(super) fn straight([red, green, blue, alpha]: Pixel, from: Space, to: Space) -> Pixel {
    let channel = |value: f32| match (from, to) {
        (Space::Srgb, Space::SrgbLinear) => decode(value),
        (Space::SrgbLinear, Space::Srgb) => encode(value),
        (Space::Srgb, Space::Srgb) | (Space::SrgbLinear, Space::SrgbLinear) => value,
    };
    [channel(red), channel(green), channel(blue), alpha]
}

/// The premultiplied `pixel` moved from one space to the other.
pub(super) fn premultiplied(pixel: Pixel, from: Space, to: Space) -> Pixel {
    if from == to || pixel[3] <= 0.0 {
        return pixel;
    }
    crate::raster::premultiply(straight(unpremultiplied(pixel), from, to))
}

/// The straight color of a premultiplied pixel.
pub(super) fn unpremultiplied([red, green, blue, alpha]: Pixel) -> Pixel {
    if alpha <= 0.0 {
        return [0.0; 4];
    }
    let share = |value: f32| (value / alpha).clamp(0.0, 1.0);
    [share(red), share(green), share(blue), alpha]
}

/// `#rrggbbaa` as a straight color of `space`.
pub(super) fn color(text: &str, space: Space) -> Pixel {
    let digits = u32::from_str_radix(text.trim_start_matches('#'), 16).unwrap_or(0);
    let color = digits.to_be_bytes().map(|byte| f32::from(byte) / 255.0);
    straight(color, Space::Srgb, space)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_the_light_is_the_encoded_middle_of_black_and_white() {
        let half = straight([0.5, 0.0, 1.0, 1.0], Space::SrgbLinear, Space::Srgb);
        assert_eq!((half[0] * 255.0).round(), 188.0);
        assert!(half[1] == 0.0 && (half[2] - 1.0).abs() < 1e-6);
        let back = premultiplied([0.25, 0.1, 0.0, 0.5], Space::Srgb, Space::SrgbLinear);
        let back = premultiplied(back, Space::SrgbLinear, Space::Srgb);
        for (one, other) in back.iter().zip([0.25, 0.1, 0.0, 0.5]) {
            assert!((one - other).abs() < 1e-5);
        }
    }
}
