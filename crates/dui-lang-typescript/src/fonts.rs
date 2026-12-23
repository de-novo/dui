//! Bounded build-stage font resource intake.
//!
//! The default renderer is offline. Remote bytes are resolved only while the source model is
//! extracted, content-hashed, and copied into the same run archive as first-class evidence.

mod document;
mod inclusion;
mod intake;
mod license;
mod sheet;
mod source;
mod url;

pub(crate) use document::{
    DocumentResources, OrderedStylesheetLink, attr_value, document_resources, html_location,
};
pub(crate) use inclusion::apply_included_font_face_evidence;

use crate::syntax::File;
use dui_built_css::remote;
use dui_core::source_model as m;
use intake::intake_sheet;
use sha2::{Digest, Sha256};
use sheet::{CssSheet, MAX_CSS_BYTES};
use source::{fetch_public, font_diagnostic};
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

#[derive(Clone)]
pub(crate) struct FontIntake {
    pub faces: Vec<m::FontFace>,
    pub extra_files: Vec<m::SourceFile>,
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
    let mut initial: Vec<String> = if !artifact.is_empty() {
        artifact.to_vec()
    } else {
        files
            .keys()
            .filter(|path| path.ends_with(".css") && !path.ends_with(".module.css"))
            .cloned()
            .collect()
    };
    for (path, _) in &resources.local_stylesheets {
        if !initial.iter().any(|existing| existing == path) {
            initial.push(path.clone());
        }
    }
    initial.sort();
    initial.dedup();
    let container_artifacts: BTreeSet<String> = containers
        .iter()
        .map(|proof| project_sheet_path(&proof.artifact))
        .collect();
    initial.retain(|path| !container_artifacts.contains(path));
    let mut faces = Vec::new();
    let mut extra_files = Vec::new();
    let mut font_cache = BTreeMap::new();
    let mut total_bytes = 0u64;
    let mut seen_sheets = BTreeSet::new();
    let mut bounded_sheets = 0usize;
    for path in initial {
        if !seen_sheets.insert(path.clone()) {
            continue;
        }
        let (src, tree_owned) = if let Some(file) = files.get(&path) {
            (file.src.clone(), Some(file.tree.clone()))
        } else {
            match fs::read_to_string(project.join(&path)) {
                Ok(src) if src.len() as u64 <= MAX_CSS_BYTES => {
                    extra_files.push(m::SourceFile {
                        path: path.clone(),
                        language: m::Language::Css,
                        sha256: format!("{:x}", Sha256::digest(src.as_bytes())),
                        imports: vec![],
                    });
                    (src, None)
                }
                _ => continue,
            }
        };
        let sheet = if let Some(tree) = tree_owned {
            CssSheet {
                id: path.clone(),
                src,
                tree,
                fallback_location: None,
                sha256: None,
                base_url: None,
            }
        } else {
            match CssSheet::parse(path.clone(), src, None, None) {
                Ok(sheet) => sheet,
                Err(reason) => {
                    font_diagnostic(
                        diagnostics,
                        &m::Location {
                            file: path.clone(),
                            line: 1,
                            column: 1,
                            start: 0,
                            end: 0,
                        },
                        format!("{path}: {reason}"),
                    );
                    continue;
                }
            }
        };
        intake_sheet(
            project,
            &project_root,
            &sheet,
            0,
            evidence_for_stylesheet(&path, resources, containers),
            diagnostics,
            &mut faces,
            &mut extra_files,
            &mut seen_sheets,
            &mut font_cache,
            &mut total_bytes,
            &mut bounded_sheets,
        );
    }
    for url in &resources.external_stylesheets {
        let Ok(parsed) = public_https_url(url, None) else {
            font_diagnostic(
                diagnostics,
                &resources.stylesheet_links[url],
                format!("{url}: only public HTTPS font stylesheets are materialized"),
            );
            continue;
        };
        if !seen_sheets.insert(parsed.to_string()) {
            continue;
        }
        bounded_sheets += 1;
        match fetch_public(&parsed, MAX_CSS_BYTES, remote::RequestMode::NoCors) {
            Ok(resource) => match String::from_utf8(resource.bytes) {
                Ok(src) => match CssSheet::parse(
                    parsed.to_string(),
                    src,
                    Some(resources.stylesheet_links[url].clone()),
                    Some(parsed),
                ) {
                    Ok(sheet) => intake_sheet(
                        project,
                        &project_root,
                        &sheet,
                        0,
                        resources.stylesheet_evidence.get(url).cloned(),
                        diagnostics,
                        &mut faces,
                        &mut extra_files,
                        &mut seen_sheets,
                        &mut font_cache,
                        &mut total_bytes,
                        &mut bounded_sheets,
                    ),
                    Err(reason) => font_diagnostic(
                        diagnostics,
                        &resources.stylesheet_links[url],
                        format!("{url}: {reason}"),
                    ),
                },
                Err(_) => font_diagnostic(
                    diagnostics,
                    &resources.stylesheet_links[url],
                    format!("{url}: stylesheet is not UTF-8"),
                ),
            },
            Err(reason) => font_diagnostic(
                diagnostics,
                &resources.stylesheet_links[url],
                format!("{url}: {reason}"),
            ),
        }
    }
    faces.sort_by(|a, b| a.id.cmp(&b.id));
    faces.dedup_by(|a, b| a.id == b.id);
    extra_files.sort_by(|a, b| a.path.cmp(&b.path));
    extra_files.dedup_by(|a, b| a.path == b.path);
    FontIntake { faces, extra_files }
}

/// Read one materialized cached font by digest for archive publication. The caller still
/// re-validates the bytes against the source-model metadata before writing them.
pub fn cached_font_bytes(sha256: &str) -> Result<Option<Vec<u8>>, String> {
    remote::cached_blob(sha256)
}
