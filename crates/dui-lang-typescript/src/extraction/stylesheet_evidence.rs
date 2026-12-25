//! Owns recording, per screen, which linked stylesheets the model could read.

use super::{remote_stylesheets::RemoteStylesheets, request::ExtractionRequest};
use crate::{built_css::BuiltCssStylesheetContainer, fonts::DocumentResources};
use dui_core::source_model as m;
use std::{collections::BTreeSet, fs};

/// The stylesheets one document links and what reading them gave.
pub(super) struct StylesheetEvidence<'a> {
    pub(super) request: &'a ExtractionRequest<'a>,
    pub(super) resources: &'a DocumentResources,
    pub(super) remote: RemoteStylesheets,
    /// Built stylesheets whose rules could not be read.
    pub(super) unreadable: Vec<m::UnreadableStylesheet>,
}

impl StylesheetEvidence<'_> {
    pub(super) fn add_to(mut self, faces: Vec<m::FontFace>, model: &mut m::SourceModel) {
        self.add_containers(model);
        self.add_external_sheets(faces, model);
        self.add_load_failures(model);
        self.unreadable
            .extend(
                self.resources
                    .unreadable_stylesheets
                    .iter()
                    .map(|(href, _, reason)| m::UnreadableStylesheet {
                        href: href.clone(),
                        reason: reason.clone(),
                    }),
            );
        self.add_unreadable_sheets(model);
        self.add_local_sheets(model);
        if let Some(cascade) = model.built_css_cascade.as_mut() {
            add_unknown_sheets(cascade, self.remote.unknown_sheets, &self.unreadable);
        }
    }

    fn add_containers(&self, model: &mut m::SourceModel) {
        let containers = self
            .request
            .built_css
            .map_or(&[][..], |input| input.stylesheet_containers.as_slice());
        if !containers.is_empty() {
            model
                .document_style
                .get_or_insert_default()
                .stylesheet_containers = containers.iter().map(container_proof).collect();
        }
    }

    fn add_external_sheets(&self, faces: Vec<m::FontFace>, model: &mut m::SourceModel) {
        let external = &self.resources.external_stylesheets;
        if external.is_empty() && faces.is_empty() {
            return;
        }
        let document = model.document_style.get_or_insert_default();
        document.external_stylesheets.clone_from(external);
        document.remote_resources = self.remote.records.values().cloned().collect();
        document.font_faces = faces;
        for screen in &model.screens {
            for href in external {
                self.add_external_sheet(&screen.id, href, document);
            }
        }
    }

    fn add_external_sheet(&self, screen: &str, href: &str, document: &mut m::DocumentStyle) {
        let link = Some(m::StyleEvidenceKind::StylesheetLink);
        if let Some(path) = self.remote.readable_path(href) {
            document.record_readable_stylesheet(
                screen,
                link,
                m::ReadableStylesheet {
                    href: Some(href.to_owned()),
                    file: Some(path.clone()),
                    cascade_file: Some(path.clone()),
                    source_start: None,
                    source_end: None,
                },
            );
        } else if !self.remote.has_failed(href) {
            let reason = self
                .remote
                .unknown_reason(href)
                .unwrap_or("external stylesheet rules are unavailable without fetching");
            document.record_style_evidence(
                screen,
                link,
                Some(m::UnreadableStylesheet {
                    href: href.to_owned(),
                    reason: reason.to_owned(),
                }),
            );
        }
    }

    fn add_load_failures(&self, model: &mut m::SourceModel) {
        let local = self
            .resources
            .failed_stylesheets
            .iter()
            .map(|(href, _, reason)| (href, reason));
        let remote = self
            .remote
            .failed
            .iter()
            .map(|(href, reason)| (href, reason));
        for (href, reason) in local.chain(remote) {
            let message = format!("{href}: {reason}");
            if !model.diagnostics.iter().any(|diagnostic| {
                diagnostic.code == "stylesheet-load-failed" && diagnostic.message == message
            }) {
                model.diagnostics.push(m::Diagnostic {
                    code: "stylesheet-load-failed".into(),
                    message,
                    location: None,
                });
            }
        }
    }

    fn add_unreadable_sheets(&self, model: &mut m::SourceModel) {
        if self.unreadable.is_empty() || model.screens.is_empty() {
            return;
        }
        let document = model.document_style.get_or_insert_default();
        for screen in &model.screens {
            for sheet in &self.unreadable {
                document.record_style_evidence(
                    &screen.id,
                    Some(m::StyleEvidenceKind::StylesheetLink),
                    Some(sheet.clone()),
                );
            }
        }
    }

    fn add_local_sheets(&self, model: &mut m::SourceModel) {
        let local = &self.resources.local_stylesheets;
        if local.is_empty() {
            return;
        }
        let cascade_inputs: BTreeSet<String> = self
            .request
            .built_css
            .iter()
            .flat_map(|input| input.paths())
            .map(|path| path.to_string_lossy().replace('\\', "/"))
            .collect();
        let readable: Vec<&String> = local
            .iter()
            .map(|(path, _)| path)
            .filter(|path| self.can_be_read(path))
            .collect();
        let document = model.document_style.get_or_insert_default();
        for screen in &model.screens {
            for path in &readable {
                document.record_readable_stylesheet(
                    &screen.id,
                    Some(m::StyleEvidenceKind::StylesheetLink),
                    m::ReadableStylesheet {
                        href: None,
                        file: Some((*path).clone()),
                        cascade_file: cascade_inputs.contains(*path).then(|| (*path).clone()),
                        source_start: None,
                        source_end: None,
                    },
                );
            }
        }
    }

    fn can_be_read(&self, path: &str) -> bool {
        fs::read_to_string(self.request.project.join(path))
            .is_ok_and(|src| dui_css::StylesheetFile::parse(path.to_owned(), src).is_ok())
    }
}

fn container_proof(container: &BuiltCssStylesheetContainer) -> m::StylesheetContainerProof {
    m::StylesheetContainerProof {
        stylesheet: container.stylesheet.to_string_lossy().replace('\\', "/"),
        stylesheet_sha256: container.stylesheet_sha256.clone(),
        artifact: container.artifact.to_string_lossy().replace('\\', "/"),
        artifact_sha256: container.artifact_sha256.clone(),
    }
}

/// Sheets without readable rules, in document order; built ones follow the linked ones.
fn add_unknown_sheets(
    cascade: &mut m::BuiltCssCascade,
    remote: Vec<m::BuiltCssUnknownSheet>,
    unreadable: &[m::UnreadableStylesheet],
) {
    let sheets = &mut cascade.unknown_sheets;
    sheets.extend(remote);
    sheets.sort_by_key(|sheet| sheet.position);
    sheets.dedup_by(|a, b| a.position == b.position && a.href == b.href && a.reason == b.reason);
    let mut position = sheets
        .last()
        .map_or(0, |sheet| sheet.position.saturating_add(1));
    let mut seen: BTreeSet<(String, String)> = sheets
        .iter()
        .map(|sheet| (sheet.href.clone().unwrap_or_default(), sheet.reason.clone()))
        .collect();
    for sheet in unreadable {
        if seen.insert((sheet.href.clone(), sheet.reason.clone())) {
            sheets.push(m::BuiltCssUnknownSheet {
                position,
                href: Some(sheet.href.clone()),
                reason: sheet.reason.clone(),
                when: Vec::new(),
            });
            position = position.saturating_add(1);
        }
    }
    sheets.sort_by_key(|sheet| sheet.position);
}
