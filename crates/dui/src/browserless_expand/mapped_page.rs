//! Owns which mapped components are static HTML pages and what binds them to a file.

use dui_core::source_model::{Node, SourceModel};
use serde_json::{Value, json};
use std::{fs, path::Path};

pub(super) fn static_document_component(model: &SourceModel, component: &str) -> bool {
    let Some(component_model) = model.components.iter().find(|entry| entry.id == component) else {
        return false;
    };
    component.ends_with(".html#document")
        && component_model.location.file.ends_with(".html")
        && matches!(&component_model.root, Node::Element(root) if root.tag == "html")
}

/// A document-specific path can disambiguate passive fragment listeners.
/// Only an explicitly mounted static site can bind a directory index. A route
/// alias, a copied build or a shared document cannot supply this proof.
pub(super) fn mapped_document_binding(
    model: &SourceModel,
    component: &str,
    app: Option<&Path>,
    artifact: &Path,
    html: &Path,
    base_url: &str,
    allow_directory: bool,
) -> Option<Value> {
    if !static_document_component(model, component) {
        return None;
    }
    let url = url::Url::parse(base_url).ok()?;
    let path = url.path();
    let relative = path.strip_prefix('/')?;
    let file = component.strip_suffix("#document")?;
    let index =
        allow_directory && path.ends_with('/') && file.strip_suffix("index.html") == Some(relative);
    if url.fragment().is_some()
        || url.query().is_some()
        || file.contains('%')
        || file.split('/').any(|part| matches!(part, "" | "." | ".."))
        || (!index && (file != relative || file.ends_with("/index.html") || file == "index.html"))
    {
        return None;
    }
    let alias = format!("/{file}");
    let mut owners = model.screens.iter().filter(|screen| {
        screen.route.as_deref() == Some(path)
            || screen.component == component
            || (index
                && screen
                    .route
                    .as_deref()
                    .is_some_and(|r| r == alias || r == path.trim_end_matches('/')))
    });
    let screen = owners.next()?;
    if owners.next().is_some()
        || screen.component != component
        || screen.route.as_deref() != Some(path)
        || !screen.layout_chain.is_empty()
        || screen.location.file != file
    {
        return None;
    }
    let source = model.files.iter().find(|source| source.path == file)?;
    if model
        .files
        .iter()
        .filter(|other| other.sha256 == source.sha256)
        .count()
        != 1
    {
        return None;
    }
    let root = app?.canonicalize().ok()?;
    if root != artifact.canonicalize().ok()? || root.join(file) != html.canonicalize().ok()? {
        return None;
    }
    // The worker hashes the HTML it actually consumed before trusting the binding.
    Some(json!({"path":path,"sha256":source.sha256}))
}

pub(super) fn static_html_evidence_component(
    model: &SourceModel,
    component: &str,
    project: &Path,
    html: &Path,
) -> bool {
    let Some(component_model) = model.components.iter().find(|entry| entry.id == component) else {
        return false;
    };
    if static_document_component(model, component) {
        return false;
    }
    let Node::Fragment(root) = &component_model.root else {
        return false;
    };
    let file = root.location.file.trim_start_matches("./");
    if file.is_empty() || file.starts_with('/') || file.split('/').any(|part| part == "..") {
        return false;
    }
    let candidate = project.join(file);
    let Ok(candidate) = fs::canonicalize(candidate) else {
        return false;
    };
    let Ok(html) = fs::canonicalize(html) else {
        return false;
    };
    candidate == html
}
