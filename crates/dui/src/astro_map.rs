//! Astro static-site source models. The default path reads source files and the static build;
//! it never starts a browser, application server, or even the static loopback file server.
use crate::{Reply, analysis, archive, failure, replay::io};
use dui_core::source_model::{
    Component, DocumentElementFacts, Edge, Element, Expr, Language, Node, Screen, SourceFile,
    SourceModel, validate,
};
use dui_ports::SurfaceAdapter;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::{Mutex, OnceLock},
};

fn package_has_astro(project: &Path) -> bool {
    let Ok(bytes) = fs::read(project.join("package.json")) else {
        return false;
    };
    serde_json::from_slice::<Value>(&bytes).is_ok_and(|pkg| {
        crate::stacks::by_adapter("astro")
            .any(|stack| crate::stacks::package_declares_any(&pkg, &stack.packages, false))
    })
}

pub(crate) fn is_astro_project(project: &Path) -> bool {
    let has_config = crate::stacks::by_adapter("astro").any(|stack| {
        stack.detection.as_ref().is_some_and(|detection| {
            detection.config_prefixes.iter().any(|prefix| {
                detection
                    .config_extensions
                    .iter()
                    .any(|ext| project.join(format!("{prefix}.{ext}")).is_file())
            })
        })
    });
    let has_route_dir = crate::stacks::by_adapter("astro").any(|stack| {
        stack.detection.as_ref().is_some_and(|detection| {
            detection
                .route_dirs
                .iter()
                .any(|dir| project.join(dir).is_dir())
        })
    });
    (package_has_astro(project) || has_config) && has_route_dir
}

pub(crate) struct AstroExtraction {
    pub(crate) model: SourceModel,
    routes: Vec<Value>,
    pub(crate) source_state: Value,
    assets: Vec<dui_lang_html::MediaAsset>,
}

pub(crate) fn extract(
    project: &Path,
    source_state: Option<&Value>,
) -> Result<AstroExtraction, (u8, Value)> {
    let work = tempfile::tempdir().map_err(io)?;
    let script = work.path().join("astro-model.mjs");
    fs::write(
        &script,
        include_str!(concat!(env!("OUT_DIR"), "/vite/astro-model.mjs")),
    )
    .map_err(io)?;
    let state_path = source_state
        .map(|state| {
            let path = work.path().join("source-state.json");
            fs::write(&path, serde_json::to_vec(state).map_err(io)?).map_err(io)?;
            Ok::<PathBuf, (u8, Value)>(path)
        })
        .transpose()?;
    let mut command = Command::new("node");
    command.arg(&script).arg(project);
    if let Some(path) = state_path {
        command.arg(path);
    }
    let output = command.output().map_err(io)?;
    if !output.status.success() {
        return Err(failure(3, &String::from_utf8_lossy(&output.stderr)));
    }
    let extracted: Value =
        serde_json::from_slice(&output.stdout).map_err(|e| failure(3, &e.to_string()))?;
    let model_json = extracted
        .get("model")
        .cloned()
        .ok_or_else(|| failure(3, "Astro extraction did not produce a source model"))?;
    let model_text = serde_json::to_string_pretty(&model_json).map_err(io)?;
    let mut model = SourceModel::from_json(&model_text).map_err(|errors| {
        failure(
            3,
            &format!(
                "invalid Astro source model: {}",
                errors
                    .iter()
                    .map(|error| format!("{}: {}", error.pointer, error.message))
                    .collect::<Vec<_>>()
                    .join("; ")
            ),
        )
    })?;
    let routes = extracted["routes"]
        .as_array()
        .cloned()
        .ok_or_else(|| failure(3, "Astro extraction did not produce routes"))?;
    if routes.is_empty() {
        return Err(failure(3, "Astro static build contains no HTML routes"));
    }
    let source_state = extracted
        .get("sourceState")
        .cloned()
        .filter(|state| state.is_object())
        .ok_or_else(|| {
            failure(
                3,
                "Astro extraction did not produce source invalidation state",
            )
        })?;
    let assets =
        attach_static_html_evidence(project, &mut model).map_err(|error| failure(3, &error))?;
    Ok(AstroExtraction {
        model,
        routes,
        source_state,
        assets,
    })
}

type StaticElementExactKey = (String, u32, u32, u32, u32, String);
type StaticElementLineKey = (String, u32, u32, String);

fn static_element_exact_key(element: &Element) -> StaticElementExactKey {
    (
        element.location.file.clone(),
        element.location.line,
        element.location.column,
        element.location.start,
        element.location.end,
        element.tag.to_ascii_lowercase(),
    )
}

fn static_element_line_key(element: &Element) -> StaticElementLineKey {
    (
        element.location.file.clone(),
        element.location.line,
        element.location.column,
        element.tag.to_ascii_lowercase(),
    )
}

fn index_static_elements<'a>(
    node: &'a Node,
    exact: &mut BTreeMap<StaticElementExactKey, &'a Element>,
    by_line: &mut BTreeMap<StaticElementLineKey, &'a Element>,
) {
    if let Node::Element(element) = node {
        exact.insert(static_element_exact_key(element), element);
        by_line.insert(static_element_line_key(element), element);
    }
    for child in node.children() {
        index_static_elements(child, exact, by_line);
    }
}

fn enrich_static_elements(
    node: &mut Node,
    exact: &BTreeMap<StaticElementExactKey, &Element>,
    by_line: &BTreeMap<StaticElementLineKey, &Element>,
) {
    if let Node::Element(element) = node {
        let donor = exact
            .get(&static_element_exact_key(element))
            .or_else(|| by_line.get(&static_element_line_key(element)));
        if let Some(donor) = donor {
            for name in [
                "assetSrc",
                "intrinsicWidth",
                "intrinsicHeight",
                "intrinsicOrientation",
            ] {
                if let Some(value) = donor.props.get(name) {
                    element.props.insert(name.to_owned(), value.clone());
                }
            }
            element.style.clone_from(&donor.style);
            element.unresolved_style.clone_from(&donor.unresolved_style);
            element.prop_sources.clone_from(&donor.prop_sources);
            element.class_evidence.clone_from(&donor.class_evidence);
        }
    }
    for child in node.children_mut() {
        enrich_static_elements(child, exact, by_line);
    }
}

fn literal_attribute(expr: &Expr) -> Option<String> {
    let Expr::Literal { value } = expr else {
        return None;
    };
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Bool(true) => Some(String::new()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

fn static_document_element_facts(element: &Element) -> DocumentElementFacts {
    let mut attributes = BTreeMap::new();
    for (name, expr) in &element.props {
        if let Some(value) = literal_attribute(expr) {
            attributes.insert(name.clone(), value);
        }
    }
    let classes = attributes
        .get("class")
        .map(|class| {
            class
                .split_ascii_whitespace()
                .map(str::to_owned)
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect()
        })
        .unwrap_or_default();
    DocumentElementFacts {
        tag: element.tag.to_ascii_lowercase(),
        closed: element
            .class_evidence
            .as_ref()
            .is_none_or(|evidence| evidence.closed),
        classes,
        attributes,
        location: element.location.clone(),
    }
}

fn static_mount_ancestors(root: &Node) -> Vec<DocumentElementFacts> {
    let Node::Element(html) = root else {
        return Vec::new();
    };
    if !html.tag.eq_ignore_ascii_case("html") {
        return Vec::new();
    }
    let Some(body) = html.children.iter().find_map(|child| match child {
        Node::Element(element) if element.tag.eq_ignore_ascii_case("body") => Some(element),
        _ => None,
    }) else {
        return Vec::new();
    };
    vec![
        static_document_element_facts(html),
        static_document_element_facts(body),
    ]
}

fn static_html_entries(model: &SourceModel) -> Vec<PathBuf> {
    let mut entries: Vec<String> = model
        .files
        .iter()
        .filter(|file| file.path.ends_with(".html") && file.path.starts_with("dist/"))
        .map(|file| file.path.trim_start_matches("dist/").to_owned())
        .collect();
    entries.sort();
    entries.dedup();
    if let Some(index) = entries.iter().position(|path| path == "index.html") {
        let entry = entries.remove(index);
        entries.insert(0, entry);
    }
    entries.into_iter().map(PathBuf::from).collect()
}

fn invalid_model_message(errors: &[dui_core::source_model::ModelError]) -> String {
    errors
        .iter()
        .map(|error| format!("{}: {}", error.pointer, error.message))
        .collect::<Vec<_>>()
        .join("; ")
}

fn normalize_static_route(route: &str) -> &str {
    let without_html = route.strip_suffix(".html").unwrap_or(route);
    if without_html != "/" {
        without_html.strip_suffix('/').unwrap_or(without_html)
    } else {
        without_html
    }
}

fn merge_static_html_evidence(
    model: &mut SourceModel,
    extraction: &dui_lang_html::Extraction,
    entry_file: &str,
) -> Result<(), String> {
    let donor = &extraction.model;
    let mut exact = BTreeMap::new();
    let mut by_line = BTreeMap::new();
    for component in &donor.components {
        index_static_elements(&component.root, &mut exact, &mut by_line);
    }
    for component in &mut model.components {
        enrich_static_elements(&mut component.root, &exact, &by_line);
    }

    model.built_css_cascade.clone_from(&donor.built_css_cascade);
    let mut document_style = donor.document_style.clone().unwrap_or_default();
    let target_screen_by_route: BTreeMap<String, String> = model
        .screens
        .iter()
        .filter_map(|screen| {
            screen
                .route
                .as_deref()
                .map(|route| (normalize_static_route(route).to_owned(), screen.id.clone()))
        })
        .collect();
    let donor_screen_by_id: BTreeMap<&str, &dui_core::source_model::Screen> = donor
        .screens
        .iter()
        .map(|screen| (screen.id.as_str(), screen))
        .collect();
    for evidence in &mut document_style.style_evidence {
        if let Some(target) = donor_screen_by_id
            .get(evidence.screen.as_str())
            .and_then(|screen| screen.route.as_deref())
            .and_then(|route| target_screen_by_route.get(normalize_static_route(route)))
        {
            evidence.screen.clone_from(target);
        }
    }
    document_style.style_evidence.retain(|evidence| {
        model
            .screens
            .iter()
            .any(|screen| screen.id == evidence.screen)
    });
    if document_style.mount_ancestors.is_empty()
        && let Some(component) = donor
            .components
            .iter()
            .find(|component| component.location.file == entry_file)
    {
        let ancestors = static_mount_ancestors(&component.root);
        if !ancestors.is_empty() {
            document_style.mount_ancestors = ancestors;
        }
    }
    model.document_style = Some(document_style);

    for donor_file in &donor.files {
        if donor_file.language == Language::Html {
            if let Some(file) = model
                .files
                .iter_mut()
                .find(|file| file.path == donor_file.path)
            {
                file.imports.clone_from(&donor_file.imports);
            }
        } else if donor_file.language == Language::Css {
            if let Some(file) = model
                .files
                .iter_mut()
                .find(|file| file.path == donor_file.path)
            {
                file.language = Language::Css;
                file.sha256.clone_from(&donor_file.sha256);
                file.imports.clone_from(&donor_file.imports);
            } else {
                model.files.push(donor_file.clone());
            }
        }
    }
    model.files.sort_by(|a, b| a.path.cmp(&b.path));
    for diagnostic in &donor.diagnostics {
        if !model.diagnostics.contains(diagnostic) {
            model.diagnostics.push(diagnostic.clone());
        }
    }
    validate(model).map_err(|errors| invalid_model_message(&errors))
}

fn attach_static_html_evidence(
    project: &Path,
    model: &mut SourceModel,
) -> Result<Vec<dui_lang_html::MediaAsset>, String> {
    let entries = static_html_entries(model);
    if entries.is_empty() {
        return Ok(Vec::new());
    }
    let entry_file = format!("dist/{}", entries[0].to_string_lossy().replace('\\', "/"));
    let extraction =
        dui_lang_html::extract_with_assets_in_root_entries(project, Path::new("dist"), &entries)?;
    merge_static_html_evidence(model, &extraction, &entry_file)?;
    Ok(extraction.assets)
}

pub(crate) struct HotAstro {
    pub(crate) model: SourceModel,
    pub(crate) source_state: Value,
    pub(crate) parsed: Vec<String>,
    pub(crate) reused: Vec<String>,
}

/// Hot reload entry. A single unchanged-dist page text edit reuses the previous route
/// trees. Layout, structural, and dist changes parse the whole project again.
///
/// `changed` is the watcher's explicit path list. `None` means that list was not
/// computed, so the extractor hashes sources. An empty list means nothing changed.
pub(crate) fn extract_hot(
    project: &Path,
    source_state: &Value,
    previous: &SourceModel,
    changed: Option<&[String]>,
) -> Result<HotAstro, String> {
    let mut request = json!({
        "project": project,
        "state": source_state,
        "reuse": true,
    });
    if let Some(changed) = changed {
        request["changed"] = json!(changed);
    }
    match worker_request(&request) {
        Ok(value) => match apply_hot_response(value, previous, project) {
            Ok(extracted) => Ok(extracted),
            Err(_) => full_fallback(project, source_state),
        },
        Err(_) => full_fallback(project, source_state),
    }
}

fn full_fallback(project: &Path, source_state: &Value) -> Result<HotAstro, String> {
    let extracted = extract(project, Some(source_state)).map_err(|(_, error)| error.to_string())?;
    let parsed = extracted
        .model
        .files
        .iter()
        .map(|file| file.path.clone())
        .collect();
    Ok(HotAstro {
        model: extracted.model,
        source_state: extracted.source_state,
        parsed,
        reused: Vec::new(),
    })
}

fn apply_hot_response(
    value: Value,
    previous: &SourceModel,
    project: &Path,
) -> Result<HotAstro, String> {
    let source_state = value
        .get("sourceState")
        .cloned()
        .filter(Value::is_object)
        .ok_or_else(|| "Astro extraction did not produce source invalidation state".to_owned())?;
    if value["mode"] == "incremental" {
        let parsed = string_list(&value["parsedFiles"]);
        let model = if value["empty"].as_bool().unwrap_or(false) {
            previous.clone()
        } else {
            let mut model = splice_route(previous, &value)?;
            validate(&model).map_err(|errors| invalid_model_message(&errors))?;
            attach_static_html_evidence(project, &mut model)?;
            model
        };
        let parsed_set: BTreeSet<_> = parsed.iter().cloned().collect();
        let mut reused: Vec<String> = model
            .files
            .iter()
            .map(|file| file.path.clone())
            .filter(|path| !parsed_set.contains(path))
            .collect();
        reused.sort();
        return Ok(HotAstro {
            model,
            source_state,
            parsed,
            reused,
        });
    }
    if value["mode"] == "full" || value.get("model").is_some() {
        let mut model = model_from_value(value.get("model").unwrap_or(&Value::Null))?;
        attach_static_html_evidence(project, &mut model)?;
        let parsed = model.files.iter().map(|file| file.path.clone()).collect();
        return Ok(HotAstro {
            model,
            source_state,
            parsed,
            reused: Vec::new(),
        });
    }
    Err(value["error"]
        .as_str()
        .unwrap_or("Astro extraction failed")
        .to_owned())
}

fn model_from_value(value: &Value) -> Result<SourceModel, String> {
    let model: SourceModel =
        serde_json::from_value(value.clone()).map_err(|error| error.to_string())?;
    validate(&model).map_err(|errors| {
        errors
            .iter()
            .map(|error| format!("{}: {}", error.pointer, error.message))
            .collect::<Vec<_>>()
            .join("; ")
    })?;
    Ok(model)
}

fn splice_route(previous: &SourceModel, value: &Value) -> Result<SourceModel, String> {
    let component: Component =
        serde_json::from_value(value["component"].clone()).map_err(|error| error.to_string())?;
    let screen: Screen =
        serde_json::from_value(value["screen"].clone()).map_err(|error| error.to_string())?;
    let edges: Vec<Edge> =
        serde_json::from_value(value["edges"].clone()).map_err(|error| error.to_string())?;
    let files: Vec<SourceFile> =
        serde_json::from_value(value["files"].clone()).map_err(|error| error.to_string())?;
    let prefix = format!("{}@", component.id);
    let mut model = previous.clone();
    upsert(&mut model.components, component, |item| &item.id);
    model
        .components
        .sort_by(|left, right| left.id.cmp(&right.id));
    upsert(&mut model.screens, screen, |item| &item.id);
    model.screens.sort_by(|left, right| left.id.cmp(&right.id));
    model.edges.retain(|edge| !edge.from.starts_with(&prefix));
    model.edges.extend(edges);
    model.edges.sort_by(|left, right| left.id.cmp(&right.id));
    for file in files {
        upsert(&mut model.files, file, |item| &item.path);
    }
    model
        .files
        .sort_by(|left, right| left.path.cmp(&right.path));
    Ok(model)
}

fn upsert<T>(items: &mut Vec<T>, next: T, id: impl Fn(&T) -> &str) {
    let key = id(&next).to_owned();
    if let Some(slot) = items.iter_mut().find(|item| id(item) == key) {
        *slot = next;
    } else {
        items.push(next);
    }
}

fn string_list(value: &Value) -> Vec<String> {
    let mut paths = value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| item.as_str().map(str::to_owned))
        .collect::<Vec<_>>();
    paths.sort();
    paths.dedup();
    paths
}

struct AstroWorker {
    _dir: tempfile::TempDir,
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<std::process::ChildStdout>,
}

impl AstroWorker {
    fn spawn() -> Result<Self, String> {
        let dir = tempfile::tempdir().map_err(|error| error.to_string())?;
        let script = dir.path().join("astro-model.mjs");
        fs::write(
            &script,
            include_str!(concat!(env!("OUT_DIR"), "/vite/astro-model.mjs")),
        )
        .map_err(|error| error.to_string())?;
        let mut child = Command::new("node")
            .arg(&script)
            .arg("--worker")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| error.to_string())?;
        let stdin = child.stdin.take().ok_or("Astro worker stdin is missing")?;
        let stdout = child
            .stdout
            .take()
            .ok_or("Astro worker stdout is missing")?;
        Ok(Self {
            _dir: dir,
            child,
            stdin,
            stdout: BufReader::new(stdout),
        })
    }

    fn ask(&mut self, request: &Value) -> Result<Value, String> {
        let mut line = serde_json::to_vec(request).map_err(|error| error.to_string())?;
        line.push(b'\n');
        self.stdin
            .write_all(&line)
            .map_err(|error| error.to_string())?;
        self.stdin.flush().map_err(|error| error.to_string())?;
        let mut response = String::new();
        let read = self
            .stdout
            .read_line(&mut response)
            .map_err(|error| error.to_string())?;
        if read == 0 {
            return Err("Astro worker closed".to_owned());
        }
        serde_json::from_str(&response).map_err(|error| error.to_string())
    }
}

impl Drop for AstroWorker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn worker_slot() -> &'static Mutex<Option<AstroWorker>> {
    static SLOT: OnceLock<Mutex<Option<AstroWorker>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

fn worker_request(request: &Value) -> Result<Value, String> {
    let mut guard = worker_slot()
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let worker = match guard.as_mut() {
        Some(worker) => worker,
        None => guard.insert(AstroWorker::spawn()?),
    };
    match worker.ask(request) {
        Ok(reply) => Ok(reply),
        Err(_) => guard.insert(AstroWorker::spawn()?).ask(request),
    }
}

fn screen(route: &str) -> Value {
    json!({
        "path": route,
        "readySelector": "main *, [role=main] *, h1, nav a[href], article",
        "hasScreenAssertion": false,
    })
}

fn manifest(extraction: &AstroExtraction, capture: bool) -> Value {
    let routes = &extraction.routes;
    let entry = routes
        .iter()
        .find(|route| route["route"] == "/")
        .or_else(|| routes.first())
        .cloned()
        .unwrap_or_else(|| json!({"route":"/"}));
    let entry_path = entry["route"].as_str().unwrap_or("/");
    let mut sources = serde_json::Map::new();
    for route in routes {
        if let Some(path) = route["route"].as_str() {
            sources.insert(
                path.to_owned(),
                json!({
                    "kind": "astro-static",
                    "file": route["source"],
                    "build": route["html"],
                }),
            );
        }
    }
    let mut spec = json!({
        "surface": "universal-web",
        "host": "static",
        "root": "dist",
        "path": entry_path,
        "widths": [390, 1440],
        "capture": capture,
        "htmlSnapshots": capture,
        "discoverOverlays": false,
        "scenarios": routes.iter().filter_map(|route| {
            let path = route["route"].as_str()?;
            (path != entry_path).then(|| screen(path))
        }).collect::<Vec<_>>(),
        "screenDiscovery": {
            "mode": "astro-static",
            "sources": sources,
            "limitations": [
                "Astro route content is materialized from the static build output; client-only behavior is not executed.",
                "Utility-class styles, framework components with no HTML representation, images and vector artwork remain placeholders or unresolved in the approximate model.",
                "Dynamic routes are correlated with file-based Astro page sources by pattern score; generated content remains evidenced by the static HTML file."
            ]
        }
    });
    if let Some(fields) = spec.as_object_mut()
        && let Some(first) = screen(entry_path).as_object()
    {
        for (key, value) in first {
            fields.insert(key.clone(), value.clone());
        }
    }
    spec
}

/// Gives each screen of the graph the page source of its route.
fn name_screens(graph: &mut Value, routes: &[Value]) {
    let by_route: BTreeMap<&str, &Value> = routes
        .iter()
        .filter_map(|route| route["route"].as_str().map(|path| (path, route)))
        .collect();
    if let Some(nodes) = graph["nodes"].as_array_mut() {
        for node in nodes {
            if node["kind"] != "screen" {
                continue;
            }
            let Some(route) = node["label"].as_str().and_then(|path| by_route.get(path)) else {
                continue;
            };
            let path = route["route"].as_str().unwrap_or_default();
            node["component"] = json!(format!("astro:{path}"));
            node["name"] = json!(path);
            node["location"] = json!({"file": route["source"], "line": 1, "column": 1});
        }
    }
}

/// Adds the links the static pages have between their routes.
fn link_routes(graph: &mut Value, routes: &[Value]) {
    let route_ids: BTreeSet<String> = routes
        .iter()
        .filter_map(|route| route["route"].as_str().map(|path| format!("route:{path}")))
        .collect();
    let mut existing = BTreeSet::new();
    if let Some(edges) = graph["edges"].as_array() {
        for edge in edges {
            if edge["kind"] == "linksTo"
                && let (Some(source), Some(target)) =
                    (edge["source"].as_str(), edge["target"].as_str())
            {
                existing.insert((source.to_owned(), target.to_owned()));
            }
        }
    }
    let mut additions = Vec::new();
    for route in routes {
        let Some(source) = route["route"].as_str() else {
            continue;
        };
        for target in route["links"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            let source_id = format!("route:{source}");
            let target_id = format!("route:{target}");
            if source_id == target_id || !route_ids.contains(&target_id) {
                continue;
            }
            if existing.insert((source_id.clone(), target_id.clone())) {
                additions.push(json!({
                    "source": source_id,
                    "target": target_id,
                    "kind": "linksTo",
                    "origin": "syntax",
                    "provenance": "extracted",
                    "replayVerified": false,
                }));
            }
        }
    }
    if let Some(edges) = graph["edges"].as_array_mut() {
        edges.extend(additions);
    }
}

fn attach_model(
    project: &Path,
    out: &Path,
    extraction: &AstroExtraction,
    report: &mut Value,
) -> Result<(), (u8, Value)> {
    analysis::store_serialized(&out.join("source-model.json"), &extraction.model)?;
    crate::html_map::copy_media_assets(project, out, &extraction.assets)
        .map_err(|error| failure(2, &error))?;
    crate::tsx_map::copy_font_assets(project, out, &extraction.model)
        .map_err(|error| failure(2, &error))?;
    fs::write(
        out.join("astro-source-state.json"),
        serde_json::to_vec_pretty(&extraction.source_state).map_err(io)?,
    )
    .map_err(io)?;
    let graph_path = out.join("graph.json");
    let mut graph: Value =
        serde_json::from_slice(&fs::read(&graph_path).map_err(io)?).map_err(io)?;
    name_screens(&mut graph, &extraction.routes);
    graph["sourceModel"] = json!("source-model.json");
    graph["sourceEntry"] = json!("dist/index.html");
    graph["screenDiscovery"]["kind"] = json!("astro-static");
    graph["screenDiscovery"]["limitations"] = json!([
        "Astro route content is materialized from the static build output; client-only behavior is not executed.",
        "Utility-class styles, framework components with no HTML representation, images and vector artwork remain placeholders or unresolved in the approximate model.",
        "Dynamic routes are correlated with file-based Astro page sources by pattern score; generated content remains evidenced by the static HTML file."
    ]);
    link_routes(&mut graph, &extraction.routes);
    report["sourceModel"] = json!("source-model.json");
    report["sourceEntry"] = json!("dist/index.html");
    report["screenDiscovery"]["mode"] = json!("astro-static");
    report["screenDiscovery"]["kind"] = json!("astro-static");
    report["sourceFiles"] = json!(
        extraction
            .model
            .files
            .iter()
            .map(|file| &file.path)
            .collect::<Vec<_>>()
    );
    report["astroStatic"] = json!({
        "routes": extraction.routes.len(),
        "contentModel": true,
    });
    crate::expanded_archive::attach_to_archive(out, &extraction.model, None, &mut graph, report)?;
    analysis::store(&graph_path, &graph)?;
    analysis::store(&out.join("report.json"), report)?;
    Ok(())
}

pub(crate) fn capture(project: &Path, capture: bool) -> Reply {
    let extraction = extract(project, None)?;
    let work = tempfile::tempdir().map_err(io)?;
    let manifest_path = work.path().join("astro-map.json");
    let spec = manifest(&extraction, capture);
    fs::write(
        &manifest_path,
        serde_json::to_vec_pretty(&spec).map_err(io)?,
    )
    .map_err(io)?;
    archive::publish(archive::provenance(project)?, |out| {
        fs::create_dir_all(out).map_err(io)?;
        let mut report = if capture {
            // Explicit pixel verification may use the bounded static host and browser. The bare
            // default below uses neither.
            crate::universal_web::UniversalWebSurface.run(project, &manifest_path, out, false)?
        } else {
            let facts = analysis::analyze_with_oracle(
                &crate::surface::NoopOracle,
                project,
                &manifest_path,
            )?;
            let mut links = crate::html_map::HtmlLinks::new(Box::new(|| Ok(None)));
            analysis::exercise_with_renderer(
                Some(&mut links),
                facts,
                &manifest_path,
                Some(project),
                out,
                None,
                false,
            )?
        };
        attach_model(project, out, &extraction, &mut report)?;
        Ok(report)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn astro_detection_uses_package_or_config_and_pages() {
        let dir = tempfile::tempdir().expect("tempdir");
        assert!(!is_astro_project(dir.path()));
        fs::create_dir_all(dir.path().join("src/pages")).expect("pages");
        fs::write(
            dir.path().join("package.json"),
            r#"{"dependencies":{"astro":"^7.0.0"}}"#,
        )
        .expect("package");
        assert!(is_astro_project(dir.path()));
    }

    #[test]
    fn a_link_the_graph_already_has_is_not_added_again() {
        let mut graph = json!({"edges": [
            {"source": "route:/", "target": "route:/about", "kind": "linksTo", "selector": "a.nav"},
        ]});
        let routes = [
            json!({"route": "/", "links": ["/about", "/about", "/", "/missing"]}),
            json!({"route": "/about", "links": ["/"]}),
        ];
        link_routes(&mut graph, &routes);
        let links: Vec<_> = graph["edges"]
            .as_array()
            .expect("edges")
            .iter()
            .map(|edge| (&edge["source"], &edge["target"]))
            .collect();
        assert_eq!(
            json!(links),
            json!([["route:/", "route:/about"], ["route:/about", "route:/"]])
        );
        assert_eq!(graph["edges"][0]["selector"], "a.nav");
    }

    fn write(path: &Path, body: &str) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("parent");
        }
        fs::write(path, body).expect("write");
    }

    fn html(heading: &str, extra: &str) -> String {
        format!(
            "<!doctype html><html><head><title>Document</title></head><body><main><h1>{heading}</h1>{extra}</main><footer>Shared footer phrase</footer></body></html>"
        )
    }

    struct Fixture {
        dir: tempfile::TempDir,
    }

    impl Fixture {
        fn new() -> Self {
            let dir = tempfile::tempdir().expect("fixture");
            let root = dir.path();
            write(
                &root.join("package.json"),
                r#"{"dependencies":{"astro":"^7.0.0"}}"#,
            );
            write(
                &root.join("src/layouts/Base.astro"),
                "<html><body><main><slot /></main><footer>Shared footer phrase</footer></body></html>\n",
            );
            write(
                &root.join("src/pages/index.astro"),
                "---\nimport Base from '../layouts/Base.astro';\n---\n<Base><h1>Mingalaba</h1><a href=\"/blog\">Blog</a></Base>\n",
            );
            write(
                &root.join("src/pages/blog/index.astro"),
                "---\nimport Base from '../../layouts/Base.astro';\n---\n<Base><h1>Blog index</h1><a href=\"/blog/post\">Post</a></Base>\n",
            );
            write(
                &root.join("src/pages/blog/post.astro"),
                "---\nimport Base from '../../layouts/Base.astro';\n---\n<Base><h1>Post title</h1><p>Post body</p></Base>\n",
            );
            write(
                &root.join("src/pages/about.astro"),
                "---\nconst title = \"About title\";\n---\n<h1>{title}</h1>\n",
            );
            write(
                &root.join("src/pages/[slug].astro"),
                "<h1>Dynamic title</h1>\n",
            );
            write(&root.join("src/pages/notes.md"), "# Notes heading\n");
            write(&root.join("src/styles/site.css"), "body { color: #111; }\n");
            write(
                &root.join("dist/index.html"),
                &html("Mingalaba", "<a href=\"/blog\">Blog</a>"),
            );
            write(
                &root.join("dist/blog/index.html"),
                &html("Blog index", "<a href=\"/blog/post\">Post</a>"),
            );
            write(
                &root.join("dist/blog/post/index.html"),
                &html("Post title", "<p>Post body</p>"),
            );
            write(
                &root.join("dist/about/index.html"),
                &html("About title", ""),
            );
            Self { dir }
        }

        fn path(&self) -> &Path {
            self.dir.path()
        }

        fn set(&self, relative: &str, body: &str) {
            write(&self.path().join(relative), body);
        }
    }

    fn open(project: &Path, state: Option<&Value>) -> AstroExtraction {
        extract(project, state).unwrap_or_else(|(_, error)| panic!("extract failed: {error}"))
    }

    fn paths_of(model: &SourceModel) -> BTreeSet<String> {
        model.files.iter().map(|file| file.path.clone()).collect()
    }

    fn assert_partition(hot: &HotAstro) {
        let parsed: BTreeSet<_> = hot.parsed.iter().cloned().collect();
        let reused: BTreeSet<_> = hot.reused.iter().cloned().collect();
        assert!(
            parsed.is_disjoint(&reused),
            "parsed and reused overlap: {parsed:?} {reused:?}"
        );
        let mut union = parsed.clone();
        union.extend(reused.iter().cloned());
        assert_eq!(union, paths_of(&hot.model));
    }

    fn assert_full(project: &Path, state: &Value, hot: &HotAstro) {
        assert!(
            hot.reused.is_empty(),
            "project-wide extract reused {:?}",
            hot.reused
        );
        assert_eq!(hot.model, open(project, Some(state)).model);
        assert_partition(hot);
    }

    fn find_element<'a>(node: &'a Node, tag: &str) -> Option<&'a Element> {
        if let Node::Element(element) = node
            && element.tag == tag
        {
            return Some(element);
        }
        node.children()
            .into_iter()
            .find_map(|child| find_element(child, tag))
    }

    #[test]
    fn static_html_artifact_carries_class_and_built_css_evidence() {
        let dir = tempfile::tempdir().expect("fixture");
        let root = dir.path();
        write(
            &root.join("package.json"),
            r#"{"dependencies":{"astro":"^7.0.0"}}"#,
        );
        write(
            &root.join("src/pages/index.astro"),
            "<main>Evidence</main>\n",
        );
        write(
            &root.join("dist/assets/site.css"),
            ".shell { max-width: 42rem; margin-left: auto; margin-right: auto; } .icon { width: 24px; height: 24px; }\n",
        );
        std::fs::create_dir_all(root.join("dist/images")).unwrap();
        std::fs::write(
            root.join("dist/images/dot.png"),
            b"\x89PNG\r\n\x1a\n0123456789",
        )
        .unwrap();
        let document = "<!doctype html><html class=\"light\" lang=\"en\"><head><script>document.documentElement.setAttribute(\"class\", window.theme);</script><link rel=\"stylesheet\" href=\"/assets/site.css\"></head><body class=\"page\"><p>é😀😀</p><main class=\"shell\" style=\"padding-left: 4px\"><svg class=\"icon\" width=\"24\" height=\"24\" viewBox=\"0 0 24 24\"><defs><linearGradient id=\"gradient\" gradientUnits=\"userSpaceOnUse\" xlink:href=\"#base\" xml:space=\"preserve\"/></defs><path d=\"M0 0h24v24H0z\"/></svg><img src=\"images/dot.png\" width=\"1\" height=\"1\" alt=\"\"><h1>Evidence</h1></main></body></html>";
        write(&root.join("dist/index.html"), document);

        let extracted = open(root, None);
        let model = &extracted.model;
        let cascade = model.built_css_cascade.as_ref().expect("built CSS cascade");
        assert!(
            cascade.rules.iter().any(|rule| rule.selector == ".shell"),
            "missing .shell rule in {cascade:#?}"
        );
        let css = model
            .files
            .iter()
            .find(|file| file.path == "dist/assets/site.css")
            .expect("CSS source file");
        assert_eq!(css.language, Language::Css);
        let html = model
            .files
            .iter()
            .find(|file| file.path == "dist/index.html")
            .expect("HTML source file");
        assert_eq!(html.imports, vec!["dist/assets/site.css".to_owned()]);

        let component = model
            .components
            .iter()
            .find(|component| component.id == "astro:/")
            .expect("index component");
        let main = find_element(&component.root, "main").expect("main element");
        assert!(
            matches!(main.props.get("class"), Some(Expr::Literal { value }) if value == "shell"),
            "class prop missing: {:?}",
            main.props
        );
        let main_byte_offset = document.find("<main").expect("main byte offset");
        assert_eq!(
            main.location.start as usize, main_byte_offset,
            "location start must be a UTF-8 byte offset"
        );
        assert_eq!(
            main.location.column as usize,
            document[..main_byte_offset].chars().count() + 1,
            "location column must count Unicode scalar values"
        );
        assert!(
            !main.style.iter().any(|declaration| {
                declaration.from.syntax == dui_core::source_model::StyleSyntax::Stylesheet
            }),
            "stylesheet declarations must stay in the shared cascade: {:?}",
            main.style
        );
        assert!(
            main.style.iter().any(|declaration| {
                declaration.property == dui_core::source_model::StyleProperty::PaddingStart
                    && declaration.from.syntax == dui_core::source_model::StyleSyntax::Inline
            }),
            "inline padding evidence missing: {:?}",
            main.style
        );
        let svg = find_element(&component.root, "svg").expect("SVG element");
        assert!(
            matches!(svg.props.get("class"), Some(Expr::Literal { value }) if value == "icon"),
            "SVG class prop missing: {:?}",
            svg.props
        );
        assert!(
            matches!(svg.props.get("viewBox"), Some(Expr::Literal { value }) if value == "0 0 24 24"),
            "SVG viewBox case missing: {:?}",
            svg.props
        );
        assert!(
            !svg.props.contains_key("viewbox"),
            "lowercase SVG viewbox leaked into the model: {:?}",
            svg.props
        );
        let gradient = find_element(&component.root, "linearGradient").expect("linear gradient");
        for (name, expected) in [
            ("gradientUnits", "userSpaceOnUse"),
            ("xlink:href", "#base"),
            ("xml:space", "preserve"),
        ] {
            assert!(
                matches!(gradient.props.get(name), Some(Expr::Literal { value }) if value == expected),
                "{name} missing: {:?}",
                gradient.props
            );
        }
        assert!(
            !svg.style.iter().any(|declaration| {
                declaration.from.syntax == dui_core::source_model::StyleSyntax::Stylesheet
            }),
            "SVG stylesheet declarations must stay in the shared cascade: {:?}",
            svg.style
        );

        let image = find_element(&component.root, "img").expect("image element");
        assert!(
            matches!(image.props.get("assetSrc"), Some(Expr::Literal { value }) if value.as_str().is_some_and(|text| text.starts_with("asset-"))),
            "image asset reference missing: {:?}",
            image.props
        );

        let document_style = model.document_style.as_ref().expect("document style");
        let html_facts = document_style
            .mount_ancestors
            .iter()
            .find(|facts| facts.tag == "html")
            .expect("html mount facts");
        assert!(html_facts.classes.iter().any(|class| class == "light"));
        let body_facts = document_style
            .mount_ancestors
            .iter()
            .find(|facts| facts.tag == "body")
            .expect("body mount facts");
        assert!(body_facts.classes.iter().any(|class| class == "page"));
    }

    #[test]
    fn unchanged_hot_extract_matches_the_cold_model() {
        let fixture = Fixture::new();
        let cold = open(fixture.path(), None);
        let scanned =
            extract_hot(fixture.path(), &cold.source_state, &cold.model, None).expect("scan");
        assert!(scanned.parsed.is_empty());
        assert!(!scanned.reused.is_empty());
        assert_eq!(scanned.model, cold.model);
        assert_partition(&scanned);

        let listed = extract_hot(fixture.path(), &cold.source_state, &cold.model, Some(&[]))
            .expect("empty list");
        assert!(listed.parsed.is_empty());
        assert_eq!(listed.model, cold.model);
        assert_eq!(listed.source_state, cold.source_state);
    }

    #[test]
    fn one_page_text_edit_reuses_the_other_routes() {
        let fixture = Fixture::new();
        let cold = open(fixture.path(), None);
        let index = "src/pages/index.astro";
        fixture.set(
            index,
            "---\nimport Base from '../layouts/Base.astro';\n---\n<Base><h1>Mingalaba saved</h1><a href=\"/blog\">Blog</a></Base>\n",
        );
        let changed = [index.to_owned()];
        let hot = extract_hot(
            fixture.path(),
            &cold.source_state,
            &cold.model,
            Some(&changed),
        )
        .expect("page edit");
        assert_eq!(
            hot.parsed,
            vec![
                "dist/index.html".to_owned(),
                "src/pages/index.astro".to_owned()
            ]
        );
        assert!(
            hot.reused
                .iter()
                .any(|path| path == "src/pages/blog/post.astro")
        );
        assert!(
            hot.reused
                .iter()
                .any(|path| path == "dist/blog/post/index.html")
        );
        let warm = open(fixture.path(), Some(&cold.source_state)).model;
        assert_eq!(hot.model, warm);
        let text = hot.model.to_json().expect("json");
        assert!(text.contains("Mingalaba saved"));
        assert!(text.contains("Post title"));
        assert!(text.contains("Blog index"));
        assert_partition(&hot);
        assert_eq!(
            hot.source_state["files"][index]["sha256"],
            cold.source_state["files"][index]["sha256"]
        );

        let scanned = extract_hot(fixture.path(), &cold.source_state, &cold.model, None)
            .expect("startup scan sees the same edit");
        assert_eq!(scanned.parsed, hot.parsed);
        assert_eq!(scanned.model, warm);

        fixture.set(
            index,
            "---\nimport Base from '../layouts/Base.astro';\n---\n<Base><h1>Mingalaba twice</h1><a href=\"/blog\">Blog</a></Base>\n",
        );
        let again = extract_hot(
            fixture.path(),
            &hot.source_state,
            &hot.model,
            Some(&changed),
        )
        .expect("second edit keeps the dist baseline");
        assert_eq!(again.parsed, hot.parsed);
        assert_eq!(
            again.model,
            open(fixture.path(), Some(&cold.source_state)).model
        );
        let text = again.model.to_json().expect("json");
        assert!(text.contains("Mingalaba twice"));
        assert!(!text.contains("Mingalaba saved"));
        assert!(text.contains("Post title"));
    }

    #[test]
    fn shared_structural_and_build_changes_parse_everything() {
        let fixture = Fixture::new();
        let cold = open(fixture.path(), None);
        let state = &cold.source_state;

        fixture.set(
            "src/layouts/Base.astro",
            "<html><body><main><slot /></main><footer>Shared footer changed</footer></body></html>\n",
        );
        let layout = extract_hot(
            fixture.path(),
            state,
            &cold.model,
            Some(&["src/layouts/Base.astro".to_owned()]),
        )
        .expect("layout");
        assert_full(fixture.path(), state, &layout);
        let layout_text = layout.model.to_json().expect("json");
        assert!(layout_text.contains("Shared footer changed"));
        assert!(!layout_text.contains("Shared footer phrase"));
        fixture.set(
            "src/layouts/Base.astro",
            "<html><body><main><slot /></main><footer>Shared footer phrase</footer></body></html>\n",
        );

        fixture.set(
            "src/pages/blog/post.astro",
            "---\nimport Base from '../../layouts/Base.astro';\n---\n<Base><h1>Post title</h1><p>Post body</p><p>Extra paragraph</p></Base>\n",
        );
        let structural = extract_hot(
            fixture.path(),
            state,
            &cold.model,
            Some(&["src/pages/blog/post.astro".to_owned()]),
        )
        .expect("structural");
        assert_full(fixture.path(), state, &structural);
        assert!(
            structural
                .model
                .to_json()
                .expect("json")
                .contains("intentionally hidden")
        );
        fixture.set(
            "src/pages/blog/post.astro",
            "---\nimport Base from '../../layouts/Base.astro';\n---\n<Base><h1>Post title</h1><p>Post body</p></Base>\n",
        );

        fixture.set(
            "src/pages/about.astro",
            "---\nconst title = \"About renamed\";\n---\n<h1>{title}</h1>\n",
        );
        let expression = extract_hot(
            fixture.path(),
            state,
            &cold.model,
            Some(&["src/pages/about.astro".to_owned()]),
        )
        .expect("expression");
        assert_full(fixture.path(), state, &expression);
        assert!(
            expression
                .model
                .to_json()
                .expect("json")
                .contains("intentionally hidden")
        );
        assert!(
            !expression
                .model
                .to_json()
                .expect("json")
                .contains("About renamed")
        );
        fixture.set(
            "src/pages/about.astro",
            "---\nconst title = \"About title\";\n---\n<h1>{title}</h1>\n",
        );

        fixture.set("src/pages/[slug].astro", "<h1>Dynamic renamed</h1>\n");
        let dynamic = extract_hot(
            fixture.path(),
            state,
            &cold.model,
            Some(&["src/pages/[slug].astro".to_owned()]),
        )
        .expect("dynamic");
        assert_full(fixture.path(), state, &dynamic);
        fixture.set("src/pages/[slug].astro", "<h1>Dynamic title</h1>\n");

        fixture.set("src/pages/notes.md", "# Notes changed\n");
        let markdown = extract_hot(
            fixture.path(),
            state,
            &cold.model,
            Some(&["src/pages/notes.md".to_owned()]),
        )
        .expect("markdown");
        assert_full(fixture.path(), state, &markdown);
        fixture.set("src/pages/notes.md", "# Notes heading\n");

        fixture.set(
            "src/pages/index.astro",
            "---\nimport Base from '../layouts/Base.astro';\n---\n<Base><h1>Mingalaba</h1><a href=\"/blog\">Journal</a></Base>\n",
        );
        fixture.set(
            "src/pages/blog/index.astro",
            "---\nimport Base from '../../layouts/Base.astro';\n---\n<Base><h1>Blog index</h1><a href=\"/blog/post\">Entry</a></Base>\n",
        );
        let both = extract_hot(
            fixture.path(),
            state,
            &cold.model,
            Some(&[
                "src/pages/blog/index.astro".to_owned(),
                "src/pages/index.astro".to_owned(),
            ]),
        )
        .expect("two pages");
        assert_full(fixture.path(), state, &both);
        fixture.set(
            "src/pages/index.astro",
            "---\nimport Base from '../layouts/Base.astro';\n---\n<Base><h1>Mingalaba</h1><a href=\"/blog\">Blog</a></Base>\n",
        );
        fixture.set(
            "src/pages/blog/index.astro",
            "---\nimport Base from '../../layouts/Base.astro';\n---\n<Base><h1>Blog index</h1><a href=\"/blog/post\">Post</a></Base>\n",
        );

        fixture.set(
            "dist/blog/post/index.html",
            &html("Post rebuilt", "<p>Post body</p>"),
        );
        let rebuilt = extract_hot(
            fixture.path(),
            state,
            &cold.model,
            Some(&["dist/blog/post/index.html".to_owned()]),
        )
        .expect("dist bytes");
        assert_full(fixture.path(), state, &rebuilt);
        let text = rebuilt.model.to_json().expect("json");
        assert!(text.contains("Post rebuilt"));
        assert!(!text.contains("Post title"));

        let hidden = extract_hot(fixture.path(), state, &cold.model, Some(&[]))
            .expect("empty list still hashes dist");
        assert_eq!(hidden.model, rebuilt.model);
        assert!(hidden.reused.is_empty());
    }

    #[test]
    fn css_and_untouched_paths_reuse_the_previous_model() {
        let fixture = Fixture::new();
        let cold = open(fixture.path(), None);
        fixture.set("src/styles/site.css", "body { color: #222; }\n");
        let css = extract_hot(
            fixture.path(),
            &cold.source_state,
            &cold.model,
            Some(&["src/styles/site.css".to_owned()]),
        )
        .expect("css");
        assert!(css.parsed.is_empty());
        assert_eq!(css.model, cold.model);
        assert_eq!(css.source_state, cold.source_state);
        assert_partition(&css);
    }
}
