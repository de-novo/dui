//! The compositing operators and blend modes of a drawing on premultiplied pixels
//! (Compositing and Blending 1 §9.1 and §10,
//! <https://drafts.fxtf.org/compositing-1/#porterduffcompositingoperators>).

use crate::raster::Pixel;
use dui_core::source_model::DrawBlend;

/// What `source` composited onto `destination` leaves.
pub(super) fn composite(blend: DrawBlend, destination: Pixel, source: Pixel) -> Pixel {
    use DrawBlend as B;
    let (from, onto) = (source[3], destination[3]);
    let weigh = |of_source: f32, of_destination: f32| -> Pixel {
        std::array::from_fn(|channel| {
            (source[channel] * of_source + destination[channel] * of_destination).min(1.0)
        })
    };
    let mode = match blend {
        B::SourceOver => return weigh(1.0, 1.0 - from),
        B::SourceIn => return weigh(onto, 0.0),
        B::SourceOut => return weigh(1.0 - onto, 0.0),
        B::SourceAtop => return weigh(onto, 1.0 - from),
        B::DestinationOver => return weigh(1.0 - onto, 1.0),
        B::DestinationIn => return weigh(0.0, from),
        B::DestinationOut => return weigh(0.0, 1.0 - from),
        B::DestinationAtop => return weigh(1.0 - onto, from),
        B::Copy => return source,
        B::Xor => return weigh(1.0 - onto, 1.0 - from),
        B::Lighter => return weigh(1.0, 1.0),
        B::Clear => return [0.0; 4],
        B::Modulate => {
            return std::array::from_fn(|channel| source[channel] * destination[channel]);
        }
        B::Multiply => "multiply",
        B::Screen => "screen",
        B::Overlay => "overlay",
        B::Darken => "darken",
        B::Lighten => "lighten",
        B::ColorDodge => "color-dodge",
        B::ColorBurn => "color-burn",
        B::HardLight => "hard-light",
        B::SoftLight => "soft-light",
        B::Difference => "difference",
        B::Exclusion => "exclusion",
        B::Hue => "hue",
        B::Saturation => "saturation",
        B::Color => "color",
        B::Luminosity => "luminosity",
    };
    let mut out = destination;
    crate::blend::composite(&mut out, source, mode);
    out
}

/// `composite` inside a clip that covers `share` of the pixel.
pub(super) fn clipped(blend: DrawBlend, destination: Pixel, source: Pixel, share: f32) -> Pixel {
    if share >= 1.0 {
        return composite(blend, destination, source);
    }
    let inside = composite(blend, destination, source);
    std::array::from_fn(|channel| {
        destination[channel] + (inside[channel] - destination[channel]) * share
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_operator_weighs_the_two_sides_as_the_specification_lists_them() {
        let (red, blue) = ([0.5, 0.0, 0.0, 0.5], [0.0, 0.0, 1.0, 1.0]);
        let on = |blend| composite(blend, red, blue);
        assert_eq!(on(DrawBlend::SourceOver), blue);
        assert_eq!(on(DrawBlend::SourceIn), [0.0, 0.0, 0.5, 0.5]);
        assert_eq!(on(DrawBlend::DestinationOut), [0.0; 4]);
        assert_eq!(on(DrawBlend::DestinationOver), [0.5, 0.0, 0.5, 1.0]);
        assert_eq!(on(DrawBlend::Xor), [0.0, 0.0, 0.5, 0.5]);
        assert_eq!(on(DrawBlend::Lighter), [0.5, 0.0, 1.0, 1.0]);
        assert_eq!(on(DrawBlend::Clear), [0.0; 4]);
        assert_eq!(on(DrawBlend::Modulate), [0.0, 0.0, 0.0, 0.5]);
        // Half inside a clip, half of what was there stays.
        assert_eq!(
            clipped(DrawBlend::Copy, red, blue, 0.5),
            [0.25, 0.0, 0.5, 0.75]
        );
    }
}
