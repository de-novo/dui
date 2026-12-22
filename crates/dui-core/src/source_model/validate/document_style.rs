//! Checks the style facts and stylesheet evidence of the document.

use super::check::Check;
use super::text::{is_relative_path, is_sha256};
use crate::source_model::document_style::{DocumentStyle, ReadableStylesheet, ScreenStyleEvidence};
use crate::source_model::property::StyleProperty;
use std::collections::BTreeSet;

impl<'a> Check<'a> {
    pub(super) fn document_style(&mut self, document: &'a DocumentStyle) {
        if document.page_styles.is_none()
            && document.root.is_none()
            && document.body.is_none()
            && document.root_font_size.is_none()
            && document.color_scheme.is_none()
            && document.external_stylesheets.is_empty()
            && document.font_faces.is_empty()
            && document.stylesheet_containers.is_empty()
            && document.display_classes.is_empty()
            && document.mount_ancestors.is_empty()
            && document.style_evidence.is_empty()
        {
            self.error(
                "/documentStyle",
                "must describe the root, body or document resources",
            );
        }
        self.display_classes(document);
        for (name, part) in [("root", &document.root), ("body", &document.body)] {
            if let Some(part) = part {
                for (index, declaration) in part.style.iter().enumerate() {
                    self.document_declaration(
                        &format!("/documentStyle/{name}/style/{index}"),
                        declaration,
                    );
                }
            }
        }
        self.mount_ancestors(document);
        self.style_evidence(document);
        for (index, url) in document.external_stylesheets.iter().enumerate() {
            if !(url.starts_with("https://") || url.starts_with("http://") || url.starts_with("//"))
            {
                self.error(
                    format!("/documentStyle/externalStylesheets/{index}"),
                    "must be an external HTTP URL",
                );
            }
        }
        self.remote_resources(&document.remote_resources, "/documentStyle/remoteResources");
        self.sorted("/documentStyle/fontFaces", &document.font_faces, |face| {
            &face.id
        });
        self.sorted(
            "/documentStyle/stylesheetContainers",
            &document.stylesheet_containers,
            |proof| proof.stylesheet.as_str(),
        );
        self.stylesheet_containers(document);
        let mut faces = vec![("/documentStyle/fontFaces".to_owned(), &document.font_faces)];
        if let Some(pages) = &document.page_styles {
            self.page_styles(document, pages);
            for (index, group) in pages.groups.iter().enumerate() {
                faces.push((
                    format!("/documentStyle/pageStyles/groups/{index}/fontFaces"),
                    &group.font_faces,
                ));
            }
        }
        for (base, group) in faces {
            for (index, face) in group.iter().enumerate() {
                self.font_face(&format!("{base}/{index}"), face);
            }
        }
    }

    fn display_classes(&mut self, document: &DocumentStyle) {
        for (component, classes) in &document.display_classes {
            let pointer = format!("/documentStyle/displayClasses/{component}");
            if component != "*" && self.model.component(component).is_none() {
                self.error(&pointer, "missing component");
            }
            for class in classes {
                if class.class_name.is_empty()
                    || class.class_name.contains(char::is_whitespace)
                    || class.declaration.property != StyleProperty::Display
                {
                    self.error(&pointer, "expected a class name and display declaration");
                }
                self.document_declaration(&pointer, &class.declaration);
            }
        }
    }

    fn mount_ancestors(&mut self, document: &DocumentStyle) {
        for (index, element) in document.mount_ancestors.iter().enumerate() {
            let pointer = format!("/documentStyle/mountAncestors/{index}");
            self.non_empty(format!("{pointer}/tag"), &element.tag);
            self.location(&format!("{pointer}/location"), &element.location);
            let mut sorted = element.classes.clone();
            sorted.sort();
            if sorted != element.classes
                || element
                    .classes
                    .iter()
                    .any(|class| class.is_empty() || class.contains(char::is_whitespace))
            {
                self.error(
                    format!("{pointer}/classes"),
                    "expected sorted non-empty class names",
                );
            }
            for name in element.attributes.keys() {
                if name.is_empty() || name.contains(char::is_whitespace) {
                    self.error(
                        format!("{pointer}/attributes"),
                        "expected non-empty attribute names",
                    );
                }
            }
        }
    }

    fn style_evidence(&mut self, document: &DocumentStyle) {
        let mut evidence_screens = BTreeSet::new();
        for (index, evidence) in document.style_evidence.iter().enumerate() {
            let evidence_pointer = format!("/documentStyle/styleEvidence/{index}");
            self.non_empty(format!("{evidence_pointer}/screen"), &evidence.screen);
            if !self.screens.contains(evidence.screen.as_str()) {
                self.error(
                    format!("{evidence_pointer}/screen"),
                    format!("unknown screen {:?}", evidence.screen),
                );
            }
            if !evidence_screens.insert(evidence.screen.as_str()) {
                self.error(
                    evidence_pointer.clone(),
                    "must not repeat evidence for the same screen",
                );
            }
            self.screen_style_evidence(&evidence_pointer, evidence);
        }
    }

    fn screen_style_evidence(&mut self, evidence_pointer: &str, evidence: &ScreenStyleEvidence) {
        let mut observed = BTreeSet::new();
        for (kind_index, kind) in evidence.observed.iter().enumerate() {
            if !observed.insert(kind) {
                self.error(
                    format!("{evidence_pointer}/observed/{kind_index}"),
                    "must not repeat an evidence kind",
                );
            }
        }
        self.document_stylesheets(evidence_pointer, evidence);
    }

    fn stylesheet_containers(&mut self, document: &DocumentStyle) {
        for (index, proof) in document.stylesheet_containers.iter().enumerate() {
            let pointer = format!("/documentStyle/stylesheetContainers/{index}");
            if !is_relative_path(&proof.stylesheet) {
                self.error(
                    format!("{pointer}/stylesheet"),
                    "must be a project-relative path",
                );
            }
            if !is_relative_path(&proof.artifact) {
                self.error(
                    format!("{pointer}/artifact"),
                    "must be a project-relative path",
                );
            }
            if !is_sha256(&proof.stylesheet_sha256) {
                self.error(
                    format!("{pointer}/stylesheetSha256"),
                    "must be lowercase hex SHA-256",
                );
            }
            if !is_sha256(&proof.artifact_sha256) {
                self.error(
                    format!("{pointer}/artifactSha256"),
                    "must be lowercase hex SHA-256",
                );
            }
        }
    }

    fn document_stylesheets(&mut self, evidence_pointer: &str, evidence: &ScreenStyleEvidence) {
        for (sheet_index, sheet) in evidence.unreadable_stylesheets.iter().enumerate() {
            let sheet_pointer = format!("{evidence_pointer}/unreadableStylesheets/{sheet_index}");
            self.non_empty(format!("{sheet_pointer}/href"), &sheet.href);
            self.non_empty(format!("{sheet_pointer}/reason"), &sheet.reason);
        }
        for (sheet_index, sheet) in evidence.readable_stylesheets.iter().enumerate() {
            self.readable_stylesheet(
                &format!("{evidence_pointer}/readableStylesheets/{sheet_index}"),
                sheet,
            );
        }
    }

    fn readable_stylesheet(&mut self, sheet_pointer: &str, sheet: &ReadableStylesheet) {
        if sheet.href.is_none() && sheet.file.is_none() && sheet.cascade_file.is_none() {
            self.error(
                sheet_pointer,
                "needs an href, file, or cascade file identity",
            );
        }
        if let Some(href) = &sheet.href {
            self.non_empty(format!("{sheet_pointer}/href"), href);
        }
        for (field, file) in [("file", &sheet.file), ("cascadeFile", &sheet.cascade_file)] {
            if let Some(file) = file {
                self.non_empty(format!("{sheet_pointer}/{field}"), file);
                if !is_relative_path(file) {
                    self.error(
                        format!("{sheet_pointer}/{field}"),
                        "must be a project-relative path",
                    );
                }
            }
        }
        match (sheet.source_start, sheet.source_end) {
            (Some(start), Some(end)) if end > start => {}
            (None, None) => {}
            _ => self.error(
                format!("{sheet_pointer}/sourceEnd"),
                "source start/end must both be present and non-empty",
            ),
        }
    }
}
