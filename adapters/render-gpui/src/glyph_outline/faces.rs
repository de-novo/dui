//! The font file each glyph of a line comes from, and the outlines in it.
//!
//! GPUI does not say which file a shaped glyph comes from. A face the page declares was given
//! to it under a family name of its own ([`crate::page_fonts`]), so its file is known, in the
//! browser too. An installed face is found by its metrics and by the size of the glyphs of the
//! line, which the browser cannot do.
use super::Form;
use crate::glyph_hinting::Hinting;
use gpui::{Font, FontId, PlatformTextSystem};
use resvg::tiny_skia::{Path, PathBuilder};
use ttf_parser::{Face, GlyphId, OutlineBuilder};

use std::collections::HashMap;
#[cfg(not(target_family = "wasm"))]
use usvg::fontdb::ID;

/// Where the file of a face is.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum File {
    /// The place of the face among those prepared for the page.
    Page(usize),
    #[cfg(not(target_family = "wasm"))]
    Installed(ID),
}

#[derive(Clone, Copy)]
pub(super) struct Found {
    file: File,
    pub no_bold: bool,
    pub no_italic: bool,
}

/// Faces fitted to the pixels, by their file.
#[derive(Default)]
pub(super) struct FittedFaces(
    #[cfg(not(target_family = "wasm"))] HashMap<File, Option<crate::glyph_hinting::Fitted>>,
);

/// The face of a font of a line shaped with `fonts`, given glyphs of it that have ink.
pub(super) fn find(
    font: FontId,
    fonts: &[(FontId, Font)],
    glyphs: &[u32],
    system: &dyn PlatformTextSystem,
) -> Option<Found> {
    let named = fonts
        .iter()
        .find(|(id, _)| *id == font)
        .map(|(_, font)| font);
    let page = match named {
        Some(named) => crate::page_fonts::prepared_face(&named.family),
        None => renamed(font, fonts, glyphs, system),
    };
    if let Some(at) = page {
        // A bold or slanted form that the page's faces lack is prepared as a face of its own.
        return Some(Found {
            file: File::Page(at),
            no_bold: false,
            no_italic: false,
        });
    }
    installed(font, named, glyphs, system)
}

/// The page's face behind a font that is none of the line's own. The text system of macOS gives
/// a face one id for each set of font features, and a shaped line the id made last, so the face
/// is one of `fonts` or that of a fallback.
fn renamed(
    font: FontId,
    fonts: &[(FontId, Font)],
    glyphs: &[u32],
    system: &dyn PlatformTextSystem,
) -> Option<usize> {
    thread_local! {
        static RENAMED: std::cell::RefCell<HashMap<FontId, usize>> = Default::default();
    }
    if let Some(at) = RENAMED.with(|known| known.borrow().get(&font).copied()) {
        return Some(at);
    }
    if glyphs.is_empty() {
        return None;
    }
    let at = fonts
        .iter()
        .filter_map(|(_, font)| crate::page_fonts::prepared_face(&font.family))
        .find(|&at| {
            crate::page_fonts::prepared_file(at).is_some_and(|file| {
                Face::parse(&file, 0)
                    .is_ok_and(|face| super::same_face::same(&face, font, glyphs, system))
            })
        })?;
    RENAMED.with(|known| known.borrow_mut().insert(font, at));
    Some(at)
}

#[cfg(not(target_family = "wasm"))]
thread_local! {
    static KNOWN: std::cell::RefCell<HashMap<FontId, Option<Found>>> = Default::default();
}

/// The installed face of a font, given glyphs of it that have ink.
#[cfg(not(target_family = "wasm"))]
fn installed(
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
    let fonts = crate::shared::installed_fonts();
    let of_family = |face: &usvg::fontdb::FaceInfo, family: &str| {
        face.families.iter().any(|(name, _)| name == family)
    };
    let ours = |face: &usvg::fontdb::FaceInfo| {
        named.is_some_and(|font| of_family(face, font.family.as_ref()))
    };
    let matches = |face: &&usvg::fontdb::FaceInfo| {
        fonts
            .with_face_data(face.id, |data, index| {
                Face::parse(data, index)
                    .is_ok_and(|face| super::same_face::same(&face, font, glyphs, system))
            })
            .unwrap_or(false)
    };
    let found = fonts
        .faces()
        .filter(|face| ours(face))
        .find(matches)
        .or_else(|| fonts.faces().filter(|face| !ours(face)).find(matches))
        .map(|face| {
            let family = face.families.first().map(|(name, _)| name.as_str());
            let siblings: Vec<_> = fonts
                .faces()
                .filter(|other| family.is_some_and(|family| of_family(other, family)))
                .collect();
            Found {
                file: File::Installed(face.id),
                no_bold: !siblings.iter().any(|face| face.weight.0 >= 600),
                no_italic: !siblings
                    .iter()
                    .any(|face| face.style != usvg::fontdb::Style::Normal),
            }
        });
    KNOWN.with(|known| known.borrow_mut().insert(font, found));
    found
}

/// The browser has no installed font files.
#[cfg(target_family = "wasm")]
fn installed(_: FontId, _: Option<&Font>, _: &[u32], _: &dyn PlatformTextSystem) -> Option<Found> {
    None
}

/// Reads the file of a face: `read` gets its bytes and the index of the face in them.
fn with_data<T>(file: File, read: impl FnOnce(&[u8], u32) -> Option<T>) -> Option<T> {
    match file {
        File::Page(at) => read(&crate::page_fonts::prepared_file(at)?, 0),
        #[cfg(not(target_family = "wasm"))]
        File::Installed(id) => crate::shared::installed_fonts().with_face_data(id, read)?,
    }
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

impl FittedFaces {
    /// Draws the fitted outline of a glyph: whether it has one, or `None` for a face that is
    /// drawn as it is, because it has no outlines to fit or none are asked for.
    #[cfg(not(target_family = "wasm"))]
    fn draw(
        &mut self,
        (file, hinting): (File, Hinting),
        font_size: f32,
        (data, index): (&[u8], u32),
        glyph: u32,
        pen: &mut Pen,
    ) -> Option<Option<()>> {
        if hinting == Hinting::None {
            return None;
        }
        let face = self
            .0
            .entry(file)
            .or_insert_with(|| crate::glyph_hinting::Fitted::new(data, index, font_size, hinting));
        Some(face.as_ref()?.outline(data, index, glyph, pen))
    }

    /// The browser viewer has nothing that fits outlines.
    #[cfg(target_family = "wasm")]
    fn draw(
        &mut self,
        _: (File, Hinting),
        _: f32,
        _: (&[u8], u32),
        _: u32,
        _: &mut Pen,
    ) -> Option<Option<()>> {
        None
    }
}

/// The outline of one glyph with its origin at `origin`, `None` when it has no ink. `fitted`
/// are the faces fitted for the line so far.
pub(super) fn outline(
    found: Found,
    glyph: u32,
    origin: (f32, f32),
    font_size: f32,
    form: Form,
    (hinting, fitted): (Hinting, &mut FittedFaces),
) -> Option<Path> {
    with_data(found.file, |data, index| {
        let mut pen = Pen {
            path: PathBuilder::new(),
            origin,
            scale: 1.0,
            form,
        };
        if let Some(drawn) = fitted.draw(
            (found.file, hinting),
            font_size,
            (data, index),
            glyph,
            &mut pen,
        ) {
            drawn?;
            return pen.path.finish();
        }
        let face = Face::parse(data, index).ok()?;
        pen.scale = font_size / f32::from(face.units_per_em());
        face.outline_glyph(GlyphId(glyph as u16), &mut pen)?;
        pen.path.finish()
    })
}
