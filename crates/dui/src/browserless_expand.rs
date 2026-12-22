//! CLI composition for explicit browserless execution before expansion.
//!
//! This module is shell code: it discovers build artifacts, passes declared inputs to the
//! renderer-port probe, and converts the untrusted settled DOM into schema-v1 data for the
//! unchanged pure expander. Static expansion remains the labelled fallback on every failure.

pub(crate) mod build_evidence;
mod canvas_drawing;
mod dialog;
mod remote_fonts;
mod runtime_fonts;
use crate::{failure, graphql_shape, session_state};
use dui_core::source_model::{self as sm, Node, SourceModel};
use dui_layout::{BoxNode, LayoutFacts, LayoutInput, layout_model_with_inline_containment};
use dui_ports::{BrowserlessExecutionJob, BrowserlessServerRenderJob};
use serde_json::{Map, Number, Value, json};
use sha2::{Digest, Sha256};
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::{Arc, atomic::AtomicBool},
    time::Duration,
};

/// Virtual-time execution selection. The default is the legacy combined document; exact
/// states are opt-in so a default execution reuses the same worker input and cache key as
/// before time states existed.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ExecuteTimeSelection {
    #[default]
    Combined,
    Settle,
    TimeMs(u64),
}

#[derive(Clone, Debug, Default)]
pub struct ExecuteOptions {
    /// Preserve a default navigation as the result of its requested archive card.
    pub archive_navigation: bool,
    /// Media selections also apply to script when no static width was supplied.
    pub media: dui_expand::MediaEnvironment,
    pub enabled: bool,
    /// Latest source edit observed by this live viewer. Zero for archive/CLI use.
    pub source_edit_ns: u128,
    pub artifact_root: Option<PathBuf>,
    /// Explicit public URL directory for local assets. Never changes the selected route.
    pub asset_prefix: Option<String>,
    /// Also serve a byte-bound literal HTML document under the public prefix.
    pub site_prefix: bool,
    pub html: Option<PathBuf>,
    pub module: Option<String>,
    pub virtual_clock: bool,
    pub bootstrap_js: Option<PathBuf>,
    pub base_url: Option<String>,
    /// The route whose screen to execute when the component is the screen of several routes.
    pub route: Option<String>,
    pub timeout_ms: Option<u64>,
    /// Optional exact virtual execution time. `Combined` is the default legacy view.
    pub execute_time: ExecuteTimeSelection,
    pub memory_mebibytes: Option<u64>,
    pub report_path: Option<PathBuf>,
    pub language: Option<String>,
    pub cancellation: Option<Arc<AtomicBool>>,
}

pub enum PreparedExpansion {
    Expanded(Box<dui_expand::ExpandedModel>),
    Cached { model: Value, report: Value },
}

pub struct ExecutionPreparation<'a> {
    pub dependencies: build_evidence::Hashes,
    pub model: Cow<'a, SourceModel>,
    pub evidence: Option<Value>,
    pub failure: Option<String>,
    pub expanded: Option<PreparedExpansion>,
    /// Exact bytes for runtime-constructed font faces in this execution, keyed by hash.
    /// They are verified again before measurement or archive materialization.
    pub runtime_fonts: std::collections::BTreeMap<String, Vec<u8>>,
}

fn reown_preparation<'a>(preparation: ExecutionPreparation<'_>) -> ExecutionPreparation<'a> {
    let model = match preparation.model {
        Cow::Borrowed(model) => Cow::Owned(model.clone()),
        Cow::Owned(model) => Cow::Owned(model),
    };
    ExecutionPreparation {
        dependencies: preparation.dependencies,
        model,
        evidence: preparation.evidence,
        failure: preparation.failure,
        expanded: preparation.expanded,
        runtime_fonts: preparation.runtime_fonts,
    }
}

fn merge_objects(base: &mut Map<String, Value>, overlay: &Map<String, Value>) {
    for (key, value) in overlay {
        match (
            base.get_mut(key).and_then(Value::as_object_mut),
            value.as_object(),
        ) {
            (Some(existing), Some(nested)) => merge_objects(existing, nested),
            _ => {
                base.insert(key.clone(), value.clone());
            }
        }
    }
}

fn selected_state_name(inputs: Option<&Value>, explicit: Option<&str>) -> Option<String> {
    let states = inputs
        .and_then(|value| value.get("states"))
        .and_then(Value::as_object)?;
    if states.is_empty() {
        return None;
    }
    if let Some(state) = explicit {
        return Some(if state == "default" {
            inputs
                .and_then(|value| value.get("defaultState"))
                .and_then(Value::as_str)
                .unwrap_or("default")
                .to_owned()
        } else {
            state.to_owned()
        });
    }
    inputs
        .and_then(|value| value.get("defaultState"))
        .and_then(Value::as_str)
        .map(str::to_owned)
        .or_else(|| states.keys().next().cloned())
}

fn layered_state(
    inputs: Option<&Value>,
    explicit: Option<&str>,
) -> Option<(String, Map<String, Value>)> {
    let selected = selected_state_name(inputs, explicit)?;
    let states = inputs?.get("states")?.as_object()?;
    let declared_default = inputs
        .and_then(|value| value.get("defaultState"))
        .and_then(Value::as_str);
    let mut merged = Map::new();
    if declared_default == Some(selected.as_str())
        && let Some(default_layer) = states.get("default").and_then(Value::as_object)
    {
        merge_objects(&mut merged, default_layer);
    }
    if let Some(entry) = states.get(&selected).and_then(Value::as_object) {
        merge_objects(&mut merged, entry);
    }
    Some((selected, merged))
}

fn execution_overlay(
    inputs: Option<&Value>,
    explicit: Option<&str>,
) -> (Option<String>, Map<String, Value>, Map<String, Value>) {
    let Some((selected, state)) = layered_state(inputs, explicit) else {
        return (None, Map::new(), Map::new());
    };
    let environment = state
        .get("environment")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let execution = state
        .get("execution")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    (Some(selected), environment, execution)
}

fn project_snapshot(model_path: &Path) -> Option<(PathBuf, PathBuf, String, Value)> {
    let path = model_path.parent()?.join("snapshot.json");
    let bytes = fs::read(&path).ok()?;
    let value: Value = serde_json::from_slice(&bytes).ok()?;
    let root = value.get("projectRoot")?.as_str()?;
    if root.is_empty() {
        return None;
    }
    Some((PathBuf::from(root), path, sha256_hex(&bytes), value))
}

fn project_app_root_near_model(model_path: &Path, project_root: &Path) -> Option<PathBuf> {
    let bytes = fs::read(model_path.parent()?.join("snapshot.json")).ok()?;
    let snapshot = serde_json::from_slice::<Value>(&bytes).ok()?;
    let app = match snapshot.get("app") {
        None | Some(Value::Null) => return Some(project_root.to_path_buf()),
        Some(value) => value.as_str()?,
    };
    if app.is_empty() || app == "." {
        return Some(project_root.to_path_buf());
    }
    if app.contains('\\')
        || !Path::new(app)
            .components()
            .all(|part| matches!(part, std::path::Component::Normal(_)))
    {
        return None;
    }
    let root = project_root.canonicalize().ok()?;
    let candidate = root.join(app);
    (candidate.is_dir() && candidate.canonicalize().ok()? == candidate).then_some(candidate)
}

fn manifest_execution_material(app_root: &Path) -> Option<(String, Map<String, Value>, Value)> {
    let manifest_path = app_root.join("dui.json");
    let manifest: Value = serde_json::from_slice(&fs::read(manifest_path).ok()?).ok()?;
    let mut execution = Map::new();
    let mut provenance = Map::new();
    let mut insert_string_map = |field: &str, values: Option<&Value>| {
        let Some(values) = values.and_then(Value::as_object) else {
            return;
        };
        let mut clean = Map::new();
        let mut keys = Vec::new();
        for (key, raw) in values {
            let Some(raw) = raw.as_str() else {
                continue;
            };
            let Some(value) =
                dui_core::auth::resolve_env_value(raw, |name| std::env::var(name).ok())
            else {
                continue;
            };
            clean.insert(key.clone(), json!(value));
            keys.push(key.clone());
        }
        if !clean.is_empty() {
            execution.insert(field.into(), Value::Object(clean));
            provenance.insert(field.into(), json!({"declared":"dui.json","keys":keys}));
        }
    };
    insert_string_map("storage", manifest.get("localStorage"));
    insert_string_map("sessionStorage", manifest.get("sessionStorage"));
    insert_string_map("cookies", manifest.get("cookies"));
    if let Some(storage_state) = manifest.get("storageState").and_then(Value::as_str) {
        let path = path_in_project(app_root, storage_state);
        if let Ok(bytes) = fs::read(&path)
            && let Ok(raw) = serde_json::from_slice::<Value>(&bytes)
        {
            let bundle = dui_core::auth::parse_storage_state_json(&raw);
            for (field, values) in [
                ("cookies", bundle.cookies),
                ("storage", bundle.local_storage),
                ("sessionStorage", bundle.session_storage),
            ] {
                if values.is_empty() {
                    continue;
                }
                let keys = values.keys().cloned().collect::<Vec<_>>();
                let target = execution
                    .entry(field)
                    .or_insert_with(|| json!({}))
                    .as_object_mut()
                    .expect("manifest session object");
                for (key, value) in values {
                    target.insert(key, json!(value));
                }
                provenance.insert(
                    field.into(),
                    json!({"declared":"dui.json storageState","keys":keys}),
                );
            }
        }
    }
    if let Some(responses) = manifest.get("mockResponses").and_then(Value::as_object) {
        let mut resources = Map::new();
        for (path, body) in responses {
            resources.insert(
                path.clone(),
                json!({"body":body,"contentType":"application/json"}),
            );
        }
        if !resources.is_empty() {
            let keys = resources.keys().cloned().collect::<Vec<_>>();
            execution.insert("resources".into(), Value::Object(resources));
            provenance.insert(
                "resources".into(),
                json!({"declared":"dui.json mockResponses","keys":keys}),
            );
        }
    }
    (!execution.is_empty()).then(|| {
        (
            "declared:dui.json".into(),
            execution,
            Value::Object(provenance),
        )
    })
}

fn has_artifact_evidence(root: &Path) -> bool {
    for directory in [root.join("assets"), root.to_path_buf()] {
        let Ok(entries) = fs::read_dir(directory) else {
            continue;
        };
        if entries.flatten().any(|entry| {
            entry.path().extension().is_some_and(|extension| {
                extension == "js" || extension == "mjs" || extension == "html"
            })
        }) {
            return true;
        }
    }
    false
}

fn discover_artifact_root(
    project: &Path,
    archive: &Path,
    execution: &Map<String, Value>,
    explicit: Option<&Path>,
) -> Option<PathBuf> {
    if let Some(root) = explicit {
        return Some(root.to_path_buf());
    }
    if let Some(configured) = execution.get("artifactRoot").and_then(Value::as_str) {
        let path = PathBuf::from(configured);
        let path = if path.is_absolute() {
            path
        } else {
            project.join(path)
        };
        if path.is_dir() {
            return Some(path);
        }
        let archived = archive.join(configured);
        if archived.is_dir() {
            return Some(archived);
        }
    }
    [
        project.join("dist/client"),
        project.join("dist"),
        project.join("build/client"),
        project.join("build"),
        project.to_path_buf(),
    ]
    .into_iter()
    .find(|candidate| candidate.is_dir() && has_artifact_evidence(candidate))
}

fn path_in_project(project: &Path, configured: &str) -> PathBuf {
    let path = PathBuf::from(configured);
    if path.is_absolute() {
        path
    } else {
        project.join(path)
    }
}

fn route_html_candidates(artifact: &Path, base_url: &str) -> Vec<PathBuf> {
    let Ok(url) = url::Url::parse(base_url) else {
        return Vec::new();
    };
    let route = url.path().trim_matches('/');
    if route.is_empty()
        || route
            .split('/')
            .any(|segment| segment.is_empty() || segment == "." || segment == "..")
    {
        return Vec::new();
    }
    let mut candidates = Vec::new();
    if route.ends_with(".html") {
        candidates.push(artifact.join(route));
    }
    candidates.push(artifact.join(format!("{route}.html")));
    candidates.push(artifact.join(route).join("index.html"));
    candidates
}

fn discover_html(
    project: &Path,
    archive: &Path,
    artifact: &Path,
    execution: &Map<String, Value>,
    explicit: Option<&Path>,
    base_url: &str,
) -> Option<PathBuf> {
    if let Some(html) = explicit {
        return Some(html.to_path_buf());
    }
    if let Some(configured) = execution.get("html").and_then(Value::as_str) {
        let path = path_in_project(project, configured);
        if path.is_file() {
            return Some(path);
        }
        let archived = archive.join(configured);
        if archived.is_file() {
            return Some(archived);
        }
    }
    route_html_candidates(artifact, base_url)
        .into_iter()
        .chain([artifact.join("index.html"), project.join("index.html")])
        .find(|candidate| candidate.is_file())
}

fn javascript_files(directory: &Path, out: &mut Vec<PathBuf>, depth: usize) {
    if depth > 2 {
        return;
    }
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = entry.path();
        if path.is_dir() {
            javascript_files(&path, out, depth + 1);
        } else if path
            .extension()
            .is_some_and(|extension| extension == "js" || extension == "mjs")
        {
            out.push(path);
        }
    }
}

fn discover_module(artifact: &Path) -> Option<String> {
    let mut files = Vec::new();
    javascript_files(&artifact.join("assets"), &mut files, 0);
    if files.is_empty() {
        javascript_files(artifact, &mut files, 0);
    }
    files.sort();
    files.dedup();
    if files.len() != 1 {
        return None;
    }
    let file = files.first()?;
    let relative = file
        .strip_prefix(artifact)
        .ok()?
        .to_string_lossy()
        .replace('\\', "/");
    Some(format!("/{}", relative.trim_start_matches('/')))
}

fn html_attributes(tag: &str) -> Vec<(String, String)> {
    let mut attributes = Vec::new();
    let bytes = tag.as_bytes();
    let mut cursor = 0usize;
    while cursor < bytes.len() && !bytes[cursor].is_ascii_whitespace() {
        cursor += 1;
    }
    while cursor < bytes.len() {
        while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
            cursor += 1;
        }
        if cursor >= bytes.len() || bytes[cursor] == b'>' || bytes[cursor] == b'/' {
            break;
        }
        let start = cursor;
        while cursor < bytes.len()
            && !bytes[cursor].is_ascii_whitespace()
            && !matches!(bytes[cursor], b'=' | b'>' | b'/')
        {
            cursor += 1;
        }
        let name = tag[start..cursor].to_ascii_lowercase();
        while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
            cursor += 1;
        }
        if cursor >= bytes.len() || bytes[cursor] != b'=' {
            attributes.push((name, String::new()));
            continue;
        }
        cursor += 1;
        while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
            cursor += 1;
        }
        if cursor >= bytes.len() {
            break;
        }
        let value = if matches!(bytes[cursor], b'"' | b'\'') {
            let quote = bytes[cursor];
            cursor += 1;
            let start = cursor;
            while cursor < bytes.len() && bytes[cursor] != quote {
                cursor += 1;
            }
            let value = tag[start..cursor].to_owned();
            cursor = (cursor + 1).min(bytes.len());
            value
        } else {
            let start = cursor;
            while cursor < bytes.len()
                && !bytes[cursor].is_ascii_whitespace()
                && !matches!(bytes[cursor], b'>')
            {
                cursor += 1;
            }
            tag[start..cursor].to_owned()
        };
        attributes.push((name, value));
    }
    attributes
}

fn module_script_evidence_from_html(html: &Path) -> Option<(Vec<String>, usize)> {
    let source = fs::read_to_string(html).ok()?;
    let lowercase = source.to_ascii_lowercase();
    let mut modules = Vec::new();
    let mut inline_modules = 0usize;
    let mut offset = 0usize;
    while let Some(relative) = lowercase[offset..].find("<script") {
        let start = offset + relative;
        let end = lowercase[start..].find('>').map(|width| start + width)?;
        let tag = &source[start..=end];
        let attributes = html_attributes(tag);
        let type_is_module = attributes
            .iter()
            .any(|(name, value)| name == "type" && value.eq_ignore_ascii_case("module"));
        if type_is_module {
            if let Some((_, src)) = attributes.iter().find(|(name, _)| name == "src") {
                modules.push(src.split(['?', '#']).next().unwrap_or(src).to_owned());
            } else {
                inline_modules += 1;
            }
        }
        offset = end + 1;
    }
    modules.sort();
    modules.dedup();
    Some((modules, inline_modules))
}

fn html_has_module_scripts(html: &Path) -> bool {
    module_script_evidence_from_html(html)
        .is_some_and(|(modules, inline)| inline > 0 || !modules.is_empty())
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum DocumentClassification {
    StaticDocument {
        executable_scripts: usize,
        recorded_scripts: usize,
        deferred_scripts: usize,
        module_scripts: usize,
    },
    ClientApplication,
    UnsupportedStaticDocument(String, ScriptBlockers),
}

// Preserve encounter order for the primary cause and a canonical set for
// grouping. Neither needs to be recovered from prose containing guest URLs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct ScriptBlockers {
    first: Option<&'static str>,
    all: BTreeSet<&'static str>,
}

impl ScriptBlockers {
    fn insert(&mut self, code: &'static str) {
        self.first.get_or_insert(code);
        self.all.insert(code);
    }
}

#[derive(Debug, Default)]
struct DocumentScripts {
    tags: Vec<String>,
    // The first href only affects subsequent parser-inserted classic scripts.
    base: Option<(usize, String)>,
}

fn collect_script_start_tags(
    doc: &dui_core::html_parser::HtmlDocument,
    index: usize,
    source: &str,
    scripts: &mut DocumentScripts,
) {
    let node = &doc.nodes[index];
    if let dui_core::html_parser::HtmlNodeKind::Element {
        tag,
        start_tag_start,
        start_tag_end,
        ..
    } = &node.kind
    {
        if matches!(tag.as_str(), "template" | "noscript") {
            return;
        }
        if tag == "base"
            && scripts.base.is_none()
            && let Some(href) = node.attr("href")
        {
            scripts.base = Some((
                scripts.tags.len(),
                crate::remote_resources::decode_attribute(href.unwrap_or_default()),
            ));
        }
        if tag == "script" {
            scripts
                .tags
                .push(source[*start_tag_start..*start_tag_end].to_owned());
            return;
        }
    }
    for &child in &node.children {
        collect_script_start_tags(doc, child, source, scripts);
    }
}

fn html_script_start_tags(source: &str) -> Result<DocumentScripts, String> {
    let (doc, recovery) = dui_core::html_parser::parse_with_recovery(source);
    if recovery == dui_core::html_parser::HtmlRecovery::Incomplete {
        return Err("cannot parse HTML document completely".to_owned());
    }
    let mut scripts = DocumentScripts::default();
    collect_script_start_tags(&doc, 0, source, &mut scripts);
    Ok(scripts)
}

fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index] != b'%' {
            out.push(bytes[index]);
            index += 1;
            continue;
        }
        if index + 2 >= bytes.len() {
            return None;
        }
        let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).ok()?;
        let value = u8::from_str_radix(hex, 16).ok()?;
        out.push(value);
        index += 3;
    }
    String::from_utf8(out).ok()
}

pub(crate) fn valid_asset_prefix(value: &str) -> bool {
    value.len() <= 1024
        && value
            .strip_prefix('/')
            .and_then(|path| path.strip_suffix('/'))
            .is_some_and(|path| {
                path.split('/').all(|part| {
                    !matches!(part, "" | "." | "..")
                        && part
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b"-._~".contains(&b))
                })
            })
}

#[derive(Clone, Copy)]
struct ArtifactAssets<'a> {
    root: &'a Path,
    prefix: Option<&'a str>,
}

fn same_origin_script_file(
    assets: ArtifactAssets<'_>,
    base_url: &str,
    href: Option<&str>,
    src: &str,
) -> Result<Option<PathBuf>, String> {
    if src.trim().is_empty() {
        return Err("empty script src".to_owned());
    }
    let base = url::Url::parse(base_url).map_err(|error| error.to_string())?;
    let resolution_base = match href {
        Some(href) => base
            .join(href.trim())
            .map_err(|_| "invalid document base URL")?,
        None => base.clone(),
    };
    let url = resolution_base
        .join(&crate::remote_resources::decode_attribute(src))
        .map_err(|error| format!("invalid script src: {error}"))?;
    if url.origin() != base.origin() {
        return Ok(None);
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("credentialed script URL".to_owned());
    }
    let path =
        percent_decode(url.path()).ok_or_else(|| "unsupported script URL encoding".to_owned())?;
    if path.contains('\0') || path.contains('\\') {
        return Err("unsupported script URL path".to_owned());
    }
    if path
        .split('/')
        .any(|segment| segment == ".." || segment == "." && !segment.is_empty())
    {
        return Err("script URL path escapes the artifact root".to_owned());
    }
    let relative = if let Some(prefix) = assets.prefix {
        url.path()
            .strip_prefix(prefix)
            .filter(|tail| {
                !tail.is_empty()
                    && !tail.contains('%')
                    && !tail.contains("//")
                    && !tail.starts_with('/')
            })
            .ok_or_else(|| "script URL is outside the declared asset prefix".to_owned())?
    } else {
        path.trim_start_matches('/')
    };
    let candidate = assets.root.join(relative);
    let artifact = fs::canonicalize(assets.root).map_err(|error| error.to_string())?;
    let candidate = fs::canonicalize(&candidate)
        .map_err(|_| "same-origin script file is absent from the artifact root".to_owned())?;
    if candidate != artifact && candidate.starts_with(&artifact) && candidate.is_file() {
        Ok(Some(candidate))
    } else {
        Err("script URL path escapes the artifact root".to_owned())
    }
}

fn attribute_value<'a>(attributes: &'a [(String, String)], name: &str) -> Option<&'a str> {
    attributes
        .iter()
        .find(|(attribute, _)| attribute == name)
        .map(|(_, value)| value.as_str())
}

fn static_document_component(model: &SourceModel, component: &str) -> bool {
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
fn mapped_document_binding(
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

fn static_html_evidence_component(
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

fn classic_script_type(type_value: &str) -> bool {
    let essence = type_value
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    essence.is_empty()
        || matches!(
            essence.as_str(),
            "application/ecmascript"
                | "application/javascript"
                | "application/x-ecmascript"
                | "application/x-javascript"
                | "text/ecmascript"
                | "text/javascript"
                | "text/javascript1.0"
                | "text/javascript1.1"
                | "text/javascript1.2"
                | "text/javascript1.3"
                | "text/javascript1.4"
                | "text/javascript1.5"
                | "text/jscript"
                | "text/livescript"
                | "text/x-ecmascript"
                | "text/x-javascript"
        )
}

fn classify_static_document(
    model: &SourceModel,
    component: &str,
    project: &Path,
    assets: ArtifactAssets<'_>,
    html: &Path,
    base_url: &str,
    explicit_client_entry: bool,
) -> DocumentClassification {
    let artifact = assets.root;
    let document_component =
        static_document_component(model, component) || dialog::binding(model, component).is_some();
    let evidenced_static_html = static_html_evidence_component(model, component, project, html);
    if explicit_client_entry || (!document_component && !evidenced_static_html) {
        return DocumentClassification::ClientApplication;
    }
    let Ok(source) = fs::read_to_string(html) else {
        return DocumentClassification::UnsupportedStaticDocument(
            "the static document HTML is unreadable".to_owned(),
            ScriptBlockers::default(),
        );
    };
    let scripts = match html_script_start_tags(&source) {
        Ok(tags) => tags,
        Err(error) => {
            return DocumentClassification::UnsupportedStaticDocument(
                format!("static document script evidence is unavailable: {error}"),
                ScriptBlockers::default(),
            );
        }
    };
    let mut executable_scripts = 0usize;
    let mut recorded_scripts = 0usize;
    let mut deferred_scripts = 0usize;
    // This only establishes eligibility. The worker checks the whole package
    // against its own HTML bytes and records each file before running code.
    let recorded = std::cell::LazyCell::new(|| {
        let directory = artifact.join("dui-scripts");
        directory.symlink_metadata().is_ok_and(|m| m.is_dir())
            && directory
                .join(format!("{}.json", sha256_hex(source.as_bytes())))
                .symlink_metadata()
                .is_ok_and(|m| m.is_file() && m.len() <= 65536)
    });
    let mut module_scripts = 0usize;
    let mut unsupported = Vec::new();
    // Record categories where each fact is established. A script URL can
    // itself contain separators and CLI diagnostic text.
    let mut blockers = ScriptBlockers::default();
    for (index, tag) in scripts.tags.iter().enumerate() {
        let attributes = html_attributes(tag);
        let type_value = attribute_value(&attributes, "type")
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        if type_value == "module" {
            module_scripts += 1;
            continue;
        }
        if type_value == "importmap" {
            blockers.insert("script-import-map");
            unsupported.push("an import map makes the module graph unproven".to_owned());
            continue;
        }
        let classic = classic_script_type(&type_value);
        if !classic || attributes.iter().any(|(name, _)| name == "nomodule") {
            continue;
        }
        if let Some(src) = attribute_value(&attributes, "src") {
            // Scheduling attributes have no effect on inline classics.
            let unordered = attributes.iter().any(|(name, _)| name == "async");
            let deferred = !unordered && attributes.iter().any(|(name, _)| name == "defer");
            if unordered {
                blockers.insert("script-order");
                unsupported.push(
                    "an asynchronous classic script has no proven execution order".to_owned(),
                );
            }
            let href = scripts
                .base
                .as_ref()
                .filter(|(first, _)| index >= *first)
                .map(|(_, href)| href.as_str());
            match same_origin_script_file(assets, base_url, href, src) {
                Ok(Some(_)) => {
                    executable_scripts += usize::from(!unordered);
                    deferred_scripts += usize::from(deferred);
                }
                Ok(None)
                    if !unordered
                        && !deferred
                        && attribute_value(&attributes, "crossorigin")
                            .is_some_and(|v| v.eq_ignore_ascii_case("anonymous"))
                        && *recorded =>
                {
                    recorded_scripts += 1;
                    executable_scripts += 1;
                }
                Ok(None) => {
                    blockers.insert("script-origin");
                    if !unordered {
                        unsupported
                            .push(format!("script src is outside the document origin: {src}"));
                    }
                }
                Err(reason) => {
                    blockers.insert("script-file");
                    if !unordered {
                        unsupported.push(format!("script src {src}: {reason}"));
                    }
                }
            }
        } else {
            executable_scripts += 1;
        }
    }
    if (module_scripts > 0 && !evidenced_static_html)
        || module_from_client_manifest(artifact).is_some()
    {
        return DocumentClassification::ClientApplication;
    }
    if !unsupported.is_empty() {
        return DocumentClassification::UnsupportedStaticDocument(
            format!(
                "static document script evidence is unsupported: {}",
                unsupported.join("; ")
            ),
            blockers,
        );
    }
    DocumentClassification::StaticDocument {
        executable_scripts,
        recorded_scripts,
        deferred_scripts,
        module_scripts,
    }
}

fn manifest_entry_from_object(object: &Map<String, Value>, entries: &mut Vec<String>) {
    for value in object.values() {
        let Some(entry) = value.as_object() else {
            continue;
        };
        let is_entry = entry
            .get("isEntry")
            .or_else(|| entry.get("entry"))
            .and_then(Value::as_bool)
            == Some(true);
        if !is_entry {
            continue;
        }
        if let Some(file) = entry.get("file").and_then(Value::as_str)
            && file.ends_with(".js")
        {
            entries.push(file.to_owned());
        }
    }
}

fn module_from_client_manifest(artifact: &Path) -> Option<String> {
    for relative in [".vite/manifest.json", "manifest.json"] {
        let path = artifact.join(relative);
        let Ok(bytes) = fs::read(&path) else {
            continue;
        };
        let Ok(value) = serde_json::from_slice::<Value>(&bytes) else {
            continue;
        };
        let mut entries = Vec::new();
        if let Some(object) = value.as_object() {
            manifest_entry_from_object(object, &mut entries);
        }
        if let Some(object) = value.get("entries").and_then(Value::as_object) {
            manifest_entry_from_object(object, &mut entries);
        }
        entries.sort();
        entries.dedup();
        if entries.len() == 1 {
            return entries
                .first()
                .map(|file| format!("/{}", file.trim_start_matches('/')));
        }
    }
    None
}

fn module_inside_artifact(artifact: &Path, module: &str) -> bool {
    if module.starts_with("http://") || module.starts_with("https://") {
        return false;
    }
    let clean = module.split(['?', '#']).next().unwrap_or(module);
    let path = artifact.join(clean.trim_start_matches('/'));
    let (Ok(artifact), Ok(path)) = (fs::canonicalize(artifact), fs::canonicalize(&path)) else {
        return false;
    };
    path == artifact || path.starts_with(artifact)
}

pub(crate) fn normalize_route_path(raw: &str) -> String {
    let trimmed = raw.trim().split(['?', '#']).next().unwrap_or(raw).trim();
    let mut out = if trimmed.starts_with('/') {
        trimmed.to_owned()
    } else {
        format!("/{trimmed}")
    };
    while out.contains("//") {
        out = out.replace("//", "/");
    }
    while out.len() > 1 && out.ends_with('/') {
        out.pop();
    }
    if out.is_empty() { "/".to_owned() } else { out }
}

fn route_from_url(url_text: &str) -> Option<String> {
    let url = url::Url::parse(url_text).ok()?;
    if let Some(fragment) = url.fragment()
        && fragment.starts_with('/')
    {
        return Some(normalize_route_path(fragment));
    }
    Some(normalize_route_path(url.path()))
}

fn settled_route_from_execution(execution: &Value) -> Option<String> {
    let location = execution.get("location")?.as_object()?;
    if let Some(href) = location.get("href").and_then(Value::as_str)
        && let Some(route) = route_from_url(href)
    {
        return Some(route);
    }
    if let Some(hash) = location.get("hash").and_then(Value::as_str)
        && let Some(stripped) = hash.strip_prefix('#')
        && stripped.starts_with('/')
    {
        return Some(normalize_route_path(stripped));
    }
    location
        .get("pathname")
        .and_then(Value::as_str)
        .map(normalize_route_path)
}

fn route_matches_template(route: &str, template: &str) -> bool {
    let actual: Vec<&str> = route.split('/').filter(|part| !part.is_empty()).collect();
    let expected: Vec<&str> = template
        .split('/')
        .filter(|part| !part.is_empty())
        .collect();
    if actual.len() != expected.len() {
        return false;
    }
    actual.iter().zip(expected.iter()).all(|(seg, pat)| {
        let is_param = pat.starts_with(':')
            || (pat.starts_with('[') && pat.ends_with(']') && pat.len() > 2)
            || pat.starts_with('$');
        if is_param {
            !seg.is_empty()
                && !seg.starts_with(':')
                && !(seg.starts_with('[') && seg.ends_with(']'))
        } else {
            seg == pat
        }
    })
}

fn screen_matches_route(screen: &sm::Screen, route: &str) -> bool {
    if let Some(exact) = screen.route.as_deref()
        && normalize_route_path(exact) == route
    {
        return true;
    }
    if let Some(template) = screen.route_template.as_deref()
        && route_matches_template(route, template)
    {
        return true;
    }
    false
}

/// A requested route that is the source of a declared redirect chain ending at a screen of
/// the requested component. Execution requests `from`; the proof requires the document to
/// settle at `target`.
#[derive(Clone, Debug)]
struct RedirectExpectation {
    from: String,
    target: String,
    chain: Vec<String>,
    evidence: Vec<String>,
}

fn redirect_expectation(
    model: &SourceModel,
    component: &str,
    requested: &str,
) -> Result<Option<RedirectExpectation>, String> {
    let from = normalize_route_path(requested);
    match sm::resolve_redirect(model, &from) {
        sm::RedirectResolution::NotRedirect => Ok(None),
        sm::RedirectResolution::Unknown { reason, .. } => Err(format!(
            "execution-input-missing: route {from} is a declared redirect whose target is unknown: {reason}"
        )),
        sm::RedirectResolution::Screen { chain, screen } => {
            let Some(target_screen) = model.screens.iter().find(|entry| entry.id == screen) else {
                return Err(format!(
                    "execution-input-missing: redirect target screen {screen} is missing"
                ));
            };
            if target_screen.component != component {
                return Err(format!(
                    "execution-input-missing: route {from} redirects to screen {screen}, whose component is {}, not {component}",
                    target_screen.component
                ));
            }
            let evidence = chain
                .iter()
                .filter_map(|route| {
                    model
                        .redirect_edges
                        .iter()
                        .find(|edge| sm::normalize_route(&edge.from) == route.as_str())
                })
                .map(|edge| edge.evidence.clone())
                .collect();
            Ok(Some(RedirectExpectation {
                from,
                target: chain.last().cloned().unwrap_or_default(),
                chain,
                evidence,
            }))
        }
    }
}

/// The proof is bounded independently of the type-derived mock-state budget: the default
/// plus at most three applicable mock states. A larger deterministic set cannot be proven
/// on this path, so it fails closed before running an unbounded sequence.
const OBSERVED_REDIRECT_MAX_STATES: usize = 4;

struct ObservedRedirectProof {
    model: SourceModel,
    target_component: String,
    report: Value,
}

enum ObservedRedirectDecision {
    Proven(Box<ObservedRedirectProof>),
    Rejected(Value),
}

fn concrete_route_path(route: &str) -> bool {
    route.starts_with('/')
        && !route.contains(['*', '#', '?'])
        && !route.split('/').any(|segment| segment.starts_with(':'))
}

fn observed_redirect_report(
    status: &str,
    reason: Option<&str>,
    requested_route: &str,
    target_route: Option<&str>,
    state_runs: Vec<Value>,
    context: &ProbeContext,
) -> Value {
    let mut report = json!({
        "status": status,
        "requestedRoute": requested_route,
        "stateCount": state_runs.len(),
        "states": state_runs,
        "bounds": {
            "maxStates": OBSERVED_REDIRECT_MAX_STATES,
            "perStateTimeoutMs": context.timeout.as_millis(),
            "perStateMemoryCapBytes": context.memory_cap_bytes,
        },
    });
    if let Some(reason) = reason {
        report["reason"] = json!(reason);
    }
    if let Some(target_route) = target_route {
        report["targetRoute"] = json!(target_route);
    }
    if status == "proven" {
        report["evidence"] = json!("observed-all-states");
    }
    report
}

fn observed_state_runnable(inputs: Option<&Value>, state: &str, default_state: &str) -> bool {
    if state == default_state {
        return true;
    }
    inputs
        .and_then(|inputs| inputs.get("states"))
        .and_then(Value::as_object)
        .and_then(|states| states.get(state))
        .and_then(crate::source_inputs::executable_state_material)
        .is_some()
}

fn observed_navigation_entry(
    state: &str,
    requested_route: &str,
    output: Option<&Value>,
    proof_failure: Option<&str>,
    base_url: &str,
) -> Value {
    let mut entry = json!({
        "state": state,
        "requestedRoute": requested_route,
    });
    if let Some(reason) = proof_failure {
        entry["proofFailure"] = json!(reason);
    }
    let Some(output) = output else {
        entry["outcome"] = json!("failed-before-settle");
        entry["reason"] = json!("no execution output");
        return entry;
    };
    if let Some(url) = output
        .get("settledUrl")
        .and_then(Value::as_str)
        .or_else(|| output.pointer("/location/href").and_then(Value::as_str))
    {
        entry["settledUrl"] = json!(url);
    }
    let failed = output.get("settled").and_then(Value::as_bool) != Some(true)
        || structured_runtime_failure(output).is_some();
    if failed {
        entry["outcome"] = json!("failed-before-settle");
        if !entry
            .as_object()
            .is_some_and(|entry| entry.contains_key("proofFailure"))
        {
            entry["reason"] = json!("execution did not settle without a fatal error");
        }
        return entry;
    }
    let Some(settled_url) = entry.get("settledUrl").and_then(Value::as_str) else {
        entry["outcome"] = json!("unknown");
        entry["reason"] = json!("settled execution has no final URL");
        return entry;
    };
    let (Ok(base), Ok(settled)) = (url::Url::parse(base_url), url::Url::parse(settled_url)) else {
        entry["outcome"] = json!("unknown");
        entry["reason"] = json!("settled URL could not be parsed");
        return entry;
    };
    if settled.origin() != base.origin() {
        entry["outcome"] = json!("cross-origin");
        entry["reason"] = json!("navigation left the executed origin");
        return entry;
    }
    let Some(route) = settled_route_from_execution(output) else {
        entry["outcome"] = json!("unknown");
        entry["reason"] = json!("settled execution has no route");
        return entry;
    };
    entry["settledRoute"] = json!(route);
    entry["outcome"] = json!(if route == requested_route {
        "stayed"
    } else {
        "navigated"
    });
    entry
}

fn observed_state_context(
    base: &ProbeContext,
    inputs: Option<&Value>,
    state: &str,
    default_state: &str,
    forced_language: Option<&str>,
) -> ProbeContext {
    let mut context = base.clone();
    let (_selected, mut worker_input) = worker_state(inputs, Some(state));
    if let (Some(source), Some(target)) = (base.state.as_object(), worker_input.as_object_mut()) {
        for key in [
            "_duiRecordedScripts",
            "_duiDeferredScripts",
            "_duiMappedDocument",
            "_duiAssetPrefix",
            "archivedRoute",
            "virtualClock",
            "canvasFrame",
            "media",
            "executionTime",
        ] {
            if let Some(value) = source.get(key) {
                target.insert(key.to_owned(), value.clone());
            }
        }
        if let Some(remote) = source
            .get("environment")
            .and_then(Value::as_object)
            .and_then(|environment| environment.get("remoteResources"))
            && let Some(environment) = target
                .entry("environment".to_owned())
                .or_insert_with(|| json!({}))
                .as_object_mut()
        {
            environment.insert("remoteResources".into(), remote.clone());
        }
        if let Some(language) = forced_language
            && let Some(environment) = target
                .entry("environment".to_owned())
                .or_insert_with(|| json!({}))
                .as_object_mut()
        {
            environment.insert("language".into(), json!(language));
        }
    }
    context.state = worker_input;
    context.session_evidence = None;
    context.default_state = state == default_state;
    context
}

#[allow(clippy::too_many_arguments)]
fn execute_observed_state(
    base: &ProbeContext,
    model: &SourceModel,
    component: &str,
    inputs: Option<&Value>,
    state: &str,
    default_state: &str,
    forced_language: Option<&str>,
    requested_route: &str,
) -> Value {
    let context = observed_state_context(base, inputs, state, default_state, forced_language);
    match execute_probe(&context, model, component, None, "observed-state-input") {
        Ok((output, _)) => {
            observed_navigation_entry(state, requested_route, Some(&output), None, &base.base_url)
        }
        Err(failure) => observed_navigation_entry(
            state,
            requested_route,
            failure.output.as_ref(),
            Some(&failure.reason),
            &base.base_url,
        ),
    }
}

/// Execute the generated redirect-recovery candidate as one state of the deterministic
/// set. The worker input is the default execution input plus the candidate material,
/// exactly the input session recovery would execute for it.
fn execute_observed_candidate(
    base: &ProbeContext,
    model: &SourceModel,
    component: &str,
    candidate: &SessionExecutionCandidate,
    requested_route: &str,
) -> Value {
    let context = context_with_execution(base, &candidate.material);
    match execute_probe(&context, model, component, None, "observed-state-input") {
        Ok((output, _)) => observed_navigation_entry(
            &candidate.name,
            requested_route,
            Some(&output),
            None,
            &base.base_url,
        ),
        Err(failure) => observed_navigation_entry(
            &candidate.name,
            requested_route,
            failure.output.as_ref(),
            Some(&failure.reason),
            &base.base_url,
        ),
    }
}

/// The generated session state execution recovery would construct for this navigation, or
/// the declared fixture it would select. That state is deterministic for the app — the
/// same model and the same default run always produce it — so it belongs to the route's
/// deterministic state set even though no archive entry names it.
fn observed_redirect_candidate(
    inputs: Option<&Value>,
    model: &SourceModel,
    component: &str,
    context: &ProbeContext,
    default_output: &Value,
) -> Option<SessionExecutionCandidate> {
    match redirected_fixture(inputs, model, component, context, default_output) {
        RedirectedFixtureSelection::One(candidate) => Some(candidate),
        RedirectedFixtureSelection::None => {
            redirected_observed_seed(model, component, context, default_output)
        }
        RedirectedFixtureSelection::Ambiguous => None,
    }
}

fn unavailable_observed_state(state: &str, requested_route: &str, reason: &str) -> Value {
    json!({
        "state": state,
        "requestedRoute": requested_route,
        "outcome": "unavailable",
        "reason": reason,
    })
}

/// Storage keys of one execution material whose seeded value shape no compiler proof
/// backs. Response resources never appear here: derived resource mocks exist only when
/// a response shape is proven, and unproven requests stay unresolved instead. Keys whose
/// shape is unproven seed opaque deterministic strings, so a gate rejecting them says
/// nothing about the values the application actually writes.
fn unproven_material_keys(model: &SourceModel, material: &Map<String, Value>) -> Vec<String> {
    let mut out = Vec::new();
    for (field, mechanism) in [
        (
            "storage",
            dui_core::source_model::SessionReadMechanism::LocalStorage,
        ),
        (
            "sessionStorage",
            dui_core::source_model::SessionReadMechanism::SessionStorage,
        ),
        (
            "cookies",
            dui_core::source_model::SessionReadMechanism::CookieStore,
        ),
    ] {
        if let Some(values) = material.get(field).and_then(Value::as_object) {
            for key in values.keys() {
                if !session_state::storage_key_shape_proven(model, mechanism, key) {
                    out.push(format!("{field}.{key}"));
                }
            }
        }
    }
    out.sort();
    out
}

/// The seeded inputs of one deterministic-set state whose value shape is unproven. A
/// declared fixture is the project's own evidence and always counts as proven; a
/// generated state or candidate counts only when every seeded key is backed by a
/// compiler shape proof. States without execution material seed nothing.
fn observed_state_unproven_inputs(
    model: &SourceModel,
    inputs: Option<&Value>,
    state: &str,
    candidate: Option<&SessionExecutionCandidate>,
) -> Vec<String> {
    if let Some(candidate) = candidate.filter(|candidate| candidate.name == state) {
        if candidate.source == "declared" {
            return Vec::new();
        }
        return unproven_material_keys(model, &candidate.material);
    }
    let Some(state_value) = inputs
        .and_then(|inputs| inputs.get("states"))
        .and_then(Value::as_object)
        .and_then(|states| states.get(state))
    else {
        return Vec::new();
    };
    let generated = state_value.get("generated").and_then(Value::as_bool) == Some(true);
    if !generated {
        return Vec::new();
    }
    let Some(material) = crate::source_inputs::executable_state_material(state_value) else {
        return Vec::new();
    };
    unproven_material_keys(model, material)
}

fn revise_model_for_observed_redirect(
    model: &SourceModel,
    component: &str,
    source_route: &str,
    target_route: &str,
) -> Result<(SourceModel, String), String> {
    let source_route = normalize_route_path(source_route);
    let target_route = normalize_route_path(target_route);
    if !concrete_route_path(&target_route) {
        return Err("target-not-concrete".into());
    }
    let Some(component_model) = model.components.iter().find(|entry| entry.id == component) else {
        return Err("source-component-missing".into());
    };
    let removed: BTreeSet<String> = model
        .screens
        .iter()
        .filter(|screen| {
            screen
                .route
                .as_deref()
                .is_some_and(|route| sm::normalize_route(route) == source_route.as_str())
        })
        .map(|screen| screen.id.clone())
        .collect();
    if removed.is_empty() {
        return Err("source-screen-missing".into());
    }
    let mut revised = model.clone();
    revised
        .screens
        .retain(|screen| !removed.contains(&screen.id));
    for edge in &mut revised.edges {
        if let sm::EdgeTarget::Screen { screen } = &edge.to
            && removed.contains(screen)
        {
            edge.to = sm::EdgeTarget::Route {
                route: source_route.clone(),
            };
        }
    }
    revised.redirect_edges.push(sm::RedirectEdge {
        id: format!("redirect:{source_route}"),
        from: source_route.clone(),
        to: sm::RedirectTarget::Route {
            route: target_route,
        },
        origin: sm::Origin::Syntax,
        evidence: "observed-all-states".into(),
        location: component_model.location.clone(),
    });
    revised.redirect_edges.sort_by(|a, b| a.id.cmp(&b.id));
    if let Err(errors) = sm::validate(&revised) {
        return Err(format!(
            "revised-model-invalid:{}",
            errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(";")
        ));
    }
    match sm::resolve_redirect(&revised, &source_route) {
        sm::RedirectResolution::Screen { screen, .. } => {
            let target_component = revised
                .screens
                .iter()
                .find(|entry| entry.id == screen)
                .map(|target_screen| target_screen.component.clone())
                .ok_or_else(|| "target-screen-missing".to_owned())?;
            Ok((revised, target_component))
        }
        sm::RedirectResolution::NotRedirect | sm::RedirectResolution::Unknown { .. } => {
            Err("target-screen-unknown".into())
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn prove_observed_redirect(
    context: &ProbeContext,
    model: &SourceModel,
    component: &str,
    requested_route: &str,
    inputs: Option<&Value>,
    default_state: &str,
    forced_language: Option<&str>,
    initial_output: Option<&Value>,
    initial_failure: Option<&str>,
) -> ObservedRedirectDecision {
    let requested_route = normalize_route_path(requested_route);
    let mut state_names =
        crate::source_inputs::deterministic_state_names_for_route(inputs, model, component);
    // The generated or fixture-selected session state execution recovery would run for
    // this navigation belongs to the deterministic state set: it is the same for the same
    // app and model, and it is exactly the state that separates a gate from an
    // unconditional navigation. When the archive already names it, the archive definition
    // is the state and the candidate adds nothing.
    let candidate = initial_output
        .and_then(|output| observed_redirect_candidate(inputs, model, component, context, output))
        .filter(|candidate| !state_names.contains(&candidate.name));
    if let Some(candidate) = &candidate {
        let position = state_names
            .iter()
            .position(|name| name.as_str() > candidate.name.as_str())
            .unwrap_or(state_names.len());
        state_names.insert(position.max(1), candidate.name.clone());
    }
    let runnable_count = state_names
        .iter()
        .filter(|state| {
            observed_state_runnable(inputs, state, default_state)
                || candidate
                    .as_ref()
                    .is_some_and(|candidate| candidate.name.as_str() == state.as_str())
        })
        .count();
    let insufficient = runnable_count < 2;
    let over_limit = state_names.len() > OBSERVED_REDIRECT_MAX_STATES;
    let mut states = Vec::new();
    for state in &state_names {
        if state == default_state {
            states.push(observed_navigation_entry(
                state,
                &requested_route,
                initial_output,
                initial_failure,
                &context.base_url,
            ));
        } else if let Some(candidate) = candidate
            .as_ref()
            .filter(|candidate| candidate.name == *state)
        {
            if insufficient || over_limit {
                states.push(unavailable_observed_state(
                    state,
                    &requested_route,
                    "not run because the state set cannot prove a redirect",
                ));
            } else {
                states.push(execute_observed_candidate(
                    context,
                    model,
                    component,
                    candidate,
                    &requested_route,
                ));
            }
        } else if !observed_state_runnable(inputs, state, default_state) {
            states.push(unavailable_observed_state(
                state,
                &requested_route,
                "the state supplies no execution environment",
            ));
        } else if insufficient || over_limit {
            states.push(unavailable_observed_state(
                state,
                &requested_route,
                "not run because the state set cannot prove a redirect",
            ));
        } else {
            states.push(execute_observed_state(
                context,
                model,
                component,
                inputs,
                state,
                default_state,
                forced_language,
                &requested_route,
            ));
        }
    }
    // A state counts toward "every state settles at the same target" only when every
    // seeded input in it has a proven value shape: a declared fixture, or a generated
    // value backed by a compiler shape proof. An unproven opaque seed failing the app's
    // own gate says nothing about the values the application actually writes, so the
    // proof must fail closed. The per-state entries still carry their outcomes.
    let mut unproven: Vec<(String, Vec<String>)> = Vec::new();
    for (index, state) in state_names.iter().enumerate() {
        let keys = observed_state_unproven_inputs(model, inputs, state, candidate.as_ref());
        if keys.is_empty() {
            continue;
        }
        if let Some(entry) = states.get_mut(index)
            && let Some(object) = entry.as_object_mut()
        {
            object.insert("unprovenInputs".into(), json!(keys));
        }
        unproven.push((state.clone(), keys));
    }
    let reject = |reason: &str, target: Option<&str>| {
        ObservedRedirectDecision::Rejected(observed_redirect_report(
            "rejected",
            Some(reason),
            &requested_route,
            target,
            states.clone(),
            context,
        ))
    };
    if over_limit {
        return reject("state-set-limit-exceeded", None);
    }
    if insufficient {
        return reject("single-runnable-state", None);
    }
    if let Some((state, keys)) = unproven.first()
        && let Some(key) = keys.first()
    {
        return reject(
            &format!("state-input-unproven: {state}: {key} has no proven value shape"),
            None,
        );
    }
    if states
        .iter()
        .any(|state| state.get("outcome").and_then(Value::as_str) == Some("unavailable"))
    {
        return reject("state-execution-unavailable", None);
    }
    if states.iter().any(|state| {
        matches!(
            state.get("outcome").and_then(Value::as_str),
            Some("failed-before-settle" | "cross-origin" | "unknown")
        )
    }) {
        return reject("state-failed-before-settling", None);
    }
    let routes: Vec<&str> = states
        .iter()
        .filter_map(|state| state.get("settledRoute").and_then(Value::as_str))
        .collect();
    let Some(first) = routes.first().copied() else {
        return reject("state-failed-before-settling", None);
    };
    if routes.len() != states.len() || routes.iter().any(|route| *route != first) {
        return reject("states-disagree", None);
    }
    let target = normalize_route_path(first);
    if target == requested_route {
        return reject("no-navigation-observed", Some(&target));
    }
    match revise_model_for_observed_redirect(model, component, &requested_route, &target) {
        Ok((revised, target_component)) => {
            let report = observed_redirect_report(
                "proven",
                None,
                &requested_route,
                Some(&target),
                states,
                context,
            );
            ObservedRedirectDecision::Proven(Box::new(ObservedRedirectProof {
                model: revised,
                target_component,
                report,
            }))
        }
        Err(reason) => reject(&reason, Some(&target)),
    }
}

fn attach_observed_redirect_report(output: &mut Value, report: &Value) {
    output["observedRedirect"] = report.clone();
    if let Some(metrics) = output.get_mut("metrics").and_then(Value::as_object_mut) {
        metrics.insert("observedRedirect".into(), report.clone());
    }
}

/// When session recovery proves the screen of a route the default run left, the recovered
/// state stayed while the default state navigated, so the states already disagree and no
/// redirect edge can ever be recorded for the route. The all-states rule still requires
/// each state's settled route to be reported for that state. This builds that report after
/// the success: the default and recovered runs are reused, and the remaining applicable
/// archive states execute once each under the same per-run bounds, so the report names
/// every state of the route's deterministic state set.
fn report_observed_gate_states(
    context: &ProbeContext,
    model: &SourceModel,
    component: &str,
    inputs: Option<&Value>,
    forced_language: Option<&str>,
    execution_output: &mut Value,
) {
    let Some(evidence) = execution_output.get("authenticatedSession").cloned() else {
        return;
    };
    if evidence.get("redirectRecovery").and_then(Value::as_bool) != Some(true) {
        return;
    }
    let Some(recovered_state) = evidence.get("state").and_then(Value::as_str) else {
        return;
    };
    let Some(requested_route) = route_from_url(&context.base_url)
        .or_else(|| {
            execution_output
                .pointer("/routeProvenance/expectedRoute")
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .map(|route| normalize_route_path(&route))
    else {
        return;
    };
    let default_state = inputs
        .and_then(|inputs| inputs.get("defaultState"))
        .and_then(Value::as_str)
        .unwrap_or("default")
        .to_owned();
    let mut state_names =
        crate::source_inputs::deterministic_state_names_for_route(inputs, model, component);
    let recovered_in_archive = state_names.iter().any(|name| name == recovered_state);
    if !recovered_in_archive {
        let position = state_names
            .iter()
            .position(|name| name.as_str() > recovered_state)
            .unwrap_or(state_names.len());
        state_names.insert(position.max(1), recovered_state.to_owned());
    }
    let bounded = state_names.len() <= OBSERVED_REDIRECT_MAX_STATES;
    let mut states = Vec::new();
    for state in &state_names {
        if *state == default_state {
            let mut entry = json!({
                "state": state,
                "requestedRoute": requested_route,
            });
            if let Some(url) = evidence.get("defaultSettledUrl").and_then(Value::as_str) {
                entry["settledUrl"] = json!(url);
            }
            if let Some(route) = evidence.get("defaultSettledRoute").and_then(Value::as_str) {
                entry["settledRoute"] = json!(route);
                entry["outcome"] = json!(if route == requested_route {
                    "stayed"
                } else {
                    "navigated"
                });
            } else {
                entry["outcome"] = json!("unknown");
                entry["reason"] = json!("the default run's settled route was not recorded");
            }
            states.push(entry);
        } else if state == recovered_state && !recovered_in_archive {
            states.push(observed_navigation_entry(
                state,
                &requested_route,
                Some(execution_output),
                None,
                &context.base_url,
            ));
        } else if !bounded {
            states.push(unavailable_observed_state(
                state,
                &requested_route,
                "not run because the state set exceeds the report bound",
            ));
        } else if !observed_state_runnable(inputs, state, &default_state) {
            states.push(unavailable_observed_state(
                state,
                &requested_route,
                "the state supplies no execution environment",
            ));
        } else {
            states.push(execute_observed_state(
                context,
                model,
                component,
                inputs,
                state,
                &default_state,
                forced_language,
                &requested_route,
            ));
        }
    }
    let report = observed_redirect_report(
        "rejected",
        Some("states-disagree"),
        &requested_route,
        None,
        states,
        context,
    );
    attach_observed_redirect_report(execution_output, &report);
}

/// `base_url` with its route (the hash route when the URL routes by fragment, else the path)
/// replaced by `route`.
fn url_with_route(base_url: &str, route: &str) -> Option<String> {
    let mut url = url::Url::parse(base_url).ok()?;
    if url
        .fragment()
        .is_some_and(|fragment| fragment.starts_with('/'))
    {
        url.set_fragment(Some(route));
    } else {
        url.set_path(route);
        url.set_query(None);
        url.set_fragment(None);
    }
    Some(url.to_string())
}

/// The route to execute for `component`. An explicit `--execute-route` must name one of the
/// component's screens, or the source of a declared redirect that reaches one. Without it, a component that is the screen of several concrete
/// routes does not identify one screen, so execution needs the caller to choose one.
fn selected_route_for_component(
    model: &SourceModel,
    component: &str,
    requested: Option<&str>,
) -> Result<Option<String>, String> {
    if let Some(route) = requested {
        let normalized = normalize_route_path(route);
        if redirect_expectation(model, component, &normalized)?.is_some() {
            return Ok(Some(normalized));
        }
        return if model.screens.iter().any(|screen| {
            screen.component == component && screen_matches_route(screen, &normalized)
        }) {
            Ok(Some(normalized))
        } else {
            Err(format!(
                "execution-input-missing: route {route} is not a screen of component {component}"
            ))
        };
    }
    let routes: BTreeSet<&str> = model
        .screens
        .iter()
        .filter(|screen| screen.component == component)
        .filter_map(|screen| screen.route.as_deref())
        .collect();
    if routes.len() > 1 {
        return Err(format!(
            "execution-input-missing: component {component} is the screen of {} routes ({}); choose one with --execute-route",
            routes.len(),
            routes.into_iter().collect::<Vec<_>>().join(", ")
        ));
    }
    Ok(route_for_component(model, component))
}

fn route_for_component(model: &SourceModel, component: &str) -> Option<String> {
    model
        .screens
        .iter()
        .find(|screen| screen.component == component)
        .and_then(|screen| screen.route.clone().or(screen.route_template.clone()))
}

fn concrete_route_for_component(model: &SourceModel, component: &str) -> Option<String> {
    model
        .screens
        .iter()
        .find(|screen| screen.component == component && screen.route.is_some())
        .and_then(|screen| screen.route.clone())
}

fn route_template_for_component(model: &SourceModel, component: &str) -> Option<String> {
    model
        .screens
        .iter()
        .find(|screen| {
            screen.component == component
                && screen.route.is_none()
                && screen.route_template.is_some()
        })
        .and_then(|screen| screen.route_template.clone())
}

fn hash_route_url(base_url: &str) -> Option<String> {
    if base_url.contains("#/") {
        return None;
    }
    let mut url = url::Url::parse(base_url).ok()?;
    let route = normalize_route_path(url.path());
    url.set_path("/");
    url.set_query(None);
    url.set_fragment(Some(&route));
    Some(url.to_string())
}

fn absolute_base_url(url: &str) -> String {
    if url.starts_with("http://") || url.starts_with("https://") {
        url.to_owned()
    } else if url.starts_with("/#") {
        format!("https://dui.local{url}")
    } else if url.starts_with('#') {
        format!("https://dui.local/{url}")
    } else if url.starts_with('/') {
        format!("https://dui.local{url}")
    } else {
        format!("https://dui.local/{url}")
    }
}

fn absolute_route_url(route: &str, hash_routing: bool) -> String {
    let normalized = normalize_route_path(route);
    if hash_routing {
        format!("https://dui.local/#{normalized}")
    } else {
        format!("https://dui.local{normalized}")
    }
}

fn worker_state(inputs: Option<&Value>, explicit_state: Option<&str>) -> (Option<String>, Value) {
    let (_selected, environment, execution) = execution_overlay(inputs, explicit_state);
    let mut env = Map::new();
    if let Some(language) = execution
        .get("language")
        .or_else(|| environment.get("language"))
    {
        env.insert("language".into(), language.clone());
    }
    if let Some(online) = execution
        .get("navigatorOnLine")
        .or_else(|| environment.get("navigatorOnLine"))
    {
        env.insert("navigatorOnLine".into(), online.clone());
    }
    let mut storage = Map::new();
    if let Some(values) = environment.get("storage").and_then(Value::as_object) {
        merge_objects(&mut storage, values);
    }
    if let Some(values) = execution.get("storage").and_then(Value::as_object) {
        merge_objects(&mut storage, values);
    }
    env.insert("storage".into(), Value::Object(storage));
    for field in ["sessionStorage", "cookies"] {
        let mut merged = Map::new();
        if let Some(values) = environment.get(field).and_then(Value::as_object) {
            merge_objects(&mut merged, values);
        }
        if let Some(values) = execution.get(field).and_then(Value::as_object) {
            merge_objects(&mut merged, values);
        }
        env.insert(field.into(), Value::Object(merged));
    }
    let mut resources = Map::new();
    if let Some(values) = environment.get("resources").and_then(Value::as_object) {
        merge_objects(&mut resources, values);
    }
    if let Some(values) = execution.get("resources").and_then(Value::as_object) {
        merge_objects(&mut resources, values);
    }
    env.insert("resources".into(), Value::Object(resources));
    let mut state = Map::new();
    state.insert("environment".into(), Value::Object(env));
    if let Some(slots) =
        layered_state(inputs, explicit_state).and_then(|(_, entry)| entry.get("slots").cloned())
    {
        state.insert("slots".into(), slots);
    }
    if let Some(boot) = execution.get("bootData").and_then(Value::as_object) {
        merge_objects(&mut state, boot);
    }
    (
        selected_state_name(inputs, explicit_state),
        Value::Object(state),
    )
}

fn literal(value: Value) -> Value {
    json!({"kind":"literal","value":value})
}

fn inline_style(style: &str) -> Option<Value> {
    let mut properties = Map::new();
    for part in dui_css::split_declarations(style) {
        let Some((key, value)) = part.split_once(':') else {
            continue;
        };
        let key = key.trim();
        let Some(key) = dui_css::supports::declaration_property_name(key) else {
            continue;
        };
        let value = value.trim();
        if key.is_empty() || value.is_empty() {
            continue;
        }
        properties.insert(key, literal(Value::String(value.to_owned())));
    }
    (!properties.is_empty()).then(|| json!({"kind":"object","properties":properties}))
}

fn relative_source_file(file: &str, project: Option<&Path>) -> String {
    let path = Path::new(file);
    if let Some(project) = project
        && let Ok(relative) = path.strip_prefix(project)
    {
        return relative.to_string_lossy().replace('\\', "/");
    }
    file.to_owned()
}

fn location_for(
    provenance: Option<&Map<String, Value>>,
    project: Option<&Path>,
    model_files: &std::collections::BTreeSet<&str>,
) -> Value {
    if let Some(original) = provenance
        .and_then(|value| value.get("original"))
        .and_then(Value::as_object)
        && let (Some(file), Some(line), Some(column)) = (
            original.get("file").and_then(Value::as_str),
            original.get("line").and_then(Value::as_u64),
            original.get("column").and_then(Value::as_u64),
        )
    {
        let candidate = relative_source_file(file, project);
        if model_files.contains(candidate.as_str()) {
            return json!({
                "file": candidate,
                "line": line,
                "column": column,
                "start": 0,
                "end": 0,
            });
        }
    }
    json!({"file":"browserless-dom.json","line":1,"column":1,"start":0,"end":0})
}

fn rewrite_url_value(value: &str, base_url: &str) -> String {
    let Ok(base) = url::Url::parse(base_url) else {
        return value.to_owned();
    };
    if let Ok(parsed) = url::Url::parse(value)
        && parsed.origin() == base.origin()
    {
        return parsed.path().to_owned();
    }
    value.to_owned()
}

/// Explicit asset binding forbids retrying a missing image from the project source tree.
pub(crate) const EXECUTED_ASSET_PREFIX_PROP: &str = "data-dui-asset-prefix";
/// The same-origin path the executor loaded an image from (see `ExecutedDocument`).
pub(crate) const EXECUTED_IMAGE_PATH_PROP: &str = "data-dui-image-path";

fn same_origin_path(value: &str, base_url: &str) -> Option<String> {
    let base = url::Url::parse(base_url).ok()?;
    let parsed = url::Url::parse(value).ok()?;
    (parsed.origin() == base.origin()).then(|| parsed.path().to_owned())
}

fn execution_image_evidence(execution: &Value) -> std::collections::BTreeMap<String, Value> {
    execution
        .get("images")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|image| Some((image.get("xpath")?.as_str()?.to_owned(), image.clone())))
        .collect()
}

fn execution_canvas_evidence(execution: &Value) -> std::collections::BTreeMap<String, Value> {
    execution
        .get("canvases")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|canvas| Some((canvas.get("xpath")?.as_str()?.to_owned(), canvas.clone())))
        .collect()
}

/// Observed form-control IDL state from the settled DOM, keyed by the executor's field name.
/// Each field becomes `data-dui-control-<name>` with its value and
/// `data-dui-control-<name>-source` with `markup` or `property`.
const CONTROL_STATE_PROPS: [(&str, &str); 5] = [
    ("value", "data-dui-control-value"),
    ("checked", "data-dui-control-checked"),
    ("indeterminate", "data-dui-control-indeterminate"),
    ("selected", "data-dui-control-selected"),
    ("selectedIndex", "data-dui-control-selected-index"),
];

const POPOVER_OPEN_PROP: &str = "data-dui-popover-open";
/// Marks the dialog that execution saw `showModal()` open, which `:modal` matches.
const DIALOG_MODAL_PROP: &str = "data-dui-dialog-modal";

/// The top-layer state props only execution may write.
fn reserved_popover_prop(name: &str) -> bool {
    name.eq_ignore_ascii_case(POPOVER_OPEN_PROP) || name.eq_ignore_ascii_case(DIALOG_MODAL_PROP)
}

/// Settled popover visibility from the browserless executor. Only a boolean
/// worker observation is an open/closed answer. An executed element carrying
/// `popover` without that observation is unknown rather than silently closed;
/// markup attributes cannot spoof any of these reserved values.
fn insert_popover_state_props(
    props: &mut Map<String, Value>,
    popover: Option<&Value>,
    has_popover_attribute: bool,
) {
    let observed = popover
        .and_then(Value::as_object)
        .and_then(|popover| popover.get("open"))
        .and_then(Value::as_bool);
    let value = match observed {
        Some(open) => open.to_string(),
        None if has_popover_attribute => "unknown".to_owned(),
        None => return,
    };
    props.insert(POPOVER_OPEN_PROP.into(), literal(Value::String(value)));
}

fn insert_control_state_props(props: &mut Map<String, Value>, control: &Map<String, Value>) {
    for (field, prop) in CONTROL_STATE_PROPS {
        let Some(entry) = control.get(field).and_then(Value::as_object) else {
            continue;
        };
        let Some(source) = entry
            .get("source")
            .and_then(Value::as_str)
            .filter(|source| matches!(*source, "markup" | "property"))
        else {
            continue;
        };
        let value = match entry.get("value") {
            Some(Value::String(text)) => text.clone(),
            Some(Value::Bool(flag)) => flag.to_string(),
            Some(Value::Number(number)) => number.to_string(),
            _ => continue,
        };
        props.insert(prop.into(), literal(Value::String(value)));
        props.insert(
            format!("{prop}-source"),
            literal(Value::String(source.to_owned())),
        );
    }
}

// Only worker observations may populate these literal props. HTML attribute
// names are case-insensitive, including when static evidence is reattached.
const SCROLL_STATE_PROPS: [(&str, &str); 4] = [
    ("left", "data-dui-scroll-left"),
    ("top", "data-dui-scroll-top"),
    ("maxLeft", "data-dui-scroll-max-left"),
    ("maxTop", "data-dui-scroll-max-top"),
];

fn reserved_scroll_prop(name: &str) -> bool {
    SCROLL_STATE_PROPS
        .iter()
        .any(|(_, prop)| name.eq_ignore_ascii_case(prop))
}

fn insert_scroll_state_props(props: &mut Map<String, Value>, scroll: &Map<String, Value>) {
    let [Some(left), Some(top), Some(max_left), Some(max_top)] =
        SCROLL_STATE_PROPS.map(|(field, _)| {
            scroll
                .get(field)
                .and_then(Value::as_f64)
                .filter(|n| n.is_finite() && *n >= 0.0)
        })
    else {
        return;
    };
    if left > max_left || top > max_top || (left == 0.0 && top == 0.0) {
        return;
    }
    for ((_, prop), value) in SCROLL_STATE_PROPS
        .into_iter()
        .zip([left, top, max_left, max_top])
    {
        props.insert(prop.into(), literal(Value::String(value.to_string())));
    }
}

fn convert_node(
    node: &Value,
    next_id: &mut u64,
    project: Option<&Path>,
    base_url: &str,
    images: &std::collections::BTreeMap<String, Value>,
    canvases: &std::collections::BTreeMap<String, Value>,
    model_files: &std::collections::BTreeSet<&str>,
) -> Option<Value> {
    match node.get("kind").and_then(Value::as_str) {
        Some("text") => {
            let text = node
                .get("value")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if text.is_empty() {
                return None;
            }
            *next_id += 1;
            Some(json!({
                "kind":"text",
                "id":format!("runtime-dom@{next_id}"),
                "parts":[literal(Value::String(text.to_owned()))],
                "location":location_for(None, project, model_files),
            }))
        }
        Some("element") => {
            *next_id += 1;
            // Reserve the parent ID before converting its descendants.
            let element_id = *next_id;
            let provenance = node.get("provenance").and_then(Value::as_object);
            let mut props = Map::new();
            let mut drawing = None;
            if let Some(xpath) = node.get("xpath").and_then(Value::as_str) {
                props.insert(
                    "data-dui-execution-xpath".into(),
                    literal(Value::String(xpath.to_owned())),
                );
                if node.get("tag").and_then(Value::as_str) == Some("img")
                    && let Some(image) = images.get(xpath).and_then(Value::as_object)
                {
                    if let Some(status) = image.get("status").and_then(Value::as_str) {
                        props.insert(
                            "data-dui-image-status".into(),
                            literal(Value::String(status.to_owned())),
                        );
                    }
                    if let Some(intersection) = image.get("intersection").and_then(Value::as_str)
                        && intersection != "not-applicable"
                    {
                        props.insert(
                            "data-dui-lazy-intersection".into(),
                            literal(Value::String(intersection.to_owned())),
                        );
                    }
                    if image.get("status").and_then(Value::as_str) == Some("loaded") {
                        for (source, prop) in [
                            ("naturalWidth", "intrinsicWidth"),
                            ("naturalHeight", "intrinsicHeight"),
                            // Only an image that is not stored upright states it.
                            ("orientation", "intrinsicOrientation"),
                        ] {
                            if let Some(value) = image.get(source).and_then(Value::as_f64)
                                && value > 0.0
                            {
                                props.insert(
                                    prop.into(),
                                    literal(Value::Number(
                                        if value.fract() == 0.0 && value <= u64::MAX as f64 {
                                            Number::from(value as u64)
                                        } else {
                                            Number::from_f64(value)
                                                .expect("positive finite image dimension")
                                        },
                                    )),
                                );
                            }
                        }
                    }
                    if let Some(reason) = image.get("reason").and_then(Value::as_str) {
                        props.insert(
                            "data-dui-image-reason".into(),
                            literal(Value::String(reason.to_owned())),
                        );
                    }
                    // The executor resolved and loaded this URL against the document base;
                    // a same-origin one is a path into the served build output.
                    let served_path = if let Some(prefix) = image.get("assetPrefix") {
                        props.insert(EXECUTED_ASSET_PREFIX_PROP.into(), literal(prefix.clone()));
                        // Only an actual local-file load can establish a materializable path.
                        image
                            .get("servedPath")
                            .and_then(Value::as_str)
                            .map(str::to_owned)
                    } else {
                        image
                            .get("url")
                            .and_then(Value::as_str)
                            .and_then(|url| same_origin_path(url, base_url))
                    };
                    if let Some(path) = served_path {
                        props.insert(
                            EXECUTED_IMAGE_PATH_PROP.into(),
                            literal(Value::String(path)),
                        );
                    }
                }
                if node.get("tag").and_then(Value::as_str) == Some("canvas") {
                    let canvas = canvases.get(xpath).and_then(Value::as_object);
                    let status = canvas
                        .and_then(|entry| entry.get("status"))
                        .and_then(Value::as_str)
                        .unwrap_or("unrenderable");
                    let reason = canvas
                        .and_then(|entry| entry.get("reason"))
                        .and_then(Value::as_str)
                        .unwrap_or("canvas drawing not rasterized");
                    props.insert(
                        "data-dui-canvas-status".into(),
                        literal(Value::String(status.to_owned())),
                    );
                    if status == "recorded"
                        && let Some(frame) = canvas.and_then(|entry| entry.get("frame"))
                    {
                        props.insert("data-dui-canvas-frame".into(), literal(frame.clone()));
                        drawing = canvas_drawing::drawing(frame)
                            .ok()
                            .and_then(|drawing| serde_json::to_value(drawing).ok());
                    } else {
                        props.insert(
                            "data-dui-canvas-reason".into(),
                            literal(Value::String(reason.to_owned())),
                        );
                    }
                    if let Some(context_type) = canvas
                        .and_then(|entry| entry.get("contextType"))
                        .and_then(Value::as_str)
                    {
                        props.insert(
                            "data-dui-canvas-context".into(),
                            literal(Value::String(context_type.to_owned())),
                        );
                    }
                    if let Some(frame_unavailable) = canvas
                        .and_then(|entry| entry.get("frameUnavailable"))
                        .and_then(Value::as_str)
                    {
                        props.insert(
                            "data-dui-canvas-frame-unavailable".into(),
                            literal(Value::String(frame_unavailable.to_owned())),
                        );
                    }
                    if let Some(total_calls) = canvas
                        .and_then(|entry| entry.get("calls"))
                        .and_then(|calls| calls.get("total"))
                        .and_then(Value::as_u64)
                        && total_calls > 0
                    {
                        props.insert(
                            "data-dui-canvas-calls".into(),
                            literal(Value::String(total_calls.to_string())),
                        );
                    }
                    if let Some(unsupported) = canvas
                        .and_then(|entry| entry.get("unsupportedContextRequests"))
                        .and_then(Value::as_array)
                    {
                        let joined = unsupported
                            .iter()
                            .filter_map(Value::as_str)
                            .collect::<Vec<_>>()
                            .join(",");
                        if !joined.is_empty() {
                            props.insert(
                                "data-dui-canvas-unsupported-contexts".into(),
                                literal(Value::String(joined)),
                            );
                        }
                    }
                }
            }
            if node.get("timeDependent").and_then(Value::as_bool) == Some(true) {
                props.insert(
                    "data-dui-time-dependent".into(),
                    literal(Value::String("timer".to_owned())),
                );
            }
            if let Some(measurement) = node.get("measurement").and_then(Value::as_object)
                && measurement.get("status").and_then(Value::as_str) == Some("unresolved")
            {
                props.insert(
                    "data-dui-measurement".into(),
                    literal(Value::String("unresolved".to_owned())),
                );
                if let Some(reads) = measurement.get("reads").and_then(Value::as_array) {
                    let reads = reads
                        .iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join(",");
                    props.insert(
                        "data-dui-measurement-reads".into(),
                        literal(Value::String(reads)),
                    );
                }
            }
            let mut has_popover_attribute = false;
            if let Some(attributes) = node.get("attributes").and_then(Value::as_object) {
                for (name, value) in attributes {
                    if name.eq_ignore_ascii_case("popover") {
                        has_popover_attribute = true;
                    }
                    if name == "style"
                        || name.eq_ignore_ascii_case("data-dui-execution-xpath")
                        || name.eq_ignore_ascii_case(RUNTIME_INLINE_STYLE_PROP)
                        || reserved_scroll_prop(name)
                        || reserved_popover_prop(name)
                        || (node.get("tag").and_then(Value::as_str) == Some("canvas")
                            && name.starts_with("data-dui-canvas-"))
                    {
                        continue;
                    }
                    let value = value.as_str().unwrap_or_default();
                    let value = if matches!(name.as_str(), "src" | "href" | "action" | "poster") {
                        rewrite_url_value(value, base_url)
                    } else {
                        value.to_owned()
                    };
                    props.insert(name.clone(), literal(Value::String(value)));
                }
                if let Some(raw_style) = attributes.get("style").and_then(Value::as_str) {
                    props.insert(
                        RUNTIME_INLINE_STYLE_PROP.into(),
                        literal(Value::String(raw_style.to_owned())),
                    );
                    if let Some(style) = inline_style(raw_style) {
                        props.insert("style".into(), style);
                    }
                }
            }
            if let Some(control) = node.get("control").and_then(Value::as_object) {
                insert_control_state_props(&mut props, control);
            }
            insert_popover_state_props(&mut props, node.get("popover"), has_popover_attribute);
            if let Some(scroll) = node.get("scroll").and_then(Value::as_object) {
                insert_scroll_state_props(&mut props, scroll);
            }
            let label = provenance
                .and_then(|value| value.get("label"))
                .and_then(Value::as_str)
                .unwrap_or("unmapped-runtime");
            let confidence = provenance
                .and_then(|value| value.get("confidence"))
                .and_then(Value::as_str)
                .unwrap_or("none");
            props.insert(
                "data-dui-provenance".into(),
                literal(Value::String(label.to_owned())),
            );
            props.insert(
                "data-dui-provenance-confidence".into(),
                literal(Value::String(confidence.to_owned())),
            );
            let source = provenance
                .and_then(|value| value.get("original"))
                .or_else(|| provenance.and_then(|value| value.get("generated")))
                .and_then(Value::as_object)
                .and_then(|value| {
                    match (
                        value.get("file").and_then(Value::as_str),
                        value.get("line").and_then(Value::as_u64),
                        value.get("column").and_then(Value::as_u64),
                    ) {
                        (Some(file), Some(line), Some(column)) => Some(format!(
                            "{}:{line}:{column}",
                            relative_source_file(file, project)
                        )),
                        _ => None,
                    }
                });
            if let Some(source) = source {
                props.insert(
                    "data-dui-provenance-source".into(),
                    literal(Value::String(source)),
                );
            }
            let children = node
                .get("children")
                .and_then(Value::as_array)
                .map(|children| {
                    children
                        .iter()
                        .filter_map(|child| {
                            convert_node(
                                child,
                                next_id,
                                project,
                                base_url,
                                images,
                                canvases,
                                model_files,
                            )
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            let mut element = json!({
                "kind":"element",
                "id":format!("runtime-dom@{element_id}"),
                "tag":node.get("tag").and_then(Value::as_str).unwrap_or("div"),
                "props":props,
                "propSources":json!([]),
                "classEvidence":json!(null),
                "children":children,
                "location":location_for(provenance, project, model_files),
            });
            if let (Some(drawing), Some(fields)) = (drawing, element.as_object_mut()) {
                fields.insert("drawing".into(), drawing);
            }
            Some(element)
        }
        _ => None,
    }
}

fn report_node_has_model_content(node: &Value) -> bool {
    match node.get("kind").and_then(Value::as_str) {
        Some("element") => true,
        Some("text") => node
            .get("value")
            .and_then(Value::as_str)
            .is_some_and(|value| !value.is_empty()),
        _ => false,
    }
}

fn visible_report_children(children: &[Value]) -> Vec<&Value> {
    children
        .iter()
        .filter(|child| report_node_has_model_content(child))
        .collect()
}

fn strip_shadow_source_provenance(converted: &mut Value) {
    if let Some(props) = converted.get_mut("props").and_then(Value::as_object_mut) {
        props.remove("data-dui-provenance-source");
        props.insert(
            "data-dui-provenance".into(),
            literal(Value::String("unmapped-runtime".to_owned())),
        );
        props.insert(
            "data-dui-provenance-confidence".into(),
            literal(Value::String("none".to_owned())),
        );
    }
}

fn collect_shadow_path_ids(
    raw: &Value,
    converted: &Value,
    paths: &mut BTreeMap<String, String>,
) -> Result<(), String> {
    if raw.get("kind").and_then(Value::as_str) != Some("element") {
        return Ok(());
    }
    let path = raw
        .get("shadowPath")
        .and_then(Value::as_str)
        .ok_or_else(shadow_evidence_invalid)?;
    let id = converted
        .get("id")
        .and_then(Value::as_str)
        .ok_or_else(shadow_evidence_invalid)?;
    if paths.insert(path.to_owned(), id.to_owned()).is_some() {
        return Err(shadow_evidence_invalid());
    }
    let raw_children = raw
        .get("children")
        .and_then(Value::as_array)
        .ok_or_else(shadow_evidence_invalid)?;
    let visible = visible_report_children(raw_children);
    let converted_children = converted
        .get("children")
        .and_then(Value::as_array)
        .ok_or_else(shadow_evidence_invalid)?;
    if visible.len() != converted_children.len() {
        return Err(shadow_evidence_invalid());
    }
    for (raw_child, converted_child) in visible.into_iter().zip(converted_children) {
        collect_shadow_path_ids(raw_child, converted_child, paths)?;
    }
    Ok(())
}

fn convert_shadow_stylesheet(
    sheet: &Value,
    path_ids: &BTreeMap<String, String>,
) -> Result<Value, String> {
    let object = sheet.as_object().ok_or_else(shadow_evidence_invalid)?;
    let mut out = Map::new();
    let kind = shadow_string(object, "kind").ok_or_else(shadow_evidence_invalid)?;
    out.insert("kind".into(), Value::String(kind.to_owned()));
    if let Some(owner_path) = object.get("ownerPath").and_then(Value::as_str) {
        let owner = path_ids
            .get(owner_path)
            .ok_or_else(shadow_evidence_invalid)?;
        out.insert("owner".into(), Value::String(owner.clone()));
    }
    if let Some(href) = object.get("href").and_then(Value::as_str) {
        out.insert("href".into(), Value::String(href.to_owned()));
    }
    if let Some(media) = object.get("media").and_then(Value::as_str)
        && !media.is_empty()
    {
        out.insert("media".into(), Value::String(media.to_owned()));
    }
    out.insert(
        "disabled".into(),
        Value::Bool(
            object
                .get("disabled")
                .and_then(Value::as_bool)
                .ok_or_else(shadow_evidence_invalid)?,
        ),
    );
    out.insert(
        "status".into(),
        Value::String(
            shadow_string(object, "status")
                .ok_or_else(shadow_evidence_invalid)?
                .to_owned(),
        ),
    );
    if let Some(css_text) = object.get("cssText").and_then(Value::as_str) {
        out.insert("cssText".into(), Value::String(css_text.to_owned()));
    }
    if let Some(reason) = object.get("reason").and_then(Value::as_str) {
        out.insert("reason".into(), Value::String(reason.to_owned()));
    }
    Ok(Value::Object(out))
}

struct ShadowConvertCtx<'a> {
    project: Option<&'a Path>,
    base_url: &'a str,
    images: &'a std::collections::BTreeMap<String, Value>,
    canvases: &'a std::collections::BTreeMap<String, Value>,
    model_files: &'a std::collections::BTreeSet<&'a str>,
}

fn convert_shadow_boundary(
    boundary: &Value,
    light_ids: &BTreeMap<u64, String>,
    next_id: &mut u64,
    ctx: &ShadowConvertCtx<'_>,
) -> Result<Value, String> {
    let ShadowConvertCtx {
        project,
        base_url,
        images,
        canvases,
        model_files,
    } = *ctx;
    let object = boundary.as_object().ok_or_else(shadow_evidence_invalid)?;
    let mut out = Map::new();
    for key in ["version", "mode", "slotAssignment", "projection"] {
        out.insert(
            key.into(),
            object
                .get(key)
                .cloned()
                .ok_or_else(shadow_evidence_invalid)?,
        );
    }
    if let Some(cause) = object.get("omittedCause") {
        out.insert("omittedCause".into(), cause.clone());
    }
    if let Some(reason) = object.get("reason").and_then(Value::as_str) {
        out.insert("reason".into(), Value::String(reason.to_owned()));
    }
    if object.get("projection").and_then(Value::as_str) == Some("omitted") {
        return Ok(Value::Object(out));
    }

    let raw_children = object
        .get("children")
        .and_then(Value::as_array)
        .ok_or_else(shadow_evidence_invalid)?;
    let mut children = Vec::new();
    for raw_child in raw_children {
        if !report_node_has_model_content(raw_child) {
            continue;
        }
        let mut converted = convert_node(
            raw_child,
            next_id,
            project,
            base_url,
            images,
            canvases,
            model_files,
        )
        .ok_or_else(shadow_evidence_invalid)?;
        attach_shadow_roots(raw_child, &mut converted, next_id, ctx, true)?;
        children.push((raw_child, converted));
    }

    let mut path_ids = BTreeMap::new();
    for (raw_child, converted) in &children {
        collect_shadow_path_ids(raw_child, converted, &mut path_ids)?;
    }

    let slots = object
        .get("slotAssignments")
        .and_then(Value::as_array)
        .ok_or_else(shadow_evidence_invalid)?;
    let mut converted_slots = Vec::new();
    for slot in slots {
        let slot_object = slot.as_object().ok_or_else(shadow_evidence_invalid)?;
        let path = shadow_string(slot_object, "path").ok_or_else(shadow_evidence_invalid)?;
        let slot_id = path_ids.get(path).ok_or_else(shadow_evidence_invalid)?;
        let assigned = slot_object
            .get("assigned")
            .and_then(Value::as_array)
            .ok_or_else(shadow_evidence_invalid)?;
        let mut converted_assigned = Vec::new();
        for entry in assigned {
            let entry_object = entry.as_object().ok_or_else(shadow_evidence_invalid)?;
            let kind = shadow_string(entry_object, "kind").ok_or_else(shadow_evidence_invalid)?;
            let index =
                shadow_u64(entry_object, "lightIndex").ok_or_else(shadow_evidence_invalid)?;
            let mut converted_entry = Map::new();
            converted_entry.insert("kind".into(), Value::String(kind.to_owned()));
            if let Some(node_id) = light_ids.get(&index) {
                converted_entry.insert("node".into(), Value::String(node_id.clone()));
            } else if kind == "element" {
                return Err(shadow_evidence_invalid());
            }
            converted_assigned.push(Value::Object(converted_entry));
        }
        converted_slots.push(json!({
            "slot": slot_id,
            "name": shadow_string(slot_object, "name").ok_or_else(shadow_evidence_invalid)?,
            "assigned": converted_assigned,
        }));
    }

    let sheets = object
        .get("styleSheets")
        .and_then(Value::as_array)
        .ok_or_else(shadow_evidence_invalid)?;
    let mut converted_sheets = Vec::new();
    for sheet in sheets {
        converted_sheets.push(convert_shadow_stylesheet(sheet, &path_ids)?);
    }

    out.insert(
        "children".into(),
        Value::Array(
            children
                .into_iter()
                .map(|(_, converted)| converted)
                .collect(),
        ),
    );
    out.insert("slots".into(), Value::Array(converted_slots));
    out.insert("styleSheets".into(), Value::Array(converted_sheets));
    Ok(Value::Object(out))
}

fn attach_shadow_roots(
    raw: &Value,
    converted: &mut Value,
    next_id: &mut u64,
    ctx: &ShadowConvertCtx<'_>,
    in_shadow: bool,
) -> Result<(), String> {
    if in_shadow {
        strip_shadow_source_provenance(converted);
    }
    if raw.get("kind").and_then(Value::as_str) != Some("element") {
        return Ok(());
    }
    let mut light_ids = BTreeMap::new();
    if let Some(raw_children) = raw.get("children").and_then(Value::as_array) {
        let visible = visible_report_children(raw_children);
        let converted_ids = converted
            .get("children")
            .and_then(Value::as_array)
            .ok_or_else(shadow_evidence_invalid)?
            .iter()
            .filter_map(|child| child.get("id").and_then(Value::as_str).map(str::to_owned))
            .collect::<Vec<_>>();
        if visible.len() != converted_ids.len() {
            return Err(shadow_evidence_invalid());
        }
        for (raw_child, converted_id) in visible.iter().zip(converted_ids.iter()) {
            if let Some(index) = raw_child.get("childIndex").and_then(Value::as_u64) {
                light_ids.insert(index, converted_id.clone());
            }
        }
        if let Some(converted_children) =
            converted.get_mut("children").and_then(Value::as_array_mut)
        {
            for (position, converted_child) in converted_children.iter_mut().enumerate() {
                attach_shadow_roots(visible[position], converted_child, next_id, ctx, in_shadow)?;
            }
        }
    }
    if let Some(boundary) = raw.get("shadowBoundary") {
        let converted_boundary = convert_shadow_boundary(boundary, &light_ids, next_id, ctx)?;
        converted
            .as_object_mut()
            .ok_or_else(shadow_evidence_invalid)?
            .insert("shadowRoot".into(), converted_boundary);
    }
    Ok(())
}

fn append_file_if_missing(files: &mut Vec<sm::SourceFile>, execution_bytes: &[u8]) {
    const PATH: &str = "browserless-dom.json";
    if files.iter().any(|file| file.path == PATH) {
        return;
    }
    let index = files
        .iter()
        .position(|file| file.path.as_str() > PATH)
        .unwrap_or(files.len());
    files.insert(
        index,
        sm::SourceFile {
            path: PATH.to_owned(),
            language: sm::Language::Html,
            sha256: format!("{:x}", Sha256::digest(execution_bytes)),
            imports: Vec::new(),
        },
    );
}

fn normalized_evidence_file(file: &str, project: Option<&Path>) -> String {
    let mut text = file.replace('\\', "/");
    if let Some(project) = project {
        let mut prefixes = vec![project.to_string_lossy().replace('\\', "/")];
        if let Ok(canonical) = fs::canonicalize(project) {
            prefixes.push(canonical.to_string_lossy().replace('\\', "/"));
        }
        for prefix in prefixes {
            let prefix = prefix.trim_end_matches('/');
            if text == prefix {
                return String::new();
            }
            if let Some(stripped) = text.strip_prefix(&format!("{prefix}/")) {
                text = stripped.to_owned();
                break;
            }
        }
    }
    text.trim_start_matches("./")
        .trim_start_matches('/')
        .to_owned()
}

fn normalized_model_file(file: &str, project: Option<&Path>) -> String {
    let raw = file.replace('\\', "/");
    let Some(project) = project else {
        return raw.trim_start_matches("./").to_owned();
    };
    if project.join(&raw).is_file() {
        return raw.trim_start_matches("./").to_owned();
    }
    let project_text = project.to_string_lossy().replace('\\', "/");
    let mut best: Option<String> = None;
    let parts: Vec<&str> = project_text
        .split('/')
        .filter(|part| !part.is_empty())
        .collect();
    for width in 1..=parts.len().min(4) {
        let suffix = parts[parts.len() - width..].join("/");
        if raw == suffix {
            best = Some(String::new());
        } else if let Some(stripped) = raw.strip_prefix(&format!("{suffix}/")) {
            best = Some(stripped.to_owned());
        }
    }
    best.unwrap_or(raw).trim_start_matches("./").to_owned()
}

fn source_path_in_project(
    project: Option<&Path>,
    location: &dui_core::source_model::Location,
) -> Option<PathBuf> {
    let project = project?;
    let direct = project.join(&location.file);
    if direct.is_file() {
        return Some(direct);
    }
    let normalized = normalized_model_file(&location.file, Some(project));
    let path = project.join(normalized);
    path.is_file().then_some(path)
}

fn location_end_line(project: Option<&Path>, location: &dui_core::source_model::Location) -> u32 {
    let Some(path) = source_path_in_project(project, location) else {
        return location.line;
    };
    let Ok(bytes) = fs::read(path) else {
        return location.line;
    };
    let start = (location.start as usize).min(bytes.len());
    let end = (location.end as usize).min(bytes.len()).max(start);
    location.line
        + bytes[start..end]
            .iter()
            .filter(|byte| **byte == b'\n')
            .count() as u32
}

fn source_map_matches(
    provenance: &Map<String, Value>,
    location: &dui_core::source_model::Location,
    end_line: u32,
    project: Option<&Path>,
) -> bool {
    let Some(original) = provenance.get("original").and_then(Value::as_object) else {
        return false;
    };
    let (Some(file), Some(line)) = (
        original.get("file").and_then(Value::as_str),
        original.get("line").and_then(Value::as_u64),
    ) else {
        return false;
    };
    normalized_evidence_file(file, project) == normalized_model_file(&location.file, project)
        && line >= u64::from(location.line)
        && line <= u64::from(end_line)
}

fn data_source_location(value: &str) -> Option<(&str, u64)> {
    let (before_column, column) = value.rsplit_once(':')?;
    if column.parse::<u64>().is_err() {
        return None;
    }
    let (file, line) = before_column.rsplit_once(':')?;
    Some((file, line.parse::<u64>().ok()?))
}

fn component_name_is_unique(model: &SourceModel, component: &str) -> bool {
    let Some(component) = model.components.iter().find(|entry| entry.id == component) else {
        return false;
    };
    model
        .components
        .iter()
        .filter(|entry| entry.name == component.name)
        .count()
        == 1
}

fn component_marker_matches(
    provenance: &Map<String, Value>,
    model: &SourceModel,
    component_id: &str,
) -> bool {
    let Some(marker) = provenance.get("marker").and_then(Value::as_object) else {
        return false;
    };
    if marker.get("distance").and_then(Value::as_u64) != Some(0) {
        return false;
    }
    let (Some(attribute), Some(value)) = (
        marker.get("attribute").and_then(Value::as_str),
        marker.get("value").and_then(Value::as_str),
    ) else {
        return false;
    };
    let Some(component) = model
        .components
        .iter()
        .find(|entry| entry.id == component_id)
    else {
        return false;
    };
    matches!(attribute, "data-dui-component" | "data-component")
        && (value == component.id
            || value == format!("{}#{}", component.location.file, component.name)
            || (component_name_is_unique(model, component_id) && value == component.name))
}

fn marker_matches(
    provenance: &Map<String, Value>,
    model: &SourceModel,
    component_id: &str,
    location: &dui_core::source_model::Location,
    end_line: u32,
    project: Option<&Path>,
) -> bool {
    let Some(marker) = provenance.get("marker").and_then(Value::as_object) else {
        return false;
    };
    if marker.get("distance").and_then(Value::as_u64) != Some(0) {
        return false;
    }
    let (Some(attribute), Some(value)) = (
        marker.get("attribute").and_then(Value::as_str),
        marker.get("value").and_then(Value::as_str),
    ) else {
        return false;
    };
    let Some(component) = model
        .components
        .iter()
        .find(|entry| entry.id == component_id)
    else {
        return false;
    };
    if matches!(attribute, "data-dui-component" | "data-component") {
        return value == component.id
            || value == format!("{}#{}", component.location.file, component.name)
            || (component_name_is_unique(model, component_id) && value == component.name);
    }
    if attribute == "data-source"
        && let Some((file, line)) = data_source_location(value)
    {
        return normalized_evidence_file(file, project)
            == normalized_model_file(&location.file, project)
            && line >= u64::from(location.line)
            && line <= u64::from(end_line);
    }
    false
}

fn execution_tree_has_root_proof(
    node: &Value,
    model: &SourceModel,
    component_id: &str,
    tag: Option<&str>,
    location: &dui_core::source_model::Location,
    end_line: u32,
    project: Option<&Path>,
) -> bool {
    if node.get("kind").and_then(Value::as_str) == Some("element")
        && tag.is_none_or(|expected| node.get("tag").and_then(Value::as_str) == Some(expected))
        && let Some(provenance) = node.get("provenance").and_then(Value::as_object)
        && ((tag.is_some()
            && marker_matches(provenance, model, component_id, location, end_line, project))
            || (tag.is_none() && component_marker_matches(provenance, model, component_id))
            || (tag.is_some() && source_map_matches(provenance, location, end_line, project)))
    {
        return true;
    }
    node.get("children")
        .and_then(Value::as_array)
        .is_some_and(|children| {
            children.iter().any(|child| {
                execution_tree_has_root_proof(
                    child,
                    model,
                    component_id,
                    tag,
                    location,
                    end_line,
                    project,
                )
            })
        })
}

fn tree_contains_element_tag(node: &Value, expected_tag: &str) -> bool {
    if node.get("kind").and_then(Value::as_str) == Some("element")
        && node.get("tag").and_then(Value::as_str) == Some(expected_tag)
    {
        return true;
    }
    node.get("children")
        .and_then(Value::as_array)
        .is_some_and(|children| {
            children
                .iter()
                .any(|child| tree_contains_element_tag(child, expected_tag))
        })
}

fn intrinsic_dom_tag(element: &sm::Element) -> Option<&str> {
    if element.module.is_some()
        || element
            .tag
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_uppercase())
    {
        None
    } else {
        Some(element.tag.as_str())
    }
}

fn component_root_tag<'a>(model: &'a SourceModel, component_id: &str) -> Option<Option<&'a str>> {
    let component = model
        .components
        .iter()
        .find(|entry| entry.id == component_id)?;
    Some(match &component.root {
        Node::Element(root) => intrinsic_dom_tag(root),
        _ => None,
    })
}

fn bound_screens_for_url<'a>(
    model: &'a SourceModel,
    component_id: &str,
    base_url: &str,
) -> (Option<String>, Vec<&'a dui_core::source_model::Screen>) {
    let Some(requested) = route_from_url(base_url) else {
        return (None, Vec::new());
    };
    let screens = model
        .screens
        .iter()
        .filter(|screen| {
            screen.component == component_id && screen_matches_route(screen, &requested)
        })
        .collect();
    (Some(requested), screens)
}

struct MountProofTarget<'a> {
    component_id: &'a str,
    tag: Option<&'a str>,
    location: &'a dui_core::source_model::Location,
    end_line: u32,
}

fn entry_mount_proof(
    execution: &Value,
    tree: &Value,
    model: &SourceModel,
    target: &MountProofTarget<'_>,
    project: Option<&Path>,
    base_url: &str,
) -> bool {
    let MountProofTarget {
        component_id,
        tag,
        location,
        end_line,
    } = *target;
    if !settled_url_matches_route(execution, base_url) {
        return false;
    }
    let (_requested, bound_screens) = bound_screens_for_url(model, component_id, base_url);
    let screen_bound = !bound_screens.is_empty();
    let leaf_tag_present = tag.is_none_or(|expected| tree_contains_element_tag(tree, expected));
    execution
        .get("mount")
        .and_then(|mount| mount.get("addedElements"))
        .and_then(Value::as_array)
        .is_some_and(|elements| {
            elements.iter().any(|element| {
                let mounted_into_shell = element.get("parentWasShell").and_then(Value::as_bool)
                    == Some(true)
                    && (element.get("parentInitiallyEmpty").and_then(Value::as_bool) == Some(true)
                        || element
                            .get("parentInitiallyScriptOnly")
                            .and_then(Value::as_bool)
                            == Some(true)
                        || element
                            .get("parentInitialMarkupReplaced")
                            .and_then(Value::as_bool)
                            == Some(true))
                    && element.get("presentAtSettle").and_then(Value::as_bool) == Some(true);
                if !mounted_into_shell {
                    return false;
                }
                let mounted_tag = element.get("tag").and_then(Value::as_str);
                if screen_bound {
                    let matches_bound_root = bound_screens.iter().any(|screen| {
                        let Some(expected_mount_tag) = screen
                            .layout_chain
                            .first()
                            .map(|outer| component_root_tag(model, outer))
                            .unwrap_or(Some(tag))
                        else {
                            return false;
                        };
                        expected_mount_tag.is_none_or(|expected| mounted_tag == Some(expected))
                            && (screen.layout_chain.is_empty() || leaf_tag_present)
                    });
                    return matches_bound_root;
                }
                let tag_matches = tag.is_none_or(|expected| mounted_tag == Some(expected));
                if !tag_matches {
                    return false;
                }
                let Some(provenance) = element.get("provenance").and_then(Value::as_object) else {
                    return false;
                };
                marker_matches(provenance, model, component_id, location, end_line, project)
                    || (tag.is_some()
                        && source_map_matches(provenance, location, end_line, project))
            })
        })
}

fn json_u64(value: Option<&Value>) -> u64 {
    value.and_then(Value::as_u64).unwrap_or_default()
}

fn execution_completed_without_fatal_error(execution: &Value) -> bool {
    execution
        .get("completedWithoutFatalError")
        .and_then(Value::as_bool)
        == Some(true)
}

fn validate_static_document_execution(
    execution: &Value,
    allow_module_scripts: bool,
) -> Result<(), String> {
    let mount = execution
        .get("mount")
        .and_then(Value::as_object)
        .ok_or_else(|| "execution-output-invalid: missing client mount evidence".to_owned())?;
    if json_u64(mount.get("initialMeaningfulBodyElementCount")) == 0 {
        return Err(
            "execution-input-missing: the static document has no shipped body markup".to_owned(),
        );
    }
    if !allow_module_scripts && json_u64(mount.get("moduleScriptCount")) != 0 {
        return Err(
            "execution-input-missing: a module entry requires the client boot-data contract"
                .to_owned(),
        );
    }
    let scripts = execution
        .get("documentScripts")
        .and_then(Value::as_object)
        .ok_or_else(|| {
            "execution-output-invalid: missing static document script evidence".to_owned()
        })?;
    if scripts
        .get("failures")
        .and_then(Value::as_array)
        .is_some_and(|failures| !failures.is_empty())
    {
        if scripts["failures"][0]["source"] == "recorded-script" {
            return Err(
                "execution-input-missing: the offline document script package could not be verified"
                    .to_owned(),
            );
        }
        return Err("execution-input-missing: a document script could not be executed".to_owned());
    }
    if execution
        .get("errors")
        .and_then(Value::as_array)
        .is_some_and(|errors| !errors.is_empty())
    {
        return Err(
            "execution-failed: a static document script reported a runtime error".to_owned(),
        );
    }
    // The worker runs one document lifecycle in HTML Standard order. Without
    // that evidence the events a script observed cannot be audited.
    let lifecycle_invalid =
        || "execution-output-invalid: missing or incomplete document lifecycle evidence".to_owned();
    let lifecycle = execution
        .get("lifecycle")
        .and_then(Value::as_object)
        .ok_or_else(lifecycle_invalid)?;
    if lifecycle.get("phases") != Some(&json!(["loading", "interactive", "complete"])) {
        return Err(lifecycle_invalid());
    }
    let expected_events = json!([
        {"type":"readystatechange","target":"document","readyState":"interactive"},
        {"type":"DOMContentLoaded","target":"document","readyState":"interactive"},
        {"type":"readystatechange","target":"document","readyState":"complete"},
        {"type":"load","target":"window","readyState":"complete"},
        {"type":"pageshow","target":"window","readyState":"complete","persisted":false},
    ]);
    if lifecycle.get("events") != Some(&expected_events) {
        return Err(lifecycle_invalid());
    }
    // A move preserves object identity. Auxiliary nodes must have been
    // accounted for at the mutation checkpoint and in the selected tree.
    let invalid = || {
        "execution-proof-missing: document scripts did not only mutate the shipped markup"
            .to_owned()
    };
    let count = |key: &str| scripts.get(key).and_then(Value::as_u64).ok_or_else(invalid);
    let added = count("addedElementCount")?;
    let moved = count("reinsertedElementCount")?;
    let connected = count("connectedGeneratedCount")?;
    let detached = count("detachedGeneratedCount")?;
    if count("unprovenMutationCount")? != 0
        || moved
            .checked_add(connected)
            .and_then(|n| n.checked_add(detached))
            .is_none_or(|n| n > added)
        || (added > moved && connected == 0 && detached == 0)
        || (count("nonShellMutationCount")? != 0 && connected == 0 && detached == 0)
    {
        return Err(invalid());
    }
    if added > 0 {
        let (_, accounted) = shipped_paths(execution).map_err(|_| invalid())?;
        if accounted != connected {
            return Err(invalid());
        }
        if has_runtime_additions(scripts) {
            if mount
                .get("initialShellMarkupReplaced")
                .and_then(Value::as_bool)
                != Some(false)
                || count("detachedShippedElementCount")?
                    != json_u64(scripts.get("runtimeIconCount"))
                || detached != 0
                || count("reinsertedGeneratedElementCount")? != 0
                || (json_u64(scripts.get("runtimeIconCount")) > 0 && moved != 0)
                || execution["settled"] != true
            {
                return Err(invalid());
            }
            if ["pending", "failed"].iter().any(|key| {
                !execution["network"][key]
                    .as_array()
                    .is_some_and(Vec::is_empty)
            }) {
                return Err(UNRESOLVED_DOCUMENT_RESOURCES.into());
            }
        }
    }
    Ok(())
}

fn normalized_url_path(url: &url::Url) -> &str {
    let path = url.path().trim_end_matches('/');
    if path.is_empty() { "/" } else { path }
}

fn relative_path_under(file: &Path, base: &Path) -> Option<String> {
    if let Ok(relative) = file.strip_prefix(base) {
        return Some(
            relative
                .to_string_lossy()
                .replace('\\', "/")
                .trim_start_matches("./")
                .trim_start_matches('/')
                .to_owned(),
        );
    }
    let (Ok(file), Ok(base)) = (fs::canonicalize(file), fs::canonicalize(base)) else {
        return None;
    };
    file.strip_prefix(base).ok().map(|relative| {
        relative
            .to_string_lossy()
            .replace('\\', "/")
            .trim_start_matches("./")
            .trim_start_matches('/')
            .to_owned()
    })
}

fn executed_html_matches_document(
    execution: &Value,
    location: &dui_core::source_model::Location,
    project: Option<&Path>,
) -> bool {
    let expected = normalized_model_file(&location.file, project);
    if !expected.ends_with(".html") {
        return false;
    }
    let Some(executed_html) = execution
        .get("input")
        .and_then(|input| input.get("html"))
        .and_then(Value::as_str)
        .or_else(|| {
            execution
                .get("tree")
                .and_then(|tree| tree.get("provenance"))
                .and_then(|provenance| provenance.get("detail"))
                .and_then(Value::as_str)
        })
    else {
        return false;
    };
    let html_path = Path::new(executed_html);
    let actual = execution
        .get("input")
        .and_then(|input| input.get("root"))
        .and_then(Value::as_str)
        .and_then(|root| relative_path_under(html_path, Path::new(root)))
        .or_else(|| project.and_then(|project| relative_path_under(html_path, project)));
    let Some(actual) = actual else {
        return false;
    };
    if actual == expected {
        return true;
    }
    expected != "index.html"
        && !expected.ends_with("/index.html")
        && actual == format!("{}/index.html", expected.trim_end_matches(".html"))
}

fn settled_url_matches_route(execution: &Value, base_url: &str) -> bool {
    let Ok(base) = url::Url::parse(base_url) else {
        return false;
    };
    let Some(settled) = execution.get("settledUrl").and_then(Value::as_str) else {
        return true;
    };
    let Ok(settled) = url::Url::parse(settled) else {
        return false;
    };
    if observed_routing_mode_from_output(execution) == Some("hash") {
        let base_has_hash_route = base
            .fragment()
            .is_some_and(|fragment| fragment.starts_with('/'));
        if !base_has_hash_route && normalized_url_path(&base) != "/" {
            return false;
        }
    }
    settled.origin() == base.origin()
        && normalized_url_path(&settled) == normalized_url_path(&base)
        && settled.fragment().unwrap_or_default() == base.fragment().unwrap_or_default()
}

fn document_root_proof(
    execution: &Value,
    tree: &Value,
    model: &SourceModel,
    component_id: &str,
    location: &dui_core::source_model::Location,
    project: Option<&Path>,
    base_url: &str,
) -> bool {
    if !static_document_component(model, component_id) {
        return false;
    }
    let Ok(url) = url::Url::parse(base_url) else {
        return false;
    };
    let path = if let Some(prefix) = execution
        .pointer("/input/sitePrefix")
        .and_then(Value::as_str)
    {
        // Only the worker can confirm that the original content survived at this exact URL.
        let Some(route) = execution
            .pointer("/routing/retainedMappedRoute")
            .and_then(Value::as_str)
        else {
            return false;
        };
        if !valid_asset_prefix(prefix)
            || url.path().strip_prefix(prefix) != route.strip_prefix('/')
            || route.strip_prefix('/') != Some(location.file.as_str())
            || execution["settledUrl"] != base_url
        {
            return false;
        }
        route
    } else {
        normalized_url_path(&url)
    };
    let screen_bound = model.screens.iter().any(|screen| {
        screen.component == component_id
            && screen.layout_chain.is_empty()
            && screen
                .route
                .as_deref()
                .is_some_and(|route| route.trim_end_matches('/') == path || route == path)
    });
    if !screen_bound {
        return false;
    }
    let shell_html_root = tree.get("kind").and_then(Value::as_str) == Some("element")
        && tree.get("tag").and_then(Value::as_str) == Some("html")
        && tree
            .get("provenance")
            .and_then(Value::as_object)
            .is_some_and(|provenance| {
                provenance.get("label").and_then(Value::as_str) == Some("html-shell")
                    && provenance.get("confidence").and_then(Value::as_str) == Some("high")
            });
    if !shell_html_root
        || !executed_html_matches_document(execution, location, project)
        || !settled_url_matches_route(execution, base_url)
    {
        return false;
    }
    let Some(mount) = execution.get("mount").and_then(Value::as_object) else {
        return false;
    };
    let executed_module = execution
        .get("modules")
        .and_then(Value::as_array)
        .is_some_and(|modules| !modules.is_empty())
        || json_u64(mount.get("moduleScriptCount")) > 0;
    if !executed_module || !execution_completed_without_fatal_error(execution) {
        return false;
    }
    let initial_markup_replaced = mount
        .get("initialShellMarkupReplaced")
        .and_then(Value::as_bool)
        == Some(true);
    let server_markup = mount.get("shellHasServerMarkup").and_then(Value::as_bool) == Some(true)
        && !initial_markup_replaced;
    if server_markup {
        return json_u64(mount.get("inlineScriptDataCount")) > 0;
    }
    mount
        .get("addedElements")
        .and_then(Value::as_array)
        .is_some_and(|elements| {
            elements.iter().any(|element| {
                let parent_is_body_shell = element
                    .get("parentXpath")
                    .and_then(Value::as_str)
                    .is_some_and(|xpath| {
                        xpath == "/html[1]/body[1]" || xpath.starts_with("/html[1]/body[1]/")
                    });
                let mounted_into_shell = element.get("parentWasShell").and_then(Value::as_bool)
                    == Some(true)
                    && element.get("presentAtSettle").and_then(Value::as_bool) == Some(true)
                    && parent_is_body_shell;
                let empty_or_replaced =
                    element.get("parentInitiallyEmpty").and_then(Value::as_bool) == Some(true)
                        || (initial_markup_replaced
                            && element
                                .get("parentInitialMarkupReplaced")
                                .and_then(Value::as_bool)
                                != Some(false));
                mounted_into_shell && empty_or_replaced
            })
        })
}

fn static_document_root_proof(node: &Value, tag: Option<&str>) -> bool {
    node.get("kind").and_then(Value::as_str) == Some("element")
        && tag.is_none_or(|expected| node.get("tag").and_then(Value::as_str) == Some(expected))
        && node
            .get("provenance")
            .and_then(Value::as_object)
            .is_some_and(|provenance| {
                provenance.get("label").and_then(Value::as_str) == Some("static-html-document")
                    && provenance.get("confidence").and_then(Value::as_str) == Some("high")
            })
}

fn conflicting_component_marker(
    node: &Value,
    model: &SourceModel,
    component_id: &str,
) -> Option<String> {
    fn collect_markers(node: &Value, out: &mut Vec<String>) {
        if node.get("kind").and_then(Value::as_str) != Some("element") {
            return;
        }
        if let Some(attrs) = node.get("attributes").and_then(Value::as_object) {
            for key in ["data-dui-component", "data-component"] {
                if let Some(value) = attrs.get(key).and_then(Value::as_str)
                    && !value.is_empty()
                {
                    out.push(value.to_owned());
                }
            }
        }
        if let Some(children) = node.get("children").and_then(Value::as_array) {
            for child in children {
                collect_markers(child, out);
            }
        }
    }
    let mut markers = Vec::new();
    collect_markers(node, &mut markers);
    if markers.is_empty() {
        return None;
    }
    let component = model
        .components
        .iter()
        .find(|entry| entry.id == component_id)?;
    let unique_name = component_name_is_unique(model, component_id);
    let matches_requested = markers.iter().any(|value| {
        value == &component.id
            || value == &format!("{}#{}", component.location.file, component.name)
            || (unique_name && value == &component.name)
    });
    if matches_requested {
        None
    } else {
        markers.into_iter().next()
    }
}

// The worker witnesses object identity and slot order. Check the selected
// tree independently before using it for either proof or layout feedback.
const SHADOW_ROOT_NODE_LIMIT: u64 = 2048;
const SHADOW_DOCUMENT_NODE_LIMIT: u64 = 16384;
const SHADOW_LIGHT_CHILD_LIMIT: u64 = 16384;
const SHADOW_TEXT_CHAR_LIMIT: usize = 65536;
const SHADOW_SHEET_LIMIT: u64 = 64;
const SHADOW_SHEET_CHAR_LIMIT: usize = 1024 * 1024;
const SHADOW_SHEET_TOTAL_CHAR_LIMIT: usize = 4 * 1024 * 1024;

fn shadow_evidence_invalid() -> String {
    "execution-proof-missing: shadow boundary evidence is inconsistent with the selected document"
        .to_owned()
}

fn shadow_object<'a>(value: &'a Value, allowed: &[&str]) -> Option<&'a Map<String, Value>> {
    let object = value.as_object()?;
    object
        .keys()
        .all(|key| allowed.contains(&key.as_str()))
        .then_some(object)
}

fn shadow_u64(object: &Map<String, Value>, key: &str) -> Option<u64> {
    object.get(key).and_then(Value::as_u64)
}

fn shadow_string<'a>(object: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    object.get(key).and_then(Value::as_str)
}

#[derive(Default)]
struct ShadowTreeFacts {
    nodes: u64,
    slots: u64,
    nested_hosts: u64,
    style_owners: u64,
    paths: BTreeMap<String, ShadowNodeInfo>,
    slot_paths: Vec<String>,
    sheet_owner_paths: Vec<String>,
}

struct ShadowNodeInfo {
    tag: String,
    slot_name: Option<String>,
}

fn shadow_stylesheet_owner(tag: &str, attributes: Option<&Map<String, Value>>) -> bool {
    if tag == "style" {
        return true;
    }
    if tag != "link" {
        return false;
    }
    attributes
        .and_then(|attributes| attributes.get("rel"))
        .and_then(Value::as_str)
        .is_some_and(|rel| {
            rel.split_ascii_whitespace()
                .any(|part| part.eq_ignore_ascii_case("stylesheet"))
        })
}

fn validate_shadow_text(
    node: &Value,
    facts: &mut ShadowTreeFacts,
    document_nodes: &mut u64,
) -> Result<(), String> {
    if shadow_object(node, &["kind", "value", "childIndex"]).is_none()
        || node["kind"] != "text"
        || !node["value"].is_string()
        || node["childIndex"].as_u64().is_none()
        || node["value"]
            .as_str()
            .is_none_or(|value| value.chars().count() > SHADOW_TEXT_CHAR_LIMIT)
    {
        return Err(shadow_evidence_invalid());
    }
    facts.nodes += 1;
    *document_nodes += 1;
    if facts.nodes > SHADOW_ROOT_NODE_LIMIT || *document_nodes > SHADOW_DOCUMENT_NODE_LIMIT {
        return Err(shadow_evidence_invalid());
    }
    Ok(())
}

fn validate_shadow_node_list(
    children: &[Value],
    parent_path: &str,
    facts: &mut ShadowTreeFacts,
    document_nodes: &mut u64,
) -> Result<(), String> {
    let mut ordinals = BTreeMap::<String, u64>::new();
    let mut previous_child_index = None;
    for child in children {
        let child_index = child["childIndex"]
            .as_u64()
            .ok_or_else(shadow_evidence_invalid)?;
        if previous_child_index.is_some_and(|previous| child_index <= previous) {
            return Err(shadow_evidence_invalid());
        }
        previous_child_index = Some(child_index);
        match child["kind"].as_str() {
            Some("text") => validate_shadow_text(child, facts, document_nodes)?,
            Some("element") => {
                let tag = child["tag"]
                    .as_str()
                    .filter(|tag| !tag.is_empty())
                    .ok_or_else(shadow_evidence_invalid)?;
                let ordinal = ordinals.entry(tag.to_owned()).or_insert(0);
                *ordinal += 1;
                let path = if parent_path.is_empty() {
                    format!("/{tag}[{ordinal}]")
                } else {
                    format!("{parent_path}/{tag}[{ordinal}]")
                };
                validate_shadow_element(child, &path, facts, document_nodes)?;
            }
            _ => return Err(shadow_evidence_invalid()),
        }
    }
    Ok(())
}

fn validate_shadow_element(
    node: &Value,
    expected_path: &str,
    facts: &mut ShadowTreeFacts,
    document_nodes: &mut u64,
) -> Result<(), String> {
    let object = shadow_object(
        node,
        &[
            "kind",
            "tag",
            "attributes",
            "control",
            "popover",
            "shadowPath",
            "shadowBoundary",
            "timeDependent",
            "children",
            "childIndex",
        ],
    )
    .ok_or_else(shadow_evidence_invalid)?;
    let tag = shadow_string(object, "tag")
        .filter(|tag| !tag.is_empty())
        .ok_or_else(shadow_evidence_invalid)?;
    let attributes = object
        .get("attributes")
        .and_then(Value::as_object)
        .filter(|attributes| attributes.values().all(Value::is_string))
        .ok_or_else(shadow_evidence_invalid)?;
    if object.get("shadowPath").and_then(Value::as_str) != Some(expected_path)
        || object
            .get("timeDependent")
            .is_some_and(|value| !value.is_boolean())
        || object
            .get("control")
            .is_some_and(|value| !value.is_object())
        || object
            .get("popover")
            .is_some_and(|value| !value.is_object())
    {
        return Err(shadow_evidence_invalid());
    }
    facts.nodes += 1;
    *document_nodes += 1;
    if facts.nodes > SHADOW_ROOT_NODE_LIMIT || *document_nodes > SHADOW_DOCUMENT_NODE_LIMIT {
        return Err(shadow_evidence_invalid());
    }
    if tag == "slot" {
        facts.slots += 1;
        facts.slot_paths.push(expected_path.to_owned());
    }
    if matches!(tag, "style" | "link") {
        facts.style_owners += 1;
    }
    if shadow_stylesheet_owner(tag, Some(attributes)) {
        facts.sheet_owner_paths.push(expected_path.to_owned());
    }
    if facts
        .paths
        .insert(
            expected_path.to_owned(),
            ShadowNodeInfo {
                tag: tag.to_owned(),
                slot_name: attributes
                    .get("name")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
            },
        )
        .is_some()
    {
        return Err(shadow_evidence_invalid());
    }
    if let Some(boundary) = object.get("shadowBoundary") {
        facts.nested_hosts += 1;
        validate_shadow_boundary(node, boundary, document_nodes)?;
    }
    let children = object
        .get("children")
        .and_then(Value::as_array)
        .ok_or_else(shadow_evidence_invalid)?;
    validate_shadow_node_list(children, expected_path, facts, document_nodes)
}

struct ShadowLightChild {
    kind: String,
    slot_name: Option<String>,
}

fn shadow_light_children(host: &Value) -> Result<BTreeMap<u64, ShadowLightChild>, String> {
    let children = host["children"]
        .as_array()
        .ok_or_else(shadow_evidence_invalid)?;
    let mut out = BTreeMap::new();
    let mut previous_child_index = None;
    for child in children {
        let index = child["childIndex"]
            .as_u64()
            .ok_or_else(shadow_evidence_invalid)?;
        if previous_child_index.is_some_and(|previous| index <= previous) {
            return Err(shadow_evidence_invalid());
        }
        previous_child_index = Some(index);
        let kind = child["kind"]
            .as_str()
            .filter(|kind| matches!(*kind, "element" | "text"))
            .ok_or_else(shadow_evidence_invalid)?;
        let slot_name = if kind == "element" {
            child["attributes"]
                .as_object()
                .and_then(|attributes| attributes.get("slot"))
                .and_then(Value::as_str)
                .map(str::to_owned)
        } else {
            None
        };
        if out
            .insert(
                index,
                ShadowLightChild {
                    kind: kind.to_owned(),
                    slot_name,
                },
            )
            .is_some()
        {
            return Err(shadow_evidence_invalid());
        }
    }
    Ok(out)
}

fn validate_shadow_slots(
    boundary: &Map<String, Value>,
    facts: &ShadowTreeFacts,
    light_children: &BTreeMap<u64, ShadowLightChild>,
) -> Result<(), String> {
    let slots = boundary
        .get("slotAssignments")
        .and_then(Value::as_array)
        .ok_or_else(shadow_evidence_invalid)?;
    if slots.len() as u64 != facts.slots || slots.len() != facts.slot_paths.len() {
        return Err(shadow_evidence_invalid());
    }
    let slot_assignment =
        shadow_string(boundary, "slotAssignment").ok_or_else(shadow_evidence_invalid)?;
    let mut actual: Vec<Vec<u64>> = Vec::with_capacity(slots.len());
    let mut assigned_once = BTreeSet::new();
    for (position, slot) in slots.iter().enumerate() {
        let object = shadow_object(slot, &["path", "name", "assigned"])
            .ok_or_else(shadow_evidence_invalid)?;
        let path = shadow_string(object, "path").ok_or_else(shadow_evidence_invalid)?;
        let info = facts.paths.get(path).ok_or_else(shadow_evidence_invalid)?;
        if facts.slot_paths[position] != path || info.tag != "slot" {
            return Err(shadow_evidence_invalid());
        }
        let name = shadow_string(object, "name").ok_or_else(shadow_evidence_invalid)?;
        if name != info.slot_name.as_deref().unwrap_or("") {
            return Err(shadow_evidence_invalid());
        }
        let assigned = object
            .get("assigned")
            .and_then(Value::as_array)
            .ok_or_else(shadow_evidence_invalid)?;
        let mut indexes = Vec::with_capacity(assigned.len());
        let mut previous = None;
        for entry in assigned {
            let entry = shadow_object(entry, &["kind", "lightIndex"])
                .ok_or_else(shadow_evidence_invalid)?;
            let kind = shadow_string(entry, "kind").ok_or_else(shadow_evidence_invalid)?;
            let index = shadow_u64(entry, "lightIndex").ok_or_else(shadow_evidence_invalid)?;
            if index >= SHADOW_LIGHT_CHILD_LIMIT
                || previous.is_some_and(|previous| index <= previous)
                || !assigned_once.insert(index)
            {
                return Err(shadow_evidence_invalid());
            }
            previous = Some(index);
            let child = light_children
                .get(&index)
                .ok_or_else(shadow_evidence_invalid)?;
            if child.kind != kind {
                return Err(shadow_evidence_invalid());
            }
            indexes.push(index);
        }
        actual.push(indexes);
    }

    if slot_assignment == "manual" {
        return Ok(());
    }
    if slot_assignment != "named" {
        return Err(shadow_evidence_invalid());
    }
    let mut first_by_name = BTreeMap::<String, usize>::new();
    for (position, slot) in slots.iter().enumerate() {
        let name = slot["name"].as_str().ok_or_else(shadow_evidence_invalid)?;
        first_by_name.entry(name.to_owned()).or_insert(position);
    }
    let mut expected = vec![Vec::new(); slots.len()];
    for (index, child) in light_children {
        let target = if child.kind == "text" {
            first_by_name.get("")
        } else {
            match child.slot_name.as_deref().filter(|name| !name.is_empty()) {
                Some(name) => first_by_name.get(name),
                None => first_by_name.get(""),
            }
        };
        if let Some(target) = target {
            expected[*target].push(*index);
        }
    }
    if expected != actual {
        return Err(shadow_evidence_invalid());
    }
    Ok(())
}

fn validate_shadow_stylesheets(
    boundary: &Map<String, Value>,
    facts: &ShadowTreeFacts,
) -> Result<(), String> {
    let sheets = boundary
        .get("styleSheets")
        .and_then(Value::as_array)
        .ok_or_else(shadow_evidence_invalid)?;
    if sheets.len() as u64 > SHADOW_SHEET_LIMIT {
        return Err(shadow_evidence_invalid());
    }
    let adopted = shadow_u64(boundary, "adoptedSheets").ok_or_else(shadow_evidence_invalid)?;
    let mut adopted_seen = 0u64;
    let mut tree_owners = Vec::new();
    let mut total_chars = 0usize;
    let mut adopted_started = false;
    for sheet in sheets {
        let object = shadow_object(
            sheet,
            &[
                "kind",
                "ownerPath",
                "href",
                "media",
                "disabled",
                "status",
                "cssText",
                "reason",
            ],
        )
        .ok_or_else(shadow_evidence_invalid)?;
        let kind = shadow_string(object, "kind").ok_or_else(shadow_evidence_invalid)?;
        if !matches!(kind, "style" | "link" | "adopted")
            || !object.get("disabled").is_some_and(Value::is_boolean)
            || object.get("media").is_some_and(|media| !media.is_string())
        {
            return Err(shadow_evidence_invalid());
        }
        if kind == "adopted" {
            adopted_started = true;
            adopted_seen += 1;
            if object.contains_key("ownerPath") || object.contains_key("href") {
                return Err(shadow_evidence_invalid());
            }
        } else {
            if adopted_started {
                return Err(shadow_evidence_invalid());
            }
            let owner = shadow_string(object, "ownerPath").ok_or_else(shadow_evidence_invalid)?;
            let info = facts.paths.get(owner).ok_or_else(shadow_evidence_invalid)?;
            if info.tag != kind {
                return Err(shadow_evidence_invalid());
            }
            if kind == "link" {
                if !object.get("href").is_some_and(Value::is_string) {
                    return Err(shadow_evidence_invalid());
                }
            } else if object.contains_key("href") {
                return Err(shadow_evidence_invalid());
            }
            tree_owners.push(owner.to_owned());
        }
        match shadow_string(object, "status").ok_or_else(shadow_evidence_invalid)? {
            "readable" => {
                let css = shadow_string(object, "cssText").ok_or_else(shadow_evidence_invalid)?;
                let chars = css.chars().count();
                if chars > SHADOW_SHEET_CHAR_LIMIT || object.contains_key("reason") {
                    return Err(shadow_evidence_invalid());
                }
                total_chars += chars;
                if total_chars > SHADOW_SHEET_TOTAL_CHAR_LIMIT {
                    return Err(shadow_evidence_invalid());
                }
            }
            "failed" | "unreadable" => {
                if object.contains_key("cssText")
                    || object
                        .get("reason")
                        .and_then(Value::as_str)
                        .is_none_or(str::is_empty)
                {
                    return Err(shadow_evidence_invalid());
                }
            }
            _ => return Err(shadow_evidence_invalid()),
        }
    }
    if adopted_seen != adopted || tree_owners != facts.sheet_owner_paths {
        return Err(shadow_evidence_invalid());
    }
    Ok(())
}

fn validate_shadow_projection(
    host: &Value,
    boundary: &Map<String, Value>,
    facts: &ShadowTreeFacts,
    light_children: &BTreeMap<u64, ShadowLightChild>,
) -> Result<(), String> {
    match shadow_string(boundary, "projection").ok_or_else(shadow_evidence_invalid)? {
        "represented" => Ok(()),
        "default-slot" => {
            if facts.nodes != 1
                || facts.slots != 1
                || facts.nested_hosts != 0
                || facts.style_owners != 0
                || shadow_u64(boundary, "adoptedSheets") != Some(0)
                || !boundary
                    .get("styleSheets")
                    .and_then(Value::as_array)
                    .is_some_and(Vec::is_empty)
            {
                return Err(shadow_evidence_invalid());
            }
            let children = boundary["children"]
                .as_array()
                .ok_or_else(shadow_evidence_invalid)?;
            let [slot] = children.as_slice() else {
                return Err(shadow_evidence_invalid());
            };
            if slot["tag"] != "slot"
                || !slot["attributes"].as_object().is_some_and(Map::is_empty)
                || !slot["children"].as_array().is_some_and(Vec::is_empty)
            {
                return Err(shadow_evidence_invalid());
            }
            let light_count =
                shadow_u64(boundary, "lightChildCount").ok_or_else(shadow_evidence_invalid)?;
            if light_count as usize != light_children.len()
                || light_count > SHADOW_LIGHT_CHILD_LIMIT
                || !light_children
                    .keys()
                    .enumerate()
                    .all(|(index, child_index)| *child_index == index as u64)
            {
                return Err(shadow_evidence_invalid());
            }
            let assignments = boundary["slotAssignments"]
                .as_array()
                .ok_or_else(shadow_evidence_invalid)?;
            let [assignment] = assignments.as_slice() else {
                return Err(shadow_evidence_invalid());
            };
            let assigned = assignment["assigned"]
                .as_array()
                .ok_or_else(shadow_evidence_invalid)?;
            if assignment["name"] != ""
                || assigned.len() as u64 != light_count
                || assigned.len() != light_children.len()
                || !assigned
                    .iter()
                    .zip(light_children.iter())
                    .all(|(entry, (index, child))| {
                        entry["lightIndex"].as_u64() == Some(*index)
                            && (child.kind == "text"
                                || child.slot_name.as_deref().is_none_or(str::is_empty))
                    })
                || boundary
                    .get("assigned")
                    .is_some_and(|count| count.as_u64() != Some(assigned.len() as u64))
            {
                return Err(shadow_evidence_invalid());
            }
            Ok(())
        }
        "empty-live-region" => {
            if facts.nodes != 1
                || facts.slots != 0
                || facts.nested_hosts != 0
                || facts.style_owners != 0
                || shadow_u64(boundary, "adoptedSheets") != Some(0)
                || shadow_u64(boundary, "lightChildCount") != Some(0)
                || !light_children.is_empty()
                || host["children"]
                    .as_array()
                    .is_none_or(|children| !children.is_empty())
            {
                return Err(shadow_evidence_invalid());
            }
            let region = shadow_object(
                boundary.get("region").ok_or_else(shadow_evidence_invalid)?,
                &["live", "role", "empty", "absolute", "zeroClip", "contained"],
            )
            .ok_or_else(shadow_evidence_invalid)?;
            if !matches!(shadow_string(region, "live"), Some("polite" | "assertive"))
                || !matches!(shadow_string(region, "role"), Some("status" | "alert"))
                || ["empty", "absolute", "zeroClip", "contained"]
                    .iter()
                    .any(|key| region[*key] != true)
            {
                return Err(shadow_evidence_invalid());
            }
            Ok(())
        }
        _ => Err(shadow_evidence_invalid()),
    }
}

fn validate_shadow_boundary(
    host: &Value,
    boundary: &Value,
    document_nodes: &mut u64,
) -> Result<(), String> {
    let object = shadow_object(
        boundary,
        &[
            "version",
            "mode",
            "slotAssignment",
            "projection",
            "omittedCause",
            "reason",
            "nodes",
            "slots",
            "nestedHosts",
            "styleOwners",
            "adoptedSheets",
            "lightChildCount",
            "children",
            "slotAssignments",
            "styleSheets",
            "assigned",
            "region",
            "truncated",
        ],
    )
    .ok_or_else(shadow_evidence_invalid)?;
    if shadow_u64(object, "version") != Some(1)
        || !matches!(
            shadow_string(object, "slotAssignment"),
            Some("named" | "manual")
        )
    {
        return Err(shadow_evidence_invalid());
    }
    match shadow_string(object, "mode") {
        Some("closed") => {
            if shadow_string(object, "projection") != Some("omitted")
                || shadow_string(object, "omittedCause") != Some("closed")
                || object.keys().any(|key| {
                    !matches!(
                        key.as_str(),
                        "version"
                            | "mode"
                            | "slotAssignment"
                            | "projection"
                            | "omittedCause"
                            | "reason"
                    )
                })
            {
                return Err(shadow_evidence_invalid());
            }
            return Ok(());
        }
        Some("open") => {}
        _ => return Err(shadow_evidence_invalid()),
    }
    let projection = shadow_string(object, "projection").ok_or_else(shadow_evidence_invalid)?;
    for key in [
        "nodes",
        "slots",
        "nestedHosts",
        "styleOwners",
        "adoptedSheets",
        "lightChildCount",
    ] {
        if shadow_u64(object, key).is_none() {
            return Err(shadow_evidence_invalid());
        }
    }
    if shadow_u64(object, "lightChildCount").is_some_and(|count| count > SHADOW_LIGHT_CHILD_LIMIT) {
        return Err(shadow_evidence_invalid());
    }
    if projection == "omitted" {
        if !matches!(
            shadow_string(object, "omittedCause"),
            Some("truncated" | "unsupported")
        ) || object.contains_key("children")
            || object.contains_key("slotAssignments")
            || object.contains_key("styleSheets")
            || object.contains_key("region")
            || object.contains_key("assigned")
        {
            return Err(shadow_evidence_invalid());
        }
        match shadow_string(object, "omittedCause") {
            Some("truncated") if object.get("truncated") == Some(&Value::Bool(true)) => {}
            Some("unsupported") if !object.contains_key("truncated") => {}
            _ => return Err(shadow_evidence_invalid()),
        }
        return Ok(());
    }
    if object.contains_key("omittedCause")
        || object.contains_key("reason")
        || object.get("truncated") == Some(&Value::Bool(true))
    {
        return Err(shadow_evidence_invalid());
    }
    let children = object
        .get("children")
        .and_then(Value::as_array)
        .ok_or_else(shadow_evidence_invalid)?;
    let mut facts = ShadowTreeFacts::default();
    validate_shadow_node_list(children, "", &mut facts, document_nodes)?;
    if facts.nodes != shadow_u64(object, "nodes").ok_or_else(shadow_evidence_invalid)?
        || facts.slots != shadow_u64(object, "slots").ok_or_else(shadow_evidence_invalid)?
        || facts.nested_hosts
            != shadow_u64(object, "nestedHosts").ok_or_else(shadow_evidence_invalid)?
        || facts.style_owners
            != shadow_u64(object, "styleOwners").ok_or_else(shadow_evidence_invalid)?
    {
        return Err(shadow_evidence_invalid());
    }
    let light_children = shadow_light_children(host)?;
    if shadow_u64(object, "lightChildCount").ok_or_else(shadow_evidence_invalid)?
        != light_children.len() as u64
    {
        return Err(shadow_evidence_invalid());
    }
    validate_shadow_slots(object, &facts, &light_children)?;
    validate_shadow_stylesheets(object, &facts)?;
    validate_shadow_projection(host, object, &facts, &light_children)
}

fn validate_light_shadow_boundaries(
    node: &Value,
    light_hosts: &mut u64,
    document_nodes: &mut u64,
) -> Result<(), String> {
    if node["kind"] != "element" {
        return Ok(());
    }
    if let Some(boundary) = node.get("shadowBoundary") {
        *light_hosts += 1;
        validate_shadow_boundary(node, boundary, document_nodes)?;
    }
    if let Some(children) = node["children"].as_array() {
        for child in children {
            validate_light_shadow_boundaries(child, light_hosts, document_nodes)?;
        }
    }
    Ok(())
}

fn validate_shadow_boundaries(execution: &Value) -> Result<(), String> {
    let mut light_hosts = 0u64;
    let mut document_nodes = 0u64;
    validate_light_shadow_boundaries(&execution["tree"], &mut light_hosts, &mut document_nodes)?;
    if let Some(count) = execution.pointer("/documentScripts/shadowHostCount")
        && count.as_u64() != Some(light_hosts)
    {
        return Err(
            "execution-proof-missing: shadow tree omitted from the selected document".to_owned(),
        );
    }
    Ok(())
}

struct ExecutedTreeValidation {
    static_document: bool,
    allow_static_module_scripts: bool,
    route_shell: bool,
}

fn validate_executed_tree(
    model: &SourceModel,
    component: &str,
    execution: &Value,
    project: Option<&Path>,
    base_url: &str,
    validation: ExecutedTreeValidation,
) -> Result<Option<Value>, String> {
    let ExecutedTreeValidation {
        static_document,
        allow_static_module_scripts,
        route_shell,
    } = validation;
    validate_shadow_boundaries(execution)?;
    if static_document {
        validate_static_document_execution(execution, allow_static_module_scripts)?;
    } else {
        if !execution_completed_without_fatal_error(execution) {
            let reason = execution
                .pointer("/moduleError/message")
                .and_then(Value::as_str)
                .unwrap_or("client module evaluation failed");
            return Err(format!("execution-failed: {reason}"));
        }
        let mount = execution
            .get("mount")
            .and_then(Value::as_object)
            .ok_or_else(|| "execution-output-invalid: missing client mount evidence".to_owned())?;
        let initial_markup_replaced = mount
            .get("initialShellMarkupReplaced")
            .and_then(Value::as_bool)
            == Some(true);
        let server_markup = mount.get("shellHasServerMarkup").and_then(Value::as_bool)
            == Some(true)
            && !initial_markup_replaced;
        if server_markup && mount.get("inlineScriptDataCount").and_then(Value::as_u64) == Some(0) {
            return Err(
                "execution-input-missing: the server-rendered shell has no serialized boot-data contract"
                    .to_owned(),
            );
        }
        if !server_markup && mount.get("clientMounted").and_then(Value::as_bool) != Some(true) {
            return Err(
                "execution-mount-unproven: the client produced no mounted body element or text mutation"
                    .to_owned(),
            );
        }
    }
    let Some(component_model) = model.components.iter().find(|entry| entry.id == component) else {
        return Err(format!(
            "component {component} does not exist in the source model"
        ));
    };
    let is_placeholder_component = matches!(&component_model.root, Node::Placeholder(_));
    let (root_tag, proof_location) = match &component_model.root {
        Node::Element(root) => (intrinsic_dom_tag(root), &root.location),
        _ => (None, &component_model.location),
    };
    let end_line = location_end_line(project, proof_location);
    let tree = execution
        .get("tree")
        .ok_or_else(|| "execution output has no settled DOM tree".to_owned())?;
    let (requested_route, bound_screens) = bound_screens_for_url(model, component, base_url);
    let route_shell_proven = route_shell
        && settled_url_matches_route(execution, base_url)
        && execution.get("mount").is_some_and(|mount| {
            mount.get("shellHasServerMarkup").and_then(Value::as_bool) == Some(true)
                && mount
                    .get("initialShellMarkupReplaced")
                    .and_then(Value::as_bool)
                    != Some(true)
        })
        && !bound_screens.is_empty();
    if static_document {
        if let Some(prefix) = execution
            .pointer("/input/sitePrefix")
            .and_then(Value::as_str)
        {
            let route = execution
                .pointer("/routing/retainedMappedRoute")
                .and_then(Value::as_str);
            let mounted = url::Url::parse(base_url).ok();
            if !valid_asset_prefix(prefix)
                || execution["settledUrl"] != base_url
                || execution.pointer("/routing/documentBinding/matched") != Some(&Value::Bool(true))
                || execution.pointer("/routing/documentBinding/retainedBody")
                    != Some(&Value::Bool(true))
                || !route.is_some_and(|path| {
                    mounted.as_ref().is_some_and(|url| {
                        url.path().strip_prefix(prefix) == path.strip_prefix('/')
                    }) && model
                        .screens
                        .iter()
                        .any(|s| s.component == component && s.route.as_deref() == Some(path))
                })
            {
                return Err("execution-proof-missing: mounted static document did not retain its original body and address".into());
            }
        }
        if let Some(binding) = dialog::binding(model, component) {
            if static_document_root_proof(tree, Some("html"))
                && dialog::settled(execution, &binding).is_some()
                && execution["settledUrl"] == base_url
            {
                return Ok(None);
            }
            return Err(
                "execution-proof-missing: mapped trigger did not open its shipped dialog".into(),
            );
        }
        if static_document_root_proof(tree, root_tag) {
            return Ok(None);
        }
        return Err(
            "execution-proof-missing: the executed tree does not contain the requested component root with source-map, component-marker, or entry-mount provenance"
                .to_owned(),
        );
    }
    let document_proven = document_root_proof(
        execution,
        tree,
        model,
        component,
        proof_location,
        project,
        base_url,
    );
    if !document_proven && execution.pointer("/input/sitePrefix").is_some() {
        return Err("execution-proof-missing: the deployed document did not retain its mapped route and content".to_owned());
    }
    if route_shell_proven
        || document_proven
        || execution_tree_has_root_proof(
            tree,
            model,
            component,
            root_tag,
            proof_location,
            end_line,
            project,
        )
    {
        return Ok(None);
    }
    if is_placeholder_component
        && !bound_screens.is_empty()
        && !settled_url_matches_route(execution, base_url)
    {
        let expected = requested_route.as_deref().unwrap_or(base_url);
        let actual =
            settled_route_from_execution(execution).unwrap_or_else(|| "unknown".to_owned());
        return Err(format!(
            "execution-route-mismatch: requested route {expected} settled at {actual}"
        ));
    }
    let mounted = entry_mount_proof(
        execution,
        tree,
        model,
        &MountProofTarget {
            component_id: component,
            tag: root_tag,
            location: proof_location,
            end_line,
        },
        project,
        base_url,
    );
    if !mounted {
        return Err(
            "execution-proof-missing: the executed tree does not contain the requested component root with source-map, component-marker, or entry-mount provenance"
                .to_owned(),
        );
    }
    if is_placeholder_component {
        let Some(expected_route) = requested_route else {
            return Err(
                "execution-route-mismatch: requested URL does not identify a valid route"
                    .to_owned(),
            );
        };
        if bound_screens.is_empty() {
            return Err(format!(
                "execution-route-mismatch: route {expected_route} is not bound to component {component}"
            ));
        }
        let settled_route = settled_route_from_execution(execution);
        if !settled_url_matches_route(execution, base_url) {
            let actual = settled_route.as_deref().unwrap_or("unknown");
            return Err(format!(
                "execution-route-mismatch: requested route {expected_route} settled at {actual}"
            ));
        }
        if let Some(wrong_marker) = conflicting_component_marker(tree, model, component) {
            return Err(format!(
                "execution-route-mismatch: route {expected_route} rendered component marker {wrong_marker} instead of {component}"
            ));
        }
        let settled_url = execution
            .get("settledUrl")
            .and_then(Value::as_str)
            .or_else(|| execution.pointer("/location/href").and_then(Value::as_str))
            .unwrap_or(base_url);
        let observed_mode = execution
            .pointer("/routing/observedMode")
            .and_then(Value::as_str)
            .unwrap_or("unresolved");
        let routing_mode = if observed_mode == "hash" || observed_mode == "path" {
            observed_mode
        } else {
            "unresolved"
        };
        let pending_requests = execution
            .pointer("/network/pending")
            .and_then(Value::as_array)
            .map(Vec::len)
            .unwrap_or_default();
        return Ok(Some(json!({
            "kind": "executed-route",
            "component": component,
            "expectedRoute": expected_route,
            "requestedUrl": base_url,
            "settledRoute": settled_route.unwrap_or(expected_route),
            "settledUrl": settled_url,
            "routingMode": routing_mode,
            "routingEvidence": execution.get("routing").cloned().unwrap_or(Value::Null),
            "pendingRequests": pending_requests,
        })));
    }
    Ok(None)
}

fn json_literal_value(expression: &Value) -> Option<&Value> {
    (expression.get("kind").and_then(Value::as_str) == Some("literal"))
        .then(|| expression.get("value"))?
}

fn static_document_xpaths<'a>(
    node: &'a Value,
    xpath: &str,
    out: &mut std::collections::BTreeMap<String, &'a Value>,
) {
    let mut tag_counts = std::collections::BTreeMap::<String, usize>::new();
    for child in node
        .get("children")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if child.get("kind").and_then(Value::as_str) != Some("element") {
            continue;
        }
        let tag = child
            .get("tag")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let index = tag_counts.get(&tag).copied().unwrap_or_default() + 1;
        tag_counts.insert(tag.clone(), index);
        let child_xpath = format!("{xpath}/{tag}[{index}]");
        out.insert(child_xpath.clone(), child);
        static_document_xpaths(child, &child_xpath, out);
    }
}

fn static_document_evidence_map(root: &Value) -> std::collections::BTreeMap<String, &Value> {
    let mut out = std::collections::BTreeMap::new();
    if root.get("kind").and_then(Value::as_str) == Some("element") {
        let tag = root
            .get("tag")
            .and_then(Value::as_str)
            .unwrap_or("html")
            .to_owned();
        let xpath = format!("/{tag}[1]");
        out.insert(xpath.clone(), root);
        static_document_xpaths(root, &xpath, &mut out);
    }
    out
}

fn has_runtime_additions(scripts: &Map<String, Value>) -> bool {
    [
        "runtimeOnlyLeafCount",
        "runtimeAccessibilityCount",
        "runtimeContainerCount",
        "runtimeIconCount",
    ]
    .iter()
    .any(|key| json_u64(scripts.get(*key)) > 0)
}

fn directly_created(node: &Value) -> bool {
    node["shippedXpath"].is_null()
        && node["provenance"]["runtimeOnly"] == true
        && node["provenance"]["mechanism"] == "createElement"
        && node["provenance"]["label"] == "runtime-created"
}

fn runtime_additive_tag(tag: &str) -> bool {
    matches!(
        tag,
        "a" | "abbr"
            | "article"
            | "aside"
            | "b"
            | "bdi"
            | "bdo"
            | "blockquote"
            | "br"
            | "button"
            | "cite"
            | "code"
            | "data"
            | "dd"
            | "del"
            | "dfn"
            | "div"
            | "dl"
            | "dt"
            | "em"
            | "figcaption"
            | "figure"
            | "footer"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "header"
            | "hr"
            | "i"
            | "ins"
            | "kbd"
            | "li"
            | "main"
            | "mark"
            | "nav"
            | "ol"
            | "output"
            | "p"
            | "pre"
            | "q"
            | "rp"
            | "rt"
            | "ruby"
            | "s"
            | "samp"
            | "section"
            | "small"
            | "span"
            | "strong"
            | "sub"
            | "sup"
            | "time"
            | "u"
            | "ul"
            | "var"
            | "wbr"
    )
}

fn runtime_interactive_tag(tag: &str) -> bool {
    matches!(tag, "a" | "button")
}

fn runtime_additive_attributes(node: &Value, tag: &str) -> bool {
    node["attributes"].as_object().is_some_and(|attrs| {
        attrs.iter().all(|(name, value)| {
            value.is_string()
                && (matches!(name.as_str(), "class" | "id" | "style")
                    || name.starts_with("aria-")
                    || (name == "href" && tag == "a")
                    || (name == "type"
                        && tag == "button"
                        && value
                            .as_str()
                            .is_some_and(|text| text.eq_ignore_ascii_case("button"))))
        })
    })
}

fn runtime_direct_text(node: &Value) -> bool {
    node["children"].as_array().is_some_and(|children| {
        children.iter().any(|child| {
            child["kind"] == "text"
                && child["value"]
                    .as_str()
                    .is_some_and(|text| !text.trim().is_empty())
        })
    })
}

fn runtime_additive_fragment_anchor(node: &Value) -> bool {
    node["attributes"]["href"]
        .as_str()
        .and_then(|href| href.strip_prefix('#'))
        .is_some_and(|fragment| !fragment.trim().is_empty())
}

// A complete, additive subtree can have a runtime location only. Validate
// every child here so no nested node can claim a shipped source via a path.
fn runtime_accessibility_group(node: &Value, current: &str, parent: Option<&str>) -> Option<u64> {
    let tag = node["tag"].as_str()?;
    if parent != Some("/html[1]/body[1]")
        || !matches!(tag, "div" | "nav")
        || !directly_created(node)
        || current.matches('/').count() != 3
        || !current.starts_with(&format!("/html[1]/body[1]/{tag}["))
    {
        return None;
    }
    let attrs = node["attributes"].as_object()?;
    let children = node["children"].as_array()?;
    if tag == "div" && node["attributes"]["role"] == "status" && children.is_empty() {
        return (attrs.keys().all(|k| {
            matches!(
                k.as_str(),
                "id" | "class" | "role" | "aria-live" | "aria-atomic" | "aria-label"
            )
        }) && matches!(
            node["attributes"]["aria-live"].as_str(),
            None | Some("polite" | "assertive")
        ))
        .then_some(1);
    }
    if children.is_empty()
        || !attrs
            .keys()
            .all(|k| matches!(k.as_str(), "id" | "class" | "aria-label"))
    {
        return None;
    }
    for (i, child) in children.iter().enumerate() {
        let label = child["children"].as_array()?;
        if !directly_created(child)
            || child["tag"] != "a"
            || child["xpath"] != format!("{current}/a[{}]", i + 1)
            || !child["attributes"]
                .as_object()?
                .keys()
                .all(|k| matches!(k.as_str(), "class" | "id" | "aria-label" | "href"))
            || !child["attributes"]["href"]
                .as_str()?
                .strip_prefix('#')
                .is_some_and(|id| !id.trim().is_empty())
            || label.len() != 1
            || label[0]["kind"] != "text"
            || label[0]["value"].as_str()?.trim().is_empty()
        {
            return None;
        }
    }
    Some(1 + children.len() as u64)
}

fn runtime_only_leaf(node: &Value, current: &str, parent: Option<&str>) -> bool {
    let Some(attrs) = node["attributes"].as_object() else {
        return false;
    };
    if !directly_created(node)
        || !node["children"].as_array().is_some_and(Vec::is_empty)
        || current.matches('/').count() != 3
    {
        return false;
    }
    match (parent, node["tag"].as_str()) {
        (Some("/html[1]/head[1]"), Some("meta")) => {
            current.starts_with("/html[1]/head[1]/meta[")
                && attrs.len() == 2
                && attrs.get("content").is_some_and(Value::is_string)
                && matches!(
                    node["attributes"]["name"].as_str(),
                    Some("theme-color" | "color-scheme")
                )
        }
        (Some("/html[1]/body[1]"), Some(tag @ ("div" | "span"))) => {
            current.starts_with(&format!("/html[1]/body[1]/{tag}["))
                && attrs.len() == 1
                && node["attributes"]["style"]
                    .as_str()
                    .is_some_and(|s| !s.trim().is_empty())
        }
        _ => false,
    }
}

/// A head link whose rel tokens are all resource hints is never rendered and adds no
/// style sheet: it only asks the user agent to fetch or connect ahead of use (#1488).
/// It is counted apart from runtime-only leaves and cannot leave the screen unverified.
fn runtime_resource_hint(node: &Value, current: &str, parent: Option<&str>) -> bool {
    let Some(attrs) = node["attributes"].as_object() else {
        return false;
    };
    directly_created(node)
        && node["tag"] == "link"
        && node["children"].as_array().is_some_and(Vec::is_empty)
        && parent == Some("/html[1]/head[1]")
        && current.matches('/').count() == 3
        && current.starts_with("/html[1]/head[1]/link[")
        && attrs.get("href").is_some_and(Value::is_string)
        && attrs.iter().all(|(name, value)| {
            value.is_string()
                && matches!(
                    name.as_str(),
                    "as" | "crossorigin" | "fetchpriority" | "href" | "rel" | "type"
                )
        })
        && attrs
            .get("rel")
            .and_then(Value::as_str)
            .is_some_and(resource_hint_rel)
}

fn resource_hint_rel(rel: &str) -> bool {
    let mut tokens = rel
        .split(['\t', '\n', '\u{c}', '\r', ' '])
        .filter(|token| !token.is_empty())
        .peekable();
    tokens.peek().is_some()
        && tokens.all(|token| {
            matches!(
                token.to_ascii_lowercase().as_str(),
                "dns-prefetch" | "modulepreload" | "preconnect" | "prefetch" | "preload"
            )
        })
}

// Reconstruct sibling ordinals from the selected tree. A runtime fragment
// must account for every element under its root, including nested markup.
// Unlike a fragment, a directly created empty box can have shipped siblings.
// The worker witnesses the unchanged prefix by object identity. Check the
// selected tree independently, including the final ordinal among like tags.
fn runtime_annotation<'a>(
    container: &'a Value,
    owner: &str,
    paths: &mut std::collections::BTreeSet<&'a str>,
) -> Option<u64> {
    let (node, prefix) = container["children"].as_array()?.split_last()?;
    let tag = node["tag"].as_str()?;
    let provenance = &node["provenance"];
    if !matches!(
        container["tag"].as_str()?,
        "label"
            | "legend"
            | "caption"
            | "figcaption"
            | "dt"
            | "th"
            | "p"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
    ) || !prefix
        .iter()
        .any(|n| n["kind"] == "text" && n["value"].as_str().is_some_and(|s| !s.trim().is_empty()))
        || prefix.iter().any(|n| {
            n["provenance"].get("runtimeOwner").is_some()
                || (n["kind"] != "text"
                    && (n["kind"] != "element" || n["shippedXpath"].as_str().is_none()))
        })
        || node["kind"] != "element"
        || !directly_created(node)
        || provenance["runtimeAnnotation"] != true
        || provenance["runtimeOwner"].as_str()? != owner
        || !matches!(
            tag,
            "span" | "small" | "strong" | "em" | "mark" | "sup" | "sub"
        )
        || !node["attributes"]
            .as_object()?
            .iter()
            .all(|(k, v)| k == "class" && v.is_string())
    {
        return None;
    }
    let [text] = node["children"].as_array()?.as_slice() else {
        return None;
    };
    let ordinal = 1 + prefix.iter().filter(|n| n["tag"] == tag).count();
    let path = node["xpath"].as_str()?;
    let current = container["xpath"].as_str()?;
    (text["kind"] == "text"
        && !text["value"].as_str()?.trim().is_empty()
        && path == format!("{current}/{tag}[{ordinal}]")
        && paths.insert(path))
    .then_some(1)
}

fn runtime_additive_node<'a>(
    node: &'a Value,
    expected_path: &str,
    owner: &str,
    paths: &mut std::collections::BTreeSet<&'a str>,
    remaining: &mut Vec<(&'a Value, Option<&'a str>)>,
    interactive_context: bool,
) -> Option<u64> {
    let tag = node["tag"].as_str()?;
    let provenance = &node["provenance"];
    let path = node["xpath"].as_str()?;
    if node["kind"] != "element"
        || !runtime_additive_tag(tag)
        || !directly_created(node)
        || provenance["runtimeOwner"].as_str()? != owner
        || !runtime_additive_attributes(node, tag)
        || (tag == "a" && !runtime_additive_fragment_anchor(node))
        || (runtime_interactive_tag(tag) && interactive_context)
        || path != expected_path
        || !paths.insert(path)
    {
        return None;
    }
    let interactive = interactive_context || runtime_interactive_tag(tag);
    if runtime_direct_text(node) && !interactive {
        return None;
    }
    let mut count = 1;
    let mut ordinals = std::collections::BTreeMap::<&str, usize>::new();
    for child in node["children"].as_array()? {
        if child["kind"] == "text" {
            child["value"].as_str()?;
            continue;
        }
        if child["kind"] != "element" {
            return None;
        }
        let child_tag = child["tag"].as_str()?;
        let index = ordinals.entry(child_tag).or_default();
        *index += 1;
        let child_path = child["xpath"].as_str()?;
        if child_path != format!("{path}/{child_tag}[{index}]") {
            return None;
        }
        if let Some(original) = child["shippedXpath"].as_str() {
            if interactive {
                return None;
            }
            remaining.push((child, Some(original)));
            continue;
        }
        child["provenance"].get("runtimeOwner")?;
        count += runtime_additive_node(child, child_path, owner, paths, remaining, interactive)?;
    }
    Some(count)
}

fn runtime_generic_container<'a>(
    container: &'a Value,
    owner: &str,
    paths: &mut std::collections::BTreeSet<&'a str>,
    remaining: &mut Vec<(&'a Value, Option<&'a str>)>,
) -> Option<u64> {
    if !(owner == "/html[1]/body[1]" || owner.starts_with("/html[1]/body[1]/"))
        || container["attributes"].get("is").is_some()
    {
        return None;
    }
    let interactive_context = matches!(container["tag"].as_str()?, "a" | "button" | "label");
    let prefix = container["xpath"].as_str()?;
    let mut ordinals = std::collections::BTreeMap::<&str, usize>::new();
    let mut count = 0;
    for child in container["children"].as_array()? {
        if child["kind"] != "element" {
            continue;
        }
        let tag = child["tag"].as_str()?;
        let index = ordinals.entry(tag).or_default();
        *index += 1;
        if child["provenance"].get("runtimeOwner").is_none() {
            continue;
        }
        let expected = format!("{prefix}/{tag}[{index}]");
        count += runtime_additive_node(
            child,
            &expected,
            owner,
            paths,
            remaining,
            interactive_context,
        )?;
    }
    Some(count)
}

fn runtime_fragment_container_nodes<'a>(
    container: &'a Value,
    owner: &str,
    paths: &mut std::collections::BTreeSet<&'a str>,
) -> Option<u64> {
    let mut pending = vec![container];
    let mut count = 0;
    while let Some(parent) = pending.pop() {
        let prefix = parent["xpath"].as_str()?;
        let mut ordinals = std::collections::BTreeMap::<&str, usize>::new();
        for node in parent["children"].as_array()? {
            if node["kind"] == "text" {
                node["value"].as_str()?;
                continue;
            }
            let tag = node["tag"].as_str()?;
            let index = ordinals.entry(tag).or_default();
            *index += 1;
            let provenance = &node["provenance"];
            let path = node["xpath"].as_str()?;
            if node["kind"] != "element"
                || !node["shippedXpath"].is_null()
                || provenance["label"] != "runtime-created"
                || provenance["runtimeOnly"] != true
                || provenance["runtimeOwner"].as_str()? != owner
                || path != format!("{prefix}/{tag}[{index}]")
                || !paths.insert(path)
            {
                return None;
            }
            let attrs = node["attributes"].as_object()?;
            if !attrs
                .iter()
                .all(|(key, value)| matches!(key.as_str(), "class" | "style") && value.is_string())
            {
                return None;
            }
            if provenance["mechanism"] != "innerHTML"
                || !matches!(
                    tag,
                    "div"
                        | "p"
                        | "span"
                        | "code"
                        | "strong"
                        | "em"
                        | "b"
                        | "i"
                        | "small"
                        | "br"
                        | "pre"
                        | "ul"
                        | "ol"
                        | "li"
                        | "mark"
                        | "s"
                        | "sub"
                        | "sup"
                )
            {
                return None;
            }
            pending.push(node);
            count += 1;
        }
    }
    Some(count)
}

fn runtime_container_nodes<'a>(
    container: &'a Value,
    owner: &str,
    paths: &mut std::collections::BTreeSet<&'a str>,
    remaining: &mut Vec<(&'a Value, Option<&'a str>)>,
) -> Option<u64> {
    if !owner.starts_with("/html[1]/body[1]") || container["attributes"].get("is").is_some() {
        return None;
    }
    if container["children"]
        .as_array()?
        .iter()
        .any(|node| node["provenance"].get("runtimeAnnotation").is_some())
    {
        return runtime_annotation(container, owner, paths);
    }
    if container["children"]
        .as_array()?
        .iter()
        .any(|child| child["provenance"]["mechanism"] == "innerHTML")
    {
        if !matches!(
            container["tag"].as_str()?,
            "div"
                | "span"
                | "main"
                | "section"
                | "article"
                | "aside"
                | "header"
                | "footer"
                | "output"
        ) {
            return None;
        }
        return runtime_fragment_container_nodes(container, owner, paths);
    }
    runtime_generic_container(container, owner, paths, remaining)
}

// The observer attests to an empty placeholder removed at the same child
// slot. Independently check the two live paths and consume the old identity
// exactly once, without putting it in the source-location map.
fn runtime_vector<'a>(
    svg: &'a Value,
    parent: &Value,
    ordinal: usize,
    paths: &mut std::collections::BTreeSet<&'a str>,
    seen: &mut std::collections::BTreeSet<&'a str>,
) -> Option<()> {
    let owner = parent["shippedXpath"].as_str()?;
    let replaced = svg["provenance"]["replaced"].as_str()?;
    let (base, slot) = replaced.rsplit_once('/')?;
    let (tag, index) = slot.strip_suffix(']')?.split_once('[')?;
    let index = index.parse::<usize>().ok()?;
    let [path] = svg["children"].as_array()?.as_slice() else {
        return None;
    };
    let address = svg["xpath"].as_str()?;
    let shape = path["xpath"].as_str()?;
    if base != owner
        || !owner.starts_with("/html[1]/body[1]/")
        || parent["attributes"].get("is").is_some()
        || !matches!(tag, "span" | "i")
        || index == 0
        || slot != format!("{tag}[{index}]")
        || !seen.insert(replaced)
        || svg["tag"] != "svg"
        || path["tag"] != "path"
        || !path["children"].as_array()?.is_empty()
        || address != format!("{}/svg[{ordinal}]", parent["xpath"].as_str()?)
        || shape != format!("{address}/path[1]")
        || !paths.insert(address)
        || !paths.insert(shape)
    {
        return None;
    }
    for node in [svg, path] {
        let proof = &node["provenance"];
        if node["kind"] != "element"
            || !node["shippedXpath"].is_null()
            || proof["mechanism"] != "createElementNS"
            || proof["runtimeOnly"] != true
            || proof["label"] != "runtime-created"
            || proof["replaced"] != replaced
            || proof.get("runtimeOwner").is_some()
            || node.get("shadowBoundary").is_some()
        {
            return None;
        }
    }
    let attrs = svg["attributes"].as_object()?;
    if svg["attributes"]["aria-hidden"] != "true"
        || svg["attributes"]["focusable"] != "false"
        || !attrs.iter().all(|(name, value)| {
            value.is_string()
                && match name.as_str() {
                    "class" | "aria-hidden" | "focusable" | "viewBox" => true,
                    "role" => value == "img",
                    "xmlns" => value == "http://www.w3.org/2000/svg",
                    key => {
                        key.starts_with("data-")
                            && !key.starts_with("data-dui-")
                            && !key.starts_with("data-model-")
                            && key
                                .bytes()
                                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
                    }
                }
        })
    {
        return None;
    }
    let data = path["attributes"]["d"].as_str()?;
    if data.trim().is_empty()
        || data.len() > 65536
        || !path["attributes"]
            .as_object()?
            .iter()
            .all(|(k, v)| k == "d" || (k == "fill" && v == "currentColor"))
    {
        return None;
    }
    Some(())
}

// Index only the worker's own fields. Attributes supplied by the application
// are never proof, and a shipped element may occur at most once in a snapshot.
fn shipped_paths(
    execution: &Value,
) -> Result<(std::collections::BTreeMap<&str, &str>, u64), String> {
    let mut remaining = vec![(&execution["tree"], None)];
    let mut styles = 0;
    let mut leaves = 0;
    let mut hints = 0;
    let mut accessibility = 0;
    let mut additions = 0;
    let mut icons = 0;
    let mut current_paths = std::collections::BTreeSet::new();
    let mut sheets = std::collections::BTreeMap::new();
    for sheet in execution["stylesheets"].as_array().into_iter().flatten() {
        if let Some(owner) = sheet["ownerXpath"].as_str() {
            sheets
                .entry(owner)
                .and_modify(|v| *v = None)
                .or_insert(Some(sheet));
        }
    }
    let mut paths = std::collections::BTreeMap::new();
    let mut seen = std::collections::BTreeSet::new();
    while let Some((node, parent)) = remaining.pop() {
        if node["kind"] == "text" {
            continue;
        }
        let current = node["xpath"]
            .as_str()
            .ok_or("execution-proof-missing: no live element path")?;
        if !current_paths.insert(current) {
            return Err("execution-proof-missing: duplicate live path".into());
        }
        let Some(original) = node["shippedXpath"].as_str() else {
            if runtime_only_leaf(node, current, parent) {
                leaves += 1;
                continue;
            }
            if runtime_resource_hint(node, current, parent) {
                hints += 1;
                continue;
            }
            if let Some(count) = runtime_accessibility_group(node, current, parent) {
                for child in node["children"].as_array().into_iter().flatten() {
                    if !current_paths.insert(
                        child["xpath"]
                            .as_str()
                            .ok_or("execution-proof-missing: no live link path")?,
                    ) {
                        return Err("execution-proof-missing: duplicate live path".into());
                    }
                }
                accessibility += count;
                continue;
            }
            // Generated CSS needs a readable owner at the exact path.
            let owner = sheets.remove(current).flatten();
            if node["tag"] != "style"
                || !current.starts_with("/html[1]/head[1]/style[")
                || current.matches('/').count() != 3
                || !node["children"]
                    .as_array()
                    .is_some_and(|children| children.iter().all(|n| n["kind"] == "text"))
                || !owner.is_some_and(|sheet| {
                    sheet["kind"] == "style"
                        && sheet["initial"] == false
                        && sheet["status"] == "readable"
                        && sheet["unsupportedReason"].is_null()
                        && sheet["cssText"].is_string()
                })
            {
                return Err(
                    "execution-proof-missing: static element has no shipped identity".into(),
                );
            }
            styles += 1;
            continue;
        };
        if current.is_empty()
            || original.is_empty()
            || paths.insert(current, original).is_some()
            || !seen.insert(original)
        {
            return Err("execution-proof-missing: ambiguous shipped element identity".into());
        }
        if let Some(children) = node["children"].as_array() {
            let has_owner = |child: &Value| child["provenance"].get("runtimeOwner").is_some();
            if children.iter().any(has_owner) {
                additions +=
                    runtime_container_nodes(node, original, &mut current_paths, &mut remaining)
                        .ok_or("execution-proof-missing: invalid runtime container subtree")?;
            }
            let mut ordinal = 0;
            for child in children {
                if child["tag"] == "svg" {
                    ordinal += 1;
                }
                if child["provenance"].get("replaced").is_some() {
                    runtime_vector(child, node, ordinal, &mut current_paths, &mut seen)
                        .ok_or("execution-proof-missing: invalid vector replacement")?;
                    icons += 1;
                } else if !has_owner(child) {
                    remaining.push((child, Some(original)));
                }
            }
        }
    }
    if leaves != json_u64(execution["documentScripts"].get("runtimeOnlyLeafCount")) {
        return Err("execution-proof-missing: inconsistent runtime-only leaf evidence".into());
    }
    if hints != json_u64(execution["documentScripts"].get("runtimeResourceHintCount")) {
        return Err("execution-proof-missing: inconsistent resource hint evidence".into());
    }
    if accessibility != json_u64(execution["documentScripts"].get("runtimeAccessibilityCount")) {
        return Err("execution-proof-missing: inconsistent runtime accessibility evidence".into());
    }
    if additions != json_u64(execution["documentScripts"].get("runtimeContainerCount")) {
        return Err("execution-proof-missing: inconsistent runtime container evidence".into());
    }
    if icons != json_u64(execution["documentScripts"].get("runtimeIconCount")) {
        return Err("execution-proof-missing: inconsistent vector replacement evidence".into());
    }
    Ok((
        paths,
        styles + leaves + hints + accessibility + additions + 2 * icons,
    ))
}

fn html_attribute_string(expression: &Value) -> Option<String> {
    match json_literal_value(expression)? {
        Value::String(text) => Some(text.clone()),
        Value::Bool(true) => Some(String::new()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

fn comparable_attribute_value(name: &str, value: String) -> String {
    if matches!(name, "src" | "href" | "action" | "poster") && !value.contains("://") {
        value
            .trim_start_matches("./")
            .trim_start_matches('/')
            .to_owned()
    } else {
        value
    }
}

fn static_direct_attributes(
    props: &Map<String, Value>,
) -> Option<std::collections::BTreeMap<String, String>> {
    let mut attributes = std::collections::BTreeMap::new();
    for (name, expression) in props {
        if name == "style" || name.starts_with("data-dui-") || name.chars().any(char::is_uppercase)
        {
            continue;
        }
        attributes.insert(
            name.clone(),
            comparable_attribute_value(name, html_attribute_string(expression)?),
        );
    }
    Some(attributes)
}

fn runtime_direct_attributes(node: &Value) -> Option<std::collections::BTreeMap<String, String>> {
    static_direct_attributes(node.get("props").and_then(Value::as_object)?)
}

fn copy_style_evidence(
    node: &mut Value,
    original: &Value,
    key: &str,
    inline_unchanged: bool,
    stable_context: bool,
) {
    let Some(entries) = original.get(key).and_then(Value::as_array) else {
        return;
    };
    if inline_unchanged && stable_context {
        node[key] = Value::Array(entries.clone());
        return;
    }
    let filtered = entries
        .iter()
        .filter(|entry| {
            let syntax = if key == "style" {
                entry
                    .get("from")
                    .and_then(|from| from.get("syntax"))
                    .and_then(Value::as_str)
            } else {
                entry.get("syntax").and_then(Value::as_str)
            };
            if syntax == Some("inline") {
                inline_unchanged
            } else {
                stable_context
            }
        })
        .cloned()
        .collect::<Vec<_>>();
    if filtered.is_empty() {
        if let Some(object) = node.as_object_mut() {
            object.remove(key);
        }
    } else {
        node[key] = Value::Array(filtered);
    }
}

fn copy_static_document_evidence(
    node: &mut Value,
    evidence: &std::collections::BTreeMap<String, &Value>,
    paths: &std::collections::BTreeMap<&str, &str>,
    stable_context: bool,
) {
    let xpath = node
        .get("props")
        .and_then(Value::as_object)
        .and_then(|props| props.get("data-dui-execution-xpath"))
        .and_then(html_attribute_string);
    let runtime_inline_style = node
        .get("props")
        .and_then(Value::as_object)
        .and_then(|props| props.get(RUNTIME_INLINE_STYLE_PROP))
        .and_then(html_attribute_string);
    if let Some(xpath) = xpath
        && let Some(shipped) = paths.get(xpath.as_str())
        && let Some(original) = evidence.get(*shipped)
        && original.get("tag") == node.get("tag")
    {
        let original_props = original.get("props").and_then(Value::as_object);
        let unchanged_attributes = match (
            original_props.and_then(static_direct_attributes),
            runtime_direct_attributes(node),
        ) {
            (Some(original_attributes), Some(runtime_attributes)) => {
                original_attributes == runtime_attributes
            }
            _ => false,
        };
        if unchanged_attributes {
            // An opaque attribute and an absent runtime style are not
            // evidence of equality. Otherwise a removed declaration could
            // reappear on a tree with no live style object to override it.
            let inline_style_unchanged = match original_props.and_then(|props| props.get("style")) {
                Some(style) => html_attribute_string(style)
                    .is_some_and(|value| runtime_inline_style.as_ref() == Some(&value)),
                None => runtime_inline_style.is_none(),
            };
            copy_style_evidence(
                node,
                original,
                "style",
                inline_style_unchanged,
                stable_context,
            );
            copy_style_evidence(
                node,
                original,
                "unresolvedStyle",
                inline_style_unchanged,
                stable_context,
            );
            if let (Some(original_props), Some(props)) = (
                original_props,
                node.get_mut("props").and_then(Value::as_object_mut),
            ) {
                for (name, value) in original_props {
                    if name != "className"
                        && name.chars().any(char::is_uppercase)
                        && !reserved_scroll_prop(name)
                        && !reserved_popover_prop(name)
                    {
                        props.entry(name.clone()).or_insert_with(|| value.clone());
                    }
                }
            }
        }
    }
    if let Some(children) = node.get_mut("children").and_then(Value::as_array_mut) {
        for child in children {
            copy_static_document_evidence(child, evidence, paths, stable_context);
        }
    }
}

fn normalize_runtime_locations(
    value: &mut Value,
    model_files: &std::collections::BTreeSet<&str>,
    depth: usize,
) {
    if depth > 96 {
        return;
    }
    match value {
        Value::Object(object) => {
            if let Some(location) = object.get_mut("location")
                && let Some(location_object) = location.as_object_mut()
            {
                let valid = location_object
                    .get("file")
                    .and_then(Value::as_str)
                    .is_some_and(|file| model_files.contains(file));
                if !valid {
                    *location = json!({"file":"browserless-dom.json","line":1,"column":1,"start":0,"end":0});
                }
            }
            for child in object.values_mut() {
                normalize_runtime_locations(child, model_files, depth + 1);
            }
        }
        Value::Array(items) => {
            for child in items {
                normalize_runtime_locations(child, model_files, depth + 1);
            }
        }
        _ => {}
    }
}

fn unresolved_shadow_hosts(node: &Node) -> usize {
    let mut count = 0;
    if let Node::Element(element) = node {
        count += usize::from(element.shadow_tree_is_unresolved());
        if let Some(shadow_root) = &element.shadow_root
            && let Some(children) = &shadow_root.children
        {
            count += children.iter().map(unresolved_shadow_hosts).sum::<usize>();
        }
    }
    count
        + node
            .children()
            .into_iter()
            .map(unresolved_shadow_hosts)
            .sum::<usize>()
}

const SHADOW_ROOT_UNRESOLVED: &str = "shadow-root-unresolved";

fn model_with_executed_root(
    model: &SourceModel,
    component: &str,
    execution: &Value,
    project: Option<&Path>,
    base_url: &str,
    static_document: bool,
) -> Result<SourceModel, String> {
    let tree = execution
        .get("tree")
        .ok_or_else(|| "execution output has no settled DOM tree".to_owned())?;
    let selected = model
        .components
        .iter()
        .find(|entry| entry.id == component)
        .ok_or_else(|| format!("component {component} does not exist in the source model"))?;
    let dialog_binding = dialog::binding(model, component);
    let tree = if let Some(binding) = &dialog_binding {
        dialog::settled(execution, binding).ok_or("missing settled dialog")?
    } else {
        tree
    };
    let fragment_static_root = static_document && matches!(selected.root, Node::Fragment(_));
    let mut next_id = 0u64;
    let images = execution_image_evidence(execution);
    let canvases = execution_canvas_evidence(execution);
    let model_files: std::collections::BTreeSet<&str> =
        model.files.iter().map(|file| file.path.as_str()).collect();
    let mut root = if fragment_static_root {
        let mut fragment =
            serde_json::to_value(&selected.root).map_err(|error| error.to_string())?;
        let body = tree
            .get("children")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .find(|child| child.get("tag").and_then(Value::as_str) == Some("body"));
        let mut children = Vec::new();
        for child in body
            .and_then(|body| body.get("children"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|child| {
                !matches!(
                    child.get("tag").and_then(Value::as_str),
                    Some("script" | "template")
                )
            })
        {
            if let Some(mut converted) = convert_node(
                child,
                &mut next_id,
                project,
                base_url,
                &images,
                &canvases,
                &model_files,
            ) {
                attach_shadow_roots(
                    child,
                    &mut converted,
                    &mut next_id,
                    &ShadowConvertCtx {
                        project,
                        base_url,
                        images: &images,
                        canvases: &canvases,
                        model_files: &model_files,
                    },
                    false,
                )?;
                children.push(converted);
            }
        }
        fragment["children"] = Value::Array(children);
        fragment
    } else {
        let mut converted = convert_node(
            tree,
            &mut next_id,
            project,
            base_url,
            &images,
            &canvases,
            &model_files,
        )
        .ok_or_else(|| "execution output tree is not an element".to_owned())?;
        attach_shadow_roots(
            tree,
            &mut converted,
            &mut next_id,
            &ShadowConvertCtx {
                project,
                base_url,
                images: &images,
                canvases: &canvases,
                model_files: &model_files,
            },
            false,
        )?;
        converted
    };
    normalize_runtime_locations(&mut root, &model_files, 0);
    let layout_taint = non_finite_layout_answers(execution);
    let unresolved_scrolls = execution
        .pointer("/measurementReads/unresolvedScrolls")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let pending_resizes = execution
        .pointer("/measurementReads/pendingResizes")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    // Recorded offsets alone cannot prove that a renderer reproduced the same
    // scroll geometry or the same visible portion of the container.
    let element_scroll_moved = execution
        .pointer("/measurementReads/elementScrollMoved")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let unverified = layout_taint.is_some()
        || unresolved_scrolls > 0
        || pending_resizes > 0
        || element_scroll_moved;
    if unverified {
        stamp_layout_read_taint(&mut root);
    }
    if static_document && !fragment_static_root {
        let original = serde_json::to_value(&selected.root).map_err(|error| error.to_string())?;
        let evidence = static_document_evidence_map(&original);
        let (paths, _) = shipped_paths(execution)?;
        // Sibling order, ancestry and attribute selectors can affect nodes
        // other than the mutation target. Let expansion match the live tree.
        let stable_context = [
            "childListMutationCount",
            "attributeMutationCount",
            "characterDataMutationCount",
        ]
        .iter()
        .all(|key| execution["documentScripts"][key].as_u64() == Some(0))
            && paths.iter().all(|(current, original)| current == original)
            && execution["stylesheets"].as_array().is_some_and(|sheets| {
                sheets.iter().all(|sheet| {
                    matches!(sheet["kind"].as_str(), Some("style" | "link"))
                        && sheet["initial"] == true
                        && sheet["runtimeModified"] == false
                        && sheet["disabled"] == false
                        && sheet["status"] == "readable"
                })
            });
        copy_static_document_evidence(&mut root, &evidence, &paths, stable_context);
    }
    // Hash the same wire representation as before decoding the untrusted root.
    // Other screens and the compiled cascade never need a JSON round trip.
    let execution_bytes = serde_json::to_vec(&root).map_err(|error| error.to_string())?;
    // The mapped activation is proven only when the dialog opened as a modal one.
    if dialog_binding.is_some()
        && root["tag"] == "dialog"
        && let Some(props) = root.get_mut("props").and_then(Value::as_object_mut)
    {
        props.insert(
            DIALOG_MODAL_PROP.into(),
            literal(Value::String("true".into())),
        );
    }
    let root = serde_json::from_value(root)
        .map_err(|error| format!("executed DOM does not form a valid schema-v1 model: {error}"))?;
    let mut converted = model.with_component_root(selected, root);
    if dialog_binding.is_some() {
        converted.diagnostics.push(sm::Diagnostic{code:"dialog-presentation-unverified".into(), message:"The source button opened the dialog. Top-layer compositing and background inertness are unverified.".into(), location:Some(selected.location.clone())});
    }
    append_file_if_missing(&mut converted.files, &execution_bytes);
    dui_expand::select_page_styles(&mut converted, &selected.id).map_err(|e| e.to_string())?;
    // A proven static document can deliberately disable every sheet. The
    // empty runtime cascade then accounts for those map-time observations.
    // Keep incomplete documents and unreadable or missing sheets conservative.
    if static_document
        && !fragment_static_root
        && execution["stylesheets"].as_array().is_some_and(|sheets| {
            !sheets.is_empty()
                && sheets.iter().all(|sheet| {
                    sheet["initial"] == true
                        && sheet["disabled"] == true
                        && sheet["status"] == "readable"
                })
        })
        && let Some(document) = &mut converted.document_style
    {
        for evidence in &mut document.style_evidence {
            if converted
                .screens
                .iter()
                .any(|screen| screen.component == component && screen.id == evidence.screen)
            {
                evidence.observed.retain(|kind| {
                    matches!(
                        kind,
                        sm::StyleEvidenceKind::IncompleteDocument
                            | sm::StyleEvidenceKind::StyleAttribute
                    )
                });
            }
        }
    }
    if static_document
        && execution["documentScripts"]
            .as_object()
            .is_some_and(has_runtime_additions)
    {
        converted.diagnostics.push(sm::Diagnostic {
            code:"runtime-only-document-elements".into(),
            message:"Generated document elements have no shipped source. Their visual effects are unverified.".into(),
            location:None,
        });
    }
    let unresolved_shadow_count = unresolved_shadow_hosts(
        converted
            .components
            .iter()
            .find(|entry| entry.id == component)
            .map(|entry| &entry.root)
            .expect("selected component remains in the converted model"),
    );
    if unresolved_shadow_count > 0 {
        converted.diagnostics.push(sm::Diagnostic {
            code: SHADOW_ROOT_UNRESOLVED.to_owned(),
            message: format!("The executed document contains {unresolved_shadow_count} shadow host(s) whose content or scoped style evidence is outside the exact default-slot, empty-live-region, or empty-sheetless-tree proofs. Their light children are not credited as rendered content, generated shadow content is not attributed to a source box, and the screen is unverified ({SHADOW_ROOT_UNRESOLVED})."),
            location: None,
        });
    }
    converted.diagnostics.push(sm::Diagnostic {
        code: "browserless-execution".to_owned(),
        message: "Component root replaced by the settled browserless DOM; per-element data-dui-provenance attributes carry source-map/component-marker confidence.".to_owned(),
        location: None,
    });
    if never_settled_time_dependent(execution) {
        converted
            .diagnostics
            .push(never_settled_time_dependent_diagnostic(execution));
    } else if execution["settled"] == true
        && execution["timeStates"]["selection"].is_null()
        && let Some(due) = execution["timeStates"]["unfinishedFromMs"].as_u64()
    {
        let pending = execution["settle"]["pendingTimers"].as_u64().unwrap_or(0);
        converted.diagnostics.push(sm::Diagnostic {
            code: TIMER_DRAIN_INCOMPLETE.into(),
            location: None,
            message: format!("A drain bound stopped execution with {pending} virtual task(s) pending, the earliest due at {due} ms inside the time-state horizon. The combined document is drawn but may lack their effects, so the whole screen is unverified ({TIMER_DRAIN_INCOMPLETE}). Only completed deadlines are offered or selectable."),
        });
    }
    if unverified {
        let mut message = layout_taint
            .as_ref()
            .map(layout_read_taint_message)
            .unwrap_or_default();
        if pending_resizes > 0 {
            if !message.is_empty() {
                message.push(' ');
            }
            message.push_str(&format!("The layout bridge withheld {pending_resizes} ResizeObserver notification(s) without proven sizes. The screen is unverified and excluded from comparison."));
        }
        if unresolved_scrolls > 0 {
            if !message.is_empty() {
                message.push(' ');
            }
            let methods = execution
                .pointer("/measurementReads/reads")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter(|read| read["status"] == "unknown")
                .filter_map(|read| read["api"].as_str())
                .filter(|api| matches!(*api, "scrollIntoView" | "scrollTo" | "scroll" | "scrollBy"))
                .collect::<std::collections::BTreeSet<_>>();
            let kind = if methods.is_empty() {
                "element scroll".to_owned()
            } else {
                methods.into_iter().collect::<Vec<_>>().join(", ")
            };
            message.push_str(&format!("The layout bridge could not resolve {unresolved_scrolls} {kind} request(s). Their effects on later reads and event handlers are unknown. The screen is unverified and excluded from comparison."));
        }
        if element_scroll_moved {
            if !message.is_empty() {
                message.push(' ');
            }
            message.push_str("Element scrolling changed the viewport inside a container. The rendered scroll position is unverified and the screen is excluded from comparison.");
        }
        converted.diagnostics.push(sm::Diagnostic {
            code: LAYOUT_READ_UNKNOWN.to_owned(),
            message,
            location: None,
        });
    }
    if let Some(count) = execution["scriptAnimationCount"]
        .as_u64()
        .filter(|n| *n > 0)
    {
        converted.diagnostics.push(sm::Diagnostic {
            code: SCRIPT_ANIMATION_UNVERIFIED.to_owned(),
            message: format!("The executor tracked {count} script animation(s) without interpolating keyframes. Intermediate reads and their effects are unverified. No row of this screen is compared."),
            location: None,
        });
    }
    Ok(converted)
}

/// Per-element marker for the layout-read taint (#922). Declarations stay as observed, so the
/// executed screen is still drawn styled; the screen-level `layout-read-unknown` diagnostic makes
/// it `unverified`, and the oracle audit and geometry comparison exclude every row of it.
const LAYOUT_READ_TAINT_ATTRIBUTE: &str = "data-dui-layout-read";
/// Diagnostic code and `unverified` reason of a layout-read-tainted settled screen.
const LAYOUT_READ_UNKNOWN: &str = "layout-read-unknown";
const SCRIPT_ANIMATION_UNVERIFIED: &str = "script-animation-unverified";
/// Diagnostic code and `unverified` reason of the combined output of an execution that never
/// reached the quiet-settle condition. The per-element `time-dependent` markers still explain
/// which observed mutations participate, but timer chains can change text, attributes, structure,
/// and styles; the model has no per-value unresolved form for all of those facts, so the whole
/// screen is not verification evidence.
const NEVER_SETTLED_TIME_DEPENDENT: &str = "never-settled-time-dependent";
/// #1479: a drain bound stopped a settled execution while virtual work due inside the time-state
/// horizon was still pending. Such work never ran, so the combined document carries no
/// `time-dependent` mark for the values it would change. Work due only past the horizon is the
/// explicit `beyondHorizon` limit instead.
const TIMER_DRAIN_INCOMPLETE: &str = "timer-drain-incomplete";

fn never_settled_time_dependent(execution: &Value) -> bool {
    execution.get("settled") == Some(&Value::Bool(false))
        && execution.get("completedWithoutFatalError") == Some(&Value::Bool(true))
        && execution
            .pointer("/timeStates/selection")
            .is_none_or(Value::is_null)
}

fn never_settled_time_dependent_diagnostic(execution: &Value) -> sm::Diagnostic {
    let pending = execution
        .pointer("/settle/pendingTimers")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    sm::Diagnostic {
        code: NEVER_SETTLED_TIME_DEPENDENT.to_owned(),
        location: None,
        message: format!(
            "The document never reached the 500 ms DOM-quiet condition before a drain bound ({pending} timer(s) still pending). Timer or animation-frame chains can change text, attributes, structure, and styles after that bound, so the final observed document is drawn but the whole screen is unverified ({NEVER_SETTLED_TIME_DEPENDENT}); no row of it is compared."
        ),
    }
}

/// Non-finite layout answers the settled execution handed to application code: how many,
/// per API, and the first one. `None` when every answer was finite.
#[derive(Debug)]
struct LayoutReadTaint {
    count: u64,
    apis: Vec<(String, u64)>,
    first_api: Option<String>,
    first_xpath: Option<String>,
}

fn non_finite_layout_answers(execution: &Value) -> Option<LayoutReadTaint> {
    let answers = execution
        .get("measurementReads")
        .and_then(|reads| reads.get("nonFiniteAnswers"))?;
    let count = answers.get("count").and_then(Value::as_u64).unwrap_or(0);
    if count == 0 {
        return None;
    }
    let apis = answers
        .get("apis")
        .and_then(Value::as_object)
        .map(|apis| {
            apis.iter()
                .map(|(api, count)| (api.clone(), count.as_u64().unwrap_or(0)))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let first = answers.get("first");
    Some(LayoutReadTaint {
        count,
        apis,
        first_api: first
            .and_then(|first| first.get("api"))
            .and_then(Value::as_str)
            .map(str::to_owned),
        first_xpath: first
            .and_then(|first| first.get("xpath"))
            .and_then(Value::as_str)
            .map(str::to_owned),
    })
}

/// The taint covers the whole settled document. A non-finite answer can be stored and used
/// later by any code on any node, and it can make the code skip a mutation it would have made
/// in Chrome, so neither the read element, nor the nodes mutated after the read, nor the
/// subtree committed in the same task bounds what the answer influenced.
fn stamp_layout_read_taint(node: &mut Value) {
    if node.get("kind").and_then(Value::as_str) == Some("element")
        && let Some(props) = node.get_mut("props").and_then(Value::as_object_mut)
    {
        props.insert(
            LAYOUT_READ_TAINT_ATTRIBUTE.into(),
            literal(Value::String("unknown".to_owned())),
        );
    }
    if let Some(children) = node.get_mut("children").and_then(Value::as_array_mut) {
        for child in children {
            stamp_layout_read_taint(child);
        }
    }
}

fn layout_read_taint_message(taint: &LayoutReadTaint) -> String {
    let apis = taint
        .apis
        .iter()
        .map(|(api, count)| format!("{api} x{count}"))
        .collect::<Vec<_>>()
        .join(", ");
    let first = match (&taint.first_api, &taint.first_xpath) {
        (Some(api), Some(xpath)) => format!(" The first was {api} on {xpath}."),
        (Some(api), None) => format!(" The first was {api}."),
        _ => String::new(),
    };
    format!(
        "Application code received {} unproven layout answer(s) before settle ({apis}).{first} A branch taken on such an answer is not a fact, and it can change or leave unchanged any node, so the settled screen is unverified ({LAYOUT_READ_UNKNOWN}): its observed styles are drawn, and no row of it is compared.",
        taint.count
    )
}

fn deterministic_template_route_input(template: &str) -> Option<String> {
    let mut changed = false;
    let mut parts = Vec::new();
    for part in template.split('/') {
        if part.is_empty() {
            continue;
        }
        if part.starts_with('*') {
            return None;
        }
        if part.len() > 1 && (part.starts_with(':') || part.starts_with('$')) {
            changed = true;
            parts.push("mock");
        } else {
            parts.push(part);
        }
    }
    changed.then(|| format!("/{}", parts.join("/")))
}

fn execution_base_url(
    options: &ExecuteOptions,
    execution: &Map<String, Value>,
    model: &SourceModel,
    component: &str,
) -> Result<(String, bool), String> {
    if let Some(url) = &options.base_url {
        return Ok((absolute_base_url(url), false));
    }
    let explicit_hash = execution.get("routingMode").and_then(Value::as_str) == Some("hash");
    if let Some(url) = execution.get("url").and_then(Value::as_str) {
        if explicit_hash
            && !url.contains('#')
            && !url.starts_with("http://")
            && !url.starts_with("https://")
        {
            return Ok((absolute_route_url(url, true), false));
        }
        return Ok((absolute_base_url(url), false));
    }
    if let Some(route) = options
        .route
        .clone()
        .or_else(|| concrete_route_for_component(model, component))
    {
        let mut url = absolute_route_url(&route, explicit_hash);
        // Screen matching normalizes a trailing slash. A directory index
        // needs it back on the document URL for relative resource resolution.
        if !explicit_hash && !url.ends_with('/') {
            let path = normalize_route_path(&route);
            let directory = format!("{path}/");
            let file = format!("{}index.html", directory.trim_start_matches('/'));
            let mut matches = model.screens.iter().filter(|s| {
                s.component == component
                    && s.route
                        .as_deref()
                        .is_some_and(|r| r == path || r == directory)
            });
            if let Some(screen) = matches.next()
                && matches.next().is_none()
                && screen.route.as_deref() == Some(directory.as_str())
                && screen.location.file == file
            {
                url.push('/');
            }
        }
        return Ok((url, false));
    }
    if let Some(template) = route_template_for_component(model, component) {
        if let Some(route) = deterministic_template_route_input(&template) {
            return Ok((absolute_route_url(&route, explicit_hash), true));
        }
        return Err(format!(
            "execution-input-missing: route template {template} requires concrete route inputs in the selected state"
        ));
    }
    Ok(("https://dui.local/".to_owned(), false))
}

const LAYOUT_BRIDGE_MAX_ROUNDS: u32 = 4;
const RUNTIME_INLINE_STYLE_PROP: &str = "data-dui-execution-inline-style";

fn empty_runtime_cascade() -> sm::BuiltCssCascade {
    sm::BuiltCssCascade {
        version: 1,
        support_baseline: Some(sm::BuiltCssSupportBaseline {
            engine: sm::BuiltCssSupportEngine::Chromium,
            data_version: dui_css::supports::SUPPORT_DATA_VERSION.into(),
        }),
        layers: Vec::new(),
        rules: Vec::new(),
        registered_properties: Vec::new(),
        keyframes: Vec::new(),
        candidate_sets: Vec::new(),
        match_limits: Vec::new(),
        unknown_sheets: Vec::new(),
    }
}

fn runtime_sheet_css(css: &str, media: &str) -> String {
    let media = media.trim();
    if media.is_empty() || media.eq_ignore_ascii_case("all") {
        css.to_owned()
    } else {
        format!("@media {media} {{\n{css}\n}}")
    }
}

/// Whether a sheet's rules can change any cascade decision: style rules, layer order,
/// registered custom properties, keyframes, or a feature the parser could not model. A sheet
/// of only `@font-face` (and `@charset`) rules changes which fonts exist, not any cell.
fn runtime_sheet_has_cascade_rules(path: &str, css: &str) -> bool {
    let Ok(file) = dui_css::StylesheetFile::parse(path, css.to_owned()) else {
        return true;
    };
    let table = dui_css::parse_file(&file).model;
    !(table.rules.is_empty()
        && table.layers.is_empty()
        && table.registered_properties.is_empty()
        && table.keyframes.is_empty()
        && table.match_limits.is_empty())
}

const RUNTIME_IMPORT_DEPTH: usize = 4;

/// Why the `@import` closure of a readable sheet is not represented exactly, if it is not.
/// A remote import is resolved against the sheet's URL and read from the remote resources
/// the shell passed to the executor (#935). A browser certainly refuses a cross-origin
/// response with a declared non-`text/css` content type, so such an import contributes no
/// rules; an untyped response (absent or empty `Content-Type`, or
/// `application/x-unknown-content-type`) is not a proven refusal because Chrome still
/// applies it, so it leaves its owning sheet unknown. A fetched import whose rules could
/// change a cell is not placed in the runtime table yet, so the sheet stays unknown; any
/// other import that was not read is unknown too.
fn runtime_sheet_import_gap(
    sheet_url: Option<&url::Url>,
    path: &str,
    css: &str,
    remote: &Map<String, Value>,
    depth: usize,
) -> Option<String> {
    let Ok(file) = dui_css::StylesheetFile::parse(path, css.to_owned()) else {
        return Some("the sheet could not be parsed for @import rules".to_owned());
    };
    for import in dui_css::fonts::scan_fonts(&file).imports {
        let absolute = match sheet_url {
            Some(base) => base.join(&import.url).ok(),
            None => url::Url::parse(&import.url).ok(),
        }
        .filter(|url| matches!(url.scheme(), "http" | "https"))
        .map(|mut url| {
            url.set_fragment(None);
            url
        });
        let entry = absolute
            .as_ref()
            .and_then(|url| remote.get(url.as_str()))
            .and_then(Value::as_object);
        let (Some(url), Some(entry)) = (absolute.as_ref(), entry) else {
            return Some("an @import in the sheet is not resolved".to_owned());
        };
        if entry.get("status").and_then(Value::as_str) != Some("fetched") {
            let reason = entry
                .get("reason")
                .and_then(Value::as_str)
                .unwrap_or("it could not be read");
            return Some(format!("remote @import {url} was not read: {reason}"));
        }
        let content_type = entry.get("contentType").and_then(Value::as_str);
        let refused = entry
            .get("stylesheetRefused")
            .and_then(Value::as_bool)
            .unwrap_or_else(|| {
                dui_built_css::remote::stylesheet_content_type_refused(content_type)
            });
        if refused {
            // A browser certainly refuses a declared non-text/css response: no rules.
            continue;
        }
        if content_type
            .map(dui_built_css::remote::mime_essence)
            .as_deref()
            != Some("text/css")
        {
            let described = dui_built_css::remote::describe_content_type(content_type);
            return Some(format!(
                "remote @import {url} content type is not proven ({described}); a browser may still apply it as CSS"
            ));
        }
        let body = entry
            .get("body")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let import_path = format!("{path}#import-{depth}");
        if runtime_sheet_has_cascade_rules(&import_path, body) {
            return Some(format!(
                "remote @import {url} has rules that the browserless cascade does not place"
            ));
        }
        if depth >= RUNTIME_IMPORT_DEPTH {
            return Some(format!(
                "remote @import {url} exceeds the import depth bound"
            ));
        }
        let final_url = entry
            .get("finalUrl")
            .and_then(Value::as_str)
            .and_then(|text| url::Url::parse(text).ok())
            .unwrap_or_else(|| url.clone());
        if let Some(gap) =
            runtime_sheet_import_gap(Some(&final_url), &import_path, body, remote, depth + 1)
        {
            return Some(gap);
        }
    }
    None
}

/// The standards-level bound on where an unknown sheet applies. The `media` value
/// observed at settle bounds a sheet only when no network load is still pending for
/// it: a link whose rules were not read, or any sheet with an unresolved `@import`,
/// would finish loading under browser conditions and fire `load`, and a handler may
/// then change `media` (CSSOM `MediaList`). Such sheets stay unbounded.
fn unknown_sheet_media_bound(media: &str, load_pending: bool) -> Vec<sm::BuiltCssMediaCondition> {
    let media = media.trim();
    if load_pending || media.is_empty() || media.eq_ignore_ascii_case("all") {
        return Vec::new();
    }
    vec![dui_css::cascade::media_condition(media)]
}

/// Build the author cascade observed by the settled execution. The probe output is the
/// ordering evidence: document owner nodes first, then adopted sheets. Every sheet is
/// parsed through the same concatenated built-CSS path instead of being simulated.
/// `remote` is the remote stylesheet input the shell gave the executor.
fn runtime_stylesheet_cascade(
    execution: &Value,
    remote: &Map<String, Value>,
) -> Option<(sm::BuiltCssCascade, Vec<sm::Diagnostic>)> {
    let sheets = execution.get("stylesheets")?.as_array()?;
    let mut owned = Vec::<(String, String)>::new();
    // Per entry of `owned`: the sheet position, its URL and its settled media.
    let mut owned_sheets = Vec::<(u32, Option<String>, String)>::new();
    let mut unknown_sheets = Vec::<sm::BuiltCssUnknownSheet>::new();
    for (position, sheet) in sheets.iter().enumerate() {
        if sheet.get("disabled").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        // A declared failed load is an observed load failure: the sheet has no rules.
        if sheet.get("status").and_then(Value::as_str) == Some("failed") {
            continue;
        }
        let readable = sheet.get("status").and_then(Value::as_str) == Some("readable");
        let unsupported_reason = sheet.get("unsupportedReason").and_then(Value::as_str);
        let kind = sheet
            .get("kind")
            .and_then(Value::as_str)
            .unwrap_or("stylesheet");
        let serialized_css = sheet.get("cssText").and_then(Value::as_str);
        let css = if kind == "style"
            && sheet.get("initial").and_then(Value::as_bool) == Some(true)
            && sheet.get("runtimeModified").and_then(Value::as_bool) != Some(true)
        {
            sheet
                .get("initialText")
                .and_then(Value::as_str)
                .or(serialized_css)
        } else {
            serialized_css
        };
        let path = format!("browserless-runtime-stylesheet/{position:04}-{kind}.css");
        // Relative URLs in a sheet resolve against the sheet's own URL (its final URL after
        // redirects for a remote sheet), and against the document for a `<style>` element.
        let sheet_url = sheet
            .get("finalUrl")
            .or_else(|| sheet.get("resolvedHref"))
            .or_else(|| execution.get("settledUrl"))
            .and_then(Value::as_str)
            .and_then(|text| url::Url::parse(text).ok());
        let import_gap = if readable {
            css.and_then(|css| runtime_sheet_import_gap(sheet_url.as_ref(), &path, css, remote, 0))
        } else {
            None
        };
        let css_has_import = import_gap.is_some();
        let media = sheet
            .get("media")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let unknown_reason = if !readable {
            Some(
                sheet
                    .get("reason")
                    .and_then(Value::as_str)
                    .unwrap_or("the sheet's rules could not be read")
                    .to_owned(),
            )
        } else if let Some(reason) = unsupported_reason {
            Some(reason.to_owned())
        } else if let Some(gap) = import_gap {
            Some(gap)
        } else if css.is_none() {
            Some("the sheet's rules could not be read".to_owned())
        } else {
            None
        };
        if let Some(reason) = unknown_reason {
            let load_pending =
                (kind == "link" && !readable) || unsupported_reason.is_some() || css_has_import;
            let href = sheet
                .get("resolvedHref")
                .and_then(Value::as_str)
                .or_else(|| sheet.get("href").and_then(Value::as_str))
                .filter(|href| !href.is_empty())
                .map(str::to_owned);
            unknown_sheets.push(sm::BuiltCssUnknownSheet {
                position: position as u32,
                href,
                reason,
                when: unknown_sheet_media_bound(media, load_pending),
            });
        }
        if !readable {
            continue;
        }
        let Some(css) = css else {
            continue;
        };
        owned.push((path, runtime_sheet_css(css, media)));
        let href = sheet
            .get("resolvedHref")
            .and_then(Value::as_str)
            .or_else(|| sheet.get("href").and_then(Value::as_str))
            .filter(|href| !href.is_empty())
            .map(str::to_owned);
        owned_sheets.push((position as u32, href, media.to_owned()));
    }
    let whole_document_unreadable = |reason: &str| {
        let mut table = empty_runtime_cascade();
        table.unknown_sheets.push(sm::BuiltCssUnknownSheet {
            position: 0,
            href: None,
            reason: reason.to_owned(),
            when: Vec::new(),
        });
        table
    };
    let table_pair = if owned.is_empty() {
        (empty_runtime_cascade(), Vec::new())
    } else {
        let sources: Vec<_> = owned
            .iter()
            .enumerate()
            .map(|(index, (path, css))| dui_css::StylesheetSource {
                path,
                src: css,
                order_tied: false,
                order_group: index as u32,
            })
            .collect();
        let Ok(combined) = dui_css::combine_sources(&sources) else {
            return Some((
                whole_document_unreadable(
                    "the document's runtime stylesheets could not be combined",
                ),
                Vec::new(),
            ));
        };
        let Ok(file) = dui_css::StylesheetFile::parse("<dui-runtime-css>.css", combined.src) else {
            return Some((
                whole_document_unreadable("the document's runtime stylesheets could not be parsed"),
                Vec::new(),
            ));
        };
        // Recoverable syntax errors are handled per rule by the same parser the map path
        // uses for build CSS; they do not make the whole document unreadable.
        // A browser parses every sheet on its own. A top-level node that runs across a sheet
        // boundary in the concatenated parse means the rules after it were not read the way
        // the browser reads them, so every sheet it spans is unknown.
        for index in sheets_spanned_by_parse_errors(&file, &combined.segments) {
            let Some((position, href, media)) = owned_sheets.get(index) else {
                continue;
            };
            unknown_sheets.push(sm::BuiltCssUnknownSheet {
                position: *position,
                href: href.clone(),
                reason: "css-parse: a syntax error, unclosed block or unterminated comment runs across this sheet's boundary, so its rules were not read as a browser reads them".to_owned(),
                when: unknown_sheet_media_bound(media, false),
            });
        }
        // Sheet starts keep each sheet's CSS Namespaces scope while source order remains
        // document-wide.
        let sheet_starts: Vec<u32> = combined
            .segments
            .iter()
            .map(|segment| segment.start)
            .collect();
        let mut parsed = dui_css::parse_concatenated_file(&file, &sheet_starts);
        dui_css::finish_concatenated_cascade(&mut parsed, &combined.segments, &combined.line_maps);
        let mut table = parsed.model;
        table.candidate_sets.clear();
        (table, parsed.drops)
    };
    unknown_sheets.sort_by_key(|sheet| sheet.position);
    unknown_sheets.dedup_by_key(|sheet| sheet.position);
    let (mut table, drops) = table_pair;
    table.unknown_sheets = unknown_sheets;
    Some((table, drops))
}

/// Indexes of the concatenated segments whose parse is not their own. A browser parses each
/// sheet on its own, so in a faithful concatenated parse every top-level node lies inside one
/// segment. A node that runs across a boundary (a syntax error the parser could not recover
/// from, an unclosed block or an unterminated comment) has taken text of the next sheet, so
/// every segment it spans is reported.
fn sheets_spanned_by_parse_errors(
    file: &dui_css::StylesheetFile,
    segments: &[dui_css::BuiltCssSegment],
) -> BTreeSet<usize> {
    let mut out = BTreeSet::new();
    if segments.len() < 2 {
        return out;
    }
    let segment_at = |byte: usize| {
        segments
            .iter()
            .position(|segment| (byte as u32) < segment.end)
            .unwrap_or(segments.len() - 1)
    };
    let root = file.tree.root_node();
    let mut cursor = root.walk();
    for node in root.children(&mut cursor) {
        if node.end_byte() <= node.start_byte() {
            continue;
        }
        let first = segment_at(node.start_byte());
        let last = segment_at(node.end_byte() - 1);
        if first != last {
            out.extend(first..=last);
        }
    }
    out
}

fn append_runtime_stylesheet_files(model: &mut SourceModel, execution: &Value) {
    let Some(sheets) = execution.get("stylesheets").and_then(Value::as_array) else {
        return;
    };
    for (position, sheet) in sheets.iter().enumerate() {
        let Some(css) = sheet.get("cssText").and_then(Value::as_str) else {
            continue;
        };
        let kind = sheet
            .get("kind")
            .and_then(Value::as_str)
            .unwrap_or("stylesheet");
        let path = format!("browserless-runtime-stylesheet/{position:04}-{kind}.css");
        if model.files.iter().any(|file| file.path == path) {
            continue;
        }
        let file = sm::SourceFile {
            path: path.clone(),
            language: sm::Language::Css,
            sha256: sha256_hex(css.as_bytes()),
            imports: Vec::new(),
        };
        let index = model
            .files
            .iter()
            .position(|existing| existing.path > path)
            .unwrap_or(model.files.len());
        model.files.insert(index, file);
    }
}

fn project_relative_evidence_path(path: &str, project_root: &Path) -> Option<String> {
    let input = Path::new(path);
    let full = input.canonicalize().unwrap_or_else(|_| input.to_path_buf());
    let root = project_root
        .canonicalize()
        .unwrap_or_else(|_| project_root.to_path_buf());
    full.strip_prefix(root)
        .ok()
        .map(|path| path.to_string_lossy().replace('\\', "/"))
        .filter(|path| !path.is_empty())
}

fn numeric_u32(value: Option<&Value>) -> Option<u32> {
    value
        .and_then(Value::as_u64)
        .and_then(|value| u32::try_from(value).ok())
}

fn record_initial_stylesheet_evidence(
    model: &mut SourceModel,
    execution: &Value,
    project_root: &Path,
    html: &Path,
) {
    let Some(sheets) = execution.get("stylesheets").and_then(Value::as_array) else {
        return;
    };
    let screens: Vec<String> = model
        .screens
        .iter()
        .map(|screen| screen.id.clone())
        .collect();
    if screens.is_empty() {
        return;
    }
    let html_file = html
        .canonicalize()
        .ok()
        .and_then(|path| project_relative_evidence_path(&path.to_string_lossy(), project_root));
    for (position, sheet) in sheets.iter().enumerate() {
        if sheet.get("initial").and_then(Value::as_bool) != Some(true) {
            continue;
        }
        let kind = sheet
            .get("kind")
            .and_then(Value::as_str)
            .unwrap_or("stylesheet");
        let observed = if kind == "style" {
            sm::StyleEvidenceKind::StyleElement
        } else {
            sm::StyleEvidenceKind::StylesheetLink
        };
        let href = sheet
            .get("resolvedHref")
            .and_then(Value::as_str)
            .or_else(|| sheet.get("href").and_then(Value::as_str))
            .filter(|href| !href.is_empty())
            .map(str::to_owned);
        let file = sheet
            .get("file")
            .and_then(Value::as_str)
            .and_then(|file| project_relative_evidence_path(file, project_root))
            .or_else(|| {
                if kind == "style" {
                    html_file.clone()
                } else {
                    None
                }
            });
        let cascade_file = Some(format!(
            "browserless-runtime-stylesheet/{position:04}-{kind}.css"
        ));
        if sheet.get("status").and_then(Value::as_str) == Some("readable")
            && sheet.get("disabled").and_then(Value::as_bool) != Some(true)
        {
            let readable = sm::ReadableStylesheet {
                href: href.clone(),
                file,
                cascade_file,
                source_start: numeric_u32(sheet.get("sourceStartByte")),
                source_end: numeric_u32(sheet.get("sourceEndByte")),
            };
            let document = model.document_style.get_or_insert_with(Default::default);
            for screen in &screens {
                document.record_readable_stylesheet(screen, Some(observed), readable.clone());
            }
        }
        // A failed load (a declared failure, or a response the executor refused as a
        // stylesheet) is a known fact: the sheet has no rules. It is not incomplete style
        // evidence; `record_failed_stylesheet_loads` reports it.
        let unreadable_initial = sheet.get("status").and_then(Value::as_str) == Some("unreadable");
        if unreadable_initial {
            let reason = sheet
                .get("reason")
                .and_then(Value::as_str)
                .unwrap_or("An initial document stylesheet could not be read.")
                .to_owned();
            if !model.diagnostics.iter().any(|diagnostic| {
                diagnostic.code == "initial-stylesheet-unreadable" && diagnostic.message == reason
            }) {
                model.diagnostics.push(sm::Diagnostic {
                    code: "initial-stylesheet-unreadable".into(),
                    message: reason.clone(),
                    location: None,
                });
            }
            let href = href
                .or_else(|| {
                    sheet
                        .get("ownerXpath")
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                })
                .unwrap_or_else(|| kind.to_owned());
            let document = model.document_style.get_or_insert_with(Default::default);
            for screen in &screens {
                document.record_style_evidence(
                    screen,
                    Some(observed),
                    Some(sm::UnreadableStylesheet {
                        href: href.clone(),
                        reason: reason.clone(),
                    }),
                );
            }
        }
    }
}

/// Every stylesheet whose load failed contributes no rules. The executor gives the reason,
/// for example the href and the content type of a response it refused as a stylesheet.
fn record_failed_stylesheet_loads(model: &mut SourceModel, execution: &Value) {
    let Some(sheets) = execution.get("stylesheets").and_then(Value::as_array) else {
        return;
    };
    for sheet in sheets {
        if sheet.get("status").and_then(Value::as_str) != Some("failed") {
            continue;
        }
        let href = sheet
            .get("resolvedHref")
            .and_then(Value::as_str)
            .or_else(|| sheet.get("href").and_then(Value::as_str))
            .filter(|href| !href.is_empty())
            .unwrap_or("stylesheet");
        let reason = sheet
            .get("reason")
            .and_then(Value::as_str)
            .unwrap_or("the stylesheet load failed");
        let message = format!("{href}: {reason}");
        if !model.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "stylesheet-load-failed" && diagnostic.message == message
        }) {
            model.diagnostics.push(sm::Diagnostic {
                code: "stylesheet-load-failed".into(),
                message,
                location: None,
            });
        }
    }
}

/// The executed document's own sheets replace the map-time sheet evidence: readable sheets
/// (checked against the replaced table) and unreadable ones alike. A map-time entry for a
/// remote sheet the shell has since read (#935) would otherwise keep claiming the sheet is
/// unread. The executed document's initial sheets are recorded next, readable or not.
fn supersede_static_readable_stylesheets(model: &mut SourceModel) {
    let Some(document) = model.document_style.as_mut() else {
        return;
    };
    document.external_stylesheets.clear();
    for evidence in &mut document.style_evidence {
        evidence
            .readable_stylesheets
            .retain(|sheet| sheet.cascade_file.is_some());
        evidence.unreadable_stylesheets.clear();
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum FontMediaState {
    No,
    Unknown,
    Yes,
}

impl FontMediaState {
    fn or(self, other: Self) -> Self {
        match (self, other) {
            (Self::Yes, _) | (_, Self::Yes) => Self::Yes,
            (Self::No, Self::No) => Self::No,
            _ => Self::Unknown,
        }
    }
    fn not(self) -> Self {
        match self {
            Self::Yes => Self::No,
            Self::No => Self::Yes,
            Self::Unknown => Self::Unknown,
        }
    }
}

fn media_list_parts(input: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut depth = 0usize;
    let mut quote = None;
    for (index, byte) in input.bytes().enumerate() {
        if let Some(mark) = quote {
            if byte == mark {
                quote = None;
            }
            continue;
        }
        match byte {
            b'"' | b'\'' => quote = Some(byte),
            b'(' => depth += 1,
            b')' => depth = depth.saturating_sub(1),
            b',' if depth == 0 => {
                out.push(&input[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    out.push(&input[start..]);
    out
}

/// Evaluate the settled `media` attribute for the screen medium. This is deliberately
/// tri-state: unsupported query logic stays unknown instead of guessing either branch.
fn media_screen_state(
    media: Option<&str>,
    viewport_width: f64,
    viewport_height: Option<f64>,
    preference: Option<sm::ColorScheme>,
) -> FontMediaState {
    let Some(media) = media else {
        return FontMediaState::Yes;
    };
    if media.trim().is_empty() {
        return FontMediaState::Yes;
    }
    let mut state = FontMediaState::No;
    for part in media_list_parts(media) {
        let mut query = part.trim().to_ascii_lowercase();
        if query.is_empty() {
            state = state.or(FontMediaState::Unknown);
            continue;
        }
        let mut negate = false;
        if let Some(rest) = query.strip_prefix("not ") {
            negate = true;
            query = rest.trim().to_owned();
        }
        if let Some(rest) = query.strip_prefix("only ") {
            query = rest.trim().to_owned();
        }
        let (medium, features) = if query.starts_with('(') {
            ("all", query.as_str())
        } else {
            match query.split_once(char::is_whitespace) {
                Some((medium, rest)) => (medium, rest.trim()),
                None => (query.as_str(), ""),
            }
        };
        let mut item = if medium == "print"
            || (medium != "screen" && medium != "all" && !medium.starts_with('('))
        {
            // A sheet for another medium never applies to the screen medium.
            FontMediaState::No
        } else {
            let features = features
                .strip_prefix("and")
                .map(str::trim)
                .unwrap_or(features);
            if features.is_empty() {
                FontMediaState::Yes
            } else {
                let viewport = dui_expand::Viewport {
                    width: viewport_width,
                    height: viewport_height,
                    initial_font_size: 16.0,
                    color_scheme: None,
                    media: dui_expand::MediaEnvironment {
                        screen_size: viewport_height.map(|h| (viewport_width as u32, h as u32)),
                        prefers_color_scheme: preference,
                        ..Default::default()
                    },
                };
                match dui_expand::media_query_match(
                    &dui_css::cascade::media_condition(features),
                    Some(viewport),
                    None,
                ) {
                    dui_expand::MediaQueryMatch::DoesNotMatch => FontMediaState::No,
                    dui_expand::MediaQueryMatch::Unknown => FontMediaState::Unknown,
                    dui_expand::MediaQueryMatch::Matches => FontMediaState::Yes,
                }
            }
        };
        if negate {
            item = item.not();
        }
        state = state.or(item);
        if state == FontMediaState::Yes {
            break;
        }
    }
    state
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum FontSheetApplicability {
    Applies,
    DoesNotApply,
    Unknown,
}

fn font_sheet_applicability(
    sheet: &Value,
    viewport_width: f64,
    viewport_height: Option<f64>,
    preference: Option<sm::ColorScheme>,
) -> FontSheetApplicability {
    if sheet.get("disabled").and_then(Value::as_bool) == Some(true)
        || sheet.get("status").and_then(Value::as_str) == Some("failed")
    {
        return FontSheetApplicability::DoesNotApply;
    }
    if sheet.get("status").and_then(Value::as_str) != Some("readable") {
        return FontSheetApplicability::Unknown;
    }
    match media_screen_state(
        sheet.get("media").and_then(Value::as_str),
        viewport_width,
        viewport_height,
        preference,
    ) {
        FontMediaState::Yes => FontSheetApplicability::Applies,
        FontMediaState::No => FontSheetApplicability::DoesNotApply,
        FontMediaState::Unknown => FontSheetApplicability::Unknown,
    }
}

fn stylesheet_identity_candidates(sheet: &Value, project_root: &Path) -> BTreeSet<String> {
    let canonical_project_root = project_root
        .canonicalize()
        .unwrap_or_else(|_| project_root.to_path_buf());
    let mut out = BTreeSet::new();
    for key in ["finalUrl", "resolvedHref", "href"] {
        if let Some(value) = sheet.get(key).and_then(Value::as_str)
            && !value.is_empty()
        {
            out.insert(value.to_owned());
        }
    }
    if let Some(file) = sheet.get("file").and_then(Value::as_str)
        && !file.is_empty()
    {
        out.insert(file.to_owned());
        let path = Path::new(file);
        if let Ok(relative) = path.strip_prefix(&canonical_project_root) {
            out.insert(relative.to_string_lossy().replace('\\', "/"));
        } else if let Ok(relative) = path.strip_prefix(project_root) {
            out.insert(relative.to_string_lossy().replace('\\', "/"));
        } else if path.is_relative() {
            out.insert(path.to_string_lossy().replace('\\', "/"));
        }
    }
    out
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct ExecutedFontFaceProof {
    family: String,
    style: String,
    weight: String,
    stretch: String,
    display: String,
    unicode_range: String,
    asset_hashes: Vec<String>,
}

fn font_value_norm(value: &str) -> String {
    value
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase()
}

fn font_range_norm(value: &str) -> String {
    value
        .split_whitespace()
        .collect::<String>()
        .to_ascii_lowercase()
}

fn font_family_norm(value: &str) -> String {
    let trimmed = value.trim();
    let unquoted = if trimmed.len() >= 2
        && matches!(trimmed.as_bytes()[0], b'"' | b'\'')
        && trimmed.as_bytes()[trimmed.len() - 1] == trimmed.as_bytes()[0]
    {
        &trimmed[1..trimmed.len() - 1]
    } else {
        trimmed
    };
    unquoted.split_whitespace().collect::<Vec<_>>().join(" ")
}

// Inline declarations share the document path, but not necessarily its
// applicability. Bind only the unchanged, unique byte range of the actual
// embedded sheet. A different style tag must never lend its media evidence.
struct InlineFontDocument {
    file: String,
    text: String,
    root: PathBuf,
    url: url::Url,
}

impl InlineFontDocument {
    fn verified(
        model: &SourceModel,
        execution: &Value,
        project: &Path,
        html: &Path,
    ) -> Option<Self> {
        let input = execution.get("input")?;
        let root = Path::new(input.get("root")?.as_str()?)
            .canonicalize()
            .ok()?;
        let html = html.canonicalize().ok()?;
        if !root.starts_with(project.canonicalize().ok()?)
            || Path::new(input.get("html")?.as_str()?)
                .canonicalize()
                .ok()?
                != html
            || !html.starts_with(&root)
            || !html.is_file()
            || html.metadata().ok()?.len() > 8 * 1024 * 1024
        {
            return None;
        }
        let file = project_relative_evidence_path(html.to_str()?, project)?;
        let source = model.files.iter().find(|source| source.path == file)?;
        let text = fs::read_to_string(&html).ok()?;
        if source.sha256 != sha256_hex(text.as_bytes()) {
            return None;
        }
        let url = url::Url::parse(input.get("baseUrl")?.as_str()?).ok()?;
        if !matches!(url.scheme(), "http" | "https") {
            return None;
        }
        Some(Self {
            file,
            text,
            root,
            url,
        })
    }

    fn start(&self, sheet: &Value, css: &str) -> Option<u32> {
        let start = numeric_u32(sheet.get("sourceStartByte"))?;
        let end = numeric_u32(sheet.get("sourceEndByte"))?;
        (sheet["initial"] == true
            && sheet["runtimeModified"] == false
            && sheet["usesDocumentUrl"] == true
            && sheet["initialText"] == css
            && sheet["initialCssText"] == css
            && !css.is_empty()
            && self.text.get(start as usize..end as usize) == Some(css)
            && self.text.match_indices(css).take(2).count() == 1)
            .then_some(start)
    }
}

// Mounted sheets can reference a different file at the same URL as a source-tree
// font. Prove the public sheet location and the exact local bytes under this build.
fn mounted_font_path(
    input: &Value,
    project: &Path,
    sheet: &Value,
    inline: Option<&InlineFontDocument>,
    source: &str,
) -> Option<PathBuf> {
    let prefix = input.get("assetPrefix")?.as_str()?;
    let root = Path::new(input.get("root")?.as_str()?)
        .canonicalize()
        .ok()?;
    if !valid_asset_prefix(prefix) || !root.starts_with(project.canonicalize().ok()?) {
        return None;
    }
    let page = url::Url::parse(input.get("baseUrl")?.as_str()?).ok()?;
    let local = |url: &url::Url| {
        if url.origin() != page.origin() || !url.username().is_empty() || url.password().is_some() {
            return None;
        }
        let tail = url.path().strip_prefix(prefix)?;
        if tail.contains('%') || tail.split('/').any(|s| matches!(s, "" | "." | "..")) {
            return None;
        }
        let file = root.join(tail);
        (file.canonicalize().ok()? == file && file.is_file()).then_some(file)
    };
    let base = if let Some(doc) = inline {
        doc.url.clone()
    } else {
        let link = url::Url::parse(sheet.get("resolvedHref")?.as_str()?).ok()?;
        if local(&link)?
            != Path::new(sheet.get("file")?.as_str()?)
                .canonicalize()
                .ok()?
        {
            return None;
        }
        link
    };
    local(&base.join(source).ok()?)
}

fn executed_font_asset_hashes(
    sheet: &Value,
    src: &str,
    project: &Path,
    inline: Option<&InlineFontDocument>,
    mount: Option<&Value>,
) -> Option<Vec<String>> {
    let entries = dui_css::fonts::parse_font_src(src);
    if entries.is_empty() {
        return None;
    }
    let mut hashes = Vec::new();
    for (url, _) in entries {
        let url = url?;
        if url.starts_with("data:")
            || url.starts_with("http:")
            || url.starts_with("https:")
            || url.starts_with("//")
        {
            return None;
        }
        let path_text = url.split(['?', '#']).next().unwrap_or_default();
        if path_text.is_empty() || path_text.contains('\0') {
            return None;
        }
        if path_text.contains(['\\', ':', '%']) {
            return None;
        }
        let path = if let Some(input) = mount {
            mounted_font_path(input, project, sheet, inline, &url)?
        } else if let Some(doc) = inline {
            let resolved = doc.url.join(&url).ok()?;
            if resolved.origin() != doc.url.origin() {
                return None;
            }
            let path = doc
                .root
                .join(resolved.path().strip_prefix('/')?)
                .canonicalize()
                .ok()?;
            if !path.starts_with(&doc.root) {
                return None;
            }
            path
        } else {
            // Linked sheets have their own directory. Absolute web paths
            // must not be interpreted as host filesystem paths.
            if Path::new(path_text).is_absolute() {
                return None;
            }
            let file = Path::new(sheet.get("file")?.as_str()?);
            let path = file.parent()?.join(path_text).canonicalize().ok()?;
            if !path.starts_with(project.canonicalize().ok()?) {
                return None;
            }
            path
        };
        let meta = path.metadata().ok()?;
        if !meta.is_file() || meta.len() > dui_built_css::remote::MAX_FONT_BYTES {
            return None;
        }
        hashes.push(file_sha256(&path)?);
    }
    (!hashes.is_empty()).then_some(hashes)
}

struct ExecutedFontRule {
    owner: Option<(String, u32, u32)>,
    proof: ExecutedFontFaceProof,
}

fn executed_font_face_proofs(
    sheet: &Value,
    project: &Path,
    document: Option<&InlineFontDocument>,
    mount: Option<&Value>,
) -> Vec<ExecutedFontRule> {
    let Some(css) = sheet.get("cssText").and_then(Value::as_str) else {
        return Vec::new();
    };
    // Most stylesheets have no font rules. Avoid searching the full
    // document for each style tag or parsing unrelated CSS twice.
    if !css
        .as_bytes()
        .windows(b"@font-face".len())
        .any(|s| s.eq_ignore_ascii_case(b"@font-face"))
    {
        return Vec::new();
    }
    let inline = if sheet["kind"] == "style" {
        let Some(binding) =
            document.and_then(|doc| doc.start(sheet, css).map(|start| (doc, start)))
        else {
            return Vec::new();
        };
        Some(binding)
    } else {
        None
    };
    let Ok(parsed) = dui_css::StylesheetFile::parse("executed-font-sheet.css", css.to_owned())
    else {
        return Vec::new();
    };
    dui_css::fonts::scan_fonts(&parsed)
        .faces
        .iter()
        .filter_map(|rule| {
            let descriptors = &rule.descriptors;
            let src = descriptors.get("src")?;
            let owner = if let Some((doc, start)) = inline {
                Some((
                    doc.file.clone(),
                    start.checked_add(rule.location.start)?,
                    start.checked_add(rule.location.end)?,
                ))
            } else {
                None
            };
            let asset_hashes =
                executed_font_asset_hashes(sheet, src, project, inline.map(|(doc, _)| doc), mount)?;
            Some(ExecutedFontRule {
                owner,
                proof: ExecutedFontFaceProof {
                    family: font_family_norm(descriptors.get("font-family")?),
                    style: font_value_norm(
                        descriptors
                            .get("font-style")
                            .map_or("normal", String::as_str),
                    ),
                    weight: font_value_norm(
                        descriptors
                            .get("font-weight")
                            .map_or("normal", String::as_str),
                    ),
                    stretch: font_value_norm(
                        descriptors
                            .get("font-stretch")
                            .map_or("normal", String::as_str),
                    ),
                    display: font_value_norm(
                        descriptors
                            .get("font-display")
                            .map_or("auto", String::as_str),
                    ),
                    unicode_range: font_range_norm(
                        descriptors
                            .get("unicode-range")
                            .map_or("u+0-10ffff", String::as_str),
                    ),
                    asset_hashes,
                },
            })
        })
        .collect()
}

fn model_font_face_proof(face: &sm::FontFace) -> Option<ExecutedFontFaceProof> {
    let asset_hashes: Vec<String> = face
        .sources
        .iter()
        .filter_map(|source| match source {
            sm::FontSource::Asset { sha256, .. } => Some(sha256.clone()),
            _ => None,
        })
        .collect();
    if asset_hashes.is_empty() || face.sources.len() != asset_hashes.len() {
        return None;
    }
    Some(ExecutedFontFaceProof {
        family: font_family_norm(&face.family),
        style: font_value_norm(face.style.as_deref().unwrap_or("normal")),
        weight: font_value_norm(face.weight.as_deref().unwrap_or("normal")),
        stretch: font_value_norm(face.stretch.as_deref().unwrap_or("normal")),
        display: font_value_norm(face.display.as_deref().unwrap_or("auto")),
        unicode_range: font_range_norm(face.unicode_range.as_deref().unwrap_or("u+0-10ffff")),
        asset_hashes,
    })
}

/// Annotate every extracted font face with the executed sheet evidence that determines
/// whether it is screen font evidence. The declaration itself stays in the model even when
/// it does not apply or its applicability is unknown; renderers and measurement use it only
/// when the status is `applies`.
fn annotate_screen_font_face_evidence(
    model: &mut SourceModel,
    execution: &Value,
    project_root: &Path,
    html: &Path,
    viewport_width: f64,
    viewport_height: Option<f64>,
) {
    let Some(sheets) = execution.get("stylesheets").and_then(Value::as_array) else {
        return;
    };
    if model
        .document_style
        .as_ref()
        .is_none_or(|doc| doc.font_faces.is_empty())
    {
        return;
    }
    let mount = execution
        .get("input")
        .filter(|input| input.get("assetPrefix").is_some());
    let inline = sheets
        .iter()
        .any(|s| s["kind"] == "style" && s["usesDocumentUrl"] == true)
        .then(|| InlineFontDocument::verified(model, execution, project_root, html))
        .flatten();
    type FontSheetEvidence = (
        FontSheetApplicability,
        Option<String>,
        BTreeSet<String>,
        BTreeSet<String>,
        Vec<ExecutedFontRule>,
    );
    let evidence: Vec<FontSheetEvidence> = sheets
        .iter()
        .map(|sheet| {
            let mut hashes = BTreeSet::new();
            for key in ["sheetSha256", "cssSha256", "sha256"] {
                if let Some(value) = sheet.get(key).and_then(Value::as_str) {
                    hashes.insert(value.to_owned());
                }
            }
            for key in ["initialCssText", "initialText", "cssText"] {
                if let Some(value) = sheet.get(key).and_then(Value::as_str)
                    && !value.is_empty()
                {
                    hashes.insert(sha256_hex(value.as_bytes()));
                }
            }
            (
                font_sheet_applicability(
                    sheet,
                    viewport_width,
                    viewport_height,
                    match execution["preferredColorScheme"].as_str() {
                        Some("dark") => Some(sm::ColorScheme::Dark),
                        Some("light") => Some(sm::ColorScheme::Light),
                        _ => None,
                    },
                ),
                sheet
                    .get("media")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                stylesheet_identity_candidates(sheet, project_root),
                hashes,
                executed_font_face_proofs(sheet, project_root, inline.as_ref(), mount),
            )
        })
        .collect();
    let Some(document) = model.document_style.as_mut() else {
        return;
    };
    let mut unknown = Vec::new();
    for face in &mut document.font_faces {
        let model_proof = model_font_face_proof(face);
        let matches: Vec<(FontSheetApplicability, Option<String>)> = evidence
            .iter()
            .filter(|(_, _, identities, hashes, font_proofs)| {
                (mount.is_none()
                    && (face
                        .stylesheet
                        .as_ref()
                        .is_some_and(|stylesheet| identities.contains(stylesheet))
                        || face
                            .stylesheet_sha256
                            .as_ref()
                            .is_some_and(|sha| hashes.contains(sha))
                        || face.stylesheet.as_ref().is_some_and(|stylesheet| {
                            document.stylesheet_containers.iter().any(|proof| {
                                proof.stylesheet == *stylesheet
                                    && (identities.contains(&proof.artifact)
                                        || hashes.contains(&proof.artifact_sha256))
                            })
                        })))
                    || model_proof.as_ref().is_some_and(|proof| {
                        font_proofs.iter().any(|rule| {
                            rule.proof == *proof
                                && rule.owner.as_ref().is_none_or(|(file, start, end)| {
                                    face.stylesheet.as_ref() == Some(file)
                                        && face.location.file == *file
                                        && face.location.start == *start
                                        && face.location.end == *end
                                })
                        })
                    })
            })
            .map(|(state, media, _, _, _)| (*state, media.clone()))
            .collect();
        if mount.is_none() && matches.is_empty() && face.screen_evidence.is_some() {
            // An explicit deployment changes the asset namespace and requires fresh proof.
            // Static extraction may already prove the owner (for example an unconditional
            // inline stylesheet). An executed document that does not represent that proof
            // cannot revoke it; it can only strengthen an unknown face below.
            continue;
        }
        let applicable = matches
            .iter()
            .find(|(state, _)| *state == FontSheetApplicability::Applies);
        let (status, media, reason) = if let Some((_, media)) = applicable {
            (
                sm::FontFaceScreenApplicability::Applies,
                media.clone(),
                None,
            )
        } else if !matches.is_empty()
            && matches
                .iter()
                .all(|(state, _)| *state == FontSheetApplicability::DoesNotApply)
        {
            (
                sm::FontFaceScreenApplicability::DoesNotApply,
                matches.first().and_then(|(_, media)| media.clone()),
                Some("the settled sheet does not apply to the screen medium".to_owned()),
            )
        } else {
            let reason = if matches.is_empty() {
                "its sheet is not represented in the executed document".to_owned()
            } else {
                "its sheet's settled screen applicability is unknown".to_owned()
            };
            unknown.push(format!("{} ({reason})", face.family));
            (
                sm::FontFaceScreenApplicability::Unknown,
                matches.first().and_then(|(_, media)| media.clone()),
                Some(reason),
            )
        };
        face.screen_evidence = Some(sm::FontFaceScreenEvidence {
            status,
            media,
            owner_has_event_handler: None,
            reason,
        });
    }
    if !unknown.is_empty() {
        model.diagnostics.push(sm::Diagnostic {
            code: "screen-font-evidence-unknown".into(),
            message: format!(
                "{} font face(s) have unknown screen applicability: {}",
                unknown.len(),
                unknown.join("; ")
            ),
            location: None,
        });
    }
}

fn apply_runtime_stylesheet_cascade(
    model: &mut SourceModel,
    execution: &Value,
    project_root: &Path,
    html: &Path,
    remote: &Map<String, Value>,
    viewport_width: f64,
    viewport_height: Option<f64>,
) {
    let Some((table, parse_drops)) = runtime_stylesheet_cascade(execution, remote) else {
        record_initial_stylesheet_evidence(model, execution, project_root, html);
        record_failed_stylesheet_loads(model, execution);
        return;
    };
    // Parse-time drops are correct per CSS Syntax but never silent.
    model.diagnostics.extend(parse_drops);
    // The executed document's sheets replace the map-time cascade, so the map-time readable
    // sheet evidence checked against that table goes with it. The executed document's own
    // initial sheets are recorded next, each tied to the serialized file it was built from.
    supersede_static_readable_stylesheets(model);
    record_initial_stylesheet_evidence(model, execution, project_root, html);
    record_failed_stylesheet_loads(model, execution);
    annotate_screen_font_face_evidence(
        model,
        execution,
        project_root,
        html,
        viewport_width,
        viewport_height,
    );
    append_runtime_stylesheet_files(model, execution);
    let unknown = table.unknown_sheets.len();
    let unbounded = table
        .unknown_sheets
        .iter()
        .filter(|sheet| sheet.when.is_empty())
        .count();
    model.built_css_cascade = Some(table);
    if unknown > 0 {
        model.diagnostics.push(sm::Diagnostic {
            code: "runtime-stylesheet-unreadable".into(),
            message: format!(
                "{unknown} runtime stylesheet(s) could not be read or parsed ({unbounded} without a media bound); cascade winners they could override are unresolved."
            ),
            location: None,
        });
    }
}

struct ServerDocumentBudget {
    timeout: Duration,
    memory_cap_bytes: u64,
    cancellation: Option<Arc<AtomicBool>>,
}

fn server_document_html(
    project: &Path,
    route: &str,
    server: &Value,
    inputs: Option<&Value>,
    state: Option<&str>,
    budget: ServerDocumentBudget,
) -> Result<(tempfile::TempDir, PathBuf, Value), String> {
    let ServerDocumentBudget {
        timeout,
        memory_cap_bytes,
        cancellation,
    } = budget;
    let entry = server.get("entry").and_then(Value::as_str).ok_or_else(|| {
        format!("execution-input-missing: route {route}: built server entry is not recorded")
    })?;
    let server_entry = path_in_project(project, entry);
    if !server_entry.is_file() {
        return Err(format!(
            "execution-input-missing: route {route}: built server entry is missing at {entry}"
        ));
    }
    let build_output = server
        .get("buildOutput")
        .and_then(Value::as_str)
        .unwrap_or(".next");
    let build_output = path_in_project(project, build_output);
    let mut read_roots = vec![build_output.clone()];
    if let Some(values) = server.get("dependencyRoots").and_then(Value::as_array) {
        for value in values.iter().filter_map(Value::as_str) {
            read_roots.push(path_in_project(project, value));
        }
    }
    let read_roots: Vec<Value> = read_roots
        .into_iter()
        .filter_map(|path| path.canonicalize().ok())
        .map(|path| json!(path.to_string_lossy()))
        .collect();
    let (_selected, environment, execution) = execution_overlay(inputs, state);
    let mut resources = Map::new();
    if let Some(values) = environment.get("resources").and_then(Value::as_object) {
        merge_objects(&mut resources, values);
    }
    if let Some(values) = execution.get("resources").and_then(Value::as_object) {
        merge_objects(&mut resources, values);
    }
    let project_root = project
        .canonicalize()
        .unwrap_or_else(|_| project.to_path_buf());
    let mut worker_state = json!({
        "environment": {"resources": resources},
        "serverReadRoots": read_roots,
        "serverRoute": server.get("route").and_then(Value::as_str).unwrap_or(route),
        "serverRouteMatcher": server.get("matcher").cloned().unwrap_or(Value::Null),
        "serverContract": server.get("contract").cloned().unwrap_or(Value::Null),
        "serverWorkingDirectory": project_root.to_string_lossy(),
    });
    if let Some(request) = execution.get("request").and_then(Value::as_object) {
        worker_state["request"] = Value::Object(request.clone());
    }
    if let Some(server_request) = execution
        .get("server")
        .and_then(Value::as_object)
        .and_then(|server| server.get("request"))
        .and_then(Value::as_object)
    {
        let target = worker_state
            .get_mut("request")
            .and_then(Value::as_object_mut)
            .expect("request object");
        merge_objects(target, server_request);
    }
    if let Some(provenance) = layered_state(inputs, state).and_then(|(_, entry)| {
        entry
            .get("provenance")
            .and_then(Value::as_object)
            .and_then(|provenance| provenance.get("request"))
            .cloned()
    }) {
        worker_state["requestProvenance"] = provenance;
    }
    let request_url = route.to_owned();
    let job = BrowserlessServerRenderJob {
        build_output_root: build_output.canonicalize().unwrap_or(build_output),
        server_entry,
        request_url,
        state: worker_state,
        timeout,
        memory_cap_bytes,
        output_size_cap_bytes: 64 * 1024 * 1024,
        cancellation,
    };
    let mut renderer = dui_render_browserless::BrowserlessRenderer::new();
    let rendered = dui_ports::Renderer::render_browserless_server(&mut renderer, &job)
        .map_err(|error| error.to_string())?;
    let output = rendered.output;
    if let Some(message) = output
        .get("error")
        .and_then(|error| error.get("message"))
        .and_then(Value::as_str)
    {
        let resource = output
            .get("error")
            .and_then(|error| error.get("resource"))
            .and_then(Value::as_str)
            .map(|resource| format!(" ({resource})"))
            .unwrap_or_default();
        let code = output
            .get("error")
            .and_then(|error| error.get("code"))
            .and_then(Value::as_str);
        let failure_code = if code == Some("memory-cap-exceeded") {
            "memory-cap-exceeded"
        } else {
            "execution-failed"
        };
        return Err(format!(
            "{failure_code}: route {route}: {message}{resource}"
        ));
    }
    if let Some(unresolved) = output
        .get("diagnostics")
        .and_then(|diagnostics| diagnostics.get("unresolvedInputs"))
        .and_then(Value::as_array)
        .filter(|items| !items.is_empty())
    {
        let reason = unresolved
            .first()
            .and_then(|item| item.get("reason"))
            .and_then(Value::as_str)
            .unwrap_or("unresolved server input");
        return Err(format!("execution-input-missing: route {route}: {reason}"));
    }
    let status = output
        .get("status")
        .and_then(Value::as_u64)
        .unwrap_or_default();
    if !(200..400).contains(&status) {
        return Err(format!(
            "execution-failed: route {route}: built server returned status {status}"
        ));
    }
    let html = output
        .get("html")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if html.trim().is_empty() {
        return Err(format!(
            "execution-input-missing: route {route}: built server returned no HTML document"
        ));
    }
    let directory = tempfile::tempdir().map_err(|error| error.to_string())?;
    let path = directory.path().join("index.html");
    fs::write(&path, html).map_err(|error| error.to_string())?;
    Ok((directory, path, output))
}

#[derive(Clone)]
struct ProbeContext {
    archive_navigation: bool,
    // Kept outside worker input. Every later layout/resource replay still
    // uses the accepted fixture, even though the redirect no longer occurs.
    session_evidence: Option<Value>,
    default_state: bool,
    build: Arc<build_evidence::Evidence>,
    artifact_root: PathBuf,
    html: PathBuf,
    module: Option<String>,
    project_root: PathBuf,
    app_root: PathBuf,
    base_url: String,
    width: u32,
    height: u32,
    state: Value,
    bootstrap_js: Option<PathBuf>,
    static_document: bool,
    static_document_module_scripts: bool,
    route_shell: bool,
    shell_classic_scripts: bool,
    timeout: Duration,
    memory_cap_bytes: u64,
    cancellation: Option<Arc<AtomicBool>>,
    server_html_tempdir: Option<Arc<tempfile::TempDir>>,
    /// Provenance of the remote stylesheets and fonts read for this document (#935).
    remote_records: Arc<[sm::RemoteResource]>,
    /// The initial declarative subset of `remote_records`, before runtime replay rounds.
    initial_remote_records: Arc<[sm::RemoteResource]>,
    font_inputs: Arc<[sm::RemoteResource]>,
    /// `url: reason` for each remote resource that could not be read.
    remote_unavailable: Arc<[String]>,
    /// Set when the requested route is a declared redirect source (#915).
    redirect: Option<RedirectExpectation>,
}

impl ProbeContext {
    /// The URL the executed document must settle at: the request itself, or the declared
    /// redirect target in the request's routing form.
    fn proof_url(&self) -> String {
        self.redirect
            .as_ref()
            .and_then(|redirect| url_with_route(&self.base_url, &redirect.target))
            .unwrap_or_else(|| self.base_url.clone())
    }
}

fn state_input_provenance(
    mock_route_input: bool,
    inputs: Option<&Value>,
    explicit_state: Option<&str>,
    execution_overlay: &Map<String, Value>,
    worker_state: &Value,
) -> &'static str {
    let has_mock_resources = worker_state
        .pointer("/environment/resources")
        .and_then(Value::as_object)
        .is_some_and(|resources| !resources.is_empty());
    let has_mock_storage = worker_state
        .pointer("/environment/storage")
        .and_then(Value::as_object)
        .is_some_and(|storage| !storage.is_empty());
    let has_slots = worker_state
        .get("slots")
        .and_then(Value::as_object)
        .is_some_and(|slots| !slots.is_empty());
    let has_boot_data = execution_overlay
        .get("bootData")
        .and_then(Value::as_object)
        .is_some_and(|boot| !boot.is_empty());
    let has_state_mock_provenance = layered_state(inputs, explicit_state)
        .and_then(|(_, state)| state.get("provenance").cloned())
        .and_then(|prov| prov.as_object().cloned())
        .is_some_and(|prov| {
            prov.values().any(|entry| {
                matches!(entry.as_str(), Some("mock"))
                    || entry.as_object().is_some_and(|obj| {
                        matches!(
                            obj.get("kind")
                                .or_else(|| obj.get("label"))
                                .and_then(Value::as_str),
                            Some("mock")
                        )
                    })
            })
        });
    if mock_route_input
        || has_mock_resources
        || has_mock_storage
        || has_slots
        || has_boot_data
        || has_state_mock_provenance
    {
        "mock"
    } else if inputs.is_some() {
        "state"
    } else {
        "default"
    }
}

struct ProbeFailure {
    reason: String,
    output: Option<Value>,
    evidence: Option<Value>,
    observed_routing_mode: Option<String>,
    module_error: bool,
}

fn pending_document_images_only(output: &Value) -> bool {
    output
        .pointer("/network/failed")
        .and_then(Value::as_array)
        .is_some_and(Vec::is_empty)
        && output
            .pointer("/network/pending")
            .and_then(Value::as_array)
            .is_some_and(|requests| {
                !requests.is_empty()
                    && requests.iter().all(|r| {
                        r["type"] == "img"
                            && r["method"] == "GET"
                            && r["hasBody"] == false
                            && r["explicitCredentials"] == false
                    })
            })
}

#[test]
fn pending_image_retry_rejects_failed_mixed_and_credentialed_requests() {
    let image = json!({"type":"img","method":"GET","hasBody":false,"explicitCredentials":false});
    let mut output = json!({"network":{"pending":[image],"failed":[]}});
    assert!(pending_document_images_only(&output));
    output["network"]["failed"] = json!([image]);
    assert!(!pending_document_images_only(&output));
    output["network"]["failed"] = json!([]);
    for key in ["type", "method", "hasBody", "explicitCredentials"] {
        let mut other = image.clone();
        other[key] = match key {
            "type" => json!("script"),
            "method" => json!("POST"),
            _ => json!(true),
        };
        output["network"]["pending"] = json!([image, other]);
        assert!(!pending_document_images_only(&output));
    }
}

const UNRESOLVED_DOCUMENT_RESOURCES: &str =
    "execution-input-missing: runtime document additions have unresolved resources";

fn structured_runtime_failure(output: &Value) -> Option<(String, Value)> {
    let failure = output.get("failure").and_then(Value::as_object);
    let module_error = output.get("moduleError").and_then(Value::as_object);
    let uncaught = output.get("uncaughtErrors").and_then(Value::as_array);
    let has_uncaught = uncaught.is_some_and(|items| !items.is_empty());
    let incomplete = output
        .get("completedWithoutFatalError")
        .and_then(Value::as_bool)
        != Some(true);
    if failure.is_none() && module_error.is_none() && !has_uncaught && !incomplete {
        return None;
    }
    let code = failure
        .and_then(|entry| entry.get("code"))
        .and_then(Value::as_str)
        .unwrap_or(if module_error.is_some() {
            "execution-module-error"
        } else {
            "execution-runtime-error"
        });
    let error = failure
        .and_then(|entry| entry.get("error"))
        .filter(|value| !value.is_null())
        .cloned()
        .or_else(|| module_error.map(|entry| Value::Object(entry.clone())))
        .or_else(|| uncaught.and_then(|items| items.first()).cloned())
        .or_else(|| {
            output
                .get("errors")
                .and_then(Value::as_array)
                .and_then(|items| items.first())
                .cloned()
        })
        .unwrap_or_else(|| json!({"message": "uncaught runtime error"}));
    let name = error.get("name").and_then(Value::as_str);
    let message = error
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or("unknown runtime error");
    let reason = match name {
        Some(name) if !name.is_empty() && !message.starts_with(name) => {
            format!("{code}: {name}: {message}")
        }
        _ => format!("{code}: {message}"),
    };
    let evidence = json!({
        "code": code,
        "error": error,
        "uncaughtErrors": output.get("uncaughtErrors").cloned().unwrap_or_else(|| json!([])),
        "missingBrowserApis": output.get("missingBrowserApis").cloned().unwrap_or_else(|| json!([])),
        "partialDom": {
            "elementCount": output
                .pointer("/metrics/elementCount")
                .and_then(Value::as_u64)
                .unwrap_or(0),
            "settled": output.get("settled").and_then(Value::as_bool).unwrap_or(false),
            "completedWithoutFatalError": output
                .get("completedWithoutFatalError")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            "clientMounted": output
                .get("mount")
                .and_then(|mount| mount.get("clientMounted"))
                .and_then(Value::as_bool)
                .unwrap_or(false),
        },
    });
    Some((reason, evidence))
}

/// Method and deterministic resource key of one pending ledger entry: path plus query for a
/// same-origin request and the absolute URL for a cross-origin request.
fn pending_entry_method_key(
    base: &url::Url,
    entry: &Value,
) -> Option<(String, String, String, bool)> {
    let raw_url = entry.get("url").and_then(Value::as_str)?;
    let mut url = base
        .join(raw_url)
        .or_else(|_| url::Url::parse(raw_url))
        .ok()?;
    url.set_fragment(None);
    let same_origin = url.origin() == base.origin();
    let absolute_url = url.to_string();
    let key = if same_origin {
        let mut key = url.path().to_owned();
        if let Some(query) = url.query() {
            key.push('?');
            key.push_str(query);
        }
        key
    } else {
        absolute_url.clone()
    };
    let method = entry
        .get("method")
        .and_then(Value::as_str)
        .or_else(|| {
            entry
                .get("init")
                .and_then(|init| init.get("method"))
                .and_then(Value::as_str)
        })
        .unwrap_or("GET")
        .to_ascii_uppercase();
    Some((method, key, absolute_url, same_origin))
}

/// Response mocks derivable for the requests one execution output leaves pending, plus the
/// per-request unproven reasons. No pending requests means no derivation work at all.
fn derived_response_mocks_for(
    model: &SourceModel,
    project_root: &Path,
    base_url: &str,
    output: &Value,
) -> (BTreeMap<String, Value>, Vec<String>) {
    let observed = observed_pending_requests(output, base_url);
    if observed.is_empty() {
        return (BTreeMap::new(), Vec::new());
    }
    let graphql_proofs = graphql_shape::prove_graphql_response_shapes(project_root, &observed);
    let (resources, _provenance, unresolved) =
        session_state::derive_response_mocks(model, &observed, &graphql_proofs);
    (resources, unresolved)
}

/// Label pending fetch/XHR entries whose shape proof was evaluated and failed. A request the
/// derivation could prove is never labelled unproven; an unevaluated request keeps the
/// executor's own reason.
fn annotate_unproven_pending_requests(output: &mut Value, base_url: &str, unresolved: &[String]) {
    let Some(base) = url::Url::parse(base_url).ok() else {
        return;
    };
    let Some(entries) = output
        .get_mut("network")
        .and_then(|network| network.get_mut("pending"))
        .and_then(Value::as_array_mut)
    else {
        return;
    };
    for entry in entries.iter_mut().filter_map(Value::as_object_mut) {
        let kind = entry.get("type").and_then(Value::as_str).unwrap_or("fetch");
        if !matches!(kind, "fetch" | "XMLHttpRequest") {
            continue;
        }
        if entry.get("reason").and_then(Value::as_str) == Some("response-shape-unproven") {
            continue;
        }
        let entry_value = Value::Object(entry.clone());
        let Some((method, key, _, _)) = pending_entry_method_key(&base, &entry_value) else {
            continue;
        };
        let prefix = format!("{method} {key}: response-shape-unproven: ");
        let Some(verdict) = unresolved
            .iter()
            .find_map(|reason| reason.strip_prefix(&prefix))
        else {
            continue;
        };
        let mut detail = verdict.to_owned();
        let original = entry
            .get("reason")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !original.is_empty() {
            detail.push_str(&format!("; executor detail: {original}"));
        }
        entry.insert("reason".into(), json!("response-shape-unproven"));
        entry.insert("detail".into(), json!(detail));
    }
}

fn execute_probe_detailed(
    context: &ProbeContext,
    model: &SourceModel,
    component: &str,
    measurement_feedback: Option<PathBuf>,
    input_provenance: &str,
    measure: Option<&mut dui_ports::ResizeMeasurement<'_>>,
) -> Result<(Value, SourceModel), ProbeFailure> {
    let job = BrowserlessExecutionJob {
        artifact_root: context.artifact_root.clone(),
        html: context.html.clone(),
        module: context.module.clone(),
        project_root: Some(context.project_root.clone()),
        base_url: context.base_url.clone(),
        width: context.width,
        height: context.height,
        state: context.state.clone(),
        bootstrap_js: context.bootstrap_js.clone(),
        measurement_feedback,
        probe_global: None,
        document_scripts: context.static_document,
        shell_classic_scripts: context.shell_classic_scripts,
        timeout: context.timeout,
        memory_cap_bytes: context.memory_cap_bytes,
        output_size_cap_bytes: 64 * 1024 * 1024,
        cancellation: context.cancellation.clone(),
    };
    let mut renderer = dui_render_browserless::BrowserlessRenderer::new();
    let mut execution =
        dui_ports::Renderer::execute_browserless_with_resize(&mut renderer, &job, measure)
            .map_err(|error| {
                let reason = error.to_string();
                let module_error = reason.starts_with("execution-crashed:");
                ProbeFailure {
                    reason,
                    output: None,
                    evidence: None,
                    observed_routing_mode: None,
                    module_error,
                }
            })?;
    let reads = execution
        .output
        .as_object_mut()
        .and_then(|map| map.remove("artifactReads"));
    let observed_mode = observed_routing_mode_from_output(&execution.output).map(str::to_owned);
    if let Some(selection_error) = execution
        .output
        .pointer("/timeStates/selectionError")
        .and_then(Value::as_str)
    {
        // A provisional layout read can schedule a mutation that moves the
        // quiet point past the requested time. Let layout feedback run first.
        // prepare_model rejects any remaining selection error before use.
        let provisional_settle = selection_error == "time-before-settle"
            && execution
                .output
                .pointer("/measurementReads/count")
                .and_then(Value::as_u64)
                .is_some_and(|n| n > 0);
        if selection_error != "not-an-offered-due-time"
            && selection_error != "time-state-not-captured"
            && !provisional_settle
        {
            let evidence = execution.output.get("timeStates").cloned();
            return Err(ProbeFailure {
                reason: format!("execution-time-state-unavailable: {selection_error}"),
                output: Some(execution.output),
                evidence,
                observed_routing_mode: observed_mode,
                module_error: false,
            });
        }
    }
    let module_error = execution
        .output
        .get("moduleError")
        .is_some_and(|value| !value.is_null());
    if let Some((reason, evidence)) = structured_runtime_failure(&execution.output) {
        return Err(ProbeFailure {
            reason,
            output: Some(execution.output),
            evidence: Some(evidence),
            observed_routing_mode: observed_mode,
            module_error,
        });
    }
    if !context.build.record(context, reads) {
        return Err(ProbeFailure {
            reason: "execution-input-missing: runtime file identities conflict or are unavailable"
                .into(),
            output: None,
            evidence: None,
            observed_routing_mode: None,
            module_error: false,
        });
    }
    // A default-state navigation is evidence for this request only. Never
    // promote it to an unconditional redirect or synthesize a signed-in state.
    // Validate the actual returned tree against the unique destination screen.
    let navigation = archive_navigation_target(model, component, context, &execution.output);
    let (proof_component, proof_url) = navigation.as_ref().map_or_else(
        || (component, context.proof_url()),
        |(screen, url)| (screen.component.as_str(), url.clone()),
    );
    let route_provenance = match validate_executed_tree(
        model,
        proof_component,
        &execution.output,
        Some(&context.project_root),
        &proof_url,
        ExecutedTreeValidation {
            static_document: context.static_document,
            allow_static_module_scripts: context.static_document_module_scripts,
            route_shell: context.route_shell,
        },
    ) {
        Ok(provenance) => provenance,
        Err(reason) => {
            return Err(ProbeFailure {
                reason,
                output: Some(execution.output),
                evidence: None,
                observed_routing_mode: observed_mode,
                module_error,
            });
        }
    };
    if let Some((screen, _)) = navigation {
        execution.output["metrics"]["archiveDestination"] = json!(screen.route);
    }
    if let Some(evidence) = &context.session_evidence {
        if evidence["redirectRecovery"] == true
            && !confirmed_fixture(&execution.output, &context.base_url, evidence)
        {
            return Err(ProbeFailure {
                reason: "execution-proof-missing: redirected fixture was not confirmed on replay"
                    .into(),
                output: Some(execution.output),
                evidence: None,
                observed_routing_mode: observed_mode,
                module_error,
            });
        }
        attach_session_evidence(&mut execution.output, evidence);
    }
    if let Some(redirect) = &context.redirect {
        // Proven: the request for the redirect source settled at the target. The kind names
        // how the chain entered the model: router-declared edges are declared, edges proven
        // by executing every deterministic state are observed.
        let settled_url = execution
            .output
            .get("settledUrl")
            .cloned()
            .unwrap_or(Value::Null);
        let observed = !redirect.evidence.is_empty()
            && redirect
                .evidence
                .iter()
                .all(|evidence| evidence == "observed-all-states");
        execution.output["routeRedirect"] = json!({
            "kind": if observed { "observed-redirect" } else { "declared-redirect" },
            "requestedRoute": redirect.from,
            "settledRoute": redirect.target,
            "chain": redirect.chain,
            "evidence": redirect.evidence,
            "requestedUrl": context.base_url,
            "settledUrl": settled_url,
        });
        let redirect = execution.output["routeRedirect"].clone();
        if let Some(metrics) = execution
            .output
            .get_mut("metrics")
            .and_then(Value::as_object_mut)
        {
            metrics.insert("routeRedirect".into(), redirect);
        }
    }
    if let Some(mut provenance) = route_provenance {
        if let Some(obj) = provenance.as_object_mut() {
            obj.insert("inputProvenance".into(), json!(input_provenance));
            if let Some(redirect) = execution.output.get("routeRedirect") {
                obj.insert("redirect".into(), redirect.clone());
            }
        }
        execution.output["routeProvenance"] = provenance.clone();
        if let Some(metrics) = execution
            .output
            .get_mut("metrics")
            .and_then(Value::as_object_mut)
        {
            metrics.insert("routeProvenance".into(), provenance);
        }
    }
    let mut converted = match model_with_executed_root(
        model,
        component,
        &execution.output,
        Some(&context.project_root),
        &proof_url,
        context.static_document,
    ) {
        Ok(converted) => converted,
        Err(error) => {
            return Err(ProbeFailure {
                reason: format!("execution-output-invalid: {error}"),
                output: Some(execution.output),
                evidence: None,
                observed_routing_mode: observed_mode,
                module_error,
            });
        }
    };
    bind_executed_styles(&mut converted, &execution.output, context);
    for unavailable in context.remote_unavailable.iter() {
        if !converted.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "remote-resource-unavailable" && &diagnostic.message == unavailable
        }) {
            converted.diagnostics.push(sm::Diagnostic {
                code: "remote-resource-unavailable".into(),
                message: unavailable.clone(),
                location: None,
            });
        }
    }
    Ok((execution.output, converted))
}

fn execute_probe(
    context: &ProbeContext,
    model: &SourceModel,
    component: &str,
    measurement_feedback: Option<PathBuf>,
    input_provenance: &str,
) -> Result<(Value, SourceModel), ProbeFailure> {
    execute_probe_detailed(
        context,
        model,
        component,
        measurement_feedback,
        input_provenance,
        None,
    )
}

/// The executor serves `artifact_root` at the root path of `base_url`'s origin and resolves
/// same-origin resource URLs through exactly that pair. Recording the pair lets a renderer
/// load the executed tree's same-origin resources from the same files without guessing.
fn execution_time_state(value: &Value) -> Option<sm::ExecutionTimeState> {
    Some(sm::ExecutionTimeState {
        id: value.get("id")?.as_str()?.to_owned(),
        kind: value.get("kind")?.as_str()?.to_owned(),
        time_ms: value.get("timeMs")?.as_u64()?,
        after_settle_ms: value.get("afterSettleMs")?.as_u64()?,
        quiet_ms: value.get("quietMs").and_then(Value::as_u64),
        provenance: value.get("provenance")?.as_str()?.to_owned(),
    })
}

fn execution_time_evidence(execution: &Value) -> Option<sm::ExecutionTimeEvidence> {
    let value = execution.get("timeStates")?;
    let bounds = value.get("bounds")?;
    // A partial list could make a later state disappear without either
    // truncation flag. Keep the raw report, but withhold the whole projection.
    let offered = value
        .get("offered")?
        .as_array()?
        .iter()
        .map(execution_time_state)
        .collect::<Option<Vec<_>>>()?;
    let selection = match value.get("selection")? {
        Value::Null => None,
        selected => {
            let state = execution_time_state(selected)?;
            // The quiet window is measured at the capture, so the offered metadata for the
            // same state does not repeat it. Identity is the state's position in virtual
            // time, not that measurement.
            let identity_matches = |offered_state: &sm::ExecutionTimeState| {
                offered_state.id == state.id
                    && offered_state.kind == state.kind
                    && offered_state.time_ms == state.time_ms
                    && offered_state.after_settle_ms == state.after_settle_ms
                    && offered_state.provenance == state.provenance
            };
            if !offered.iter().any(identity_matches) {
                return None;
            }
            Some(state)
        }
    };
    Some(sm::ExecutionTimeEvidence {
        selection,
        offered,
        max_states: bounds.get("maxStates")?.as_u64()?,
        horizon_ms: bounds.get("horizonMs")?.as_u64()?,
        capped: value.get("capped")?.as_bool()?,
        beyond_horizon: value.get("beyondHorizon")?.as_bool()?,
    })
}

// Intermediate layout reads and the published tree must resolve the same
// stylesheet ownership and recorded responses for their respective snapshots.
fn bind_executed_styles(converted: &mut SourceModel, output: &Value, context: &ProbeContext) {
    let empty_remote = Map::new();
    let remote = context.state["environment"]["remoteResources"]
        .as_object()
        .unwrap_or(&empty_remote);
    apply_runtime_stylesheet_cascade(
        converted,
        output,
        &context.project_root,
        &context.html,
        remote,
        f64::from(context.width),
        Some(f64::from(context.height)),
    );
    remote_fonts::bind(
        converted,
        output,
        remote,
        context.font_inputs.as_ref(),
        f64::from(context.width),
        f64::from(context.height),
    );
    runtime_fonts::bind(
        converted,
        output,
        context.remote_records.as_ref(),
        &context.project_root,
    );
    converted.executed_document =
        executed_document(output, &context.base_url, &context.artifact_root).map(|mut document| {
            document.remote_resources = crate::remote_resources::records_read_by_execution(
                context.remote_records.as_ref(),
                output,
                context.initial_remote_records.as_ref(),
            );
            document
        });
}

fn executed_document(
    execution: &Value,
    base_url: &str,
    artifact_root: &Path,
) -> Option<sm::ExecutedDocument> {
    let base = url::Url::parse(base_url).ok()?;
    let url = execution
        .get("settledUrl")
        .and_then(Value::as_str)
        .and_then(|settled| url::Url::parse(settled).ok())
        .filter(|settled| settled.origin() == base.origin())
        .unwrap_or(base);
    let root = artifact_root
        .canonicalize()
        .unwrap_or_else(|_| artifact_root.to_path_buf());
    let served_root = url::Url::from_directory_path(&root).ok()?;
    Some(sm::ExecutedDocument {
        url: url.to_string(),
        served_root: served_root.to_string(),
        remote_resources: Vec::new(),
        time: execution_time_evidence(execution),
        determinism: execution_determinism_evidence(execution),
    })
}

fn execution_determinism_evidence(execution: &Value) -> Option<sm::ExecutionDeterminismEvidence> {
    let raw = execution.get("determinism")?.as_object()?;
    let schema_version = raw
        .get("schemaVersion")
        .and_then(Value::as_u64)
        .and_then(|value| u32::try_from(value).ok())
        .filter(|value| *value > 0)?;
    let fixed_now = raw.get("fixedNow").and_then(Value::as_i64)?;
    let seed = raw
        .get("seed")
        .and_then(Value::as_u64)
        .and_then(|value| u32::try_from(value).ok())?;
    let locale = raw
        .get("locale")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())?
        .to_owned();
    let timezone = raw
        .get("timezone")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())?
        .to_owned();
    let clock_reads = raw.get("clockReads").and_then(Value::as_u64).unwrap_or(0);
    let random_reads = raw.get("randomReads").and_then(Value::as_u64).unwrap_or(0);
    Some(sm::ExecutionDeterminismEvidence {
        schema_version,
        fixed_now,
        seed,
        locale,
        timezone,
        clock_reads,
        random_reads,
    })
}

fn executed_tree_has_content(output: &Value) -> bool {
    fn count(node: &Value, depth: usize) -> usize {
        if depth > 80 {
            return 0;
        }
        let own = match node.get("kind").and_then(Value::as_str) {
            Some("element") => 1,
            Some("text")
                if node
                    .get("text")
                    .and_then(Value::as_str)
                    .is_some_and(|text| !text.trim().is_empty()) =>
            {
                1
            }
            _ => 0,
        };
        own + node
            .get("children")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|child| count(child, depth + 1))
            .sum::<usize>()
    }
    output
        .get("tree")
        .map(|tree| count(tree, 0) > 2)
        .unwrap_or(false)
        && output.get("mount").is_some_and(|mount| {
            mount.get("clientMounted").and_then(Value::as_bool) == Some(true)
                || mount.get("shellHasServerMarkup").and_then(Value::as_bool) == Some(true)
        })
}

fn nested_derived_provenance(
    storage: &std::collections::BTreeMap<String, String>,
    resources: &std::collections::BTreeMap<String, String>,
) -> Value {
    let mut out = Map::new();
    for (compound, text) in storage {
        let Some((field, key)) = compound.split_once('.') else {
            continue;
        };
        out.entry(field)
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .expect("nested execution provenance")
            .insert(key.to_owned(), json!(text));
    }
    if !resources.is_empty() {
        out.insert(
            "resources".into(),
            Value::Object(
                resources
                    .iter()
                    .map(|(key, value)| (key.clone(), json!(value)))
                    .collect(),
            ),
        );
    }
    Value::Object(out)
}

fn mocked_execution_values(material: &Map<String, Value>, provenance: &Value) -> Vec<Value> {
    let mut out = Vec::new();
    for field in ["storage", "sessionStorage", "cookies", "resources"] {
        let Some(values) = material.get(field).and_then(Value::as_object) else {
            continue;
        };
        for (key, value) in values {
            let provenance_text = provenance
                .get(field)
                .and_then(|group| group.get(key))
                .and_then(Value::as_str);
            if provenance_text.is_some_and(|text| text.starts_with("mock:")) {
                out.push(json!({
                    "expression": format!("execution.{field}.{key}"),
                    "value": value,
                    "provenance": provenance_text,
                }));
            }
        }
    }
    out
}

fn graphql_get_operation(
    url: &url::Url,
    method: &str,
) -> (
    Option<session_state::ObservedGraphqlRequest>,
    Option<String>,
) {
    if method != "GET" {
        return (None, None);
    }
    let mut parameters = BTreeMap::<String, Vec<String>>::new();
    for (name, value) in url.query_pairs() {
        parameters
            .entry(name.into_owned())
            .or_default()
            .push(value.into_owned());
    }
    let Some(queries) = parameters.get("query") else {
        return (None, None);
    };
    for name in ["query", "operationName", "variables", "extensions"] {
        if parameters.get(name).is_some_and(|values| values.len() != 1) {
            return (None, Some(format!("duplicate-{name}-parameter")));
        }
    }
    let query = queries.first().cloned().unwrap_or_default();
    let operation_name = parameters
        .get("operationName")
        .and_then(|values| values.first())
        .filter(|value| !value.is_empty())
        .cloned();
    for name in ["variables", "extensions"] {
        let Some(encoded) = parameters.get(name).and_then(|values| values.first()) else {
            continue;
        };
        if encoded.is_empty() {
            continue;
        }
        let Ok(value) = serde_json::from_str::<Value>(encoded) else {
            return (None, Some(format!("{name}-not-json")));
        };
        if !value.is_object() {
            return (None, Some(format!("{name}-not-an-object")));
        }
    }
    (
        Some(session_state::ObservedGraphqlRequest {
            query,
            operation_name,
        }),
        None,
    )
}

fn observed_pending_requests(
    output: &Value,
    base_url: &str,
) -> Vec<session_state::ObservedRequest> {
    let Some(base) = url::Url::parse(base_url).ok() else {
        return Vec::new();
    };
    let mut out = Vec::<session_state::ObservedRequest>::new();
    for entry in output
        .get("network")
        .and_then(|network| network.get("pending"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let kind = entry.get("type").and_then(Value::as_str).unwrap_or("fetch");
        if !matches!(kind, "fetch" | "XMLHttpRequest") {
            continue;
        }
        let Some(raw_url) = entry.get("url").and_then(Value::as_str) else {
            continue;
        };
        let Ok(mut url) = base.join(raw_url).or_else(|_| url::Url::parse(raw_url)) else {
            continue;
        };
        url.set_fragment(None);
        let same_origin = url.origin() == base.origin();
        let absolute_url = url.to_string();
        let key = if same_origin {
            let mut key = url.path().to_owned();
            if let Some(query) = url.query() {
                key.push('?');
                key.push_str(query);
            }
            key
        } else {
            absolute_url.clone()
        };
        let method = entry
            .get("method")
            .and_then(Value::as_str)
            .or_else(|| {
                entry
                    .get("init")
                    .and_then(|init| init.get("method"))
                    .and_then(Value::as_str)
            })
            .unwrap_or("GET")
            .to_ascii_uppercase();
        let graphql = entry
            .get("graphql")
            .and_then(Value::as_object)
            .and_then(|graphql| {
                let query = graphql.get("query")?.as_str()?.to_owned();
                let operation_name = match graphql.get("operationName") {
                    None | Some(Value::Null) => None,
                    Some(value) => Some(value.as_str().map(str::to_owned)?),
                };
                Some(session_state::ObservedGraphqlRequest {
                    query,
                    operation_name,
                })
            });
        let mut graphql_body = entry
            .get("graphqlBody")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let mut graphql = graphql;
        if graphql.is_none() {
            let (url_graphql, url_evidence) = graphql_get_operation(&url, &method);
            if url_graphql.is_some() {
                graphql = url_graphql;
            }
            if graphql_body.is_none() {
                graphql_body = url_evidence;
            }
        }
        out.push(session_state::ObservedRequest {
            method,
            url: key,
            absolute_url,
            same_origin,
            graphql,
            graphql_body,
        });
    }
    out.sort();
    out.dedup();
    out
}

fn parse_observed_storage_read(entry: &Value) -> Option<session_state::ObservedStorageRead> {
    let key = entry
        .get("key")
        .and_then(Value::as_str)
        .filter(|key| !key.is_empty())?;
    let mechanism = match entry.get("area").and_then(Value::as_str) {
        Some("localStorage") => dui_core::source_model::SessionReadMechanism::LocalStorage,
        Some("sessionStorage") => dui_core::source_model::SessionReadMechanism::SessionStorage,
        Some("cookie") => dui_core::source_model::SessionReadMechanism::CookieStore,
        _ => return None,
    };
    Some(session_state::ObservedStorageRead {
        mechanism,
        key: key.to_owned(),
        value_type: entry
            .get("valueType")
            .and_then(Value::as_str)
            .map(str::to_owned),
    })
}

fn observed_absent_storage_reads(output: &Value) -> Vec<session_state::ObservedStorageRead> {
    let mut absent = BTreeMap::<(u8, String), session_state::ObservedStorageRead>::new();
    let mut present = BTreeSet::<(u8, String)>::new();
    for entry in output
        .get("storageReads")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let Some(read) = parse_observed_storage_read(entry) else {
            continue;
        };
        let id = (read.mechanism as u8, read.key.clone());
        match entry.get("present").and_then(Value::as_bool) {
            Some(true) => {
                present.insert(id);
            }
            Some(false) => {
                absent.entry(id).or_insert(read);
            }
            None => {}
        }
    }
    absent
        .into_values()
        .filter(|read| !present.contains(&(read.mechanism as u8, read.key.clone())))
        .collect()
}

fn observed_absent_web_storage_reads(output: &Value) -> Vec<session_state::ObservedStorageRead> {
    observed_absent_storage_reads(output)
        .into_iter()
        .filter(|read| {
            matches!(
                read.mechanism,
                dui_core::source_model::SessionReadMechanism::LocalStorage
                    | dui_core::source_model::SessionReadMechanism::SessionStorage
            )
        })
        .collect()
}

fn merge_observed_session_material(
    material: &mut Map<String, Value>,
    provenance: &mut Value,
    observed: &session_state::DerivedSession,
) -> Vec<String> {
    let mut added = Vec::new();
    for (field, values) in [
        ("storage", &observed.storage),
        ("sessionStorage", &observed.session_storage),
        ("cookies", &observed.cookies),
    ] {
        if values.is_empty() {
            continue;
        }
        let target = material
            .entry(field)
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .expect("session material object");
        let provenance_target = provenance
            .as_object_mut()
            .expect("session provenance object")
            .entry(field)
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .expect("session provenance field object");
        for (key, value) in values {
            if target.contains_key(key) {
                continue;
            }
            target.insert(key.clone(), json!(value));
            let text = observed
                .provenance
                .get(&format!("{field}.{key}"))
                .cloned()
                .unwrap_or_else(|| {
                    "mock: deterministic opaque storage string for runtime-observed key read".into()
                });
            provenance_target.insert(key.clone(), json!(text));
            added.push(format!("{field}.{key}"));
        }
    }
    added
}

fn material_from_derived_session(
    derived: &session_state::DerivedSession,
) -> (Map<String, Value>, Value) {
    let mut execution = Map::new();
    for (field, values) in [
        ("storage", &derived.storage),
        ("sessionStorage", &derived.session_storage),
        ("cookies", &derived.cookies),
    ] {
        if !values.is_empty() {
            execution.insert(
                field.into(),
                Value::Object(
                    values
                        .iter()
                        .map(|(key, value)| (key.clone(), json!(value)))
                        .collect(),
                ),
            );
        }
    }
    (
        execution,
        nested_derived_provenance(&derived.provenance, &std::collections::BTreeMap::new()),
    )
}

struct SessionExecutionCandidate {
    source: &'static str,
    name: String,
    material: Map<String, Value>,
    provenance: Value,
    unresolved_requests: Vec<String>,
    runtime_observed_keys: Vec<String>,
    key_sources: BTreeMap<String, &'static str>,
}

fn execution_key_sources(
    material: &Map<String, Value>,
    source: &'static str,
) -> BTreeMap<String, &'static str> {
    let mut out = BTreeMap::new();
    for field in ["storage", "sessionStorage", "cookies", "resources"] {
        if let Some(values) = material.get(field).and_then(Value::as_object) {
            for key in values.keys() {
                out.insert(format!("{field}.{key}"), source);
            }
        }
    }
    out
}

fn derived_session_key_names(derived: &session_state::DerivedSession) -> Vec<String> {
    let mut out = Vec::new();
    for (field, values) in [
        ("storage", &derived.storage),
        ("sessionStorage", &derived.session_storage),
        ("cookies", &derived.cookies),
    ] {
        out.extend(values.keys().map(|key| format!("{field}.{key}")));
    }
    out.sort();
    out
}

fn declared_session_candidates(
    inputs: Option<&Value>,
    include_generated_session_state: bool,
) -> Vec<SessionExecutionCandidate> {
    let mut out = Vec::new();
    if let Some(states) = inputs
        .and_then(|inputs| inputs.get("states"))
        .and_then(Value::as_object)
    {
        let mut names = states.keys().cloned().collect::<Vec<_>>();
        names.sort_by_key(|name| (name.starts_with("mock:"), name.clone()));
        for name in names {
            let generated = states
                .get(&name)
                .and_then(|state| state.get("generated"))
                .and_then(Value::as_bool)
                == Some(true);
            if generated && name == "mock:authenticated-session" && !include_generated_session_state
            {
                continue;
            }
            let Some(execution) = states
                .get(&name)
                .and_then(crate::source_inputs::executable_state_material)
            else {
                continue;
            };
            let provenance = states
                .get(&name)
                .and_then(|state| state.get("provenance"))
                .and_then(|value| value.get("execution"))
                .cloned()
                .unwrap_or_else(|| json!({}));
            let source = if generated { "derived" } else { "declared" };
            out.push(SessionExecutionCandidate {
                source,
                name,
                material: execution.clone(),
                provenance,
                unresolved_requests: Vec::new(),
                runtime_observed_keys: Vec::new(),
                key_sources: execution_key_sources(execution, source),
            });
        }
    }
    out
}

fn session_execution_materials_for(
    inputs: Option<&Value>,
    model: &SourceModel,
    context: &ProbeContext,
    default_output: &Value,
) -> (Vec<SessionExecutionCandidate>, Vec<String>) {
    let mut out = declared_session_candidates(inputs, false);
    if let Some((name, material, provenance)) = manifest_execution_material(&context.app_root) {
        let key_sources = execution_key_sources(&material, "declared");
        out.push(SessionExecutionCandidate {
            source: "declared",
            name,
            material,
            provenance,
            unresolved_requests: Vec::new(),
            runtime_observed_keys: Vec::new(),
            key_sources,
        });
    }

    let observed_requests = observed_pending_requests(default_output, &context.base_url);
    let graphql_proofs =
        graphql_shape::prove_graphql_response_shapes(&context.project_root, &observed_requests);
    let (derived_resources, derived_resource_provenance, unresolved_requests) =
        session_state::derive_response_mocks(model, &observed_requests, &graphql_proofs);
    let derived_storage = session_state::derive_storage_session(model);
    if !derived_resources.is_empty() {
        for candidate in &mut out {
            let execution = &mut candidate.material;
            let provenance = &mut candidate.provenance;
            let mut inserted_resources = Vec::new();
            {
                let resources = execution
                    .entry("resources")
                    .or_insert_with(|| json!({}))
                    .as_object_mut()
                    .expect("session resources object");
                for (path, resource) in &derived_resources {
                    if !resources.contains_key(path) {
                        resources.insert(path.clone(), resource.clone());
                        inserted_resources.push(path.clone());
                    }
                }
            }
            for path in inserted_resources {
                candidate
                    .key_sources
                    .insert(format!("resources.{path}"), "derived");
            }
            let resource_provenance = provenance
                .as_object_mut()
                .expect("session provenance object")
                .entry("resources")
                .or_insert_with(|| json!({}));
            if let Some(target) = resource_provenance.as_object_mut() {
                for (path, text) in &derived_resource_provenance {
                    target.entry(path.clone()).or_insert_with(|| json!(text));
                }
            }
        }
    }
    if derived_storage.is_some() || !derived_resources.is_empty() {
        let crate::session_state::DerivedSession {
            storage: derived_local_storage,
            session_storage: derived_session_storage,
            cookies: derived_cookies,
            provenance: derived_provenance,
        } = derived_storage.unwrap_or_default();
        let provenance =
            nested_derived_provenance(&derived_provenance, &derived_resource_provenance);
        let mut execution = Map::new();
        for (field, values) in [
            ("storage", derived_local_storage),
            ("sessionStorage", derived_session_storage),
            ("cookies", derived_cookies),
        ] {
            if !values.is_empty() {
                execution.insert(
                    field.into(),
                    Value::Object(values.into_iter().map(|(k, v)| (k, json!(v))).collect()),
                );
            }
        }
        if !derived_resources.is_empty() {
            execution.insert(
                "resources".into(),
                Value::Object(derived_resources.into_iter().collect()),
            );
        }
        if !execution.is_empty() {
            let key_sources = execution_key_sources(&execution, "derived");
            out.push(SessionExecutionCandidate {
                source: "derived",
                name: "mock:authenticated-session".into(),
                material: execution,
                provenance,
                unresolved_requests: unresolved_requests.clone(),
                runtime_observed_keys: Vec::new(),
                key_sources,
            });
        }
    }
    if let Some(observed) = session_state::derive_observed_storage_session(
        model,
        &observed_absent_storage_reads(default_output),
    ) {
        let observed_keys = derived_session_key_names(&observed);
        if out.is_empty() {
            let (material, provenance) = material_from_derived_session(&observed);
            let key_sources = execution_key_sources(&material, "runtime-observed");
            out.push(SessionExecutionCandidate {
                source: "runtime-observed",
                name: "mock:authenticated-session".into(),
                material,
                provenance,
                unresolved_requests: unresolved_requests.clone(),
                runtime_observed_keys: observed_keys,
                key_sources,
            });
        } else {
            for candidate in &mut out {
                let added = merge_observed_session_material(
                    &mut candidate.material,
                    &mut candidate.provenance,
                    &observed,
                );
                candidate
                    .runtime_observed_keys
                    .extend(added.iter().cloned());
                for key in added {
                    candidate.key_sources.insert(key, "runtime-observed");
                }
            }
        }
    }
    if !unresolved_requests.is_empty() {
        for candidate in &mut out {
            if candidate.unresolved_requests.is_empty() {
                candidate.unresolved_requests = unresolved_requests.clone();
            }
        }
    }
    (out, unresolved_requests)
}

fn context_with_execution(context: &ProbeContext, material: &Map<String, Value>) -> ProbeContext {
    let mut next = context.clone();
    let environment = next.state["environment"]
        .as_object_mut()
        .expect("worker environment");
    for field in ["storage", "sessionStorage", "cookies", "resources"] {
        if let Some(values) = material.get(field).and_then(Value::as_object) {
            let target = environment
                .entry(field)
                .or_insert_with(|| json!({}))
                .as_object_mut()
                .expect("worker environment object");
            merge_objects(target, values);
        }
    }
    next
}

fn confirmed_fixture(output: &Value, requested: &str, evidence: &Value) -> bool {
    let (Ok(base), Some(settled), Some(reads)) = (
        url::Url::parse(requested),
        output["settledUrl"]
            .as_str()
            .and_then(|url| url::Url::parse(url).ok()),
        output["storageReads"].as_array(),
    ) else {
        return false;
    };
    output["settled"] == true
        && base == settled
        && evidence["mockValues"]
            .as_array()
            .is_some_and(|values| !values.is_empty())
        && [
            ("storage", "localStorage"),
            ("sessionStorage", "sessionStorage"),
        ]
        .iter()
        .all(|(field, area)| {
            evidence["keys"][*field].as_array().is_some_and(|keys| {
                keys.iter().all(|key| {
                    reads
                        .iter()
                        .any(|r| r["area"] == *area && &r["key"] == key && r["present"] == true)
                })
            })
        })
}

fn attach_session_evidence(output: &mut Value, evidence: &Value) {
    output["authenticatedSession"] = evidence.clone();
    if let Some(metrics) = output.get_mut("metrics").and_then(Value::as_object_mut) {
        metrics.insert("authenticatedSession".into(), evidence.clone());
    }
}

fn archive_navigation_target<'a>(
    model: &'a SourceModel,
    component: &str,
    context: &ProbeContext,
    output: &Value,
) -> Option<(&'a sm::Screen, String)> {
    if !context.archive_navigation
        || !redirect_recovery_context_valid(model, component, context, output)
    {
        return None;
    }
    let route = settled_route_from_execution(output)?;
    if !concrete_route_path(&route) || route == route_from_url(&context.base_url)? {
        return None;
    }
    let screen = unique_navigation_screen(&model.screens, &route)?;
    Some((screen, url_with_route(&context.base_url, &route)?))
}

fn unique_navigation_screen<'a>(screens: &'a [sm::Screen], route: &str) -> Option<&'a sm::Screen> {
    let mut matches = screens.iter().filter(|s| s.route.as_deref() == Some(route));
    let screen = matches.next()?;
    if matches.next().is_some() {
        return None;
    }
    Some(screen)
}

fn redirect_recovery_context_valid(
    model: &SourceModel,
    component: &str,
    context: &ProbeContext,
    output: &Value,
) -> bool {
    !context.static_document
        && context.redirect.is_none()
        && context.session_evidence.is_none()
        && settled_default_navigation(context.default_state, &context.base_url, output)
        && bound_screens_for_url(model, component, &context.base_url)
            .1
            .len()
            == 1
}

fn settled_default_navigation(default_state: bool, base_url: &str, output: &Value) -> bool {
    let (Ok(base), Some(settled)) = (
        url::Url::parse(base_url),
        output["settledUrl"]
            .as_str()
            .and_then(|url| url::Url::parse(url).ok()),
    ) else {
        return false;
    };
    default_state
        && settled.username().is_empty()
        && settled.password().is_none()
        && output["settled"] == true
        && output["completedWithoutFatalError"] == true
        && matches!(base.scheme(), "http" | "https")
        && settled.origin() == base.origin()
        && !settled_url_matches_route(output, base_url)
}

// A redirect by itself is not an authentication signal. Explicitly supplied mock
// fixtures remain the strongest evidence, but deterministic derived or runtime-observed
// absent storage reads may seed one bounded retry under the same destination proof.
enum RedirectedFixtureSelection {
    None,
    One(SessionExecutionCandidate),
    Ambiguous,
}

fn redirected_fixture(
    inputs: Option<&Value>,
    model: &SourceModel,
    component: &str,
    context: &ProbeContext,
    output: &Value,
) -> RedirectedFixtureSelection {
    if !redirect_recovery_context_valid(model, component, context, output) {
        return RedirectedFixtureSelection::None;
    }
    let absent_reads = observed_absent_storage_reads(output);
    let mut matches = declared_session_candidates(inputs, true)
        .into_iter()
        .filter(|candidate| {
            candidate.name.starts_with("mock:")
                && candidate.material.iter().all(|(field, group)| {
                    let mechanism = match field.as_str() {
                        "storage" => dui_core::source_model::SessionReadMechanism::LocalStorage,
                        "sessionStorage" => {
                            dui_core::source_model::SessionReadMechanism::SessionStorage
                        }
                        _ => return false,
                    };
                    group.as_object().is_some_and(|values| {
                        !values.is_empty()
                            && values.iter().all(|(key, value)| {
                                !key.is_empty()
                                    && value.is_string()
                                    && context.state["environment"][field].get(key).is_none()
                                    && candidate.provenance[field][key]
                                        .as_str()
                                        .is_some_and(|p| p.starts_with("mock:"))
                                    && absent_reads.iter().any(|read| {
                                        read.mechanism == mechanism
                                            && read.key.as_str() == key.as_str()
                                    })
                            })
                    })
                })
        });
    let Some(only) = matches.next() else {
        return RedirectedFixtureSelection::None;
    };
    if matches.next().is_some() {
        RedirectedFixtureSelection::Ambiguous
    } else {
        RedirectedFixtureSelection::One(only)
    }
}

fn observed_seed_material_key(read: &session_state::ObservedStorageRead) -> Option<String> {
    let field = match read.mechanism {
        dui_core::source_model::SessionReadMechanism::LocalStorage => "storage",
        dui_core::source_model::SessionReadMechanism::SessionStorage => "sessionStorage",
        dui_core::source_model::SessionReadMechanism::CookieStore
        | dui_core::source_model::SessionReadMechanism::DocumentCookie => return None,
    };
    Some(format!("{field}.{}", read.key))
}

fn redirected_observed_seed(
    model: &SourceModel,
    component: &str,
    context: &ProbeContext,
    output: &Value,
) -> Option<SessionExecutionCandidate> {
    if !redirect_recovery_context_valid(model, component, context, output) {
        return None;
    }
    let absent_reads = observed_absent_web_storage_reads(output);
    if absent_reads.is_empty() {
        return None;
    }

    let mut material = Map::new();
    let mut provenance = json!({});
    let mut key_sources = BTreeMap::new();
    let mut runtime_observed_keys = Vec::new();
    if let Some(derived) = session_state::derive_storage_session(model) {
        let filtered =
            session_state::filter_derived_session_to_observed_keys(&derived, &absent_reads);
        let derived_keys = derived_session_key_names(&filtered);
        if !derived_keys.is_empty() {
            let (derived_material, derived_provenance) = material_from_derived_session(&filtered);
            material = derived_material;
            provenance = derived_provenance;
            for key in derived_keys {
                key_sources.insert(key, "derived");
            }
        }
    }

    let covered = key_sources.keys().cloned().collect::<BTreeSet<_>>();
    let remaining_reads = absent_reads
        .iter()
        .filter(|read| observed_seed_material_key(read).is_some_and(|key| !covered.contains(&key)))
        .cloned()
        .collect::<Vec<_>>();
    if let Some(observed) = session_state::derive_observed_storage_session(model, &remaining_reads)
    {
        let added = merge_observed_session_material(&mut material, &mut provenance, &observed);
        for key in added {
            key_sources.insert(key.clone(), "runtime-observed");
            runtime_observed_keys.push(key);
        }
    }
    if key_sources.is_empty() {
        return None;
    }
    runtime_observed_keys.sort();
    runtime_observed_keys.dedup();
    let source = if runtime_observed_keys.is_empty() {
        "derived"
    } else {
        "runtime-observed"
    };
    Some(SessionExecutionCandidate {
        source,
        name: "mock:authenticated-session".into(),
        material,
        provenance,
        unresolved_requests: Vec::new(),
        runtime_observed_keys,
        key_sources,
    })
}

fn session_retry(
    context: &ProbeContext,
    model: &SourceModel,
    component: &str,
    inputs: Option<&Value>,
    output: &Value,
    reason: &str,
    input_provenance: &str,
) -> Result<(ProbeContext, Value, SourceModel), String> {
    if context.session_evidence.is_some() || !executed_tree_has_content(output) {
        return Err(reason.to_owned());
    }
    let redirected = reason.starts_with("execution-route-mismatch: requested route ")
        && reason.contains(" settled at ");
    if !redirected && !reason.starts_with("execution-proof-missing") {
        return Err(reason.to_owned());
    }
    let (candidates, unproven_requests) = if redirected {
        let candidate = match redirected_fixture(inputs, model, component, context, output) {
            RedirectedFixtureSelection::One(candidate) => Some(candidate),
            RedirectedFixtureSelection::None => {
                redirected_observed_seed(model, component, context, output)
            }
            RedirectedFixtureSelection::Ambiguous => None,
        };
        let Some(candidate) = candidate else {
            return Err(reason.to_owned());
        };
        (vec![candidate], Vec::new())
    } else {
        session_execution_materials_for(inputs, model, context, output)
    };
    if candidates.is_empty() {
        let detail = if unproven_requests.is_empty() {
            "no declared or derivable storage, cookie, or typed response material".to_owned()
        } else {
            unproven_requests.join(" | ")
        };
        return Err(format!(
            "{reason}; authenticated-session-unresolved: {detail}"
        ));
    }
    let mut unresolved = Vec::new();
    for candidate in candidates.into_iter().take(4) {
        let SessionExecutionCandidate {
            source,
            name,
            mut material,
            mut provenance,
            unresolved_requests,
            runtime_observed_keys,
            mut key_sources,
        } = candidate;
        let mut last_failure = "session candidate was not executed".to_owned();
        let mut runtime_seeded_keys = runtime_observed_keys;
        let mut seeding_rounds = 0u32;
        for round in 0..3 {
            let mut candidate_context = context_with_execution(context, &material);
            match execute_probe(&candidate_context, model, component, None, input_provenance) {
                Ok((mut accepted, converted)) => {
                    let mut key_names = Map::new();
                    for field in ["storage", "sessionStorage", "cookies", "resources"] {
                        let keys = material
                            .get(field)
                            .and_then(Value::as_object)
                            .map(|values| values.keys().cloned().collect::<Vec<_>>())
                            .unwrap_or_default();
                        key_names.insert(field.into(), json!(keys));
                    }
                    runtime_seeded_keys.sort();
                    runtime_seeded_keys.dedup();
                    let mocked_values = mocked_execution_values(&material, &provenance);
                    let key_source_evidence = key_sources
                        .iter()
                        .map(|(key, key_source)| (key.clone(), json!(key_source)))
                        .collect::<Map<String, Value>>();
                    let mut evidence = json!({
                        "state": name,
                        "source": source,
                        "gate": "behavioral: default execution failed requested-route proof",
                        "redirectRecovery": redirected,
                        "keys": key_names,
                        "keySources": key_source_evidence,
                        "provenance": provenance,
                        "mockValues": mocked_values,
                        "unresolvedRequests": unresolved_requests,
                        "runtimeObservedKeys": runtime_seeded_keys,
                        "runtimeSeedingRounds": seeding_rounds,
                    });
                    if redirected {
                        // The all-states report built after success needs where the default
                        // state settled; the failed default output does not escape this
                        // recovery path in any other form.
                        if let Some(url) = output.get("settledUrl").and_then(Value::as_str) {
                            evidence["defaultSettledUrl"] = json!(url);
                        }
                        if let Some(route) = settled_route_from_execution(output) {
                            evidence["defaultSettledRoute"] = json!(route);
                        }
                    }
                    if redirected && !confirmed_fixture(&accepted, &context.base_url, &evidence) {
                        return Err(reason.to_owned());
                    }
                    attach_session_evidence(&mut accepted, &evidence);
                    candidate_context.session_evidence = Some(evidence);
                    return Ok((candidate_context, accepted, converted));
                }
                Err(error) => {
                    let can_seed_more = error.reason.starts_with("execution-proof-missing")
                        && round + 1 < 3
                        && error.output.as_ref().is_some_and(|failure_output| {
                            let observed_reads = if redirected {
                                observed_absent_web_storage_reads(failure_output)
                            } else {
                                observed_absent_storage_reads(failure_output)
                            };
                            let observed = session_state::derive_observed_storage_session(
                                model,
                                &observed_reads,
                            );
                            if let Some(observed) = observed {
                                let added = merge_observed_session_material(
                                    &mut material,
                                    &mut provenance,
                                    &observed,
                                );
                                if !added.is_empty() {
                                    runtime_seeded_keys.extend(added.iter().cloned());
                                    for key in added {
                                        key_sources.insert(key, "runtime-observed");
                                    }
                                    seeding_rounds += 1;
                                    return true;
                                }
                            }
                            false
                        });
                    last_failure = error.reason;
                    if !can_seed_more {
                        break;
                    }
                }
            }
        }
        unresolved.push(format!("{name}: {last_failure}"));
    }
    let mut detail = unresolved.join(" | ");
    if !unproven_requests.is_empty() {
        if !detail.is_empty() {
            detail.push_str(" | ");
        }
        detail.push_str(&unproven_requests.join(" | "));
    }
    Err(format!(
        "{reason}; authenticated-session-unresolved: {detail}"
    ))
}

fn observed_routing_mode_from_output(output: &Value) -> Option<&str> {
    output
        .pointer("/routing/observedMode")
        .and_then(Value::as_str)
}

fn context_with_hash_route(context: &ProbeContext) -> Option<ProbeContext> {
    if context.static_document || context.base_url.contains("#/") {
        return None;
    }
    let base_url = hash_route_url(&context.base_url)?;
    let mut next = context.clone();
    next.base_url = base_url;
    Some(next)
}

fn hash_retry_context(context: &ProbeContext, output: &Value) -> Option<ProbeContext> {
    (observed_routing_mode_from_output(output) == Some("hash"))
        .then(|| context_with_hash_route(context))
        .flatten()
}

fn observe_boot_routing_mode(context: &ProbeContext) -> Option<String> {
    // This fallback runs only after a route module failure. A site-wide
    // answer keyed by HTML cannot identify the current JS, viewport,
    // resource replies or session, even when the shell is byte-identical.
    let job = BrowserlessExecutionJob {
        artifact_root: context.artifact_root.clone(),
        html: context.html.clone(),
        module: context.module.clone(),
        project_root: Some(context.project_root.clone()),
        base_url: "https://dui.local/".to_owned(),
        width: context.width,
        height: context.height,
        state: context.state.clone(),
        bootstrap_js: context.bootstrap_js.clone(),
        measurement_feedback: None,
        probe_global: None,
        document_scripts: context.static_document,
        shell_classic_scripts: context.shell_classic_scripts,
        timeout: context.timeout,
        memory_cap_bytes: context.memory_cap_bytes,
        output_size_cap_bytes: 64 * 1024 * 1024,
        cancellation: context.cancellation.clone(),
    };
    let mut renderer = dui_render_browserless::BrowserlessRenderer::new();
    let execution = dui_ports::Renderer::execute_browserless(&mut renderer, &job).ok()?;
    let boot_failed = execution
        .output
        .get("moduleError")
        .is_some_and(|value| !value.is_null())
        || execution
            .output
            .get("uncaughtErrors")
            .and_then(Value::as_array)
            .is_some_and(|errors| !errors.is_empty())
        || !execution_completed_without_fatal_error(&execution.output);
    if boot_failed {
        return None;
    }
    Some(
        observed_routing_mode_from_output(&execution.output)
            .unwrap_or("unresolved")
            .to_owned(),
    )
}

const RUNTIME_RESOURCE_MAX_ROUNDS: usize = 3;

fn context_with_runtime_resource_intake(
    context: &ProbeContext,
    intake: crate::remote_resources::RemoteDocumentResources,
) -> ProbeContext {
    let mut next = context.clone();
    if !intake.worker.is_empty() || !intake.font_worker.is_empty() {
        let environment = next.state["environment"]
            .as_object_mut()
            .expect("worker environment");
        if !intake.worker.is_empty() {
            let remote = environment
                .entry("remoteResources")
                .or_insert_with(|| json!({}))
                .as_object_mut()
                .expect("worker remote resources object");
            for (url, entry) in intake.worker {
                remote.insert(url, entry);
            }
        }
        if !intake.font_worker.is_empty() {
            let remote = environment
                .entry("remoteFontResources")
                .or_insert_with(|| json!({}))
                .as_object_mut()
                .expect("worker remote font resources object");
            for (url, entry) in intake.font_worker {
                remote.insert(url, entry);
            }
        }
    }
    if !intake.records.is_empty() {
        let mut records = next.remote_records.to_vec();
        records.extend(intake.records);
        crate::remote_resources::sort_remote_records(&mut records);
        next.remote_records = records.into();
    }
    if !intake.unavailable.is_empty() {
        let mut unavailable = next.remote_unavailable.to_vec();
        unavailable.extend(intake.unavailable);
        unavailable.sort();
        unavailable.dedup();
        next.remote_unavailable = unavailable.into();
    }
    next
}

fn count_network_entries(output: &Value, status: &str, remote_only: bool) -> usize {
    output
        .pointer(&format!("/network/{status}"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|entry| {
            !remote_only || entry.get("source").and_then(Value::as_str) == Some("remote-resource")
        })
        .count()
}

fn runtime_round_evidence(output: &Value, round: usize, automatic_hash: bool) -> Value {
    json!({
        "round": round + 1,
        "automaticHashRoute": automatic_hash,
        "observedRoutingMode": observed_routing_mode_from_output(output),
        "cpuMs": output.pointer("/metrics/cpuMs").cloned().unwrap_or(Value::Null),
        "pendingRequestCount": count_network_entries(output, "pending", false),
        "answeredRemoteResourceCount": count_network_entries(output, "answered", true),
        "failedRemoteResourceCount": count_network_entries(output, "failed", true),
    })
}

fn attach_runtime_round_evidence(output: &mut Value, rounds: &[Value]) {
    let metrics = output
        .get_mut("metrics")
        .and_then(Value::as_object_mut)
        .expect("browserless execution metrics object");
    metrics.insert(
        "runtimeResourceRounds".into(),
        Value::Array(rounds.to_vec()),
    );
}

// A document may throw before the normal layout bridge gets a tree. A
// failed run can identify read sites, never supply boxes or a publishable
// tree. Only a fresh, independently validated execution can recover it.
fn failed_rectangle_sites(output: &Value) -> Option<BTreeSet<String>> {
    let failures = output.pointer("/documentScripts/failures")?.as_array()?;
    let reads = output.get("measurementReads")?;
    if failures.is_empty()
        || !failures.iter().all(|f| {
            matches!(
                f["type"].as_str(),
                Some("inline-script-error" | "external-script-error")
            )
        })
        || reads["truncated"] != 0
        || reads["round"] != 0
        || reads["nonFiniteAnswers"]["apis"]["getBoundingClientRect"].as_u64()? == 0
    {
        return None;
    }
    let sites = reads["reads"]
        .as_array()?
        .iter()
        .filter(|r| r["status"] == "unknown" && r["api"] == "getBoundingClientRect")
        .filter_map(|r| r["xpath"].as_str().map(str::to_owned))
        .collect::<BTreeSet<_>>();
    (!sites.is_empty() && sites.len() <= 256).then_some(sites)
}

// Report only bounded counts and CSS property names. The
// underlying trace can contain selectors, node identities and source data.
#[derive(Default)]
struct RectangleTrace {
    issues: BTreeSet<&'static str>,
    modeled: BTreeSet<sm::StyleProperty>,
    properties: BTreeSet<String>,
    unresolved: usize,
    dependent_unresolved: usize,
    truncated: bool,
}

impl RectangleTrace {
    fn observe(&mut self, feedback: &Value, sites: &BTreeSet<String>, dependent: Option<&str>) {
        for row in feedback["unresolved"].as_array().into_iter().flatten() {
            let Some(path) = row["xpath"].as_str() else {
                continue;
            };
            if sites.contains(path) {
                self.unresolved += 1;
            } else if dependent == Some(path) {
                self.dependent_unresolved += 1;
            } else {
                continue;
            }
            self.truncated |= row["blockersTruncated"] == true;
            for reason in row["blockingBoxes"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|group| &group["reason"])
                .chain(row["reasons"].as_array().into_iter().flatten())
            {
                let Some(text) = reason.as_str() else {
                    continue;
                };
                let text = text.strip_prefix("an ancestor's ").unwrap_or(text);
                let category = match text {
                    "display is unresolved" => "display",
                    "element was not laid out" | "an ancestor was not laid out" => "absent-box",
                    "overflow-wrap emergency wrapping is not proven" => "text-wrap",
                    "table column boxes are not laid out" => "table-column",
                    "box is not finite" => "non-finite-box",
                    _ if text.contains("replaced element size is unknown") => "intrinsic-size",
                    _ if text.starts_with("unmodeled property ") => "unmodeled-style",
                    _ => {
                        if let Some(property) = dui_layout::unresolved_entry_property(text) {
                            self.modeled.insert(property);
                            "unresolved-style"
                        } else {
                            "other"
                        }
                    }
                };
                self.issues.insert(category);
                if let Some(property) = text
                    .strip_prefix("unmodeled property ")
                    .and_then(|text| text.strip_suffix(" may affect layout"))
                    .filter(|prop| {
                        !prop.is_empty()
                            && prop.len() <= 64
                            && !prop.starts_with("--")
                            && prop
                                .bytes()
                                .all(|byte| byte.is_ascii_lowercase() || byte == b'-')
                    })
                {
                    if self.properties.len() < 32 {
                        self.properties.insert(property.to_owned());
                    } else if !self.properties.contains(property) {
                        self.truncated = true;
                    }
                }
            }
        }
    }
}

// The worker can try at most 128 live lookups. Never forward raw worker
// fields, paths, or counts inconsistent with that attempt budget.
fn rectangle_misses(output: &Value) -> Option<Value> {
    let misses = output.pointer("/measurementReads/rectangleMisses")?;
    let mut counts = Map::new();
    let mut remaining = 128_u64;
    for key in ["layoutLimit", "noReply", "missingBox"] {
        let count = misses[key].as_u64()?;
        remaining = remaining.checked_sub(count)?;
        counts.insert(key.to_owned(), json!(count));
    }
    Some(Value::Object(counts))
}

fn retry_document_rectangles(
    context: &ProbeContext,
    model: &SourceModel,
    component: &str,
    input_provenance: &str,
    options: &dui_expand::ExpandOptions,
    fonts: &mut crate::archive_text::FontSession<'_>,
    original: &mut Value,
) -> Option<(Value, SourceModel, BTreeSet<String>)> {
    let sites = failed_rectangle_sites(original)?;
    let dir = tempfile::tempdir().ok()?;
    let path = dir.path().join("rectangles.json");
    fs::write(
        &path,
        serde_json::to_vec(&json!({"rectanglePaths": sites, "followRectangleReads": true})).ok()?,
    )
    .ok()?;
    // Only the original sites determine retry coverage. A later path can
    // reserve space for its own proven box, never provide its coordinates.
    let mut priority = sites.clone();
    let mut measured = BTreeSet::new();
    let mut requests = 0;
    let mut replies = 0;
    let mut trace = RectangleTrace::default();
    let mut measure = |snapshot: &Value| {
        // No callbacks or final-state estimates from the failed execution.
        if snapshot["rectangle"] != true || requests >= 6 {
            return None;
        }
        requests += 1;
        if let Some(path) = snapshot.get("rectanglePath") {
            let path = path.as_str()?;
            if !path.starts_with('/') || (priority.len() >= 256 && !priority.contains(path)) {
                return None;
            }
            priority.insert(path.to_owned());
        }
        let boxes = snapshot_boxes(
            snapshot,
            context,
            model,
            // Bootstrap follows a failed execution. No destination has been
            // validated yet, even if the failed output contains a URL.
            &SnapshotRoutes {
                request: &context.base_url,
                source: (component, context.proof_url()),
                destination: None,
            },
            fonts,
            options,
            Some((&sites, &mut trace)),
        )?;
        let reply = rectangle_reply(boxes, &priority)?;
        replies += 1;
        measured.extend(
            sites
                .iter()
                .filter(|s| reply.get(s.as_str()).is_some())
                .cloned(),
        );
        Some(reply)
    };
    let result = execute_probe_detailed(
        context,
        model,
        component,
        Some(path),
        input_provenance,
        Some(&mut measure),
    );
    if let Ok((output, _)) = &result
        && measured == sites
        && live_rectangles_confirmed(output, &sites)
    {
        // Successful live reads can reach new sites after the original throw.
        // Carry their paths, never their coordinates, into final verification.
        let mut required = sites.clone();
        required.extend(
            output
                .pointer("/measurementReads/lookups")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter(|entry| {
                    entry["measuredAtRead"] == true && entry.get("metricAtRead").is_none()
                })
                .filter_map(|entry| entry["xpath"].as_str().map(str::to_owned)),
        );
        if required.len() <= 256 && live_size_reads(output).is_some() {
            return result.ok().map(|(output, model)| (output, model, required));
        }
    }
    // Preserve the original failure. Summarize only the independent attempt,
    // without exposing its DOM, script messages, addresses or geometry.
    let retry = match &result {
        Ok((output, _)) => Some(output),
        Err(failure) => failure.output.as_ref(),
    };
    let confirmed = retry
        .and_then(|output| output.pointer("/measurementReads/lookups"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|entry| entry["measuredAtRead"] == true && entry.get("metricAtRead").is_none())
        .filter_map(|entry| entry["xpath"].as_str())
        .filter(|path| sites.contains(*path))
        .collect::<BTreeSet<_>>()
        .len();
    original["layoutBridge"]["rectangleRetry"] = json!({
        "requestedSites": sites.len(),
        "snapshots": requests,
        "replies": replies,
        "confirmedSites": confirmed,
        "unresolvedSiteSnapshots": trace.unresolved,
        "unresolvedDependentSnapshots": trace.dependent_unresolved,
        "rectangleMisses": retry.and_then(rectangle_misses),
        "layoutIssues": trace.issues,
        "unresolvedProperties": trace.modeled,
        "unmodeledProperties": trace.properties,
        "traceTruncated": trace.truncated,
        "probeSucceeded": result.is_ok(),
        "nonFiniteAnswers": retry.and_then(|output| output.pointer("/measurementReads/nonFiniteAnswers/count")).and_then(Value::as_u64),
    });
    None
}

// A path alone does not distinguish an offset read from a client read or
// from a rectangle on the same element. Keep occurrence order and require
// a finite, independently measured value for each call on final replay.
fn live_size_reads(output: &Value) -> Option<Vec<(String, String)>> {
    let mut required = Vec::new();
    for entry in output.pointer("/measurementReads/lookups")?.as_array()? {
        if entry["measuredAtRead"] != true || entry.get("metricAtRead").is_none() {
            continue;
        }
        let metric = &entry["metricAtRead"];
        let api = metric[0].as_str()?;
        if !matches!(
            api,
            "offsetWidth" | "offsetHeight" | "clientWidth" | "clientHeight"
        ) || !metric[1].is_number()
        {
            return None;
        }
        required.push((entry["xpath"].as_str()?.to_owned(), api.to_owned()));
    }
    Some(required)
}

// The layout bridge may replay again with settled boxes. A recovery remains
// valid only if the published execution also measured every site at read time.
fn live_rectangles_confirmed(output: &Value, sites: &BTreeSet<String>) -> bool {
    let reads = &output["measurementReads"];
    non_finite_layout_answers(output).is_none()
        && reads["truncated"] == 0
        && reads["lookups"].as_array().is_some_and(|lookups| {
            sites.iter().all(|site| {
                lookups.iter().any(|entry| {
                    entry["measuredAtRead"] == true
                        && entry.get("metricAtRead").is_none()
                        && entry["xpath"].as_str() == Some(site.as_str())
                })
            })
        })
}

/// Merge newly proven mock responses into the worker resources a re-execution reads.
/// Existing entries, declared or injected, always win; injection is monotonic.
fn context_with_response_mocks(
    context: &ProbeContext,
    resources: &BTreeMap<String, Value>,
) -> ProbeContext {
    let mut next = context.clone();
    let environment = next.state["environment"]
        .as_object_mut()
        .expect("worker environment");
    let existing = environment
        .entry("resources")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .expect("worker resources object");
    for (key, entry) in resources {
        existing.entry(key.clone()).or_insert_with(|| entry.clone());
    }
    next
}

fn response_mocks_absent_from_state(
    context: &ProbeContext,
    resources: &BTreeMap<String, Value>,
) -> BTreeMap<String, Value> {
    let declared = context
        .state
        .pointer("/environment/resources")
        .and_then(Value::as_object);
    resources
        .iter()
        .filter(|(key, _)| !declared.is_some_and(|entries| entries.contains_key(*key)))
        .map(|(key, entry)| (key.clone(), entry.clone()))
        .collect()
}

fn execute_context_with_runtime_resources(
    context: &ProbeContext,
    model: &SourceModel,
    component: &str,
    inputs: Option<&Value>,
    input_provenance: &str,
    detect_hash_routing: bool,
    mut recover: impl FnMut(&mut ProbeFailure) -> Option<(Value, SourceModel)>,
) -> Result<(ProbeContext, Value, SourceModel), ProbeFailure> {
    let mut active = context.clone();
    let mut rounds = Vec::new();
    for round in 0..RUNTIME_RESOURCE_MAX_ROUNDS {
        let attempt = execute_context_with_session_recovery(
            &active,
            model,
            component,
            inputs,
            input_provenance,
            detect_hash_routing,
        )
        .or_else(|mut failure| {
            if let Some(failure_output) = failure.output.as_mut() {
                let (_, unproven) = derived_response_mocks_for(
                    model,
                    &active.project_root,
                    &active.base_url,
                    failure_output,
                );
                annotate_unproven_pending_requests(failure_output, &active.base_url, &unproven);
            }
            if round == 0
                && context.static_document
                && !failure.module_error
                && let Some((output, converted)) = recover(&mut failure)
            {
                return Ok((active.clone(), output, converted));
            }
            Err(failure)
        });
        // Conversion can reject pending document resources before the normal
        // intake round. Only retry with an eligible recorded image response.
        // The next execution must independently pass every document check.
        let (returned, mut output, mut converted) = match attempt {
            Err(failure)
                if active.static_document
                    && round + 1 < RUNTIME_RESOURCE_MAX_ROUNDS
                    && active.state.get("_duiAssetPrefix").is_none()
                    && failure.reason == UNRESOLVED_DOCUMENT_RESOURCES =>
            {
                let Some(output) = failure.output.as_ref() else {
                    return Err(failure);
                };
                if !pending_document_images_only(output) {
                    return Err(failure);
                }
                let intake = crate::remote_resources::read_runtime_resources(
                    output,
                    &active.base_url,
                    &active.state,
                    &active.remote_records,
                    &active.initial_remote_records,
                );
                if intake.records.is_empty() || !intake.unavailable.is_empty() {
                    return Err(failure);
                }
                rounds.push(runtime_round_evidence(output, round, false));
                active = context_with_runtime_resource_intake(&active, intake);
                continue;
            }
            result => result?,
        };
        active = returned;
        let automatic_hash = detect_hash_routing
            && active.base_url != context.base_url
            && hash_route_url(&context.base_url).as_ref() == Some(&active.base_url);
        rounds.push(runtime_round_evidence(&output, round, automatic_hash));
        // Server data is always a mocked state: every pending request this output leaves
        // behind is evaluated, answered with the proven mock in a following round when its
        // shape is proven, and otherwise labelled response-shape-unproven with its detail.
        let (mock_resources, unproven) =
            derived_response_mocks_for(model, &active.project_root, &active.base_url, &output);
        annotate_unproven_pending_requests(&mut output, &active.base_url, &unproven);
        if round + 1 == RUNTIME_RESOURCE_MAX_ROUNDS || active.state.get("_duiAssetPrefix").is_some()
        {
            attach_runtime_round_evidence(&mut output, &rounds);
            return Ok((active, output, converted));
        }
        let new_mocks = response_mocks_absent_from_state(&active, &mock_resources);
        let intake = crate::remote_resources::read_runtime_resources(
            &output,
            &active.base_url,
            &active.state,
            active.remote_records.as_ref(),
            active.initial_remote_records.as_ref(),
        );
        if intake.worker.is_empty() && intake.font_worker.is_empty() && new_mocks.is_empty() {
            if !intake.records.is_empty() || !intake.unavailable.is_empty() {
                active = context_with_runtime_resource_intake(&active, intake);
                if let Some(document) = converted.executed_document.as_mut() {
                    document.remote_resources = crate::remote_resources::records_read_by_execution(
                        active.remote_records.as_ref(),
                        &output,
                        active.initial_remote_records.as_ref(),
                    );
                }
            }
            attach_runtime_round_evidence(&mut output, &rounds);
            return Ok((active, output, converted));
        }
        if !new_mocks.is_empty() {
            active = context_with_response_mocks(&active, &new_mocks);
        }
        active = context_with_runtime_resource_intake(&active, intake);
        // A missing response can send a path router to a temporary hash
        // destination. Re-probe the original request with the new inputs.
        // Only this round's router can select hash mode for these inputs.
        if automatic_hash {
            active.base_url.clone_from(&context.base_url);
        }
    }
    unreachable!("runtime resource round loop always returns")
}

fn execute_context_with_session_recovery(
    context: &ProbeContext,
    model: &SourceModel,
    component: &str,
    inputs: Option<&Value>,
    input_provenance: &str,
    detect_hash_routing: bool,
) -> Result<(ProbeContext, Value, SourceModel), ProbeFailure> {
    match execute_probe(context, model, component, None, input_provenance) {
        Ok((output, converted)) => {
            if detect_hash_routing && let Some(hash_context) = hash_retry_context(context, &output)
            {
                return execute_context_with_session_recovery(
                    &hash_context,
                    model,
                    component,
                    inputs,
                    input_provenance,
                    detect_hash_routing,
                );
            }
            Ok((context.clone(), output, converted))
        }
        Err(mut probe_failure) => {
            if detect_hash_routing
                && let Some(output) = probe_failure.output.as_ref()
                && let Some(hash_context) = hash_retry_context(context, output)
            {
                return execute_context_with_session_recovery(
                    &hash_context,
                    model,
                    component,
                    inputs,
                    input_provenance,
                    detect_hash_routing,
                );
            }
            if detect_hash_routing
                && probe_failure.module_error
                && !context.base_url.contains("#/")
                && route_from_url(&context.base_url).as_deref() != Some("/")
            {
                match observe_boot_routing_mode(context).as_deref() {
                    Some("hash") => {
                        if let Some(hash_context) = context_with_hash_route(context) {
                            return execute_context_with_session_recovery(
                                &hash_context,
                                model,
                                component,
                                inputs,
                                input_provenance,
                                detect_hash_routing,
                            );
                        }
                    }
                    Some("unresolved") => {
                        probe_failure.reason = format!(
                            "execution-routing-unresolved: routing mode could not be proven from observed DOM behavior (no hashchange or popstate navigation observed); {}",
                            probe_failure.reason
                        );
                        return Err(probe_failure);
                    }
                    _ => {}
                }
            }
            if (probe_failure.reason.starts_with("execution-proof-missing")
                || probe_failure
                    .reason
                    .starts_with("execution-route-mismatch:"))
                && probe_failure.output.is_some()
            {
                let ProbeFailure {
                    reason,
                    output,
                    evidence,
                    observed_routing_mode,
                    module_error,
                } = probe_failure;
                return session_retry(
                    context,
                    model,
                    component,
                    inputs,
                    output.as_ref().expect("proof failure output"),
                    &reason,
                    input_provenance,
                )
                .map_err(|error| ProbeFailure {
                    reason: error,
                    output,
                    evidence,
                    observed_routing_mode,
                    module_error,
                });
            }
            Err(probe_failure)
        }
    }
}

fn literal_string(expr: &sm::Expr) -> Option<&str> {
    match expr {
        sm::Expr::Literal { value } => value.as_str(),
        _ => None,
    }
}

fn collect_execution_xpaths(node: &sm::Node, out: &mut std::collections::BTreeMap<String, String>) {
    if let sm::Node::Element(element) = node
        && let Some(xpath) = element
            .props
            .get("data-dui-execution-xpath")
            .and_then(literal_string)
    {
        out.insert(element.id.clone(), xpath.to_owned());
    }
    for child in node.children() {
        collect_execution_xpaths(child, out);
    }
}

fn finite_box(node: &BoxNode) -> bool {
    [node.x, node.y, node.width, node.height]
        .iter()
        .all(|value| value.is_finite())
}

#[derive(Clone, Copy, Debug)]
struct Affine {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
    e: f64,
    f: f64,
}

impl Affine {
    fn identity() -> Self {
        Self {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            e: 0.0,
            f: 0.0,
        }
    }

    fn translate(x: f64, y: f64) -> Self {
        Self {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            e: x,
            f: y,
        }
    }

    fn multiply(self, rhs: Self) -> Self {
        Self {
            a: self.a * rhs.a + self.c * rhs.b,
            b: self.b * rhs.a + self.d * rhs.b,
            c: self.a * rhs.c + self.c * rhs.d,
            d: self.b * rhs.c + self.d * rhs.d,
            e: self.a * rhs.e + self.c * rhs.f + self.e,
            f: self.b * rhs.e + self.d * rhs.f + self.f,
        }
    }

    fn point(self, x: f64, y: f64) -> (f64, f64) {
        (
            self.a * x + self.c * y + self.e,
            self.b * x + self.d * y + self.f,
        )
    }
}

#[derive(Clone, Copy, Debug)]
struct VisualRect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    matrix: Option<Affine>,
}

fn transform_length_px(
    length: &sm::Length,
    reference: f64,
    viewport_width: f64,
    viewport_height: f64,
    root_font_size: f64,
    zoom: f64,
) -> Option<f64> {
    let value = match length.unit {
        sm::LengthUnit::Px | sm::LengthUnit::Dp => length.value,
        sm::LengthUnit::Rem | sm::LengthUnit::Em => length.value * root_font_size,
        sm::LengthUnit::Pt => length.value * 4.0 / 3.0,
        sm::LengthUnit::Percent => length.value * reference / 100.0,
        sm::LengthUnit::Vw | sm::LengthUnit::Svw | sm::LengthUnit::Lvw | sm::LengthUnit::Dvw => {
            length.value * viewport_width / 100.0
        }
        sm::LengthUnit::Vh | sm::LengthUnit::Svh | sm::LengthUnit::Lvh | sm::LengthUnit::Dvh => {
            length.value * viewport_height / 100.0
        }
        sm::LengthUnit::Vmin => length.value * viewport_width.min(viewport_height) / 100.0,
        sm::LengthUnit::Vmax => length.value * viewport_width.max(viewport_height) / 100.0,
        sm::LengthUnit::Sp
        | sm::LengthUnit::Cqw
        | sm::LengthUnit::Cqh
        | sm::LengthUnit::Cqi
        | sm::LengthUnit::Cqb
        | sm::LengthUnit::Cqmin
        | sm::LengthUnit::Cqmax
        | sm::LengthUnit::Ch
        | sm::LengthUnit::Ex
        | sm::LengthUnit::Cap
        | sm::LengthUnit::Ic
        | sm::LengthUnit::Lh
        | sm::LengthUnit::Rlh
        | sm::LengthUnit::Rex
        | sm::LengthUnit::Rch
        | sm::LengthUnit::Rcap
        | sm::LengthUnit::Ric => return None,
    };
    (value.is_finite() && zoom.is_finite() && zoom > 0.0).then_some(
        value
            * if length.unit == sm::LengthUnit::Percent {
                1.0
            } else {
                zoom
            },
    )
}

fn element_style_value(
    element: Option<&sm::Element>,
    property: sm::StyleProperty,
) -> Option<&sm::StyleValue> {
    element?
        .style
        .iter()
        .rev()
        .find(|declaration| declaration.property == property)
        .map(|declaration| &declaration.value)
}

fn origin_length(
    element: Option<&sm::Element>,
    property: sm::StyleProperty,
    reference: f64,
    viewport_width: f64,
    viewport_height: f64,
    root_font_size: f64,
    zoom: f64,
) -> Option<f64> {
    match element_style_value(element, property) {
        None => Some(reference / 2.0),
        Some(sm::StyleValue::Length { value, unit }) => transform_length_px(
            &sm::Length {
                value: *value,
                unit: *unit,
            },
            reference,
            viewport_width,
            viewport_height,
            root_font_size,
            zoom,
        ),
        Some(_) => None,
    }
}

/// The paint transform layout computed for a box, when it keeps the box in its plane. A box
/// that takes no transform, such as a non-replaced inline box, has none.
fn layout_planar_matrix(node: &BoxNode) -> Option<Affine> {
    // Layout leaves a transform it cannot resolve out of the matrix and says so.
    let unresolved = node.unresolved.iter().any(|reason| {
        let property = reason.split(':').next().unwrap_or_default();
        property == "transform"
            || property.starts_with("transformOrigin")
            || property.starts_with("perspective")
            || property.starts_with("offset")
    });
    if unresolved {
        return None;
    }
    let Some(transform) = &node.transform else {
        return Some(Affine::identity());
    };
    let full = transform.local;
    // The points of the box have no depth of their own, so only what they map to counts. The
    // perspective of the parent does nothing to a box that stays in its plane.
    let planar = [0, 1, 3]
        .iter()
        .all(|&column| full[2][column].abs() <= 1e-9);
    let [a, b, c, d, e, f] =
        dui_layout::transform::affine(&dui_layout::transform::plane(&full)).filter(|_| planar)?;
    Some(Affine { a, b, c, d, e, f })
}

/// The transform of an element from its style alone, for the content of an `svg`, which the
/// layout gives no matrix.
fn element_transform_matrix(
    element: Option<&sm::Element>,
    width: f64,
    height: f64,
    viewport_width: f64,
    viewport_height: f64,
    root_font_size: f64,
    zoom: f64,
) -> Option<Affine> {
    let mut matrix = Affine::identity();
    match element_style_value(element, sm::StyleProperty::Transform) {
        None => {}
        Some(sm::StyleValue::Transforms { operations }) => {
            let lengths = |length: &sm::Length, basis: f64| {
                transform_length_px(
                    length,
                    basis,
                    viewport_width,
                    viewport_height,
                    root_font_size,
                    zoom,
                )
            };
            let full =
                dui_layout::transform::operations_matrix(operations, width, height, &lengths)?;
            // Only a planar transform keeps the box in its plane without depth evidence.
            let planar = full[2] == [0.0, 0.0, 1.0, 0.0]
                && (0..4).all(|row| row == 2 || full[row][2] == 0.0);
            let [a, b, c, d, e, f] =
                dui_layout::transform::affine(&dui_layout::transform::plane(&full))
                    .filter(|_| planar)?;
            matrix = Affine { a, b, c, d, e, f };
        }
        Some(_) => return None,
    }
    let origin_x = origin_length(
        element,
        sm::StyleProperty::TransformOriginX,
        width,
        viewport_width,
        viewport_height,
        root_font_size,
        zoom,
    )?;
    let origin_y = origin_length(
        element,
        sm::StyleProperty::TransformOriginY,
        height,
        viewport_width,
        viewport_height,
        root_font_size,
        zoom,
    )?;
    Some(
        Affine::translate(origin_x, origin_y)
            .multiply(matrix)
            .multiply(Affine::translate(-origin_x, -origin_y)),
    )
}

fn collect_expanded_elements<'a>(
    node: &'a sm::Node,
    out: &mut std::collections::BTreeMap<String, &'a sm::Element>,
) {
    if let sm::Node::Element(element) = node {
        out.insert(element.id.clone(), element);
    }
    for child in node.children() {
        collect_expanded_elements(child, out);
    }
}

#[allow(clippy::too_many_arguments)]
fn collect_visual_rects(
    node: &BoxNode,
    parent: Option<(&BoxNode, Option<Affine>)>,
    inside_svg: bool,
    elements: &std::collections::BTreeMap<String, &sm::Element>,
    facts: &LayoutFacts,
    animation_translations: &std::collections::BTreeMap<String, Option<(f64, f64)>>,
    viewport_width: f64,
    viewport_height: f64,
    root_font_size: f64,
    out: &mut std::collections::BTreeMap<String, Option<VisualRect>>,
) {
    let element = elements.get(&node.id).copied();
    let zoom = facts
        .get(&node.id)
        .and_then(|fact| fact.effective_zoom)
        .filter(|zoom| zoom.is_finite() && *zoom > 0.0)
        .unwrap_or(1.0);
    let (relative_x, relative_y, parent_world) = if let Some((parent, world)) = parent {
        (node.x - parent.x, node.y - parent.y, world)
    } else {
        (node.x, node.y, Some(Affine::identity()))
    };
    let base = parent_world.map(|world| world.multiply(Affine::translate(relative_x, relative_y)));
    let local = base.and_then(|_| {
        if let Some(translation) = animation_translations.get(&node.id) {
            // Absolute translations commute with transform-origin offsets.
            translation.map(|(x, y)| Affine::translate(x * zoom, y * zoom))
        } else if !inside_svg {
            layout_planar_matrix(node)
        } else {
            element_transform_matrix(
                element,
                node.width,
                node.height,
                viewport_width,
                viewport_height,
                root_font_size,
                zoom,
            )
        }
    });
    let world = base.zip(local).map(|(base, local)| base.multiply(local));
    let visual = world.and_then(|world| {
        let points = [
            world.point(0.0, 0.0),
            world.point(node.width, 0.0),
            world.point(0.0, node.height),
            world.point(node.width, node.height),
        ];
        let min_x = points
            .iter()
            .map(|point| point.0)
            .fold(f64::INFINITY, f64::min);
        let max_x = points
            .iter()
            .map(|point| point.0)
            .fold(f64::NEG_INFINITY, f64::max);
        let min_y = points
            .iter()
            .map(|point| point.1)
            .fold(f64::INFINITY, f64::min);
        let max_y = points
            .iter()
            .map(|point| point.1)
            .fold(f64::NEG_INFINITY, f64::max);
        let rect = VisualRect {
            x: min_x,
            y: min_y,
            width: max_x - min_x,
            height: max_y - min_y,
            matrix: Some(world),
        };
        [rect.x, rect.y, rect.width, rect.height]
            .iter()
            .all(|value| value.is_finite())
            .then_some(rect)
    });
    out.insert(node.id.clone(), visual);
    for child in &node.children {
        collect_visual_rects(
            child,
            Some((node, world)),
            inside_svg || node.tag.as_deref() == Some("svg"),
            elements,
            facts,
            animation_translations,
            viewport_width,
            viewport_height,
            root_font_size,
            out,
        );
    }
}

fn has_unresolved_canvas_size(unresolved: &[String]) -> bool {
    unresolved.iter().any(|entry| {
        entry.starts_with("width:")
            || entry.starts_with("height:")
            || entry.starts_with("minWidth:")
            || entry.starts_with("maxWidth:")
            || entry.starts_with("minHeight:")
            || entry.starts_with("maxHeight:")
    })
}

fn collect_canvas_laid_out_sizes(
    node: &BoxNode,
    xpaths: &std::collections::BTreeMap<String, String>,
    facts: &LayoutFacts,
    out: &mut std::collections::BTreeMap<String, (f64, f64, f64)>,
) {
    if node.tag.as_deref() == Some("canvas")
        && let Some(xpath) = xpaths.get(&node.id)
        && finite_box(node)
        && !has_unresolved_canvas_size(&node.unresolved)
    {
        let zoom = facts
            .get(&node.id)
            .and_then(|fact| fact.effective_zoom)
            .filter(|zoom| zoom.is_finite() && *zoom > 0.0)
            .unwrap_or(1.0);
        out.entry(xpath.clone())
            .or_insert((node.width, node.height, zoom));
    }
    for child in &node.children {
        collect_canvas_laid_out_sizes(child, xpaths, facts, out);
    }
}

fn format_canvas_dimension(value: f64) -> String {
    let rounded = (value * 100.0).round() / 100.0;
    if (rounded.fract()).abs() < 1e-6 {
        format!("{}", rounded as i64)
    } else {
        format!("{rounded}")
    }
}

/// The preview must never enter layout feedback or turn an uncertain read into
/// a measurement. Keep both the original declaration and the unresolved evidence.
fn preview_grid_slots(node: &mut sm::Node, diagnostics: &mut Vec<sm::Diagnostic>) {
    if let sm::Node::Element(element) = node
        && element
            .props
            .get("data-dui-layout-read")
            .and_then(literal_string)
            == Some("unknown")
    {
        for declaration in &mut element.style {
            if declaration.property == sm::StyleProperty::GridTemplateColumns
                && let sm::StyleValue::Unresolved {
                    text, refinement, ..
                } = &mut declaration.value
                && refinement.is_none()
                && let Some(preview) = dui_css::grid_preview(&declaration.from.text, text)
            {
                let from = &declaration.from;
                diagnostics.push(sm::Diagnostic {
                    code: "unverified-grid-preview".into(),
                    message: format!("{}: preview uses intrinsic sizing or the declared fallback for an unresolved grid track ({text}).", element.id),
                    location: Some(from.location.clone()),
                });
                *refinement = Some(Box::new(preview));
            }
        }
    }
    for child in node.children_mut() {
        preview_grid_slots(child, diagnostics);
    }
}

fn stamp_canvas_laid_out_size_on_node(
    node: &mut sm::Node,
    sizes: &std::collections::BTreeMap<String, (f64, f64, f64)>,
) {
    if let sm::Node::Element(element) = node
        && element.tag == "canvas"
        && let Some(xpath) = element
            .props
            .get("data-dui-execution-xpath")
            .and_then(literal_string)
        && let Some((width, height, zoom)) = sizes.get(xpath)
    {
        // The execution report records the scaled layout box. These attributes feed a
        // CSS length back to a renderer that also applies native zoom, so convert them
        // to the unscaled coordinate space (CSS Viewport 1 §zoom).
        element.props.insert(
            "data-dui-canvas-width".to_owned(),
            sm::Expr::Literal {
                value: Value::String(format_canvas_dimension(*width / *zoom)),
            },
        );
        element.props.insert(
            "data-dui-canvas-height".to_owned(),
            sm::Expr::Literal {
                value: Value::String(format_canvas_dimension(*height / *zoom)),
            },
        );
    }
    for child in node.children_mut() {
        stamp_canvas_laid_out_size_on_node(child, sizes);
    }
}

fn attach_canvas_layout_evidence(
    execution_output: &mut Value,
    expanded: Option<&mut dui_expand::ExpandedModel>,
    canvas_sizes: &std::collections::BTreeMap<String, (f64, f64, f64)>,
) {
    let mut diagnostics = Vec::new();
    if let Some(canvases) = execution_output
        .get_mut("canvases")
        .and_then(Value::as_array_mut)
    {
        for canvas in canvases {
            let Some(object) = canvas.as_object_mut() else {
                continue;
            };
            let xpath = object
                .get("xpath")
                .and_then(Value::as_str)
                .map(str::to_owned);
            let kind = object
                .get("kind")
                .and_then(Value::as_str)
                .unwrap_or("html-canvas")
                .to_owned();
            let reason = object
                .get("reason")
                .and_then(Value::as_str)
                .unwrap_or("canvas drawing not rasterized")
                .to_owned();
            let unsupported = object
                .get("unsupportedContextRequests")
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join(",")
                })
                .unwrap_or_default();
            let size_label = if let Some(xpath_text) = xpath.as_deref() {
                if let Some((width, height, _)) = canvas_sizes.get(xpath_text) {
                    object.insert(
                        "laidOutSize".to_owned(),
                        json!({"width": *width, "height": *height}),
                    );
                    format!(
                        "at {xpath_text} ({}x{})",
                        format_canvas_dimension(*width),
                        format_canvas_dimension(*height)
                    )
                } else {
                    object.insert("laidOutSize".to_owned(), Value::Null);
                    format!("at {xpath_text} (laid-out size unresolved)")
                }
            } else {
                let width = object
                    .get("intrinsicSize")
                    .and_then(|size| size.get("width"))
                    .and_then(Value::as_u64)
                    .unwrap_or(0);
                let height = object
                    .get("intrinsicSize")
                    .and_then(|size| size.get("height"))
                    .and_then(Value::as_u64)
                    .unwrap_or(0);
                format!("for {kind} ({width}x{height})")
            };
            if object.get("status").and_then(Value::as_str) == Some("recorded") {
                diagnostics.push(sm::Diagnostic {
                    code: "recorded-canvas".to_owned(),
                    message: format!("Approximate Canvas 2D frame {size_label}"),
                    location: None,
                });
                continue;
            }
            let mut message = format!("unrenderable ({reason}) {size_label}");
            if !unsupported.is_empty() {
                message.push_str(&format!("; unsupported context requests: {unsupported}"));
            }
            diagnostics.push(sm::Diagnostic {
                code: "unrenderable-canvas".to_owned(),
                message,
                location: None,
            });
        }
    }
    if let Some(expanded) = expanded {
        if !canvas_sizes.is_empty() {
            for component in &mut expanded.model.components {
                stamp_canvas_laid_out_size_on_node(&mut component.root, canvas_sizes);
            }
        }
        expanded.model.diagnostics.extend(diagnostics);
    }
}

// A null settled path means this node was disconnected. Never attribute its
// failure to another node now occupying the same read-time path.
fn unknown_read_target(read: &Value) -> Option<&str> {
    if read["status"] != "unknown" {
        return None;
    }
    read.get("settledXpath").unwrap_or(&read["xpath"]).as_str()
}

fn rectangle_frame_limit(retry: bool, previous_compact: bool, current_compact: bool) -> usize {
    if retry && previous_compact && current_compact {
        12
    } else {
        6
    }
}

// A removed target can be measured across more mutations than the ordinary
// six-frame budget. Reuse the existing compact retry only for scheduled paths.
// Repetition grants work, never identity or a prior measurement.
fn repeated_transient_sizes(reads: &Value, scheduled: &BTreeSet<String>) -> bool {
    let mut counts = std::collections::BTreeMap::new();
    for read in reads["reads"].as_array().into_iter().flatten() {
        if matches!(
            read["api"].as_str(),
            Some("offsetWidth" | "offsetHeight" | "clientWidth" | "clientHeight")
        ) && read["status"] == "unknown"
            && read.get("settledXpath") == Some(&Value::Null)
            && let Some(path) = read["xpath"].as_str()
            && scheduled.contains(path)
        {
            let count = counts.entry(path).or_insert(0);
            *count += 1;
            if *count > 6 {
                return true;
            }
        }
    }
    false
}

// A size read can first appear after a rectangle was delivered. If the
// node moved without a proven box or was removed before settle, request
// live geometry. Only explicit null means removal. An absent field does not.
// The path never identifies a node or supplies a value to the next replay.
fn schedule_moved_metrics(paths: &mut BTreeSet<String>, reads: &Value, boxes: &Value) {
    for read in reads["reads"].as_array().into_iter().flatten() {
        if paths.len() >= 128 {
            break;
        }
        if matches!(
            read["api"].as_str(),
            Some("clientWidth" | "clientHeight" | "offsetWidth" | "offsetHeight")
        ) && read["status"] == "unknown"
            && let Some(path) = read["xpath"].as_str()
            && path.len() <= 512
            && match read.get("settledXpath") {
                Some(Value::Null) => true,
                Some(Value::String(settled)) => path != settled && boxes.get(settled).is_none(),
                _ => false,
            }
        {
            paths.insert(path.to_owned());
        }
    }
}

// A callback can remove or move an observed element before settle.
// Notifications may straddle the move. Paths only schedule measurements
// of the current document and never establish identity.
fn schedule_moved_intersections(paths: &mut BTreeSet<String>, lookups: &Value, boxes: &Value) {
    for row in lookups.as_array().into_iter().flatten() {
        if paths.len() + 2 > 128 {
            break;
        }
        if row["intersection"] != true || row["disconnected"] == true {
            continue;
        }
        let Some(path) = row["xpath"].as_str().filter(|path| path.len() <= 512) else {
            continue;
        };
        if let Some(settled) = row["settledXpath"].as_str() {
            if path == settled || settled.len() > 512 || boxes.get(settled).is_some() {
                continue;
            }
            paths.insert(settled.to_owned());
        } else if row.get("settledXpath") != Some(&Value::Null) {
            continue;
        }
        paths.insert(path.to_owned());
    }
}

fn intersection_box_lost(entry: Option<&Value>) -> bool {
    let Some(entry) = entry else {
        return true;
    };
    entry["sizeOnly"] == true
        || (entry["visualRectRequired"] == true && entry["visualStatus"] == "unresolved")
}

// A callback can invalidate the very geometry that caused its delivery
// without moving the target in the DOM. If its known box disappeared
// (or degraded to size-only or an unresolved visual rect), request the
// current document at the next observation. Never carry a rectangle from
// the earlier state across that transition.
fn schedule_lost_intersections(paths: &mut BTreeSet<String>, reads: &Value, boxes: &Value) {
    for read in reads["reads"].as_array().into_iter().flatten() {
        if paths.len() >= 127 {
            break;
        }
        if read["api"] == "IntersectionObserver"
            && read["status"] == "known"
            && let Some(path) = read["xpath"].as_str().filter(|s| s.len() <= 512)
            && read.get("settledXpath").is_none()
            && intersection_box_lost(boxes.get(path))
        {
            paths.insert(path.to_owned());
        }
    }
}

/// Reserve the bounded report for elements the app actually tried to read.
/// This changes only evidence selection, never the boxes sent to the worker.
fn limit_measurement_evidence(unresolved: &mut Vec<Value>, reads: &Value) {
    const LIMIT: usize = 256;
    if unresolved.len() <= LIMIT {
        return;
    }
    let mut order = std::collections::BTreeMap::new();
    for read in reads["reads"].as_array().into_iter().flatten() {
        if let Some(xpath) = unknown_read_target(read) {
            let rank = order.len();
            order.entry(xpath).or_insert(rank);
        }
    }
    unresolved.sort_by_key(|entry| {
        entry["xpath"]
            .as_str()
            .and_then(|path| order.get(path))
            .copied()
            .unwrap_or(usize::MAX)
    });
    unresolved.truncate(LIMIT);
}

/// The read may precede a replacement or removal. An absent path is evidence
/// about the settled model only, never a reason to reuse another box.
fn mark_absent_read_paths(reads: &mut Value, paths: &std::collections::BTreeMap<String, String>) {
    let Some(rows) = reads["reads"].as_array_mut() else {
        return;
    };
    let settled: BTreeSet<_> = paths.values().map(String::as_str).collect();
    for row in rows {
        if row["status"] == "unknown"
            && let Some(path) = row["xpath"].as_str()
            && !path.is_empty()
            && !settled.contains(path)
        {
            row["xpathAbsentFromSettledModel"] = json!(true);
        }
    }
}

// An absolutely positioned, unwrapped text leaf with physical pixel
// insets and no box decorations has a content-sized rectangle. Never use
// its in-flow inline fragment or a later string at the same XPath.
fn probe_rectangles(
    root: &sm::Node,
    path: &str,
    texts: &[Value],
    input: &LayoutInput,
    measurer: &mut impl dui_layout::TextMeasurer,
) -> Option<Value> {
    use sm::StyleProperty as P;
    let mut elements = std::collections::BTreeMap::new();
    collect_expanded_elements(root, &mut elements);
    let at = |key: &str| {
        elements.values().copied().find(|e| {
            e.props
                .get("data-dui-execution-xpath")
                .and_then(literal_string)
                == Some(key)
        })
    };
    let html = at("/html[1]")?;
    let body = at("/html[1]/body[1]")?;
    let element = at(path)?;
    let property = |p| element_style_value(Some(element), p);
    let px = |p| match property(p)? {
        sm::StyleValue::Length {
            value,
            unit: sm::LengthUnit::Px,
        } => Some(*value),
        _ => None,
    };
    if texts.len() > 256 || !matches!(element.children.as_slice(),[sm::Node::Text(_)])
        || !matches!(element.tag.as_str(), "span" | "div" | "p")
        || [html, body, element].iter().any(|e| !crate::layout_reads::text_probe_style_proven(e))
        || matches!(property(P::Display), Some(sm::StyleValue::Keyword { value }) if !matches!(value.as_str(), "block" | "inline" | "inline-block"))
        || !matches!(property(P::Position), Some(sm::StyleValue::Keyword { value }) if value == "absolute")
        || [P::Width,P::Height,P::MinWidth,P::MaxWidth,P::MinHeight,P::MaxHeight,
            P::Right,P::Bottom,P::AspectRatio].into_iter().any(|p| property(p).is_some())
        || [P::BorderTopWidth,P::BorderLeftWidth,P::BorderBottomWidth,P::BorderRightWidth,
            P::PaddingTop,P::PaddingBottom,P::PaddingStart,P::PaddingEnd,P::MarginStart,P::MarginTop]
            .into_iter().any(|p| property(p).is_some() && px(p)!=Some(0.0))
        || matches!(property(P::TextTransform),Some(sm::StyleValue::Keyword{value}) if value != "none")
        || [html,body,element].iter().any(|e| element_style_value(Some(e),P::Transform).is_some()
            || matches!(element_style_value(Some(e),P::Display),Some(sm::StyleValue::Keyword{value}) if value == "none"))
        || [html,body].iter().any(|e| matches!(element_style_value(Some(e),P::Position),Some(sm::StyleValue::Keyword{value}) if value != "static"))
        // This narrow text probe resolves only one absolute text leaf. Zoomed
        // ancestors need the full layout proof, including their effective factor.
        || [html,body,element].iter().any(|e| element_style_value(Some(e),P::Zoom).is_some())
    { return None; }
    let x = px(P::Left)?;
    let y = px(P::Top)?;
    let style = dui_layout::resolved_text_style(&[html, body, element], input, measurer);
    if style.white_space != "pre" {
        return None;
    }
    let mut result = Map::new();
    for text in texts.iter().filter_map(Value::as_str) {
        if text.len() > 512 || text.contains(['\r', '\n', '\t']) {
            continue;
        }
        let size = if text.is_empty() {
            dui_layout::TextMeasure::default()
        } else {
            measurer.measure(text, &style, None)
        };
        result.insert(
            text.to_owned(),
            json!({"x":x,"y":y,"width":size.width,"height":size.height}),
        );
    }
    Some(Value::Object(result))
}

/// Content-box inline sizes that the current expanded model's layout proves for query
/// containers. This helper is the shell bridge between `dui-layout` and expansion; the
/// expander receives the returned facts later as plain input and never depends on layout.
fn layout_proven_container_sizes(
    fonts: &mut crate::archive_text::FontSession<'_>,
    model: &sm::SourceModel,
    component: &str,
    width: f64,
    height: f64,
    root_font_size: Option<f64>,
    cascade_report: Option<&dui_expand::BuiltCssCascadeReport>,
) -> Result<BTreeMap<String, f64>, String> {
    let input = LayoutInput {
        component: component.to_owned(),
        width,
        height,
        root_font_size,
        font_scale: None,
        zoom: None,
        color_scheme: None,
    };
    let mut measurer = crate::archive_text::ArchiveText::new(model, fonts);
    let root = &model
        .components
        .iter()
        .find(|candidate| candidate.id == component)
        .ok_or_else(|| format!("layout-unavailable: missing component {component}"))?
        .root;
    let execution_time = model
        .executed_document
        .as_ref()
        .and_then(|document| document.time.as_ref());
    let evidence = crate::layout_reads::geometry_evidence(root);
    let index = crate::layout_reads::measurement_elements_with_report(
        &evidence,
        model.built_css_cascade.as_ref(),
        cascade_report,
        execution_time,
    );
    let (tree, facts) = layout_model_with_inline_containment(
        model,
        &input,
        &mut measurer,
        &index.inline_containment,
    )
    .map_err(|error| format!("layout-unavailable: {error}"))?;
    Ok(crate::layout_reads::proven_container_inline_sizes(
        index,
        &tree,
        &facts,
        measurer.estimated_advances_only(),
        model.built_css_cascade.as_ref(),
    ))
}

pub(crate) struct ContainerFixedPointExpansion {
    pub(crate) expanded: dui_expand::ExpandedModel,
    pub(crate) converged: bool,
    pub(crate) rounds: usize,
    pub(crate) proven_container_inline_sizes: BTreeMap<String, f64>,
    pub(crate) layout_error: Option<String>,
}

pub(crate) const CONTAINER_QUERY_FIXED_POINT_MAX_ROUNDS: usize = 4;

fn model_has_container_queries(model: &sm::SourceModel) -> bool {
    model
        .built_css_cascade
        .as_ref()
        .is_some_and(|table| table.rules.iter().any(|rule| !rule.containers.is_empty()))
}

/// Run the bounded cascade/layout fixed point for the static expansion path. Facts are
/// only added when a layout of the expansion that will consume them proves them; when the
/// small bound is not enough, the conservative result is a fresh expansion without those
/// input facts rather than a possibly unstable width.
pub(crate) fn expand_container_query_fixed_point(
    fonts: &mut crate::archive_text::FontSession<'_>,
    model: &sm::SourceModel,
    options: &dui_expand::ExpandOptions,
) -> Result<ContainerFixedPointExpansion, dui_expand::ExpandError> {
    expand_container_query_fixed_point_with(fonts, model, options, dui_expand::expand_model)
}

fn expand_container_query_fixed_point_with(
    fonts: &mut crate::archive_text::FontSession<'_>,
    model: &sm::SourceModel,
    options: &dui_expand::ExpandOptions,
    expand: fn(
        &sm::SourceModel,
        &dui_expand::ExpandOptions,
    ) -> Result<dui_expand::ExpandedModel, dui_expand::ExpandError>,
) -> Result<ContainerFixedPointExpansion, dui_expand::ExpandError> {
    if !model_has_container_queries(model) {
        return Ok(ContainerFixedPointExpansion {
            expanded: expand(model, options)?,
            converged: true,
            rounds: 1,
            proven_container_inline_sizes: BTreeMap::new(),
            layout_error: None,
        });
    }
    let layout_viewport = options
        .viewport
        .and_then(|viewport| viewport.height.map(|height| (viewport.width, height)));
    let Some((width, height)) = layout_viewport else {
        return Ok(ContainerFixedPointExpansion {
            expanded: expand(model, options)?,
            converged: true,
            rounds: 1,
            proven_container_inline_sizes: BTreeMap::new(),
            layout_error: None,
        });
    };
    let mut proven = BTreeMap::new();
    let mut layout_error = None;
    for round in 1..=CONTAINER_QUERY_FIXED_POINT_MAX_ROUNDS {
        let mut round_options = options.clone();
        round_options.proven_container_inline_sizes = proven.clone();
        let expanded = expand(model, &round_options)?;
        let next = match layout_proven_container_sizes(
            fonts,
            &expanded.model,
            &options.component,
            width,
            height,
            options.root_font_size,
            Some(&expanded.report.built_css_cascade),
        ) {
            Ok(sizes) => sizes,
            Err(error) => {
                layout_error.get_or_insert(error);
                BTreeMap::new()
            }
        };
        if next == proven {
            return Ok(ContainerFixedPointExpansion {
                expanded,
                converged: true,
                rounds: round,
                proven_container_inline_sizes: proven,
                layout_error,
            });
        }
        // A proven container width must be a stable consequence of the structural
        // input proof: inline-size containment keeps the layout of contents from
        // feeding back into it, so a width that changes once proven — or a container
        // that drops out of the proven set — means the proof did not capture a real
        // dependency. Never iterate towards a moving target; fall back instead.
        let unstable = proven
            .iter()
            .any(|(id, width)| next.get(id).is_none_or(|next_width| next_width != width));
        if unstable {
            break;
        }
        proven = next;
    }
    let mut fallback_options = options.clone();
    fallback_options.proven_container_inline_sizes.clear();
    Ok(ContainerFixedPointExpansion {
        expanded: expand(model, &fallback_options)?,
        converged: false,
        rounds: CONTAINER_QUERY_FIXED_POINT_MAX_ROUNDS,
        proven_container_inline_sizes: BTreeMap::new(),
        layout_error,
    })
}

type MeasurementFeedback = (Value, std::collections::BTreeMap<String, (f64, f64, f64)>);

struct MeasurementViewport {
    width: f64,
    height: f64,
    root_font_size: Option<f64>,
    empty_cascade_complete: bool,
}

fn measurement_feedback(
    fonts: &mut crate::archive_text::FontSession<'_>,
    reads: &mut Value,
    model: &sm::SourceModel,
    component: &str,
    viewport: MeasurementViewport,
    cascade_report: Option<&dui_expand::BuiltCssCascadeReport>,
) -> Result<MeasurementFeedback, String> {
    let MeasurementViewport {
        width,
        height,
        root_font_size,
        empty_cascade_complete,
    } = viewport;
    let input = LayoutInput {
        component: component.to_owned(),
        width,
        height,
        root_font_size,
        font_scale: None,
        zoom: None,
        color_scheme: None,
    };
    let mut measurer = crate::archive_text::ArchiveText::new(model, fonts);
    let root = &model
        .components
        .iter()
        .find(|candidate| candidate.id == component)
        .ok_or_else(|| format!("layout-unavailable: missing component {component}"))?
        .root;
    if let Some(texts) = reads["probeTexts"].as_array() {
        // A text mutation can change selector matching through :empty,
        // including inside :has(). Do not extrapolate across that boundary.
        let depends_on_empty = model.built_css_cascade.as_ref().is_some_and(|cascade| {
            cascade
                .rules
                .iter()
                .any(|rule| rule.selector.to_ascii_lowercase().contains(":empty"))
        });
        let probes = reads["reads"][0]["xpath"]
            .as_str()
            .and_then(|path| probe_rectangles(root, path, texts, &input, &mut measurer));
        let mut probes = probes;
        if depends_on_empty && let Some(probes) = probes.as_mut().and_then(Value::as_object_mut) {
            probes.remove("");
        }
        return Ok((json!({"probes":probes}), Default::default()));
    }
    let execution_time = model
        .executed_document
        .as_ref()
        .and_then(|document| document.time.as_ref());
    let evidence = crate::layout_reads::geometry_evidence(root);
    let index = crate::layout_reads::measurement_elements_with_report(
        &evidence,
        model.built_css_cascade.as_ref(),
        cascade_report,
        execution_time,
    );
    let animation_translations =
        index.transform_animation_elements(model.built_css_cascade.as_ref(), None);
    let initial_translations = reads["initialRem"]
        .as_f64()
        .map(|rem| index.transform_animation_elements(model.built_css_cascade.as_ref(), Some(rem)));
    let (tree, facts) = layout_model_with_inline_containment(
        model,
        &input,
        &mut measurer,
        &index.inline_containment,
    )
    .map_err(|error| format!("layout-unavailable: {error}"))?;
    let mut xpaths = std::collections::BTreeMap::new();
    collect_execution_xpaths(root, &mut xpaths);
    mark_absent_read_paths(reads, &xpaths);
    let mut elements = std::collections::BTreeMap::new();
    collect_expanded_elements(root, &mut elements);
    let mut visuals = std::collections::BTreeMap::new();
    collect_visual_rects(
        &tree.root,
        None,
        false,
        &elements,
        &facts,
        &animation_translations,
        width,
        height,
        root_font_size.unwrap_or(16.0),
        &mut visuals,
    );
    let visuals = visuals
        .into_iter()
        .map(|(id, rect)| {
            (
                id,
                rect.map(|rect| crate::layout_reads::VisualRect {
                    x: rect.x,
                    y: rect.y,
                    width: rect.width,
                    height: rect.height,
                    matrix: rect.matrix.map(|matrix| crate::layout_reads::VisualMatrix {
                        a: matrix.a,
                        b: matrix.b,
                        c: matrix.c,
                        d: matrix.d,
                        e: matrix.e,
                        f: matrix.f,
                    }),
                }),
            )
        })
        .collect();
    let (mut boxes, mut unresolved, invariance) =
        crate::layout_reads::measurement_boxes_with_invariance(
            index,
            &tree,
            &facts,
            &visuals,
            measurer.estimated_advances_only(),
            model.built_css_cascade.as_ref(),
            empty_cascade_complete,
            &reads["reads"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(unknown_read_target)
                .collect(),
            |text, node, slack| measurer.proves_wrapped_text(text, node, slack),
        );
    // Compose a second visual matrix only for the exact clock origin.
    // Preserve ordinary boxes for later reads of this same DOM digest.
    if let Some(initial) = initial_translations.filter(|t| t != &animation_translations) {
        let mut sampled = std::collections::BTreeMap::new();
        collect_visual_rects(
            &tree.root,
            None,
            false,
            &elements,
            &facts,
            &initial,
            width,
            height,
            root_font_size.unwrap_or(16.0),
            &mut sampled,
        );
        for (id, rect) in sampled {
            if let Some(rect) = rect
                && let Some(path) = xpaths.get(&id)
                && let Some(entry) = boxes.get_mut(path)
                && entry["visualStatus"] == "unresolved"
                && entry["sizeOnly"] != true
                && [rect.x, rect.y, rect.width, rect.height]
                    .iter()
                    .all(|v| v.is_finite())
            {
                entry["initialVisual"] = json!([rect.x, rect.y, rect.width, rect.height]);
            }
        }
    }
    let mut canvas_sizes = std::collections::BTreeMap::new();
    collect_canvas_laid_out_sizes(&tree.root, &xpaths, &facts, &mut canvas_sizes);
    let size_only = boxes
        .values()
        .filter(|entry| entry["sizeOnly"] == true)
        .count();
    let known = boxes.len() - size_only;
    let unresolved_count = unresolved.len();
    limit_measurement_evidence(&mut unresolved, reads);
    Ok((
        json!({
            "version": 2,
            "viewport": {"width": width, "height": height},
            "boxes": boxes,
            "invariance": invariance,
            "fontAdvances": measurer.report(),
            "unresolved": unresolved,
            "counts": {"known": known, "sizeOnly": size_only, "unresolved": unresolved_count},
        }),
        canvas_sizes,
    ))
}

/// Choose a snapshot, never an answer. An earlier non-finite write can be
/// unrelated to the geometry declaration still blocking the settled layout.
/// Prioritize a direct reference on the same element. The ordinary proof and
/// digest checks below are required even if this scheduling hint matches.
fn rectangle_request(
    reads: &Value,
    boxes: &Value,
    model: &SourceModel,
    component: &str,
) -> Option<Value> {
    let writes = reads.pointer("/nonFiniteDimensions/writes")?.as_array()?;
    let selected = if writes.len() > 1 {
        let root = &model.components.iter().find(|c| c.id == component)?.root;
        let mut elements = std::collections::BTreeMap::new();
        collect_expanded_elements(root, &mut elements);
        let mut dependencies = BTreeSet::new();
        for element in elements.values() {
            let Some(path) = element
                .props
                .get("data-dui-execution-xpath")
                .and_then(literal_string)
            else {
                continue;
            };
            for declaration in &element.style {
                let sm::StyleValue::Unresolved { text, .. } = &declaration.value else {
                    continue;
                };
                if !dui_layout::property_affects_geometry(declaration.property)
                    || !(text.contains("NaN") || text.contains("Infinity"))
                {
                    continue;
                }
                for part in declaration.from.text.split("var(").skip(1) {
                    if let Some((key, _)) = part.split_once([',', ')']) {
                        dependencies.insert((path, key.trim()));
                    }
                }
            }
        }
        writes
            .iter()
            .position(|write| {
                let Some(path) = write["snapshotXpath"].as_str() else {
                    return false;
                };
                write["property"]
                    .as_str()
                    .is_some_and(|name| dependencies.contains(&(path, name)))
            })
            .unwrap_or(0)
    } else {
        0
    };
    let write = writes.get(selected)?;
    let index = usize::try_from(write["precedingNonFiniteRead"].as_u64()?)
        .ok()?
        .checked_sub(1)?;
    let rows = reads["reads"].as_array()?;
    let last = rows.get(index)?;
    let target = unknown_read_target(last)?;
    if boxes.get(target).is_some() || write.get("snapshotXpath").is_none() {
        return None;
    }
    let pair = last["api"] == "getClientRects"
        && index > 0
        && rows[index - 1]["api"] == "getBoundingClientRect"
        && rows[index - 1]["xpath"] == last["xpath"]
        && unknown_read_target(&rows[index - 1]) == Some(target);
    let first = index - usize::from(pair);
    let api = rows[first]["api"].as_str()?;
    if !matches!(api, "getBoundingClientRect" | "getClientRects") {
        return None;
    }
    let mut request = json!({"index": first + 1, "api": api, "xpath": last["xpath"], "pair": pair});
    if selected > 0 {
        request["priorWrites"] = Value::Array(writes[..selected].iter().map(|row| json!({
            "property":row["property"], "afterRead":row["afterRead"], "precedingNonFiniteRead":row["precedingNonFiniteRead"]
        })).collect());
    }
    // Two consecutive distinct rectangles can supply one computed dimension.
    // Each coordinate still needs its own proven box at the identical digest.
    if !pair && api == "getBoundingClientRect" && first > 0 {
        let other = &rows[first - 1];
        if other["api"] == api
            && other["xpath"] != last["xpath"]
            && unknown_read_target(other).is_some_and(|path| boxes.get(path).is_none())
        {
            request["previousXpath"] = other["xpath"].clone();
        }
    }
    if selected > 0 {
        // A later settled box can depend on this replay. Do not use it to
        // replace a missing earlier answer and invalidate the sampled state.
        let prefix = &rows[..first - usize::from(request.get("previousXpath").is_some())];
        request["unknownPrefix"] = Value::Array(
            prefix
                .iter()
                .map(|row| {
                    if unknown_read_target(row).is_some()
                        && matches!(
                            row["api"].as_str(),
                            Some("getBoundingClientRect" | "getClientRects")
                        )
                    {
                        json!({"api":row["api"],"xpath":row["xpath"]})
                    } else {
                        Value::Null
                    }
                })
                .collect(),
        );
    }
    Some(request)
}

// The renderer's fallback is not evidence for a rem translation. Use the
// viewport initial size only when no compiled font-size write can reach html.
fn initial_intersection_rem(
    snapshot: &Value,
    model: &SourceModel,
    options: &dui_expand::ExpandOptions,
) -> Option<f64> {
    if let Some(size) = options.root_font_size {
        return Some(size);
    }
    let root = &snapshot["tree"];
    let attrs = root["attributes"].as_object()?;
    let table = model.built_css_cascade.as_ref()?;
    if root["tag"] != "html"
        || attrs.contains_key("style")
        || !table.unknown_sheets.is_empty()
        || table.keyframes.iter().any(|frame| {
            frame.properties_unknown
                || frame
                    .properties
                    .iter()
                    .any(|p| matches!(p.as_str(), "font-size" | "font" | "all"))
        })
    {
        return None;
    }
    let classes = attrs
        .get("class")
        .and_then(Value::as_str)
        .unwrap_or_default();
    for rule in &table.rules {
        if !rule.declarations.iter().any(|d| {
            matches!(d.css_property.as_str(), "font" | "font-size" | "all")
                || d.longhands
                    .iter()
                    .chain(&d.omitted_longhand_resets)
                    .any(|lh| lh.css_property == "font-size")
        }) {
            continue;
        }
        let ast = &rule.selector_ast;
        if ast.parse_error || ast.relative_combinator.is_some() {
            return None;
        }
        if rule.when.iter().any(|condition| {
            dui_expand::media_query_match(condition, options.viewport, None)
                == dui_expand::MediaQueryMatch::DoesNotMatch
        }) {
            continue;
        }
        // A document root has neither an ancestor nor a preceding sibling.
        if !ast.combinators.is_empty() {
            continue;
        }
        let [compound] = ast.compounds.as_slice() else {
            return None;
        };
        if compound
            .tag
            .as_ref()
            .is_some_and(|tag| !tag.eq_ignore_ascii_case("html"))
            || compound.pseudo_classes.iter().any(|pseudo| pseudo.element)
            || compound.classes.iter().any(|class| {
                !classes
                    .split_ascii_whitespace()
                    .any(|c| c.eq_ignore_ascii_case(class))
            })
        {
            continue;
        }
        return None;
    }
    Some(options.viewport?.initial_font_size)
}

// A live frame cannot attest to a navigation. Only a completed, validated
// execution can authorize a second URL for the next replay. Match the entire
// observed URL (including query and fragment), not just the model route.
struct SnapshotRoutes<'a> {
    request: &'a str,
    source: (&'a str, String),
    destination: Option<(String, &'a str, String)>,
}

impl SnapshotRoutes<'_> {
    fn resolve(&self, snapshot: &Value) -> Option<(&str, &str)> {
        let url = snapshot["settledUrl"].as_str()?;
        if url == self.request {
            return Some((self.source.0, &self.source.1));
        }
        let (observed, component, proof) = self.destination.as_ref()?;
        (url == observed).then_some((*component, proof.as_str()))
    }
}

fn snapshot_feedback(
    snapshot: &Value,
    mut reads: Value,
    context: &ProbeContext,
    model: &SourceModel,
    routes: &SnapshotRoutes<'_>,
    fonts: &mut crate::archive_text::FontSession<'_>,
    options: &dui_expand::ExpandOptions,
) -> Option<Value> {
    let (component, proof_url) = routes.resolve(snapshot)?;
    let mut bound_options;
    let options = if component == options.component {
        options
    } else {
        bound_options = options.clone();
        bound_options.component = component.to_owned();
        &bound_options
    };
    validate_shadow_boundaries(snapshot).ok()?;
    let mut converted = model_with_executed_root(
        model,
        component,
        snapshot,
        Some(&context.project_root),
        proof_url,
        context.static_document,
    )
    .ok()?;
    let width = f64::from(context.width);
    let height = f64::from(context.height);
    bind_executed_styles(&mut converted, snapshot, context);
    let mut expanded = expand_container_query_fixed_point(fonts, &converted, options)
        .ok()?
        .expanded;
    // This snapshot is never published, so its nodes can be annotated in place.
    if !reads["probeTexts"].is_array() {
        crate::expand_image_assets::annotate_intrinsic_dimensions(&mut expanded.model, fonts.path);
    }
    let empty_cascade_complete = converted.built_css_cascade.is_none()
        && snapshot["stylesheets"]
            .as_array()
            .is_some_and(Vec::is_empty)
        && !converted
            .diagnostics
            .iter()
            .any(|diag| diag.code.starts_with("runtime-stylesheet-"));
    if reads["initialIntersection"] == true {
        reads["initialRem"] = json!(initial_intersection_rem(snapshot, &expanded.model, options));
    }
    let (feedback, _) = measurement_feedback(
        fonts,
        &mut reads,
        &expanded.model,
        component,
        MeasurementViewport {
            width,
            height,
            root_font_size: options.root_font_size,
            empty_cascade_complete,
        },
        Some(&expanded.report.built_css_cascade),
    )
    .ok()?;
    Some(feedback)
}

// Only scheduled rectangle paths and verified scroll flows consume this reply. Unrelated
// proven boxes must not exhaust the frame or the cross-round cache.
fn rectangle_reply(mut boxes: Value, paths: &BTreeSet<String>) -> Option<Value> {
    let invariance = boxes.as_object_mut()?.remove("_invariance");
    // Match pageScrollExtent before filtering the reply. A viewport-sized
    // root box can have descendants far below its own bottom edge.
    if paths.contains("/html[1]") {
        let extent = boxes
            .as_object()?
            .values()
            .filter(|b| b["hidden"] != true && b["insideScrollport"] != true)
            .filter_map(|b| Some(b["y"].as_f64()? + b["height"].as_f64()?))
            .filter(|end| end.is_finite())
            .fold(0f64, f64::max);
        // An unresolved root has no rectangle, but proven descendants
        // still define the sweep range for this particular snapshot.
        boxes["/html[1]"]["pageExtent"] = json!(extent);
    }
    // A newly mounted sibling may be measured in this same live document.
    // Keep complete rectangles only if they fit alongside all scheduled
    // geometry. Never discard a scheduled box to fit an optional sibling.
    boxes.as_object_mut()?.retain(|path, entry| {
        paths.contains(path)
            || entry["scrollFlow"] == true
            || (entry["sizeOnly"] != true
                && ["x", "y", "width", "height"]
                    .iter()
                    .all(|key| entry[*key].is_number()))
    });
    let attach_invariance = |boxes: &mut Value, invariance: Option<Value>| {
        let Some(inv) = invariance else {
            return;
        };
        if let Some(map) = boxes.as_object_mut() {
            map.insert("_invariance".to_owned(), inv);
        }
        if serde_json::to_vec(boxes)
            .ok()
            .is_none_or(|bytes| bytes.len() > 262_144)
            && let Some(map) = boxes.as_object_mut()
        {
            map.remove("_invariance");
        }
    };
    if serde_json::to_vec(&boxes).ok()?.len() <= 262_144 {
        attach_invariance(&mut boxes, invariance);
        return Some(boxes);
    }
    // A later read may address another element in this exact snapshot.
    // Before dropping all optional rectangles, omit their separate metric
    // and observer answers. Keep every visibility and transform constraint.
    for (path, entry) in boxes.as_object_mut()? {
        if paths.contains(path) || entry["scrollFlow"] == true {
            continue;
        }
        let fields = entry.as_object_mut()?;
        for key in [
            "resize",
            "clientWidth",
            "clientHeight",
            "clientLeft",
            "clientTop",
            "offsetWidth",
            "offsetHeight",
            "offsetLeft",
            "offsetTop",
            "scrollWidth",
            "scrollHeight",
        ] {
            fields.remove(key);
        }
        // The worker falls back to the corresponding layout coordinate
        // when a visual coordinate is absent. Never discard a difference.
        for (visual, layout) in [
            ("visualX", "x"),
            ("visualY", "y"),
            ("visualWidth", "width"),
            ("visualHeight", "height"),
        ] {
            if fields.get(visual) == fields.get(layout) {
                fields.remove(visual);
            }
        }
    }
    if serde_json::to_vec(&boxes).ok()?.len() <= 262_144 {
        attach_invariance(&mut boxes, invariance);
        return Some(boxes);
    }
    boxes
        .as_object_mut()?
        .retain(|path, entry| paths.contains(path) || entry["scrollFlow"] == true);
    if serde_json::to_vec(&boxes).ok()?.len() > 262_144 {
        // Additional scroll results cannot displace a scheduled rectangle.
        boxes
            .as_object_mut()?
            .retain(|path, _| paths.contains(path));
        if serde_json::to_vec(&boxes).ok()?.len() > 262_144 {
            return None;
        }
    }
    attach_invariance(&mut boxes, invariance);
    Some(boxes)
}

// Sibling geometry is optional. On large documents keep observed targets
// rather than losing the complete delivery to the pipe's reply limit.
fn delivery_reply(mut boxes: Value, targets: &BTreeSet<&str>) -> Option<Value> {
    if serde_json::to_vec(&boxes).ok()?.len() > 262_144 {
        boxes
            .as_object_mut()?
            .retain(|path, _| targets.contains(path.as_str()));
        if serde_json::to_vec(&boxes).ok()?.len() > 262_144 {
            return None;
        }
    }
    Some(boxes)
}

fn snapshot_boxes(
    snapshot: &Value,
    context: &ProbeContext,
    model: &SourceModel,
    routes: &SnapshotRoutes<'_>,
    fonts: &mut crate::archive_text::FontSession<'_>,
    options: &dui_expand::ExpandOptions,
    retry: Option<(&BTreeSet<String>, &mut RectangleTrace)>,
) -> Option<Value> {
    let paths = snapshot["targets"].as_array()?;
    if (paths.is_empty() && snapshot["rectangle"] != true) || paths.len() > 256 {
        return None;
    }
    let mut reads: Vec<_> = paths
        .iter()
        .filter_map(Value::as_str)
        .map(|path| json!({"status":"unknown","xpath":path,"api":"ResizeObserver"}))
        .collect();
    // The dependent path belongs only to this snapshot. Do not attribute
    // uncertainties on earlier or later snapshots to that call.
    let dependent = snapshot.get("rectanglePath").and_then(Value::as_str);
    // Rectangle frames have no ResizeObserver targets. Trace scheduled
    // reads independently without changing the boxes sent to the worker.
    if let Some((sites, _)) = &retry {
        reads.extend(
            sites
                .iter()
                .map(String::as_str)
                .chain(dependent.filter(|path| !sites.contains(*path)))
                .map(|path| json!({"status":"unknown","xpath":path,"api":"getBoundingClientRect"})),
        );
    }
    let mut feedback = snapshot_feedback(
        snapshot,
        json!({"reads":reads,"probeTexts":snapshot.get("probeTexts"), "initialIntersection": snapshot["rectangle"] == true && snapshot["initialIntersection"] == true}),
        context,
        model,
        routes,
        fonts,
        options,
    )?;
    if let Some((sites, trace)) = retry {
        trace.observe(&feedback, sites, dependent);
    }
    if snapshot.get("probeTexts").is_some() {
        return feedback.get_mut("probes").map(Value::take);
    }
    // Callbacks can read the observed element or a sibling synchronously.
    // Return the same proven metrics as ordinary layout, with no style or DOM data.
    let Value::Object(mut boxes) = feedback.get_mut("boxes")?.take() else {
        return None;
    };
    let targets: BTreeSet<_> = paths.iter().filter_map(Value::as_str).collect();
    for (path, entry) in &mut boxes {
        if !targets.contains(path.as_str()) {
            entry.as_object_mut()?.remove("resize");
        }
    }
    let mut boxes = Value::Object(boxes);
    if snapshot["rectangle"] == true {
        if let Some(invariance) = feedback.get_mut("invariance").map(Value::take)
            && !invariance.is_null()
            && let Some(map) = boxes.as_object_mut()
        {
            map.insert("_invariance".to_owned(), invariance);
        }
        Some(boxes)
    } else {
        delivery_reply(boxes, &targets)
    }
}

/// Run normal cascade and layout on one captured document. Return only
/// boxes for requested occurrences, never the snapshot itself.
fn measure_read_time(
    snapshot: &Value,
    request: &Value,
    context: &ProbeContext,
    model: &SourceModel,
    routes: &SnapshotRoutes<'_>,
    fonts: &mut crate::archive_text::FontSession<'_>,
    options: &dui_expand::ExpandOptions,
) -> Option<Value> {
    let path = request["xpath"].as_str()?;
    let reads = json!({"reads":[{"status":"unknown","xpath":path,"api":request["api"]}]});
    let feedback = snapshot_feedback(snapshot, reads, context, model, routes, fonts, options)?;
    let rect = feedback["boxes"].get(path)?;
    if rect["sizeOnly"] == true || rect["hidden"] == true {
        return None;
    }
    let mut result = request.clone();
    result["box"] = rect.clone();
    if let Some(other) = request["previousXpath"].as_str()
        && let Some(previous) = feedback["boxes"].get(other)
        && previous["sizeOnly"] != true
        && previous["hidden"] != true
    {
        result["previousBox"] = previous.clone();
    }
    result["digest"] = snapshot["digest"].clone();
    Some(result)
}

fn feedback_boxes(feedback: &Value) -> Value {
    feedback
        .get("boxes")
        .cloned()
        .unwrap_or_else(|| Value::Object(Map::new()))
}

fn empty_measurement_input(boxes: Option<&Value>) -> bool {
    boxes.is_none_or(|boxes| boxes.as_object().is_some_and(|entries| entries.is_empty()))
}

/// Explain why the last replay did not reach a fixed point. Compare the
/// same bounded records used by the loop without publishing the lookup arrays.
fn replay_limit_evidence(boxes_changed: bool, previous: &Value, current: &Value) -> Value {
    let before = previous.as_array().map(Vec::as_slice).unwrap_or_default();
    let after = current.as_array().map(Vec::as_slice).unwrap_or_default();
    let first = before
        .iter()
        .zip(after)
        .position(|(a, b)| a != b)
        .or_else(|| (before.len() != after.len()).then_some(before.len().min(after.len())));
    json!({
        "boxesChanged": boxes_changed,
        "inputLookupCount": before.len(),
        "outputLookupCount": after.len(),
        "firstChangedLookup": first.map(|index| index + 1),
    })
}

/// Box lookups of one deterministic execution round, in order, with each node's read-time
/// and settled XPath. The next round uses them to answer a read with the same node's
/// settled box even when the DOM at read time had nodes that are gone at settle.
fn measurement_box_lookups(output: &Value) -> Value {
    output
        .get("measurementReads")
        .and_then(|reads| reads.get("lookups"))
        .filter(|lookups| lookups.is_array())
        .cloned()
        .unwrap_or_else(|| Value::Array(Vec::new()))
}

fn measurement_read_evidence(output: &Value) -> Value {
    let mut evidence = output
        .get("measurementReads")
        .cloned()
        .unwrap_or_else(|| json!({"round": 0, "count": 0, "truncated": 0, "reads": []}));
    if let Some(object) = evidence.as_object_mut() {
        object.remove("lookups");
    }
    evidence
}

struct ExecutedExpansionCacheEntry {
    expanded_model: Value,
    expand_report: Value,
    execution_output: Value,
    dependencies: std::collections::BTreeMap<String, String>,
}

#[derive(serde::Serialize)]
struct ExecutedExpansionCacheRef<'a> {
    format: u32,
    key: &'a Value,
    expanded: &'a dui_expand::ExpandedModel,
    execution_output: &'a Value,
    dependencies: &'a std::collections::BTreeMap<String, String>,
}

fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn file_sha256(path: &Path) -> Option<String> {
    let mut file = fs::File::open(path).ok()?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer).ok()?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Some(format!("{:x}", hasher.finalize()))
}

/// Upper bound on the executed-expansion cache directory. Older entries are evicted first.
const EXECUTED_CACHE_MAX_BYTES: u64 = 1024 * 1024 * 1024;

fn executed_cache_path(key_hash: &str) -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    Some(
        PathBuf::from(home)
            .join(".dui")
            .join("cache")
            .join("executed-expansion")
            .join("v1")
            .join(format!("{key_hash}.json")),
    )
}

/// Identity of the running `dui` build. `DUI_VERSION` names the commit, and the executable's
/// size and modification time separate rebuilds of the same commit (for example a dirty tree),
/// so a cached result is never served to a different build.
fn executable_identity() -> Option<Value> {
    let metadata = std::env::current_exe().ok()?.metadata().ok()?;
    let modified = metadata
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?;
    Some(json!({
        "duiVersion": env!("DUI_VERSION"),
        "bytes": metadata.len(),
        "modifiedNanos": modified.as_nanos().to_string(),
    }))
}

/// Keeps the cache directory at or below `max_bytes`, evicting the least recently used entries.
/// `keep` (the entry just written) is never evicted.
fn prune_executed_cache(dir: &Path, keep: &Path, max_bytes: u64) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut files = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|extension| extension.to_str()) != Some("json") {
            continue;
        }
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        let modified = metadata.modified().unwrap_or(std::time::UNIX_EPOCH);
        files.push((modified, path, metadata.len()));
    }
    files.sort_by(|left, right| right.0.cmp(&left.0).then_with(|| left.1.cmp(&right.1)));
    let mut total = 0u64;
    for (_, path, bytes) in files {
        total = total.saturating_add(bytes);
        if total > max_bytes && path != keep {
            let _ = fs::remove_file(&path);
        }
    }
}

fn execution_cache_key(
    context: &ProbeContext,
    requested_url: &str,
    detect_hash_routing: bool,
    model_sha256: Option<&str>,
    inputs: Option<&Value>,
    state: Option<&str>,
    expand_options: &dui_expand::ExpandOptions,
) -> Option<(Value, String)> {
    let artifact_root = context.artifact_root.canonicalize().ok()?;
    let html = file_sha256(&context.html)?;
    let bootstrap = context.bootstrap_js.as_deref().and_then(file_sha256);
    let inputs_hash = inputs.map(|inputs| {
        serde_json::to_vec(inputs)
            .ok()
            .map(|bytes| sha256_hex(&bytes))
    });
    let build = executable_identity()?;
    let key = json!({
        "format": 1,
        "snapshotSha256":context.build.snapshot_hash,
        "requestedUrlSha256": sha256_hex(requested_url.as_bytes()),
        "detectHashRouting": detect_hash_routing,
        "build": build,
        "modelSha256": model_sha256,
        "inputsSha256": inputs_hash,
        "state": state,
        "component": expand_options.component,
        "expandOptionsSha256": sha256_hex(format!("{expand_options:?}").as_bytes()),
        "artifactRoot": artifact_root,
        "htmlSha256": html,
        "bootstrapSha256": bootstrap,
        "module": context.module,
        "baseUrl": context.base_url,
        "width": context.width,
        "height": context.height,
        // Stylesheet bodies are in worker state. Font responses are host-only.
        "remoteInputsSha256": sha256_hex(&serde_json::to_vec(&(&*context.remote_records, &*context.remote_unavailable)).ok()?),
        "archiveNavigation": context.archive_navigation,
        "workerStateSha256": serde_json::to_vec(&context.state).ok().map(|bytes| sha256_hex(&bytes)),
        "timeoutMs": context.timeout.as_millis(),
        "memoryCapBytes": context.memory_cap_bytes,
    });
    let bytes = serde_json::to_vec(&key).ok()?;
    Some((key, sha256_hex(&bytes)))
}

fn dependency_file_path(artifact_root: &Path, value: &str) -> Option<String> {
    let path = PathBuf::from(value);
    let path = if path.is_absolute() && path.exists() {
        path
    } else {
        artifact_root.join(value.trim_start_matches('/'))
    };
    path.canonicalize()
        .ok()
        .map(|path| path.to_string_lossy().into_owned())
}

fn collect_execution_dependency_files(value: &Value, out: &mut std::collections::BTreeSet<String>) {
    match value {
        Value::Object(object) => {
            for (key, child) in object {
                if key == "file"
                    && let Some(path) = child.as_str()
                {
                    out.insert(path.to_owned());
                }
                collect_execution_dependency_files(child, out);
            }
        }
        Value::Array(items) => {
            for child in items {
                collect_execution_dependency_files(child, out);
            }
        }
        _ => {}
    }
}

fn hash_execution_dependencies(
    artifact_root: &Path,
    paths: &std::collections::BTreeSet<String>,
) -> Option<std::collections::BTreeMap<String, String>> {
    let mut out = std::collections::BTreeMap::new();
    for value in paths {
        let path = dependency_file_path(artifact_root, value)?;
        let digest = file_sha256(Path::new(&path))?;
        out.insert(path, digest);
    }
    Some(out)
}

fn dependency_time(path: &str) -> Option<u128> {
    Some(
        fs::metadata(path)
            .ok()?
            .modified()
            .ok()?
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?
            .as_nanos(),
    )
}

// Only a file consumed by this execution can clear the live edit fence.
// This rejects a known-old build. Timestamps cannot prove build provenance.
fn build_after_edit<'a>(edit: u128, mut paths: impl Iterator<Item = &'a String>) -> bool {
    edit == 0
        || paths.any(|path| {
            matches!(
                Path::new(path).extension().and_then(|ext| ext.to_str()),
                Some("js" | "mjs" | "cjs" | "html" | "htm" | "css")
            ) && dependency_time(path).is_some_and(|time| time > edit)
        })
}

fn stable_dependencies(
    before: &std::collections::BTreeMap<String, String>,
    after: &std::collections::BTreeMap<String, String>,
    start_ns: u128,
) -> bool {
    before
        .iter()
        .all(|(path, sha)| after.get(path) == Some(sha))
        && after.keys().all(|path| {
            before.contains_key(path) || dependency_time(path).is_some_and(|time| time < start_ns)
        })
}

struct ExactJsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl ExactJsonParser<'_> {
    fn skip_ws(&mut self) {
        while matches!(self.bytes.get(self.pos), Some(b' ' | b'\n' | b'\r' | b'\t')) {
            self.pos += 1;
        }
    }

    fn consume(&mut self, expected: u8) -> bool {
        if self.bytes.get(self.pos) == Some(&expected) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn expect_bytes(&mut self, expected: &[u8]) -> bool {
        if self.bytes.get(self.pos..self.pos + expected.len()) == Some(expected) {
            self.pos += expected.len();
            true
        } else {
            false
        }
    }

    fn parse_value(&mut self, depth: usize) -> Option<Value> {
        if depth == 0 {
            return None;
        }
        self.skip_ws();
        match self.bytes.get(self.pos)? {
            b'{' => self.parse_object(depth - 1),
            b'[' => self.parse_array(depth - 1),
            b'"' => self.parse_string().map(Value::String),
            b't' => self.expect_bytes(b"true").then_some(Value::Bool(true)),
            b'f' => self.expect_bytes(b"false").then_some(Value::Bool(false)),
            b'n' => self.expect_bytes(b"null").then_some(Value::Null),
            b'-' | b'0'..=b'9' => self.parse_number().map(Value::Number),
            _ => None,
        }
    }

    fn parse_object(&mut self, depth: usize) -> Option<Value> {
        if !self.consume(b'{') {
            return None;
        }
        let mut object = Map::new();
        self.skip_ws();
        if self.consume(b'}') {
            return Some(Value::Object(object));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            if !self.consume(b':') {
                return None;
            }
            let value = self.parse_value(depth)?;
            object.insert(key, value);
            self.skip_ws();
            if self.consume(b'}') {
                return Some(Value::Object(object));
            }
            if !self.consume(b',') {
                return None;
            }
        }
    }

    fn parse_array(&mut self, depth: usize) -> Option<Value> {
        if !self.consume(b'[') {
            return None;
        }
        let mut array = Vec::new();
        self.skip_ws();
        if self.consume(b']') {
            return Some(Value::Array(array));
        }
        loop {
            array.push(self.parse_value(depth)?);
            self.skip_ws();
            if self.consume(b']') {
                return Some(Value::Array(array));
            }
            if !self.consume(b',') {
                return None;
            }
        }
    }

    fn parse_hex4(&mut self) -> Option<u32> {
        let digits = self.bytes.get(self.pos..self.pos + 4)?;
        let mut value = 0_u32;
        for digit in digits {
            value = value * 16
                + match digit {
                    b'0'..=b'9' => u32::from(digit - b'0'),
                    b'a'..=b'f' => u32::from(digit - b'a') + 10,
                    b'A'..=b'F' => u32::from(digit - b'A') + 10,
                    _ => return None,
                };
        }
        self.pos += 4;
        Some(value)
    }

    fn parse_string(&mut self) -> Option<String> {
        if !self.consume(b'"') {
            return None;
        }
        let mut out = String::new();
        let mut segment_start = self.pos;
        while self.pos < self.bytes.len() {
            let byte = self.bytes[self.pos];
            if byte == b'"' {
                if segment_start < self.pos {
                    out.push_str(std::str::from_utf8(&self.bytes[segment_start..self.pos]).ok()?);
                }
                self.pos += 1;
                return Some(out);
            }
            if byte != b'\\' {
                if byte < 0x20 {
                    return None;
                }
                self.pos += 1;
                continue;
            }
            if segment_start < self.pos {
                out.push_str(std::str::from_utf8(&self.bytes[segment_start..self.pos]).ok()?);
            }
            self.pos += 1;
            let escaped = *self.bytes.get(self.pos)?;
            self.pos += 1;
            match escaped {
                b'"' => out.push('"'),
                b'\\' => out.push('\\'),
                b'/' => out.push('/'),
                b'b' => out.push('\u{0008}'),
                b'f' => out.push('\u{000c}'),
                b'n' => out.push('\n'),
                b'r' => out.push('\r'),
                b't' => out.push('\t'),
                b'u' => {
                    let first = self.parse_hex4()?;
                    let scalar = if (0xd800..0xdc00).contains(&first) {
                        if !(self.consume(b'\\') && self.consume(b'u')) {
                            return None;
                        }
                        let second = self.parse_hex4()?;
                        if !(0xdc00..0xe000).contains(&second) {
                            return None;
                        }
                        0x1_0000 + ((first - 0xd800) << 10) + (second - 0xdc00)
                    } else if (0xdc00..0xe000).contains(&first) {
                        return None;
                    } else {
                        first
                    };
                    out.push(char::from_u32(scalar)?);
                }
                _ => return None,
            }
            segment_start = self.pos;
        }
        None
    }

    fn parse_number(&mut self) -> Option<Number> {
        let start = self.pos;
        self.consume(b'-');
        if self.consume(b'0') {
            if matches!(self.bytes.get(self.pos), Some(b'0'..=b'9')) {
                return None;
            }
        } else {
            let digits_start = self.pos;
            while matches!(self.bytes.get(self.pos), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
            if self.pos == digits_start {
                return None;
            }
        }
        let mut floating = false;
        if self.consume(b'.') {
            floating = true;
            let fraction_start = self.pos;
            while matches!(self.bytes.get(self.pos), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
            if self.pos == fraction_start {
                return None;
            }
        }
        if matches!(self.bytes.get(self.pos), Some(b'e' | b'E')) {
            floating = true;
            self.pos += 1;
            if matches!(self.bytes.get(self.pos), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            let exponent_start = self.pos;
            while matches!(self.bytes.get(self.pos), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
            if self.pos == exponent_start {
                return None;
            }
        }
        let text = std::str::from_utf8(self.bytes.get(start..self.pos)?).ok()?;
        if !floating {
            let integer = if text.starts_with('-') {
                text.parse::<i64>().ok().map(Number::from)
            } else {
                text.parse::<u64>().ok().map(Number::from)
            };
            if let Some(number) = integer {
                return Some(number);
            }
        }
        Number::from_f64(text.parse::<f64>().ok()?)
    }
}

fn parse_exact_json_value(bytes: &[u8]) -> Option<Value> {
    let mut parser = ExactJsonParser { bytes, pos: 0 };
    let value = parser.parse_value(256)?;
    parser.skip_ws();
    (parser.pos == bytes.len()).then_some(value)
}

fn read_executed_cache(path: &Path, key: &Value) -> Option<ExecutedExpansionCacheEntry> {
    let bytes = fs::read(path).ok()?;
    let mut cached = parse_exact_json_value(&bytes)?;
    let object = cached.as_object_mut()?;
    if object.get("format").and_then(Value::as_u64) != Some(1) || object.get("key") != Some(key) {
        return None;
    }
    let dependencies = serde_json::from_value(object.remove("dependencies")?).ok()?;
    let execution_output = object.remove("execution_output")?;
    if !execution_output.is_object() {
        return None;
    }
    let mut expanded = object.remove("expanded")?;
    let expanded_object = expanded.as_object_mut()?;
    let expanded_model = expanded_object.remove("model")?;
    let expand_report = expanded_object.remove("report")?;
    if !expanded_model.is_object() || !expand_report.is_object() {
        return None;
    }
    let entry = ExecutedExpansionCacheEntry {
        expanded_model,
        expand_report,
        execution_output,
        dependencies,
    };
    if !build_evidence::current(&entry.dependencies) {
        return None;
    }
    // Mark the entry as recently used so eviction removes colder entries first.
    if let Ok(file) = fs::File::options().write(true).open(path) {
        let _ = file.set_modified(std::time::SystemTime::now());
    }
    Some(entry)
}

fn write_executed_cache(
    path: &Path,
    key: &Value,
    expanded: &dui_expand::ExpandedModel,
    execution_output: &Value,
    dependencies: &std::collections::BTreeMap<String, String>,
) {
    let entry = ExecutedExpansionCacheRef {
        format: 1,
        key,
        expanded,
        execution_output,
        dependencies,
    };
    let Ok(bytes) = serde_json::to_vec(&entry) else {
        return;
    };
    let Some(parent) = path.parent() else {
        return;
    };
    if fs::create_dir_all(parent).is_err() {
        return;
    }
    let temporary = path.with_extension(format!("tmp-{}", std::process::id()));
    if fs::write(&temporary, bytes).is_ok() {
        if fs::rename(&temporary, path).is_ok() {
            prune_executed_cache(parent, path, EXECUTED_CACHE_MAX_BYTES);
        } else {
            let _ = fs::remove_file(&temporary);
        }
    } else {
        let _ = fs::remove_file(&temporary);
    }
}

fn write_execution_report(path: Option<&Path>, report: &Value) -> Result<(), (u8, Value)> {
    let Some(path) = path else {
        return Ok(());
    };
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|error| failure(3, &error.to_string()))?;
    }
    fs::write(
        path,
        serde_json::to_vec_pretty(report).map_err(|error| failure(3, &error.to_string()))?,
    )
    .map_err(|error| failure(3, &error.to_string()))
}

fn write_execution_report_augmented(
    path: Option<&Path>,
    report: &Value,
    observed_redirect: Option<&Value>,
) -> Result<(), (u8, Value)> {
    let Some(observed_redirect) = observed_redirect else {
        return write_execution_report(path, report);
    };
    if report.get("observedRedirect").is_some() {
        return write_execution_report(path, report);
    }
    let mut report = report.clone();
    attach_observed_redirect_report(&mut report, observed_redirect);
    write_execution_report(path, &report)
}

pub struct PrepareModelRequest<'a> {
    pub model_path: &'a Path,
    pub component: &'a str,
    pub inputs: Option<&'a Value>,
    pub state: Option<&'a str>,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub model_sha256: Option<&'a str>,
    pub options: &'a ExecuteOptions,
    pub expand_options: Option<&'a dui_expand::ExpandOptions>,
}

pub fn prepare_model<'a>(
    model: &'a SourceModel,
    request: &PrepareModelRequest<'_>,
) -> Result<ExecutionPreparation<'a>, (u8, Value)> {
    prepare_model_impl(model, request, true, None)
}

fn prepare_model_impl<'a>(
    model: &'a SourceModel,
    request: &PrepareModelRequest<'_>,
    allow_observed_redirect: bool,
    observed_redirect_report: Option<&Value>,
) -> Result<ExecutionPreparation<'a>, (u8, Value)> {
    let PrepareModelRequest {
        model_path,
        component,
        inputs,
        state,
        width,
        height,
        model_sha256,
        options,
        expand_options,
    } = *request;
    if !options.enabled {
        return Ok(ExecutionPreparation {
            dependencies: Default::default(),
            model: Cow::Borrowed(model),
            evidence: None,
            failure: None,
            expanded: None,
            runtime_fonts: Default::default(),
        });
    }
    let fallback = |reason: String| ExecutionPreparation {
        dependencies: Default::default(),
        model: Cow::Borrowed(model),
        evidence: None,
        failure: Some(reason),
        expanded: None,
        runtime_fonts: Default::default(),
    };
    let selected = match selected_state_name(inputs, state).or_else(|| state.map(str::to_owned)) {
        Some(selected) => selected,
        None if inputs.is_some() => {
            return Ok(fallback(
                "execution-input-missing: no selectable sourceInputs state".into(),
            ));
        }
        None => "default".to_owned(),
    };
    if inputs.map_or(selected != "default", |inputs| {
        !inputs["states"][&selected].is_object()
    }) {
        return Ok(fallback(
            "execution-input-missing: invalid or missing selected state".into(),
        ));
    }
    if selected.starts_with("mock:") {
        let executable = inputs
            .and_then(|inputs| inputs.get("states"))
            .and_then(Value::as_object)
            .and_then(|states| states.get(&selected))
            .and_then(|state| state.get("execution"))
            .and_then(Value::as_object)
            .is_some_and(|execution| {
                ["storage", "sessionStorage", "cookies"]
                    .iter()
                    .any(|field| {
                        execution
                            .get(*field)
                            .and_then(Value::as_object)
                            .is_some_and(|values| !values.is_empty())
                    })
            });
        if !executable {
            return Ok(fallback(
                "execution-unavailable: synthetic internal-state mocks use the labelled static fallback".into(),
            ));
        }
    }
    let Some((project, snapshot_path, snapshot_hash, snapshot)) = project_snapshot(model_path)
    else {
        return Ok(fallback(
            "execution-input-missing: snapshot.json does not declare projectRoot".into(),
        ));
    };
    let (_selected, _environment, mut execution) = execution_overlay(inputs, state);
    // An explicit base URL or a state URL already names the document to execute.
    let state_url = execution.get("url").is_some();
    let selected_route = if state_url || (options.base_url.is_some() && options.route.is_none()) {
        route_for_component(model, component)
    } else {
        match selected_route_for_component(model, component, options.route.as_deref()) {
            Ok(route) => route,
            Err(reason) => return Ok(fallback(reason)),
        }
    };
    // A declared redirect source is executed as requested and proven at its target (#915).
    let mut redirect = None;
    if !state_url
        && options.route.is_some()
        && let Some(route) = selected_route.as_deref()
    {
        match redirect_expectation(model, component, route) {
            Ok(found) => redirect = found,
            Err(reason) => return Ok(fallback(reason)),
        }
    }
    let options = &ExecuteOptions {
        route: if state_url {
            None
        } else {
            options.route.as_ref().and(selected_route.clone())
        },
        ..options.clone()
    };
    let archive = model_path.parent().unwrap_or_else(|| Path::new("."));
    let mut route_shell = false;
    let mut archived_document = None;
    let mut archived_path = None;
    let mut server_evidence = None;
    if let Some(route) = selected_route
        && let Some(shells) = execution.get("routeShells").and_then(Value::as_object)
    {
        let Some(entry) = shells.get(&route).and_then(Value::as_object) else {
            return Ok(fallback(format!(
                "execution-input-missing: route {route}: no prerendered HTML evidence was recorded for this route"
            )));
        };
        if let Some(reason) = entry.get("reason").and_then(Value::as_str) {
            if let Some(server) = entry.get("server") {
                server_evidence = Some((route.clone(), server.clone()));
                route_shell = true;
            } else {
                return Ok(fallback(format!("execution-input-missing: {reason}")));
            }
        } else {
            if let Some(digest) = entry.get("documentSha256")
                && options.html.is_none()
            {
                let Some(digest) = digest
                    .as_str()
                    .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
                else {
                    return Ok(fallback(
                        "execution-input-missing: invalid archived document digest".into(),
                    ));
                };
                let file = archive.join(format!("asset-{digest}.bin"));
                if !file
                    .symlink_metadata()
                    .is_ok_and(|m| m.is_file() && m.len() <= 8 * 1024 * 1024)
                    || file_sha256(&file).as_deref() != Some(digest)
                {
                    return Ok(fallback(
                        "execution-input-missing: archived route document missing or changed"
                            .into(),
                    ));
                }
                archived_document = Some(file);
                if execution.get("routingMode").is_none() {
                    archived_path = Some(route.clone());
                }
            }
            let html = entry.get("html").and_then(Value::as_str).map(str::to_owned);
            let root = entry
                .get("artifactRoot")
                .and_then(Value::as_str)
                .map(str::to_owned);
            route_shell = entry.get("routeShell").and_then(Value::as_bool) == Some(true);
            if let Some(html) = html {
                execution.insert("html".into(), json!(html));
            }
            if let Some(root) = root {
                execution.insert("artifactRoot".into(), json!(root));
            }
        }
    }
    let (base_url, mock_route_input) =
        match execution_base_url(options, &execution, model, component) {
            Ok(result) => result,
            Err(reason) => return Ok(fallback(reason)),
        };
    let timeout = Duration::from_millis(options.timeout_ms.unwrap_or(10_000).max(1));
    let memory = options
        .memory_mebibytes
        .unwrap_or(384)
        .clamp(64, 512)
        .saturating_mul(1024 * 1024);
    let mut server_html_tempdir = None;
    let mut server_html = None;
    if let Some((route, server)) = server_evidence.as_ref() {
        match server_document_html(
            &project,
            route,
            server,
            inputs,
            state,
            ServerDocumentBudget {
                timeout,
                memory_cap_bytes: memory,
                cancellation: options.cancellation.clone(),
            },
        ) {
            Ok((directory, html, _server_output)) => {
                server_html_tempdir = Some(directory);
                server_html = Some(html);
            }
            Err(reason) => return Ok(fallback(reason)),
        }
    }
    // An HTML map inside a repository names its own app root. Automatic discovery
    // must not pick a different workspace member's shell or scripts.
    let app_root = project_app_root_near_model(model_path, &project);
    let dialog_binding = dialog::binding(model, component);
    let automatic_document = (static_document_component(model, component)
        || dialog_binding.is_some())
        && options.html.is_none()
        && options.artifact_root.is_none()
        && !execution.contains_key("html")
        && !execution.contains_key("artifactRoot")
        && server_html.is_none();
    let discovery_root = if automatic_document {
        let Some(root) = app_root.as_ref() else {
            return Ok(fallback("execution-input-missing: mapped app directory is unavailable or outside the project".into()));
        };
        root
    } else {
        &project
    };
    let mut shell_discovery: Option<crate::declared_shell::ResolvedDeclaredShell> = None;
    let has_archived_document = archived_document.is_some();
    let (artifact, html) = if let Some(html) = server_html.or(archived_document) {
        let Some(artifact) = discover_artifact_root(
            &project,
            archive,
            &execution,
            options.artifact_root.as_deref(),
        ) else {
            return Ok(fallback(
                "execution-input-missing: no built client artifact root was found".into(),
            ));
        };
        (artifact, html)
    } else if options.html.is_none() && execution.get("html").is_none() {
        match crate::declared_shell::discover_declared_shell(
            discovery_root,
            options.artifact_root.as_deref(),
        ) {
            Ok(Some(resolved)) => {
                let pair = (resolved.artifact_root.clone(), resolved.html.clone());
                shell_discovery = Some(resolved);
                pair
            }
            Err(reason) => return Ok(fallback(reason)),
            Ok(None) => {
                let Some(artifact) = discover_artifact_root(
                    discovery_root,
                    archive,
                    &execution,
                    options.artifact_root.as_deref(),
                ) else {
                    return Ok(fallback(
                        "execution-input-missing: no built client artifact root was found".into(),
                    ));
                };
                let Some(html) = discover_html(
                    discovery_root,
                    archive,
                    &artifact,
                    &execution,
                    options.html.as_deref(),
                    &base_url,
                ) else {
                    return Ok(fallback(
                        "execution-input-missing: no HTML shell was found in the client build output; server build output was not inspected because execution is client-only".into(),
                    ));
                };
                (artifact, html)
            }
        }
    } else {
        let Some(artifact) = discover_artifact_root(
            &project,
            archive,
            &execution,
            options.artifact_root.as_deref(),
        ) else {
            return Ok(fallback(
                "execution-input-missing: no built client artifact root was found".into(),
            ));
        };
        let Some(html) = discover_html(
            &project,
            archive,
            &artifact,
            &execution,
            options.html.as_deref(),
            &base_url,
        ) else {
            return Ok(fallback(
                "execution-input-missing: no HTML shell was found in the client build output; server build output was not inspected because execution is client-only".into(),
            ));
        };
        (artifact, html)
    };
    let shell_classic_scripts =
        execution.get("classicScripts").and_then(Value::as_str) == Some("document-order");
    let explicit_client_entry = options.module.is_some()
        || execution.get("module").is_some()
        || options.bootstrap_js.is_some()
        || execution.get("bootstrapJs").is_some()
        || execution.get("bootData").is_some()
        || shell_classic_scripts;
    let prefix = options.asset_prefix.as_deref();
    if let Some(prefix) = prefix {
        if options.module.is_some() || execution.get("module").is_some() {
            return Ok(fallback(
                "execution-input-missing: an asset prefix requires document-owned scripts".into(),
            ));
        }
        // A second physical tree under the public path would give the same URL two owners.
        let nested = artifact.join(prefix.trim_matches('/'));
        if !valid_asset_prefix(prefix)
            || !matches!(fs::symlink_metadata(nested), Err(err) if err.kind() == std::io::ErrorKind::NotFound)
        {
            return Ok(fallback(
                "execution-input-missing: ambiguous or invalid artifact asset prefix".into(),
            ));
        }
    }
    // Resolve relative script URLs against the deployed document, before
    // classifying them. The lookup above still uses the archive route.
    let mut mapped_document = if !explicit_client_entry
        && !has_archived_document
        && !route_shell
        && redirect.is_none()
        && execution.get("routingMode").is_none()
    {
        mapped_document_binding(
            model,
            component,
            app_root.as_deref(),
            &artifact,
            &html,
            &base_url,
            options.site_prefix,
        )
    } else {
        None
    };
    let base_url = if options.site_prefix {
        let (Some(binding), Some(prefix), Ok(mut public)) =
            (mapped_document.as_mut(), prefix, url::Url::parse(&base_url))
        else {
            return Ok(fallback(
                "execution-input-missing: a site prefix requires a unique literal mapped document"
                    .into(),
            ));
        };
        let deployed = format!("{prefix}{}", public.path().trim_start_matches('/'));
        binding["route"] = json!(public.path());
        binding["path"] = json!(deployed);
        public.set_path(&deployed);
        public.to_string()
    } else {
        base_url
    };
    let classification = classify_static_document(
        model,
        component,
        &project,
        ArtifactAssets {
            root: &artifact,
            prefix,
        },
        &html,
        &base_url,
        explicit_client_entry,
    );
    if let DocumentClassification::UnsupportedStaticDocument(reason, blockers) = &classification
        && !shell_classic_scripts
    {
        let mut result = fallback(format!("execution-input-missing: {reason}"));
        if let Some(primary) = blockers.first {
            result.evidence = Some(json!({
                "primaryScriptBlocker": primary,
                "scriptBlockers": blockers.all,
            }));
        }
        return Ok(result);
    }
    let static_document = matches!(
        &classification,
        DocumentClassification::StaticDocument { .. }
    );
    let static_document_module_scripts = matches!(
        &classification,
        DocumentClassification::StaticDocument {
            module_scripts: 1..,
            ..
        }
    );
    if static_document && !options.site_prefix {
        mapped_document = None;
    }
    if options.site_prefix
        && !static_document
        && mapped_document
            .as_ref()
            .is_some_and(|binding| binding["route"].as_str().is_some_and(|r| r.ends_with('/')))
    {
        return Ok(fallback(
            "execution-input-missing: directory mount requires a static document".into(),
        ));
    }
    let module = if static_document {
        None
    } else {
        let module = options
            .module
            .clone()
            .or_else(|| {
                execution
                    .get("module")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            })
            .or_else(|| {
                // A verified route document already identifies its scripts. Other
                // pages may share this artifact directory and its manifest.
                if has_archived_document || prefix.is_some() || mapped_document.is_some() {
                    None
                } else {
                    module_from_client_manifest(&artifact).or_else(|| discover_module(&artifact))
                }
            });
        if let Some(module) = module {
            if !module_inside_artifact(&artifact, &module) {
                return Ok(fallback(
                    "execution-input-missing: the built client entry is outside the client artifact root"
                        .into(),
                ));
            }
            Some(module)
        } else if html_has_module_scripts(&html) || shell_classic_scripts || route_shell {
            None
        } else {
            return Ok(fallback(
                "execution-input-missing: no built client entry was proven by the HTML shell, client manifest, or an unambiguous artifact".into(),
            ));
        }
    };
    let (_state_name, mut worker_state) = worker_state(inputs, state);
    // This sandbox setting is an explicit CLI selection, never a boot-data field.
    if let Some(fields) = worker_state.as_object_mut() {
        fields.remove("_duiDialog");
        if let Some(binding) = dialog_binding {
            if !static_document {
                return Ok(fallback(
                    "execution-input-missing: dialog requires its mapped document".into(),
                ));
            }
            fields.insert("_duiDialog".into(), binding);
        }
        fields.remove("_duiRecordedScripts");
        fields.remove("_duiDeferredScripts");
        if let DocumentClassification::StaticDocument {
            recorded_scripts,
            deferred_scripts,
            ..
        } = &classification
        {
            if *recorded_scripts > 0 {
                fields.insert("_duiRecordedScripts".into(), json!(recorded_scripts));
            }
            if *deferred_scripts > 0 {
                fields.insert("_duiDeferredScripts".into(), json!(deferred_scripts));
            }
        }
        fields.remove("_duiMappedDocument");
        if let Some(binding) = mapped_document {
            fields.insert("_duiMappedDocument".into(), binding);
        }
        fields.remove("_duiAssetPrefix");
        if let Some(value) = prefix {
            fields.insert("_duiAssetPrefix".into(), json!(value));
        }
    }
    if let Some(path) = archived_path {
        worker_state["archivedRoute"] = json!(path);
    }
    if options.virtual_clock {
        worker_state["virtualClock"] = Value::Bool(true);
    }
    worker_state["canvasFrame"] = Value::Bool(true);
    // Use the same media facts for executed branches and the CSS cascade.
    // The complete worker state is already part of the execution cache key.
    let media = expand_options
        .and_then(|options| options.viewport)
        .map_or(options.media, |viewport| viewport.media);
    let preference = media.prefers_color_scheme.unwrap_or(sm::ColorScheme::Light);
    worker_state["media"] = json!({
        "prefers-color-scheme": preference,
        "hover": media.hover,
        "pointer": media.pointer,
        "prefers-reduced-motion": media.prefers_reduced_motion,
        "prefers-contrast": media.prefers_contrast,
        "forced-colors": media.forced_colors,
    });
    match options.execute_time {
        ExecuteTimeSelection::Combined => {}
        ExecuteTimeSelection::Settle => {
            worker_state["executionTime"] = json!({"selection":"settle"});
        }
        ExecuteTimeSelection::TimeMs(time_ms) => {
            worker_state["executionTime"] = json!({"selection":"time","timeMs":time_ms});
        }
    }
    let input_provenance =
        state_input_provenance(mock_route_input, inputs, state, &execution, &worker_state);
    // Remote stylesheets the initial document loads are read here, in the shell, before the
    // confined executor runs (#935). Their bodies are executor input, so they are part of
    // the worker state and therefore of the executed-expansion cache key.
    let remote = if prefix.is_some() {
        crate::remote_resources::RemoteDocumentResources::default()
    } else {
        crate::remote_resources::read_document_resources(&html, &artifact, &base_url)
    };
    if !remote.worker.is_empty()
        && let Some(environment) = worker_state
            .get_mut("environment")
            .and_then(Value::as_object_mut)
    {
        environment.insert(
            "remoteResources".into(),
            Value::Object(remote.worker.clone()),
        );
    }
    if let Some(language) = options.language.as_deref()
        && let Some(environment) = worker_state
            .get_mut("environment")
            .and_then(Value::as_object_mut)
    {
        environment.insert("language".into(), Value::String(language.to_owned()));
    }
    let Some(build) = build_evidence::Evidence::new(
        &snapshot_path,
        snapshot_hash,
        snapshot.get("buildProof"),
        model,
        &project,
        &artifact,
        inputs,
    ) else {
        return Ok(fallback(
            "execution-input-missing: build proof does not match model, inputs or artifacts".into(),
        ));
    };
    let context = ProbeContext {
        archive_navigation: options.archive_navigation && state.is_none(),
        session_evidence: None,
        default_state: inputs
            .and_then(|i| i["defaultState"].as_str())
            .unwrap_or("default")
            == selected,
        build,
        artifact_root: artifact,
        html,
        module,
        project_root: project.clone(),
        app_root: app_root.unwrap_or_else(|| project.clone()),
        base_url: base_url.clone(),
        width: width.unwrap_or(1440.0).round().max(1.0) as u32,
        height: height.unwrap_or(920.0).round().max(1.0) as u32,
        state: worker_state,
        bootstrap_js: options.bootstrap_js.clone().or_else(|| {
            execution
                .get("bootstrapJs")
                .and_then(Value::as_str)
                .map(|path| path_in_project(&project, path))
        }),
        static_document,
        static_document_module_scripts,
        route_shell,
        shell_classic_scripts: execution.get("classicScripts").and_then(Value::as_str)
            == Some("document-order"),
        timeout,
        memory_cap_bytes: memory,
        cancellation: options.cancellation.clone(),
        server_html_tempdir: server_html_tempdir.map(Arc::new),
        remote_records: remote.records.clone().into(),
        initial_remote_records: remote.records.into(),
        font_inputs: remote.font_inputs.into(),
        remote_unavailable: remote.unavailable.into(),
        redirect: redirect.clone(),
    };
    // An explicit base URL or a declared routing mode is the caller's choice; only an
    // undeclared route may switch to hash routing after the executor observes it.
    let detect_hash_routing = !context.static_document
        && !options.site_prefix
        && options.base_url.is_none()
        && execution.get("routingMode").is_none()
        && !context.base_url.contains("#/");
    let start_ns = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |time| time.as_nanos());
    let stale_build =
        || fallback("execution-input-missing: built artifacts predate the live source edit".into());
    let mut executed_cache = expand_options
        .and_then(|expand_options| {
            execution_cache_key(
                &context,
                &context.base_url,
                detect_hash_routing,
                model_sha256,
                inputs,
                state,
                expand_options,
            )
        })
        .and_then(|(key, key_hash)| executed_cache_path(&key_hash).map(|path| (key, path)));
    if let Some((key, path)) = executed_cache.as_ref()
        && let Some(entry) = read_executed_cache(path, key)
    {
        if !build_after_edit(options.source_edit_ns, entry.dependencies.keys()) {
            return Ok(stale_build());
        }
        if !build_evidence::current(&context.build.pinned) {
            return Ok(stale_build());
        }
        let mut dependencies = entry.dependencies;
        dependencies.extend(context.build.pinned.clone());
        write_execution_report_augmented(
            options.report_path.as_deref(),
            &entry.execution_output,
            observed_redirect_report,
        )?;
        return Ok(ExecutionPreparation {
            dependencies,
            model: Cow::Borrowed(model),
            evidence: entry.execution_output.get("metrics").cloned(),
            failure: None,
            expanded: Some(PreparedExpansion::Cached {
                model: entry.expanded_model,
                report: entry.expand_report,
            }),
            runtime_fonts: runtime_fonts::blobs(&entry.execution_output),
        });
    }
    let mut execution_dependencies = std::collections::BTreeSet::new();
    if let Some(module) = context.module.as_ref() {
        execution_dependencies.insert(module.clone());
    }
    if let Some((modules, _)) = module_script_evidence_from_html(&context.html) {
        execution_dependencies.extend(modules);
    }
    execution_dependencies.insert(context.html.to_string_lossy().into_owned());
    if let Some(bootstrap) = context.bootstrap_js.as_ref() {
        execution_dependencies.insert(bootstrap.to_string_lossy().into_owned());
    }
    let before = hash_execution_dependencies(&context.artifact_root, &execution_dependencies);
    let mut bootstrap_sites = BTreeSet::new();
    let mut bootstrap_sizes = Vec::new();
    let layout_options = |options: &dui_expand::ExpandOptions, active: &ProbeContext| {
        let mut options = options.clone();
        options.settled_execution = true;
        if let Some(viewport) = &mut options.viewport {
            viewport.media.screen_size = Some((active.width, active.height));
            viewport.media.prefers_color_scheme = Some(preference);
        }
        options
    };
    let (active_context, mut execution_output, mut executed_model) =
        match execute_context_with_runtime_resources(
            &context,
            model,
            component,
            inputs,
            input_provenance,
            detect_hash_routing,
            |failure| {
                let options = layout_options(expand_options?, &context);
                let mut fonts = crate::archive_text::FontSession::executing(model_path);
                if let Some(output) = failure.output.as_ref() {
                    fonts.set_runtime_fonts(runtime_fonts::blobs(output));
                }
                let (output, converted, sites) = retry_document_rectangles(
                    &context,
                    model,
                    component,
                    input_provenance,
                    &options,
                    &mut fonts,
                    failure.output.as_mut()?,
                )?;
                bootstrap_sizes = live_size_reads(&output)?;
                bootstrap_sites = sites;
                Some((output, converted))
            },
        ) {
            Ok(success) => success,
            Err(mut probe_failure) => {
                if allow_observed_redirect
                    && context.default_state
                    && context.redirect.is_none()
                    && !state_url
                    && probe_failure
                        .reason
                        .starts_with("execution-route-mismatch:")
                    && let Some(requested_route) = route_from_url(&context.base_url)
                {
                    match prove_observed_redirect(
                        &context,
                        model,
                        component,
                        &requested_route,
                        inputs,
                        &selected,
                        options.language.as_deref(),
                        probe_failure.output.as_ref(),
                        Some(&probe_failure.reason),
                    ) {
                        ObservedRedirectDecision::Proven(proof) => {
                            let proof = *proof;
                            let mut nested_options = options.clone();
                            if nested_options.route.is_none() {
                                nested_options.route = Some(requested_route.clone());
                            }
                            let mut nested_expand_options = expand_options.cloned();
                            if let Some(nested) = nested_expand_options.as_mut() {
                                nested.component = proof.target_component.clone();
                            }
                            let nested_model_sha256 = if model_sha256.is_some() {
                                serde_json::to_vec(&proof.model)
                                    .ok()
                                    .map(|bytes| format!("{:x}", Sha256::digest(bytes.as_slice())))
                            } else {
                                None
                            };
                            let nested = prepare_model_impl(
                                &proof.model,
                                &PrepareModelRequest {
                                    model_path,
                                    component: &proof.target_component,
                                    inputs,
                                    state,
                                    width,
                                    height,
                                    model_sha256: nested_model_sha256.as_deref(),
                                    options: &nested_options,
                                    expand_options: nested_expand_options.as_ref(),
                                },
                                false,
                                Some(&proof.report),
                            )?;
                            return Ok(reown_preparation(nested));
                        }
                        ObservedRedirectDecision::Rejected(report) => {
                            if let Some(output) = probe_failure.output.as_mut() {
                                attach_observed_redirect_report(output, &report);
                            }
                            let mut evidence =
                                probe_failure.evidence.take().unwrap_or_else(|| json!({}));
                            if let Some(object) = evidence.as_object_mut() {
                                object.insert("observedRedirect".into(), report);
                            } else {
                                evidence = json!({
                                    "execution": evidence,
                                    "observedRedirect": report,
                                });
                            }
                            probe_failure.evidence = Some(evidence);
                        }
                    }
                }
                if let Some(output) = probe_failure.output.as_ref() {
                    write_execution_report_augmented(
                        options.report_path.as_deref(),
                        output,
                        observed_redirect_report,
                    )?;
                }
                return Ok(ExecutionPreparation {
                    dependencies: Default::default(),
                    model: Cow::Borrowed(model),
                    evidence: probe_failure.evidence,
                    failure: Some(probe_failure.reason),
                    expanded: None,
                    runtime_fonts: Default::default(),
                });
            }
        };
    let changed_build = || {
        fallback("execution-input-missing: runtime file bytes changed or were absent from the build proof".into())
    };
    // Runtime resource input is discovered only by executing once. The cache key used before
    // that execution cannot contain it, so the authoritative key is the final context's key.
    // A hit here still has the exact responses in `workerStateSha256`; a miss is written below.
    executed_cache = expand_options
        .and_then(|expand_options| {
            execution_cache_key(
                &active_context,
                &context.base_url,
                detect_hash_routing,
                model_sha256,
                inputs,
                state,
                expand_options,
            )
        })
        .and_then(|(key, key_hash)| executed_cache_path(&key_hash).map(|path| (key, path)));
    if let Some((key, path)) = executed_cache.as_ref()
        && let Some(entry) = read_executed_cache(path, key)
    {
        if !build_after_edit(options.source_edit_ns, entry.dependencies.keys()) {
            return Ok(stale_build());
        }
        // A hit after resource discovery must also agree with the bytes
        // consumed in the just-completed discovery probes.
        let Some((observed, _)) = context.build.verified() else {
            return Ok(changed_build());
        };
        if !observed
            .iter()
            .all(|(path, sha)| entry.dependencies.get(path) == Some(sha))
        {
            return Ok(changed_build());
        }
        let mut dependencies = entry.dependencies;
        dependencies.extend(context.build.pinned.clone());
        write_execution_report_augmented(
            options.report_path.as_deref(),
            &entry.execution_output,
            observed_redirect_report,
        )?;
        return Ok(ExecutionPreparation {
            dependencies,
            model: Cow::Borrowed(model),
            evidence: entry.execution_output.get("metrics").cloned(),
            failure: None,
            expanded: Some(PreparedExpansion::Cached {
                model: entry.expanded_model,
                report: entry.expand_report,
            }),
            runtime_fonts: runtime_fonts::blobs(&entry.execution_output),
        });
    }
    collect_execution_dependency_files(&execution_output, &mut execution_dependencies);

    let runtime_resource_rounds = execution_output
        .pointer("/metrics/runtimeResourceRounds")
        .cloned();
    let mut final_expanded = None;
    if let Some(expand_options) = expand_options {
        let feedback_directory =
            tempfile::tempdir().map_err(|error| failure(3, &error.to_string()))?;
        let feedback_path = feedback_directory.path().join("measurements.json");
        let layout_width = expand_options
            .viewport
            .map(|viewport| viewport.width)
            .unwrap_or_else(|| width.unwrap_or(1440.0));
        let layout_height = expand_options
            .viewport
            .and_then(|viewport| viewport.height)
            .unwrap_or_else(|| height.unwrap_or(920.0));
        let execution_expand_options = layout_options(expand_options, &active_context);
        let mut read_time: Option<Value> = None;
        let mut rectangle_cache = std::collections::BTreeMap::<_, Option<Value>>::new();
        let mut compact_retry = false;
        let mut compact_documents = true;
        // A fresh worker still verifies element and registration identity. Reuse
        // only the pure layout result of an identical request (including targets)
        // in this expansion, under the same model, viewport and font session.
        let mut last_delivery: Option<([u8; 32], Value)> = None;
        let mut probe_texts = BTreeSet::new();
        let mut probe_paths = BTreeSet::new();
        let mut rectangle_paths = bootstrap_sites.clone();
        let mut moved_metrics: BTreeSet<String> = bootstrap_sizes
            .iter()
            .map(|(path, _)| path.clone())
            .collect();
        rectangle_paths.extend(moved_metrics.iter().cloned());
        let mut moved_intersections = BTreeSet::new();
        let mut input_boxes: Option<Value> = None;
        let mut input_lookups = Value::Array(Vec::new());
        let mut input_round = 0u32;
        let mut fonts = crate::archive_text::FontSession::executing(model_path);
        fonts.set_runtime_fonts(runtime_fonts::blobs(&execution_output));
        let mut rounds = Vec::new();
        let mut converged = false;
        let mut limit_evidence = None;
        let mut stop_reason = None;
        let mut final_canvas_sizes = std::collections::BTreeMap::new();
        for round in 1..=LAYOUT_BRIDGE_MAX_ROUNDS {
            let routes = SnapshotRoutes {
                request: &active_context.base_url,
                source: (component, active_context.proof_url()),
                destination: archive_navigation_target(
                    model,
                    component,
                    &active_context,
                    &execution_output,
                )
                .and_then(|(screen, proof)| {
                    Some((
                        execution_output["settledUrl"].as_str()?.to_owned(),
                        screen.component.as_str(),
                        proof,
                    ))
                }),
            };
            let snapshot = execution_output
                .as_object_mut()
                .and_then(|obj| obj.remove("readTimeSnapshot"));
            let executor_cpu_ms = execution_output
                .pointer("/metrics/cpuMs")
                .cloned()
                .unwrap_or(Value::Null);
            let mut reads = measurement_read_evidence(&execution_output);
            let read_count = reads
                .get("count")
                .and_then(Value::as_u64)
                .unwrap_or_default();
            // A pending callback cannot have changed the attributes used to
            // calculate its own first entry. Measure this snapshot, then expand
            // only the final round with the public observer uncertainty guard.
            let pending_observer =
                reads["reads"].as_array().into_iter().flatten().any(|read| {
                    read["api"] == "IntersectionObserver" && read["status"] == "unknown"
                });
            let expand = if pending_observer {
                dui_expand::expand_for_layout_feedback
            } else {
                dui_expand::expand_model
            };
            let container_fixed_point = match expand_container_query_fixed_point_with(
                &mut fonts,
                &executed_model,
                &execution_expand_options,
                expand,
            ) {
                Ok(fixed_point) => fixed_point,
                Err(error) => {
                    rounds.push(json!({
                        "round": round,
                        "measurementInputRound": input_round,
                        "executorCpuMs": executor_cpu_ms.clone(),
                        "measurementReads": reads,
                        "layoutError": format!("expansion-unavailable: {error}"),
                    }));
                    stop_reason = Some(format!("expansion-unavailable: {error}"));
                    break;
                }
            };
            let mut expanded = container_fixed_point.expanded;
            // Only component props can change during image measurement. Keep
            // the public tree separate without copying the CSS or other metadata.
            // Pending observers always re-expand before publishing.
            let original = (!pending_observer).then(|| expanded.model.components.clone());
            crate::expand_image_assets::annotate_intrinsic_dimensions(
                &mut expanded.model,
                model_path,
            );
            let feedback_model = &expanded.model;
            let publish = |mut expanded: dui_expand::ExpandedModel| {
                if let Some(components) = original {
                    expanded.model.components = components;
                    Ok(expanded)
                } else {
                    drop(expanded);
                    let mut publish_fonts = crate::archive_text::FontSession::executing(model_path);
                    expand_container_query_fixed_point(
                        &mut publish_fonts,
                        &executed_model,
                        &execution_expand_options,
                    )
                    .map(|fixed_point| fixed_point.expanded)
                    .map_err(|error| failure(3, &error.to_string()))
                }
            };
            let (feedback, canvas_sizes) = match measurement_feedback(
                &mut fonts,
                &mut reads,
                feedback_model,
                component,
                MeasurementViewport {
                    width: layout_width,
                    height: layout_height,
                    root_font_size: expand_options.root_font_size,
                    empty_cascade_complete: false,
                },
                Some(&expanded.report.built_css_cascade),
            ) {
                Ok(feedback) => feedback,
                Err(error) => {
                    rounds.push(json!({
                        "round": round,
                        "measurementInputRound": input_round,
                        "executorCpuMs": executor_cpu_ms.clone(),
                        "measurementReads": reads,
                        "layoutError": error,
                    }));
                    stop_reason = Some(error);
                    final_expanded = Some(publish(expanded)?);
                    break;
                }
            };
            final_canvas_sizes = canvas_sizes;
            let boxes = feedback_boxes(&feedback);
            let lookups = measurement_box_lookups(&execution_output);
            // Root scroll reads need a current document even when the root
            // stays at the same path. The sample can fill before the first read.
            let viewport_reads = &reads["viewportScrollReads"];
            let schedule_viewport = execution_output["settled"] == true
                && [
                    ("width", "viewportScrollWidth"),
                    ("height", "viewportScrollHeight"),
                ]
                .iter()
                .any(|&(axis, field)| {
                    viewport_reads[axis].as_u64().is_some_and(|n| n > 0)
                        && boxes["/html[1]"][field].is_number()
                })
                && rectangle_paths.insert("/html[1]".to_owned());
            // Schedule missing geometry only for actual rectangle reads whose
            // targets moved or vanished. A settled sibling is never evidence.
            if round == 1 && execution_output["settled"] == true {
                for read in reads["reads"].as_array().into_iter().flatten() {
                    if matches!(
                        read["api"].as_str(),
                        Some("getBoundingClientRect" | "getClientRects")
                    ) && read["status"] == "unknown"
                        && let Some(path) = read["xpath"].as_str()
                        && let Some(settled) = read.get("settledXpath")
                        && settled != path
                        && settled.as_str().is_none_or(|p| boxes.get(p).is_none())
                    {
                        rectangle_paths.insert(path.to_owned());
                    }
                }
            }
            // Width-only evidence cannot answer rectangle reads. Keep such paths
            // in the live reply without scheduling unrelated rectangle captures.
            let mut width_paths = BTreeSet::new();
            let mut width_reads = 0;
            for read in reads["reads"].as_array().into_iter().flatten() {
                if width_paths.len() + rectangle_paths.len() >= 256 {
                    break;
                }
                if read["api"] == "clientWidth"
                    && read["status"] == "unknown"
                    && let Some(path) = read["xpath"].as_str()
                    && path.len() <= 512
                    && boxes[path]["sizeOnly"] == true
                    && boxes[path]["clientWidth"].is_number()
                {
                    width_paths.insert(path.to_owned());
                    width_reads += 1;
                }
            }
            // Live DOM mutations can exceed the ordinary six frames. Only
            // compact documents qualify for the existing bounded retry.
            compact_retry |= width_reads > 6;
            let scheduled_before = moved_metrics.len() + moved_intersections.len();
            if execution_output["settled"] == true && round < LAYOUT_BRIDGE_MAX_ROUNDS {
                schedule_moved_metrics(&mut moved_metrics, &reads, &boxes);
                rectangle_paths.extend(moved_metrics.iter().cloned());
                schedule_moved_intersections(&mut moved_intersections, &lookups, &boxes);
                schedule_lost_intersections(&mut moved_intersections, &reads, &boxes);
                if !moved_intersections.is_empty() {
                    rectangle_paths.insert("/html[1]".to_owned());
                    rectangle_paths.extend(moved_intersections.iter().cloned());
                }
            }
            let previous_counts = (probe_paths.len(), probe_texts.len());
            if let Some(samples) = execution_output
                .as_object_mut()
                .and_then(|o| o.remove("textProbes"))
            {
                for (name, set) in [("texts", &mut probe_texts), ("paths", &mut probe_paths)] {
                    for value in samples[name]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                    {
                        if set.len() >= 256 {
                            break;
                        }
                        set.insert(value.to_owned());
                    }
                }
            }
            let mut new_feedback = schedule_viewport
                || (round == 1 && !rectangle_paths.is_empty())
                || scheduled_before != moved_metrics.len() + moved_intersections.len()
                || (probe_paths.len(), probe_texts.len()) != previous_counts;
            if round == 1 && execution_output["settled"] == true {
                read_time = rectangle_request(&reads, &boxes, feedback_model, component);
                new_feedback |= read_time.is_some();
            } else if let Some(request) = read_time.as_ref().filter(|r| r.get("box").is_none()) {
                read_time = snapshot.as_ref().and_then(|doc| {
                    let current = rectangle_request(&reads, &boxes, feedback_model, component)?;
                    if &current != request {
                        return None;
                    }
                    measure_read_time(
                        doc,
                        request,
                        &active_context,
                        model,
                        &routes,
                        &mut fonts,
                        &execution_expand_options,
                    )
                });
                new_feedback |= read_time.is_some();
            }
            let fixed_point = !new_feedback
                && (read_count == 0
                    || (input_boxes.as_ref() == Some(&boxes) && input_lookups == lookups)
                    || (input_boxes.is_none() && empty_measurement_input(Some(&boxes))));
            // A non-finite write can invalidate every later measurement.
            // It schedules more work only. Answers still require live layout.
            compact_retry |= repeated_transient_sizes(&reads, &moved_metrics)
                || reads
                    .pointer("/nonFiniteDimensions/writes")
                    .and_then(Value::as_array)
                    .is_some_and(|writes| {
                        writes
                            .iter()
                            .any(|w| w["precedingNonFiniteRead"].as_u64().is_some_and(|i| i > 0))
                    });
            rounds.push(json!({
                "round": round,
                "measurementInputRound": input_round,
                "executorCpuMs": executor_cpu_ms.clone(),
                "measurementReads": reads,
                "knownBoxes": feedback.get("counts").and_then(|counts| counts.get("known")).cloned().unwrap_or(json!(0)),
                "fontAdvances": feedback["fontAdvances"],
                "sizeOnlyBoxes": feedback["counts"]["sizeOnly"],
                "unresolvedMeasurements": feedback.get("counts").and_then(|counts| counts.get("unresolved")).cloned().unwrap_or(json!(0)),
                "unresolvedMeasurementEvidence": feedback.get("unresolved").cloned().unwrap_or_else(|| json!([])),
                "containerQueryRounds": container_fixed_point.rounds,
                "containerQueryFixedPoint": container_fixed_point.converged,
                "containerInlineSizes": container_fixed_point.proven_container_inline_sizes,
                "containerLayoutError": container_fixed_point.layout_error,
                "fixedPoint": fixed_point,
            }));
            if fixed_point || round == LAYOUT_BRIDGE_MAX_ROUNDS {
                converged = fixed_point;
                if !fixed_point {
                    stop_reason = Some("round-limit".to_owned());
                    limit_evidence = Some(replay_limit_evidence(
                        input_boxes.as_ref() != Some(&boxes),
                        &input_lookups,
                        &lookups,
                    ));
                }
                final_expanded = Some(publish(expanded)?);
                break;
            }
            drop(publish);
            let mut next_feedback = feedback;
            if compact_retry && compact_documents {
                next_feedback["compactFeedback"] = json!(true);
            }
            if let Some(request) = &read_time {
                next_feedback["readTime"] = request.clone();
            }
            if !rectangle_paths.is_empty() {
                next_feedback["rectanglePaths"] = json!(rectangle_paths);
            }
            if !moved_metrics.is_empty() {
                next_feedback["movedMetrics"] = json!(moved_metrics);
            }
            if !moved_intersections.is_empty() {
                next_feedback["movedIntersections"] = json!(moved_intersections);
            }
            if !probe_paths.is_empty() {
                next_feedback["probeTexts"] = json!(probe_texts);
                next_feedback["probePaths"] = json!(probe_paths);
            }
            next_feedback["round"] = json!(round);
            next_feedback["lookups"] = lookups.clone();
            let bytes = serde_json::to_vec(&next_feedback)
                .map_err(|error| failure(3, &error.to_string()))?;
            fs::write(&feedback_path, bytes).map_err(|error| failure(3, &error.to_string()))?;
            input_boxes = Some(boxes);
            input_lookups = lookups;
            input_round = round;
            let mut reply_paths = rectangle_paths.clone();
            reply_paths.extend(width_paths);
            let mut measure = |snapshot: &Value| {
                // Recheck authorization even for an identical cached frame.
                routes.resolve(snapshot)?;
                let document = serde_json::to_vec(snapshot).ok()?;
                let compact = document.len() <= 524_288;
                let key: [u8; 32] = Sha256::digest(document).into();
                let rectangle = snapshot["rectangle"] == true;
                if rectangle {
                    if let Some(entry) = rectangle_cache.get(&key) {
                        return entry.clone();
                    }
                    let limit = rectangle_frame_limit(compact_retry, compact_documents, compact);
                    if rectangle_cache.len() >= limit {
                        return None;
                    }
                    compact_documents &= compact;
                } else if let Some((previous, boxes)) = &last_delivery
                    && *previous == key
                {
                    return Some(boxes.clone());
                }
                let mut reply = snapshot_boxes(
                    snapshot,
                    &active_context,
                    model,
                    &routes,
                    &mut fonts,
                    &execution_expand_options,
                    None,
                );
                if rectangle {
                    if snapshot.get("probeTexts").is_none() {
                        reply = reply.and_then(|boxes| rectangle_reply(boxes, &reply_paths));
                    }
                    rectangle_cache.insert(key, reply.clone());
                } else if let Some(boxes) = &reply {
                    last_delivery = Some((key, boxes.clone()));
                }
                reply
            };
            // A sampling pass needs the pipe only if independent live
            // rectangles can also change the execution sequence.
            let sampling = read_time.as_ref().is_some_and(|r| r.get("box").is_none());
            match execute_probe_detailed(
                &active_context,
                model,
                component,
                Some(feedback_path.clone()),
                input_provenance,
                if sampling && rectangle_paths.is_empty() {
                    None
                } else {
                    Some(&mut measure)
                },
            ) {
                Ok((next_output, next_model)) => {
                    collect_execution_dependency_files(&next_output, &mut execution_dependencies);
                    fonts.set_runtime_fonts(runtime_fonts::blobs(&next_output));
                    execution_output = next_output;
                    executed_model = next_model;
                }
                Err(probe_failure) => {
                    if let Some(output) = probe_failure.output.as_ref() {
                        write_execution_report_augmented(
                            options.report_path.as_deref(),
                            output,
                            observed_redirect_report,
                        )?;
                    }
                    return Ok(ExecutionPreparation {
                        dependencies: Default::default(),
                        model: Cow::Borrowed(model),
                        evidence: probe_failure.evidence,
                        failure: Some(probe_failure.reason),
                        expanded: None,
                        runtime_fonts: Default::default(),
                    });
                }
            }
        }
        if let Some(selection_error) = execution_output
            .pointer("/timeStates/selectionError")
            .and_then(Value::as_str)
        {
            write_execution_report_augmented(
                options.report_path.as_deref(),
                &execution_output,
                observed_redirect_report,
            )?;
            return Ok(ExecutionPreparation {
                dependencies: Default::default(),
                model: Cow::Borrowed(model),
                evidence: execution_output.get("timeStates").cloned(),
                failure: Some(format!(
                    "execution-time-state-unavailable: {selection_error}"
                )),
                expanded: None,
                runtime_fonts: Default::default(),
            });
        }
        if !bootstrap_sites.is_empty()
            && (!live_rectangles_confirmed(&execution_output, &bootstrap_sites)
                || (!bootstrap_sizes.is_empty()
                    && live_size_reads(&execution_output).as_ref() != Some(&bootstrap_sizes)))
        {
            write_execution_report_augmented(
                options.report_path.as_deref(),
                &execution_output,
                observed_redirect_report,
            )?;
            return Ok(fallback(
                "execution-proof-missing: live rectangle retry could not be confirmed".into(),
            ));
        }
        attach_canvas_layout_evidence(
            &mut execution_output,
            final_expanded.as_mut(),
            &final_canvas_sizes,
        );
        if non_finite_layout_answers(&execution_output).is_some()
            && let Some(expanded) = final_expanded.as_mut()
        {
            for component in &mut expanded.model.components {
                preview_grid_slots(&mut component.root, &mut expanded.model.diagnostics);
            }
        }
        let measurer = if rounds
            .iter()
            .any(|round| round["fontAdvances"]["archivedRuns"].as_u64().unwrap_or(0) > 0)
        {
            "dui-layout archived font advances with deterministic fallback"
        } else {
            "dui-layout deterministic text measurer"
        };
        let mut bridge = json!({
            "measurer": measurer,
            "maxRounds": LAYOUT_BRIDGE_MAX_ROUNDS,
            "converged": converged,
            "stopReason": stop_reason,
            "rounds": rounds,
        });
        if !bootstrap_sites.is_empty() {
            bridge["recoveredRectangleSites"] = json!(bootstrap_sites.len());
            if !bootstrap_sizes.is_empty() {
                bridge["recoveredSizeReads"] = json!(bootstrap_sizes.len());
            }
        }
        if let Some(evidence) = limit_evidence {
            bridge["limitEvidence"] = evidence;
        }
        execution_output["layoutBridge"] = bridge.clone();
        if let Some(metrics) = execution_output
            .get_mut("metrics")
            .and_then(Value::as_object_mut)
        {
            metrics.insert("layoutBridge".into(), bridge);
        }
    }
    if let Some(rounds) = runtime_resource_rounds
        && let Some(metrics) = execution_output
            .get_mut("metrics")
            .and_then(Value::as_object_mut)
    {
        metrics
            .entry("runtimeResourceRounds".to_owned())
            .or_insert(rounds);
    }
    if let Some(shell) = shell_discovery.as_ref() {
        execution_output["shellDiscovery"] = shell.report.clone();
        if let Some(metrics) = execution_output
            .get_mut("metrics")
            .and_then(Value::as_object_mut)
        {
            metrics.insert("shellDiscovery".into(), shell.report.clone());
        }
    }
    if let Some(report) = observed_redirect_report {
        attach_observed_redirect_report(&mut execution_output, report);
    }
    report_observed_gate_states(
        &active_context,
        model,
        component,
        inputs,
        options.language.as_deref(),
        &mut execution_output,
    );

    let Some((mut dependencies, summary)) = context.build.verified() else {
        return Ok(changed_build());
    };
    execution_output["metrics"]["buildEvidence"] = summary;
    if executed_cache.is_some() || options.source_edit_ns != 0 {
        let after =
            hash_execution_dependencies(&active_context.artifact_root, &execution_dependencies);
        if options.source_edit_ns != 0
            && !build_after_edit(options.source_edit_ns, dependencies.keys())
            && !after
                .as_ref()
                .is_some_and(|deps| build_after_edit(options.source_edit_ns, deps.keys()))
        {
            return Ok(stale_build());
        }
        if let (Some(before), Some(mut after)) = (before, after) {
            if !stable_dependencies(&before, &after, start_ns) {
                return Ok(fallback(
                    "execution-input-missing: built artifacts changed during execution".into(),
                ));
            }
            if context.server_html_tempdir.is_none()
                && let (Some((key, path)), Some(expanded)) =
                    (executed_cache.as_ref(), final_expanded.as_ref())
            {
                if dependencies
                    .iter()
                    .any(|(k, v)| after.get(k).is_some_and(|d| d != v))
                {
                    return Ok(changed_build());
                }
                after.extend(dependencies.clone());
                write_executed_cache(path, key, expanded, &execution_output, &after);
            }
        }
    }
    write_execution_report_augmented(
        options.report_path.as_deref(),
        &execution_output,
        observed_redirect_report,
    )?;
    // Server HTML is transient. Validate it while alive, but never keep
    // a dependency on a temporary file that disappears before the first poll.
    if context.server_html_tempdir.is_some()
        && let Ok(path) = context.html.canonicalize()
        && let Some(path) = path.to_str()
    {
        dependencies.remove(path);
    }
    dependencies.extend(context.build.pinned.clone());
    Ok(ExecutionPreparation {
        dependencies,
        model: Cow::Owned(executed_model),
        evidence: execution_output.get("metrics").cloned(),
        failure: None,
        expanded: final_expanded.map(|expanded| PreparedExpansion::Expanded(Box::new(expanded))),
        runtime_fonts: runtime_fonts::blobs(&execution_output),
    })
}

/// Screen verification of an executed expansion: `unverified` when execution evidence cannot
/// bound the values it drew (#922 layout reads, #1001 never-settled combined output, #1479
/// unfinished deadlines), else
/// `None`. The status is design-v0 `VerificationStatus`; the cell itself is never marked verified
/// here.
pub fn executed_verification(expanded_model: &Value) -> Option<Value> {
    let diagnostic = expanded_model
        .get("diagnostics")
        .and_then(Value::as_array)?
        .iter()
        .find(|diagnostic| {
            matches!(
                diagnostic.get("code").and_then(Value::as_str),
                Some(
                    "runtime-only-document-elements"
                        | "dialog-presentation-unverified"
                        | LAYOUT_READ_UNKNOWN
                        | NEVER_SETTLED_TIME_DEPENDENT
                        | TIMER_DRAIN_INCOMPLETE
                        | SCRIPT_ANIMATION_UNVERIFIED
                        | SHADOW_ROOT_UNRESOLVED
                )
            )
        })?;
    let reason = diagnostic.get("code").and_then(Value::as_str)?;
    Some(json!({
        "status": "unverified",
        "reason": reason,
        "detail": diagnostic.get("message").cloned().unwrap_or(Value::Null),
    }))
}

pub fn label_fallback(expanded_model: &mut Value, reason: &str) {
    if !expanded_model
        .get("diagnostics")
        .is_some_and(Value::is_array)
    {
        expanded_model["diagnostics"] = json!([]);
    }
    if let Some(diagnostics) = expanded_model
        .get_mut("diagnostics")
        .and_then(Value::as_array_mut)
    {
        diagnostics.push(json!({
            "code":"execution-failed",
            "message":format!("{reason}; static expansion used as the labelled fallback")
        }));
    }
}

pub fn label_success(expanded_model: &mut Value, evidence: Option<&Value>) {
    if !expanded_model
        .get("diagnostics")
        .is_some_and(Value::is_array)
    {
        expanded_model["diagnostics"] = json!([]);
    }
    let session = evidence.and_then(|evidence| evidence.get("authenticatedSession"));
    let detail = if session.is_some() {
        "execution completed with deterministic runtime inputs and authenticated-session material; mocked values carry mock provenance"
    } else {
        "execution completed with deterministic runtime inputs"
    };
    if let Some(mock_values) = session
        .and_then(|session| session.get("mockValues"))
        .and_then(Value::as_array)
        && !mock_values.is_empty()
    {
        if !expanded_model
            .get("mockValues")
            .is_some_and(Value::is_array)
        {
            expanded_model["mockValues"] = json!([]);
        }
        if let Some(target) = expanded_model
            .get_mut("mockValues")
            .and_then(Value::as_array_mut)
        {
            for value in mock_values {
                if !target.iter().any(|existing| existing == value) {
                    target.push(value.clone());
                }
            }
        }
    }
    if let Some(diagnostics) = expanded_model
        .get_mut("diagnostics")
        .and_then(Value::as_array_mut)
    {
        diagnostics.push(json!({
            "code":"browserless-execution-evidence",
            "message":detail,
        }));
        if let Some(route) = evidence.and_then(|value| value.get("routeProvenance"))
            && let Some(expected) = route.get("expectedRoute").and_then(Value::as_str)
            && let Some(settled) = route.get("settledRoute").and_then(Value::as_str)
        {
            let mode = route
                .get("routingMode")
                .and_then(Value::as_str)
                .unwrap_or("path");
            let input_prov = route
                .get("inputProvenance")
                .and_then(Value::as_str)
                .unwrap_or("default");
            diagnostics.push(json!({
                "code":"browserless-route-provenance",
                "message":format!(
                    "executed route {expected} settled at {settled} ({mode} routing, input provenance: {input_prov})"
                ),
            }));
        }
        if let Some(redirect) = evidence.and_then(|value| value.get("routeRedirect"))
            && let Some(chain) = redirect.get("chain").and_then(Value::as_array)
        {
            let chain: Vec<&str> = chain.iter().filter_map(Value::as_str).collect();
            let kind = redirect
                .get("kind")
                .and_then(Value::as_str)
                .unwrap_or("declared-redirect");
            let label = if kind == "observed-redirect" {
                "observed redirect"
            } else {
                "declared redirect"
            };
            diagnostics.push(json!({
                "code":"browserless-route-redirect",
                "message":format!(
                    "{label} {} proven: the request settled at the target screen route",
                    chain.join(" → ")
                ),
            }));
        }
        if let Some(shell) = evidence.and_then(|value| value.get("shellDiscovery"))
            && shell
                .get("declaredCount")
                .and_then(Value::as_u64)
                .unwrap_or(0)
                > 1
            && let Some(selected_html) = shell.pointer("/selected/html").and_then(Value::as_str)
            && let Some(reason) = shell.get("reason").and_then(Value::as_str)
        {
            let count = shell
                .get("declaredCount")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            diagnostics.push(json!({
                "code":"browserless-shell-selection",
                "message":format!(
                    "selected declared client HTML shell {selected_html} from {count} declared shells ({reason})"
                ),
            }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn live_frames_require_exact_proven_navigation() {
        let base = "https://example.test/start";
        let target = "https://example.test/login?from=start";
        let mut routes = SnapshotRoutes {
            request: base,
            source: ("start", base.to_owned()),
            destination: None,
        };
        let after = json!({"settledUrl":target});
        assert_eq!(routes.resolve(&after), None);
        routes.destination = Some((
            target.to_owned(),
            "login",
            "https://example.test/login".to_owned(),
        ));
        assert_eq!(
            routes.resolve(&json!({"settledUrl":base})),
            Some(("start", base))
        );
        assert_eq!(
            routes.resolve(&after),
            Some(("login", "https://example.test/login"))
        );
        for url in [
            "https://example.test/login",
            "https://other.test/login?from=start",
            "https://example.test/login?from=start#next",
            "https://example.test/other",
        ] {
            assert_eq!(routes.resolve(&json!({"settledUrl":url})), None);
        }
        assert_eq!(routes.resolve(&json!({})), None);
        // The same bytes must lose access before either cache is consulted.
        routes.destination = None;
        assert_eq!(routes.resolve(&after), None);
    }

    #[test]
    fn archive_navigation_rejects_ambiguous_external_and_nondefault_destinations() {
        let screen: sm::Screen = serde_json::from_value(json!({
            "id":"route:/login","name":"Login","component":"page#Login","route":"/login",
            "origin":"syntax","location":{"file":"page.ts","line":1,"column":1,"start":0,"end":1}
        }))
        .expect("screen");
        assert!(unique_navigation_screen(&[screen.clone(), screen], "/login").is_none());
        let base = "https://example.test/private";
        let mut output = json!({"settled":true,"completedWithoutFatalError":true,
            "settledUrl":"https://example.test/login","location":{"href":"https://example.test/login"}});
        assert!(settled_default_navigation(true, base, &output));
        assert!(!settled_default_navigation(false, base, &output));
        output["settledUrl"] = json!("https://other.test/login");
        assert!(!settled_default_navigation(true, base, &output));
    }

    use serde_json::json;

    #[test]
    fn transform_lengths_scale_non_percentage_units_by_effective_zoom() {
        let px = sm::Length {
            value: 10.0,
            unit: sm::LengthUnit::Px,
        };
        assert_eq!(
            transform_length_px(&px, 40.0, 0.0, 0.0, 16.0, 2.0),
            Some(20.0)
        );
        let percent = sm::Length {
            value: 50.0,
            unit: sm::LengthUnit::Percent,
        };
        assert_eq!(
            transform_length_px(&percent, 40.0, 0.0, 0.0, 16.0, 2.0),
            Some(20.0)
        );
        let rem = sm::Length {
            value: 1.0,
            unit: sm::LengthUnit::Rem,
        };
        assert_eq!(
            transform_length_px(&rem, 40.0, 0.0, 0.0, 16.0, 2.0),
            Some(32.0)
        );
        assert_eq!(transform_length_px(&px, 40.0, 0.0, 0.0, 16.0, 0.0), None);
    }

    /// The visual rectangles of `children` in a block, by element id.
    fn visual_rects(children: Vec<Value>) -> (BoxNode, BTreeMap<String, Option<VisualRect>>) {
        let model: SourceModel = serde_json::from_value(json!({
            "schemaVersion":1,
            "extractor":{"name":"test","version":"0"},
            "files":[{"path":"src/test.tsx","language":"typescript","sha256":"0".repeat(64)}],
            "screens":[],
            "components":[{"id":"root","name":"root","location":rect_location(),
                "root":rect_element("root", "div", &[("display", keyword_json("block"))], children)}]
        }))
        .expect("valid test source model");
        let input = LayoutInput {
            component: "root".to_owned(),
            width: 800.0,
            height: 600.0,
            root_font_size: None,
            font_scale: None,
            zoom: None,
            color_scheme: None,
        };
        let mut measurer = dui_layout::DeterministicTextMeasurer::default();
        let (tree, facts) =
            layout_model_with_inline_containment(&model, &input, &mut measurer, &BTreeSet::new())
                .expect("layout");
        let mut elements = BTreeMap::new();
        collect_expanded_elements(&model.components[0].root, &mut elements);
        let mut visuals = BTreeMap::new();
        collect_visual_rects(
            &tree.root,
            None,
            false,
            &elements,
            &facts,
            &BTreeMap::new(),
            800.0,
            600.0,
            16.0,
            &mut visuals,
        );
        (tree.root, visuals)
    }

    fn rect_location() -> Value {
        json!({"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1})
    }

    fn rect_element(id: &str, tag: &str, style: &[(&str, Value)], children: Vec<Value>) -> Value {
        let style: Vec<_> = style
            .iter()
            .map(|(property, value)| {
                json!({"property":property,"value":value,
                    "from":{"syntax":"inline","text":property,"location":rect_location()}})
            })
            .collect();
        json!({"kind":"element","id":id,"tag":tag,"props":{},"style":style,
            "children":children,"location":rect_location()})
    }

    fn keyword_json(value: &str) -> Value {
        json!({"kind":"keyword","value":value})
    }

    fn px_json(value: f64) -> Value {
        json!({"kind":"length","value":value,"unit":"px"})
    }

    fn rect_of(visuals: &BTreeMap<String, Option<VisualRect>>, id: &str) -> [f64; 4] {
        let rect = visuals[id].as_ref().unwrap_or_else(|| panic!("{id}"));
        [rect.x, rect.y, rect.width, rect.height].map(|value| (value * 1000.0).round() / 1000.0)
    }

    // Expected rectangles are `getBoundingClientRect()` in Chrome 151.
    #[test]
    fn a_transform_moves_the_visual_rectangle_of_transformable_boxes_only() {
        let translate = |x: f64, y: f64| {
            json!({"kind":"transforms","operations":[{"translate":{
                "x":{"value":x,"unit":"px"},"y":{"value":y,"unit":"px"}}}]})
        };
        let words = |id: &str| {
            json!({"kind":"text","id":id,"location":rect_location(),
                "parts":[{"kind":"literal","value":"inline"}]})
        };
        let span = |id: &str, extra: &[(&str, Value)]| {
            let mut style = vec![("display", keyword_json("inline"))];
            style.extend_from_slice(extra);
            rect_element(id, "span", &style, vec![words(&format!("{id}-text"))])
        };
        // CSS Transforms 1 §2: a non-replaced inline box takes no transform.
        let (_, still) = visual_rects(vec![span("plain", &[])]);
        let (_, moved) = visual_rects(vec![span("plain", &[("transform", translate(50.0, 7.0))])]);
        assert_eq!(rect_of(&moved, "plain"), rect_of(&still, "plain"));

        let sized = |extra: &[(&'static str, Value)]| {
            let mut style = vec![("width", px_json(100.0)), ("height", px_json(50.0))];
            style.extend_from_slice(extra);
            style
        };
        let absolute = sized(&[
            ("position", keyword_json("absolute")),
            ("left", px_json(0.0)),
            ("top", px_json(0.0)),
            ("transform", translate(50.0, 7.0)),
        ]);
        let (_, visuals) = visual_rects(vec![span("out", &absolute)]);
        assert_eq!(rect_of(&visuals, "out"), [50.0, 7.0, 100.0, 50.0]);

        let picture = |extra: &[(&'static str, Value)]| {
            let mut style = sized(&[("display", keyword_json("inline"))]);
            style.extend_from_slice(extra);
            visual_rects(vec![rect_element("picture", "img", &style, vec![])]).1
        };
        let [x, y, width, height] = rect_of(&picture(&[]), "picture");
        assert_eq!(
            rect_of(&picture(&[("transform", translate(50.0, 7.0))]), "picture"),
            [x + 50.0, y + 7.0, width, height]
        );
    }

    #[test]
    fn the_visual_rectangle_turns_about_the_reference_box() {
        let mut style = vec![
            ("display", keyword_json("block")),
            ("width", px_json(100.0)),
            ("height", px_json(50.0)),
            ("transformReferenceBox", keyword_json("contentBox")),
            (
                "transform",
                json!({"kind":"transforms","operations":[{"rotate":{"degrees":90.0}}]}),
            ),
        ];
        for (line, side, width) in [
            ("borderTopStyle", "borderTopWidth", 10.0),
            ("borderRightStyle", "borderRightWidth", 10.0),
            ("borderBottomStyle", "borderBottomWidth", 10.0),
            ("borderLeftStyle", "borderLeftWidth", 30.0),
        ] {
            style.push((line, keyword_json("solid")));
            style.push((side, px_json(width)));
        }
        let (_, visuals) = visual_rects(vec![rect_element("turned", "div", &style, vec![])]);
        assert_eq!(rect_of(&visuals, "turned"), [45.0, -45.0, 70.0, 140.0]);
    }

    #[test]
    fn a_transform_that_layout_cannot_resolve_leaves_the_visual_rectangle_unknown() {
        let (mut root, _) = visual_rects(vec![]);
        assert!(layout_planar_matrix(&root).is_some());
        root.unresolved.push("perspective: no value".to_owned());
        assert!(layout_planar_matrix(&root).is_none());
    }

    #[test]
    fn invalid_time_evidence_cannot_become_a_partial_offer() {
        let state = json!({"id":"settle","kind":"settle","timeMs":500,"afterSettleMs":0,"provenance":"time:settle"});
        let good = json!({"timeStates":{"selection":null,"offered":[state],"bounds":{"maxStates":8,"horizonMs":10000},"capped":false,"beyondHorizon":false}});
        assert!(execution_time_evidence(&good).is_some());
        for field in ["capped", "beyondHorizon", "selection", "offered"] {
            let mut bad = good.clone();
            bad["timeStates"]
                .as_object_mut()
                .expect("states")
                .remove(field);
            assert!(execution_time_evidence(&bad).is_none(), "{field}");
        }
        let mut bad = good.clone();
        bad["timeStates"]["selection"] = json!({"timeMs":700});
        assert!(execution_time_evidence(&bad).is_none());
        let mut late = state.clone();
        late["timeMs"] = json!(1000.2);
        bad["timeStates"]["selection"] = Value::Null;
        bad["timeStates"]["offered"] = json!([state, late]);
        assert!(execution_time_evidence(&bad).is_none());
    }

    #[test]
    fn only_an_entirely_compact_retry_gets_extra_frames() {
        assert_eq!(rectangle_frame_limit(true, true, true), 12);
        assert_eq!(rectangle_frame_limit(false, true, true), 6);
        assert_eq!(rectangle_frame_limit(true, true, false), 6);
        assert_eq!(rectangle_frame_limit(true, false, true), 6);
        assert_eq!(rectangle_frame_limit(true, false, false), 6);
    }

    #[test]
    fn compact_retry_requires_repeated_unresolved_transient_sizes() {
        let scheduled = BTreeSet::from(["/target".to_owned()]);
        let row =
            json!({"api":"offsetWidth","status":"unknown","xpath":"/target","settledXpath":null});
        let mut rows = vec![row.clone(); 6];
        assert!(!repeated_transient_sizes(
            &json!({"reads":rows}),
            &scheduled
        ));
        rows.push(row);
        assert!(repeated_transient_sizes(&json!({"reads":rows}), &scheduled));
        assert!(!repeated_transient_sizes(
            &json!({"reads":rows}),
            &BTreeSet::new()
        ));
        for (key, value) in [
            ("status", "known"),
            ("xpath", "/other"),
            ("settledXpath", "/moved"),
            ("api", "scrollWidth"),
        ] {
            let mut changed = rows.clone();
            changed[0][key] = json!(value);
            assert!(!repeated_transient_sizes(
                &json!({"reads":changed}),
                &scheduled
            ));
        }
    }

    #[test]
    fn size_scheduling_requests_live_geometry_for_moved_or_removed_targets() {
        let mut paths = BTreeSet::new();
        let boxes = json!({"/available": {"clientWidth": 80}});
        let reads = json!({"reads": [
            {"api":"clientWidth","status":"unknown","xpath":"/moved","settledXpath":"/missing"},
            {"api":"offsetHeight","status":"unknown","xpath":"/old","settledXpath":"/available"},
            {"api":"offsetWidth","status":"unknown","xpath":"/removed","settledXpath":null},
            {"api":"offsetWidth","status":"unknown","xpath":"/absent"},
            {"api":"offsetWidth","status":"known","xpath":"/knownRemoved","settledXpath":null},
            {"api":"offsetWidth","status":"unknown","xpath":"/same","settledXpath":"/same"},
            {"api":"clientWidth","status":"known","xpath":"/known","settledXpath":"/other"},
            {"api":"scrollWidth","status":"unknown","xpath":"/scroll","settledXpath":"/other"}
        ]});
        schedule_moved_metrics(&mut paths, &reads, &boxes);
        assert_eq!(
            paths,
            BTreeSet::from(["/moved".to_owned(), "/removed".to_owned()])
        );
        let many = (0..200).map(|i| json!({
            "api":"offsetWidth","status":"unknown","xpath":format!("/source{i}"),"settledXpath":"/missing"
        })).collect::<Vec<_>>();
        schedule_moved_metrics(&mut paths, &json!({"reads":many}), &boxes);
        assert_eq!(paths.len(), 128);
        assert!(paths.contains("/moved"));
    }

    #[test]
    fn moved_intersections_schedule_both_checkpoints_without_using_replacement_boxes() {
        let lookups = json!([
            {"intersection":true,"xpath":"/first","settledXpath":"/second"},
            {"intersection":true,"xpath":"/removed","settledXpath":null},
            {"intersection":true,"xpath":"/no-identity"},
            {"intersection":true,"xpath":"/hidden","settledXpath":"/known"},
            {"intersection":true,"xpath":"/same","settledXpath":"/same"},
            {"intersection":true,"xpath":"/detached","settledXpath":null,"disconnected":true},
            {"xpath":"/other","settledXpath":"/different"}
        ]);
        let mut paths = BTreeSet::new();
        schedule_moved_intersections(
            &mut paths,
            &lookups,
            &json!({"/known":{"hidden":true},"/first":{"width":123}}),
        );
        assert_eq!(
            paths,
            BTreeSet::from(["/first".into(), "/second".into(), "/removed".into()])
        );
    }

    #[test]
    fn observer_sweep_extent_does_not_create_a_root_rectangle() {
        let paths = BTreeSet::from(["/html[1]".to_owned()]);
        let reply = rectangle_reply(
            json!({
                "/known":{"y":900,"height":150},
                "/unknown":{"height":5000,"sizeOnly":true},
                "/hidden":{"hidden":true,"y":4000,"height":10}
            }),
            &paths,
        )
        .expect("sweep evidence");
        assert_eq!(reply, json!({"/html[1]":{"pageExtent":1050.0}}));
    }

    #[test]
    fn lost_intersections_schedule_only_known_targets_without_settled_boxes() {
        let mut paths = BTreeSet::new();
        schedule_lost_intersections(
            &mut paths,
            &json!({"reads":[
                {"api":"IntersectionObserver","xpath":"/lost","status":"known"},
                {"api":"IntersectionObserver","xpath":"/size-only","status":"known"},
                {"api":"IntersectionObserver","xpath":"/visual-lost","status":"known"},
                {"api":"IntersectionObserver","xpath":"/removed","status":"known","settledXpath":null},
                {"api":"IntersectionObserver","xpath":"/missing","status":"unknown"},
                {"api":"IntersectionObserver:root","xpath":"/root","status":"known"},
                {"api":"IntersectionObserver","xpath":"/retained","status":"known"}
            ]}),
            &json!({
                "/retained":{"hidden":true},
                "/size-only":{"sizeOnly":true,"width":100,"height":40},
                "/visual-lost":{"x":0,"y":0,"width":100,"height":40,"visualRectRequired":true,"visualStatus":"unresolved"}
            }),
        );
        assert_eq!(
            paths,
            BTreeSet::from([
                "/lost".to_owned(),
                "/size-only".to_owned(),
                "/visual-lost".to_owned()
            ])
        );
    }

    #[test]
    fn observer_sweep_includes_unscheduled_descendants_before_filtering() {
        let boxes = json!({
            "/html[1]":{"y":0,"height":844},
            "/tail":{"y":1000,"height":380},
            "/nested":{"y":2500,"height":900,"insideScrollport":true},
            "/hidden":{"hidden":true,"y":0,"height":3000},
            "/size":{"sizeOnly":true,"height":4000}
        });
        let reply = rectangle_reply(boxes, &BTreeSet::from(["/html[1]".into()])).expect("extent");
        assert_eq!(reply["/html[1]"]["pageExtent"], 1380.0);
        assert!(reply.get("/tail").is_none());
    }

    #[test]
    fn delivery_prefers_requested_targets_only_when_siblings_exhaust_the_reply() {
        let targets = BTreeSet::from(["/target", "/unproven"]);
        let small = json!({"/target":{"resize":{"contentWidth":72}}, "/sibling":{"width":33}});
        assert_eq!(delivery_reply(small.clone(), &targets), Some(small.clone()));
        let mut large = small;
        large["/sibling"]["data"] = json!("x".repeat(262_144));
        assert_eq!(
            delivery_reply(large, &targets),
            Some(json!({"/target":{"resize":{"contentWidth":72}}}))
        );
        assert!(delivery_reply(json!({"/target":"x".repeat(262_144)}), &targets).is_none());
    }

    #[test]
    fn live_reply_keeps_complete_optional_rectangles_within_budget() {
        let paths = BTreeSet::from(["/current".to_owned()]);
        let boxes = json!({
            "/current":{"width":17},
            "/row":{"x":1,"y":2,"width":30,"height":14},
            "/partial":{"width":3,"height":1,"sizeOnly":true},
            "/missing":{"y":5}
        });
        let reply = rectangle_reply(boxes, &paths).expect("reply");
        assert_eq!(reply["/row"]["height"], 14);
        assert_eq!(reply["/current"]["width"], 17);
        assert!(reply.get("/partial").is_none() && reply.get("/missing").is_none());
        let mut large = reply;
        large["/row"]["data"] = json!("x".repeat(262_144));
        assert_eq!(
            rectangle_reply(large, &paths),
            Some(json!({"/current":{"width":17}}))
        );
    }

    #[test]
    fn compact_live_reply_keeps_visual_uncertainty_and_requested_metrics() {
        let paths = BTreeSet::from(["/current".to_owned()]);
        let mut boxes = json!({
            "/current":{"offsetWidth":77},
            "/flow":{"scrollFlow":true,"scrollWidth":88},
            "/fixed":{"x":1,"y":2,"width":30,"height":14,"visualX":1,"visualY":8,
                      "viewportAnchored":true,"visualStatus":"known","offsetTop":2},
            "/uncertain":{"x":1,"y":2,"width":30,"height":14,"visualStatus":"unresolved",
                          "insideScrollport":true,"inline":true,"resize":{"contentWidth":30}},
            "/none":{"x":0,"y":0,"width":0,"height":0,"hidden":true}
        });
        for i in 0..1400 {
            boxes[format!("/row[{i}]")] = json!({
                "x":0,"y":i,"width":30,"height":14,"offsetWidth":30,"offsetHeight":14,
                "clientWidth":30,"clientHeight":14,"clientLeft":0,"clientTop":0,
                "resize":{"contentWidth":30,"contentHeight":14,"borderWidth":30,"borderHeight":14}
            });
        }
        assert!(serde_json::to_vec(&boxes).expect("input").len() > 262_144);
        let reply = rectangle_reply(boxes, &paths).expect("compact reply");
        assert!(serde_json::to_vec(&reply).expect("output").len() <= 262_144);
        assert_eq!(reply["/current"]["offsetWidth"], 77);
        assert_eq!(reply["/flow"]["scrollWidth"], 88);
        assert_eq!(reply["/fixed"]["viewportAnchored"], true);
        assert_eq!(reply["/fixed"]["visualY"], 8);
        assert_eq!(reply["/fixed"]["x"], 1);
        assert!(reply["/fixed"].get("visualX").is_none());
        assert_eq!(reply["/uncertain"]["visualStatus"], "unresolved");
        assert_eq!(reply["/uncertain"]["insideScrollport"], true);
        assert_eq!(reply["/uncertain"]["inline"], true);
        assert_eq!(reply["/none"]["hidden"], true);
        assert!(reply["/uncertain"].get("resize").is_none());
        assert!(reply["/row[1]"].get("offsetWidth").is_none());
    }

    #[test]
    fn live_rectangles_only_charge_scheduled_boxes_against_the_reply_limit() {
        let paths = BTreeSet::from(["/current".to_owned(), "/missing".to_owned()]);
        let oversized = "x".repeat(262_144);
        let boxes = json!({"/current":{"width":0}, "/other":oversized});
        assert_eq!(
            rectangle_reply(boxes, &paths),
            Some(json!({"/current":{"width":0}}))
        );
        let both = json!({"/current":{"width":0}, "/list":{"scrollFlow":true,"scrollHeight":160}});
        assert_eq!(rectangle_reply(both.clone(), &paths), Some(both));
        let overflow = json!({"/current":{"width":0},"/list":{"scrollFlow":true,"data":oversized}});
        assert_eq!(
            rectangle_reply(overflow, &paths),
            Some(json!({"/current":{"width":0}}))
        );
        assert!(rectangle_reply(json!({"/current":oversized}), &paths).is_none());
    }

    #[test]
    fn replay_limit_reports_the_first_changed_lookup_even_for_a_shared_prefix() {
        let short = json!([{"xpath":"a"}]);
        let long = json!([{"xpath":"a"},{"xpath":"b"}]);
        for (before, after) in [(&short, &long), (&long, &short)] {
            let evidence = replay_limit_evidence(false, before, after);
            assert_eq!(evidence["firstChangedLookup"], 2);
            assert_eq!(evidence["boxesChanged"], false);
        }
        let replaced = json!([{"xpath":"a","settledXpath":null}]);
        assert_eq!(
            replay_limit_evidence(true, &short, &replaced)["firstChangedLookup"],
            1
        );
    }

    #[test]
    fn runtime_tree_ids_are_unique_in_preorder_including_text_and_siblings() {
        let tree = json!({"kind":"element","tag":"main","children":[
            {"kind":"element","tag":"div","children":[
                {"kind":"text","value":"Title"},
                {"kind":"element","tag":"span","children":[{"kind":"text","value":"Inner"}]}]},
            {"kind":"element","tag":"aside","children":[{"kind":"text","value":"End"}]}
        ]});
        let convert = || {
            convert_node(
                &tree,
                &mut 0,
                None,
                "https://dui.local/",
                &Default::default(),
                &Default::default(),
                &Default::default(),
            )
            .expect("tree")
        };
        let root = convert();
        assert_eq!(root, convert());
        let mut stack = vec![&root];
        let mut ids = vec![];
        while let Some(node) = stack.pop() {
            ids.push(node["id"].as_str().expect("id").to_owned());
            if let Some(children) = node["children"].as_array() {
                stack.extend(children.iter().rev());
            }
        }
        assert_eq!(
            ids,
            (1..=7)
                .map(|id| format!("runtime-dom@{id}"))
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn shadow_witness_matches_the_selected_children_and_document_count() {
        let valid = json!({
            "documentScripts":{"shadowHostCount":1},
            "tree":{"kind":"element","children":[
                {"kind":"element","tag":"main","attributes":{},"children":[
                    {"kind":"text","value":"A","childIndex":0},
                    {"kind":"element","tag":"span","attributes":{},"children":[],"childIndex":1}
                ],
                "shadowBoundary":{
                    "version":1,"mode":"open","slotAssignment":"named","projection":"default-slot",
                    "nodes":1,"slots":1,"nestedHosts":0,"adoptedSheets":0,"styleOwners":0,"lightChildCount":2,
                    "children":[{"kind":"element","tag":"slot","attributes":{},"shadowPath":"/slot[1]","children":[],"childIndex":0}],
                    "slotAssignments":[{"path":"/slot[1]","name":"","assigned":[
                        {"kind":"text","lightIndex":0},
                        {"kind":"element","lightIndex":1}
                    ]}],
                    "styleSheets":[],"assigned":2
                }}
            ]}
        });
        assert!(validate_shadow_boundaries(&valid).is_ok());
        let mut weaker = valid.clone();
        weaker["tree"]["children"][0]["shadowBoundary"]["projection"] = json!("represented");
        assert!(validate_shadow_boundaries(&weaker).is_ok());
        for (field, value) in [
            ("version", json!(2)),
            ("assigned", json!(1)),
            ("mode", json!("closed")),
            ("nestedHosts", json!(1)),
            ("adoptedSheets", json!(1)),
            ("styleOwners", json!(1)),
            ("nodes", json!(2)),
            ("slots", json!(0)),
            ("lightChildCount", json!(3)),
            ("truncated", json!(true)),
        ] {
            let mut bad = valid.clone();
            bad["tree"]["children"][0]["shadowBoundary"][field] = value;
            assert!(validate_shadow_boundaries(&bad).is_err(), "{field}");
        }
        for (path, value) in [("/slot[2]", Value::Null), ("/slot[1]", json!("named"))] {
            let mut bad = valid.clone();
            if value.is_null() {
                bad["tree"]["children"][0]["shadowBoundary"]["slotAssignments"][0]["path"] =
                    json!(path);
            } else {
                bad["tree"]["children"][0]["shadowBoundary"]["slotAssignments"][0]["name"] = value;
            }
            assert!(validate_shadow_boundaries(&bad).is_err());
        }
        let mut bad = valid.clone();
        bad["tree"]["children"][0]["shadowBoundary"]["slotAssignments"][0]["assigned"]
            .as_array_mut()
            .expect("assigned")
            .reverse();
        assert!(validate_shadow_boundaries(&bad).is_err());
        let mut bad = valid.clone();
        bad["tree"]["children"][0]["shadowBoundary"]["children"][0]["shadowPath"] =
            json!("/slot[2]");
        assert!(validate_shadow_boundaries(&bad).is_err());
        let mut bad = valid.clone();
        bad["tree"]["children"][0]["shadowBoundary"]["children"][0]["shippedXpath"] =
            json!("/html[1]/body[1]/main[1]");
        assert!(validate_shadow_boundaries(&bad).is_err());
        let mut bad = valid.clone();
        bad["documentScripts"]["shadowHostCount"] = json!(2);
        assert!(validate_shadow_boundaries(&bad).is_err());
        let mut bad = valid;
        bad["tree"]["children"][0]["children"][1]["attributes"]["slot"] = json!("named");
        assert!(validate_shadow_boundaries(&bad).is_err());
    }

    #[test]
    fn closed_and_omitted_shadow_boundaries_are_explicitly_unknown_without_content() {
        let host = json!({"kind":"element","tag":"main","attributes":{},"children":[]});
        for boundary in [
            json!({"version":1,"mode":"closed","slotAssignment":"named","projection":"omitted","omittedCause":"closed"}),
            json!({"version":1,"mode":"open","slotAssignment":"named","projection":"omitted","omittedCause":"truncated","truncated":true,
                "nodes":2048,"slots":0,"nestedHosts":0,"styleOwners":0,"adoptedSheets":0,"lightChildCount":0}),
        ] {
            let mut bounded_host = host.clone();
            bounded_host["shadowBoundary"] = boundary;
            let report = json!({
                "documentScripts":{"shadowHostCount":1},
                "tree":{"kind":"element","children":[bounded_host]}
            });
            assert!(validate_shadow_boundaries(&report).is_ok(), "{report}");
        }
        let mut leaked_host = host;
        leaked_host["shadowBoundary"] = json!({
            "version":1,"mode":"closed","slotAssignment":"named","projection":"omitted","omittedCause":"closed",
            "children":[{"kind":"text","value":"secret","childIndex":0}]
        });
        let mut leaked = json!({
            "documentScripts":{"shadowHostCount":1},
            "tree":{"kind":"element","children":[leaked_host]}
        });
        assert!(validate_shadow_boundaries(&leaked).is_err());
        leaked["tree"]["children"][0]["shadowBoundary"] =
            json!({"version":1,"mode":"closed","slotAssignment":"named","projection":"omitted"});
        assert!(validate_shadow_boundaries(&leaked).is_err());
    }

    #[test]
    fn a_live_metric_never_confirms_a_rectangle_at_the_same_path() {
        let mut output = json!({"measurementReads":{"truncated":0,"lookups":[
            {"xpath":"/a","metricAtRead":["offsetWidth",12],"measuredAtRead":true},
            {"xpath":"/a","metricAtRead":["clientWidth",10],"measuredAtRead":true}
        ]}});
        let sites = BTreeSet::from(["/a".to_owned()]);
        assert!(!live_rectangles_confirmed(&output, &sites));
        let required = live_size_reads(&output).expect("known size reads");
        assert_eq!(required.len(), 2);
        output["measurementReads"]["lookups"][0]["metricAtRead"][0] = json!("clientWidth");
        assert_ne!(live_size_reads(&output).as_ref(), Some(&required));
        output["measurementReads"]["lookups"][0]["metricAtRead"][1] = Value::Null;
        assert_eq!(live_size_reads(&output), None);
    }

    #[test]
    fn live_miss_counts_reject_out_of_budget_totals_and_discard_private_fields() {
        let mut output = json!({"measurementReads":{"rectangleMisses":{
            "layoutLimit":12,"noReply":16,"missingBox":100,"secret":"private"
        }}});
        assert_eq!(
            rectangle_misses(&output),
            Some(json!({
                "layoutLimit":12,"noReply":16,"missingBox":100
            }))
        );
        for bad in [json!(101), json!(-1), json!("private"), Value::Null] {
            output["measurementReads"]["rectangleMisses"]["missingBox"] = bad;
            assert!(rectangle_misses(&output).is_none());
        }
    }

    #[test]
    fn rectangle_retry_keeps_bounded_property_names_only_at_requested_sites() {
        let mut trace = RectangleTrace::default();
        let rows = json!({"unresolved":[
            {"xpath":"/other","reasons":["unmodeled property width may affect layout"]},
            {"xpath":"/panel","blockersTruncated":true,
             "reasons":["unmodeled property zoom may affect layout"],
             "blockingBoxes":[
                 {"reason":"unmodeled property zoom may affect layout","exampleNodeId":"private"},
                 {"reason":"unmodeled property --private may affect layout"},
                 {"reason":"unmodeled property text-indent may affect layout"},
                 {"reason":"unknown declaration from https://private.example"},
                 {"reason":"width: unproven value"},
                 {"reason":"an ancestor's display is unresolved"}
             ]}
        ]});
        let sites = BTreeSet::from(["/panel".to_owned()]);
        trace.observe(&rows, &sites, None);
        assert_eq!(trace.unresolved, 1);
        assert_eq!(
            trace.issues,
            BTreeSet::from(["display", "unmodeled-style", "unresolved-style", "other"])
        );
        assert_eq!(trace.modeled, BTreeSet::from([sm::StyleProperty::Width]));
        assert!(trace.truncated);
        assert_eq!(
            trace.properties,
            BTreeSet::from(["zoom".to_owned(), "text-indent".to_owned()])
        );
        let mut many = RectangleTrace::default();
        for suffix in b'a'..=b'z' {
            for prefix in ["one-", "two-"] {
                let reason = format!(
                    "unmodeled property {prefix}{} may affect layout",
                    char::from(suffix)
                );
                many.observe(
                    &json!({"unresolved":[{"xpath":"/panel","reasons":[reason]}]}),
                    &sites,
                    None,
                );
            }
        }
        assert_eq!(many.properties.len(), 32);
        assert!(many.truncated);
    }

    #[test]
    fn vector_witness_binds_shipped_slot_and_both_runtime_nodes() {
        let owner = "/html[1]/body[1]/button[1]";
        let old = format!("{owner}/span[1]");
        let live = format!("{owner}/svg[1]");
        let proof = json!({"runtimeOnly":true,"label":"runtime-created","mechanism":"createElementNS","replaced":old});
        let report = json!({
            "documentScripts":{"runtimeIconCount":1},
            "tree":{"kind":"element","tag":"button","xpath":owner,"shippedXpath":owner,"attributes":{},
                "children":[{"kind":"element","tag":"svg","xpath":live,"provenance":proof,
                "attributes":{"aria-hidden":"true","focusable":"false"},
                "children":[{"kind":"element","tag":"path","xpath":format!("{live}/path[1]"),
                    "provenance":proof,"attributes":{"d":"M0 0L2 2Z"},"children":[]}]}]}
        });
        let (paths, count) = shipped_paths(&report).expect("bound vector");
        assert_eq!((paths.len(), count), (1, 2));
        assert!(!paths.contains_key(live.as_str()));
        for (pointer, value) in [
            ("/documentScripts/runtimeIconCount", json!(2)),
            ("/tree/children/0/xpath", json!(format!("{owner}/svg[2]"))),
            (
                "/tree/children/0/provenance/replaced",
                json!("/html[1]/body[1]/i[1]"),
            ),
            (
                "/tree/children/0/children/0/xpath",
                json!(format!("{live}/path[2]")),
            ),
            (
                "/tree/children/0/children/0/provenance/replaced",
                json!(format!("{owner}/i[2]")),
            ),
            (
                "/tree/children/0/children/0/provenance/mechanism",
                json!("cloneNode"),
            ),
        ] {
            let mut changed = report.clone();
            *changed.pointer_mut(pointer).expect("test field") = value;
            assert!(shipped_paths(&changed).is_err(), "{pointer}");
        }
        let mut reused = report.clone();
        reused["tree"]["children"].as_array_mut().expect("children").push(json!({
            "kind":"element","tag":"span","xpath":old,"shippedXpath":old,"attributes":{},"children":[]
        }));
        assert!(shipped_paths(&reused).is_err());
    }

    #[test]
    fn annotation_witness_needs_matching_owner_ordinal_and_text() {
        let owner = "/html[1]/body[1]/label[1]";
        let report = json!({
            "documentScripts":{"runtimeContainerCount":1},
            "tree":{"kind":"element","tag":"label","xpath":owner,"shippedXpath":owner,"attributes":{},
                "children":[{"kind":"text","value":"Name"},
                   {"kind":"element","tag":"span","attributes":{},"xpath":format!("{owner}/span[1]"),
                   "provenance":{"runtimeOnly":true,"runtimeOwner":owner,"runtimeAnnotation":true,"mechanism":"createElement","label":"runtime-created"},
                   "children":[{"kind":"text","value":"Hint"}]}]}
        });
        let (paths, count) = shipped_paths(&report).expect("bound annotation");
        assert_eq!((paths.len(), count), (1, 1));
        for (path, value) in [
            ("/tree/children/0/value", json!(" ")),
            ("/tree/children/1/tag", json!("button")),
            ("/tree/children/1/provenance/runtimeOwner", json!("foreign")),
            (
                "/tree/children/1/provenance/runtimeAnnotation",
                json!(false),
            ),
            ("/tree/children/1/xpath", json!(format!("{owner}/span[2]"))),
            (
                "/tree/children/1/attributes",
                json!({"onclick":"return true"}),
            ),
            ("/tree/children/1/children/0/kind", json!("element")),
            ("/tree/children/1/provenance/mechanism", json!("cloneNode")),
        ] {
            let mut bad = report.clone();
            *bad.pointer_mut(path).expect("pointer") = value;
            assert!(shipped_paths(&bad).is_err(), "{path}");
        }
    }

    #[test]
    fn runtime_container_evidence_is_bound_to_each_owner_path_and_count() {
        let owner = "/html[1]/body[1]/main[1]";
        let provenance = json!({"runtimeOnly":true,"runtimeOwner":owner,"mechanism":"innerHTML","label":"runtime-created"});
        let execution = json!({
            "documentScripts":{"runtimeContainerCount":2},
            "tree":{"kind":"element","tag":"main","xpath":owner,"shippedXpath":owner,
                "attributes":{},"children":[
                    {"kind":"element","tag":"p","attributes":{},"provenance":provenance,
                    "xpath":format!("{owner}/p[1]"),"children":[
                    {"kind":"element","tag":"code","attributes":{},"provenance":provenance,
                     "xpath":format!("{owner}/p[1]/code[1]"),"children":[{"kind":"text","value":"ok"}]}]}]}
        });
        let (shipped, count) = shipped_paths(&execution).expect("bound runtime children");
        assert_eq!(count, 2);
        assert_eq!(shipped.len(), 1);
        for (pointer, value) in [
            ("/documentScripts/runtimeContainerCount", json!(1)),
            (
                "/tree/children/0/children/0/provenance/runtimeOwner",
                json!("/html[1]/body[1]/main[2]"),
            ),
            (
                "/tree/children/0/children/0/provenance/mechanism",
                json!("cloneNode"),
            ),
            (
                "/tree/children/0/children/0/xpath",
                json!(format!("{owner}/p[1]/code[2]")),
            ),
            (
                "/tree/children/0/children/0/attributes",
                json!({"is":"custom-code"}),
            ),
            ("/tree/children/0/children/0/tag", json!("script")),
        ] {
            let mut changed = execution.clone();
            *changed.pointer_mut(pointer).expect("test path") = value;
            assert!(shipped_paths(&changed).is_err(), "{pointer}");
        }
        let mut changed = execution.clone();
        changed["tree"]["children"][0]["children"][0]["shippedXpath"] =
            json!("/html[1]/body[1]/code[1]");
        assert!(shipped_paths(&changed).is_err());
    }

    #[test]
    fn shipped_identity_requires_unique_paths_and_independent_owner_evidence() {
        let path = "/html[1]/head[1]/style[1]";
        let mut execution = json!({
            "tree":{"kind":"element","tag":"html","xpath":"/html[1]","shippedXpath":"/html[1]",
                "children":[{"kind":"element","tag":"style","xpath":path,"children":[]}]},
            "stylesheets":[{"kind":"style","ownerXpath":path,"initial":false,"status":"readable","cssText":""}]
        });
        let (paths, styles) = shipped_paths(&execution).expect("bound stylesheet");
        assert_eq!(styles, 1);
        assert!(!paths.contains_key(path));
        for (key, value) in [
            ("status", json!("unreadable")),
            ("initial", json!(true)),
            ("ownerXpath", json!("/elsewhere")),
            ("unsupportedReason", json!("unknown")),
            ("cssText", Value::Null),
        ] {
            let mut changed = execution.clone();
            changed["stylesheets"][0][key] = value;
            assert!(shipped_paths(&changed).is_err(), "{key}");
        }
        let duplicate = execution["stylesheets"][0].clone();
        execution["stylesheets"]
            .as_array_mut()
            .expect("sheets")
            .push(duplicate);
        assert!(shipped_paths(&execution).is_err());
        execution["tree"]["children"][0]["shippedXpath"] = json!("/html[1]");
        assert!(shipped_paths(&execution).is_err());
    }

    #[test]
    fn moved_elements_never_reuse_selector_results_from_their_previous_context() {
        let original = json!({"tag":"p","props":{},"style":[
            {"from":{"syntax":"stylesheet"},"property":"color"},
            {"from":{"syntax":"inline"},"property":"width"}],
            "unresolvedStyle":[{"syntax":"stylesheet"},{"syntax":"inline"}]});
        let mut live =
            json!({"tag":"p","props":{"data-dui-execution-xpath":literal(json!("/p[1]"))}});
        copy_static_document_evidence(
            &mut live,
            &[("/p[2]".into(), &original)].into(),
            &[("/p[1]", "/p[2]")].into(),
            false,
        );
        assert_eq!(live["style"], json!([original["style"][1]]));
        assert_eq!(
            live["unresolvedStyle"],
            json!([original["unresolvedStyle"][1]])
        );
    }

    #[test]
    fn removed_opaque_inline_styles_cannot_supply_declarations() {
        let original = json!({"tag":"div","props":{"style":{"kind":"opaque","text":"unknown"}},
            "style":[{"from":{"syntax":"inline"},"property":"width"}],
            "unresolvedStyle":[{"syntax":"inline"}]});
        for stable in [true, false] {
            let mut live =
                json!({"tag":"div","props":{"data-dui-execution-xpath":literal(json!("/div[1]"))}});
            copy_static_document_evidence(
                &mut live,
                &[("/div[1]".into(), &original)].into(),
                &[("/div[1]", "/div[1]")].into(),
                stable,
            );
            assert!(live.get("style").is_none());
            assert!(live.get("unresolvedStyle").is_none());
        }
    }

    #[test]
    fn markup_cannot_mark_a_dialog_modal() {
        let node = json!({
            "kind":"element", "tag":"dialog", "xpath":"/dialog[1]",
            "attributes":{"open":"", "data-dui-dialog-modal":"true", "DATA-DUI-DIALOG-MODAL":"true"}
        });
        let mut next_id = 0;
        let converted = convert_node(
            &node,
            &mut next_id,
            None,
            "https://dui.local/",
            &Default::default(),
            &Default::default(),
            &Default::default(),
        )
        .expect("converted element");
        let props = converted["props"].as_object().expect("props");
        assert!(props.contains_key("open"));
        assert!(
            !props
                .keys()
                .any(|name| name.eq_ignore_ascii_case(DIALOG_MODAL_PROP))
        );
    }

    #[test]
    fn popover_open_requires_boolean_worker_evidence() {
        let convert = |popover: Value| {
            let node = json!({
                "kind":"element", "tag":"div", "xpath":"/div[1]", "popover":popover,
                "attributes":{
                    "popover":"",
                    "data-dui-popover-open":"spoofed",
                    "DATA-DUI-POPOVER-OPEN":"also-spoofed",
                    "data-user-note":"kept"
                }
            });
            let mut next_id = 0;
            convert_node(
                &node,
                &mut next_id,
                None,
                "https://dui.local/",
                &Default::default(),
                &Default::default(),
                &Default::default(),
            )
            .expect("converted element")["props"]
                .as_object()
                .expect("props")
                .clone()
        };
        for (open, expected) in [(true, "true"), (false, "false")] {
            let props = convert(json!({"open":open}));
            assert_eq!(
                props[POPOVER_OPEN_PROP],
                literal(Value::String(expected.into()))
            );
            assert_eq!(props["data-user-note"], literal(json!("kept")));
            assert!(!props.contains_key("DATA-DUI-POPOVER-OPEN"));
        }
        for invalid in [
            Value::Null,
            json!({}),
            json!({"open":null}),
            json!({"open":"true"}),
            json!({"open":1}),
        ] {
            let props = convert(invalid);
            assert_eq!(
                props[POPOVER_OPEN_PROP],
                literal(Value::String("unknown".into()))
            );
            assert!(!props.contains_key("DATA-DUI-POPOVER-OPEN"));
            assert_eq!(props["data-user-note"], literal(json!("kept")));
        }
        let missing_evidence = json!({
            "kind":"element", "tag":"div", "xpath":"/div[1]",
            "attributes":{"popover":""}
        });
        let mut next_id = 0;
        let props = convert_node(
            &missing_evidence,
            &mut next_id,
            None,
            "https://dui.local/",
            &Default::default(),
            &Default::default(),
            &Default::default(),
        )
        .expect("converted element")["props"]
            .as_object()
            .expect("props")
            .clone();
        assert_eq!(
            props[POPOVER_OPEN_PROP],
            literal(Value::String("unknown".into()))
        );
    }

    #[test]
    fn scroll_props_require_complete_bounded_worker_evidence() {
        let convert = |scroll: Value| {
            let node = json!({
                "kind":"element", "tag":"div", "xpath":"/div[1]", "scroll":scroll,
                "attributes":{
                    "data-dui-scroll-left":"90", "DATA-DUI-SCROLL-TOP":"91",
                    "data-dui-scroll-max-left":"92", "data-dui-scroll-max-top":"93",
                    "data-user-note":"kept"
                }
            });
            let mut next_id = 0;
            let mut element = convert_node(
                &node,
                &mut next_id,
                None,
                "https://dui.local/",
                &Default::default(),
                &Default::default(),
                &Default::default(),
            )
            .expect("converted element");
            let original = json!({"tag":"div","props":{
                "data-user-note":literal(json!("kept")),
                "DATA-DUI-SCROLL-TOP":literal(json!("99"))
            }});
            copy_static_document_evidence(
                &mut element,
                &[("/div[1]".into(), &original)].into(),
                &[("/div[1]", "/div[1]")].into(),
                true,
            );
            let props = element["props"].as_object().expect("props");
            assert_eq!(props["data-user-note"], literal(json!("kept")));
            assert!(!props.contains_key("DATA-DUI-SCROLL-TOP"));
            props.clone()
        };
        let valid = json!({"left":0,"top":1.5,"maxLeft":0,"maxTop":2});
        let props = convert(valid);
        for ((_, key), value) in SCROLL_STATE_PROPS.into_iter().zip(["0", "1.5", "0", "2"]) {
            assert_eq!(props[key], literal(json!(value)));
        }
        for invalid in [
            Value::Null,
            json!({"left":1,"top":2,"maxLeft":1}),
            json!({"left":0,"top":0,"maxLeft":1,"maxTop":2}),
            json!({"left":0,"top":1,"maxLeft":-1,"maxTop":2}),
            json!({"left":-1,"top":1,"maxLeft":1,"maxTop":2}),
            json!({"left":1,"top":1,"maxLeft":0,"maxTop":2}),
            json!({"left":0,"top":3,"maxLeft":0,"maxTop":2}),
            json!({"left":0,"top":"1","maxLeft":0,"maxTop":2}),
        ] {
            assert!(
                !convert(invalid)
                    .keys()
                    .any(|name| reserved_scroll_prop(name))
            );
        }
    }

    fn screens_model(screens: &[(&str, &str)]) -> SourceModel {
        let location = json!({"file":"src/app.ts","line":1,"column":1,"start":0,"end":1});
        let screens: Vec<Value> = screens
            .iter()
            .enumerate()
            .map(|(index, (route, component))| {
                json!({"id":format!("s{index}"),"name":route,"route":route,"component":component,"origin":"syntax","location":location})
            })
            .collect();
        let Ok(model) = serde_json::from_value(json!({
            "schemaVersion":1,
            "extractor":{"name":"test","version":"0"},
            "files":[],"screens":screens,"components":[],"motion":[],"itemSchemas":[],
            "tokens":[],"edges":[],"diagnostics":[],"mockValues":[]
        })) else {
            panic!("test source model is schema-v1")
        };
        model
    }

    #[test]
    fn executed_projection_keeps_only_selected_tree_and_preserves_source_facts() {
        let mut model = screens_model(&[("/", "home"), ("/detail", "detail")]);
        let location = json!({"file":"src/app.ts","line":1,"column":1,"start":0,"end":1});
        for id in ["home", "detail"] {
            model.components.push(serde_json::from_value(json!({
                "id":id, "name":format!("Page {id}"), "location":location,
                "root":{"kind":"fragment","id":format!("root-{id}"),"location":location,"children":[]}
            })).expect("fixture component"));
        }
        for path in ["a.ts", "src/app.ts"] {
            model.files.push(sm::SourceFile {
                path: path.to_owned(),
                language: sm::Language::Html,
                sha256: "1".repeat(64),
                imports: Vec::new(),
            });
        }
        model.diagnostics.push(sm::Diagnostic {
            code: "existing".into(),
            message: "preserve".into(),
            location: None,
        });
        let execution = json!({
            "tree":{"kind":"element","tag":"html","children":[{"kind":"element","tag":"body","children":[
                {"kind":"text","value":"detail text"},{"kind":"element","tag":"script"}
            ]}]}, "settled":false, "completedWithoutFatalError":true, "settle":{"pendingTimers":2},
            "measurementReads":{"pendingResizes":1}
        });
        let converted = model_with_executed_root(
            &model,
            "detail",
            &execution,
            None,
            "https://example.test/",
            true,
        )
        .expect("executed projection");
        assert_eq!(converted.screens, model.screens);
        assert_eq!(converted.components.len(), 1);
        assert_eq!(converted.components[0].name, "Page detail");
        let Node::Fragment(root) = &converted.components[0].root else {
            panic!("expected static fragment")
        };
        assert_eq!(root.id, "root-detail");
        assert_eq!(root.children.len(), 1);
        assert!(matches!(root.children[0], Node::Text(_)));
        assert_eq!(
            converted
                .files
                .iter()
                .map(|file| file.path.as_str())
                .collect::<Vec<_>>(),
            ["a.ts", "browserless-dom.json", "src/app.ts"]
        );
        assert_eq!(
            converted
                .diagnostics
                .iter()
                .map(|d| d.code.as_str())
                .collect::<Vec<_>>(),
            [
                "existing",
                "browserless-execution",
                NEVER_SETTLED_TIME_DEPENDENT,
                LAYOUT_READ_UNKNOWN
            ]
        );
        let mut files = converted.files.clone();
        append_file_if_missing(&mut files, b"another tree");
        assert_eq!(files, converted.files);
        assert_eq!(model.components.len(), 2);
        assert_eq!(model.files.len(), 2);
        assert_eq!(model.diagnostics.len(), 1);
    }

    #[test]
    fn directory_index_keeps_its_base_for_relative_resources() {
        let component = "guide/start/index.html#document";
        let mut model = screens_model(&[("/guide/start/", component)]);
        model.screens[0].location.file = "guide/start/index.html".into();
        let mut options = ExecuteOptions::default();
        let mut execution = Map::new();
        for requested in [None, Some("/guide/start/")] {
            if requested.is_some() {
                options.route =
                    selected_route_for_component(&model, component, requested).expect("selected");
            }
            let (url, _) =
                execution_base_url(&options, &execution, &model, component).expect("url");
            assert_eq!(url, "https://dui.local/guide/start/");
            assert_eq!(
                url::Url::parse(&url)
                    .expect("base")
                    .join("sample.js")
                    .expect("asset")
                    .path(),
                "/guide/start/sample.js"
            );
        }
        execution.insert("routingMode".into(), json!("hash"));
        assert_eq!(
            execution_base_url(&options, &execution, &model, component)
                .expect("hash")
                .0,
            "https://dui.local/#/guide/start"
        );
        execution.clear();
        model.screens[0].location.file = "other/index.html".into();
        assert_eq!(
            execution_base_url(&options, &execution, &model, component)
                .expect("other")
                .0,
            "https://dui.local/guide/start"
        );
        options.base_url = Some("https://site.example/custom".into());
        assert_eq!(
            execution_base_url(&options, &execution, &model, component)
                .expect("explicit")
                .0,
            "https://site.example/custom"
        );
    }

    #[test]
    fn a_component_shared_by_several_routes_needs_an_explicit_route() {
        let model = screens_model(&[
            ("/icons/brands", "icons.ts#Icons"),
            ("/icons/flags", "icons.ts#Icons"),
            ("/home", "home.ts#Home"),
        ]);
        let Err(reason) = selected_route_for_component(&model, "icons.ts#Icons", None) else {
            panic!("a shared component does not identify one screen")
        };
        assert!(
            reason.starts_with("execution-input-missing:") && reason.contains("/icons/flags"),
            "{reason}"
        );
        assert_eq!(
            selected_route_for_component(&model, "icons.ts#Icons", Some("/icons/flags")),
            Ok(Some("/icons/flags".to_owned()))
        );
        assert!(selected_route_for_component(&model, "icons.ts#Icons", Some("/home")).is_err());
        assert_eq!(
            selected_route_for_component(&model, "home.ts#Home", None),
            Ok(Some("/home".to_owned()))
        );
    }

    #[test]
    fn a_bracketed_unquoted_font_url_does_not_hide_later_sheets() {
        let execution = json!({
            "stylesheets":[
                {"kind":"style","status":"readable",
                 "cssText":"@font-face{src:url(/f/G[wght].ttf) format('truetype');font-family:G}"},
                {"kind":"style","status":"readable","cssText":".a{text-align:center}"}
            ]
        });
        let Some((table, _)) = runtime_stylesheet_cascade(&execution, &Map::new()) else {
            panic!("sheets create the execution cascade")
        };
        assert!(
            table.unknown_sheets.is_empty(),
            "{:?}",
            table.unknown_sheets
        );
        assert_eq!(table.rules.len(), 1);
        assert_eq!(table.rules[0].selector, ".a");
        assert!(table.rules[0].match_limits.is_empty());
        assert_eq!(
            table.rules[0].declarations[0].from.location.file,
            "browserless-runtime-stylesheet/0001-style.css"
        );
    }

    #[test]
    fn missing_path_evidence_does_not_change_read_answers() {
        let mut reads = json!({"reads":[
            {"status":"unknown","xpath":"/old"},
            {"status":"unknown","xpath":"/current"},
            {"status":"known","xpath":"/old"},
            {"status":"unknown"}
        ]});
        let original = reads.clone();
        mark_absent_read_paths(
            &mut reads,
            &std::collections::BTreeMap::from([("id".into(), "/current".into())]),
        );
        let first = reads["reads"][0].as_object_mut().expect("first read");
        assert_eq!(
            first.remove("xpathAbsentFromSettledModel"),
            Some(json!(true))
        );
        assert_eq!(reads, original);
    }

    #[test]
    fn bounded_layout_report_prioritizes_unknown_reads_in_first_use_order() {
        let mut entries: Vec<_> = (0..300).map(|i| json!({"xpath":format!("/{i}")})).collect();
        let reads = json!({"reads":[
            {"status":"known","xpath":"/299"},
            {"status":"unknown","xpath":"/298"},
            {"status":"unknown","xpath":"/297"},
            {"status":"unknown","xpath":"/298"}
        ]});
        limit_measurement_evidence(&mut entries, &reads);
        assert_eq!(entries.len(), 256);
        assert_eq!(entries[0]["xpath"], "/298");
        assert_eq!(entries[1]["xpath"], "/297");
        assert_eq!(entries[2]["xpath"], "/0");
        assert_eq!(entries[255]["xpath"], "/253");
    }

    #[test]
    fn a_parse_that_runs_across_a_sheet_boundary_makes_those_sheets_unknown() {
        for first in [".a{color:red", "/* open", "@media print{.a{color:red}"] {
            let execution = json!({
                "stylesheets":[
                    {"kind":"style","status":"readable","cssText":first},
                    {"kind":"link","status":"readable","href":"/b.css","cssText":".b{text-align:center}"},
                    {"kind":"style","status":"readable","cssText":".c{color:blue}"}
                ]
            });
            let Some((table, _)) = runtime_stylesheet_cascade(&execution, &Map::new()) else {
                panic!("sheets create the execution cascade")
            };
            let positions: Vec<_> = table.unknown_sheets.iter().map(|s| s.position).collect();
            assert!(positions.starts_with(&[0, 1]), "{first}: {positions:?}");
            assert!(
                table
                    .unknown_sheets
                    .iter()
                    .all(|s| s.reason.starts_with("css-parse:")),
                "{first}"
            );
        }
        let balanced = json!({
            "stylesheets":[
                {"kind":"style","status":"readable","cssText":".a{color:red}"},
                {"kind":"style","status":"readable","cssText":".b{text-align:center}"}
            ]
        });
        let Some((table, _)) = runtime_stylesheet_cascade(&balanced, &Map::new()) else {
            panic!("sheets create the execution cascade")
        };
        assert!(table.unknown_sheets.is_empty());
    }

    #[test]
    fn unmodified_initial_style_uses_exact_document_text() {
        let execution = json!({
            "stylesheets":[{
                "kind":"style",
                "status":"readable",
                "initial":true,
                "runtimeModified":false,
                "cssText":".x { font-size: 12px; }",
                "initialText":".x { font-size:   12px; }"
            }]
        });
        let Some((table, _)) = runtime_stylesheet_cascade(&execution, &Map::new()) else {
            panic!("initial sheet creates the execution cascade")
        };
        assert_eq!(table.rules.len(), 1);
        assert_eq!(
            table.rules[0].declarations[0].from.text,
            "font-size:   12px;"
        );
    }

    #[test]
    fn a_read_remote_sheet_replaces_the_map_time_unread_marker() {
        let directory = tempfile::tempdir().expect("tempdir");
        let project = directory.path();
        std::fs::create_dir_all(project.join("dist")).expect("dist");
        std::fs::write(project.join("dist/index.html"), "<!doctype html>").expect("html");
        let remote = "https://fonts.example.invalid/f.css";
        let mut model: SourceModel = serde_json::from_value(json!({
            "schemaVersion":1,
            "extractor":{"name":"test","version":"0"},
            "files":[{"path":"src/test.tsx","language":"typescript","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}],
            "screens":[{"id":"route:/","name":"home","route":"/","component":"root","origin":"syntax",
                "location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1}}],
            "components":[{
                "id":"root","name":"root",
                "location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1},
                "root":{"kind":"text","id":"root@0","parts":[{"kind":"literal","value":"test"}],"location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1}}
            }],
            "documentStyle":{
                "externalStylesheets":[remote],
                "styleEvidence":[{
                    "screen":"route:/",
                    "observed":["stylesheet-link"],
                    "unreadableStylesheets":[{"href":remote,"reason":"external stylesheet rules are unavailable without fetching"}]
                }]
            }
        }))
        .expect("valid test source model");
        let execution = json!({
            "stylesheets":[
                {"kind":"link","status":"readable","initial":true,"media":"",
                 "href":remote,"resolvedHref":remote,"source":"remote-resource",
                 "cssText":"@font-face{font-family:A;src:url(a.woff2)}"}
            ]
        });
        apply_runtime_stylesheet_cascade(
            &mut model,
            &execution,
            project,
            &project.join("dist/index.html"),
            &Map::new(),
            1440.0,
            Some(920.0),
        );
        let document = model.document_style.as_ref().expect("document style");
        assert!(document.external_stylesheets.is_empty());
        let evidence = &document.style_evidence[0];
        assert!(evidence.unreadable_stylesheets.is_empty(), "{evidence:?}");
        assert_eq!(evidence.readable_stylesheets.len(), 1);
        assert_eq!(
            evidence.readable_stylesheets[0].href.as_deref(),
            Some(remote)
        );
        let table = model.built_css_cascade.as_ref().expect("runtime cascade");
        assert!(table.unknown_sheets.is_empty());
    }

    #[test]
    fn executed_sheets_replace_static_readable_evidence_and_report_failed_loads() {
        let directory = tempfile::tempdir().expect("tempdir");
        let project = directory.path();
        std::fs::create_dir_all(project.join("dist/assets")).expect("assets");
        std::fs::write(project.join("dist/index.html"), "<!doctype html>").expect("html");
        std::fs::write(project.join("dist/assets/app.css"), ".x{}").expect("css");
        let mut model: SourceModel = serde_json::from_value(json!({
            "schemaVersion":1,
            "extractor":{"name":"test","version":"0"},
            "files":[{"path":"src/test.tsx","language":"typescript","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}],
            "screens":[{"id":"route:/","name":"home","route":"/","component":"root","origin":"syntax",
                "location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1}}],
            "components":[{
                "id":"root","name":"root",
                "location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1},
                "root":{"kind":"text","id":"root@0","parts":[{"kind":"literal","value":"test"}],"location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1}}
            }],
            "documentStyle":{"styleEvidence":[{
                "screen":"route:/",
                "observed":["stylesheet-link"],
                "readableStylesheets":[{"file":"assets/app.css"}]
            }]}
        }))
        .expect("valid test source model");
        let execution = json!({
            "stylesheets":[
                {"kind":"link","status":"readable","initial":true,"media":"",
                 "href":"/assets/app.css","resolvedHref":"https://dui.local/assets/app.css",
                 "file":project.join("dist/assets/app.css").to_string_lossy(),
                 "cssText":".x{}"},
                {"kind":"link","status":"failed","initial":true,"media":"print",
                 "href":"/assets/face.ttf","resolvedHref":"https://dui.local/assets/face.ttf",
                 "contentType":"font/ttf",
                 "reason":"stylesheet https://dui.local/assets/face.ttf is served as font/ttf, not text/css"}
            ]
        });
        apply_runtime_stylesheet_cascade(
            &mut model,
            &execution,
            project,
            &project.join("dist/index.html"),
            &Map::new(),
            1440.0,
            Some(920.0),
        );
        let document = model.document_style.as_ref().expect("document style");
        let evidence = &document.style_evidence[0];
        assert_eq!(
            evidence.readable_stylesheets,
            vec![sm::ReadableStylesheet {
                href: Some("https://dui.local/assets/app.css".into()),
                file: Some("dist/assets/app.css".into()),
                cascade_file: Some("browserless-runtime-stylesheet/0000-link.css".into()),
                source_start: None,
                source_end: None,
            }],
            "the executed document's sheet replaces the static entry"
        );
        assert!(
            evidence.unreadable_stylesheets.is_empty(),
            "a failed load is not incomplete evidence: {evidence:?}"
        );
        let table = model.built_css_cascade.as_ref().expect("runtime cascade");
        assert!(table.unknown_sheets.is_empty());
        let failed: Vec<_> = model
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.code == "stylesheet-load-failed")
            .collect();
        assert_eq!(failed.len(), 1);
        assert!(
            failed[0]
                .message
                .contains("https://dui.local/assets/face.ttf")
        );
        assert!(failed[0].message.contains("font/ttf"));
    }

    #[test]
    fn unreadable_sheets_become_positioned_unknown_candidates() {
        let execution = json!({
            "stylesheets":[
                {"kind":"link","status":"unreadable","media":"print",
                 "href":"https://styles.example.invalid/a.css",
                 "reason":"stylesheet link does not resolve"},
                {"kind":"link","status":"failed","media":"",
                 "href":"https://styles.example.invalid/b.css"},
                {"kind":"link","status":"unreadable","disabled":true,"media":"",
                 "href":"https://styles.example.invalid/c.css"},
                {"kind":"style","status":"unreadable","media":"(max-width: 600px)",
                 "reason":"no CSSOM sheet"},
                {"kind":"style","status":"readable","cssText":".x { color: red; }"},
                {"kind":"style","status":"readable",
                 "unsupportedReason":"@import in a runtime stylesheet cannot be resolved",
                 "media":"(min-width: 10px)",
                 "cssText":".y { color: blue; }"}
            ]
        });
        let Some((table, _)) = runtime_stylesheet_cascade(&execution, &Map::new()) else {
            panic!("sheets create the execution cascade")
        };
        // Readable rules still enter the table, including the readable part of a sheet
        // whose import is unknown.
        assert_eq!(table.rules.len(), 2);
        let unknown: Vec<_> = table
            .unknown_sheets
            .iter()
            .map(|sheet| (sheet.position, sheet.when.len()))
            .collect();
        // The failed and the disabled sheet contribute no rules. A link whose load is
        // still pending and a sheet with a pending import are not bounded by `media`.
        assert_eq!(unknown, vec![(0, 0), (3, 1), (5, 0)]);
        assert_eq!(
            table.unknown_sheets[0].href.as_deref(),
            Some("https://styles.example.invalid/a.css")
        );
        assert!(table.match_limits.is_empty());
    }

    #[test]
    fn stylesheet_imports_resolve_through_the_remote_resources_the_executor_received() {
        let sheet = url::Url::parse("https://dui.local/assets/app.css").expect("sheet url");
        let remote = json!({
            "https://fonts.example.invalid/fonts.css": {
                "status": "fetched", "contentType": "text/css; charset=utf-8",
                "finalUrl": "https://fonts.example.invalid/v2/fonts.css",
                "body": "@import \"nested.css\";@font-face{font-family:A;src:url(a.woff2)}"
            },
            "https://fonts.example.invalid/v2/nested.css": {
                "status": "fetched", "contentType": "text/css",
                "body": "@font-face{font-family:B;src:url(b.woff2)}"
            },
            "https://cdn.example.invalid/rules.css": {
                "status": "fetched", "contentType": "text/css", "body": ".x{color:red}"
            },
            "https://cdn.example.invalid/image.css": {
                "status": "fetched", "contentType": "image/png", "body": ""
            },
            "https://cdn.example.invalid/plain.css": {
                "status": "fetched", "contentType": "text/plain", "body": "", "stylesheetRefused": true
            },
            "https://cdn.example.invalid/absent.css": {
                "status": "fetched", "contentType": null, "body": "", "stylesheetRefused": false
            },
            "https://cdn.example.invalid/empty.css": {
                "status": "fetched", "contentType": "", "body": "", "stylesheetRefused": false
            },
            "https://cdn.example.invalid/unknown.css": {
                "status": "fetched", "contentType": "application/x-unknown-content-type", "body": "", "stylesheetRefused": false
            },
            "https://cdn.example.invalid/offline.css": {
                "status": "unavailable", "reason": "offline: the remote resource cache has no copy"
            }
        });
        let remote = remote.as_object().expect("remote map");
        let gap = |css: &str| runtime_sheet_import_gap(Some(&sheet), "sheet.css", css, remote, 0);
        // A fetched font-only import (and its own import, resolved against its final URL)
        // contributes no cascade rule.
        assert_eq!(
            gap("@import \"https://fonts.example.invalid/fonts.css\";.x{color:red}"),
            None
        );
        // A browser refuses a declared cross-origin non-CSS response: no rules.
        assert_eq!(
            gap("@import url(https://cdn.example.invalid/image.css);"),
            None
        );
        assert_eq!(
            gap("@import url(https://cdn.example.invalid/plain.css);"),
            None
        );
        // Untyped responses are not proven refusals because Chrome still applies them,
        // so they leave the owning sheet unknown with their precise reason.
        for (url, expected_label) in [
            ("https://cdn.example.invalid/absent.css", "no content type"),
            (
                "https://cdn.example.invalid/empty.css",
                "empty content type",
            ),
            (
                "https://cdn.example.invalid/unknown.css",
                "application/x-unknown-content-type",
            ),
        ] {
            let reason = gap(&format!("@import url({url});"))
                .unwrap_or_else(|| panic!("{url} must leave the owning sheet unknown"));
            assert!(
                reason.contains("content type is not proven") && reason.contains(expected_label),
                "{url}: {reason}"
            );
        }
        assert!(
            gap("@import \"https://cdn.example.invalid/rules.css\";")
                .is_some_and(|reason| reason.contains("does not place"))
        );
        assert!(
            gap("@import \"https://cdn.example.invalid/offline.css\";")
                .is_some_and(|reason| reason.contains("offline"))
        );
        // Unread imports, remote or local, stay unresolved.
        assert!(gap("@import \"https://elsewhere.example.invalid/x.css\";").is_some());
        assert!(gap("@import \"./missing.css\";.x{color:red}").is_some());
        assert_eq!(
            gap("/* @import is not a statement here */.x{color:red}"),
            None
        );
    }

    #[test]
    fn screen_font_evidence_follows_settled_media_and_load_outcome() {
        let cases = [
            (
                "selected dark preference applies",
                "readable",
                "(prefers-color-scheme:dark)",
                sm::FontFaceScreenApplicability::Applies,
            ),
            (
                "opposite preference excludes the sheet",
                "readable",
                "(prefers-color-scheme:light)",
                sm::FontFaceScreenApplicability::DoesNotApply,
            ),
            (
                "a print sheet whose executed load handler made it screen-applicable",
                "readable",
                "",
                sm::FontFaceScreenApplicability::Applies,
            ),
            (
                "a print-only sheet with no handler",
                "readable",
                "print",
                sm::FontFaceScreenApplicability::DoesNotApply,
            ),
            (
                "a sheet whose load outcome is unknown",
                "unreadable",
                "",
                sm::FontFaceScreenApplicability::Unknown,
            ),
        ];
        for (label, status, media, applicability) in cases {
            let directory = tempfile::tempdir().expect("tempdir");
            let project = directory.path();
            std::fs::create_dir_all(project.join("dist")).expect("dist");
            std::fs::write(project.join("dist/index.html"), "<!doctype html>").expect("html");
            let remote = "https://styles.example.invalid/face.css";
            let mut model: SourceModel = serde_json::from_value(json!({
                "schemaVersion":1,
                "extractor":{"name":"test","version":"0"},
                "files":[{"path":"src/test.tsx","language":"typescript","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}],
                "screens":[{"id":"route:/","name":"home","route":"/","component":"root","origin":"syntax",
                    "location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1}}],
                "components":[{
                    "id":"root","name":"root",
                    "location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1},
                    "root":{"kind":"text","id":"root@0","parts":[{"kind":"literal","value":"test"}],"location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1}}
                }],
                "documentStyle":{"fontFaces":[{
                    "id":format!("{remote}#font-face-0"),
                    "family":"Evidence Face",
                    "stylesheet":remote,
                    "sources":[{"kind":"external","url":"https://styles.example.invalid/face.woff2"}],
                    "origin":"syntax",
                    "location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1}
                }]}
            }))
            .expect("valid test source model");
            let execution = json!({
                "preferredColorScheme":"dark",
                "stylesheets":[{
                    "kind":"link","status":status,"initial":true,"media":media,
                    "href":remote,"resolvedHref":remote,
                    "reason":"offline: the remote resource cache has no copy",
                    "cssText":"@font-face{font-family:Evidence Face;src:url(face.woff2)}"
                }]
            });
            apply_runtime_stylesheet_cascade(
                &mut model,
                &execution,
                project,
                &project.join("dist/index.html"),
                &Map::new(),
                1440.0,
                Some(920.0),
            );
            let faces = &model
                .document_style
                .as_ref()
                .expect("document style")
                .font_faces;
            assert_eq!(faces.len(), 1, "{label}: the font fact stays in the model");
            assert_eq!(
                faces[0]
                    .screen_evidence
                    .as_ref()
                    .map(|evidence| evidence.status),
                Some(applicability),
                "{label}"
            );
            assert_eq!(
                model
                    .diagnostics
                    .iter()
                    .any(|diagnostic| diagnostic.code == "screen-font-evidence-unknown"),
                applicability == sm::FontFaceScreenApplicability::Unknown,
                "{label}: diagnostic state"
            );
            let table = model.built_css_cascade.as_ref().expect("runtime cascade");
            if status == "unreadable" {
                assert_eq!(table.unknown_sheets.len(), 1, "{label}");
            } else {
                assert!(table.unknown_sheets.is_empty(), "{label}");
            }
        }
    }

    #[test]
    fn settled_media_from_executed_sheet_events_is_a_fact_not_an_unknown() {
        let execution = json!({
            "stylesheets": [
                {"kind":"link","status":"readable","media":"",
                 "href":"https://fonts.example.invalid/f.css",
                 "cssText":"@font-face{font-family:A;src:url(a.woff2)}"},
                {"kind":"link","status":"readable","media":"print",
                 "href":"https://cdn.example.invalid/r.css",
                 "cssText":".x{color:red}"},
                {"kind":"style","status":"readable","cssText":".y{color:blue}"}
            ]
        });
        let Some((table, _)) = runtime_stylesheet_cascade(&execution, &Map::new()) else {
            panic!("sheets create the execution cascade")
        };
        // The first link's handler ran in the worker and removed `media`; the second stayed
        // print-only. Neither fact is an unknown sheet. The cascade still contains the
        // print-bound rule so media evaluation can answer no without guessing.
        assert!(
            table.unknown_sheets.is_empty(),
            "{:?}",
            table.unknown_sheets
        );
        assert_eq!(table.rules.len(), 2);
    }

    #[test]
    fn inline_style_uses_css_declarations_without_reinterpreting_units() {
        let style = inline_style(
            "margin-top: 12px; background-image: url('data:image/svg+xml;a;b'); opacity: 0.5; width: 12",
        )
        .expect("inline style object");
        let properties = style["properties"].as_object().expect("properties");
        assert_eq!(properties["margin-top"]["value"], json!("12px"));
        assert_eq!(
            properties["background-image"]["value"],
            json!("url('data:image/svg+xml;a;b')")
        );
        assert_eq!(properties["opacity"]["value"], json!("0.5"));
        assert_eq!(properties["width"]["value"], json!("12"));
    }

    #[test]
    fn fallback_label_states_the_failure_and_static_provenance() {
        let mut expanded = json!({"schemaVersion":1});
        label_fallback(&mut expanded, "execution-test-failure");
        let diagnostic = expanded["diagnostics"]
            .as_array()
            .and_then(|items| items.last())
            .expect("fallback diagnostic");
        assert_eq!(diagnostic["code"], "execution-failed");
        assert!(
            diagnostic["message"]
                .as_str()
                .is_some_and(|message| message.contains("execution-test-failure")
                    && message.contains("static expansion"))
        );
    }

    #[test]
    fn location_for_falls_back_when_source_map_file_is_not_in_model_files() {
        let model_files = std::collections::BTreeSet::from(["src/App.tsx"]);
        let in_model = json!({
            "original": {"file": "/project/src/App.tsx", "line": 12, "column": 4}
        });
        let external = json!({
            "original": {"file": "/project/node_modules/pkg/index.js", "line": 99, "column": 1}
        });
        assert_eq!(
            location_for(
                in_model.as_object(),
                Some(Path::new("/project")),
                &model_files
            )["file"],
            "src/App.tsx"
        );
        assert_eq!(
            location_for(
                external.as_object(),
                Some(Path::new("/project")),
                &model_files
            )["file"],
            "browserless-dom.json"
        );
    }

    #[test]
    fn exact_json_parser_preserves_float_bits() {
        let input = r#"{"escaped":"a\n\uD83D\uDE00","float":0.9793420045906657,"integer":42}"#;
        let Some(value) = parse_exact_json_value(input.as_bytes()) else {
            panic!("cache json parses")
        };
        assert_eq!(
            value["float"].as_f64().map(f64::to_bits),
            Some(0x3fef56c50b2a1c99)
        );
        assert_eq!(value["escaped"].as_str(), Some("a\n😀"));
        assert_eq!(value["integer"].as_u64(), Some(42));
    }

    #[test]
    fn dependency_checks_reject_stale_changed_and_newly_written_chunks() {
        let dir = tempfile::tempdir().expect("dir");
        let script = dir.path().join("entry.js");
        fs::write(&script, "old").expect("script");
        let mut paths = BTreeSet::from(["entry.js".to_string()]);
        let before = hash_execution_dependencies(dir.path(), &paths).expect("hash");
        let time = dependency_time(before.keys().next().expect("entry")).expect("mtime");
        assert!(!build_after_edit(time, before.keys()));
        assert!(build_after_edit(time - 1, before.keys()));
        assert!(stable_dependencies(&before, &before, time));
        fs::write(dir.path().join("lazy.js"), "chunk").expect("chunk");
        paths.insert("lazy.js".to_string());
        let lazy = hash_execution_dependencies(dir.path(), &paths).expect("lazy");
        assert!(!stable_dependencies(&before, &lazy, 0));
        assert!(stable_dependencies(&before, &lazy, u128::MAX));
        fs::write(&script, "new").expect("rewrite");
        let changed = hash_execution_dependencies(dir.path(), &paths).expect("changed");
        assert!(!stable_dependencies(&before, &changed, u128::MAX));
        fs::remove_file(script).expect("remove");
        assert!(hash_execution_dependencies(dir.path(), &paths).is_none());
    }

    #[test]
    fn executed_cache_identity_names_the_running_build() {
        let Some(identity) = executable_identity() else {
            panic!("the test executable has metadata")
        };
        assert_eq!(identity["duiVersion"].as_str(), Some(env!("DUI_VERSION")));
        assert!(identity["bytes"].as_u64().is_some_and(|bytes| bytes > 0));
        assert!(identity["modifiedNanos"].as_str().is_some());
    }

    #[test]
    fn executed_cache_prune_evicts_least_recently_used_entries() {
        let Ok(dir) = tempfile::tempdir() else {
            panic!("temporary directory")
        };
        let base = std::time::UNIX_EPOCH + Duration::from_secs(1_000_000);
        let mut paths = Vec::new();
        for (index, name) in ["old", "middle", "new"].iter().enumerate() {
            let path = dir.path().join(format!("{name}.json"));
            let Ok(file) = fs::File::create(&path) else {
                panic!("cache entry")
            };
            let Ok(()) = file.set_len(10) else {
                panic!("cache entry size")
            };
            let Ok(()) = file.set_modified(base + Duration::from_secs(index as u64)) else {
                panic!("cache entry time")
            };
            paths.push(path);
        }
        let other = dir.path().join("note.txt");
        let Ok(()) = fs::write(&other, vec![0u8; 100]) else {
            panic!("non-cache file")
        };
        // The oldest entry is the one just written: it is kept even though it is the oldest.
        prune_executed_cache(dir.path(), &paths[0], 15);
        assert!(paths[0].exists());
        assert!(!paths[1].exists());
        assert!(paths[2].exists());
        assert!(other.exists());
    }

    #[test]
    fn url_rewriting_is_limited_to_the_execution_origin() {
        assert_eq!(
            rewrite_url_value("https://dui.local/images/a.png", "https://dui.local/"),
            "/images/a.png"
        );
        assert_eq!(
            rewrite_url_value("https://example.invalid/images/a.png", "https://dui.local/"),
            "https://example.invalid/images/a.png"
        );
    }

    #[test]
    fn state_layers_default_under_the_declared_state_and_reads_execution_overlay() {
        let inputs = json!({
            "defaultState":"anonymous",
            "states":{
                "default":{"environment":{"storage":{"theme":"dark"},"resources":{"https://dui.local/a":"failed"}},"execution":{"storage":{"lang":"ko"}}},
                "anonymous":{"environment":{"resources":{"https://dui.local/b":{"body":{"ok":true}}}},"execution":{"url":"/login","bootData":{"hydration":{"x":1}}}}
            }
        });
        let (_selected, _environment, execution) = execution_overlay(Some(&inputs), None);
        assert_eq!(execution.get("url"), Some(&json!("/login")));
        let (_name, state) = worker_state(Some(&inputs), None);
        assert_eq!(state["environment"]["storage"]["theme"], json!("dark"));
        assert_eq!(state["environment"]["storage"]["lang"], json!("ko"));
        assert_eq!(state["hydration"], json!({"x":1}));
    }

    #[test]
    fn html_script_start_tags_parses_bare_gt_ampersand_and_svg_sprites() {
        let html = concat!(
            "<!doctype html><html lang=\"en\"><head>",
            "<title>App & Docs</title>",
            "<script type=\"module\" crossorigin src=\"/assets/index.js\"></script>",
            "<link rel=\"stylesheet\" crossorigin href=\"/assets/index.css\">",
            "</head><body>",
            "<svg xmlns=\"http://www.w3.org/2000/svg\" style=\"display: none;\">",
            "<defs><symbol id=\"a\"><path d=\"M0 0\" fill=\"#fff\"/></symbol></defs></svg>",
            "<pre><code><span>&lt;div</span><span>></span><span>/></span></code></pre>",
            "<template><script src=\"/inert.js\"></script></template>",
            "</body></html>"
        );
        let tags = html_script_start_tags(html)
            .expect("valid HTML must parse completely")
            .tags;
        assert_eq!(
            tags,
            vec!["<script type=\"module\" crossorigin src=\"/assets/index.js\">"]
        );
    }

    #[test]
    fn html_script_start_tags_keep_order_and_origin_after_redundant_markers() {
        let src = concat!(
            "<!doctype html><main data-a data-a>",
            "<script src='/local.js'></script>",
            "<template><script src='hidden.js'></script></template>",
            "<script async src='https://example.invalid/app.js'></script></main>"
        );
        assert_eq!(
            html_script_start_tags(src).expect("ordered tags").tags,
            [
                "<script src='/local.js'>",
                "<script async src='https://example.invalid/app.js'>"
            ]
        );
        for suffix in [
            "<i data-a=1 data-a=2></i>",
            "<script src=a src=a></script>",
            "<div>",
        ] {
            assert!(html_script_start_tags(&format!("{src}{suffix}")).is_err());
        }
    }

    #[test]
    fn recovered_flow_and_class_errors_do_not_hide_or_reorder_scripts() {
        for markup in [
            "<section><span></unknown> </section>",
            "<svg class=first class=second></svg>",
        ] {
            let src = format!(
                "<script src=a></script>{markup}<base href='/app/'><script async src=b></script>"
            );
            let scripts = html_script_start_tags(&src).expect("ordered scripts");
            assert_eq!(scripts.tags, ["<script src=a>", "<script async src=b>"]);
            assert_eq!(scripts.base, Some((1, "/app/".to_owned())));
            for tail in ["<script src=a src=b></script>", "<section>", "<i class='"] {
                assert!(html_script_start_tags(&format!("{src}{tail}")).is_err());
            }
        }
    }

    #[test]
    fn html_script_start_tags_rejects_unparseable_tail() {
        let html = "<!doctype html><html><head><script type=\"module\" src=\"/a.js\"></script></head><body><div class=\"unclosed";
        let err = html_script_start_tags(html).expect_err("truncated HTML must fail");
        assert_eq!(err, "cannot parse HTML document completely");
    }

    #[test]
    fn a_proven_constituent_is_represented_by_its_exact_executed_container() {
        let directory = tempfile::tempdir().expect("tempdir");
        let project = directory.path();
        std::fs::create_dir_all(project.join("dist")).expect("dist");
        std::fs::write(project.join("dist/index.html"), "<!doctype html>").expect("html");
        let part = "@font-face{font-family:Contained;src:url(face.woff2)}\n";
        let rest = ".x{color:red}\n";
        let combined = format!("{part}{rest}");
        let part_sha = sha256_hex(part.as_bytes());
        let combined_sha = sha256_hex(combined.as_bytes());
        let mut model: SourceModel = serde_json::from_value(json!({
            "schemaVersion":1,
            "extractor":{"name":"test","version":"0"},
            "files":[{"path":"src/test.tsx","language":"typescript","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}],
            "screens":[{"id":"route:/","name":"home","route":"/","component":"root","origin":"syntax",
                "location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1}}],
            "components":[{
                "id":"root","name":"root",
                "location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1},
                "root":{"kind":"text","id":"root@0","parts":[{"kind":"literal","value":"test"}],"location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1}}
            }],
            "documentStyle":{
                "stylesheetContainers":[{
                    "stylesheet":"dist/assets/part.css",
                    "stylesheetSha256":part_sha,
                    "artifact":"dist/assets/combined.css",
                    "artifactSha256":combined_sha
                }],
                "fontFaces":[{
                    "id":"dist/assets/part.css#font-face-0",
                    "family":"Contained",
                    "stylesheet":"dist/assets/part.css",
                    "sources":[{"kind":"external","url":"https://fonts.example.test/contained.woff2"}],
                    "origin":"syntax",
                    "location":{"file":"dist/assets/part.css","line":1,"column":1,"start":0,"end":10}
                }]
            }
        }))
        .expect("valid test source model");
        let execution = json!({
            "stylesheets":[{
                "kind":"link","status":"readable","initial":true,"media":"",
                "href":"/assets/combined.css","resolvedHref":"https://dui.local/assets/combined.css",
                "cssText":combined
            }]
        });
        apply_runtime_stylesheet_cascade(
            &mut model,
            &execution,
            project,
            &project.join("dist/index.html"),
            &Map::new(),
            1440.0,
            Some(920.0),
        );
        let face = &model
            .document_style
            .as_ref()
            .expect("document style")
            .font_faces[0];
        assert_eq!(
            face.screen_evidence
                .as_ref()
                .map(|evidence| &evidence.status),
            Some(&sm::FontFaceScreenApplicability::Applies),
            "exact container bytes represent the proven constituent"
        );
    }

    #[test]
    fn inline_font_evidence_requires_the_exact_initial_owner_and_ordered_local_bytes() {
        let temp = tempfile::tempdir().expect("project");
        let root = temp.path();
        let dist = root.join("dist");
        let nested = dist.join("docs");
        fs::create_dir_all(&nested).expect("output");
        let html = nested.join("index.html");
        let first = b"wOF2first";
        let second = b"wOFFsecond";
        fs::write(dist.join("font.woff2"), first).expect("root font");
        fs::write(nested.join("font.woff"), second).expect("relative font");
        let css =
            "@font-face{font-family:Example;font-weight:600;src:url(/font.woff2),url(font.woff)}";
        let prefix = "<!doctype html><!-- 한 --><style>";
        let text = format!("{prefix}{css}</style><style>body{{color:black}}</style>");
        fs::write(&html, &text).expect("page");
        let file = "dist/docs/index.html";
        let loc = json!({"file":file,"line":1,"column":1,"start":prefix.len(),"end":prefix.len()+css.len()});
        let model:SourceModel=serde_json::from_value(json!({
            "schemaVersion":1,"extractor":{"name":"test","version":"0"},
            "files":[{"path":file,"language":"html","sha256":sha256_hex(text.as_bytes())}],
            "screens":[],"components":[],
            "documentStyle":{"fontFaces":[{
                "id":"font","family":"Example","weight":"600","stylesheet":file,
                "sources":[{"kind":"asset","path":"dist/font.woff2","asset":"asset-a.woff2","sha256":sha256_hex(first),"bytes":first.len()},
                {"kind":"asset","path":"dist/docs/font.woff","asset":"asset-b.woff","sha256":sha256_hex(second),"bytes":second.len()}],
                "origin":"syntax","location":loc
            }]}
        })).expect("model");
        let execution = json!({"input":{"root":dist,"html":html,"baseUrl":"https://dui.local/docs/"},"stylesheets":[{
            "kind":"style","initial":true,"usesDocumentUrl":true,"runtimeModified":false,"status":"readable",
            "sourceStartByte":prefix.len(),"sourceEndByte":prefix.len()+css.len(),
            "cssText":css,"initialText":css,"initialCssText":css
        }]});
        let status = |mut m: SourceModel, e: &Value| {
            annotate_screen_font_face_evidence(&mut m, e, root, &html, 390.0, Some(844.0));
            m.document_style.expect("doc").font_faces[0]
                .screen_evidence
                .as_ref()
                .expect("evidence")
                .status
        };
        use sm::FontFaceScreenApplicability::{Applies, DoesNotApply, Unknown};
        assert_eq!(status(model.clone(), &execution), Applies);
        for (key, value, expected) in [
            ("media", json!("print"), DoesNotApply),
            ("disabled", json!(true), DoesNotApply),
            ("media", json!("(min-width: 800px)"), DoesNotApply),
            ("initial", json!(false), Unknown),
            ("runtimeModified", json!(true), Unknown),
            ("usesDocumentUrl", json!(false), Unknown),
            ("sourceStartByte", json!(0), Unknown),
            ("initialText", json!("changed"), Unknown),
            ("cssText", json!(""), Unknown),
        ] {
            let mut other = execution.clone();
            other["stylesheets"][0][key] = value;
            assert_eq!(status(model.clone(), &other), expected, "{key}");
        }
        let mut mismatched = execution.clone();
        mismatched["input"]["html"] = json!(dist.join("font.woff2"));
        assert_eq!(status(model.clone(), &mismatched), Unknown);
        let mut wrong = model.clone();
        wrong.document_style.as_mut().expect("doc").font_faces[0]
            .location
            .start += 1;
        assert_eq!(status(wrong, &execution), Unknown);
        let mut reversed = model.clone();
        reversed.document_style.as_mut().expect("doc").font_faces[0]
            .sources
            .reverse();
        assert_eq!(status(reversed, &execution), Unknown);
        let mut other = model.clone();
        other.document_style.as_mut().expect("doc").font_faces[0].weight = Some("400".to_owned());
        assert_eq!(status(other, &execution), Unknown);
        let mut duplicate = model.clone();
        let twice = format!("{text}<style>{css}</style>");
        fs::write(&html, &twice).expect("second sheet");
        duplicate.files[0].sha256 = sha256_hex(twice.as_bytes());
        assert_eq!(status(duplicate, &execution), Unknown);
        assert_eq!(status(model.clone(), &execution), Unknown);
        fs::write(&html, &text).expect("restore");
        fs::write(dist.join("font.woff2"), b"changed").expect("changed font");
        assert_eq!(status(model.clone(), &execution), Unknown);
        #[cfg(unix)]
        {
            fs::write(root.join("outside.woff2"), first).expect("outside");
            fs::remove_file(dist.join("font.woff2")).expect("fixture");
            std::os::unix::fs::symlink(root.join("outside.woff2"), dist.join("font.woff2"))
                .expect("link");
            assert_eq!(status(model, &execution), Unknown);
        }
    }

    #[test]
    fn mounted_font_assets_require_the_bound_sheet_and_stay_within_the_build() {
        let project = tempfile::tempdir().expect("fixture");
        let root = project.path().join("dist");
        fs::create_dir_all(root.join("css")).expect("css");
        let sheet_file = root.join("css/page.css");
        fs::write(&sheet_file, b"").expect("sheet");
        fs::write(root.join("font.woff2"), b"font").expect("font");
        fs::write(project.path().join("font.woff2"), b"other").expect("other");
        let input = json!({"root":root,"baseUrl":"https://dui.local/ko/","assetPrefix":"/app/v3/"});
        let sheet =
            json!({"file":sheet_file,"resolvedHref":"https://dui.local/app/v3/css/page.css"});
        let path = |src| mounted_font_path(&input, project.path(), &sheet, None, src);
        assert_eq!(
            path("../font.woff2"),
            root.join("font.woff2").canonicalize().ok()
        );
        assert_eq!(path("/app/v3/font.woff2"), path("../font.woff2"));
        assert!(path("../../font.woff2").is_none());
        assert!(path("/font.woff2").is_none());
        assert!(path("https://other.invalid/app/v3/font.woff2").is_none());
        let wrong = json!({"file":sheet_file,"resolvedHref":"https://dui.local/css/page.css"});
        assert!(mounted_font_path(&input, project.path(), &wrong, None, "../font.woff2").is_none());
    }

    #[test]
    fn an_exact_font_rule_and_asset_in_executed_output_represents_the_face() {
        let directory = tempfile::tempdir().expect("tempdir");
        let project = directory.path();
        std::fs::create_dir_all(project.join("dist")).expect("dist");
        std::fs::create_dir_all(project.join("mirror")).expect("mirror");
        std::fs::write(project.join("dist/index.html"), "<!doctype html>").expect("html");
        let font_bytes = b"wOF2fixture";
        std::fs::write(project.join("mirror/font.woff2"), font_bytes).expect("font");
        let font_sha = sha256_hex(font_bytes);
        let css = "@font-face{font-family:Transform;unicode-range:U+00-FF,U+100-1FF;src:url(font.woff2) format(\"woff2\")}.compiled_class{color:red}";
        std::fs::write(project.join("mirror/sheet.css"), css).expect("sheet");
        let mut model: SourceModel = serde_json::from_value(json!({
            "schemaVersion":1,"extractor":{"name":"test","version":"0"},
            "files":[{"path":"src/test.tsx","language":"typescript","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}],
            "screens":[{"id":"route:/","name":"home","route":"/","component":"root","origin":"syntax","location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1}}],
            "components":[{"id":"root","name":"root","location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1},"root":{"kind":"text","id":"root@0","parts":[{"kind":"literal","value":"test"}],"location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1}}}],
            "documentStyle":{"fontFaces":[{
                "id":"owner#font-face-0","family":"Transform","unicodeRange":"U+00-FF, U+100-1FF",
                "stylesheet":"dist/assets/owner.css",
                "sources":[{"kind":"asset","path":"dist/assets/font.woff2","asset":"asset-test.woff2","sha256":font_sha,"bytes":11,"format":"woff2"}],
                "origin":"syntax","location":{"file":"dist/assets/owner.css","line":1,"column":1,"start":0,"end":10}
            }]}
        })).expect("valid test source model");
        let execution = json!({"stylesheets":[{
            "kind":"link","status":"readable","initial":true,"media":"",
            "href":"/sheet.css","resolvedHref":"https://dui.local/sheet.css",
            "file":project.join("mirror/sheet.css").to_string_lossy(),"cssText":css
        }]});
        apply_runtime_stylesheet_cascade(
            &mut model,
            &execution,
            project,
            &project.join("dist/index.html"),
            &Map::new(),
            1440.0,
            Some(920.0),
        );
        let face = &model
            .document_style
            .as_ref()
            .expect("document style")
            .font_faces[0];
        assert_eq!(
            face.screen_evidence
                .as_ref()
                .map(|evidence| &evidence.status),
            Some(&sm::FontFaceScreenApplicability::Applies)
        );
        // A static match cannot carry over to another public namespace merely
        // because the sheet and file happen to be present under the old path.
        let mut mounted = execution;
        mounted["input"] = json!({"root": project.join("mirror"), "baseUrl":"https://dui.local/", "assetPrefix":"/app/"});
        for (href, expected) in [
            (
                "https://dui.local/sheet.css",
                sm::FontFaceScreenApplicability::Unknown,
            ),
            (
                "https://dui.local/app/sheet.css",
                sm::FontFaceScreenApplicability::Applies,
            ),
        ] {
            mounted["stylesheets"][0]["resolvedHref"] = json!(href);
            annotate_screen_font_face_evidence(
                &mut model,
                &mounted,
                project,
                &project.join("dist/index.html"),
                1440.0,
                Some(920.0),
            );
            let faces = &model
                .document_style
                .as_ref()
                .expect("document style")
                .font_faces;
            assert_eq!(
                faces[0].screen_evidence.as_ref().map(|ev| &ev.status),
                Some(&expected)
            );
        }
    }

    #[test]
    fn executed_document_records_determinism_inputs_and_read_counts() {
        let directory = tempfile::tempdir().expect("tempdir");
        let execution = json!({
            "settledUrl": "https://dui.local/orders",
            "determinism": {
                "schemaVersion": 1,
                "fixedNow": 1735689600000_i64,
                "seed": 7743330_u32,
                "locale": "en-US",
                "timezone": "UTC",
                "clockReads": 3,
                "randomReads": 7
            }
        });
        let doc = executed_document(&execution, "https://dui.local/", directory.path())
            .expect("executed document");
        assert_eq!(
            doc.determinism,
            Some(sm::ExecutionDeterminismEvidence {
                schema_version: 1,
                fixed_now: 1735689600000,
                seed: 7743330,
                locale: "en-US".to_owned(),
                timezone: "UTC".to_owned(),
                clock_reads: 3,
                random_reads: 7,
            })
        );
    }
}
