//! The fonts of the text in SVG drawings: the page's own faces (`@font-face`) where the text
//! names one, and the installed ones.
//!
//! Text in a drawing takes its families like any other text of the page (SVG 2 §11.2). The
//! families of a page go by their aliases here too, and [`crate::page_fonts`] chooses the face
//! for the weight, the slope and the character, as it does for the text of boxes. The fonts of
//! the drawing then hold the very file that the text system draws with.

use crate::{
    page_fonts::{self, Choice, Request},
    shared, text_shadow,
};
use dui_core::source_model::{FontVariationAxis, FontVariationAxisOrigin};
use gpui::TextSystem;
use std::{
    cell::RefCell,
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
};
use usvg::{
    Font, FontFamily, FontResolver,
    fontdb::{Database, Family, ID, Query, Source, Style, Weight},
};

#[cfg(target_family = "wasm")]
pub(crate) static SVG_FALLBACK: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();

/// Reuse the viewer's downloaded fallback without embedding another copy in WASM.
#[cfg(target_family = "wasm")]
pub fn set_svg_fallback(bytes: &[u8]) {
    SVG_FALLBACK.get_or_init(|| bytes.to_vec());
}

/// The installed fonts: the bundled ones, then the platform's own, with
/// the generic families named as the box painter's text names them.
fn installed() -> Arc<Database> {
    static FONTS: std::sync::OnceLock<Arc<Database>> = std::sync::OnceLock::new();
    FONTS
        .get_or_init(|| {
            let mut db = Database::new();
            db.load_font_data(damascene_fonts_roboto::ROBOTO_REGULAR.to_vec());
            #[cfg(target_family = "wasm")]
            if let Some(bytes) = SVG_FALLBACK.get() {
                db.load_font_source(Source::Binary(Arc::new(bytes.as_slice())));
            }
            #[cfg(not(target_family = "wasm"))]
            db.load_font_source(Source::Binary(Arc::new(
                &include_bytes!("../fonts/DroidSansFallback.ttf")[..],
            )));
            // The platform's own fonts, which the box painter's text uses too, give
            // the glyphs of scripts the bundled fonts lack.
            #[cfg(not(target_family = "wasm"))]
            db.load_system_fonts();
            // Generic families name the fonts the box painter's text uses for them.
            db.set_serif_family(held_family(&db, "serif"));
            db.set_sans_serif_family(held_family(&db, "sans-serif"));
            db.set_monospace_family(held_family(&db, "monospace"));
            Arc::new(db)
        })
        .clone()
}

/// The font of a generic family, or the bundled one where the machine does not have it: text
/// whose last family is missing would not be drawn at all.
fn held_family(fonts: &Database, generic: &str) -> String {
    let wanted = shared::generic_family(generic);
    let held = fonts
        .faces()
        .any(|face| face.families.iter().any(|(family, _)| *family == wanted));
    if held { wanted } else { "Roboto".to_owned() }
}

thread_local! {
    /// The installed fonts and the page faces that drawings used so far.
    static KNOWN: RefCell<Option<Arc<Database>>> = const { RefCell::new(None) };
}

/// The fonts that a drawing starts with.
pub(crate) fn fonts() -> Arc<Database> {
    KNOWN.with(|known| known.borrow_mut().get_or_insert_with(installed).clone())
}

/// Chooses the fonts of a drawing's text.
pub(crate) fn resolver() -> FontResolver<'static> {
    // The text that each first font was chosen for, whose other families give the characters
    // the font lacks.
    let asked: Arc<Mutex<HashMap<ID, Font>>> = Arc::default();
    let known = asked.clone();
    let (select, fall_back) = (
        FontResolver::default_font_selector(),
        FontResolver::default_fallback_selector(),
    );
    FontResolver {
        select_font: Box::new(move |font, fonts| {
            if !names_page_face(font) {
                return select(font, fonts);
            }
            // The first available font is the first one with a space (CSS Fonts 4 §5.1).
            let id = first_with(font, ' ', &[], fonts).or_else(|| select(font, fonts))?;
            let mut asked = asked.lock().unwrap_or_else(PoisonError::into_inner);
            asked.insert(id, font.clone());
            Some(id)
        }),
        select_fallback: Box::new(move |character, used, fonts| {
            let font = {
                let known = known.lock().unwrap_or_else(PoisonError::into_inner);
                used.first().and_then(|id| known.get(id)).cloned()
            };
            font.and_then(|font| first_with(&font, character, used, fonts))
                .or_else(|| fall_back(character, used, fonts))
        }),
    }
}

fn names_page_face(font: &Font) -> bool {
    font.families()
        .iter()
        .any(|family| matches!(family, FontFamily::Named(name) if page_fonts::is_alias(name)))
}

/// The font of the first family in the list of `font` that has `character`, `used` ones aside.
fn first_with(font: &Font, character: char, used: &[ID], fonts: &mut Arc<Database>) -> Option<ID> {
    font.families().iter().find_map(|family| {
        let id = match family {
            FontFamily::Named(name) if page_fonts::is_alias(name) => {
                page_face(font, name, character, fonts)
            }
            FontFamily::Named(name) => installed_face(font, Family::Name(name), fonts),
            FontFamily::Serif => installed_face(font, Family::Serif, fonts),
            FontFamily::SansSerif => installed_face(font, Family::SansSerif, fonts),
            FontFamily::Cursive => installed_face(font, Family::Cursive, fonts),
            FontFamily::Fantasy => installed_face(font, Family::Fantasy, fonts),
            FontFamily::Monospace => installed_face(font, Family::Monospace, fonts),
        }?;
        (!used.contains(&id) && has(fonts, id, character)).then_some(id)
    })
}

fn has(fonts: &Database, id: ID, character: char) -> bool {
    let glyph = fonts.with_face_data(id, |data, index| {
        let face = ttf_parser::Face::parse(data, index).ok()?;
        face.glyph_index(character)
    });
    glyph.flatten().is_some()
}

fn installed_face(font: &Font, family: Family<'_>, fonts: &Database) -> Option<ID> {
    fonts.query(&Query {
        families: &[family],
        weight: Weight(font.weight()),
        stretch: font.stretch().into(),
        style: font.style().into(),
    })
}

/// The face of the page family `alias` that draws `character`. A family whose files did not
/// load is looked up by its name, as in the text of boxes.
fn page_face(font: &Font, alias: &str, character: char, fonts: &mut Arc<Database>) -> Option<ID> {
    let system = TextSystem::new(text_shadow::installed_fonts()?);
    match page_fonts::choose(&system, alias, &request(font), character) {
        Choice::Face { family, .. } => held(&family, fonts),
        Choice::Installed(name) => installed_face(font, Family::Name(&name), fonts),
        Choice::Absent => None,
    }
}

/// What the text of a drawing asks of a page face.
fn request(font: &Font) -> Request {
    let own = |tag: &[u8; 4]| {
        let axes = font.variations().iter();
        axes.rev()
            .find(|axis| axis.tag == *tag)
            .map(|axis| f64::from(axis.value))
    };
    let axis = |tag: &str, value, origin| FontVariationAxis {
        tag: tag.to_owned(),
        value,
        origin,
    };
    let size = own(b"opsz");
    let stretch =
        own(b"wdth").map(|value| axis("wdth", value, FontVariationAxisOrigin::FontMatching));
    let optical = size.map(|value| axis("opsz", value, FontVariationAxisOrigin::OpticalSizing));
    Request::of(&dui_layout::TextFont {
        size: size.unwrap_or(16.0),
        weight: f64::from(font.weight()),
        italic: Style::from(font.style()) != Style::Normal,
        variation_axes: stretch.into_iter().chain(optical).collect(),
        ..Default::default()
    })
}

/// The prepared face `family` among the fonts of the drawing. It joins the fonts that later
/// drawings start with, so each face is read once.
fn held(family: &str, fonts: &mut Arc<Database>) -> Option<ID> {
    let query = Query {
        families: &[Family::Name(family)],
        ..Query::default()
    };
    if let Some(id) = fonts.query(&query) {
        return Some(id);
    }
    let file = page_fonts::prepared_face(family).and_then(page_fonts::prepared_file)?;
    let source = Source::Binary(Arc::new(file));
    let shared = KNOWN.with(|known| {
        known
            .borrow()
            .as_ref()
            .is_some_and(|known| Arc::ptr_eq(known, fonts))
    });
    let id = Arc::make_mut(fonts)
        .load_font_source(source)
        .first()
        .copied();
    if shared {
        KNOWN.with(|known| *known.borrow_mut() = Some(fonts.clone()));
    }
    id
}

#[cfg(test)]
mod tests;
