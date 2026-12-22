//! Pixel-level image content styles, applied to the decoded image before it is fitted.
//!
//! - `imageOrientation` (CSS Images 3 `image-orientation`): `from-image`, the initial
//!   value, applies the image's Exif orientation; `none` ignores it; `rotate-*` turns the
//!   pixels clockwise by quarter turns and `flip-*` then mirrors them horizontally. Layout
//!   sizes the box from the model's intrinsic size; the oriented pixels are fitted into it.
//! - `contentTintColor` and `contentTintMode` recolor the pixels with the Porter-Duff
//!   formulas of Android's `tintMode` (the tint is the source, the image the destination,
//!   both premultiplied). `source-in` is the mode when none is given.
//! - `contentMirroring: rtl` mirrors the pixels horizontally in a right-to-left element.
//! - `imageSampling` `auto`, `smooth` and `high-quality` are drawn with GPUI's smooth
//!   sampling. `pixelated` and `crisp-edges` need nearest-neighbour sampling, which GPUI
//!   does not have, so they are reported.

use super::{Values, color_value, keyword};
use crate::RValue;

pub(super) const NEAREST: &str =
    "GPUI samples images smoothly; pixelated and crisp-edges need nearest-neighbour sampling";
pub(super) const TINT_VALUE: &str = "content tint is not a color, none or currentcolor";

/// Whether an image content property is drawn, and why not. `None` for other properties.
pub(super) fn support(values: &Values, property: &str) -> Option<Result<(), &'static str>> {
    let ok = |drawn: bool, reason| if drawn { Ok(()) } else { Err(reason) };
    Some(match property {
        "imageSampling" => ok(
            !matches!(keyword(values, property), Some("pixelated" | "crisp-edges")),
            NEAREST,
        ),
        "contentTintColor" => ok(
            match values.get(property) {
                None | Some(RValue::Color(_)) => true,
                Some(RValue::Keyword(keyword)) => {
                    keyword == "none" || keyword.eq_ignore_ascii_case("currentcolor")
                }
                Some(_) => false,
            },
            TINT_VALUE,
        ),
        "imageOrientation" | "contentTintMode" | "contentMirroring" => Ok(()),
        _ => return None,
    })
}

/// The quarter turns and mirroring of an orientation keyword, Exif aside.
fn turns(orientation: &str) -> (u8, bool) {
    match orientation {
        "rotate-90" => (1, false),
        "rotate-180" => (2, false),
        "rotate-270" => (3, false),
        "flip" => (0, true),
        "flip-rotate-90" => (1, true),
        "flip-rotate-180" => (2, true),
        "flip-rotate-270" => (3, true),
        _ => (0, false),
    }
}

/// What a content image's pixels need: whether Exif orientation applies, and the rest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Adjust {
    pub(super) exif: bool,
    turns: u8,
    flip: bool,
    tint: Option<(u32, Mode)>,
}

impl Adjust {
    /// A cache key part that tells adjusted images apart.
    pub(super) fn key(&self) -> String {
        format!("{self:?}")
    }
}

/// No adjustment but the image's own Exif orientation.
pub(super) const FROM_IMAGE: Adjust = Adjust {
    exif: true,
    turns: 0,
    flip: false,
    tint: None,
};

/// The adjustments a box's values ask of its image.
pub(super) fn adjust(values: &Values) -> Adjust {
    let orientation = keyword(values, "imageOrientation").unwrap_or("from-image");
    let (turns, flip) = turns(orientation);
    let mirrored = keyword(values, "contentMirroring") == Some("rtl")
        && keyword(values, "writingDirection") == Some("rtl");
    let tint = match values.get("contentTintColor") {
        Some(RValue::Color(color)) => Some(*color),
        Some(RValue::Keyword(keyword)) if keyword.eq_ignore_ascii_case("currentcolor") => {
            Some(color_value(values, "color").unwrap_or(0x000000ff))
        }
        Some(_) | None => None,
    };
    let mode = mode(keyword(values, "contentTintMode").unwrap_or("source-in"));
    Adjust {
        exif: orientation == "from-image",
        turns,
        // Mirroring after the image's own flip undoes it.
        flip: flip != mirrored,
        tint: tint.zip(mode),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode {
    SourceIn,
    SourceAtop,
    SourceOver,
    Multiply,
    Screen,
    Plus,
}

fn mode(keyword: &str) -> Option<Mode> {
    Some(match keyword {
        "source-in" => Mode::SourceIn,
        "source-atop" => Mode::SourceAtop,
        "source-over" => Mode::SourceOver,
        "multiply" => Mode::Multiply,
        "screen" => Mode::Screen,
        "plus" => Mode::Plus,
        _ => return None,
    })
}

/// One premultiplied channel and alpha of the tint `s` over image `d` (Porter-Duff).
fn blend(mode: Mode, (sc, sa): (f32, f32), (dc, da): (f32, f32)) -> (f32, f32) {
    match mode {
        Mode::SourceIn => (sc * da, sa * da),
        Mode::SourceAtop => (sc * da + (1.0 - sa) * dc, da),
        Mode::SourceOver => (sc + (1.0 - sa) * dc, sa + (1.0 - sa) * da),
        Mode::Multiply => (sc * dc, sa * da),
        Mode::Screen => (sc + dc - sc * dc, sa + da - sa * da),
        Mode::Plus => ((sc + dc).min(1.0), (sa + da).min(1.0)),
    }
}

/// Tints straight-alpha BGRA pixels with an RGBA `color`.
fn tint(pixels: &mut [u8], color: u32, mode: Mode) {
    let [r, g, b, a] = color.to_be_bytes().map(|c| f32::from(c) / 255.0);
    // The pixel order is blue, green, red.
    let source = [b * a, g * a, r * a];
    for pixel in pixels.as_chunks_mut::<4>().0 {
        let da = f32::from(pixel[3]) / 255.0;
        let mut alpha = 0.0;
        let mut channels = [0.0; 3];
        for (index, channel) in channels.iter_mut().enumerate() {
            let dc = f32::from(pixel[index]) / 255.0 * da;
            let (c, out_alpha) = blend(mode, (source[index], a), (dc, da));
            *channel = c;
            alpha = out_alpha;
        }
        let byte = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
        pixel[3] = byte(alpha);
        for (index, channel) in channels.into_iter().enumerate() {
            pixel[index] = if alpha > 0.0 {
                byte(channel / alpha)
            } else {
                0
            };
        }
    }
}

/// Applies the adjustments other than Exif to a decoded BGRA image.
pub(super) fn apply(image: image::RgbaImage, adjust: Adjust) -> image::RgbaImage {
    let mut image = match adjust.turns {
        1 => image::imageops::rotate90(&image),
        2 => image::imageops::rotate180(&image),
        3 => image::imageops::rotate270(&image),
        _ => image,
    };
    if adjust.flip {
        image::imageops::flip_horizontal_in_place(&mut image);
    }
    if let Some((color, mode)) = adjust.tint {
        tint(&mut image, color, mode);
    }
    image
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bgra(pixels: &[[u8; 4]], width: u32) -> image::RgbaImage {
        let height = pixels.len() as u32 / width;
        image::RgbaImage::from_raw(width, height, pixels.concat()).expect("pixels")
    }

    #[test]
    fn orientation_turns_clockwise_then_flips() {
        let (a, b) = ([1, 0, 0, 255], [2, 0, 0, 255]);
        let row = bgra(&[a, b], 2);
        let adjust = |orientation: &str| {
            let mut values = Values::new();
            values.insert(
                "imageOrientation".into(),
                RValue::Keyword(orientation.into()),
            );
            super::adjust(&values)
        };
        // A quarter turn clockwise puts the left pixel on top.
        let turned = apply(row.clone(), adjust("rotate-90"));
        assert_eq!(turned.dimensions(), (1, 2));
        assert_eq!(turned.get_pixel(0, 0).0, a);
        let flipped = apply(row.clone(), adjust("flip"));
        assert_eq!(flipped.get_pixel(0, 0).0, b);
        assert!(adjust("from-image").exif);
        assert!(!adjust("none").exif);
        assert_eq!(apply(row.clone(), adjust("none")), row);
    }

    #[test]
    fn tint_modes_follow_porter_duff() {
        // Half-transparent white image pixel, opaque red tint (BGRA bytes).
        let pixel = [255, 255, 255, 128];
        let run = |mode| {
            let mut pixels = pixel;
            tint(&mut pixels, 0xff0000ff, mode);
            pixels
        };
        // source-in keeps the image's alpha and takes the tint's color.
        assert_eq!(run(Mode::SourceIn), [0, 0, 255, 128]);
        // source-over covers the pixel with the opaque tint.
        assert_eq!(run(Mode::SourceOver), [0, 0, 255, 255]);
        // multiply keeps red only, at the image's alpha.
        assert_eq!(run(Mode::Multiply), [0, 0, 255, 128]);
        // screen brightens: red stays full, the other channels keep half the white.
        assert_eq!(run(Mode::Screen), [128, 128, 255, 255]);
        // A transparent pixel stays transparent under source-in.
        let mut clear = [10, 20, 30, 0];
        tint(&mut clear, 0xff0000ff, Mode::SourceIn);
        assert_eq!(clear[3], 0);
    }

    #[test]
    fn mirroring_applies_only_right_to_left() {
        let mut values = Values::new();
        values.insert("contentMirroring".into(), RValue::Keyword("rtl".into()));
        assert!(!adjust(&values).flip);
        values.insert("writingDirection".into(), RValue::Keyword("rtl".into()));
        assert!(adjust(&values).flip);
        // A flipped orientation mirrored again is unflipped.
        values.insert("imageOrientation".into(), RValue::Keyword("flip".into()));
        assert!(!adjust(&values).flip);
    }

    #[test]
    fn exif_orientation_applies_only_from_the_image() {
        use image::ImageEncoder;
        // A 2×1 PNG whose Exif says "rotate 90° clockwise" (orientation 6).
        let exif = vec![
            0x4d, 0x4d, 0x00, 0x2a, 0x00, 0x00, 0x00, 0x08, 0x00, 0x01, 0x01, 0x12, 0x00, 0x03,
            0x00, 0x00, 0x00, 0x01, 0x00, 0x06, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        ];
        let mut png = Vec::new();
        let mut encoder = image::codecs::png::PngEncoder::new(&mut png);
        encoder.set_exif_metadata(exif).expect("exif");
        encoder
            .write_image(
                &[255, 0, 0, 255, 0, 0, 255, 255],
                2,
                1,
                image::ExtendedColorType::Rgba8,
            )
            .expect("png");
        // Regression: the Exif orientation was ignored.
        let oriented = crate::decode_raster(&png, true).expect("decoded");
        assert_eq!(oriented.dimensions(), (1, 2));
        let raw = crate::decode_raster(&png, false).expect("decoded");
        assert_eq!(raw.dimensions(), (2, 1));
    }

    #[test]
    fn nearest_sampling_is_reported() {
        let mut values = Values::new();
        values.insert("imageSampling".into(), RValue::Keyword("pixelated".into()));
        assert_eq!(support(&values, "imageSampling"), Some(Err(NEAREST)));
        values.insert("imageSampling".into(), RValue::Keyword("smooth".into()));
        assert_eq!(support(&values, "imageSampling"), Some(Ok(())));
        assert_eq!(support(&values, "elevation"), None);
    }
}
