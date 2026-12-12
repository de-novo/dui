//! Optional build-produced correspondence. A route shell on its own says
//! nothing about which source child (if any) a package forwarded.
use super::{NEXT_EXECUTION_VIEW, project_relative_path, route_shell_name};
use dui_core::{html_parser, source_model as sm};
use dui_expand::InitialAncestry;
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, path::Path};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Mapping {
    version: u32,
    phase: String,
    state: String,
    app_root: String,
    route: String,
    build_id: String,
    files: BTreeMap<String, String>,
    html_sha256: String,
    body_start: usize,
    child_start: usize,
    source_path: Vec<SourcePoint>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SourcePoint {
    file: String,
    start: u32,
}

fn bounded(root: &Path, path: &Path, limit: u64) -> Option<Vec<u8>> {
    if path.canonicalize().ok()? != path || !path.starts_with(root) {
        return None;
    }
    let meta = path.metadata().ok()?;
    if !meta.is_file() || meta.len() > limit {
        return None;
    }
    fs::read(path).ok()
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn concrete(route: &str) -> bool {
    route == "/"
        || route.strip_prefix('/').is_some_and(|path| {
            path.split('/').all(|part| {
                !matches!(part, "" | "." | "..")
                    && !part.contains([':', '*', '?', '#', '\\', '[', ']'])
            })
        })
}

/// Require an authored, uninterrupted path. A resolved branch, invocation,
/// spread or list cannot turn into a proof merely by yielding one element.
fn source_ids(
    model: &sm::SourceModel,
    screen: &sm::Screen,
    mapping: &Mapping,
    tag: &str,
) -> Option<Vec<String>> {
    let sm::Node::Instance(layout) = &model.component(&screen.component)?.root else {
        return None;
    };
    let sm::Node::Element(html) = &model.component(&layout.component)?.root else {
        return None;
    };
    if html.tag != "html" || html.module.is_some() || mapping.source_path.len() < 3 {
        return None;
    }
    let mut children = &html.children;
    let mut ids = Vec::new();
    for (index, point) in mapping.source_path.iter().enumerate() {
        let [sm::Node::Element(element)] = children.as_slice() else {
            return None;
        };
        if element.location.file != point.file
            || element.location.start != point.start
            || !mapping.files.contains_key(&point.file)
            || !element.prop_sources.is_empty()
        {
            return None;
        }
        if index == 0 || index + 1 == mapping.source_path.len() {
            if element.module.is_some() || element.tag != (if index == 0 { "body" } else { tag }) {
                return None;
            }
        } else if element.module.as_deref().is_none_or(str::is_empty)
            || element.role.is_some()
            || element.package.is_some()
            || !element.props.is_empty()
            || !element.style.is_empty()
            || !element.unresolved_style.is_empty()
            || !element.unmodeled_style.is_empty()
        {
            return None;
        }
        ids.push(element.id.clone());
        children = &element.children;
    }
    Some(ids)
}

fn direct_child<'a>(document: &'a html_parser::HtmlDocument, mapping: &Mapping) -> Option<&'a str> {
    if document.parse_errors
        || document
            .nodes
            .iter()
            .any(|node| matches!(node.tag(), Some("script" | "template" | "noscript")))
    {
        return None;
    }
    let mut bodies = document
        .nodes
        .iter()
        .filter(|node| node.tag() == Some("body"));
    let body = bodies.next()?;
    let [index] = body.children.as_slice() else {
        return None;
    };
    let child = document.nodes.get(*index)?;
    for (node, offset) in [(body, mapping.body_start), (child, mapping.child_start)] {
        let html_parser::HtmlNodeKind::Element {
            start_tag_start,
            start_tag_end,
            ..
        } = node.kind
        else {
            return None;
        };
        if start_tag_start != offset || start_tag_end <= offset {
            return None;
        }
    }
    if bodies.next().is_some() {
        return None;
    }
    child.tag()
}

pub(super) fn extract(
    project: &Path,
    app: &Path,
    model: &sm::SourceModel,
    screen: &sm::Screen,
    source: &Path,
    staged: &Path,
) -> Option<Value> {
    let route = screen.route.as_deref()?;
    if !concrete(route) {
        return None;
    }
    let bytes = bounded(app, &source.with_extension("html.dui.json"), 256 * 1024)?;
    let mapping: Mapping = serde_json::from_slice(&bytes).ok()?;
    let build = bounded(app, &app.join(".next/BUILD_ID"), 1024)?;
    if mapping.version != 1
        || mapping.phase != "initial"
        || mapping.state != "default"
        || mapping.app_root != project_relative_path(project, app)?
        || mapping.route != route
        || mapping.build_id.is_empty()
        || mapping.build_id != std::str::from_utf8(&build).ok()?.trim()
        || mapping.files.len() != model.files.len()
        || !model
            .files
            .iter()
            .all(|file| mapping.files.get(&file.path) == Some(&file.sha256))
        || model
            .screens
            .iter()
            .filter(|other| other.route == screen.route)
            .count()
            != 1
    {
        return None;
    }
    let html = bounded(app, source, 1024 * 1024)?;
    if digest(&html) != mapping.html_sha256
        || crate::browserless_expand::file_sha256(staged)? != mapping.html_sha256
    {
        return None;
    }
    let document = html_parser::parse(std::str::from_utf8(&html).ok()?);
    let ids = source_ids(model, screen, &mapping, direct_child(&document, &mapping)?)?;
    Some(json!({
        "route": route, "component": screen.component, "sourceIds": ids,
        "appRoot": mapping.app_root, "buildId": mapping.build_id,
        "htmlSha256": mapping.html_sha256, "bodyStart": mapping.body_start,
        "childStart": mapping.child_start, "mappingSha256": digest(&bytes),
    }))
}

// Bind the archive as a unit. In particular two builds can have identical
// source models and HTML, but different evidence about who emitted a node.
pub(super) fn bind(out: &Path) -> Option<()> {
    let binding = json!({
        "model": crate::browserless_expand::file_sha256(&out.join("source-model.json"))?,
        "inputs": crate::browserless_expand::file_sha256(&out.join(crate::source_inputs::ARCHIVE_FILE))?,
    });
    crate::analysis::store(&out.join("initial-ancestry.json"), &binding).ok()
}

pub(crate) fn load(
    model: &sm::SourceModel,
    model_path: &Path,
    model_bytes: &[u8],
    inputs: &Value,
    input_bytes: &[u8],
    component: &str,
    selected_route: Option<&str>,
) -> Option<InitialAncestry> {
    let mut screens = model.screens.iter().filter(|s| s.component == component);
    let route = screens.next()?.route.as_deref()?;
    if screens.next().is_some()
        || !concrete(route)
        || selected_route.is_some_and(|r| r != route)
        || inputs["defaultState"] != "default"
    {
        return None;
    }
    let state = &inputs["states"]["default"];
    let execution = &state["execution"];
    let shell = &execution["routeShells"][route];
    let proof = shell.get("initialAncestry")?;
    if state
        .as_object()?
        .keys()
        .any(|key| !matches!(key.as_str(), "provenance" | "execution"))
        || execution.as_object()?.keys().any(|key| {
            !matches!(
                key.as_str(),
                "routeShells" | "artifactRoot" | "classicScripts"
            )
        })
        || proof["route"] != route
        || proof["component"] != component
        || shell["routeShell"] != true
    {
        return None;
    }
    let root = model_path.canonicalize().ok()?.parent()?.to_owned();
    let binding: Value =
        serde_json::from_slice(&bounded(&root, &root.join("initial-ancestry.json"), 1024)?).ok()?;
    let relative = format!("{NEXT_EXECUTION_VIEW}/shells/{}", route_shell_name(route));
    if shell["html"] != relative
        || binding["model"] != digest(model_bytes)
        || binding["inputs"] != digest(input_bytes)
        || proof["htmlSha256"] != digest(&bounded(&root, &root.join(relative), 1024 * 1024)?)
    {
        return None;
    }
    Some(InitialAncestry {
        component: component.to_owned(),
        source_ids: serde_json::from_value(proof["sourceIds"].clone()).ok()?,
    })
}
