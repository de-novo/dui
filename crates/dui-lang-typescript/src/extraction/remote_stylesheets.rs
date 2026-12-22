//! Owns the intake of stylesheets the document links from another host.

use crate::fonts::DocumentResources;
use crate::symbols::Files;
use crate::syntax::{self, File};
use dui_built_css::remote::{self, StylesheetIntake};
use dui_core::source_model as m;
use std::{collections::BTreeMap, sync::Arc};

/// Most remote stylesheets one document may add.
const MAX_REMOTE_STYLESHEETS: usize = 32;

#[derive(Default)]
pub(super) struct RemoteStylesheets {
    /// Parsed sheets by the URL the document links.
    pub(super) files: BTreeMap<String, Arc<File>>,
    pub(super) unknown_sheets: Vec<m::BuiltCssUnknownSheet>,
    /// Model file path by the URL the document links.
    readable_paths: BTreeMap<String, String>,
    /// URL and reason of sheets the server refused, which therefore add no rules.
    pub(super) failed: Vec<(String, String)>,
    pub(super) records: BTreeMap<String, m::RemoteResource>,
}

impl RemoteStylesheets {
    /// Fetch every external stylesheet and add the readable ones to `files`.
    pub(super) fn fetch(resources: &DocumentResources, files: &mut Files) -> Self {
        let mut intake = Self::default();
        let mut parser = tree_sitter::Parser::new();
        for link in resources
            .ordered_stylesheets
            .iter()
            .filter(|link| link.external)
        {
            intake.read_link(&link.key, link.position, files, &mut parser);
        }
        intake
    }

    pub(super) fn readable_path(&self, href: &str) -> Option<&String> {
        self.readable_paths.get(href)
    }

    pub(super) fn has_failed(&self, href: &str) -> bool {
        self.failed.iter().any(|(failed, _)| failed == href)
    }

    /// Why the rules behind `href` are unknown, when the intake recorded a reason.
    pub(super) fn unknown_reason(&self, href: &str) -> Option<&str> {
        self.unknown_sheets
            .iter()
            .find(|sheet| sheet.href.as_deref() == Some(href))
            .map(|sheet| sheet.reason.as_str())
    }

    fn read_link(
        &mut self,
        url: &str,
        position: u32,
        files: &mut Files,
        parser: &mut tree_sitter::Parser,
    ) {
        if self.files.len() >= MAX_REMOTE_STYLESHEETS {
            let reason = "the remote stylesheet bound was exceeded".to_owned();
            self.record_unknown(url, position, reason);
            return;
        }
        match remote::fetch_stylesheet(url) {
            StylesheetIntake::Readable(fetched) => {
                for resource in
                    std::iter::once(&fetched.resource).chain(fetched.imported_resources.iter())
                {
                    self.record_resource(resource);
                }
                let import_gap = fetched.import_gap.clone();
                let sha256 = fetched.resource.sha256.clone();
                let path = format!("remote-stylesheet/{sha256}.css");
                match syntax::parse_file(&path, fetched.css, parser) {
                    Ok(mut file) => {
                        file.sha256 = sha256;
                        let file = Arc::new(file);
                        files.insert(path.clone(), file.clone());
                        self.files.insert(url.to_owned(), file);
                        self.readable_paths.insert(url.to_owned(), path);
                        if let Some(reason) = import_gap {
                            self.record_unknown(url, position, reason);
                        }
                    }
                    Err(reason) => self.record_unknown(
                        url,
                        position,
                        format!("stylesheet rules could not be extracted: {reason}"),
                    ),
                }
            }
            StylesheetIntake::Unreadable { reason, resource } => {
                if let Some(resource) = &resource {
                    self.record_resource(resource);
                }
                if resource.is_some_and(|resource| resource.stylesheet_refused()) {
                    self.failed.push((url.to_owned(), reason));
                } else {
                    self.record_unknown(url, position, reason);
                }
            }
        }
    }

    fn record_resource(&mut self, resource: &remote::RemoteResource) {
        self.records.insert(
            resource.url.clone(),
            remote::model_resource(resource, m::RemoteResourceKind::Stylesheet),
        );
    }

    fn record_unknown(&mut self, url: &str, position: u32, reason: String) {
        self.unknown_sheets.push(m::BuiltCssUnknownSheet {
            position,
            href: Some(url.to_owned()),
            reason,
            when: Vec::new(),
        });
    }
}
