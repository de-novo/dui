//! A page's own font file, made into a face GPUI can load (CSS Fonts 4 §4.3 `src`).
//!
//! The archive holds the bytes as the page served them: WOFF2, WOFF, TrueType, OpenType or a
//! collection. GPUI loads plain OpenType faces only, and it applies none of the descriptors of
//! an `@font-face` rule. So each face is unwrapped and the descriptors that change the face
//! itself are written into it: its size and vertical metrics, its colour palette and its
//! variation instance. Layout and painting then read every number from the same face.
//! Each prepared face also gets a family name of its own, so that it never meets an installed
//! font or a face of another page.

mod character_map;
mod container;
mod formulas;
mod metrics;
mod naming;
mod outlines;
mod pair_spacing;
mod palette;
mod pixel_fit;
pub(crate) mod sfnt;
mod tracking;
mod web_tables;

pub(crate) use formulas::FormulaFace;
pub(crate) use metrics::Metrics;
pub(crate) use outlines::Shape;
pub(crate) use palette::{BasePalette, Palette};
pub use pixel_fit::without_pixel_fit;
use sha2::{Digest, Sha256};

/// What the face's `@font-face` rule changes in the face itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct FaceChanges {
    pub metrics: Metrics,
    /// Variation axis values (tag, value) the face is instanced at; empty keeps the font as
    /// it is.
    pub axes: Vec<([u8; 4], f32)>,
    /// The colour palette of a colour font.
    pub palette: Palette,
    /// The slant and outset of synthetic italic and bold.
    pub shape: Shape,
    /// The text size whose `trak` spacing the advances get, for a font of Apple.
    pub tracked_at: Option<f64>,
}

/// A face ready for GPUI: its file and the family name it answers to.
#[derive(Clone, Debug)]
pub(crate) struct PreparedFace {
    pub family: String,
    pub bytes: Vec<u8>,
}

/// Where a face's file comes from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Origin {
    /// Downloaded by the page: a browser reads only the tables of a web font.
    Download,
    /// An installed font a `local()` source names, which a browser reads as it is.
    Installed,
}

/// The tables GPUI needs before it draws a single glyph of a face.
const REQUIRED: [&[u8; 4]; 5] = [b"cmap", b"head", b"hhea", b"hmtx", b"maxp"];

/// The first face of `file` as a font file of its own: unwrapped from WOFF or WOFF2, taken
/// out of a collection, without the tables a browser does not read of a download, and checked for the tables every reader needs. The error names why
/// the face cannot be used; the page's text then falls back as it would in a browser that
/// cannot load the face.
pub(crate) fn decode(file: &[u8], origin: Origin) -> Result<Vec<u8>, String> {
    let sfnt = container::unwrap(file)?;
    let mut tables = sfnt::Tables::read(&sfnt, 0)?;
    match origin {
        Origin::Download => web_tables::keep(&mut tables),
        Origin::Installed => {}
    }
    if let Some(missing) = REQUIRED.iter().find(|tag| tables.get(tag).is_none()) {
        return Err(format!("the font has no {} table", sfnt::tag_name(missing)));
    }
    let outlined = [b"glyf", b"CFF ", b"CFF2"]
        .iter()
        .any(|tag| tables.get(tag).is_some());
    if !outlined {
        return Err("the font has no glyph outlines (glyf, CFF or CFF2)".to_owned());
    }
    ttf_parser::Face::parse(&sfnt, 0)
        .map_err(|error| format!("the font does not parse: {error}"))?;
    Ok(tables.write())
}

/// Write `changes` into a face that [`decode`] gave, under a family name of its own.
pub(crate) fn prepare(face: &[u8], changes: &FaceChanges) -> Result<PreparedFace, String> {
    let mut tables = sfnt::Tables::read(face, 0)?;
    outlines::apply(face, &mut tables, &changes.axes, changes.shape)?;
    if let Some(size) = changes.tracked_at {
        tracking::apply(&mut tables, size);
    }
    metrics::apply(&mut tables, changes.metrics)?;
    palette::apply(&mut tables, &changes.palette)?;
    character_map::apply(face, &mut tables)?;
    if cfg!(target_family = "wasm") {
        pixel_fit::leave_out(face, &mut tables)?;
    }
    let family = family_name(face, changes);
    tables.tables.insert(*b"name", naming::table(&family));
    Ok(PreparedFace {
        family,
        bytes: tables.write(),
    })
}

/// A variable font as one face for each hundred of its weight axis, all of the font's own
/// family, or `None` for a font without that axis. GPUI finds a font by its family and weight
/// and draws a variable one only at its default instance. `file` is a plain OpenType file.
pub fn weight_faces(file: &[u8]) -> Result<Option<Vec<Vec<u8>>>, String> {
    let face = ttf_parser::Face::parse(file, 0)
        .map_err(|error| format!("the font does not parse: {error}"))?;
    let Some(axis) = face
        .variation_axes()
        .into_iter()
        .find(|axis| axis.tag == ttf_parser::Tag::from_bytes(b"wght"))
    else {
        return Ok(None);
    };
    let named = |id: u16| {
        let mut names = face.names().into_iter().filter(|name| name.name_id == id);
        names.find_map(|name| name.to_string())
    };
    let family = named(ttf_parser::name_id::TYPOGRAPHIC_FAMILY)
        .or_else(|| named(ttf_parser::name_id::FAMILY))
        .ok_or("the font has no family name")?;
    let slanted = if face.is_italic() { " Italic" } else { "" };
    let weights = (1..=9u16).map(|hundred| f32::from(hundred * 100));
    weights
        .filter(|weight| (axis.min_value..=axis.max_value).contains(weight))
        .map(|weight| {
            let mut tables = sfnt::Tables::read(file, 0)?;
            outlines::apply(file, &mut tables, &[(*b"wght", weight)], Shape::default())?;
            let style = format!("{weight}{slanted}");
            let face = format!("{family}-{style}").replace(' ', "");
            let names = naming::table_of(&family, &style, &face);
            tables.tables.insert(*b"name", names);
            Ok(tables.write())
        })
        .collect::<Result<Vec<_>, String>>()
        .map(Some)
}

/// A name that only this file prepared with these changes has.
fn family_name(face: &[u8], changes: &FaceChanges) -> String {
    let mut hash = Sha256::new();
    hash.update(face);
    hash.update(format!("{changes:?}").as_bytes());
    let digest = hash.finalize();
    let hex: String = digest[..8]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("{PREPARED}{hex}")
}

/// What the name of every prepared file begins with.
const PREPARED: &str = "dui-page-font-";

/// Whether `family` is the name of a prepared file. Its outlines have the weight and the slope of
/// the text already, those of the font or made up, so nothing is to be made up again.
pub(crate) fn is_prepared(family: &str) -> bool {
    family.starts_with(PREPARED)
}

#[cfg(test)]
pub(crate) mod tests;
