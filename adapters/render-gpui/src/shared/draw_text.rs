//! The text of a drawing as Chrome's canvas draws it: glyphs from the text system, tinted by the
//! same curves as page text, and strokes from the glyph outlines, both on whole pixels of the
//! bitmap. The SVG rasterizer would fill the bare outlines, which come out thinner, and stroke
//! them at their full width. Measured in Chrome 161: a stroke of 2 pixels around glyphs of up to
//! 256 pixels puts down the ink of 1.4, around larger ones the ink of 2.

use super::{glyph_baseline, glyph_ink, text_font, text_runs::styled_runs};
use crate::{
    glyph_outline::{self, Line},
    glyph_tone::Tone,
    raster::{self, Raster},
};
use dui_core::source_model as sm;
use gpui::{App, SharedString, Window, px};
use resvg::tiny_skia::LineJoin;
use std::fmt::Write as _;

/// What draws the text of one drawing.
pub(super) struct Letters<'w> {
    pub window: &'w Window,
    pub cx: &'w App,
    /// Pixels of the bitmap per unit of the drawing.
    pub density: f64,
    /// The model comes from web sources.
    pub web: bool,
}

/// One line of text on its alphabetic baseline.
pub(super) struct Words<'a> {
    pub text: &'a str,
    pub font: &'a sm::DrawFont,
    pub at: (f64, f64),
    /// The part of the line's width that lies left of `at`.
    pub before: f64,
    pub matrix: [f64; 6],
    /// `0xRRGGBBAA`.
    pub color: u32,
    pub stroke: Option<&'a sm::DrawStroke>,
}

impl Letters<'_> {
    /// The text as an SVG image element without its end, or `None` when it is not drawn from
    /// glyphs: turned or stretched text, very large text, dashed strokes and color glyphs.
    pub(super) fn image(&self, words: &Words<'_>) -> Option<String> {
        let [a, b, c, d, e, f] = words.matrix;
        if b != 0.0 || c != 0.0 || a <= 0.0 || (a - d).abs() > 1e-9 {
            return None;
        }
        let scale = a * self.density;
        if words.font.size * scale > f64::from(glyph_ink::LARGEST_GLYPH) {
            return None;
        }
        let style = dui_layout::drawing_text::text_style(words.font, None);
        let runs = styled_runs(self.window.text_system(), words.text, &style, self.web);
        let size = px(text_font::glyph_size(&style));
        let text = SharedString::from(words.text.to_owned());
        let line = self
            .window
            .text_system()
            .shape_line(text, size, &runs, None);
        let mut glyphs = line.runs.iter().flat_map(|run| &run.glyphs);
        if glyphs.any(|glyph| glyph.is_emoji) {
            return None;
        }
        let left = words.at.0 - f64::from(f32::from(line.width)) * words.before;
        let start = (a * left + e) * self.density;
        let baseline = f64::from(glyph_baseline::row((d * words.at.1 + f) * self.density));
        let raster = match words.stroke {
            Some(stroke) => {
                if stroke.dash.iter().any(|dash| *dash > 0.0) {
                    return None;
                }
                let system = self.window.text_system();
                let fonts: Vec<_> = runs
                    .iter()
                    .map(|run| (system.resolve_font(&run.font), run.font.clone()))
                    .collect();
                glyph_outline::stroked(
                    (&line, &fonts),
                    pen(stroke),
                    (start as f32, baseline as f32),
                    (words.color, scale as f32),
                    self.cx,
                )?
            }
            None => self.filled(&line, (start, baseline), scale, words.color)?,
        };
        element(&raster, self.density)
    }

    fn filled(
        &self,
        line: &gpui::ShapedLine,
        (start, baseline): (f64, f64),
        scale: f64,
        color: u32,
    ) -> Option<Raster> {
        let phase = (start - start.floor()) as f32;
        let (mask, left, top) =
            crate::text_shadow::coverage_from(line, scale as f32, phase, self.cx)?;
        let ascent = (f64::from(f32::from(line.ascent)) * scale).round();
        let corner = (
            start.floor() as i32 + left,
            (baseline - ascent) as i32 + top,
        );
        let mut out = Raster::over_mask(&mask, corner, 1.0);
        let (ink, tone) = (raster::color_pixel(color), Tone::of_color(color));
        for (pixel, coverage) in out.pixels.iter_mut().zip(mask.pixels()) {
            *pixel = ink.map(|value| value * tone.share(coverage.0[0]));
        }
        Some(out)
    }
}

fn pen(stroke: &sm::DrawStroke) -> Line {
    Line {
        width: stroke.width as f32,
        join: match stroke.join {
            sm::DrawLineJoin::Miter => LineJoin::Miter,
            sm::DrawLineJoin::Round => LineJoin::Round,
            sm::DrawLineJoin::Bevel => LineJoin::Bevel,
        },
        miter_limit: stroke.miter_limit as f32,
    }
}

/// `raster` as an SVG image on the bitmap's own pixels.
fn element(raster: &Raster, density: f64) -> Option<String> {
    let mut bytes = Vec::with_capacity(raster.pixels.len() * 4);
    for &[red, green, blue, alpha] in &raster.pixels {
        let straight = |value: f32| if alpha > 0.0 { value / alpha } else { 0.0 };
        let channels = [straight(red), straight(green), straight(blue), alpha];
        bytes.extend(channels.map(|value| (value.clamp(0.0, 1.0) * 255.0).round() as u8));
    }
    let (width, height) = (raster.width as u32, raster.height as u32);
    let mut png = Vec::new();
    image::ImageEncoder::write_image(
        image::codecs::png::PngEncoder::new(&mut png),
        &bytes,
        width,
        height,
        image::ExtendedColorType::Rgba8,
    )
    .ok()?;
    let unit = |pixels: i32| f64::from(pixels) / density;
    let mut out = format!(
        "<image x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" image-rendering=\"optimizeSpeed\" \
         href=\"data:{},",
        unit(raster.left),
        unit(raster.top),
        unit(raster.width),
        unit(raster.height),
        crate::svg_files::LETTERS,
    );
    for byte in png {
        let _ = write!(out, "%{byte:02x}");
    }
    out.push('"');
    Some(out)
}

/// The pixels of the bitmap per unit of the drawing.
pub(super) fn density(pixels: u32, length: f64) -> f64 {
    f64::from(pixels) / length.max(f64::MIN_POSITIVE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Bounds, Pixels, point, size};

    #[test]
    fn a_raster_becomes_an_image_on_its_own_pixels() {
        let area = Bounds::<Pixels>::new(point(px(3.0), px(4.0)), size(px(2.0), px(1.0)));
        let mut raster = Raster::new(area, 1.0).expect("raster");
        raster.pixels.fill([0.5, 0.0, 0.0, 0.5]);
        let image = element(&raster, 2.0).expect("image");
        assert!(image.starts_with("<image x=\"1.5\" y=\"2\" width=\"1\" height=\"0.5\""));
        let svg = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"10\" height=\"10\">{image}/></svg>"
        );
        assert!(usvg::Tree::from_str(&svg, &crate::svg_options(&svg)).is_ok());
    }
}
