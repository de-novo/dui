//! Owns naming the fonts of the built stylesheets that a live page loaded. A development server
//! builds them when it is asked for the page, which can be after the sources were analysed.

use super::{hashing::sha256_hex, runtime_stylesheets::KnownStylesheets};
use dui_core::source_model::{DocumentStyle, FontSource, SourceModel};
use dui_lang_typescript::{SheetFonts, fonts_of_loaded_sheets, source_workspace};
use serde_json::Value;
use std::{
    collections::BTreeSet,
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
        .chain(&fonts.missing)
        .collect();
    paths
        .into_iter()
        .map(|path| root.join(path))
        .map(|path| (path.clone(), stamp(&path)))
        .collect()
}

/// Adds the fonts of the stylesheets that the page loaded and that `model` does not know yet. Gives
/// the places where the project has no such font by now.
pub(super) fn bind(
    model: &mut SourceModel,
    execution: &Value,
    app: &Path,
    known: Option<&KnownStylesheets>,
) -> Vec<PathBuf> {
    let mut digests = loaded_font_sheets(execution);
    digests.retain(|digest| !is_known(model, digest));
    if digests.is_empty() {
        return Vec::new();
    }
    let root = source_workspace(app).unwrap_or_else(|| app.to_owned());
    let fonts = match known {
        Some(known) => known.fonts.read(&root, app, digests),
        None => fonts_of_loaded_sheets(&root, app, &digests),
    };
    let missing = fonts.missing.iter().map(|path| root.join(path)).collect();
    add(model, fonts);
    missing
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

/// A stylesheet that was built again has the place of the one the model knows.
fn add(model: &mut SourceModel, fonts: SheetFonts) {
    if fonts.faces.is_empty() {
        return;
    }
    let paths: BTreeSet<&String> = fonts.files.iter().map(|file| &file.path).collect();
    model.files.retain(|file| !paths.contains(&file.path));
    let document = model
        .document_style
        .get_or_insert_with(DocumentStyle::default);
    let faces = &mut document.font_faces;
    faces.retain(|face| {
        face.stylesheet
            .as_ref()
            .is_none_or(|it| !paths.contains(it))
    });
    // Of two faces that say the same, the one that comes later counts.
    let first = faces.iter().filter_map(|face| face.order).max();
    let first = first.map_or(0, |order| order.saturating_add(1));
    faces.extend(fonts.faces.into_iter().map(|mut face| {
        face.order = face.order.map(|order| order.saturating_add(first));
        face
    }));
    faces.sort_by(|a, b| a.id.cmp(&b.id));
    model.files.extend(fonts.files);
    model.files.sort_by(|a, b| a.path.cmp(&b.path));
}
