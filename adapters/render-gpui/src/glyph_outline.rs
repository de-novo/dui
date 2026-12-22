//! The exact outlines of shaped glyphs, read from their font files, for the stroke of HTML
//! text (`-webkit-text-stroke`). Chrome strokes each glyph's outline path with the stroke
//! width centred on it, so the stroke is that path stroked with antialiasing; the font
//! file of each run is the one GPUI shaped it with, found by its family, weight and style
//! among the fonts the drawing code knows. GPUI names the font of a shaped run only while
//! its font cache holds it, so the fonts the line was shaped with are asked too. A run
//! whose font file is not found returns `None`, and the caller strokes the glyphs'
//! coverage instead.

use gpui::{App, Font, ShapedLine};
use resvg::tiny_skia;
use std::collections::BTreeMap;
use usvg::fontdb;

/// Device pixel coverage of the stroke and the device rectangle (left, top, width, height)
/// it fills, relative to the line's origin.
pub(crate) type Piece = (Vec<f32>, (i32, i32, i32, i32));

/// The stroke of all glyphs of `line`, `width` CSS pixels wide, at `device` pixels per CSS
/// pixel; `fonts` are the fonts it was shaped with. Corners are mitred as SVG strokes are
/// by default; round joins measured further from Chrome 161 on every text stroke picture.
pub(crate) fn stroke(
    line: &ShapedLine,
    fonts: &[Font],
    width: f32,
    device: f32,
    cx: &App,
) -> Option<Piece> {
    let path = outline(line, fonts, device, cx)?;
    let Some(path) = path else {
        return Some((Vec::new(), (0, 0, 0, 0)));
    };
    let stroke = tiny_skia::Stroke {
        width: width * device,
        line_join: tiny_skia::LineJoin::Miter,
        ..tiny_skia::Stroke::default()
    };
    let reach = (stroke.width * stroke.miter_limit).ceil() as i32 + 2;
    let bounds = path.bounds();
    let left = bounds.left().floor() as i32 - reach;
    let top = bounds.top().floor() as i32 - reach;
    let columns = bounds.right().ceil() as i32 + reach - left;
    let rows = bounds.bottom().ceil() as i32 + reach - top;
    if columns as usize * rows as usize > crate::raster::MAX_PIXELS {
        return None;
    }
    let mut pixmap =
        tiny_skia::Pixmap::new(u32::try_from(columns).ok()?, u32::try_from(rows).ok()?)?;
    let mut paint = tiny_skia::Paint::default();
    paint.set_color_rgba8(0, 0, 0, 255);
    paint.anti_alias = true;
    pixmap.stroke_path(
        &path,
        &paint,
        &stroke,
        tiny_skia::Transform::from_translate(-left as f32, -top as f32),
        None,
    );
    let coverage = pixmap
        .pixels()
        .iter()
        .map(|pixel| f32::from(pixel.alpha()) / 255.0)
        .collect();
    Some((coverage, (left, top, columns, rows)))
}

/// The outlines of the line's glyphs in device pixels from its origin, `Some(None)` when
/// it has no ink, or `None` when a font file is not found.
fn outline(
    line: &ShapedLine,
    shaped_with: &[Font],
    device: f32,
    cx: &App,
) -> Option<Option<tiny_skia::Path>> {
    let fonts = crate::svg_files::svg_fonts();
    let system = cx.text_system();
    let mut faces = BTreeMap::new();
    let mut builder = tiny_skia::PathBuilder::new();
    for run in &line.runs {
        let face = match faces.get(&run.font_id.0) {
            Some(face) => *face,
            None => {
                let font = system
                    .get_font_for_id(run.font_id)
                    .or_else(|| shaped_font(system, shaped_with, run.font_id))?;
                let face = fonts.query(&fontdb::Query {
                    families: &[fontdb::Family::Name(font.family.as_ref())],
                    weight: fontdb::Weight(font.weight.0.round() as u16),
                    stretch: fontdb::Stretch::Normal,
                    style: match font.style {
                        gpui::FontStyle::Normal => fontdb::Style::Normal,
                        gpui::FontStyle::Italic => fontdb::Style::Italic,
                        gpui::FontStyle::Oblique => fontdb::Style::Oblique,
                    },
                })?;
                faces.insert(run.font_id.0, face);
                face
            }
        };
        fonts.with_face_data(face, |data, index| {
            let face = ttf_parser::Face::parse(data, index).ok()?;
            let scale = f32::from(line.font_size) * device / f32::from(face.units_per_em());
            for glyph in &run.glyphs {
                // GPUI draws the glyphs of a line on a whole-pixel baseline.
                let baseline = (f32::from(line.ascent + glyph.position.y) * device).round();
                let mut pen = Pen {
                    builder: &mut builder,
                    origin: (f32::from(glyph.position.x) * device, baseline),
                    scale,
                };
                face.outline_glyph(ttf_parser::GlyphId(glyph.id.0 as u16), &mut pen);
            }
            Some(())
        })??;
    }
    Some(builder.finish())
}

/// The font among those the line was shaped with whose face is the run's. GPUI may give
/// one face a second id that its cache does not name; such an id has the same metrics as
/// the id of the font it was shaped from.
fn shaped_font(system: &gpui::TextSystem, fonts: &[Font], id: gpui::FontId) -> Option<Font> {
    let size = gpui::px(1000.0);
    let metrics = |id| {
        (
            system.units_per_em(id),
            system.bounding_box(id, size),
            system.ascent(id, size),
            system.descent(id, size),
            system.cap_height(id, size),
            system.x_height(id, size),
        )
    };
    let own = metrics(id);
    fonts
        .iter()
        .find(|font| {
            let resolved = system.resolve_font(font);
            resolved == id || metrics(resolved) == own
        })
        .cloned()
}

/// Writes a glyph outline in font units into device pixels: y grows downwards.
struct Pen<'a> {
    builder: &'a mut tiny_skia::PathBuilder,
    origin: (f32, f32),
    scale: f32,
}

impl Pen<'_> {
    fn at(&self, x: f32, y: f32) -> (f32, f32) {
        (
            self.origin.0 + x * self.scale,
            self.origin.1 - y * self.scale,
        )
    }
}

impl ttf_parser::OutlineBuilder for Pen<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        let (x, y) = self.at(x, y);
        self.builder.move_to(x, y);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let (x, y) = self.at(x, y);
        self.builder.line_to(x, y);
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (x1, y1) = self.at(x1, y1);
        let (x, y) = self.at(x, y);
        self.builder.quad_to(x1, y1, x, y);
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (x1, y1) = self.at(x1, y1);
        let (x2, y2) = self.at(x2, y2);
        let (x, y) = self.at(x, y);
        self.builder.cubic_to(x1, y1, x2, y2, x, y);
    }

    fn close(&mut self) {
        self.builder.close();
    }
}
