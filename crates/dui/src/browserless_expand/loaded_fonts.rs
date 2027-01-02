//! Owns naming the fonts of the built stylesheets that a live page loaded. A development server
//! builds them when it is asked for the page, which can be after the sources were analysed.

mod archive;
mod inline;

use super::{
    hashing::sha256_hex,
    probe_context::ProbeContext,
    runtime_stylesheets::sheet_path,
    sheet_media::{FontSheetApplicability, font_sheet_applicability, preferred_color_scheme},
};
use dui_core::source_model::{DocumentStyle, FontFace, FontSource, SourceModel};
use dui_lang_typescript::{SheetFonts, fonts_of_loaded_sheets, source_workspace};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
    time::SystemTime,
};

/// The size and the time of the last change of a file.
type Stamp = Option<(u64, SystemTime)>;

/// The last fonts that were read, for the next picture with the same stylesheets.
#[derive(Default)]
pub(super) struct KnownFonts(Mutex<Option<Known>>);

struct Known {
    app: PathBuf,
    digests: BTreeSet<String>,
    /// Where the fonts were read or missing. Another font can come to the same place.
    files: Vec<(PathBuf, Stamp)>,
    fonts: SheetFonts,
}

impl KnownFonts {
    fn read(&self, root: &Path, app: &Path, digests: BTreeSet<String>) -> SheetFonts {
        if let Ok(known) = self.0.lock()
            && let Some(known) = &*known
            && known.app == app
            && known.digests == digests
            && known.files.iter().all(|(path, was)| stamp(path) == *was)
        {
            return known.fonts.clone();
        }
        let fonts = fonts_of_loaded_sheets(root, app, &digests);
        // Without a file there is nothing that could show a later change.
        if !fonts.files.is_empty()
            && let Ok(mut known) = self.0.lock()
        {
            *known = Some(Known {
                app: app.to_owned(),
                digests,
                files: files_of(&fonts, root),
                fonts: fonts.clone(),
            });
        }
        fonts
    }
}

fn stamp(path: &Path) -> Stamp {
    let metadata = fs::metadata(path).ok()?;
    Some((metadata.len(), metadata.modified().ok()?))
}

fn files_of(fonts: &SheetFonts, root: &Path) -> Vec<(PathBuf, Stamp)> {
    let sources = fonts.faces.iter().flat_map(|face| &face.sources);
    let places = sources.filter_map(|source| match source {
        FontSource::Asset { path, .. } => Some(path),
        FontSource::Local { .. } | FontSource::External { .. } | FontSource::Unavailable { .. } => {
            None
        }
    });
    let paths: BTreeSet<&String> = places
        .chain(fonts.files.iter().map(|file| &file.path))
        .collect();
    let read = paths.into_iter().map(|path| root.join(path));
    let read = read.map(|path| (path.clone(), stamp(&path)));
    // One of these can have come since the look for it.
    let missing = fonts.missing.iter().map(|path| (root.join(path), None));
    read.chain(missing).collect()
}

/// The font files of the project that `faces` name, with their digests.
fn font_files(faces: &[FontFace]) -> impl Iterator<Item = (String, String)> {
    let sources = faces.iter().flat_map(|face| &face.sources);
    sources.filter_map(|source| match source {
        FontSource::Asset { path, sha256, .. } => Some((path.clone(), sha256.clone())),
        FontSource::Local { .. } | FontSource::External { .. } | FontSource::Unavailable { .. } => {
            None
        }
    })
}

/// The font files that a page with the executed `model` is drawn in.
pub(super) fn drawn_fonts(model: &SourceModel) -> BTreeSet<(String, String)> {
    let faces = model.document_style.iter();
    faces
        .flat_map(|style| font_files(&style.font_faces))
        .collect()
}

/// Whether the project has another font by now for a page that was drawn in the fonts `drawn`. The
/// page itself does not ask the server for the fonts of its stylesheets.
pub(super) fn has_other_fonts(
    model: &SourceModel,
    execution: &Value,
    context: &ProbeContext,
    drawn: &BTreeSet<(String, String)>,
) -> bool {
    new_fonts(model, execution, context)
        .is_some_and(|(_, fonts)| font_files(&fonts.faces).any(|font| !drawn.contains(&font)))
}

/// Adds the fonts of the stylesheets that the page loaded and that `model` does not know yet. Gives
/// the places where the project has no such font by now.
pub(super) fn bind(
    model: &mut SourceModel,
    execution: &Value,
    context: &ProbeContext,
) -> Vec<PathBuf> {
    let Some((root, fonts)) = new_fonts(model, execution, context) else {
        return Vec::new();
    };
    let missing = fonts.missing.iter().map(|path| root.join(path)).collect();
    add(model, fonts, execution, context);
    missing
}

/// The fonts of the stylesheets that the page loaded and that `model` does not know, and the folder
/// that their paths start at.
fn new_fonts(
    model: &SourceModel,
    execution: &Value,
    context: &ProbeContext,
) -> Option<(PathBuf, SheetFonts)> {
    let mut digests = loaded_font_sheets(execution);
    digests.retain(|digest| !is_known(model, digest));
    let inline = inline::declared(model, execution, context.width, context.height);
    if digests.is_empty() && inline.is_empty() {
        return None;
    }
    let app = &context.app_root;
    let root = source_workspace(app).unwrap_or_else(|| app.to_owned());
    let mut fonts = if digests.is_empty() {
        SheetFonts::default()
    } else if let Some(known) = &context.known_stylesheets {
        known.fonts.read(&root, app, digests)
    } else {
        fonts_of_loaded_sheets(&root, app, &digests)
    };
    if !inline.is_empty() {
        let public = dui_lang_typescript::fonts_in_public(&root, app, inline);
        fonts.missing.extend(public.missing);
        fonts.faces.extend(public.faces);
    }
    let existing = model
        .document_style
        .as_ref()
        .map_or(&[][..], |doc| doc.font_faces.as_slice());
    let replaced = fonts.files.iter().map(|file| &file.path).collect();
    archive::fit_in_archive(existing, &mut fonts.faces, &replaced);
    Some((root, fonts))
}

/// Whether the page can have fonts that only its stylesheets name.
pub(super) fn has_font_sheets(execution: &Value) -> bool {
    !loaded_font_sheets(execution).is_empty() || inline::sheets(execution).next().is_some()
}

/// The digests of the linked stylesheets with font rules, as the server gave them.
fn loaded_font_sheets(execution: &Value) -> BTreeSet<String> {
    let sheets = execution["stylesheets"].as_array().into_iter().flatten();
    sheets
        .filter(|sheet| sheet["kind"] == "link" && sheet["runtimeModified"] != true)
        .filter_map(|sheet| sheet["cssText"].as_str())
        .filter(|css| css.to_ascii_lowercase().contains("@font-face"))
        .map(|css| sha256_hex(css.as_bytes()))
        .collect()
}

/// Whether `model` has the font faces of the stylesheet, from it or from the parts it is made of.
fn is_known(model: &SourceModel, digest: &str) -> bool {
    let Some(document) = &model.document_style else {
        return false;
    };
    let is_part = |path: &str| {
        let mut proofs = document.stylesheet_containers.iter();
        proofs.any(|proof| proof.artifact_sha256 == digest && proof.stylesheet == path)
    };
    let is_file = |path: &str| {
        let mut files = model.files.iter();
        files.any(|file| file.path == path && file.sha256 == digest)
    };
    let mut sheets = document
        .font_faces
        .iter()
        .filter_map(|face| face.stylesheet.as_deref());
    sheets.any(|path| is_part(path) || is_file(path))
}

/// Assign one order to loaded faces. The last applicable occurrence of a linked sheet wins.
/// An inline sheet has its own position even if it repeats the same text.
fn order_as_loaded(faces: &mut [FontFace], execution: &Value, context: &ProbeContext) {
    let scheme = preferred_color_scheme(execution);
    let mut links = BTreeMap::new();
    let mut styles = BTreeMap::new();
    let sheets = execution["stylesheets"].as_array().into_iter().flatten();
    for (index, sheet) in sheets.enumerate() {
        if sheet["kind"] == "style" {
            styles.insert(sheet_path(index, "style"), index);
        } else if sheet["kind"] == "link"
            && sheet["runtimeModified"] != true
            && let Some(css) = sheet["cssText"].as_str()
            && font_sheet_applicability(
                sheet,
                f64::from(context.width),
                Some(f64::from(context.height)),
                scheme,
            ) == FontSheetApplicability::Applies
        {
            links.insert(sha256_hex(css.as_bytes()), index);
        }
    }
    let position = |face: &FontFace| {
        face.stylesheet
            .as_ref()
            .and_then(|name| styles.get(name))
            .or_else(|| {
                face.stylesheet_sha256
                    .as_ref()
                    .and_then(|hash| links.get(hash))
            })
            .copied()
    };
    faces.sort_by_key(|face| match position(face) {
        Some(index) => (Some(index), face.location.start),
        None => (None, face.order.unwrap_or_default()),
    });
    for (index, face) in faces.iter_mut().enumerate() {
        face.order = u32::try_from(index).ok();
    }
}

/// A stylesheet that was built again has the place of the one the model knows.
fn add(model: &mut SourceModel, fonts: SheetFonts, execution: &Value, context: &ProbeContext) {
    if fonts.faces.is_empty() {
        return;
    }
    let paths: BTreeSet<&String> = fonts.files.iter().map(|file| &file.path).collect();
    model.files.retain(|file| !paths.contains(&file.path));
    let document = model
        .document_style
        .get_or_insert_with(DocumentStyle::default);
    let faces = &mut document.font_faces;
    faces.retain(|face| archive::keeps(face, &paths));
    // Of two faces that say the same, the one that comes later counts.
    let first = faces.iter().filter_map(|face| face.order).max();
    let first = first.map_or(0, |order| order.saturating_add(1));
    faces.extend(fonts.faces.into_iter().map(|mut face| {
        face.order = face.order.map(|order| order.saturating_add(first));
        face
    }));
    order_as_loaded(faces, execution, context);
    faces.sort_by(|a, b| a.id.cmp(&b.id));
    model.files.extend(fonts.files);
    model.files.sort_by(|a, b| a.path.cmp(&b.path));
}
