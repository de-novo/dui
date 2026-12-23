//! Small source models that the tests share.

use dui_core::source_model::{
    Component, Extractor, Language, Location, Node, Placeholder, SourceFile, SourceModel,
};

pub(super) fn location(file: &str) -> Location {
    Location {
        file: file.into(),
        line: 1,
        column: 1,
        start: 0,
        end: 1,
    }
}

pub(super) fn source_file(path: &str, sha256: &str, imports: &[&str]) -> SourceFile {
    SourceFile {
        path: path.into(),
        language: if path.ends_with(".css") {
            Language::Css
        } else {
            Language::Typescript
        },
        sha256: sha256.into(),
        imports: imports.iter().map(|import| (*import).to_owned()).collect(),
    }
}

pub(super) fn component(id: &str, file: &str, text: &str) -> Component {
    Component {
        id: id.into(),
        name: id.rsplit('#').next().unwrap_or(id).into(),
        location: location(file),
        slots: vec![],
        root: Node::Placeholder(Placeholder {
            id: format!("{id}@0"),
            reason: text.into(),
            subject: None,
            location: location(file),
        }),
    }
}

pub(super) fn model(files: Vec<SourceFile>, components: Vec<Component>) -> SourceModel {
    SourceModel {
        schema_version: dui_core::source_model::SCHEMA_VERSION,
        extractor: Extractor {
            name: "test".into(),
            version: "0".into(),
        },
        files,
        screens: vec![],
        components,
        document_style: None,
        document_ancestry: Vec::new(),
        built_css_cascade: None,
        motion: vec![],
        animations: vec![],
        item_schemas: vec![],
        session_reads: vec![],
        session_writes: vec![],
        fetch_reads: vec![],
        tokens: vec![],
        edges: vec![],
        redirect_edges: vec![],
        diagnostics: vec![],
        mock_values: vec![],
        viewport_values: vec![],
        environment: None,
        executed_document: None,
        text_selection: None,
    }
}
