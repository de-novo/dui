//! Glyphs drawn from their outlines: strokes, made-up bold and slanted faces, stretched and
//! slanted glyphs. GPUI only draws a glyph as its font has it.
//!
//! GPUI does not tell which file a shaped glyph comes from, so the face is found among the
//! installed ones by its metrics and by the size of the glyphs of the line. Without a face,
//! as in the browser, the coverage GPUI's text system gives is reshaped instead.
use crate::glyph_hinting::Hinting;
use crate::glyph_tone::Tone;
use crate::raster::{self, Raster};
use gpui::{App, Bounds, Font, FontId, Pixels, Point, ShapedLine};
use gpui::{Window, point, px, size};
use resvg::tiny_skia::LineJoin;
use std::sync::Arc;

/// How the outlines of a run differ from the ones in the font.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Form {
    pub scale_x: f32,
    /// The shift to the right per unit of height above the baseline.
    pub skew_x: f32,
    /// The width of a line along the outline, in CSS pixels, that makes the glyph bolder.
    pub embolden: f32,
}

impl Default for Form {
    fn default() -> Self {
        Self {
            scale_x: 1.0,
            skew_x: 0.0,
            embolden: 0.0,
        }
    }
}

/// What a missing face may be made up from (CSS Fonts 4 §9.2).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Synthesis {
    pub bold: bool,
    pub italic: bool,
}

/// The slant of a made-up italic face in Chrome.
const SLANT: f32 = 0.25;

/// The width Chrome adds to the glyphs of a made-up bold face: 1/24 of the font size up to 9
/// pixels, 1/32 from 36 pixels on.
fn extra(size: f32) -> f32 {
    let along = ((size - 9.0) / 27.0).clamp(0.0, 1.0);
    size * (1.0 / 24.0 + along * (1.0 / 32.0 - 1.0 / 24.0))
}

#[cfg(not(target_family = "wasm"))]
mod same_face;

#[cfg(not(target_family = "wasm"))]
mod installed {
    use super::same_face::same;
    use super::*;
    use crate::glyph_hinting::Fitted;
    use crate::shared::installed_fonts;
    use gpui::PlatformTextSystem;
    use resvg::tiny_skia::{Path, PathBuilder};
    use std::{cell::RefCell, collections::HashMap};
    use ttf_parser::{Face, GlyphId, OutlineBuilder};
    use usvg::fontdb::{ID, Style};

    #[derive(Clone, Copy)]
    pub(super) struct Found {
        id: ID,
        pub no_bold: bool,
        pub no_italic: bool,
    }

    thread_local! {
        static KNOWN: RefCell<HashMap<FontId, Option<Found>>> = RefCell::default();
    }

    /// The installed face of a font, given glyphs of it that have ink.
    pub(super) fn find(
        font: FontId,
        named: Option<&Font>,
        glyphs: &[u32],
        system: &dyn PlatformTextSystem,
    ) -> Option<Found> {
        if let Some(known) = KNOWN.with(|known| known.borrow().get(&font).copied()) {
            return known;
        }
        if glyphs.is_empty() {
            return None;
        }
        let of_family = |face: &usvg::fontdb::FaceInfo, family: &str| {
            face.families.iter().any(|(name, _)| name == family)
        };
        let ours = |face: &usvg::fontdb::FaceInfo| {
            named.is_some_and(|font| of_family(face, font.family.as_ref()))
        };
        let matches = |face: &&usvg::fontdb::FaceInfo| {
            installed_fonts()
                .with_face_data(face.id, |data, index| {
                    Face::parse(data, index).is_ok_and(|face| same(&face, font, glyphs, system))
                })
                .unwrap_or(false)
        };
        let found = installed_fonts()
            .faces()
            .filter(|face| ours(face))
            .find(matches)
            .or_else(|| {
                installed_fonts()
                    .faces()
                    .filter(|face| !ours(face))
                    .find(matches)
            })
            .map(|face| {
                let family = face.families.first().map(|(name, _)| name.as_str());
                let siblings: Vec<_> = installed_fonts()
                    .faces()
                    .filter(|other| family.is_some_and(|family| of_family(other, family)))
                    .collect();
                Found {
                    id: face.id,
                    no_bold: !siblings.iter().any(|face| face.weight.0 >= 600),
                    no_italic: !siblings.iter().any(|face| face.style != Style::Normal),
                }
            });
        KNOWN.with(|known| known.borrow_mut().insert(font, found));
        found
    }

    struct Pen {
        path: PathBuilder,
        origin: (f32, f32),
        scale: f32,
        form: Form,
    }

    impl Pen {
        fn at(&self, x: f32, y: f32) -> (f32, f32) {
            let (x, y) = (x * self.scale, y * self.scale);
            (
                self.origin.0 + x * self.form.scale_x + y * self.form.skew_x,
                self.origin.1 - y,
            )
        }
    }

    impl OutlineBuilder for Pen {
        fn move_to(&mut self, x: f32, y: f32) {
            let (x, y) = self.at(x, y);
            self.path.move_to(x, y);
        }
        fn line_to(&mut self, x: f32, y: f32) {
            let (x, y) = self.at(x, y);
            self.path.line_to(x, y);
        }
        fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
            let ((x1, y1), (x, y)) = (self.at(x1, y1), self.at(x, y));
            self.path.quad_to(x1, y1, x, y);
        }
        fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
            let ((x1, y1), (x2, y2), (x, y)) = (self.at(x1, y1), self.at(x2, y2), self.at(x, y));
            self.path.cubic_to(x1, y1, x2, y2, x, y);
        }
        fn close(&mut self) {
            self.path.close();
        }
    }

    /// The outline of one glyph with its origin at `origin`, `None` when it has no ink.
    pub(super) fn outline(
        found: Found,
        glyph: u32,
        origin: (f32, f32),
        font_size: f32,
        form: Form,
        (hinting, fitted): (Hinting, &mut HashMap<ID, Option<Fitted>>),
    ) -> Option<Path> {
        installed_fonts().with_face_data(found.id, |data, index| {
            if hinting != Hinting::None {
                let fitted = fitted
                    .entry(found.id)
                    .or_insert_with(|| Fitted::new(data, index, font_size, hinting));
                // A face without outlines to fit is drawn as it is.
                if let Some(fitted) = fitted {
                    let mut pen = Pen {
                        path: PathBuilder::new(),
                        origin,
                        scale: 1.0,
                        form,
                    };
                    fitted.outline(data, index, glyph, &mut pen)?;
                    return pen.path.finish();
                }
            }
            let face = Face::parse(data, index).ok()?;
            let mut pen = Pen {
                path: PathBuilder::new(),
                origin,
                scale: font_size / f32::from(face.units_per_em()),
                form,
            };
            face.outline_glyph(GlyphId(glyph as u16), &mut pen)?;
            pen.path.finish()
        })?
    }
}

/// The form each run of a line needs: what the style asks for, and what the face lacks.
pub(crate) fn forms(
    line: &ShapedLine,
    fonts: &[(FontId, Font)],
    shape: Option<dui_layout::GlyphShape>,
    synthesis: Synthesis,
    wanted: (f64, bool),
    device: f32,
    cx: &App,
) -> Option<Vec<Form>> {
    let shape = shape.unwrap_or_default();
    let base = Form {
        scale_x: shape.scale_x as f32,
        skew_x: shape.skew_x as f32,
        embolden: 0.0,
    };
    let (weight, italic) = wanted;
    let bold = synthesis.bold && weight >= 600.0;
    let slant = synthesis.italic && italic;
    if base == Form::default() && !bold && !slant {
        return None;
    }
    let forms: Vec<Form> = line
        .runs
        .iter()
        .map(|run| {
            let lacks = if is_prepared(run.font_id, fonts) {
                (false, false)
            } else {
                lacking(run, fonts, cx)
            };
            let size = f32::from(line.font_size) * device;
            Form {
                skew_x: base.skew_x + if slant && lacks.1 { SLANT } else { 0.0 },
                embolden: if bold && lacks.0 {
                    extra(size) / device
                } else {
                    0.0
                },
                ..base
            }
        })
        .collect();
    forms
        .iter()
        .any(|form| *form != Form::default())
        .then_some(forms)
}

/// Whether `id` is a face that was prepared for its text.
fn is_prepared(id: FontId, fonts: &[(FontId, Font)]) -> bool {
    fonts
        .iter()
        .any(|(font, named)| *font == id && crate::font_files::is_prepared(&named.family))
}

/// Whether the family of a run has no bold face and no slanted one.
#[cfg(not(target_family = "wasm"))]
fn lacking(run: &gpui::ShapedRun, fonts: &[(FontId, Font)], cx: &App) -> (bool, bool) {
    if run.glyphs.iter().any(|glyph| glyph.is_emoji) {
        return (false, false);
    }
    face(run, fonts, cx).map_or((false, false), |found| (found.no_bold, found.no_italic))
}

/// The faces the viewer loads are Roboto, which has both, and Droid Sans Fallback.
#[cfg(target_family = "wasm")]
fn lacking(run: &gpui::ShapedRun, fonts: &[(FontId, Font)], _: &App) -> (bool, bool) {
    let roboto = fonts
        .iter()
        .any(|(id, font)| *id == run.font_id && font.family.as_ref() == "Roboto");
    (!roboto, !roboto)
}

#[cfg(not(target_family = "wasm"))]
fn face(run: &gpui::ShapedRun, fonts: &[(FontId, Font)], cx: &App) -> Option<installed::Found> {
    let system = crate::text_shadow::platform_fonts(cx)?;
    let mut glyphs: Vec<u32> = run.glyphs.iter().map(|glyph| glyph.id.0).collect();
    glyphs.sort_unstable();
    glyphs.dedup();
    glyphs.truncate(16);
    let named = fonts
        .iter()
        .find(|(id, _)| *id == run.font_id)
        .map(|(_, font)| font);
    installed::find(run.font_id, named, &glyphs, system.as_ref())
}

/// Whether the font files of all glyphs of a line are known. An emoji is a picture, which has
/// no outline.
#[cfg(not(target_family = "wasm"))]
pub(crate) fn knows_faces(line: &ShapedLine, fonts: &[(FontId, Font)], cx: &App) -> bool {
    line.runs
        .iter()
        .filter(|run| run.glyphs.iter().any(|glyph| !glyph.is_emoji))
        .all(|run| face(run, fonts, cx).is_some())
}

/// A line along the outline, half of it on either side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Line {
    /// In CSS pixels.
    pub width: f32,
    pub join: LineJoin,
    pub miter_limit: f32,
}

impl Line {
    /// The line `textStrokeWidth` draws.
    pub(crate) fn mitered(width: f32) -> Self {
        Self {
            width,
            join: LineJoin::Miter,
            miter_limit: 4.0,
        }
    }

    fn stroke(self, extra: f32, device: f32) -> resvg::tiny_skia::Stroke {
        resvg::tiny_skia::Stroke {
            width: self.width * device + extra,
            miter_limit: self.miter_limit,
            line_cap: resvg::tiny_skia::LineCap::Butt,
            line_join: self.join,
            dash: None,
        }
    }
}

/// What is drawn of each glyph.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Ink {
    Fill,
    /// As the text system of macOS fills glyphs: every pixel by its exact coverage, through the
    /// curve of the color, and a bolder outline grown by a square instead of a line.
    Text,
    Stroke(Line),
}

/// The glyphs of a line on the pixels they are drawn on.
#[cfg(not(target_family = "wasm"))]
struct Placed {
    glyphs: Vec<(installed::Found, u32, (f32, f32), Form)>,
    font_size: f32,
    device: f32,
    hinting: Hinting,
    /// Everything the picture depends on besides its color.
    key: String,
}

#[cfg(not(target_family = "wasm"))]
impl Placed {
    /// The glyphs of a line whose baseline starts at `(start, baseline)` in device pixels, or
    /// `None` when the outlines of one are not known.
    fn new(
        line: &ShapedLine,
        fonts: &[(FontId, Font)],
        forms: Option<&[Form]>,
        (start, baseline): (f32, f32),
        (device, exact, hinting): (f32, bool, Hinting),
        cx: &App,
    ) -> Option<Self> {
        let font_size = f32::from(line.font_size) * device;
        let mut glyphs = Vec::new();
        let mut key = format!("{font_size}*{device}{hinting:?}|{start},{baseline}");
        for (index, run) in line.runs.iter().enumerate() {
            let form = forms
                .and_then(|forms| forms.get(index))
                .copied()
                .unwrap_or_default();
            let Some(found) = face(run, fonts, cx) else {
                if run.glyphs.is_empty() {
                    continue;
                }
                return None;
            };
            key.push_str(&format!("|{:?}{form:?}", run.font_id));
            for glyph in &run.glyphs {
                let x = start + f32::from(glyph.position.x) * device;
                // Chrome starts a glyph at a quarter of a pixel.
                let x = if exact {
                    x
                } else {
                    (x * 4.0 + 0.5).floor() / 4.0
                };
                let y = baseline + (f32::from(glyph.position.y) * device).round();
                key.push_str(&format!(",{}@{x},{y}", glyph.id.0));
                glyphs.push((found, glyph.id.0, (x, y), form));
            }
        }
        Some(Self {
            glyphs,
            font_size,
            device,
            hinting,
            key,
        })
    }

    fn draw(&self, ink: Ink, color: u32) -> Option<Raster> {
        let level = resvg::tiny_skia::Transform::identity();
        let grown = match ink {
            Ink::Text => crate::svg_glyphs::grown(self.font_size, level),
            Ink::Fill | Ink::Stroke(_) => 0.0,
        };
        let mut fitted = Default::default();
        let outlines: Vec<_> = self
            .glyphs
            .iter()
            .filter_map(|&(found, glyph, at, form)| {
                let path = installed::outline(
                    found,
                    glyph,
                    at,
                    self.font_size,
                    form,
                    (self.hinting, &mut fitted),
                )?;
                Some((path, form.embolden * self.device + grown))
            })
            .collect();
        drawn(&outlines, ink, color, self.device)
    }
}

/// Outlines on the pixels they are drawn on, each with the width of the line that makes it
/// bolder. A pixel is `1 / device` long.
pub(crate) fn drawn(
    outlines: &[(resvg::tiny_skia::Path, f32)],
    ink: Ink,
    color: u32,
    device: f32,
) -> Option<Raster> {
    let outlines: Vec<_> = outlines
        .iter()
        .map(|(path, bold)| {
            // Mitered corners reach out as far as half the width times their limit.
            let (width, reach) = match ink {
                Ink::Fill | Ink::Text => (0.0, 4.0),
                Ink::Stroke(line) => (line.width * device, line.miter_limit.max(1.5)),
            };
            let room = (width + bold) * reach / 2.0 + 2.0;
            (path, *bold, room)
        })
        .collect();
    let [left, top, right, bottom] = outlines
        .iter()
        .map(|(path, _, room)| {
            let own = path.bounds();
            [
                own.left() - room,
                own.top() - room,
                own.right() + room,
                own.bottom() + room,
            ]
        })
        .reduce(|a, b| {
            [
                a[0].min(b[0]),
                a[1].min(b[1]),
                a[2].max(b[2]),
                a[3].max(b[3]),
            ]
        })
        .unwrap_or_default();
    let area = Bounds {
        origin: point(px(left / device), px(top / device)),
        size: size(
            px((right - left).max(1.0) / device),
            px((bottom - top).max(1.0) / device),
        ),
    };
    let mut out = Raster::new(area, device)?;
    for (path, bold, room) in &outlines {
        draw_outline(&mut out, (path, *bold, *room), ink, color)?;
    }
    Some(out)
}

/// Draws one glyph into `out`, an emboldened one with a line of `bold` pixels around it.
fn draw_outline(
    out: &mut Raster,
    (path, bold, room): (&resvg::tiny_skia::Path, f32, f32),
    ink: Ink,
    color: u32,
) -> Option<()> {
    use resvg::tiny_skia::{FillRule, Paint, PathStroker, Pixmap, Transform};
    let own = path.bounds();
    let rows = clamp_span(own.top() - room, own.bottom() + room, out.top, out.height);
    let columns = clamp_span(own.left() - room, own.right() + room, out.left, out.width);
    if rows.is_empty() || columns.is_empty() {
        return Some(());
    }
    let mut paint = Paint::default();
    paint.set_color_rgba8(0, 0, 0, 255);
    paint.anti_alias = false;
    let down = match ink {
        Ink::Text => ACROSS,
        Ink::Fill | Ink::Stroke(_) => DOWN,
    };
    let mut mask = Pixmap::new((columns.len() * ACROSS) as u32, (rows.len() * down) as u32)?;
    let place = Transform::from_translate(
        -(out.left + columns.start as i32) as f32,
        -(out.top + rows.start as i32) as f32,
    )
    .post_scale(ACROSS as f32, down as f32);
    match ink {
        // A made-up bold face is stroked wider.
        Ink::Stroke(line) => {
            mask.stroke_path(path, &paint, &line.stroke(bold, out.scale), place, None);
        }
        Ink::Text => {
            let half = bold / 2.0;
            for (x, y) in [(-half, -half), (half, -half), (-half, half), (half, half)] {
                let place = place.pre_translate(x, y);
                mask.fill_path(path, &paint, FillRule::Winding, place, None);
            }
        }
        Ink::Fill => {
            mask.fill_path(path, &paint, FillRule::Winding, place, None);
            if bold > 0.0
                && let Some(line) =
                    PathStroker::new().stroke(path, &Line::mitered(0.0).stroke(bold, 1.0), 1.0)
            {
                mask.fill_path(&line, &paint, FillRule::Winding, place, None);
            }
        }
    }
    let tone = match ink {
        Ink::Stroke(_) => Tone::of_line(color),
        Ink::Fill | Ink::Text => Tone::of_color(color),
    };
    let color = raster::color_pixel(color);
    for row in rows.clone() {
        for column in columns.clone() {
            let at = row * out.width as usize + column;
            let (row, column) = (row - rows.start, column - columns.start);
            let coverage = match ink {
                Ink::Stroke(_) => tone.at(covered((&mask, down), (row, column), &SPREAD)),
                Ink::Fill => covered((&mask, down), (row, column), &[0.25; 2]),
                Ink::Text => tone.at(covered((&mask, down), (row, column), &[0.25; 2])),
            };
            if coverage > 0.0 {
                raster::over(&mut out.pixels[at], color.map(|value| value * coverage));
            }
        }
    }
    Some(())
}

/// Where a baseline at `exact` device pixels is drawn: on a whole row, or with `free` at the
/// nearest quarter of one, as the glyphs stand across.
#[cfg(not(target_family = "wasm"))]
fn row(exact: f32, free: bool) -> f32 {
    let steps = if free { 4.0 } else { 1.0 };
    (exact * steps).round() / steps
}

/// Draw the glyphs of a line in one color, those of [`Ink::Text`] exactly at their places and
/// all others at the quarters of a pixel. Returns `false`, and draws nothing, when the
/// outlines of a glyph are not known.
#[cfg(not(target_family = "wasm"))]
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint(
    line: &ShapedLine,
    fonts: &[(FontId, Font)],
    forms: Option<&[Form]>,
    (ink, hinting, free): (Ink, Hinting, bool),
    origin: Point<Pixels>,
    color: u32,
    window: &mut Window,
    cx: &App,
) -> bool {
    let device = window.scale_factor();
    let start = f32::from(origin.x) * device;
    let exact = (f32::from(origin.y) + f32::from(line.ascent)) * device;
    let baseline = row(exact, free);
    let Some(placed) = Placed::new(
        line,
        fonts,
        forms,
        (start, baseline),
        (device, ink == Ink::Text, hinting),
        cx,
    ) else {
        return false;
    };
    let key = format!("outline:{ink:?}|{color:08x}|{}", placed.key);
    raster::paint_cached(key, Default::default(), window, || placed.draw(ink, color)).is_some()
}

/// The strokes of the glyphs of a line in one color, at `scale` pixels per unit of its font
/// size and of the width of `pen`, the line's baseline starting at `at`. `None` when the
/// outlines of a glyph are not known.
#[cfg(not(target_family = "wasm"))]
pub(crate) fn stroked(
    (line, fonts): (&ShapedLine, &[(FontId, Font)]),
    pen: Line,
    at: (f32, f32),
    (color, scale): (u32, f32),
    cx: &App,
) -> Option<Raster> {
    Placed::new(line, fonts, None, at, (scale, false, Hinting::None), cx)?
        .draw(Ink::Stroke(pen), color)
}

/// The browser gives no outlines.
#[cfg(target_family = "wasm")]
pub(crate) fn stroked(
    _: (&ShapedLine, &[(FontId, Font)]),
    _: Line,
    _: (f32, f32),
    _: (u32, f32),
    _: &App,
) -> Option<Raster> {
    None
}

/// How much of a line along an outline each quarter of a pixel gives to a pixel, from the
/// pixel's middle outwards. Fitted to Chrome on macOS together with the curves of
/// [`Tone::of_line`].
const SPREAD: [f32; 5] = [0.185, 0.144, 0.099, 0.064, 0.008];

/// Samples of an outline in a pixel. Chrome takes four lines of a pixel, each at its middle:
/// a level edge moved down darkens the pixel in four steps.
const ACROSS: usize = 16;
const DOWN: usize = 4;

/// What is covered of a pixel, each quarter of it from its middle outwards counting for its
/// share.
fn covered(
    (mask, down): (&resvg::tiny_skia::Pixmap, usize),
    (row, column): (usize, usize),
    shares: &[f32],
) -> f32 {
    let quarter = ACROSS / 4;
    let width = mask.width() as usize;
    let middle = column * ACROSS + ACROSS / 2;
    let mut sum = 0.0;
    for row in row * down..(row + 1) * down {
        let line = &mask.pixels()[row * width..(row + 1) * width];
        let inked = |from: usize, to: usize| {
            line.get(from.min(width)..to.min(width)).map_or(0, |part| {
                part.iter().filter(|pixel| pixel.alpha() > 0).count()
            })
        };
        for (step, share) in shares.iter().enumerate() {
            let near = step * quarter;
            let count = inked(middle + near, middle + near + quarter)
                + inked(
                    middle.saturating_sub(near + quarter),
                    middle.saturating_sub(near),
                );
            sum += share * count as f32;
        }
    }
    (sum / (quarter * down) as f32).clamp(0.0, 1.0)
}

fn clamp_span(from: f32, to: f32, start: i32, length: i32) -> std::ops::Range<usize> {
    let from = (from.floor() as i32 - start).clamp(0, length);
    let to = (to.ceil() as i32 - start).clamp(from, length);
    from as usize..to as usize
}

/// The browser gives no outlines.
#[cfg(target_family = "wasm")]
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint(
    _: &ShapedLine,
    _: &[(FontId, Font)],
    _: Option<&[Form]>,
    _: (Ink, Hinting, bool),
    _: Point<Pixels>,
    _: u32,
    _: &mut Window,
    _: &App,
) -> bool {
    false
}

/// Samples of the coverage in each direction of a device pixel.
const FINE: i32 = 4;

/// Draw the glyphs of a line in another form from the coverage of the plain ones.
pub(crate) fn paint_coverage(
    line: &ShapedLine,
    form: Form,
    origin: Point<Pixels>,
    color: u32,
    window: &mut Window,
    cx: &App,
) -> bool {
    let device = window.scale_factor();
    // The glyphs keep the places they have in the line, and only their own shape changes.
    let mut runs = line.runs.clone();
    for run in &mut runs {
        let mut glyphs = std::mem::take(&mut run.glyphs).into_vec();
        for glyph in &mut glyphs {
            glyph.position.x /= form.scale_x;
        }
        run.glyphs = gpui::ShapedGlyphs::from_vec(glyphs);
    }
    let mut source = line.clone();
    *source = Arc::new(gpui::LineLayout {
        font_size: line.font_size,
        width: line.width,
        ascent: line.ascent,
        descent: line.descent,
        runs,
        len: line.len,
    });
    let key = format!(
        "form:{form:?}|{color:08x}|{:?}*{device}|{origin:?}|{}|{:?}",
        line.font_size,
        line.text,
        line.runs
            .iter()
            .map(|run| (run.font_id, run.glyphs.len()))
            .collect::<Vec<_>>()
    );
    raster::paint_cached(key, Default::default(), window, || {
        let fine = device * FINE as f32;
        let (mask, left, top) = crate::text_shadow::coverage(&source, fine, cx)?;
        let (width, height) = (mask.width() as i32, mask.height() as i32);
        if width == 0 || height == 0 {
            return Raster::new(
                Bounds {
                    origin,
                    size: size(px(1.0), px(1.0)),
                },
                device,
            );
        }
        let ascent = f32::from(line.ascent) * fine;
        let half = (form.embolden * fine / 2.0).round() as i32;
        let shift = |y: f32| (ascent - y) * form.skew_x;
        let (over, under) = (shift(top as f32), shift((top + height) as f32));
        let from = left as f32 * form.scale_x + over.min(under) - half as f32;
        let to = (left + width) as f32 * form.scale_x + over.max(under) + half as f32;
        let area = Bounds {
            origin: point(
                origin.x + px(from / fine),
                origin.y + px((top - half) as f32 / fine),
            ),
            size: size(
                px((to - from) / fine),
                px((height + 2 * half) as f32 / fine),
            ),
        };
        let mut out = Raster::new(area, device)?;
        let (ink, tone) = (raster::color_pixel(color), Tone::of_color(color));
        let sample = |x: i32, y: i32| {
            if (0..width).contains(&x) && (0..height).contains(&y) {
                f32::from(mask.get_pixel(x as u32, y as u32).0[0]) / 255.0
            } else {
                0.0
            }
        };
        let start = (f32::from(origin.x) * fine, f32::from(origin.y) * fine);
        for row in 0..out.height {
            for column in 0..out.width {
                let mut sum = 0.0;
                for at in 0..FINE * FINE {
                    let x = ((out.left + column) * FINE + at % FINE) as f32 + 0.5 - start.0;
                    let y = ((out.top + row) * FINE + at / FINE) as f32 + 0.5 - start.1;
                    let mut most = 0.0f32;
                    for dy in -half..=half {
                        for dx in -half..=half {
                            if dx * dx + dy * dy > half * half {
                                continue;
                            }
                            let y = y + dy as f32;
                            let x = (x + dx as f32 - shift(y)) / form.scale_x;
                            most =
                                most.max(sample(x.floor() as i32 - left, y.floor() as i32 - top));
                        }
                    }
                    sum += most;
                }
                let coverage = tone.at(sum / (FINE * FINE) as f32);
                out.pixels[(row * out.width + column) as usize] = ink.map(|part| part * coverage);
            }
        }
        Some(out)
    })
    .is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(not(target_family = "wasm"))]
    fn a_free_baseline_stands_at_a_quarter_of_a_row() {
        // GTK 4.24 without hinted metrics: 8 + 17.4375 points at one and at two pixels each.
        assert_eq!(row(25.4375, true), 25.5);
        assert_eq!(row(50.875, true), 51.0);
        assert_eq!(row(25.4375, false), 25.0);
    }

    /// A page's variable font at 700 is bold: it was made bolder once more in the browser viewer.
    #[test]
    fn a_face_prepared_for_its_text_is_not_made_bold_again() {
        let fonts = [
            (FontId(1), gpui::font("dui-page-font-0011223344556677")),
            (FontId(2), gpui::font("Droid Sans Fallback")),
        ];
        assert!(is_prepared(FontId(1), &fonts));
        assert!(!is_prepared(FontId(2), &fonts));
        assert!(!is_prepared(FontId(3), &fonts));
    }

    #[test]
    fn a_made_up_bold_face_is_as_bold_as_in_chrome() {
        // Skia: 1/24 of the size at 9 pixels and below, 1/32 at 36 pixels and above.
        assert_eq!(extra(9.0), 0.375);
        assert_eq!(extra(36.0), 1.125);
        assert!((extra(22.5) - 22.5 * 7.0 / 192.0).abs() < 1e-5);
    }
}
