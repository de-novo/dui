//! What the glyphs of a line put on a CPU raster: the coverage of plain glyphs, which take the
//! text colour, and the pictures of colour glyphs, which keep their own colours.

use super::{Key, ShadowPainter, area};
use crate::raster::{self, Pixel, Raster};
use gpui::{App, PlatformTextSystem, ShapedLine};
use image::GrayImage;

pub(crate) struct LineInk {
    /// The coverage of the plain glyphs, empty when there are none.
    pub(crate) mask: GrayImage,
    /// The device offset of the top-left corner of the mask from the line origin.
    pub(crate) left: i32,
    pub(crate) top: i32,
    pub(crate) pictures: Vec<GlyphPicture>,
}

/// A colour glyph, its corner given as that of the mask is.
pub(crate) struct GlyphPicture {
    left: i32,
    top: i32,
    width: i32,
    /// Straight-alpha BGRA, as the text system of the platform hands colour glyphs out.
    bytes: Vec<u8>,
}

impl GlyphPicture {
    pub(crate) fn new((left, top): (i32, i32), width: i32, bytes: Vec<u8>) -> Self {
        Self {
            left,
            top,
            width: width.max(1),
            bytes,
        }
    }

    /// Paints the glyph with the line origin at this sample of `out`. Of the text colour only
    /// the opacity counts.
    pub(crate) fn paint(&self, out: &mut Raster, (x, y): (i32, i32), opacity: f32) {
        let corner = (x + self.left, y + self.top);
        for (index, texel) in (0..).zip(self.bytes.as_chunks::<4>().0) {
            let (x, y) = (corner.0 + index % self.width, corner.1 + index / self.width);
            if x < 0 || y < 0 || x >= out.width || y >= out.height {
                continue;
            }
            let at = (y * out.width + x) as usize;
            raster::over(
                &mut out.pixels[at],
                premultiplied(texel).map(|value| value * opacity),
            );
        }
    }
}

fn premultiplied(&[blue, green, red, alpha]: &[u8; 4]) -> Pixel {
    raster::premultiply([red, green, blue, alpha].map(|byte| f32::from(byte) / 255.0))
}

/// The ink of a line that starts this far inside a device pixel.
pub(crate) fn line_ink(line: &ShapedLine, scale: f32, start: f32, cx: &App) -> Option<LineInk> {
    let fonts = cx.try_global::<ShadowPainter>()?.fonts.as_ref();
    let mut key = Key::new(line, scale, start, Vec::new())?;
    let (coloured, plain) = (key.glyphs.into_iter()).partition(|(params, _, _)| params.is_emoji);
    key.glyphs = plain;
    let (mask, left, top) = key.mask(fonts)?;
    key.glyphs = coloured;
    Some(LineInk {
        mask,
        left,
        top,
        pictures: key.pictures(fonts)?,
    })
}

impl Key {
    fn pictures(&self, fonts: &dyn PlatformTextSystem) -> Option<Vec<GlyphPicture>> {
        let mut pictures = Vec::new();
        let mut budget = super::PIXELS;
        for (params, x, y) in &self.glyphs {
            let rect = fonts.glyph_raster_bounds(params).ok()?;
            if rect.size.width.0 == 0 || rect.size.height.0 == 0 {
                continue;
            }
            let (size, bytes) = fonts.rasterize_glyph(params, rect).ok()?;
            let count = area(size.width.0, size.height.0)?;
            budget = budget.checked_sub(count)?;
            if bytes.len() != count * 4 {
                return None;
            }
            let corner = (
                x.checked_add(rect.origin.x.0)?,
                y.checked_add(rect.origin.y.0)?,
            );
            pictures.push(GlyphPicture::new(corner, size.width.0, bytes));
        }
        Some(pictures)
    }
}
