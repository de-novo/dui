//! Reads and parses the discovered stylesheets into one cascade.

use super::discovery::{AMBIGUOUS_DOCUMENTS, discover};
use dui_core::source_model as m;
use sha2::{Digest, Sha256};
use std::{fs, path::Path};

/// Cascade evidence extracted from the stylesheet files a project build emitted.
pub struct BuiltCssCascadeEvidence {
    pub cascade: m::BuiltCssCascade,
    pub diagnostics: Vec<m::Diagnostic>,
    pub files: Vec<m::SourceFile>,
}

fn project_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// Discover, order, read and parse the built stylesheet artifacts of any web project.
///
/// The returned file rows make the build artifacts part of source-model provenance. Parsing is
/// shared with every web input through `dui-css`; this crate only performs the filesystem shell.
pub fn cascade_model(project: &Path) -> Result<Option<BuiltCssCascadeEvidence>, String> {
    let Some(input) = discover(project) else {
        return Ok(None);
    };
    if input.files.is_empty() {
        // No single document cascade is proven. Keep the diagnostic and an unknown
        // participant instead of asking combine_sources to concatenate zero sheets.
        let file = dui_css::StylesheetFile::parse("<dui-built-css>.css", String::new())?;
        let mut cascade = dui_css::parse_file(&file).model;
        cascade.unknown_sheets.push(m::BuiltCssUnknownSheet {
            position: 0,
            href: None,
            reason: AMBIGUOUS_DOCUMENTS.into(),
            when: Vec::new(),
        });
        return Ok(Some(BuiltCssCascadeEvidence {
            cascade,
            diagnostics: input.diagnostics,
            files: Vec::new(),
        }));
    }
    let mut sheets = Vec::new();
    let mut files = Vec::new();
    for ordered in &input.files {
        let full = project.join(&ordered.path);
        let bytes = fs::read(&full).map_err(|error| {
            format!("cannot read built CSS {}: {error}", ordered.path.display())
        })?;
        let src = String::from_utf8(bytes)
            .map_err(|_| format!("built CSS is not UTF-8: {}", ordered.path.display()))?;
        files.push(m::SourceFile {
            path: project_path(&ordered.path),
            language: m::Language::Css,
            sha256: format!("{:x}", Sha256::digest(src.as_bytes())),
            imports: vec![],
        });
        sheets.push((project_path(&ordered.path), src, ordered));
    }
    let sources: Vec<_> = sheets
        .iter()
        .map(|(path, src, ordered)| dui_css::StylesheetSource {
            path,
            src,
            order_tied: ordered.order_tied,
            order_group: ordered.order_group,
        })
        .collect();
    let combined = dui_css::combine_sources(&sources)?;
    let file = dui_css::StylesheetFile::parse("<dui-built-css>.css", combined.src)?;
    let mut cascade = dui_css::parse_file(&file);
    dui_css::finish_concatenated_cascade(&mut cascade, &combined.segments, &combined.line_maps);
    // Parse-time drops are correct per CSS Syntax but never silent.
    let mut diagnostics = input.diagnostics;
    diagnostics.extend(cascade.drops.iter().cloned());
    Ok(Some(BuiltCssCascadeEvidence {
        cascade: cascade.model,
        diagnostics,
        files,
    }))
}
