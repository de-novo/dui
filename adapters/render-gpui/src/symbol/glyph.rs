//! One glyph of an icon font as an SVG drawing.
//!
//! The drawing is one em square. The glyph is centered in it as Flutter centers an `Icon`:
//! by its advance, and by the ascent and descent of its font at a line height of one em.

use super::{Look, fill};
use dui_core::source_model::SymbolGlyph;
use std::fmt::Write;
use ttf_parser::{Face, OutlineBuilder, Tag};

#[derive(Default)]
struct Path(String);

impl OutlineBuilder for Path {
    fn move_to(&mut self, x: f32, y: f32) {
        let _ = write!(self.0, "M{x} {y}");
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let _ = write!(self.0, "L{x} {y}");
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let _ = write!(self.0, "Q{x1} {y1} {x} {y}");
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let _ = write!(self.0, "C{x1} {y1} {x2} {y2} {x} {y}");
    }

    fn close(&mut self) {
        self.0.push('Z');
    }
}

/// The drawing of a glyph from `file`, or from the first installed family that has it.
pub(super) fn svg(glyph: &SymbolGlyph, file: Option<&[u8]>, look: &Look) -> Result<String, String> {
    if let Some(bytes) = file {
        return drawing(bytes, 0, glyph.character, look);
    }
    glyph
        .families
        .iter()
        .find_map(|family| {
            installed(family, |bytes, index| {
                drawing(bytes, index, glyph.character, look)
            })
        })
        .unwrap_or_else(|| {
            Err(format!(
                "its icon font is not available ({})",
                glyph.families.join(", ")
            ))
        })
}

fn drawing(bytes: &[u8], index: u32, character: char, look: &Look) -> Result<String, String> {
    let mut face = Face::parse(bytes, index).map_err(|error| format!("its font: {error}"))?;
    let axes: Vec<_> = face
        .variation_axes()
        .into_iter()
        .map(|axis| (axis.tag, axis.min_value, axis.max_value))
        .collect();
    if let Some((tag, _)) = look
        .axes
        .iter()
        .find(|(name, _)| !axes.iter().any(|(tag, ..)| tag.to_string() == *name))
        && !axes.is_empty()
    {
        return Err(format!("its font has no {tag} axis"));
    }
    for (tag, min, max) in axes {
        if let Some(value) = look.axis(&tag.to_string()) {
            face.set_variation(Tag(tag.0), value.clamp(min, max));
        }
    }
    let id = face
        .glyph_index(character)
        .filter(|id| id.0 != 0)
        .ok_or_else(|| format!("its font has no glyph U+{:04X}", u32::from(character)))?;
    let mut path = Path::default();
    // A glyph without an outline, such as a space, draws nothing.
    let _ = face.outline_glyph(id, &mut path);
    let em = f32::from(face.units_per_em());
    let advance = face.glyph_hor_advance(id).map_or(em, f32::from);
    let (ascent, descent) = (f32::from(face.ascender()), f32::from(face.descender()));
    let left = (em - advance) / 2.0;
    let baseline = (em - (ascent - descent)) / 2.0 + ascent;
    Ok(format!(
        "<svg xmlns='http://www.w3.org/2000/svg' width='{em}' height='{em}' viewBox='0 0 {em} {em}'>\
         <path {} transform='matrix(1 0 0 -1 {left} {baseline})' d='{}'/></svg>",
        fill(look.ink),
        path.0
    ))
}

#[cfg(not(target_family = "wasm"))]
fn installed<T>(family: &str, read: impl FnOnce(&[u8], u32) -> T) -> Option<T> {
    use usvg::fontdb::{Database, Family, Query};
    static FONTS: std::sync::OnceLock<Database> = std::sync::OnceLock::new();
    let fonts = FONTS.get_or_init(|| {
        let mut fonts = Database::new();
        fonts.load_system_fonts();
        fonts
    });
    let id = fonts.query(&Query {
        families: &[Family::Name(family)],
        ..Query::default()
    })?;
    fonts.with_face_data(id, read)
}

#[cfg(target_family = "wasm")]
fn installed<T>(_: &str, _: impl FnOnce(&[u8], u32) -> T) -> Option<T> {
    None
}
