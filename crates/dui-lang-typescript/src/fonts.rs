//! Bounded build-stage font resource intake.
//!
//! The default renderer is offline. Remote bytes are resolved only while the source model is
//! extracted, content-hashed, and copied into the same run archive as first-class evidence.

mod document;
mod inclusion;
mod intake;
mod license;
mod served;
mod sheet;
mod source;
mod url;

pub(crate) use document::{
    DocumentResources, OrderedStylesheetLink, attr_value, document_resources, html_location,
};
pub(crate) use inclusion::apply_included_font_face_evidence;
pub(crate) use intake::FontIntake;

use crate::syntax::File;
use dui_built_css::remote;
use dui_core::source_model as m;
use intake::{FontCollector, fetch_sheet};
use served::ServedSheet;
use sheet::{CssSheet, MAX_CSS_BYTES};
use source::FontFiles;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use url::public_https_url;

fn project_sheet_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn evidence_for_stylesheet(
    path: &str,
    resources: &DocumentResources,
    containers: &[dui_built_css::BuiltCssStylesheetContainer],
) -> Option<m::FontFaceScreenEvidence> {
    if let Some(evidence) = resources.stylesheet_evidence.get(path) {
        return Some(evidence.clone());
    }
    let mut matches = Vec::new();
    for proof in containers {
        if project_sheet_path(&proof.stylesheet) != path {
            continue;
        }
        let artifact = project_sheet_path(&proof.artifact);
        if let Some(evidence) = resources.stylesheet_evidence.get(&artifact)
            && !matches.iter().any(|existing| existing == evidence)
        {
            matches.push(evidence.clone());
        }
    }
    match matches.as_slice() {
        [] => None,
        [evidence] => Some(evidence.clone()),
        _ => Some(m::FontFaceScreenEvidence {
            status: m::FontFaceScreenApplicability::Unknown,
            media: None,
            owner_has_event_handler: None,
            reason: Some(
                "proven stylesheet containers have conflicting screen applicability evidence"
                    .to_owned(),
            ),
        }),
    }
}

/// Extract font facts from built/source sheets and the public font stylesheets those facts link to.
pub(crate) fn font_faces(
    project: &Path,
    files: &BTreeMap<String, std::sync::Arc<File>>,
    artifact: &[String],
    resources: &DocumentResources,
    containers: &[dui_built_css::BuiltCssStylesheetContainer],
    diagnostics: &mut Vec<m::Diagnostic>,
) -> FontIntake {
    let Ok(project_root) = project.canonicalize() else {
        return FontIntake {
            faces: vec![],
            extra_files: vec![],
        };
    };
    let mut collector =
        FontCollector::new(project, FontFiles::new(project, project_root, diagnostics));
    for path in project_sheets(files, artifact, resources, containers) {
        let evidence = evidence_for_stylesheet(&path, resources, containers);
        collect_project_sheet(&mut collector, project, files, &path, evidence);
    }
    for url in &resources.external_stylesheets {
        let link = &resources.stylesheet_links[url];
        let Ok(public) = public_https_url(url, None) else {
            let message = format!("{url}: only public HTTPS font stylesheets are materialized");
            collector.files.report(link, message);
            continue;
        };
        if !collector.first_bounded_visit(&public.to_string()) {
            continue;
        }
        match fetch_sheet(public, link.clone()) {
            Ok(sheet) => {
                let evidence = resources.stylesheet_evidence.get(url).cloned();
                collector.collect(&sheet, 0, evidence);
            }
            Err(reason) => collector.files.report(link, format!("{url}: {reason}")),
        }
    }
    collector.finish()
}

/// Adds the font faces of one stylesheet of the project, and of what it imports.
fn collect_project_sheet(
    collector: &mut FontCollector<'_>,
    project: &Path,
    files: &BTreeMap<String, std::sync::Arc<File>>,
    path: &str,
    evidence: Option<m::FontFaceScreenEvidence>,
) {
    if !collector.first_visit(path) {
        return;
    }
    let sheet = if let Some(file) = files.get(path) {
        CssSheet {
            id: path.to_owned(),
            src: file.src.clone(),
            tree: file.tree.clone(),
            fallback_location: None,
            sha256: None,
            base_url: None,
        }
    } else {
        let Some(src) = fs::read_to_string(project.join(path))
            .ok()
            .filter(|src| src.len() as u64 <= MAX_CSS_BYTES)
        else {
            return;
        };
        collector.keep_file(path, &src);
        match CssSheet::parse(path.to_owned(), src, None, None) {
            Ok(sheet) => sheet,
            Err(reason) => {
                let start = m::Location {
                    file: path.to_owned(),
                    line: 1,
                    column: 1,
                    start: 0,
                    end: 0,
                };
                collector.files.report(&start, format!("{path}: {reason}"));
                return;
            }
        }
    };
    collector.collect(&sheet, 0, evidence);
}

/// The stylesheets of the project whose font rules count: the built ones when there are any,
/// and those a document links, without files that only wrap another sheet.
fn project_sheets(
    files: &BTreeMap<String, std::sync::Arc<File>>,
    artifact: &[String],
    resources: &DocumentResources,
    containers: &[dui_built_css::BuiltCssStylesheetContainer],
) -> BTreeSet<String> {
    let mut sheets: BTreeSet<String> = if artifact.is_empty() {
        files
            .keys()
            .filter(|path| path.ends_with(".css") && !path.ends_with(".module.css"))
            .cloned()
            .collect()
    } else {
        artifact.iter().cloned().collect()
    };
    sheets.extend(
        resources
            .local_stylesheets
            .iter()
            .map(|(path, _)| path.clone()),
    );
    for proof in containers {
        sheets.remove(&project_sheet_path(&proof.artifact));
    }
    sheets
}

/// The font faces of some stylesheets, and the files that prove them.
#[derive(Clone, Debug, Default)]
pub struct SheetFonts {
    pub faces: Vec<m::FontFace>,
    pub files: Vec<m::SourceFile>,
    /// Where the project has no font that the stylesheets name. One can come later.
    pub missing: Vec<String>,
}

/// A stylesheet as a page got it from its running server.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LoadedSheet {
    /// The SHA-256 of `css`.
    pub digest: String,
    pub css: String,
    /// What its addresses are relative to: its own address, or the one of the page for a `style`
    /// element.
    pub address: String,
}

/// The font faces of the `sheets` that a page loaded, in the order of the page. The paths start at
/// `root`, the folder of the source model. A sheet that a build of `app` wrote is read as that
/// file. A font that no file of the project is stays as its address at the server.
pub fn fonts_of_loaded_sheets(root: &Path, app: &Path, sheets: &[LoadedSheet]) -> SheetFonts {
    let (Ok(root), Ok(app)) = (root.canonicalize(), app.canonicalize()) else {
        return SheetFonts::default();
    };
    let Ok(member) = app.strip_prefix(&root) else {
        return SheetFonts::default();
    };
    let digests = sheets.iter().map(|sheet| sheet.digest.clone()).collect();
    let built = dui_built_css::stylesheets_with_digests(&app, &digests);
    let mut diagnostics = Vec::new();
    let files = FontFiles::new(&root, root.clone(), &mut diagnostics);
    let mut collector = FontCollector::new(&root, files);
    let mut paths = BTreeMap::new();
    for sheet in sheets {
        let file = built.get(&sheet.digest);
        let path = file.map_or_else(
            || format!("browserless-runtime-stylesheet/served-{}.css", sheet.digest),
            |file| project_sheet_path(&member.join(file)),
        );
        collector.served = ServedSheet::at(&sheet.address, member, file.is_none());
        if file.is_some() {
            collect_project_sheet(&mut collector, &root, &BTreeMap::new(), &path, None);
        } else if collector.served.is_some()
            && sheet.css.len() as u64 <= MAX_CSS_BYTES
            && collector.first_visit(&path)
            && let Ok(parsed) = CssSheet::parse(path.clone(), sheet.css.clone(), None, None)
        {
            collector.keep_file(&path, &sheet.css);
            collector.collect(&parsed, 0, None);
        }
        paths.insert(path, &sheet.digest);
    }
    let missing = collector.files.missing();
    let FontIntake {
        mut faces,
        extra_files: files,
    } = collector.finish();
    for face in &mut faces {
        let digest = face.stylesheet.as_ref().and_then(|path| paths.get(path));
        face.stylesheet_sha256 = digest.map(|digest| (*digest).clone());
    }
    SheetFonts {
        faces,
        files,
        missing,
    }
}

/// Read one materialized cached font by digest for archive publication. The caller still
/// re-validates the bytes against the source-model metadata before writing them.
pub fn cached_font_bytes(sha256: &str) -> Result<Option<Vec<u8>>, String> {
    remote::cached_blob(sha256)
}
