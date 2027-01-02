//! What the font and the ink of a token say for setting formulas (MathML Core §5), and the
//! lines of signs that are drawn in another form than their text.

use super::{glyph_baseline, text_font, text_runs::styled_runs};
use crate::font_files::FormulaFace;
use dui_layout::{
    TextLineFragment, TextStyle,
    math_font::{MathConstants, MathInk},
    math_sign::{Sign, SignAxis, SignGlyph},
};
use gpui::{
    Font, FontId, GlyphId, LineLayout, Pixels, ShapedGlyph, ShapedGlyphs, ShapedRun, SharedString,
    WindowTextSystem, point, px,
};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc, sync::Arc};

/// Read the page, bundled or installed face selected for the formula once.
fn face(font: &Font) -> Option<Rc<FormulaFace>> {
    type FaceCache = BTreeMap<(bool, String), Option<Rc<FormulaFace>>>;
    thread_local! {
        static KNOWN: RefCell<FaceCache> = const { RefCell::new(BTreeMap::new()) };
    }
    if let Some(face) = crate::page_fonts::formula_face(&font.family) {
        return Some(face);
    }
    let bundled =
        crate::installed_fonts::web_fonts() && font.family == super::font_families::platform_sans();
    let key = (bundled, text_font::face_key(font));
    if let Some(known) = KNOWN.with(|known| known.borrow().get(&key).cloned()) {
        return known;
    }
    let face = if bundled {
        let italic = font.style != gpui::FontStyle::Normal;
        let (index, _) = text_font::bundled_face(font.weight.0, italic);
        FormulaFace::read(crate::web_faces()[index], 0)
    } else {
        text_font::with_face_data(font, FormulaFace::read)
    }
    .map(Rc::new);
    KNOWN.with(|known| known.borrow_mut().insert(key, face.clone()));
    face
}

/// The constants of the first available font of a style.
pub(super) fn constants(
    system: &WindowTextSystem,
    style: &TextStyle,
    web: bool,
) -> Option<MathConstants> {
    let run = styled_runs(system, "x", style, web).into_iter().next()?;
    let size = style.font.size.max(0.0);
    let x_height = text_font::x_height(system, system.resolve_font(&run.font), size, web);
    face(&run.font)?.constants(size, x_height.unwrap_or(0.0))
}

/// The ink of a text set on one line. `None` without the outlines of its font.
pub(super) fn ink(
    system: &WindowTextSystem,
    text: &str,
    style: &TextStyle,
    web: bool,
) -> Option<MathInk> {
    let fonts = crate::text_shadow::installed_fonts()?;
    let size = style.font.size.max(0.0);
    let runs = styled_runs(system, text, style, web);
    let line = system.shape_line(
        SharedString::from(text.to_owned()),
        px(size as f32),
        &runs,
        None,
    );
    let (mut top, mut bottom) = (f64::NEG_INFINITY, f64::INFINITY);
    for run in &line.runs {
        let em = f64::from(fonts.font_metrics(run.font_id).units_per_em.max(1));
        for glyph in &run.glyphs {
            let bounds = fonts.typographic_bounds(run.font_id, glyph.id).ok()?;
            if bounds.size.height <= 0.0 {
                continue;
            }
            let low = f64::from(bounds.origin.y) * size / em;
            bottom = bottom.min(low);
            top = top.max(low + f64::from(bounds.size.height) * size / em);
        }
    }
    let inked = top >= bottom;
    Some(MathInk {
        ascent: if inked { top } else { 0.0 },
        descent: if inked { -bottom } else { 0.0 },
    })
}

/// The forms the first available font of a style has for a character, mirrored in a text that
/// runs right to left.
pub(super) fn sign(
    system: &WindowTextSystem,
    (ch, right_to_left): (char, bool),
    style: &TextStyle,
    axis: SignAxis,
    web: bool,
) -> Option<Sign> {
    let paired = || unicode_bidi_mirroring::get_mirrored(ch);
    let ch = right_to_left.then(paired).flatten().unwrap_or(ch);
    let font = styled_runs(system, "x", style, web)
        .into_iter()
        .next()?
        .font;
    let id = system.resolve_font(&font);
    let glyph = crate::text_shadow::installed_fonts()?.glyph_for_char(id, ch)?;
    let glyph = u16::try_from(glyph.0).ok().filter(|glyph| *glyph != 0)?;
    let size = style.font.size.max(0.0);
    let ink = |glyph: u16| glyph_ink(id, GlyphId(u32::from(glyph)), size);
    face(&font)?.sign(glyph, axis, size, &ink)
}

/// The advance of a glyph and the edges of its ink in px.
fn glyph_ink(font: FontId, glyph: GlyphId, size: f64) -> Option<SignGlyph> {
    let fonts = crate::text_shadow::installed_fonts()?;
    let part = size / f64::from(fonts.font_metrics(font).units_per_em.max(1));
    let px = |units: f32| f64::from(units) * part;
    let bounds = fonts.typographic_bounds(font, glyph).ok()?;
    let (left, bottom) = (px(bounds.origin.x), px(bounds.origin.y));
    Some(SignGlyph {
        id: glyph.0,
        advance: px(fonts.advance(font, glyph).ok()?.width),
        left,
        right: left + px(bounds.size.width),
        ascent: bottom + px(bounds.size.height),
        descent: -bottom,
        italic: 0.0,
    })
}

/// A line with the same measures and these runs.
fn with_runs(line: &LineLayout, runs: Vec<ShapedRun>, width: Pixels) -> LineLayout {
    LineLayout {
        font_size: line.font_size,
        width,
        ascent: line.ascent,
        descent: line.descent,
        runs,
        len: line.len,
    }
}

/// Puts the glyphs the layout chose for a sign in the place of those of its text.
pub(super) fn apply(line: &mut Arc<LineLayout>, fragment: &TextLineFragment) {
    let Some(run) = line.runs.first().filter(|_| !fragment.glyphs.is_empty()) else {
        return;
    };
    let glyphs = fragment.glyphs.iter().map(|glyph| ShapedGlyph {
        id: GlyphId(glyph.id),
        position: point(px(glyph.x as f32), px(glyph.y as f32)),
        index: 0,
        is_emoji: false,
    });
    let run = ShapedRun {
        font_id: run.font_id,
        glyphs: ShapedGlyphs::from_vec(glyphs.collect()),
    };
    *line = Arc::new(with_runs(line, vec![run], px(fragment.width as f32)));
}

/// The glyphs of a sign, each on the device row it falls on by itself, for a baseline at
/// `exact` that is painted at `painted`: a sign put together from pieces has them at places of
/// their own, so that they are not moved with the baseline.
pub(super) fn on_rows(line: &LineLayout, (exact, painted): (f32, f32), device: f32) -> LineLayout {
    let placed = |glyph: &ShapedGlyph| {
        let row = glyph_baseline::on_device_row(exact + f32::from(glyph.position.y), device);
        ShapedGlyph {
            position: point(glyph.position.x, px(row - painted)),
            ..glyph.clone()
        }
    };
    let runs = line.runs.iter().map(|run| ShapedRun {
        font_id: run.font_id,
        glyphs: ShapedGlyphs::from_vec(run.glyphs.iter().map(placed).collect()),
    });
    with_runs(line, runs.collect(), line.width)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_piece_of_a_sign_goes_to_the_row_it_falls_on() {
        let glyph = |y: f32| ShapedGlyph {
            id: GlyphId(1),
            position: point(px(3.0), px(y)),
            index: 0,
            is_emoji: false,
        };
        let line = LineLayout {
            font_size: px(20.0),
            width: px(10.0),
            ascent: px(16.0),
            descent: px(4.0),
            runs: vec![ShapedRun {
                font_id: FontId(0),
                glyphs: ShapedGlyphs::from_vec(vec![glyph(0.0), glyph(-10.0), glyph(-10.3)]),
            }],
            len: 1,
        };
        // The baseline is painted 0.4px higher than it is, but the last piece only 0.1px.
        let placed = on_rows(&line, (30.4, 30.0), 1.0);
        let glyphs = placed.runs[0].glyphs.iter();
        let places: Vec<f32> = glyphs.map(|glyph| f32::from(glyph.position.y)).collect();
        assert_eq!(places, [0.0, -10.0, -10.0]);
        let placed = on_rows(&line, (30.7, 31.0), 1.0);
        assert_eq!(f32::from(placed.runs[0].glyphs[2].position.y), -11.0);
        assert_eq!(f32::from(placed.runs[0].glyphs[2].position.x), 3.0);
    }
}
