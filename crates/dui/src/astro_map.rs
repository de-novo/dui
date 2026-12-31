//! Astro static-site source models. The default path reads source files and the static build;
//! it never starts a browser, application server, or even the static loopback file server.
use crate::{Reply, analysis, archive, failure, replay::io};
use dui_core::source_model::{
    DocumentElementFacts, Element, Expr, Language, Node, SourceModel, validate,
};
use dui_ports::SurfaceAdapter;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

mod built_page;
mod pages;
mod settings;
mod source_pages;
mod static_build;
mod template;
mod text;

pub(crate) use settings::note as settings_note;
pub(crate) use source_pages::unread_addresses;
use static_build::Extracted;

fn package_has_astro(project: &Path) -> bool {
    let Ok(bytes) = fs::read(project.join("package.json")) else {
        return false;
    };
    serde_json::from_slice::<Value>(&bytes).is_ok_and(|pkg| {
        crate::stacks::by_adapter("astro")
            .any(|stack| crate::stacks::package_declares_any(&pkg, &stack.packages, false))
    })
}

fn has_config(project: &Path) -> bool {
    crate::stacks::by_adapter("astro").any(|stack| {
        stack.detection.as_ref().is_some_and(|detection| {
            detection.config_prefixes.iter().any(|prefix| {
                detection
                    .config_extensions
                    .iter()
                    .any(|ext| project.join(format!("{prefix}.{ext}")).is_file())
            })
        })
    })
}

pub(crate) fn is_astro_project(project: &Path) -> bool {
    let has_route_dir = crate::stacks::by_adapter("astro").any(|stack| {
        stack.detection.as_ref().is_some_and(|detection| {
            detection
                .route_dirs
                .iter()
                .any(|dir| project.join(dir).is_dir())
        })
    });
    (package_has_astro(project) || has_config(project)) && has_route_dir
}

/// Whether the screens of `model` come from an Astro project, with or without a build.
pub(crate) fn is_astro_model(model: &SourceModel) -> bool {
    matches!(
        model.extractor.name.as_str(),
        "dui-astro-static" | source_pages::EXTRACTOR
    )
}

/// Why an Astro project that has neither a build nor a folder with pages gets no map.
pub(crate) fn nothing_to_map(project: &Path) -> Option<String> {
    let is_astro = package_has_astro(project) && has_config(project);
    (is_astro && !project.join("dist").exists() && !project.join("src/pages").exists())
        .then(|| settings::no_pages(project))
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
    let static_build::Whole {
        mut model,
        routes,
        source_state,
    } = static_build::extract(project, source_state).map_err(|error| failure(3, &error))?;
    validate(&model).map_err(|errors| {
        failure(
            3,
            &format!(
                "invalid Astro source model: {}",
                invalid_model_message(&errors)
            ),
        )
    })?;
    if routes.is_empty() {
        return Err(failure(3, "Astro static build contains no HTML routes"));
    }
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
    if source_pages::is_state(source_state) {
        // A build that came meanwhile has all pages and their content.
        if source_pages::is_build_complete(project)
            && let Ok(built) = full_fallback(project, &Value::Null)
        {
            return Ok(built);
        }
        let model = source_pages::extract(project)?;
        validate(&model).map_err(|errors| invalid_model_message(&errors))?;
        return Ok(HotAstro {
            parsed: model.files.iter().map(|file| file.path.clone()).collect(),
            model,
            source_state: source_state.clone(),
            reused: Vec::new(),
        });
    }
    static_build::extract_changes(project, source_state, changed)
        .and_then(|extracted| apply_changes(extracted, source_state, previous, project))
        .or_else(|_| full_fallback(project, source_state))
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

fn apply_changes(
    extracted: Extracted,
    source_state: &Value,
    previous: &SourceModel,
    project: &Path,
) -> Result<HotAstro, String> {
    let (model, parsed) = match extracted {
        Extracted::Whole(whole) => {
            let mut model = whole.model;
            validate(&model).map_err(|errors| invalid_model_message(&errors))?;
            attach_static_html_evidence(project, &mut model)?;
            return Ok(HotAstro {
                parsed: model.files.iter().map(|file| file.path.clone()).collect(),
                model,
                source_state: whole.source_state,
                reused: Vec::new(),
            });
        }
        Extracted::Unchanged => (previous.clone(), Vec::new()),
        Extracted::Page(page) => {
            let parsed = page.parsed.clone();
            let mut model = splice_route(previous, *page);
            validate(&model).map_err(|errors| invalid_model_message(&errors))?;
            attach_static_html_evidence(project, &mut model)?;
            (model, parsed)
        }
    };
    let mut reused: Vec<String> = model
        .files
        .iter()
        .map(|file| file.path.clone())
        .filter(|path| !parsed.contains(path))
        .collect();
    reused.sort();
    Ok(HotAstro {
        model,
        source_state: source_state.clone(),
        parsed,
        reused,
    })
}

fn splice_route(previous: &SourceModel, page: static_build::Page) -> SourceModel {
    let prefix = format!("{}@", page.component.id);
    let mut model = previous.clone();
    upsert(&mut model.components, page.component, |item| &item.id);
    model
        .components
        .sort_by(|left, right| left.id.cmp(&right.id));
    upsert(&mut model.screens, page.screen, |item| &item.id);
    model.screens.sort_by(|left, right| left.id.cmp(&right.id));
    model.edges.retain(|edge| !edge.from.starts_with(&prefix));
    model.edges.extend(page.edges);
    model.edges.sort_by(|left, right| left.id.cmp(&right.id));
    upsert(&mut model.files, page.source, |item| &item.path);
    model
        .files
        .sort_by(|left, right| left.path.cmp(&right.path));
    model
}

fn upsert<T>(items: &mut Vec<T>, next: T, id: impl Fn(&T) -> &str) {
    let key = id(&next).to_owned();
    if let Some(slot) = items.iter_mut().find(|item| id(item) == key) {
        *slot = next;
    } else {
        items.push(next);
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

/// Publishes the map of a project without a build. Its cards wait for one, or for the server.
fn publish_pages(project: &Path) -> Reply {
    let model = source_pages::extract(project).map_err(|error| failure(3, &error))?;
    validate(&model).map_err(|errors| failure(3, &invalid_model_message(&errors)))?;
    let crate::tsx_map::SourceProjection {
        nodes,
        edges,
        mut discovery,
    } = crate::tsx_map::project_model(&model);
    discovery["kind"] = json!("astro-source");
    discovery["limitations"] = json!([
        "The pages come from the files in src/pages. Their content comes from the running server or from a build.",
        "A page with parameters has one screen. dui does not run getStaticPaths, so its addresses are not known without a build.",
        "Settings of the Astro configuration, integrations that add pages and files in public/ are not read.",
    ]);
    if let Some(note) = settings::note(&model.diagnostics) {
        discovery["settingsUnread"] = note["reason"].clone();
    }
    let files: Vec<_> = model.files.iter().map(|file| &file.path).collect();
    let mut graph = json!({
        "nodes": nodes,
        "edges": edges,
        "cells": [],
        "overview": [],
        "screenDiscovery": discovery,
        "sourceModel": "source-model.json",
        "sourceEntries": files,
    });
    let mut report = json!({
        "screenDiscovery": discovery,
        "sourceModel": "source-model.json",
        "browser": null,
        "sourceFiles": files,
        "cells": [],
        "coverage": crate::coverage::base(&[]),
    });
    let (language, language_source) = crate::os_language::report_language();
    report["language"] = json!(language);
    report["languageSource"] = json!(language_source);
    archive::publish(archive::provenance(project)?, |out| {
        fs::create_dir_all(out).map_err(io)?;
        analysis::store_serialized(&out.join("source-model.json"), &model)?;
        analysis::store(&out.join("astro-source-state.json"), &source_pages::state())?;
        crate::expanded_archive::attach_to_archive(out, &model, None, &mut graph, &mut report)?;
        analysis::store(&out.join("graph.json"), &graph)?;
        analysis::store(&out.join("report.json"), &report)?;
        Ok(report)
    })
}

pub(crate) fn capture(project: &Path, capture: bool) -> Reply {
    // Pictures for a comparison need the pages of a build.
    if !capture && !project.join("dist").is_dir() {
        return publish_pages(project);
    }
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
mod tests;
