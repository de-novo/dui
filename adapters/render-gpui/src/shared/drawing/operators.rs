//! The compositing operators and blend modes of a drawing on premultiplied pixels
//! (Compositing and Blending 1 §9.1 and §10,
//! <https://drafts.fxtf.org/compositing-1/#porterduffcompositingoperators>).

use crate::raster::Pixel;
use dui_core::source_model::DrawBlend;

/// What `source` composited onto `destination` leaves.
pub(super) fn composite(blend: DrawBlend, destination: Pixel, source: Pixel) -> Pixel {
    use crate::blend::Operator as Op;
    use DrawBlend as B;
    let mode = match blend {
        B::SourceOver => return Op::SourceOver.apply(destination, source),
        B::SourceIn => return Op::SourceIn.apply(destination, source),
        B::SourceOut => return Op::SourceOut.apply(destination, source),
        B::SourceAtop => return Op::SourceAtop.apply(destination, source),
        B::DestinationOver => return Op::DestinationOver.apply(destination, source),
        B::DestinationIn => return Op::DestinationIn.apply(destination, source),
        B::DestinationOut => return Op::DestinationOut.apply(destination, source),
        B::DestinationAtop => return Op::DestinationAtop.apply(destination, source),
        B::Copy => return Op::Source.apply(destination, source),
        B::Xor => return Op::Xor.apply(destination, source),
        B::Lighter => return Op::Plus.apply(destination, source),
        B::Clear => return Op::Clear.apply(destination, source),
        B::Modulate => return Op::Modulate.apply(destination, source),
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
