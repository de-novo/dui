//! Owns naming the fonts of the stylesheets that a live page loaded. A development server
//! builds them when it is asked for the page, which can be after the sources were analysed.

use super::{hashing::sha256_hex, runtime_stylesheets::KnownStylesheets};
use dui_core::source_model::{DocumentStyle, FontSource, SourceModel};
use dui_lang_typescript::{LoadedSheet, SheetFonts, fonts_of_loaded_sheets, source_workspace};
use serde_json::Value;
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
    time::SystemTime,
};
use url::Url;

/// The size and the time of the last change of a file.
type Stamp = Option<(u64, SystemTime)>;

/// The last fonts that were read, for the next picture with the same stylesheets.
#[derive(Default)]
pub(super) struct KnownFonts(Mutex<Option<Known>>);

struct Known {
    app: PathBuf,
    sheets: Vec<LoadedSheet>,
    /// Where the fonts were read or missing. Another font can come to the same place.
    files: Vec<(PathBuf, Stamp)>,
    fonts: SheetFonts,
}

impl KnownFonts {
    fn read(&self, root: &Path, app: &Path, sheets: Vec<LoadedSheet>) -> SheetFonts {
        if let Ok(known) = self.0.lock()
            && let Some(known) = &*known
            && known.app == app
            && known.sheets == sheets
            && known.files.iter().all(|(path, was)| stamp(path) == *was)
        {
            return known.fonts.clone();
        }
        let fonts = fonts_of_loaded_sheets(root, app, &sheets);
        // Without a file there is nothing that could show a later change.
        if !fonts.files.is_empty()
            && let Ok(mut known) = self.0.lock()
        {
            *known = Some(Known {
                app: app.to_owned(),
                sheets,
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
    page: &str,
    known: Option<&KnownStylesheets>,
) -> Vec<PathBuf> {
    let mut sheets = loaded_font_sheets(execution, page);
    sheets.retain(|sheet| !is_known(model, &sheet.digest));
    if sheets.is_empty() {
        return Vec::new();
    }
    let root = source_workspace(app).unwrap_or_else(|| app.to_owned());
    let fonts = match known {
        Some(known) => known.fonts.read(&root, app, sheets),
        None => fonts_of_loaded_sheets(&root, app, &sheets),
    };
    let missing = fonts.missing.iter().map(|path| root.join(path)).collect();
    add(model, fonts);
    missing
}

/// The stylesheets with font rules as the server gave them, the linked ones and those that stand in
/// the `page` itself.
fn loaded_font_sheets(execution: &Value, page: &str) -> Vec<LoadedSheet> {
    let page = Url::parse(page).ok();
    let address = |sheet: &Value| {
        if sheet["kind"] == "style" {
            return page.clone();
        }
        let named = ["finalUrl", "resolvedHref", "href"];
        let named = named.iter().find_map(|name| sheet[*name].as_str())?;
        page.as_ref()?.join(named).ok()
    };
    let sheets = execution["stylesheets"].as_array().into_iter().flatten();
    sheets
        .filter(|sheet| sheet["kind"] == "link" || sheet["kind"] == "style")
        .filter(|sheet| sheet["runtimeModified"] != true)
        .filter_map(|sheet| {
            let css = sheet["cssText"].as_str()?;
            css.to_ascii_lowercase()
                .contains("@font-face")
                .then(|| LoadedSheet {
                    digest: sha256_hex(css.as_bytes()),
                    css: css.to_owned(),
                    address: address(sheet).map(String::from).unwrap_or_default(),
                })
        })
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
