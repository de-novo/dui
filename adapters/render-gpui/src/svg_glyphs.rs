//! The text of an SVG drawing from the glyphs of the text system, as Chrome draws it.
//!
//! In Chrome 161 the text of a drawing puts down the same ink as the text of a page, for
//! every size from 10 to 120 pixels and dark on light as well as light on dark. `usvg` fills
//! the bare outlines, about an eighth of the ink short at 24 pixels. So the glyphs come from
//! the text system through the curves of [`crate::glyph_tone`], as those of a page do.
//!
//! Turned text comes from its outlines, thickened as macOS thickens glyphs, and text with
//! `geometricPrecision` from the bare ones, both through the same curves.
//!
//! Decorated and dashed text, text painted with a gradient, color glyphs and glyphs over
//! [`LARGEST_GLYPH`] stay as `usvg` draws them.

use crate::{
    glyph_outline::{self, Ink, Line},
    glyph_tone::Tone,
    raster::{self, Raster},
    svg_written, text_shadow,
};
use gpui::{FontId, PlatformTextSystem, RenderGlyphParams, point, px};
use resvg::tiny_skia::{LineJoin, Path, PathBuilder, Transform};
use std::{collections::HashMap, fmt::Write as _, sync::Arc};
use ttf_parser::{Face, OutlineBuilder};
use usvg::{
    fontdb::{Database, ID, Style},
    roxmltree,
};

use crate::shared::LARGEST_GLYPH;

const HREF: &str = "dui-letters:";

/// How a glyph stands on the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Stand {
    /// Upright, as the text system draws glyphs.
    Level,
    /// Turned by quarters, mirrored or stretched: `true` when the line runs down or up.
    Square(bool),
    /// Turned by anything else.
    Slanted,
}

impl Stand {
    fn of(place: Transform) -> Self {
        let zero = |one: f32, other: f32| one.abs() <= 1e-5 * other.abs();
        let Transform { sx, kx, ky, sy, .. } = place;
        if zero(kx, sy) && zero(ky, sx) {
            let level = sx > 0.0 && (sx - sy).abs() <= 1e-4 * sx;
            return if level {
                Self::Level
            } else {
                Self::Square(false)
            };
        }
        if zero(sx, ky) && zero(sy, kx) {
            return Self::Square(true);
        }
        Self::Slanted
    }

    /// The place of a glyph moved to the ones Chrome draws glyphs at: a quarter of a pixel
    /// along the line and a whole one across it, or quarters both ways for slanted text.
    fn settled(self, place: Transform) -> Transform {
        let step = |at: f32, parts: f32| (at * parts + 0.5 + 1e-3).floor() / parts;
        let (across, down) = match self {
            Self::Level | Self::Square(false) => (4.0, 1.0),
            Self::Square(true) => (1.0, 4.0),
            Self::Slanted => (4.0, 4.0),
        };
        Transform {
            tx: step(place.tx, across),
            ty: step(place.ty, down),
            ..place
        }
    }
}

/// The side of the square macOS grows a glyph of `size` pixels by, whose axes are those of the
/// screen: 1.1 % of the size, up to 0.57 pixels, and less the more the text is turned, down to
/// nothing at half a quarter. Measured on stems and heights at 14 sizes from 8 to 200 pixels, and
/// on upright, level, diagonal and round strokes at 27 angles.
pub(crate) fn grown(size: f32, place: Transform) -> f32 {
    if cfg!(target_os = "macos") {
        let (along, across) = (place.sx.powi(2), place.ky.powi(2));
        let turned = ((along - across).abs() / (along + across).max(f32::MIN_POSITIVE)).sqrt();
        (size * 0.011).min(0.57) * turned
    } else {
        0.0
    }
}

/// Writes an outline with its heights downward.
struct Pen(PathBuilder);

impl OutlineBuilder for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to(x, -y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(x, -y);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.0.quad_to(x1, -y1, x, -y);
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.0.cubic_to(x1, -y1, x2, -y2, x, -y);
    }
    fn close(&mut self) {
        self.0.close();
    }
}

/// The fonts of a drawing as the text system knows them.
struct Fonts<'a> {
    files: &'a Database,
    system: Arc<dyn PlatformTextSystem>,
    known: HashMap<ID, Option<FontId>>,
}

impl Fonts<'_> {
    /// The font of the text system that has the face `id`.
    fn font(&mut self, id: ID) -> Option<FontId> {
        if let Some(known) = self.known.get(&id) {
            return *known;
        }
        let found = self.files.face(id).and_then(|face| {
            let font = gpui::Font {
                family: face.families.first()?.0.clone().into(),
                features: gpui::FontFeatures::default(),
                fallbacks: None,
                weight: gpui::FontWeight(f32::from(face.weight.0)),
                style: match face.style {
                    Style::Normal => gpui::FontStyle::Normal,
                    Style::Italic => gpui::FontStyle::Italic,
                    Style::Oblique => gpui::FontStyle::Oblique,
                },
            };
            self.system.font_id(&font).ok()
        });
        self.known.insert(id, found);
        found
    }

    /// The units of a face in one em, `None` when the glyph `id` has colors of its own.
    fn units(&self, face: ID, id: usvg::GlyphId) -> Option<f32> {
        self.files.with_face_data(face, |data, index| {
            let face = Face::parse(data, index).ok()?;
            let id = ttf_parser::GlyphId(u16::try_from(id.0).ok()?);
            let colored = face.is_color_glyph(id)
                || face.glyph_raster_image(id, u16::MAX).is_some()
                || face.glyph_svg_image(id).is_some();
            (!colored).then(|| f32::from(face.units_per_em()))
        })?
    }

    /// The outline of a letter on the screen, `None` when it has no ink.
    fn outline(&self, letter: &Letter) -> Option<Path> {
        self.files.with_face_data(letter.face, |data, index| {
            let face = Face::parse(data, index).ok()?;
            let mut pen = Pen(PathBuilder::new());
            let id = ttf_parser::GlyphId(u16::try_from(letter.id.0).ok()?);
            face.outline_glyph(id, &mut pen)?;
            pen.0.finish()?.transform(letter.at)
        })?
    }

    /// The glyph `id` of a face in the text system. `None` when the text system took another
    /// face.
    fn glyph(&mut self, face: ID, id: usvg::GlyphId) -> Option<(FontId, gpui::GlyphId)> {
        let font = self.font(face)?;
        let glyph = gpui::GlyphId(id.0);
        let metrics = self.system.font_metrics(font);
        let advance = self.system.advance(font, glyph).ok()?.width;
        let same = self.files.with_face_data(face, |data, index| {
            let face = Face::parse(data, index).ok()?;
            let id = ttf_parser::GlyphId(u16::try_from(id.0).ok()?);
            let own = f32::from(face.glyph_hor_advance(id)?);
            Some(
                metrics.units_per_em == u32::from(face.units_per_em())
                    && (metrics.ascent - f32::from(face.ascender())).abs() <= 1.0
                    && (advance - own).abs() <= 1.0,
            )
        })??;
        same.then_some((font, glyph))
    }
}

/// A paint of one color as `0xRRGGBBAA`.
fn color(paint: &usvg::Paint, opacity: usvg::Opacity) -> Option<u32> {
    let usvg::Paint::Color(color) = paint else {
        return None;
    };
    let alpha = (opacity.get() * 255.0).round() as u8;
    Some(u32::from_be_bytes([
        color.red,
        color.green,
        color.blue,
        alpha,
    ]))
}

/// A glyph of a span with its transform to the screen from the units of its font.
struct Letter {
    face: ID,
    id: usvg::GlyphId,
    at: Transform,
    stand: Stand,
    /// The size of the font on the screen.
    size: f32,
}

fn letters(
    span: &usvg::layout::Span,
    place: Transform,
    fonts: &mut Fonts<'_>,
) -> Option<Vec<Letter>> {
    let mut letters = Vec::with_capacity(span.positioned_glyphs.len());
    for glyph in &span.positioned_glyphs {
        let at = place.pre_concat(glyph.transform());
        let units = fonts.units(glyph.font, glyph.id)?;
        let size = (at.sx * at.sy - at.kx * at.ky).abs().sqrt() * units;
        if size > LARGEST_GLYPH {
            return None;
        }
        let stand = Stand::of(at);
        letters.push(Letter {
            face: glyph.font,
            id: glyph.id,
            at: stand.settled(at),
            stand,
            size,
        });
    }
    Some(letters)
}

/// The fill of letters from the text system. `None` when one does not stand upright or is not
/// the glyph the text system would take.
fn level(letters: &[Letter], color: u32, fonts: &mut Fonts<'_>) -> Option<Raster> {
    let mut glyphs = Vec::with_capacity(letters.len());
    for letter in letters {
        if letter.stand != Stand::Level {
            return None;
        }
        let (font_id, glyph_id) = fonts.glyph(letter.face, letter.id)?;
        let (column, shift) = text_shadow::quantized(letter.at.tx)?;
        let params = RenderGlyphParams {
            font_id,
            glyph_id,
            font_size: px(letter.size),
            subpixel_variant: point(shift, 0),
            scale_factor: 1.0,
            is_emoji: false,
            subpixel_rendering: false,
            dilation: 0,
        };
        glyphs.push((params, column, letter.at.ty.round() as i32));
    }
    let (mask, left, top) = text_shadow::glyph_mask(glyphs, fonts.system.as_ref())?;
    let mut out = Raster::over_mask(&mask, (left, top), 1.0);
    let (ink, tone) = (raster::color_pixel(color), Tone::of_color(color));
    for (pixel, coverage) in out.pixels.iter_mut().zip(mask.pixels()) {
        *pixel = ink.map(|value| value * tone.share(coverage.0[0]));
    }
    Some(out)
}

/// The letters drawn from their outlines, `thick` as macOS makes them.
fn outlined(
    letters: &[Letter],
    (ink, thick): (Ink, bool),
    color: u32,
    fonts: &Fonts<'_>,
) -> Option<Raster> {
    let outlines: Vec<_> = letters
        .iter()
        .filter_map(|letter| {
            let bold = if thick {
                grown(letter.size, letter.at)
            } else {
                0.0
            };
            Some((fonts.outline(letter)?, bold))
        })
        .collect();
    glyph_outline::drawn(&outlines, ink, color, 1.0)
}

/// The line along the outlines of a span, in pixels of a screen that shows it `scale` times as
/// large. `None` for a dashed one.
fn line(stroke: &usvg::Stroke, scale: f32) -> Option<Line> {
    let join = match stroke.linejoin() {
        usvg::LineJoin::Miter => LineJoin::Miter,
        usvg::LineJoin::MiterClip => LineJoin::MiterClip,
        usvg::LineJoin::Round => LineJoin::Round,
        usvg::LineJoin::Bevel => LineJoin::Bevel,
    };
    stroke.dasharray().is_none().then(|| Line {
        width: stroke.width().get() * scale,
        join,
        miter_limit: stroke.miterlimit().get(),
    })
}

/// The pixels of one span on the screen in the order they are painted, or `None` when it must
/// stay as `usvg` draws it.
fn span_rasters(
    span: &usvg::layout::Span,
    (place, exact): (Transform, bool),
    fonts: &mut Fonts<'_>,
) -> Option<Vec<Raster>> {
    if span.underline.is_some() || span.overline.is_some() || span.line_through.is_some() {
        return None;
    }
    if !span.visible {
        return Some(Vec::new());
    }
    let letters = letters(span, place, fonts)?;
    let fill = match &span.fill {
        Some(fill) => {
            let color = color(fill.paint(), fill.opacity())?;
            let system = (!exact).then(|| level(&letters, color, fonts)).flatten();
            Some(match system {
                Some(raster) => raster,
                None => outlined(&letters, (Ink::Text, !exact), color, fonts)?,
            })
        }
        None => None,
    };
    let stroke = match &span.stroke {
        Some(stroke) => {
            let scale = (place.sx * place.sy - place.kx * place.ky).abs().sqrt();
            let ink = Ink::Stroke(line(stroke, scale)?);
            let color = color(stroke.paint(), stroke.opacity())?;
            Some(outlined(&letters, (ink, false), color, fonts)?)
        }
        None => None,
    };
    let order = match span.paint_order {
        usvg::PaintOrder::FillAndStroke => [fill, stroke],
        usvg::PaintOrder::StrokeAndFill => [stroke, fill],
    };
    Some(order.into_iter().flatten().collect())
}

/// The spans of a text as image elements in the coordinates of the text.
fn images(
    text: &usvg::Text,
    place: Transform,
    fonts: &mut Fonts<'_>,
    letters: &mut Vec<Arc<Vec<u8>>>,
) -> Option<String> {
    let place = place.pre_concat(text.abs_transform());
    let exact = text.rendering_mode() == usvg::TextRendering::GeometricPrecision;
    let mut rasters = Vec::new();
    for span in text.layouted() {
        rasters.extend(span_rasters(span, (place, exact), fonts)?);
    }
    let Transform {
        sx,
        kx,
        ky,
        sy,
        tx,
        ty,
    } = place.invert()?;
    let mut out = format!("<g transform=\"matrix({sx} {ky} {kx} {sy} {tx} {ty})\">");
    for raster in rasters.iter().filter(|raster| !raster.pixels.is_empty()) {
        let _ = write!(
            out,
            "<image x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" \
             image-rendering=\"optimizeSpeed\" href=\"{HREF}{}\"/>",
            raster.left,
            raster.top,
            raster.width,
            raster.height,
            letters.len()
        );
        letters.push(Arc::new(raster.png()?));
    }
    out.push_str("</g>");
    Some(out)
}

/// The drawing `tree` that `svg` says, as `usvg` writes one, with its text drawn from glyphs
/// for a screen that shows it at `place`. `None` when no text of it can be.
pub(crate) fn drawn(svg: &str, tree: &usvg::Tree, place: Transform) -> Option<usvg::Tree> {
    let document = roxmltree::Document::parse(svg).ok()?;
    let (elements, found) = (svg_written::elements(&document), svg_written::texts(tree));
    if found.len() != elements.len() {
        return None;
    }
    let mut fonts = Fonts {
        files: tree.fontdb(),
        system: text_shadow::installed_fonts()?,
        known: HashMap::new(),
    };
    let (mut out, mut letters, mut from) = (String::new(), Vec::new(), 0);
    for (text, range) in found.into_iter().zip(elements) {
        let Some(images) = images(text, place, &mut fonts, &mut letters) else {
            continue;
        };
        out.push_str(&svg[from..range.start]);
        out.push_str(&images);
        from = range.end;
    }
    if letters.is_empty() {
        return None;
    }
    out.push_str(&svg[from..]);
    let mut options = crate::svg_options(&out);
    options.image_href_resolver.resolve_string = Box::new(move |href, _| {
        let index: usize = href.strip_prefix(HREF)?.parse().ok()?;
        letters.get(index).cloned().map(usvg::ImageKind::PNG)
    });
    usvg::Tree::from_str(&out, &options).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vector_image::Vector;

    /// The ink of a drawing of 100 by 100 pixels: the sum of its alphas in whole pixels.
    fn ink(content: &str) -> f32 {
        #[cfg(target_os = "macos")]
        text_shadow::install_for_test();
        let svg = format!(
            "<svg xmlns='http://www.w3.org/2000/svg' width='100' height='100' \
             font-family='Roboto' font-size='24'>{content}</svg>"
        );
        let vector = Vector::read(svg.as_bytes()).expect("svg");
        let pixels = vector.pixels(100, 100).expect("pixels");
        let alphas = pixels.iter().skip(3).step_by(4);
        alphas.map(|alpha| f32::from(*alpha)).sum::<f32>() / 255.0
    }

    fn near(one: f32, other: f32, share: f32) {
        assert!((one / other - 1.0).abs() <= share, "{one} is not {other}");
    }

    /// The ink of a text as `usvg` draws it, which it does with a gradient.
    #[cfg(target_os = "macos")]
    fn bare(text: &str) -> f32 {
        ink(&format!(
            "<linearGradient id='g'><stop/><stop offset='1' stop-color='#010101'/></linearGradient>\
             <text x='20' y='50' fill='url(#g)'>{text}</text>"
        ))
    }

    #[test]
    fn a_glyph_stands_level_square_or_slanted() {
        let turned = |angle: f32| Stand::of(Transform::from_rotate(angle));
        assert_eq!(turned(0.0), Stand::Level);
        assert_eq!(turned(90.0), Stand::Square(true));
        assert_eq!(turned(180.0), Stand::Square(false));
        assert_eq!(turned(-90.0), Stand::Square(true));
        assert_eq!(turned(30.0), Stand::Slanted);
        assert_eq!(
            Stand::of(Transform::from_scale(2.0, 1.0)),
            Stand::Square(false)
        );
        assert_eq!(
            Stand::of(Transform::from_scale(-1.0, 1.0)),
            Stand::Square(false)
        );
    }

    #[test]
    fn glyphs_move_to_quarters_along_the_line_and_whole_pixels_across() {
        let at = |stand: Stand| {
            let place = stand.settled(Transform::from_translate(10.3, 20.6));
            (place.tx, place.ty)
        };
        assert_eq!(at(Stand::Level), (10.25, 21.0));
        assert_eq!(at(Stand::Square(false)), (10.25, 21.0));
        assert_eq!(at(Stand::Square(true)), (10.0, 20.5));
        assert_eq!(at(Stand::Slanted), (10.25, 20.5));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn mac_glyphs_grow_with_their_size_and_not_at_half_a_quarter() {
        let level = Transform::identity();
        near(grown(20.0, level), 0.22, 1e-4);
        near(grown(200.0, level), 0.57, 1e-4);
        near(grown(20.0, Transform::from_rotate(90.0)), 0.22, 1e-3);
        assert!(grown(20.0, Transform::from_rotate(45.0)) < 0.001);
    }

    #[test]
    fn text_in_a_group_has_the_ink_of_text_outside_one() {
        let text = "<text x='20' y='50'>Hamburg</text>";
        let plain = ink(text);
        near(ink(&format!("<g><g>{text}</g></g>")), plain, 1e-4);
        near(
            ink("<g transform='translate(4 7)'><text x='16' y='43'>Hamburg</text></g>"),
            plain,
            1e-4,
        );
    }

    #[test]
    fn turned_text_has_the_ink_of_level_text() {
        let level = ink("<text x='30' y='60'>Ho</text>");
        for angle in [90, 180, 270] {
            let turned = format!("<text x='50' y='50' transform='rotate({angle} 50 50)'>Ho</text>");
            near(ink(&turned), level, 0.03);
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn text_is_heavier_than_its_bare_outline_and_exact_text_is_lighter() {
        let level = ink("<text x='20' y='50'>Ho</text>");
        let exact = ink("<text x='20' y='50' text-rendering='geometricPrecision'>Ho</text>");
        assert!(level > 1.08 * bare("Ho"), "{level} {}", bare("Ho"));
        assert!(exact < 0.97 * level, "{exact} {level}");
    }

    #[test]
    fn a_stroke_adds_its_ink_and_an_unseen_text_has_none() {
        let fill = ink("<text x='20' y='50'>H</text>");
        let both = ink("<text x='20' y='50' stroke='black' stroke-width='2'>H</text>");
        let line = ink("<text x='20' y='50' fill='none' stroke='black' stroke-width='2'>H</text>");
        assert!(both > fill && both > line, "{fill} {line} {both}");
        assert_eq!(ink("<text x='20' y='50' visibility='hidden'>H</text>"), 0.0);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_weight_of_the_drawing_reaches_its_text() {
        let text = "<text x='20' y='50' font-family='Arial'>H</text>";
        let bold = ink(&format!("<g font-weight='700'>{text}</g>"));
        assert!(bold > 1.2 * ink(text), "{bold} {}", ink(text));
    }

    #[test]
    fn text_with_a_dashed_line_is_still_drawn() {
        let dashed = "<text x='20' y='50' fill='none' stroke='black' stroke-dasharray='2'>H</text>";
        assert!(ink(dashed) > 5.0);
    }
}
