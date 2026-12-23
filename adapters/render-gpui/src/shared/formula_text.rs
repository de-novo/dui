//! What the font and the ink of a token say for setting formulas (MathML Core §5).

use super::{text_font, text_runs::styled_runs};
use crate::font_files::FormulaFace;
use dui_layout::{
    TextStyle,
    math_font::{MathConstants, MathInk},
};
use gpui::{Font, SharedString, WindowTextSystem, px};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

/// The formula tables of a font: those of a face of the page, or of an installed font, read
/// once.
fn face(font: &Font) -> Option<Rc<FormulaFace>> {
    thread_local! {
        static KNOWN: RefCell<BTreeMap<String, Option<Rc<FormulaFace>>>> =
            const { RefCell::new(BTreeMap::new()) };
    }
    if let Some(face) = crate::page_fonts::formula_face(&font.family) {
        return Some(face);
    }
    let key = text_font::face_key(font);
    if let Some(known) = KNOWN.with(|known| known.borrow().get(&key).cloned()) {
        return known;
    }
    let face = text_font::with_face_data(font, FormulaFace::read).map(Rc::new);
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
