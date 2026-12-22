//! Owns what one extraction is asked to read and which cached work it may reuse.

use crate::built_css::BuiltCssInput;
use crate::fonts::{self, DocumentResources};
use crate::phase_log::log_extract_phase;
use std::{
    path::{Path, PathBuf},
    time::Instant,
};

/// One entry of a project, read with its built CSS at an optional width and root attribute.
#[derive(Clone, Copy)]
pub(crate) struct ExtractionRequest<'a> {
    pub(crate) project: &'a Path,
    pub(crate) entry: &'a Path,
    pub(crate) built_css: Option<&'a BuiltCssInput>,
    pub(crate) width: Option<u32>,
    pub(crate) root_attribute: Option<(&'a str, &'a str)>,
}

impl<'a> ExtractionRequest<'a> {
    pub(crate) fn new(
        project: &'a Path,
        entry: &'a Path,
        built_css: Option<&'a BuiltCssInput>,
    ) -> Self {
        Self {
            project,
            entry,
            built_css,
            width: None,
            root_attribute: None,
        }
    }

    pub(super) fn validate(&self) -> Result<(), String> {
        if let Some((name, value)) = self.root_attribute
            && (self.built_css.is_none()
                || !name.starts_with("data-")
                || name.len() == 5
                || [name, value].iter().any(|text| !is_simple_identifier(text)))
        {
            return Err(
                "root attribute requires built CSS and data-NAME=VALUE with simple identifiers"
                    .into(),
            );
        }
        if self.width.is_some() && (self.built_css.is_none() || self.width == Some(0)) {
            return Err(
                "viewport width requires built CSS and a positive width in CSS pixels".into(),
            );
        }
        Ok(())
    }

    /// Stylesheets and HTML the document of this entry links.
    pub(super) fn document_resources(&self, artifact: &[String]) -> DocumentResources {
        let start = Instant::now();
        let resources = fonts::document_resources(
            self.project,
            artifact.first().map(Path::new),
            self.built_css.and_then(|input| {
                (!input.output_root.as_os_str().is_empty()).then_some(input.output_root.as_path())
            }),
            self.built_css
                .map(|input| input.html_files.as_slice())
                .unwrap_or(&[]),
        );
        log_extract_phase("external_stylesheet_scan", start);
        resources
    }
}

fn is_simple_identifier(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}

/// What changed since the cache was filled.
#[derive(Clone, Copy)]
pub(crate) struct Refresh<'a> {
    pub(crate) imports: bool,
    pub(crate) changed_files: &'a [PathBuf],
    pub(crate) invalidate_all: bool,
}

impl Refresh<'_> {
    /// Imports are resolved again and unchanged files keep their parse trees.
    pub(crate) const IMPORTS: Self = Self {
        imports: true,
        changed_files: &[],
        invalidate_all: false,
    };
}
