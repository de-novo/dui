mod prerender;
mod states;
use crate::{
    Reply, analysis,
    chromium::Browser,
    failure,
    ports::{Renderer, TypeOracle},
    surface::{NoopOracle, SurfaceAdapter},
    universal_web::{UniversalSession, collect_static_source_files, start_universal_session},
};
use dui_core::{
    nextjs::{NextAppRoute, build_next_route},
    source_model as sm,
    surface::{
        SURFACE_NEXTJS_WEB, SupportTier, SurfaceCapabilities, SurfaceDescriptor, SurfaceKind,
        UnrenderableReason,
    },
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

// Source identifiers stay workspace-relative, while routes are relative to the selected app.
fn app_root(project: &Path) -> Result<PathBuf, String> {
    let root = project.canonicalize().map_err(|e| e.to_string())?;
    let path = root.join("dui.json");
    if !path.is_file() {
        return Ok(root);
    }
    let config: Value = serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let Some(field) = config.get("appRoot") else {
        return Ok(root);
    };
    let relative = Path::new(
        field
            .as_str()
            .ok_or("appRoot must be a relative directory")?,
    );
    if relative.components().any(|c| {
        !matches!(
            c,
            std::path::Component::Normal(_) | std::path::Component::CurDir
        )
    }) {
        return Err("appRoot must be inside the mapped workspace".into());
    }
    let selected = root
        .join(relative)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if !selected.starts_with(&root) || !selected.is_dir() {
        return Err("appRoot must be a directory inside the mapped workspace".into());
    }
    Ok(selected)
}

fn layout_file_in_dir(project: &Path, dir: &str) -> Option<String> {
    for ext in dui_core::nextjs::APP_ROUTER_EXTENSIONS {
        let candidate = format!("{dir}/layout.{ext}");
        let path = project.join(&candidate);
        if path.is_file() && !path.is_symlink() {
            return Some(candidate);
        }
    }
    None
}

fn layout_chain(project: &Path, page_file: &str, app: &Path) -> Vec<String> {
    let Some(root) = project.canonicalize().ok() else {
        return Vec::new();
    };
    let Some(selected) = app.canonicalize().ok() else {
        return Vec::new();
    };
    let Some(prefix) = selected.strip_prefix(&root).ok() else {
        return Vec::new();
    };
    let Some(relative) = Path::new(page_file)
        .strip_prefix(prefix)
        .ok()
        .and_then(Path::to_str)
    else {
        return Vec::new();
    };
    let (base, rest) = if let Some(rest) = relative.strip_prefix("src/app/") {
        ("src/app", rest)
    } else if let Some(rest) = relative.strip_prefix("app/") {
        ("app", rest)
    } else {
        return Vec::new();
    };
    let base = prefix.join(base).to_string_lossy().replace('\\', "/");
    let mut dirs = vec![base.to_owned()];
    let mut current = base.to_owned();
    let segments: Vec<&str> = rest.split('/').collect();
    for segment in &segments[..segments.len().saturating_sub(1)] {
        current.push('/');
        current.push_str(segment);
        dirs.push(current.clone());
    }
    dirs.into_iter()
        .filter_map(|dir| layout_file_in_dir(project, &dir))
        .collect()
}

fn route_entries_for_app(
    project: &Path,
    app: &Path,
    routes: &[NextAppRoute],
) -> (Vec<PathBuf>, BTreeMap<String, Vec<String>>) {
    let mut entries = BTreeSet::new();
    let mut chains = BTreeMap::new();
    for route in routes {
        let file_name = Path::new(&route.file)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("");
        if !dui_core::nextjs::is_app_router_page_file(file_name) || chains.contains_key(&route.file)
        {
            continue;
        }
        let layouts = layout_chain(project, &route.file, app);
        for file in layouts.iter().chain(std::iter::once(&route.file)) {
            entries.insert(file.clone());
        }
        chains.insert(route.file.clone(), layouts);
    }
    // Put root layouts first so document style and theme evidence are extracted before page-only modules.
    let mut entries: Vec<String> = entries.into_iter().collect();
    entries.sort_by(|a, b| {
        let depth = |path: &String| path.matches('/').count();
        depth(a).cmp(&depth(b)).then(a.cmp(b))
    });
    (entries.into_iter().map(PathBuf::from).collect(), chains)
}

fn route_entries(
    project: &Path,
    routes: &[NextAppRoute],
) -> (Vec<PathBuf>, BTreeMap<String, Vec<String>>) {
    let Ok(app) = app_root(project) else {
        return (Vec::new(), BTreeMap::new());
    };
    route_entries_for_app(project, &app, routes)
}

enum DefaultPageResolution {
    Component(String),
    Redirect(dui_lang_typescript::ModuleDefaultRedirect),
    NonRenderable,
}

fn resolve_default_page(
    model: &sm::SourceModel,
    defaults: &dui_lang_typescript::ModuleDefaultExports,
    file: &str,
) -> Result<DefaultPageResolution, sm::Diagnostic> {
    match defaults.get(file) {
        Some(dui_lang_typescript::ModuleDefaultExport::Resolved {
            file,
            name,
            renderable: true,
            ..
        }) => {
            let id = format!("{file}#{name}");
            Ok(model
                .component(&id)
                .map(|_| DefaultPageResolution::Component(id))
                .unwrap_or(DefaultPageResolution::NonRenderable))
        }
        Some(dui_lang_typescript::ModuleDefaultExport::Resolved {
            renderable: false,
            redirect: Some(redirect),
            ..
        }) => Ok(DefaultPageResolution::Redirect(redirect.clone())),
        Some(dui_lang_typescript::ModuleDefaultExport::Resolved {
            renderable: false,
            redirect: None,
            ..
        }) => Ok(DefaultPageResolution::NonRenderable),
        Some(dui_lang_typescript::ModuleDefaultExport::Unresolved { reason, location }) => {
            Err(sm::Diagnostic {
                code: "unresolved-default-export".into(),
                message: format!("{file}: {reason}"),
                location: location.clone(),
            })
        }
        None => Err(sm::Diagnostic {
            code: "unresolved-default-export".into(),
            message: format!("{file}: parsed module export evidence is missing"),
            location: None,
        }),
    }
}

fn default_component_id(
    model: &sm::SourceModel,
    defaults: &dui_lang_typescript::ModuleDefaultExports,
    file: &str,
) -> Result<Option<String>, sm::Diagnostic> {
    match resolve_default_page(model, defaults, file)? {
        DefaultPageResolution::Component(id) => Ok(Some(id)),
        DefaultPageResolution::Redirect(_) | DefaultPageResolution::NonRenderable => Ok(None),
    }
}

fn push_unique_diagnostic(model: &mut sm::SourceModel, diagnostic: sm::Diagnostic) {
    if !model
        .diagnostics
        .iter()
        .any(|existing| existing.code == diagnostic.code && existing.message == diagnostic.message)
    {
        model.diagnostics.push(diagnostic);
    }
}

fn compose_instance(
    chain: &[String],
    index: usize,
    component_id: &str,
    suffix: String,
    location: &sm::Location,
) -> sm::Node {
    let id = format!("{component_id}@{suffix}");
    let children = if index + 1 < chain.len() {
        vec![compose_instance(
            chain,
            index + 1,
            component_id,
            format!("{suffix}.0"),
            location,
        )]
    } else {
        vec![]
    };
    sm::Node::Instance(sm::Instance {
        prop_sources: Vec::new(),
        id,
        component: chain[index].clone(),
        props: BTreeMap::new(),
        children,
        location: location.clone(),
    })
}

fn copy_screen_style_evidence(
    document: &mut sm::DocumentStyle,
    screen: &str,
    sources: &[sm::ScreenStyleEvidence],
) {
    for source in sources {
        for kind in &source.observed {
            document.record_style_evidence(screen, Some(*kind), None);
        }
        for sheet in &source.unreadable_stylesheets {
            document.record_style_evidence(screen, None, Some(sheet.clone()));
        }
        for sheet in &source.readable_stylesheets {
            document.record_readable_stylesheet(screen, None, sheet.clone());
        }
    }
}

/// Attach Next.js App Router page modules and their nested layout chain as explicit route screens.
/// Redirect-only page entries are recorded as `RedirectEdge` declarations rather than screens.
/// Unsupported default-export shapes simply produce no composed route rather than invented UI.
pub(crate) fn attach_route_model(
    project: &Path,
    model: sm::SourceModel,
    routes: &[NextAppRoute],
    default_exports: &dui_lang_typescript::ModuleDefaultExports,
) -> Result<sm::SourceModel, String> {
    let app = app_root(project)?;
    attach_route_model_for_app(project, &app, model, routes, default_exports)
}

pub(crate) fn attach_route_model_for_app(
    project: &Path,
    app: &Path,
    mut model: sm::SourceModel,
    routes: &[NextAppRoute],
    default_exports: &dui_lang_typescript::ModuleDefaultExports,
) -> Result<sm::SourceModel, String> {
    let prior_style_evidence = model
        .document_style
        .as_ref()
        .map(|document| document.style_evidence.clone())
        .unwrap_or_default();
    if let Some(document) = model.document_style.as_mut() {
        document.style_evidence.clear();
    }
    model.screens.clear();
    // component() uses sorted IDs. Keep synthetic roots separate until every
    // page (including repeated instances of the same page) has been resolved.
    let mut route_components = Vec::new();
    let mut seen_screens = BTreeSet::new();
    let mut seen_redirects = BTreeSet::new();
    let (_, chains) = route_entries_for_app(project, app, routes);
    for route in routes {
        let page = match resolve_default_page(&model, default_exports, &route.file) {
            Ok(DefaultPageResolution::Component(page)) => page,
            Ok(DefaultPageResolution::Redirect(redirect)) => {
                let (to, evidence, location) = match redirect {
                    dui_lang_typescript::ModuleDefaultRedirect::Route {
                        route: target,
                        evidence,
                        location,
                    } => (
                        sm::RedirectTarget::Route { route: target },
                        evidence,
                        location,
                    ),
                    dui_lang_typescript::ModuleDefaultRedirect::Unresolved {
                        reason,
                        evidence,
                        location,
                    } => (
                        sm::RedirectTarget::Unresolved { reason },
                        evidence,
                        location,
                    ),
                };
                if route.is_dynamic {
                    push_unique_diagnostic(
                        &mut model,
                        sm::Diagnostic {
                            code: "dynamic-redirect-page".into(),
                            message: format!(
                                "{}: dynamic route template {} redirects via {evidence}; concrete redirect source paths are not invented",
                                route.file, route.path
                            ),
                            location: Some(location),
                        },
                    );
                    continue;
                }
                let redirect_id = format!("redirect:{}", route.path);
                if !seen_redirects.insert(redirect_id.clone())
                    || seen_screens.contains(&format!("route:{}", route.path))
                {
                    push_unique_diagnostic(
                        &mut model,
                        sm::Diagnostic {
                            code: "duplicate-route".into(),
                            message: route.path.clone(),
                            location: Some(location),
                        },
                    );
                    continue;
                }
                model.redirect_edges.push(sm::RedirectEdge {
                    id: redirect_id,
                    from: route.path.clone(),
                    to,
                    origin: sm::Origin::Syntax,
                    evidence,
                    location,
                });
                continue;
            }
            Ok(DefaultPageResolution::NonRenderable) => {
                push_unique_diagnostic(
                    &mut model,
                    sm::Diagnostic {
                        code: "unsupported-next-page-export".into(),
                        message: route.file.clone(),
                        location: None,
                    },
                );
                continue;
            }
            Err(diagnostic) => {
                push_unique_diagnostic(&mut model, diagnostic);
                continue;
            }
        };
        let screen_id = format!("route:{}", route.path);
        if !seen_screens.insert(screen_id.clone())
            || seen_redirects.contains(&format!("redirect:{}", route.path))
        {
            let location = model.component(&page).map(|c| c.location.clone());
            push_unique_diagnostic(
                &mut model,
                sm::Diagnostic {
                    code: "duplicate-route".into(),
                    message: route.path.clone(),
                    location,
                },
            );
            continue;
        }
        let mut layout_ids = Vec::new();
        for layout in chains.get(&route.file).into_iter().flatten() {
            match default_component_id(&model, default_exports, layout) {
                Ok(Some(component)) => layout_ids.push(component),
                Ok(None) => push_unique_diagnostic(
                    &mut model,
                    sm::Diagnostic {
                        code: "unsupported-next-page-export".into(),
                        message: layout.clone(),
                        location: None,
                    },
                ),
                Err(diagnostic) => push_unique_diagnostic(&mut model, diagnostic),
            }
        }
        let mut chain = layout_ids.clone();
        chain.push(page.clone());
        let (page_name, page_location) = model
            .component(&page)
            .map(|component| (component.name.clone(), component.location.clone()))
            .ok_or_else(|| format!("missing extracted page component {page}"))?;
        let component_id = format!("next-app-router:{}#route", route.path);
        let root = compose_instance(&chain, 0, &component_id, "0".into(), &page_location);
        route_components.push(sm::Component {
            id: component_id.clone(),
            name: format!("{} route", route.path),
            location: page_location.clone(),
            slots: vec![],
            root,
        });
        model.screens.push(sm::Screen {
            route_template: route.is_dynamic.then(|| route.path.clone()),
            id: screen_id.clone(),
            name: page_name,
            route: (!route.is_dynamic).then(|| route.path.clone()),
            component: component_id,
            layout_chain: layout_ids,
            origin: sm::Origin::Syntax,
            location: page_location,
        });
        // The extracted document evidence is global to the generated documents; the pre-composition
        // screen id is only the carrier required by the schema. Route composition replaces those
        // component screens, so reunite the deduplicated document evidence with every composed route.
        if !prior_style_evidence.is_empty() {
            copy_screen_style_evidence(
                model
                    .document_style
                    .get_or_insert_with(sm::DocumentStyle::default),
                &screen_id,
                &prior_style_evidence,
            );
        }
    }
    let concrete_screens: BTreeMap<&str, String> = model
        .screens
        .iter()
        .filter_map(|screen| {
            screen
                .route
                .as_deref()
                .map(|route| (sm::normalize_route(route), screen.id.clone()))
        })
        .collect();
    for edge in &mut model.edges {
        if let sm::EdgeTarget::Route { route } = &edge.to
            && let Some(screen) = concrete_screens.get(sm::normalize_route(route))
        {
            edge.to = sm::EdgeTarget::Screen {
                screen: screen.clone(),
            };
        }
    }
    model.components.extend(route_components);
    model.components.sort_by(|a, b| a.id.cmp(&b.id));
    model.screens.sort_by(|a, b| a.id.cmp(&b.id));
    model.edges.sort_by(|a, b| a.id.cmp(&b.id));
    model.redirect_edges.sort_by(|a, b| a.id.cmp(&b.id));
    model
        .diagnostics
        .sort_by(|a, b| a.code.cmp(&b.code).then(a.message.cmp(&b.message)));
    dui_lang_typescript::attach_next_display_styles(project, &mut model);
    sm::validate(&model).map_err(|errs| format!("invalid Next.js route source model: {errs:?}"))?;
    Ok(model)
}

#[cfg(test)]
fn extracted_route_model(
    project: &Path,
) -> Result<Option<(sm::SourceModel, Vec<PathBuf>)>, String> {
    extract_inventory(
        project,
        &states::Inventory::load(project)?.routes,
        &mut json!({}),
    )
}

fn extract_inventory(
    project: &Path,
    routes: &[NextAppRoute],
    discovery: &mut Value,
) -> Result<Option<(sm::SourceModel, Vec<PathBuf>)>, String> {
    if routes.is_empty() {
        return Ok(None);
    }
    let (entries, _) = route_entries(project, routes);
    if entries.is_empty() {
        return Ok(None);
    }
    let mut semantic_service = crate::tsx_map::start_semantic_service(project);
    let (extracted, default_exports) =
        dui_lang_typescript::extract_entries_with_oracle_and_defaults(
            project,
            &entries,
            semantic_service.as_deref_mut(),
        )?;
    if let Ok(Some(oracle)) =
        crate::tsx_map::query_semantic_overlay_once(semantic_service, project, &extracted)
    {
        let domains =
            crate::source_inputs::compiler_state_domains(&extracted, Some(&oracle), project);
        if !domains.is_empty() {
            discovery["compilerStateDomains"] = json!(domains);
        }
    }
    attach_route_model(project, extracted, routes, &default_exports)
        .map(|model| Some((model, entries)))
}

fn merge_model_nodes(graph_nodes: &mut Vec<Value>, projected: Vec<Value>) {
    let mut indices = BTreeMap::new();
    for (index, node) in graph_nodes.iter().enumerate() {
        if let Some(id) = node["id"].as_str() {
            indices.entry(id.to_owned()).or_insert(index);
        }
    }
    for projected_node in projected {
        let id = projected_node["id"].as_str().unwrap_or_default().to_owned();
        if let Some(&index) = indices.get(&id) {
            let existing = &mut graph_nodes[index];
            let discovered = existing.get("discoveredFrom").cloned();
            *existing = projected_node;
            if let Some(discovered) = discovered {
                existing["discoveredFrom"] = discovered;
            }
        } else {
            indices.insert(id, graph_nodes.len());
            graph_nodes.push(projected_node);
        }
    }
}

fn merge_model_edges(graph_edges: &mut Vec<Value>, projected: Vec<Value>) {
    graph_edges
        .retain(|edge| edge.get("modelEdge").is_none() && edge.get("modelRedirect").is_none());
    for edge in projected {
        let duplicate = graph_edges.iter().any(|existing| {
            existing["source"] == edge["source"]
                && existing["target"] == edge["target"]
                && existing["kind"] == edge["kind"]
                && existing.get("modelEdge").is_some() == edge.get("modelEdge").is_some()
                && existing.get("modelRedirect") == edge.get("modelRedirect")
        });
        if !duplicate {
            graph_edges.push(edge);
        }
    }
}

pub(crate) fn merge_projected_graph(
    nodes: &[Value],
    edges: &[Value],
    model: &sm::SourceModel,
) -> (Vec<Value>, Vec<Value>) {
    let projection = crate::tsx_map::project_model(model);
    let redirect_node_ids: BTreeSet<String> = model
        .redirect_edges
        .iter()
        .map(|edge| format!("route:{}", edge.from))
        .collect();
    let mut nodes: Vec<Value> = nodes
        .iter()
        .filter(|node| {
            node["id"]
                .as_str()
                .is_none_or(|id| !redirect_node_ids.contains(id))
        })
        .cloned()
        .collect();
    let mut edges = edges.to_vec();
    merge_model_nodes(&mut nodes, projection.nodes);
    merge_model_edges(&mut edges, projection.edges);
    (nodes, edges)
}

const NEXT_EXECUTION_VIEW: &str = "browserless-next";
const NEXT_EXECUTION_MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;
const NEXT_EXECUTION_MAX_TOTAL_BYTES: u64 = 256 * 1024 * 1024;

fn project_relative_path(project: &Path, path: &Path) -> Option<String> {
    let project = project.canonicalize().ok()?;
    let path = path.canonicalize().ok()?;
    path.strip_prefix(project)
        .ok()
        .map(|path| path.to_string_lossy().replace('\\', "/"))
}

fn read_json_object(path: &Path) -> Option<serde_json::Map<String, Value>> {
    serde_json::from_slice::<Value>(&fs::read(path).ok()?)
        .ok()?
        .as_object()
        .cloned()
}

fn server_route_entries(app: &Path) -> BTreeMap<String, String> {
    let Some(routes) = read_json_object(&app.join(".next/app-path-routes-manifest.json")) else {
        return BTreeMap::new();
    };
    let Some(entries) = read_json_object(&app.join(".next/server/app-paths-manifest.json")) else {
        return BTreeMap::new();
    };
    let mut out = BTreeMap::new();
    for (internal, route) in routes {
        let Some(route) = route.as_str() else {
            continue;
        };
        let Some(entry) = entries.get(&internal).and_then(Value::as_str) else {
            continue;
        };
        out.insert(route.to_owned(), format!(".next/server/{entry}"));
    }
    out
}

fn official_route_matchers(app: &Path) -> BTreeMap<String, Value> {
    let Some(manifest) = read_json_object(&app.join(".next/routes-manifest.json")) else {
        return BTreeMap::new();
    };
    let mut out = BTreeMap::new();
    for key in ["staticRoutes", "dynamicRoutes"] {
        let Some(routes) = manifest.get(key).and_then(Value::as_array) else {
            continue;
        };
        for route in routes {
            let Some(page) = route.get("page").and_then(Value::as_str) else {
                continue;
            };
            if route.get("regex").and_then(Value::as_str).is_some() {
                out.insert(page.to_owned(), route.clone());
            }
        }
    }
    out
}

fn route_shell_name(route: &str) -> String {
    let trimmed = route.trim_matches('/');
    if trimmed.is_empty() {
        "index.html".to_owned()
    } else {
        format!("{trimmed}.html")
    }
}

fn copy_file_bounded(source: &Path, target: &Path, total: &mut u64) -> Result<bool, String> {
    let metadata = fs::metadata(source).map_err(|error| error.to_string())?;
    if !metadata.is_file() {
        return Ok(false);
    }
    let len = metadata.len();
    if len > NEXT_EXECUTION_MAX_FILE_BYTES
        || total.saturating_add(len) > NEXT_EXECUTION_MAX_TOTAL_BYTES
    {
        return Err(format!(
            "Next.js execution assets exceed the bounded archive size at {}",
            source.display()
        ));
    }
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    fs::copy(source, target).map_err(|error| error.to_string())?;
    *total += len;
    Ok(true)
}

fn copy_directory_bounded(source: &Path, target: &Path, total: &mut u64) -> Result<(), String> {
    if !source.is_dir() {
        return Ok(());
    }
    let mut stack = vec![source.to_path_buf()];
    while let Some(directory) = stack.pop() {
        let mut children: Vec<PathBuf> = fs::read_dir(&directory)
            .map_err(|error| error.to_string())?
            .flatten()
            .map(|entry| entry.path())
            .collect();
        children.sort();
        for path in children {
            // Build output is normally plain files and directories. Links are not followed:
            // execution evidence must stay inside the inspected build tree.
            if path.is_symlink() {
                continue;
            }
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            let relative = path
                .strip_prefix(source)
                .map_err(|error| error.to_string())?;
            copy_file_bounded(&path, &target.join(relative), total)?;
        }
    }
    Ok(())
}

fn execution_state_mut(inputs: &mut Value) -> Option<&mut serde_json::Map<String, Value>> {
    inputs
        .get_mut("states")?
        .as_object_mut()?
        .get_mut("default")?
        .as_object_mut()
}

fn execution_object_mut(inputs: &mut Value) -> Option<&mut serde_json::Map<String, Value>> {
    let state = execution_state_mut(inputs)?;
    if state.get("execution").is_some() && !state.get("execution").is_some_and(Value::is_object) {
        return None;
    }
    state
        .entry("execution")
        .or_insert_with(|| json!({}))
        .as_object_mut()
}

fn attach_execution_inputs(
    project: &Path,
    out: &Path,
    model: &mut sm::SourceModel,
    inputs: &mut Value,
) -> Result<(), String> {
    let app = app_root(project)?;
    let server_app = app.join(".next/server/app");
    let static_dir = app.join(".next/static");
    let view = out.join(NEXT_EXECUTION_VIEW);
    let mut route_shells = serde_json::Map::new();
    let build_missing = !server_app.is_dir();
    let server_entries = server_route_entries(&app);
    let route_matchers = official_route_matchers(&app);
    let server_contract = crate::server_contracts::contract("next")
        .and_then(|contract| contract.get("handler").cloned())
        .unwrap_or(Value::Null);
    let mut staged_routes = 0usize;
    let mut total = 0u64;
    for screen in &model.screens {
        let Some(route) = screen.route.as_deref() else {
            continue;
        };
        let shell_name = route_shell_name(route);
        let source = server_app.join(&shell_name);
        let mut entry = serde_json::Map::new();
        if build_missing {
            entry.insert(
                "reason".into(),
                json!(format!(
                    "route {route}: no Next.js production build output was found at .next/server/app"
                )),
            );
        } else if !source.is_file() {
            entry.insert(
                "reason".into(),
                json!(format!(
                    "route {route}: no prerendered HTML document was emitted at .next/server/app/{shell_name}"
                )),
            );
        } else {
            let target = view.join("shells").join(&shell_name);
            copy_file_bounded(&source, &target, &mut total)?;
            entry.insert(
                "html".into(),
                json!(format!("{NEXT_EXECUTION_VIEW}/shells/{shell_name}")),
            );
            entry.insert("routeShell".into(), json!(true));
            if let Some(artifact) = crate::document_ancestry::artifact_path_for_html(&source)
                && artifact.is_file()
            {
                match crate::document_ancestry::validate_shell_artifact(
                    project, &app, model, route, &source, &artifact,
                ) {
                    Ok((proofs, mapping_sha256)) => {
                        let mapping_target = crate::document_ancestry::artifact_path_for_html(
                            &target,
                        )
                        .ok_or_else(|| "invalid archived ancestry mapping path".to_owned())?;
                        copy_file_bounded(&artifact, &mapping_target, &mut total)?;
                        let mapping = mapping_target
                            .strip_prefix(out)
                            .map_err(|error| error.to_string())?
                            .to_string_lossy()
                            .replace('\\', "/");
                        let count = proofs.len();
                        model.document_ancestry.extend(proofs);
                        entry.insert(
                            "documentAncestry".into(),
                            json!({
                                "status": "proven",
                                "mapping": mapping,
                                "mappingSha256": mapping_sha256,
                                "proofs": count,
                            }),
                        );
                    }
                    Err(reason) => {
                        entry.insert(
                            "documentAncestry".into(),
                            json!({
                                "status": "unverified",
                                "reason": reason,
                            }),
                        );
                    }
                }
            }
            staged_routes += 1;
        }
        if !entry.contains_key("html")
            && let Some(server_entry) = server_entries.get(route)
        {
            let build_output = project_relative_path(project, &app.join(".next"));
            let dependency_root = project_relative_path(project, &app.join("node_modules"));
            if let Some(build_output) = build_output {
                entry.insert(
                    "server".into(),
                    json!({
                        "buildOutput": build_output,
                        "entry": server_entry,
                        "dependencyRoots": dependency_root.into_iter().collect::<Vec<_>>(),
                        "route": route,
                        "matcher": route_matchers.get(route).cloned().unwrap_or(Value::Null),
                        "contract": server_contract,
                    }),
                );
            }
        }
        route_shells.insert(route.to_owned(), Value::Object(entry));
    }
    model.document_ancestry.sort_by(|left, right| {
        (&left.route, &left.parent.element, &left.child.element).cmp(&(
            &right.route,
            &right.parent.element,
            &right.child.element,
        ))
    });
    model.document_ancestry.dedup_by(|left, right| {
        left.route == right.route
            && left.parent.element == right.parent.element
            && left.child.element == right.child.element
    });
    if staged_routes > 0 {
        copy_directory_bounded(&static_dir, &view.join("_next/static"), &mut total)?;
        copy_directory_bounded(&app.join("public"), &view, &mut total)?;
    }
    let Some(execution) = execution_object_mut(inputs) else {
        return Err(
            "cannot record Next.js execution evidence in the default sourceInputs state".into(),
        );
    };
    if staged_routes > 0 {
        execution.insert("artifactRoot".into(), json!(NEXT_EXECUTION_VIEW));
        execution.insert("classicScripts".into(), json!("document-order"));
    }
    execution.insert("routeShells".into(), Value::Object(route_shells));
    Ok(())
}

fn integrate_archive_model(
    report: &mut Value,
    project: &Path,
    out: &Path,
    mut model: sm::SourceModel,
    entries: &[PathBuf],
) -> Result<(), String> {
    let mut inputs = crate::source_inputs::configured(project, &model)
        .map_err(|(_, error)| error.to_string())?;
    if let Some(inputs) = inputs.as_mut() {
        attach_execution_inputs(project, out, &mut model, inputs)?;
        crate::source_inputs::store_archive(&out.join(crate::source_inputs::ARCHIVE_FILE), inputs)
            .map_err(|(_, error)| error.to_string())?;
    }
    crate::analysis::store_serialized(&out.join("source-model.json"), &model)
        .map_err(|(_, error)| error.to_string())?;
    crate::tsx_map::copy_font_assets(project, out, &model)?;
    let mut graph: Value = serde_json::from_slice(
        &fs::read(out.join("graph.json")).map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())?;
    let nodes = graph["nodes"].as_array().cloned().unwrap_or_default();
    let edges = graph["edges"].as_array().cloned().unwrap_or_default();
    let (nodes, edges) = merge_projected_graph(&nodes, &edges, &model);
    graph["nodes"] = json!(nodes);
    graph["edges"] = json!(edges);
    let entry_values: Vec<Value> = entries
        .iter()
        .filter_map(|entry| entry.to_str().map(|entry| json!(entry)))
        .collect();
    graph["sourceModel"] = json!("source-model.json");
    graph["sourceEntries"] = json!(entry_values);
    if let Some(first) = entry_values.first() {
        graph["sourceEntry"] = first.clone();
    }
    if out.join(crate::source_inputs::ARCHIVE_FILE).is_file() {
        graph["sourceInputs"] = json!(crate::source_inputs::ARCHIVE_FILE);
    }
    let projection = crate::tsx_map::project_model(&model);
    graph["screenDiscovery"] = report["screenDiscovery"].clone();
    let mut source_model_discovery = json!({
        "kind":"next-app-router",
        "declared":model.screens.len(),
        "resolvedRelations":projection.discovery["resolvedRelations"],
        "unresolvedRelations":projection.discovery["unresolvedRelations"],
        "diagnostics":model.diagnostics,
    });
    if let Some(redirects) = projection.discovery.get("redirects") {
        source_model_discovery["redirects"] = redirects.clone();
    }
    if let Some(templates) = projection.discovery.get("routeTemplates") {
        source_model_discovery["routeTemplates"] = templates.clone();
    }
    if let Some(concrete) = projection.discovery.get("concreteRoutes") {
        source_model_discovery["concreteRoutes"] = concrete.clone();
    }
    graph["screenDiscovery"]["sourceModel"] = source_model_discovery;
    report["screenDiscovery"] = graph["screenDiscovery"].clone();
    report["sourceModel"] = graph["sourceModel"].clone();
    report["sourceEntries"] = graph["sourceEntries"].clone();
    if let Some(first) = graph.get("sourceEntry") {
        report["sourceEntry"] = first.clone();
    }
    if graph.get("sourceInputs").is_some() {
        report["sourceInputs"] = json!(crate::source_inputs::ARCHIVE_FILE);
    }
    crate::expanded_archive::attach_to_archive(out, &model, inputs.as_ref(), &mut graph, report)
        .map_err(|(_, error)| error.to_string())?;
    crate::analysis::store(&out.join("graph.json"), &graph)
        .map_err(|(_, error)| error.to_string())?;
    Ok(())
}

fn next_binary(project: &Path) -> Option<PathBuf> {
    if let Some(explicit) = std::env::var_os("DUI_NEXT_BIN") {
        let path = PathBuf::from(explicit);
        return path.is_file().then_some(path);
    }
    let local_bin = project.join("node_modules/.bin/next");
    if local_bin.is_file() {
        return Some(local_bin);
    }
    Command::new("next")
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .ok()
        .filter(|s| s.success())
        .map(|_| PathBuf::from("next"))
}

pub(crate) fn model_routes(project: &Path) -> Result<Vec<NextAppRoute>, String> {
    Ok(states::Inventory::load(project)?.routes)
}

pub(crate) fn discover_app_routes(project: &Path) -> Vec<NextAppRoute> {
    app_root(project).map_or_else(|_| Vec::new(), |app| discover_in_app(project, &app))
}

pub(crate) struct LayoutAppDiscovery {
    pub app_dir: PathBuf,
    pub routes: Vec<NextAppRoute>,
    pub entries: Vec<PathBuf>,
}

pub(crate) fn discover_for_layout_entry(
    project_dir: &Path,
    source_root: &Path,
    member_entry: &str,
) -> Option<LayoutAppDiscovery> {
    let (app_subpath, router_subpath) =
        dui_core::nextjs::parse_app_router_root_layout(member_entry)?;
    let app_dir = if app_subpath.is_empty() {
        project_dir.to_path_buf()
    } else {
        project_dir.join(&app_subpath)
    };
    let router_dir = project_dir.join(&router_subpath);
    let routes = discover_in_router_dir(source_root, &app_dir, &router_dir);
    if routes.is_empty() {
        return None;
    }
    let (entries, _) = route_entries_for_app(source_root, &app_dir, &routes);
    if entries.is_empty() {
        return None;
    }
    Some(LayoutAppDiscovery {
        app_dir,
        routes,
        entries,
    })
}

pub(crate) fn discover_root_layout_entry(project: &Path) -> Option<PathBuf> {
    let root = project.canonicalize().ok()?;
    for router_dir_name in ["app", "src/app"] {
        let router_dir = root.join(router_dir_name);
        if !router_dir.is_dir() {
            continue;
        }
        let Ok(canonical_router) = router_dir.canonicalize() else {
            continue;
        };
        if !canonical_router.starts_with(&root) {
            continue;
        }
        let Some(layout_rel) = layout_file_in_dir(&root, router_dir_name) else {
            continue;
        };
        let routes = discover_in_router_dir(&root, &root, &router_dir);
        if !routes.is_empty() {
            return Some(PathBuf::from(layout_rel));
        }
    }
    None
}

fn discover_in_router_dir(source_root: &Path, app: &Path, router_dir: &Path) -> Vec<NextAppRoute> {
    let Ok(project_root) = source_root.canonicalize() else {
        return Vec::new();
    };
    let Ok(selected) = app.canonicalize() else {
        return Vec::new();
    };
    if !selected.starts_with(&project_root) || !router_dir.is_dir() {
        return Vec::new();
    }
    // Nested symlinks are skipped below. This initial directory is enqueued
    // first, so a link that resolves outside the selection must not be walked.
    let Ok(canonical) = router_dir.canonicalize() else {
        return Vec::new();
    };
    if !canonical.starts_with(&selected) {
        return Vec::new();
    }
    let mut routes = Vec::new();
    let mut stack = vec![router_dir.to_path_buf()];
    while let Some(cur) = stack.pop() {
        let Ok(entries) = fs::read_dir(&cur) else {
            continue;
        };
        let mut children: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        children.sort();
        for path in children {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if name.starts_with('.') || name == "node_modules" {
                continue;
            }
            if path.is_symlink() {
                continue;
            }
            if path.is_dir() {
                stack.push(path);
            } else if path.is_file()
                && let Ok(rel) = path.strip_prefix(&selected)
            {
                let rel_str = rel.to_string_lossy().replace('\\', "/");
                if let Ok(source) = fs::read_to_string(&path)
                    && let Some(mut route) = build_next_route(&rel_str, &source)
                    && let Ok(workspace_file) = path.strip_prefix(&project_root)
                {
                    route.file = workspace_file.to_string_lossy().replace('\\', "/");
                    routes.push(route);
                }
            }
        }
    }
    routes.sort_by(|a, b| a.path.cmp(&b.path).then(a.file.cmp(&b.file)));
    routes
}

fn discover_in_app(project: &Path, app: &Path) -> Vec<NextAppRoute> {
    let Ok(selected) = app.canonicalize() else {
        return Vec::new();
    };
    let mut routes = Vec::new();
    for candidate in ["app", "src/app"] {
        let dir = selected.join(candidate);
        routes.extend(discover_in_router_dir(project, &selected, &dir));
    }
    routes.sort_by(|a, b| a.path.cmp(&b.path).then(a.file.cmp(&b.file)));
    routes
}

fn next_host_spec(project: &Path, spec: &Value) -> Result<Value, UnrenderableReason> {
    if let Some(url) = spec["url"].as_str() {
        return Ok(json!({ "host": "url", "url": url }));
    }
    if let Some(cmd) = spec.get("command") {
        let mut mapped = spec.clone();
        mapped["host"] = json!("command");
        mapped["command"] = cmd.clone();
        return Ok(mapped);
    }
    if let Some(static_root) = spec["staticRoot"].as_str() {
        return Ok(json!({
            "host": "static",
            "root": static_root,
            "spaFallback": spec["spaFallback"].as_bool().unwrap_or(false),
        }));
    }
    let Some(next_bin) = next_binary(project) else {
        return Err(UnrenderableReason::new(
            "no-next-binary",
            "next executable not found (install Next.js 16 or pass `url`/`command`/`staticRoot`)",
        ));
    };
    let mut mapped = spec.clone();
    mapped["host"] = json!("command");
    mapped["command"] = json!([
        next_bin.to_string_lossy().into_owned(),
        "dev",
        "--hostname",
        "127.0.0.1"
    ]);
    Ok(mapped)
}

struct NextJsOracle;

impl TypeOracle for NextJsOracle {
    fn facts(&self, project: &Path, spec: &Path) -> Reply {
        let mut facts = NoopOracle.facts(project, spec)?;
        let routes = discover_app_routes(project);
        let server_components: Vec<&NextAppRoute> =
            routes.iter().filter(|r| !r.is_client_component).collect();
        facts["host"] = json!("next");
        facts["nextRoutes"] = json!(routes);
        facts["serverComponentBoundaries"] = json!(server_components);
        facts["sourceFiles"] = json!(collect_static_source_files(project, "."));
        Ok(facts)
    }
}

struct LazyNextBrowser<'a> {
    project: &'a Path,
    host_spec: Value,
    exe: PathBuf,
    profile: Option<tempfile::TempDir>,
    session: Option<UniversalSession>,
    browser: Option<Browser>,
}

impl Renderer for LazyNextBrowser<'_> {
    fn capture(
        &mut self,
        spec: &Value,
        input: &Value,
        width: u32,
        image: &Path,
    ) -> Result<Value, Box<dyn std::error::Error>> {
        if self.browser.is_none() {
            let session = start_universal_session(self.project, &self.host_spec)
                .map_err(|(_, v)| v.to_string())?;
            let profile = tempfile::tempdir()?;
            let browser = Browser::local(&self.exe, profile.path(), session.port())?;
            self.session = Some(session);
            self.profile = Some(profile);
            self.browser = Some(browser);
        }
        let browser = self.browser.as_mut().ok_or("browser unavailable")?;
        browser.capture(spec, input, width, image)
    }
}

pub(crate) struct NextJsWebSurface;

impl SurfaceAdapter for NextJsWebSurface {
    fn descriptor(&self) -> SurfaceDescriptor {
        SurfaceDescriptor {
            id: SURFACE_NEXTJS_WEB.into(),
            kind: SurfaceKind::Web,
            tier: SupportTier::Universal,
            host_kinds: vec!["next".into(), "nextjs".into()],
            capabilities: SurfaceCapabilities {
                state_injection: false,
                live_edit: false,
                link_discovery: true,
                render_tree: true,
                box_model: true,
                pixel_capture: true,
            },
        }
    }

    fn oracle(&self) -> &dyn TypeOracle {
        &NextJsOracle
    }

    fn check_env(&self) -> Result<(), UnrenderableReason> {
        let exe = crate::chromium::executable();
        if exe.is_file() {
            Ok(())
        } else {
            Err(UnrenderableReason::new(
                "no-browser",
                crate::chromium::missing_detail(),
            ))
        }
    }

    fn run(&self, project: &Path, spec: &Path, out: &Path, force: bool) -> Reply {
        // Discovery turns an invalid appRoot into no routes, so the map would still
        // publish a successful plan. Fail the command before that plan is written.
        let inventory = states::Inventory::load(project).map_err(|error| failure(2, &error))?;
        let manifest_spec: Value =
            serde_json::from_slice(&fs::read(spec).map_err(|e| failure(2, &e.to_string()))?)
                .map_err(|e| failure(2, &e.to_string()))?;
        let plan_only = manifest_spec["capture"] == false;
        let host_spec = if plan_only {
            Value::Null
        } else {
            match next_host_spec(project, &manifest_spec) {
                Ok(h) => h,
                Err(reason) => {
                    let reply = crate::surface::unrenderable_reply(SURFACE_NEXTJS_WEB, &reason);
                    let _ = fs::create_dir_all(out);
                    let _ = analysis::store(&out.join("report.json"), &reply);
                    return Err((5, reply));
                }
            }
        };
        let facts = analysis::analyze_with_oracle(self.oracle(), project, spec)?;

        let mut source_discovery_notes = json!({});
        let extracted = extract_inventory(project, &inventory.routes, &mut source_discovery_notes);
        let redirect_routes: BTreeSet<String> = extracted
            .as_ref()
            .ok()
            .and_then(|opt| opt.as_ref())
            .map(|(model, _)| {
                model
                    .redirect_edges
                    .iter()
                    .map(|edge| edge.from.clone())
                    .collect()
            })
            .unwrap_or_default();

        let mut effective_spec = manifest_spec;
        let locale_evidence = analysis::resolve_locales(&effective_spec, Some(&inventory.app));
        analysis::plan_routes(
            &mut effective_spec,
            inventory
                .declared
                .iter()
                .filter(|r| !r.is_dynamic && !redirect_routes.contains(&r.path))
                .map(|r| r.path.as_str()),
            &inventory.states,
            &locale_evidence.0,
        )?;
        let discovered_routes = &inventory.declared;

        let exe = crate::chromium::executable();
        let browser_version = if plan_only {
            None
        } else {
            crate::chromium::version_tag(&exe)
        };
        let mut lazy = LazyNextBrowser {
            project,
            host_spec,
            exe: exe.clone(),
            profile: None,
            session: None,
            browser: None,
        };
        let renderer = (!plan_only && exe.is_file()).then_some(&mut lazy as &mut dyn Renderer);
        let mut report = analysis::exercise_manifest(
            renderer,
            facts,
            analysis::ResolvedManifest {
                path: spec,
                spec: effective_spec,
                locales: locale_evidence,
            },
            Some(project),
            out,
            browser_version,
            force,
        )?;
        if let Some(obj) = report.as_object_mut() {
            obj.insert("nextAppRoutes".into(), json!(discovered_routes));
            let server_boundaries: Vec<&NextAppRoute> = discovered_routes
                .iter()
                .filter(|r| !r.is_client_component)
                .collect();
            obj.insert("serverComponentBoundaries".into(), json!(server_boundaries));
        }
        inventory.record(&mut report["screenDiscovery"]);
        if let Some(notes) = source_discovery_notes.as_object()
            && let Some(target) = report["screenDiscovery"].as_object_mut()
        {
            for (key, value) in notes {
                target.insert(key.clone(), value.clone());
            }
        }
        match extracted {
            Ok(Some((model, entries))) => {
                if let Err(error) =
                    integrate_archive_model(&mut report, project, out, model, &entries)
                {
                    report["sourceModelError"] = json!(error);
                }
            }
            Ok(None) => {}
            Err(error) => {
                report["sourceModelError"] = json!(error);
            }
        }
        analysis::store(&out.join("report.json"), &report)?;
        Ok(report)
    }
}

#[cfg(test)]
mod workspace_route_tests {
    use super::*;
    #[test]
    fn selected_workspace_member_keeps_the_complete_route_and_ignores_other_members() {
        let tmp = tempfile::tempdir().expect("workspace");
        let root = tmp.path();
        for member in ["bookshop", "library"] {
            let app = root.join("products").join(member).join("src/app");
            fs::create_dir_all(app.join("(store)/orders")).expect("dirs");
            for file in [
                "layout.tsx",
                "(store)/layout.tsx",
                "(store)/orders/page.tsx",
            ] {
                fs::write(
                    app.join(file),
                    "export default function Entry({children}) { return <main>{children}</main> }",
                )
                .expect("source")
            }
        }
        fs::write(root.join("dui.json"), r#"{"appRoot":"products/library"}"#).expect("profile");
        let routes = discover_app_routes(root);
        assert_eq!(routes.len(), 1);
        let page = "products/library/src/app/(store)/orders/page.tsx";
        assert_eq!(
            (&routes[0].path, &routes[0].file),
            (&"/orders".to_owned(), &page.to_owned())
        );
        let (_, chains) = route_entries(root, &routes);
        assert_eq!(
            chains[page],
            [
                "products/library/src/app/layout.tsx",
                "products/library/src/app/(store)/layout.tsx"
            ]
        );
        let (model, _) = extracted_route_model(root)
            .expect("extract")
            .expect("entry model");
        assert!(model.component("next-app-router:/orders#route").is_some());
        fs::write(root.join("dui.json"), r#"{"appRoot":"../library"}"#).expect("profile");
        assert!(extracted_route_model(root).is_err());
    }

    #[test]
    fn app_router_pages_use_parsed_default_exports_in_all_supported_shapes() {
        let tmp = tempfile::tempdir().expect("workspace");
        let root = tmp.path();
        let write = |file: &str, source: &str| {
            let path = root.join(file);
            fs::create_dir_all(path.parent().expect("parent")).expect("dirs");
            fs::write(path, source).expect("source");
        };
        write(
            "app/layout.tsx",
            "export default function Layout({children}) { return <main>{children}</main> }",
        );
        write(
            "app/lowercase/page.tsx",
            "const page = () => <section>lower</section>; export default page;",
        );
        write(
            "app/reexport/page.tsx",
            "export { default } from '../../components/target';",
        );
        write(
            "app/alias/page.tsx",
            "const aliased = () => <section>alias</section>; export { aliased as default };",
        );
        write(
            "app/anonymous/page.tsx",
            "export default function () { return <section>anon</section>; }",
        );
        write(
            "app/chain/page.tsx",
            "export { default } from '../../components/middle';",
        );
        write(
            "components/target.tsx",
            "const target = () => <section>target</section>; export default target;",
        );
        write(
            "components/middle.tsx",
            "export { default } from './target';",
        );
        let (model, _) = extracted_route_model(root)
            .expect("extract")
            .expect("route model");
        for route in ["/lowercase", "/reexport", "/alias", "/anonymous", "/chain"] {
            assert!(
                model
                    .screens
                    .iter()
                    .any(|screen| screen.route.as_deref() == Some(route)),
                "missing {route}: screens {:?}, diagnostics {:?}",
                model
                    .screens
                    .iter()
                    .map(|screen| screen.route.clone())
                    .collect::<Vec<_>>(),
                model.diagnostics
            );
        }
        assert!(
            !model.diagnostics.iter().any(|diagnostic| matches!(
                diagnostic.code.as_str(),
                "unsupported-next-page-export" | "unresolved-default-export"
            )),
            "{:?}",
            model.diagnostics
        );
    }

    #[test]
    fn initial_router_symlink_outside_the_selection_is_not_a_route() {
        let tmp = tempfile::tempdir().expect("workspace");
        let outside = tempfile::tempdir().expect("outside");
        let root = tmp.path();
        let app = root.join("products/library");
        fs::create_dir_all(app.join("app/tickets")).expect("tickets");
        fs::write(
            app.join("app/tickets/page.tsx"),
            "export default function Tickets() { return <main>Tickets</main> }",
        )
        .expect("tickets page");
        fs::create_dir_all(outside.path().join("orders")).expect("outside orders");
        fs::write(
            outside.path().join("orders/page.tsx"),
            "export default function Outside() { return <main>OUTSIDE-ROUTE</main> }",
        )
        .expect("outside page");
        fs::create_dir_all(app.join("src")).expect("src");
        std::os::unix::fs::symlink(outside.path(), app.join("src/app")).expect("escape link");
        fs::write(root.join("dui.json"), r#"{"appRoot":"products/library"}"#).expect("profile");
        let routes = discover_app_routes(root);
        assert_eq!(
            routes
                .iter()
                .map(|route| route.path.as_str())
                .collect::<Vec<_>>(),
            ["/tickets"]
        );
        assert_eq!(routes[0].file, "products/library/app/tickets/page.tsx");
    }

    #[test]
    fn initial_router_symlink_inside_the_selection_keeps_the_route() {
        let tmp = tempfile::tempdir().expect("workspace");
        let root = tmp.path();
        let app = root.join("products/library");
        fs::create_dir_all(app.join("real/orders")).expect("real orders");
        fs::write(
            app.join("real/orders/page.tsx"),
            "export default function Orders() { return <main>INSIDE</main> }",
        )
        .expect("inside page");
        fs::create_dir_all(app.join("src")).expect("src");
        std::os::unix::fs::symlink("../real", app.join("src/app")).expect("inside link");
        fs::write(root.join("dui.json"), r#"{"appRoot":"products/library"}"#).expect("profile");
        let routes = discover_app_routes(root);
        assert_eq!(routes.len(), 1);
        assert_eq!(routes[0].path, "/orders");
        assert_eq!(routes[0].file, "products/library/src/app/orders/page.tsx");
    }

    #[test]
    fn app_router_source_model_records_layout_chain_redirects_templates_and_shared_links() {
        let tmp = tempfile::tempdir().expect("workspace");
        let root = tmp.path();
        let write = |file: &str, source: &str| {
            let path = root.join(file);
            fs::create_dir_all(path.parent().expect("parent")).expect("dirs");
            fs::write(path, source).expect("source");
        };
        write(
            "src/app/layout.tsx",
            r#"import Link from "next/link";
export default function RootLayout({ children }) {
  return (
    <div>
      <nav>
        <Link href="/dashboard">Dashboard</Link>
        <Link href="/pricing">Pricing</Link>
      </nav>
      {children}
    </div>
  );
}
"#,
        );
        write(
            "src/app/page.tsx",
            r#"import { redirect } from "next/navigation";
export default function Home() {
  redirect("/dashboard");
}
"#,
        );
        write(
            "src/app/(marketing)/layout.jsx",
            r#"import Link from "next/link";
export default function MarketingLayout({ children }) {
  return (
    <section>
      <Link href="/about">About</Link>
      {children}
    </section>
  );
}
"#,
        );
        write(
            "src/app/(marketing)/pricing/page.tsx",
            r#"import Link from "next/link";
export default function PricingPage({ id }: { id: string }) {
  return (
    <main>
      <a href="/dashboard">Go</a>
      <Link href={`/orders/${id}`}>Order</Link>
    </main>
  );
}
"#,
        );
        write(
            "src/app/(marketing)/about/page.tsx",
            "export default function AboutPage() { return <main>About</main>; }\n",
        );
        write(
            "src/app/dashboard/page.tsx",
            "export default function DashboardPage() { return <main>Dashboard</main>; }\n",
        );
        write(
            "src/app/orders/[id]/page.tsx",
            "export default function OrderPage() { return <main>Order</main>; }\n",
        );
        write(
            "src/app/docs/[...slug]/page.tsx",
            "export default function DocsPage() { return <main>Docs</main>; }\n",
        );
        write(
            "src/app/help/[[...slug]]/page.tsx",
            "export default function HelpPage() { return <main>Help</main>; }\n",
        );
        write(
            "src/app/_components/page.tsx",
            "export default function PrivatePage() { return <main>Private</main>; }\n",
        );
        write(
            "src/app/@modal/login/page.tsx",
            "export default function ModalLogin() { return <main>Modal</main>; }\n",
        );

        let (model, _) = extracted_route_model(root)
            .expect("extract")
            .expect("entry model");

        let screen_ids: Vec<&str> = model.screens.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(
            screen_ids,
            [
                "route:/about",
                "route:/dashboard",
                "route:/docs/*slug",
                "route:/help/*slug?",
                "route:/orders/:id",
                "route:/pricing",
            ]
        );

        let pricing = model
            .screens
            .iter()
            .find(|s| s.id == "route:/pricing")
            .expect("pricing screen");
        assert_eq!(pricing.route.as_deref(), Some("/pricing"));
        assert_eq!(pricing.route_template, None);
        assert_eq!(
            pricing.layout_chain,
            [
                "src/app/layout.tsx#RootLayout",
                "src/app/(marketing)/layout.jsx#MarketingLayout",
            ]
        );

        let dashboard = model
            .screens
            .iter()
            .find(|s| s.id == "route:/dashboard")
            .expect("dashboard screen");
        assert_eq!(dashboard.layout_chain, ["src/app/layout.tsx#RootLayout"]);

        let order = model
            .screens
            .iter()
            .find(|s| s.id == "route:/orders/:id")
            .expect("order template");
        assert_eq!(order.route, None);
        assert_eq!(order.route_template.as_deref(), Some("/orders/:id"));

        let docs = model
            .screens
            .iter()
            .find(|s| s.id == "route:/docs/*slug")
            .expect("docs template");
        assert_eq!(docs.route, None);
        assert_eq!(docs.route_template.as_deref(), Some("/docs/*slug"));

        assert_eq!(model.redirect_edges.len(), 1);
        assert_eq!(model.redirect_edges[0].id, "redirect:/");
        assert_eq!(model.redirect_edges[0].from, "/");
        assert_eq!(
            model.redirect_edges[0].to,
            sm::RedirectTarget::Route {
                route: "/dashboard".into(),
            }
        );

        let screen_edges = model.screen_edges();
        let edge_by_id: BTreeMap<&str, &sm::Edge> =
            model.edges.iter().map(|e| (e.id.as_str(), e)).collect();
        let targets_for = |screen_id: &str| -> BTreeSet<String> {
            screen_edges
                .iter()
                .filter(|rel| rel.from == screen_id)
                .filter_map(|rel| match &edge_by_id[rel.edge.as_str()].to {
                    sm::EdgeTarget::Screen { screen } => Some(screen.clone()),
                    sm::EdgeTarget::Route { .. } | sm::EdgeTarget::Opaque { .. } => None,
                })
                .collect()
        };
        assert!(targets_for("route:/pricing").contains("route:/about"));
        assert!(targets_for("route:/pricing").contains("route:/dashboard"));
        assert!(targets_for("route:/about").contains("route:/dashboard"));
        assert!(!targets_for("route:/dashboard").contains("route:/about"));
        assert!(targets_for("route:/dashboard").contains("route:/pricing"));

        let pricing_opaque = screen_edges
            .iter()
            .filter(|rel| rel.from == "route:/pricing")
            .any(|rel| {
                matches!(
                    edge_by_id[rel.edge.as_str()].to,
                    sm::EdgeTarget::Opaque { .. }
                )
            });
        assert!(pricing_opaque);
    }
}
