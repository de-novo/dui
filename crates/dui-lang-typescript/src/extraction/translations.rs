//! Owns which locale catalogs apply to a file.

use crate::catalog_preview::Preview;
use crate::message_namespace::Catalog;
use crate::symbols::Files;
use crate::syntax::File;
use dui_core::source_model as m;
use std::path::Path;

pub(super) struct Translations {
    preview: Option<Preview>,
    messages: Vec<Catalog>,
}

/// The catalogs one file reads its text from.
#[derive(Clone, Copy, Default)]
pub(super) struct FileTranslations<'a> {
    pub(super) preview: Option<&'a Preview>,
    pub(super) messages: Option<&'a Catalog>,
}

impl Translations {
    pub(super) fn load(project: &Path, files: &Files) -> Self {
        Self {
            preview: Preview::load(project, files),
            messages: Catalog::reachable(project, files),
        }
    }

    pub(super) fn for_file(&self, files: &Files, file: &File) -> FileTranslations<'_> {
        FileTranslations {
            preview: self
                .preview
                .as_ref()
                .filter(|preview| preview.applies(file)),
            messages: Catalog::for_file(&self.messages, files, file),
        }
    }

    pub(super) fn add_files_to(&self, model: &mut m::SourceModel) {
        for (path, sha256) in self.preview.iter().flat_map(|preview| &preview.files) {
            add_file(model, path, sha256);
        }
        for (path, sha256) in self
            .messages
            .iter()
            .flat_map(|catalog| &catalog.files)
            .filter(|(path, _)| path.ends_with(".json"))
        {
            add_file(model, path, sha256);
        }
    }
}

fn add_file(model: &mut m::SourceModel, path: &str, sha256: &str) {
    if model.files.iter().any(|file| file.path == path) {
        return;
    }
    model.files.push(m::SourceFile {
        path: path.to_owned(),
        sha256: sha256.to_owned(),
        language: if path.ends_with(".json") {
            m::Language::Json
        } else {
            m::Language::Typescript
        },
        imports: vec![],
    });
}
