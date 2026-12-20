//! Execution-assisted React Router discovery for the browserless source map.
//!
//! Static extraction remains the fallback. This shell code builds the already declared router
//! module graph with the project's own build tool through its public API, executes the temporary
//! artifact in the existing confined worker, and converts only the resulting route-table evidence
//! into source-model data.

use crate::browserless_execution::{
    execute_browserless_probe_with_state, node_program, run_bounded,
};
use dui_core::source_model as sm;
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

const PROBE_GLOBAL: &str = "__duiRouteProbe";
const VITE_MODULE_RESOLUTION: &str =
    include_str!(concat!(env!("OUT_DIR"), "/vite/module-resolution.mjs"));

fn route_factories() -> &'static [String] {
    crate::stacks::route_factories()
}

#[derive(Clone, Debug)]
struct RouterCandidate {
    path: String,
    absolute: PathBuf,
    invokes: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct ExecutedRouteReport {
    pub attempted: bool,
    pub executed: bool,
    pub reason: Option<String>,
    pub screens: usize,
    pub unresolved: usize,
    pub redirects: usize,
    pub parameter_inputs: Vec<Value>,
    pub capture_summaries: Vec<Value>,
    pub session_input_provenance: Vec<(String, String)>,
}

fn subtree_contains_router_factory(node: tree_sitter::Node, src: &str) -> bool {
    let mut pending = vec![node];
    let mut visited = 0usize;
    while let Some(node) = pending.pop() {
        visited += 1;
        if visited > 4096 {
            return false;
        }
        if node.kind() == "call_expression"
            && node
                .child_by_field_name("function")
                .or_else(|| node.child_by_field_name("callee"))
                .is_some_and(|callee| {
                    callee.kind() == "identifier"
                        && route_factories().iter().any(|factory| {
                            factory == callee.utf8_text(src.as_bytes()).unwrap_or("")
                        })
                })
        {
            return true;
        }
        let mut cursor = node.walk();
        pending.extend(node.children(&mut cursor));
    }
    false
}

fn empty_parameters(function: tree_sitter::Node, src: &str) -> bool {
    let Some(parameters) = function.child_by_field_name("parameters") else {
        return false;
    };
    parameters
        .utf8_text(src.as_bytes())
        .unwrap_or("")
        .trim_start_matches('(')
        .trim_end_matches(')')
        .trim()
        .is_empty()
}

fn candidate_invokes(src: &str, tsx: bool) -> Vec<String> {
    let mut parser = tree_sitter::Parser::new();
    let language = if tsx {
        tree_sitter_typescript::LANGUAGE_TSX
    } else {
        tree_sitter_typescript::LANGUAGE_TYPESCRIPT
    };
    if parser.set_language(&language.into()).is_err() {
        return Vec::new();
    }
    let Some(tree) = parser.parse(src, None) else {
        return Vec::new();
    };
    let mut out = BTreeSet::new();
    for export in tree
        .root_node()
        .children(&mut tree.root_node().walk())
        .filter(|node| node.kind() == "export_statement")
    {
        let default = export
            .children(&mut export.walk())
            .any(|child| child.kind() == "default");
        let declaration = export
            .child_by_field_name("declaration")
            .or_else(|| export.child_by_field_name("value"));
        let Some(declaration) = declaration else {
            continue;
        };
        let mut functions = Vec::new();
        let mut exported = None;
        match declaration.kind() {
            "function_declaration" => {
                exported = declaration
                    .child_by_field_name("name")
                    .and_then(|name| name.utf8_text(src.as_bytes()).ok())
                    .map(str::to_owned);
                functions.push(declaration);
            }
            "lexical_declaration" | "variable_declaration" => {
                let mut cursor = declaration.walk();
                for declarator in declaration
                    .children(&mut cursor)
                    .filter(|node| node.kind() == "variable_declarator")
                {
                    let Some(value) = declarator.child_by_field_name("value") else {
                        continue;
                    };
                    if !matches!(
                        value.kind(),
                        "arrow_function" | "function_expression" | "function"
                    ) {
                        continue;
                    }
                    exported = declarator
                        .child_by_field_name("name")
                        .and_then(|name| name.utf8_text(src.as_bytes()).ok())
                        .map(str::to_owned);
                    functions.push(value);
                }
            }
            "arrow_function" | "function_expression" | "function" if default => {
                functions.push(declaration);
            }
            _ => {}
        }
        if default {
            exported = Some("default".into());
        }
        let Some(exported) = exported else {
            continue;
        };
        if functions.into_iter().any(|function| {
            empty_parameters(function, src) && subtree_contains_router_factory(function, src)
        }) {
            out.insert(exported);
        }
    }
    out.into_iter().collect()
}

fn router_candidates(source_root: &Path, model: &sm::SourceModel) -> Vec<RouterCandidate> {
    let mut out = Vec::new();
    for file in &model.files {
        if !matches!(file.language, sm::Language::Typescript)
            || file.path.ends_with(".css")
            || file.path.starts_with("node_modules/")
            || file.path.contains("/node_modules/")
        {
            continue;
        }
        let absolute = source_root.join(&file.path);
        let Ok(src) = fs::read_to_string(&absolute) else {
            continue;
        };
        let matches_router_stack = crate::stacks::route_execution_stacks().any(|(stack, exec)| {
            stack.packages.iter().any(|pkg| src.contains(pkg.as_str()))
                && (exec
                    .factories
                    .iter()
                    .any(|factory| src.contains(factory.as_str()))
                    || exec
                        .declarative_markers
                        .iter()
                        .any(|marker| src.contains(marker.as_str())))
        });
        if !matches_router_stack {
            continue;
        }
        out.push(RouterCandidate {
            path: file.path.clone(),
            absolute,
            invokes: candidate_invokes(&src, file.path.ends_with(".tsx")),
        });
    }
    out
}

fn model_relative_path(root: &Path, path: &Path) -> Option<String> {
    let full = if path.is_absolute() {
        path.to_path_buf()
    } else {
        root.join(path)
    };
    let full = full.canonicalize().ok().unwrap_or(full);
    let root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    full.strip_prefix(root)
        .ok()
        .and_then(|path| path.to_str())
        .map(|path| path.replace(std::path::MAIN_SEPARATOR, "/"))
}

fn reachable_router_candidates(
    source_root: &Path,
    entry: &Path,
    model: &sm::SourceModel,
    candidates: Vec<RouterCandidate>,
) -> Vec<RouterCandidate> {
    let Some(start) = model_relative_path(source_root, entry) else {
        return Vec::new();
    };
    let files: std::collections::BTreeMap<&str, &sm::SourceFile> = model
        .files
        .iter()
        .map(|file| (file.path.as_str(), file))
        .collect();
    let mut reachable = BTreeSet::new();
    let mut pending = vec![start];
    while let Some(path) = pending.pop() {
        if !reachable.insert(path.clone()) {
            continue;
        }
        if let Some(file) = files.get(path.as_str()) {
            pending.extend(file.imports.iter().cloned());
        }
    }
    candidates
        .into_iter()
        .filter(|candidate| reachable.contains(&candidate.path))
        .collect()
}

fn application_root_candidate(
    source_root: &Path,
    entry: &Path,
    model: &sm::SourceModel,
    candidates: &[RouterCandidate],
) -> Option<PathBuf> {
    let entry = entry.canonicalize().ok()?;
    let root = source_root
        .canonicalize()
        .unwrap_or_else(|_| source_root.to_path_buf());
    let entry_relative = entry
        .strip_prefix(&root)
        .ok()
        .and_then(|path| path.to_str())
        .map(|path| path.replace(std::path::MAIN_SEPARATOR, "/"))?;
    let imports = model
        .files
        .iter()
        .find(|file| file.path == entry_relative)?
        .imports
        .iter()
        .collect::<BTreeSet<_>>();
    let matches: Vec<_> = candidates
        .iter()
        .filter(|candidate| imports.contains(&candidate.path))
        .collect();
    if matches.len() == 1 {
        Some(matches[0].absolute.clone())
    } else {
        None
    }
}

fn write_probe_files(
    directory: &Path,
    source_root: &Path,
    entry: &Path,
    root_candidate: Option<&Path>,
    candidates: &[RouterCandidate],
) -> Result<(), String> {
    let Some((router_stack, router_exec)) = crate::stacks::route_execution_stacks().next() else {
        return Err("no route-execution stack is declared in stacks.toml".into());
    };
    let config = json!({
        "sourceRoot": source_root,
        "entry": entry,
        "rootCandidate": root_candidate,
        "router": {
            "stackId": router_stack.id,
            "packages": router_stack.packages,
            "primaryPackage": router_exec.primary_package,
            "domSubpath": router_exec.dom_subpath,
            "runtimePackage": router_exec.runtime_package,
            "domClientPackage": router_exec.dom_client_package,
            "factories": router_exec.factories,
            "pathFactories": router_exec.path_factories,
            "hashFactories": router_exec.hash_factories,
            "routesComponent": router_exec.routes_component,
            "routesHook": router_exec.routes_hook,
            "pathRouterComponents": router_exec.path_router_components,
            "hashRouterComponents": router_exec.hash_router_components,
            "routeComponent": router_exec.route_component,
            "redirectComponent": router_exec.redirect_component,
        },
        "routers": candidates.iter().map(|candidate| json!({
            "path": candidate.path,
            "absolute": candidate.absolute,
            "invokes": candidate.invokes,
        })).collect::<Vec<_>>()
    });
    fs::write(
        directory.join("probe-config.json"),
        serde_json::to_vec_pretty(&config).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    fs::write(
        directory.join("index.html"),
        "<!doctype html><html><body><div id=\"root\"></div></body></html>",
    )
    .map_err(|e| e.to_string())?;
    fs::write(directory.join("probe-runtime.mjs"), PROBE_RUNTIME).map_err(|e| e.to_string())?;
    fs::write(
        directory.join("module-resolution.mjs"),
        VITE_MODULE_RESOLUTION,
    )
    .map_err(|e| e.to_string())?;
    fs::write(directory.join("build-probe.mjs"), PROBE_BUILD).map_err(|e| e.to_string())?;
    Ok(())
}

fn inventory_execution_state(model: &sm::SourceModel) -> (Value, Value) {
    let mut environment = json!({"language":"en-US"});
    let mut evidence = json!({});
    if let Some(derived) = crate::session_state::derive_storage_session(model) {
        if !derived.storage.is_empty() {
            environment["storage"] = json!(derived.storage);
        }
        if !derived.session_storage.is_empty() {
            environment["sessionStorage"] = json!(derived.session_storage);
        }
        if !derived.cookies.is_empty() {
            environment["cookies"] = json!(derived.cookies);
        }
        evidence = json!({"provenance":derived.provenance});
    }
    (json!({"environment":environment}), evidence)
}

fn execute_probe(
    project: &Path,
    source_root: &Path,
    entry: &Path,
    model: &sm::SourceModel,
    candidates: &[RouterCandidate],
) -> Result<Value, String> {
    let directory = tempfile::tempdir().map_err(|e| e.to_string())?;
    let entry = if entry.is_absolute() {
        entry.to_path_buf()
    } else {
        source_root.join(entry)
    };
    let root_candidate = application_root_candidate(source_root, &entry, model, candidates);
    write_probe_files(
        directory.path(),
        source_root,
        &entry,
        root_candidate.as_deref(),
        candidates,
    )?;
    let build = directory.path().join("build-probe.mjs");
    let mut command = Command::new(node_program());
    command
        .arg(&build)
        .arg("--project")
        .arg(project)
        .arg("--config")
        .arg(directory.path().join("probe-config.json"))
        .arg("--out")
        .arg(directory.path().join("artifact"))
        .current_dir(directory.path())
        .env_clear()
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .env("HOME", directory.path());
    let output = run_bounded(&mut command, Duration::from_secs(20), "route probe build")?;
    if !output.status.success() {
        return Err(format!(
            "route probe build failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let artifact = directory.path().join("artifact");
    let html = directory.path().join("index.html");
    let (state, session_evidence) = inventory_execution_state(model);
    let execution = execute_browserless_probe_with_state(
        artifact,
        html,
        Some("/probe-entry.js".into()),
        Some(source_root.to_path_buf()),
        Some(PROBE_GLOBAL.into()),
        Duration::from_secs(30),
        state,
    )
    .map_err(|error| format!("route probe execution failed: {error}"))?;
    let mut probe = execution
        .output
        .get("probe")
        .cloned()
        .unwrap_or(Value::Null);
    if let Some(result) = probe.get_mut("result").and_then(Value::as_object_mut) {
        if !session_evidence
            .get("provenance")
            .and_then(Value::as_object)
            .is_none_or(|provenance| provenance.is_empty())
        {
            result.insert("mockSessionInputs".into(), session_evidence);
        }
        result.insert(
            "executionEvidence".into(),
            json!({
                "errors": execution.output.get("errors").cloned().unwrap_or(Value::Null),
                "moduleError": execution.output.get("moduleError").cloned().unwrap_or(Value::Null),
                "uncaughtErrors": execution.output.get("uncaughtErrors").cloned().unwrap_or(Value::Null),
                "missingBrowserApis": execution.output.get("missingBrowserApis").cloned().unwrap_or(Value::Null),
                "settled": execution.output.get("settled").cloned().unwrap_or(Value::Null),
                "completedWithoutFatalError": execution.output.get("completedWithoutFatalError").cloned().unwrap_or(Value::Null),
            }),
        );
    }
    Ok(probe)
}

fn project_relative(project_root: &Path, file: &str) -> Option<String> {
    let path = Path::new(file);
    let canonical = path
        .canonicalize()
        .ok()
        .unwrap_or_else(|| path.to_path_buf());
    let root = project_root
        .canonicalize()
        .unwrap_or_else(|_| project_root.to_path_buf());
    canonical
        .strip_prefix(root)
        .ok()
        .and_then(|path| path.to_str())
        .map(|path| path.replace(std::path::MAIN_SEPARATOR, "/"))
}

fn component_for_export(
    model: &sm::SourceModel,
    module: &str,
    export: &str,
    source_root: &Path,
) -> Option<String> {
    let components: Vec<_> = model
        .components
        .iter()
        .filter(|component| component.location.file == module)
        .collect();
    if components.is_empty() {
        return None;
    }
    if export != "default" {
        let exact = format!("{module}#{export}");
        if components.iter().any(|component| component.id == exact) {
            return Some(exact);
        }
    }
    if export == "default"
        && let Ok(src) = fs::read_to_string(module_source_path(model, module, source_root)?)
    {
        for prefix in ["export default function ", "export default class "] {
            if let Some(at) = src.find(prefix) {
                let name: String = src[at + prefix.len()..]
                    .chars()
                    .take_while(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '$'))
                    .collect();
                let id = format!("{module}#{name}");
                if components.iter().any(|component| component.id == id) {
                    return Some(id);
                }
            }
        }
        if let Some(at) = src.find("export default ") {
            let name: String = src[at + "export default ".len()..]
                .chars()
                .take_while(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '$'))
                .collect();
            let id = format!("{module}#{name}");
            if components.iter().any(|component| component.id == id) {
                return Some(id);
            }
        }
    }
    if let [component] = components.as_slice() {
        return Some(component.id.clone());
    }
    None
}

fn module_source_path(
    model: &sm::SourceModel,
    module: &str,
    source_root: &Path,
) -> Option<PathBuf> {
    model
        .files
        .iter()
        .any(|file| file.path == module)
        .then(|| source_root.join(module))
}

fn component_at_original(
    model: &sm::SourceModel,
    project_root: &Path,
    value: &Value,
) -> Option<String> {
    let file = value.pointer("/original/file").and_then(Value::as_str)?;
    let relative = project_relative(project_root, file)?;
    let line = value.pointer("/original/line").and_then(Value::as_u64)? as u32;
    let mut matches: Vec<_> = model
        .components
        .iter()
        .filter(|component| {
            component.location.file == relative
                && component.location.line <= line
                && line <= end_line(model, component, project_root)
        })
        .collect();
    matches.sort_by_key(|component| component.location.end - component.location.start);
    matches.first().map(|component| component.id.clone())
}

fn end_line(model: &sm::SourceModel, component: &sm::Component, source_root: &Path) -> u32 {
    let Some(src) = model
        .files
        .iter()
        .any(|file| file.path == component.location.file)
        .then(|| component.location.file.clone())
        .and_then(|path| fs::read_to_string(source_root.join(path)).ok())
    else {
        return component.location.line + 1;
    };
    src[..component.location.end as usize]
        .bytes()
        .filter(|byte| *byte == b'\n')
        .count() as u32
        + 1
}

fn component_use(
    type_ref: &Value,
    model: &sm::SourceModel,
    project_root: &Path,
) -> Result<Option<String>, String> {
    match type_ref.get("kind").and_then(Value::as_str) {
        Some("component") => {
            let module = type_ref
                .get("module")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let export = type_ref
                .get("export")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if export.is_empty() {
                return Err(format!("component export in {module} is not proven"));
            }
            component_for_export(model, module, export, project_root)
                .or_else(|| component_at_original(model, project_root, type_ref))
                .or_else(|| {
                    type_ref
                        .get("type")
                        .or_else(|| type_ref.get("render"))
                        .and_then(|inner| component_use(inner, model, project_root).ok().flatten())
                })
                .map(Some)
                .ok_or_else(|| {
                    format!("executed component {module}#{export} is not in the source model")
                })
        }
        Some("function") => component_at_original(model, project_root, type_ref)
            .map(Some)
            .ok_or_else(|| {
                let name = type_ref
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("anonymous");
                format!("executed function {name} could not be mapped to a source component")
            }),
        Some("lazy") => {
            if let Some(error) = type_ref.get("error").and_then(Value::as_str) {
                return Err(format!(
                    "lazy route component could not be resolved: {error}"
                ));
            }
            let component = type_ref.get("component").cloned().unwrap_or(Value::Null);
            if component.is_null() {
                return Err("lazy route component did not expose one proven component".into());
            }
            component_use(&component, model, project_root)
        }
        Some("memo") | Some("forwardRef") => {
            let inner = type_ref.get("type").or_else(|| type_ref.get("render"));
            match inner {
                Some(inner) => component_use(inner, model, project_root),
                None => Err("component wrapper did not expose its render function".into()),
            }
        }
        Some("library") => Ok(None),
        Some("intrinsic") | Some("symbol") => Ok(None),
        Some(other) => Err(format!(
            "route element type {other} is not a project component"
        )),
        None => Err("route element type is missing".into()),
    }
}

type AnalyzedRouteElement = (Option<String>, Vec<String>, Option<String>);

fn analyze_element(
    element: &Value,
    model: &sm::SourceModel,
    project_root: &Path,
) -> Result<AnalyzedRouteElement, String> {
    let type_ref = element.get("type").cloned().unwrap_or(Value::Null);
    let is_redirect = type_ref.get("kind").and_then(Value::as_str) == Some("library")
        && type_ref
            .get("name")
            .and_then(Value::as_str)
            .is_some_and(|name| {
                crate::stacks::route_execution_stacks()
                    .any(|(_, exec)| exec.redirect_component == name)
            });
    if is_redirect {
        let target = element
            .get("props")
            .and_then(|props| props.get("to"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        return Ok((None, Vec::new(), Some(target.unwrap_or_default())));
    }
    let (own, own_error) = match component_use(&type_ref, model, project_root) {
        Ok(own) => (own, None),
        Err(error) => (None, Some(error)),
    };
    let children = element
        .get("children")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut child_results = Vec::new();
    let mut child_errors = Vec::new();
    for child in &children {
        if child.get("kind").and_then(Value::as_str) != Some("react-element") {
            continue;
        }
        match analyze_element(child, model, project_root) {
            Ok(result) if result.0.is_some() || result.2.is_some() => child_results.push(result),
            Ok(_) => {}
            Err(error) => child_errors.push(error),
        }
    }
    if child_results.len() > 1 {
        return Err(
            "route element has more than one component child; the routed component is ambiguous"
                .into(),
        );
    }
    if let Some((child, child_wrappers, redirect)) = child_results.into_iter().next() {
        let mut wrappers = Vec::new();
        if let Some(own) = own {
            wrappers.push(own);
        }
        wrappers.extend(child_wrappers);
        return Ok((child, wrappers, redirect));
    }
    if let Some(error) = child_errors.into_iter().next() {
        return Err(error);
    }
    if let Some(error) = own_error {
        return Err(error);
    }
    Ok((own, Vec::new(), None))
}

fn lazy_component(
    lazy: &Value,
    model: &sm::SourceModel,
    project_root: &Path,
) -> Result<Option<String>, String> {
    if let Some(error) = lazy.get("error").and_then(Value::as_str) {
        return Err(format!("lazy route module could not be resolved: {error}"));
    }
    let component = lazy.get("component").cloned().unwrap_or(Value::Null);
    if component.is_null() {
        return Err("lazy route module did not expose one proven component".into());
    }
    component_use(&component, model, project_root)
}

fn join_route(parent: &str, child: &str) -> String {
    let joined = if child.starts_with('/') {
        child.to_owned()
    } else if child.is_empty() {
        parent.to_owned()
    } else if parent.is_empty() || parent == "/" {
        format!("/{child}")
    } else {
        format!("{parent}/{child}")
    };
    normalize_route(&joined)
}

fn normalize_route(path: &str) -> String {
    let mut normalized = if path.is_empty() {
        "/".to_owned()
    } else if path.starts_with('/') {
        path.to_owned()
    } else {
        format!("/{path}")
    };
    while normalized.contains("//") {
        normalized = normalized.replace("//", "/");
    }
    while normalized.len() > 1 && normalized.ends_with('/') {
        normalized.pop();
    }
    normalized
}

fn wildcard_route(path: &str) -> bool {
    path.split('/').any(|part| part.starts_with('*'))
}

fn parameterized_route(path: &str) -> bool {
    path.split('/')
        .any(|part| part.len() > 1 && (part.starts_with(':') || part.starts_with('$')))
}

fn resolve_redirect_target(base: &str, target: &str) -> String {
    if target.is_empty() || target.chars().any(|ch| matches!(ch, '{' | '}' | '*')) {
        return String::new();
    }
    if target.starts_with('/') {
        return normalize_route(target);
    }
    let base_path = if base.ends_with('/') {
        base.to_owned()
    } else {
        format!("{base}/")
    };
    let Ok(base_url) = url::Url::parse(&format!("https://dui.local{base_path}")) else {
        return String::new();
    };
    base_url
        .join(target)
        .ok()
        .map(|url| normalize_route(url.path()))
        .unwrap_or_default()
}

#[derive(Clone, Debug)]
struct FlatScreen {
    route: String,
    template: bool,
    component: Option<String>,
    chain: Vec<String>,
    reason: Option<String>,
    location: sm::Location,
}

#[derive(Clone, Debug)]
struct VisitResult {
    screens: Vec<FlatScreen>,
    redirects: Vec<(String, Option<String>, sm::Location)>,
    unsupported: Vec<(String, String, sm::Location)>,
}

fn fallback_location(model: &sm::SourceModel) -> sm::Location {
    if let Some(file) = model.files.first() {
        sm::Location {
            file: file.path.clone(),
            line: 1,
            column: 1,
            start: 0,
            end: 0,
        }
    } else {
        sm::Location {
            file: "unknown.tsx".into(),
            line: 1,
            column: 1,
            start: 0,
            end: 0,
        }
    }
}

fn route_location(model: &sm::SourceModel, capture: &Value, source_root: &Path) -> sm::Location {
    if let Some(frames) = capture.get("frames").and_then(Value::as_array) {
        for frame in frames {
            let original = frame.get("original").cloned().unwrap_or(Value::Null);
            let Some(file) = original.get("file").and_then(Value::as_str) else {
                continue;
            };
            let Some(file) = project_relative(source_root, file) else {
                continue;
            };
            if !model.files.iter().any(|model_file| model_file.path == file) {
                continue;
            }
            return sm::Location {
                file,
                line: original.get("line").and_then(Value::as_u64).unwrap_or(1) as u32,
                column: original.get("column").and_then(Value::as_u64).unwrap_or(1) as u32,
                start: 0,
                end: 0,
            };
        }
    }
    fallback_location(model)
}

fn component_location<'a>(model: &'a sm::SourceModel, component: &str) -> Option<&'a sm::Location> {
    model
        .component(component)
        .map(|component| &component.location)
}

fn visit_route(
    route: &Value,
    parent: &str,
    inherited: &[String],
    model: &sm::SourceModel,
    project_root: &Path,
    location: &sm::Location,
    nested_runtime_capture: bool,
) -> VisitResult {
    let path_value = route.get("path");
    let has_path = path_value.is_some();
    let path = path_value.and_then(Value::as_str).map(str::to_owned);
    let index = route.get("index").and_then(Value::as_bool) == Some(true);
    let executed_base = if let Some(path) = &path {
        join_route(parent, path)
    } else if index || !parent.is_empty() {
        normalize_route(parent)
    } else {
        parent.to_owned()
    };
    let mut base = executed_base.clone();
    let mut own_component = None;
    let mut own_wrappers = Vec::new();
    let mut unresolved = Vec::new();
    let mut redirect = None;
    if let Some(component) = route.get("Component") {
        match component_use(component, model, project_root) {
            Ok(found) => own_component = found,
            Err(error) => unresolved.push(error),
        }
    }
    if let Some(lazy) = route.get("lazy") {
        match lazy_component(lazy, model, project_root) {
            Ok(found) => {
                if own_component.is_none() {
                    own_component = found;
                }
            }
            Err(error) => unresolved.push(error),
        }
    }
    if let Some(element) = route.get("element") {
        match analyze_element(element, model, project_root) {
            Ok((component, wrappers, target)) => {
                if own_component.is_none() {
                    own_component = component;
                }
                own_wrappers = wrappers;
                redirect = target;
            }
            Err(error) => unresolved.push(error),
        }
    }
    if has_path && path.is_none() {
        unresolved.push("route path is not a string in the executed route object".into());
    }
    if path.as_deref().is_some_and(wildcard_route) {
        if nested_runtime_capture && executed_base.ends_with("/*") {
            base = normalize_route(executed_base.trim_end_matches("/*"));
        } else {
            return VisitResult {
                screens: Vec::new(),
                redirects: Vec::new(),
                unsupported: vec![(
                    executed_base.clone(),
                    "wildcard routes are not named screens".into(),
                    location.clone(),
                )],
            };
        }
    }
    let mut result = VisitResult {
        screens: Vec::new(),
        redirects: Vec::new(),
        unsupported: Vec::new(),
    };
    if let Some(target) = redirect {
        let target = resolve_redirect_target(&base, &target);
        result
            .redirects
            .push((base.clone(), Some(target), location.clone()));
        return result;
    }
    let mut child_inherited = inherited.to_vec();
    child_inherited.extend(own_wrappers.iter().cloned());
    if let Some(component) = &own_component {
        child_inherited.push(component.clone());
    }
    let mut exact_child = false;
    if let Some(children) = route.get("children").and_then(Value::as_array) {
        for child in children {
            let nested = visit_route(
                child,
                &base,
                &child_inherited,
                model,
                project_root,
                location,
                nested_runtime_capture,
            );
            exact_child |= nested.screens.iter().any(|screen| screen.route == base);
            result.screens.extend(nested.screens);
            result.redirects.extend(nested.redirects);
            result.unsupported.extend(nested.unsupported);
        }
    } else if route.get("children").is_some() {
        unresolved.push("route children are not an array in the executed route object".into());
    }
    let declares_screen = has_path || index;
    if declares_screen && !exact_child {
        let mut chain = inherited.to_vec();
        chain.extend(own_wrappers);
        let reason = if own_component.is_none() {
            if unresolved.is_empty() {
                Some("executed route does not expose a component".into())
            } else {
                Some(unresolved.join("; "))
            }
        } else {
            None
        };
        let component = own_component.clone();
        let location = component
            .as_ref()
            .and_then(|component| component_location(model, component).cloned())
            .unwrap_or_else(|| location.clone());
        result.screens.push(FlatScreen {
            template: parameterized_route(&base),
            route: base.clone(),
            component,
            chain,
            reason,
            location,
        });
    }
    result
}

fn unresolved_component(model: &mut sm::SourceModel, screen: &FlatScreen, reason: &str) -> String {
    let id = format!("unresolved-route:{}#route", screen.route);
    if model.component(&id).is_none() {
        model.components.push(sm::Component {
            id: id.clone(),
            name: format!("{} unresolved route", screen.route),
            location: screen.location.clone(),
            slots: Vec::new(),
            root: sm::Node::Placeholder(sm::Placeholder {
                id: format!("{id}@0"),
                reason: reason.into(),
                subject: Some("unresolved route".into()),
                location: screen.location.clone(),
            }),
        });
    }
    id
}

fn merge_executed_routes(
    probe: &Value,
    model: &mut sm::SourceModel,
    project_root: &Path,
) -> Result<(usize, usize, usize), String> {
    let captures = probe
        .pointer("/result/captures")
        .and_then(Value::as_array)
        .ok_or("route probe produced no captured route table")?;
    let mut visit = VisitResult {
        screens: Vec::new(),
        redirects: Vec::new(),
        unsupported: Vec::new(),
    };
    for capture in captures {
        let location = route_location(model, capture, project_root);
        if let Some(routes) = capture.get("routes").and_then(Value::as_array) {
            let nested_runtime_capture = capture
                .get("base")
                .and_then(Value::as_str)
                .is_some_and(|base| base != "/");
            for route in routes {
                let nested = visit_route(
                    route,
                    "",
                    &[],
                    model,
                    project_root,
                    &location,
                    nested_runtime_capture,
                );
                visit.screens.extend(nested.screens);
                visit.redirects.extend(nested.redirects);
                visit.unsupported.extend(nested.unsupported);
            }
        }
    }
    let unsupported_generators: Vec<_> = probe
        .pointer("/result/unsupportedGenerators")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if visit.screens.is_empty()
        && visit.redirects.is_empty()
        && visit.unsupported.is_empty()
        && unsupported_generators.is_empty()
    {
        return Err(format!(
            "executed router modules did not declare routes: probe {}",
            serde_json::to_string(probe)
                .unwrap_or_else(|_| "unserializable".into())
                .chars()
                .take(4000)
                .collect::<String>()
        ));
    }
    // Executed evidence replaces only syntax facts for routes present in the executed table.
    // JSX `<Route>` discovery and other routers keep their independent static facts.
    let executed_paths: BTreeSet<String> = visit
        .screens
        .iter()
        .map(|screen| screen.route.clone())
        .chain(visit.redirects.iter().map(|(route, _, _)| route.clone()))
        .collect();
    model.screens.retain(|screen| {
        screen
            .route
            .as_ref()
            .is_none_or(|route| !executed_paths.contains(route))
            && screen
                .route_template
                .as_ref()
                .is_none_or(|route| !executed_paths.contains(route))
    });
    // These three diagnostic kinds are emitted only by object-route scanning. Once execution
    // succeeds, the executed table is the evidence for those object routes.
    model.diagnostics.retain(|diagnostic| {
        !matches!(
            diagnostic.code.as_str(),
            "unresolved-route" | "unsupported-route" | "duplicate-route"
        )
    });
    let mut seen = BTreeSet::new();
    let mut unresolved = 0;
    for screen in visit.screens {
        if !seen.insert(screen.route.clone()) {
            continue;
        }
        let (component, name) = if let Some(reason) = screen.reason.clone() {
            unresolved += 1;
            let component = unresolved_component(model, &screen, &reason);
            model.diagnostics.push(sm::Diagnostic {
                code: "unresolved-route".into(),
                message: format!("{}: {reason}", screen.route),
                location: Some(screen.location.clone()),
            });
            (component, format!("{} (unresolved)", screen.route))
        } else {
            let Some(component) = screen.component.clone() else {
                continue;
            };
            let name = model
                .component(&component)
                .map(|component| component.name.clone())
                .unwrap_or_else(|| screen.route.clone());
            (component, name)
        };
        model.screens.push(sm::Screen {
            route_template: screen.template.then(|| screen.route.clone()),
            id: if screen.template {
                format!("route-template:{}", screen.route)
            } else {
                format!("route:{}", screen.route)
            },
            name,
            route: (!screen.template).then(|| screen.route.clone()),
            component,
            layout_chain: screen.chain.clone(),
            origin: sm::Origin::Syntax,
            location: screen.location.clone(),
        });
    }
    let screen_routes: BTreeSet<String> = model
        .screens
        .iter()
        .filter_map(|screen| screen.route.as_deref())
        .map(|route| sm::normalize_route(route).to_owned())
        .collect();
    let mut redirect_sources = BTreeSet::new();
    for (from, target, location) in &visit.redirects {
        let source = sm::normalize_route(from).to_owned();
        let concrete = |route: &str| {
            route.starts_with('/')
                && !route.contains(['*', '#', '?'])
                && !route.split('/').any(|segment| segment.starts_with(':'))
        };
        // The executed table declares this record as a redirect element. A parameterized or
        // duplicate source, or one a screen also declares, stays only a diagnostic.
        if concrete(&source)
            && !screen_routes.contains(&source)
            && redirect_sources.insert(source.clone())
        {
            let to = match target.as_deref() {
                Some(route) if concrete(route) => sm::RedirectTarget::Route {
                    route: sm::normalize_route(route).to_owned(),
                },
                Some(route) if !route.is_empty() => sm::RedirectTarget::Unresolved {
                    reason: format!(
                        "declared target {route} is a route template; parameter values are not invented"
                    ),
                },
                Some(_) | None => sm::RedirectTarget::Unresolved {
                    reason: "the declared redirect target is computed at run time".into(),
                },
            };
            model.redirect_edges.push(sm::RedirectEdge {
                id: format!("redirect:{source}"),
                from: source,
                to,
                origin: sm::Origin::Syntax,
                evidence: "executed route table: the route element is the router's declared redirect element".into(),
                location: location.clone(),
            });
        }
        model.diagnostics.push(sm::Diagnostic {
            code: "redirect-route".into(),
            message: match target.as_deref() {
                Some(target) if !target.is_empty() => format!("{from} redirects to {target}"),
                _ => format!("{from} redirects to a runtime-computed target"),
            },
            location: Some(location.clone()),
        });
    }
    for (route, reason, location) in &visit.unsupported {
        model.diagnostics.push(sm::Diagnostic {
            code: "unsupported-route".into(),
            message: format!("{route}: {reason}"),
            location: Some(location.clone()),
        });
    }
    for generator in &unsupported_generators {
        let route = generator
            .get("route")
            .and_then(Value::as_str)
            .unwrap_or("/");
        let reason = generator
            .get("reason")
            .and_then(Value::as_str)
            .unwrap_or("dynamic route generator is not deterministically enumerable");
        model.diagnostics.push(sm::Diagnostic {
            code: "unsupported-dynamic-route-generator".into(),
            message: format!("{route}: {reason}"),
            location: Some(fallback_location(model)),
        });
    }
    model.components.sort_by(|a, b| a.id.cmp(&b.id));
    model.screens.sort_by(|a, b| a.id.cmp(&b.id));
    model.redirect_edges.sort_by(|a, b| a.id.cmp(&b.id));
    Ok((seen.len(), unresolved, visit.redirects.len()))
}

/// Replace static React Router screens with executed route-table evidence when the probe is
/// available. Failure leaves the already extracted static model untouched.
pub(crate) fn apply(
    project: &Path,
    source_root: &Path,
    entry: &Path,
    model: &mut sm::SourceModel,
) -> ExecutedRouteReport {
    let candidates = reachable_router_candidates(
        source_root,
        entry,
        model,
        router_candidates(source_root, model),
    );
    if candidates.is_empty() {
        return ExecutedRouteReport::default();
    }
    let mut report = ExecutedRouteReport {
        attempted: true,
        ..ExecutedRouteReport::default()
    };
    match execute_probe(project, source_root, entry, model, &candidates) {
        Ok(probe) => match merge_executed_routes(&probe, model, source_root) {
            Ok((screens, unresolved, redirects)) => {
                report.executed = true;
                report.screens = screens;
                report.unresolved = unresolved;
                report.redirects = redirects;
                report.parameter_inputs = probe
                    .pointer("/result/exploration/navigations")
                    .and_then(Value::as_array)
                    .map(|navigations| {
                        navigations
                            .iter()
                            .filter(|navigation| navigation.get("parameterValue").is_some())
                            .cloned()
                            .collect()
                    })
                    .unwrap_or_default();
                report.capture_summaries = probe
                    .pointer("/result/captures")
                    .and_then(Value::as_array)
                    .map(|captures| {
                        captures
                            .iter()
                            .map(|capture| {
                                let mut paths = Vec::new();
                                fn scan(route: &Value, paths: &mut Vec<String>) {
                                    if let Some(path) = route.get("path").and_then(Value::as_str) {
                                        paths.push(path.to_owned());
                                    }
                                    if let Some(children) = route.get("children").and_then(Value::as_array) {
                                        for child in children {
                                            scan(child, paths);
                                        }
                                    }
                                }
                                for route in capture
                                    .get("routes")
                                    .and_then(Value::as_array)
                                    .cloned()
                                    .unwrap_or_default()
                                {
                                    scan(&route, &mut paths);
                                }
                                json!({
                                    "factory":capture.get("factory").cloned().unwrap_or(Value::Null),
                                    "base":capture.get("base").cloned().unwrap_or(Value::Null),
                                    "paths":paths,
                                })
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                report.session_input_provenance = probe
                    .pointer("/result/mockSessionInputs/provenance")
                    .and_then(Value::as_object)
                    .map(|provenance| {
                        provenance
                            .iter()
                            .filter_map(|(key, value)| {
                                value.as_str().map(|value| (key.clone(), value.to_owned()))
                            })
                            .collect()
                    })
                    .unwrap_or_default();
            }
            Err(reason) => {
                report.reason = Some(reason.clone());
                model.diagnostics.push(sm::Diagnostic {
                    code: "route-execution-unavailable".into(),
                    message: format!("Using static route discovery: {reason}"),
                    location: None,
                });
            }
        },
        Err(reason) => {
            report.reason = Some(reason.clone());
            model.diagnostics.push(sm::Diagnostic {
                code: "route-execution-unavailable".into(),
                message: format!("Using static route discovery: {reason}"),
                location: None,
            });
        }
    }
    report
}

const PROBE_RUNTIME: &str = r##"
const internal = {
  captures: [],
  captureSet: new WeakSet(),
  declarativeCaptures: [],
  declarativeKeys: new Set(),
  processedDeclarativeCaptures: 0,
  candidates: [],
  candidateSet: new Set(),
  visitedRoutes: new Set(),
  explorationStarted: false,
  unsupportedGenerators: [],
  unsupportedKeys: new Set(),
  navigations: [],
  routerMode: null,
  identities: new WeakMap(),
  libraryTypes: new WeakMap(),
  lazyLoaders: new WeakMap(),
  lazyResults: new WeakMap(),
  invocations: [],
  moduleErrors: [],
  renderAttempts: [],
  router: {
    pathFactories: [],
    hashFactories: [],
    routeComponent: '',
  },
};
const MAX_DECLARATIVE_CAPTURES = 96;
const MAX_ROUTE_NAVIGATIONS = 10;
const MOCK_PARAMETER_VALUE = 'mock';
const MOCK_PARAMETER_PROVENANCE = 'mock: deterministic route-template parameter value';
const probe = { status: 'running' };
globalThis.__duiRouteProbe = probe;
function registrable(value) {
  return (typeof value === 'function' || (value !== null && typeof value === 'object'));
}
function registerIdentity(value, module, exported) {
  if (!registrable(value) || internal.identities.has(value)) return;
  internal.identities.set(value, { module, export: exported });
}
export function registerModule(module, namespace) {
  if (!namespace || typeof namespace !== 'object') return;
  for (const key of Object.keys(namespace)) registerIdentity(namespace[key], module, key);
}
export function recordModuleError(module, error) {
  internal.moduleErrors.push({ module, error: error instanceof Error ? error.message : String(error) });
}
export function registerLibraryComponent(name, value) {
  if (!registrable(value)) return;
  internal.libraryTypes.set(value, name);
}
export function configureRouter(spec) {
  if (!spec || typeof spec !== 'object') return;
  if (Array.isArray(spec.pathFactories)) internal.router.pathFactories = spec.pathFactories;
  if (Array.isArray(spec.hashFactories)) internal.router.hashFactories = spec.hashFactories;
  if (typeof spec.routeComponent === 'string') internal.router.routeComponent = spec.routeComponent;
}
export function noteRouterMode(mode) {
  if (mode === 'hash' || mode === 'path') internal.routerMode = mode;
}
export function captureFactory(factory, args, stack) {
  if (internal.router.hashFactories.includes(factory)) noteRouterMode('hash');
  if (internal.router.pathFactories.includes(factory)) noteRouterMode('path');
  const routes = args[0];
  if ((typeof routes !== 'object' || routes === null) || internal.captureSet.has(routes)) return;
  internal.captureSet.add(routes);
  internal.captures.push({ factory, routes, stack });
}
export function captureLazy(type, loader) {
  if (registrable(type) && typeof loader === 'function') internal.lazyLoaders.set(type, loader);
}
export async function invokeFactory(label, fn) {
  try {
    await fn();
    internal.invocations.push({ label, status: 'ok' });
  } catch (error) {
    internal.invocations.push({ label, status: 'error', error: error instanceof Error ? error.message : String(error) });
  }
}
function isElement(value) {
  return value !== null && typeof value === 'object' && 'type' in value && 'props' in value;
}
function normalizeRoutePath(value) {
  let out = typeof value === 'string' && value.length ? value : '/';
  if (!out.startsWith('/')) out = `/${out}`;
  while (out.includes('//')) out = out.replaceAll('//', '/');
  while (out.length > 1 && out.endsWith('/')) out = out.slice(0, -1);
  return out;
}
function joinRoutePath(parent, child) {
  if (typeof child !== 'string' || child.length === 0) return normalizeRoutePath(parent || '/');
  if (child === '*' || child === '/*') {
    const base = normalizeRoutePath(parent || '/');
    return normalizeRoutePath(base === '/' ? '/*' : `${base}/*`);
  }
  if (child.startsWith('/')) return normalizeRoutePath(child);
  const base = normalizeRoutePath(parent || '/');
  return normalizeRoutePath(base === '/' ? `/${child}` : `${base}/${child}`);
}
function childList(value, out = []) {
  if (Array.isArray(value)) {
    for (const item of value) childList(item, out);
  } else if (isElement(value)) {
    out.push(value);
  }
  return out;
}
function unsupported(route, reason) {
  const key = `${route}\0${reason}`;
  if (internal.unsupportedKeys.has(key)) return;
  internal.unsupportedKeys.add(key);
  internal.unsupportedGenerators.push({ route: normalizeRoutePath(route), reason });
}
function isRouteElement(value) {
  if (!isElement(value)) return false;
  if (internal.router.routeComponent && internal.libraryTypes.get(value.type) === internal.router.routeComponent) return true;
  const props = value.props ?? {};
  return Object.prototype.hasOwnProperty.call(props, 'path') || props.index === true;
}
function declarativeRoutes(children, base, depth = 0) {
  if (depth > 40) {
    unsupported(base, 'route element nesting exceeded the deterministic enumeration bound');
    return [];
  }
  const out = [];
  for (const child of childList(children)) {
    const props = child.props ?? {};
    if (!isRouteElement(child)) {
      out.push(...declarativeRoutes(props.children, base, depth + 1));
      continue;
    }
    let full = normalizeRoutePath(base || '/');
    let valid = true;
    if (Object.prototype.hasOwnProperty.call(props, 'path')) {
      if (typeof props.path === 'string') full = joinRoutePath(base, props.path);
      else {
        valid = false;
        unsupported(full, 'route path is not enumerable as a string at runtime');
      }
    }
    if (props.index === true) full = normalizeRoutePath(base || '/');
    const route = {};
    if (valid && (typeof props.path === 'string' || props.index === true)) route.path = full;
    if (props.index === true) route.index = true;
    if (props.caseSensitive === true) route.caseSensitive = true;
    if (isElement(props.element)) route.element = props.element;
    if (typeof props.Component === 'function') route.Component = props.Component;
    const nested = declarativeRoutes(props.children, full, depth + 1);
    if (nested.length) route.children = nested;
    out.push(route);
  }
  return out;
}
function routePathSignature(routes, out = []) {
  for (const route of routes) {
    out.push(typeof route.path === 'string' ? route.path : route.index ? '(index)' : '(layout)');
    if (Array.isArray(route.children)) routePathSignature(route.children, out);
  }
  return out;
}
function routePatternMatches(pattern, location) {
  const patternParts = normalizeRoutePath(pattern).split('/').filter(Boolean);
  const locationParts = normalizeRoutePath(location).split('/').filter(Boolean);
  let index = 0;
  for (const part of patternParts) {
    if (part === '*' || part.startsWith('*')) return true;
    if (index >= locationParts.length) return false;
    if ((part.startsWith(':') || part.startsWith('$')) && part.length > 1) {
      if (!locationParts[index]) return false;
    } else if (part !== locationParts[index]) return false;
    index += 1;
  }
  return index === locationParts.length;
}
export function selectNestedRouteBase(routes, location, fallback = '/') {
  const matches = [];
  const scan = (items) => {
    for (const route of items) {
      if (typeof route.path === 'string' && routePatternMatches(route.path, location)) {
        const normalized = normalizeRoutePath(route.path);
        matches.push(normalized.endsWith('/*') ? normalizeRoutePath(normalized.slice(0, -2)) : normalized);
      }
      if (Array.isArray(route.children)) scan(route.children);
    }
  };
  scan(routes);
  matches.sort((a, b) => b.length - a.length || a.localeCompare(b));
  return matches[0] || normalizeRoutePath(fallback || '/');
}
function scanParentBases(routes, location, out) {
  for (const route of routes) {
    if (typeof route.path === 'string' && route.path.endsWith('/*') && routePatternMatches(route.path, location)) {
      const normalized = normalizeRoutePath(route.path);
      out.push(normalizeRoutePath(normalized.slice(0, -2)));
    }
    if (Array.isArray(route.children)) scanParentBases(route.children, location, out);
  }
}
function inferParentBase(location, excludeSignature, depth) {
  const matches = [];
  for (const capture of internal.captures) {
    if (capture.childSignature === excludeSignature) continue;
    if ((capture.depth ?? 0) >= depth) continue;
    if (Array.isArray(capture.routes)) scanParentBases(capture.routes, location, matches);
  }
  matches.sort((a, b) => b.length - a.length || a.localeCompare(b));
  return matches[0] || null;
}
function childSignature(value, out = []) {
  if (Array.isArray(value)) {
    for (const item of value) childSignature(item, out);
  } else if (isElement(value)) {
    const props = value.props ?? {};
    out.push(typeof props.path === 'string' ? props.path : props.index === true ? '(index)' : '(layout)');
    childSignature(props.children, out);
  }
  return out;
}
export function captureRoutes(children, context, stack, parent = { depth: 0, base: null }) {
  const contextBase = normalizeRoutePath(parent?.base || context?.pathnameBase || '/');
  const location = normalizeRoutePath(context?.location || globalThis.window?.location?.pathname || '/');
  const signature = childSignature(children).join('\0');
  const routes = declarativeRoutes(children, contextBase);
  const info = {
    routes,
    base: contextBase,
    childBase: selectNestedRouteBase(routes, location, contextBase),
    depth: parent?.depth || 0,
    location,
  };
  if (!routes.length) return info;
  if (internal.declarativeCaptures.length >= MAX_DECLARATIVE_CAPTURES) {
    unsupported(contextBase, 'runtime route registration exceeded the deterministic enumeration bound');
    return info;
  }
  const key = `${contextBase}\0${routePathSignature(routes).join('\0')}`;
  if (internal.declarativeKeys.has(key)) return info;
  internal.declarativeKeys.add(key);
  const capture = { factory: 'runtime-router', routes, stack, base: contextBase, location, childSignature: signature, depth: info.depth };
  internal.declarativeCaptures.push(capture);
  internal.captures.push(capture);
  return info;
}
function concreteCandidate(path) {
  const parts = normalizeRoutePath(path).split('/').filter(Boolean);
  const concrete = [];
  let wildcard = false;
  for (const part of parts) {
    if (part === '*' || part.startsWith('*')) {
      wildcard = true;
      break;
    }
    if ((part.startsWith(':') || part.startsWith('$')) && part.length > 1) concrete.push(MOCK_PARAMETER_VALUE);
    else concrete.push(part);
  }
  return {
    path: normalizeRoutePath(`/${concrete.join('/')}`),
    parameterized: parts.some((part) => (part.startsWith(':') || part.startsWith('$')) && part.length > 1),
    wildcard,
  };
}
function addCandidate(path) {
  const candidate = concreteCandidate(path);
  if (!candidate.path || internal.candidateSet.has(candidate.path)) return;
  internal.candidateSet.add(candidate.path);
  internal.candidates.push({
    path: candidate.path,
    template: normalizeRoutePath(path),
    parameterized: candidate.parameterized,
    wildcard: candidate.wildcard,
  });
}
function scanCandidates(routes) {
  for (const route of routes) {
    if (typeof route.path === 'string') addCandidate(route.path);
    if (Array.isArray(route.children)) scanCandidates(route.children);
  }
}
function processDeclarativeCaptures() {
  while (internal.processedDeclarativeCaptures < internal.declarativeCaptures.length) {
    const capture = internal.declarativeCaptures[internal.processedDeclarativeCaptures];
    internal.processedDeclarativeCaptures += 1;
    scanCandidates(capture.routes);
  }
}
function currentRoutePath() {
  const hash = globalThis.window?.location?.hash ?? '';
  if (hash.startsWith('#/')) return normalizeRoutePath(hash.slice(1).split(/[?#]/)[0] || '/');
  return normalizeRoutePath(globalThis.window?.location?.pathname || '/');
}
function dispatchNavigationEvents(hashMode) {
  try {
    globalThis.window?.dispatchEvent?.(new globalThis.window.Event('popstate'));
    if (hashMode) globalThis.window?.dispatchEvent?.(new globalThis.window.Event('hashchange'));
  } catch {
  }
}
function driveRouteExploration() {
  processDeclarativeCaptures();
  if (!internal.explorationStarted) {
    internal.explorationStarted = true;
    internal.visitedRoutes.add(currentRoutePath());
  }
  const pending = internal.candidates.filter((candidate) => !internal.visitedRoutes.has(candidate.path));
  pending.sort((a, b) => (b.wildcard - a.wildcard) || (a.parameterized - b.parameterized) || (a.path.split('/').length - b.path.split('/').length) || a.path.localeCompare(b.path));
  const next = pending[0];
  if (!next) return null;
  if (internal.navigations.length >= MAX_ROUTE_NAVIGATIONS) {
    unsupported(next.template, 'dynamic route generator exceeds the deterministic navigation bound');
    return null;
  }
  internal.visitedRoutes.add(next.path);
  const hashMode = internal.routerMode === 'hash';
  const url = hashMode ? `/#${next.path}` : next.path;
  try {
    globalThis.window?.history?.pushState?.({}, '', url);
    dispatchNavigationEvents(hashMode);
    internal.navigations.push({
      to: next.path,
      template: next.template,
      url,
      mode: hashMode ? 'hash' : 'path',
      ...(next.parameterized ? { parameterValue: MOCK_PARAMETER_VALUE, provenance: MOCK_PARAMETER_PROVENANCE } : {}),
    });
    return { to: next.path, mode: hashMode ? 'hash' : 'path' };
  } catch (error) {
    unsupported(next.template, `navigation to the deterministic route input failed: ${error instanceof Error ? error.message : String(error)}`);
    return null;
  }
}
export function renderApplication(React, createRoot, component) {
  if ((typeof component !== 'function' && (component === null || typeof component !== 'object')) || typeof createRoot !== 'function') return false;
  try {
    const host = globalThis.document?.createElement?.('div');
    if (!host || !globalThis.document?.body) return false;
    host.setAttribute('data-dui-route-probe-root', '');
    globalThis.document.body.appendChild(host);
    createRoot(host).render(React.createElement(component));
    internal.renderAttempts.push({ status: 'invoked' });
    return true;
  } catch (error) {
    internal.renderAttempts.push({ status: 'error', error: error instanceof Error ? error.message : String(error) });
    return false;
  }
}
async function collectLazy(value, found, seen, depth = 0) {
  if (!value || typeof value !== 'object' || seen.has(value) || depth > 40) return;
  seen.add(value);
  if (typeof value.lazy === 'function') found.add(value.lazy);
  if (isElement(value)) {
    const lazyLoader = internal.lazyLoaders.get(value.type);
    if (lazyLoader) found.add(lazyLoader);
    collectLazy(value.props?.children, found, seen, depth + 1);
  }
  if (Array.isArray(value)) for (const item of value) collectLazy(item, found, seen, depth + 1);
  else {
    if (isElement(value.element)) collectLazy(value.element, found, seen, depth + 1);
    if (Array.isArray(value.children)) for (const item of value.children) collectLazy(item, found, seen, depth + 1);
  }
  seen.delete(value);
}
async function resolveLazyLoaders() {
  const found = new Set();
  for (const capture of internal.captures) collectLazy(capture.routes, found, new Set());
  await Promise.all([...found].map(async (loader) => {
    try {
      const expired = Symbol('lazy-timeout');
      const value = await Promise.race([
        Promise.resolve().then(() => loader()),
        new Promise((resolve) => setTimeout(() => resolve(expired), 2000)),
      ]);
      if (value === expired) internal.lazyResults.set(loader, { status: 'error', error: 'lazy loader did not settle within the execution budget' });
      else internal.lazyResults.set(loader, { status: 'ok', value });
    } catch (error) {
      internal.lazyResults.set(loader, { status: 'error', error: error instanceof Error ? error.message : String(error) });
    }
  }));
}
function functionRef(value) {
  return { kind: 'function', name: value.name || '', source: Function.prototype.toString.call(value) };
}
function identityRef(value, identity) {
  const out = { kind: 'component', module: identity.module, export: identity.export };
  if (typeof value === 'function') {
    out.name = value.name || '';
    try { out.source = Function.prototype.toString.call(value); } catch { /* source stays absent */ }
  } else if (value !== null && typeof value === 'object') {
    if (typeof value.type === 'function') out.type = typeRef(value.type, 8);
    if (typeof value.render === 'function') out.render = typeRef(value.render, 8);
  }
  return out;
}
function typeRef(value, depth = 0) {
  if (typeof value === 'string') return { kind: 'intrinsic', name: value };
  if (typeof value === 'symbol') return { kind: 'symbol', name: String(value) };
  if (typeof value === 'function') {
    const library = internal.libraryTypes.get(value);
    if (library) return { kind: 'library', name: library };
    const identity = internal.identities.get(value);
    if (identity) return identityRef(value, identity);
    return functionRef(value);
  }
  if (value !== null && typeof value === 'object') {
    const library = internal.libraryTypes.get(value);
    if (library) return { kind: 'library', name: library };
    const identity = internal.identities.get(value);
    if (identity) return identityRef(value, identity);
    if (depth < 6 && typeof value.type === 'function') return { kind: 'memo', type: typeRef(value.type, depth + 1) };
    if (depth < 6 && typeof value.render === 'function') return { kind: 'forwardRef', render: typeRef(value.render, depth + 1) };
    const loader = internal.lazyLoaders.get(value);
    if (loader) return { kind: 'lazy', ...lazyResolution(loader) };
    return { kind: 'object', name: value.constructor?.name || 'object' };
  }
  return { kind: typeof value };
}
function moduleComponent(namespace) {
  if (!namespace || typeof namespace !== 'object') return { error: 'lazy loader did not return an object' };
  if ('Component' in namespace) return { component: typeRef(namespace.Component) };
  if ('default' in namespace) return { component: typeRef(namespace.default) };
  const exported = Object.keys(namespace).filter((key) => typeof namespace[key] === 'function');
  if (exported.length === 1) return { component: typeRef(namespace[exported[0]]) };
  return { error: exported.length ? `ambiguous lazy component exports: ${exported.join(', ')}` : 'lazy module exposes no component function' };
}
function lazyResolution(loader) {
  const result = internal.lazyResults.get(loader);
  if (!result) return { error: 'lazy loader was not evaluated' };
  if (result.status === 'error') return { error: result.error };
  return moduleComponent(result.value);
}
function simpleProps(props) {
  const out = {};
  for (const key of ['to', 'replace', 'caseSensitive', 'path', 'index']) {
    const value = props?.[key];
    if (['string', 'number', 'boolean'].includes(typeof value)) out[key] = value;
  }
  return out;
}
function serializeElement(value, seen, depth) {
  const children = [];
  const readChildren = (child) => {
    if (Array.isArray(child)) return child.forEach(readChildren);
    if (isElement(child) && depth < 40) children.push(serializeElement(child, seen, depth + 1));
  };
  readChildren(value.props?.children);
  return {
    kind: 'react-element',
    type: typeRef(value.type),
    props: simpleProps(value.props),
    children,
  };
}
function serializeRoute(route, seen = new Set(), depth = 0) {
  if (!route || typeof route !== 'object' || depth > 40) return { kind: 'invalid-route' };
  if (seen.has(route)) return { kind: 'circular-route' };
  seen.add(route);
  const out = {};
  if ('path' in route) out.path = typeof route.path === 'string' ? route.path : { kind: 'unresolved', text: String(route.path) };
  if ('index' in route) out.index = route.index === true;
  if ('caseSensitive' in route) out.caseSensitive = route.caseSensitive === true;
  if ('Component' in route) out.Component = typeRef(route.Component);
  if ('element' in route) out.element = isElement(route.element) ? serializeElement(route.element, seen, depth + 1) : { kind: 'non-element' };
  if ('lazy' in route) {
    out.lazy = typeof route.lazy === 'function' ? lazyResolution(route.lazy) : { error: 'lazy is not a function' };
  }
  if (Array.isArray(route.children)) out.children = route.children.map((child) => serializeRoute(child, seen, depth + 1));
  seen.delete(route);
  return out;
}
function publishProbe() {
  processDeclarativeCaptures();
  probe.status = 'ok';
  probe.result = {
    captures: internal.captures.map((capture) => ({
      factory: capture.factory,
      stack: capture.stack,
      base: capture.base,
      location: capture.location,
      routes: Array.isArray(capture.routes) ? capture.routes.map((route) => serializeRoute(route)) : [],
    })),
    invocations: internal.invocations,
    moduleErrors: internal.moduleErrors,
    unsupportedGenerators: internal.unsupportedGenerators,
    exploration: {
      navigations: internal.navigations,
      candidates: internal.candidates,
      bounded: MAX_ROUTE_NAVIGATIONS,
      renderAttempts: internal.renderAttempts,
    },
  };
}
export async function finishProbe() {
  try {
    await resolveLazyLoaders();
    publishProbe();
  } catch (error) {
    probe.status = 'error';
    probe.error = error instanceof Error ? error.message : String(error);
  }
}
Object.defineProperty(probe, '__duiProbeInternalDrive', { value: driveRouteExploration });
Object.defineProperty(probe, '__duiProbeInternalFinalize', { value: publishProbe });
"##;

const PROBE_BUILD: &str = r##"
import { createRequire } from 'node:module';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { resolveViteEntry } from './module-resolution.mjs';

function opt(name) {
  const index = process.argv.indexOf(name);
  return index >= 0 ? process.argv[index + 1] : undefined;
}
const project = path.resolve(opt('--project') ?? process.cwd());
const configPath = path.resolve(opt('--config') ?? 'probe-config.json');
const outdir = path.resolve(opt('--out') ?? 'artifact');
const config = JSON.parse(fs.readFileSync(configPath, 'utf8'));
const sourceRoot = path.resolve(config.sourceRoot ?? project);
const scratch = path.dirname(configPath);
const projectRequire = createRequire(path.join(project, 'package.json'));
function moduleSpecifier(file) {
  return pathToFileURL(file).href;
}
function bundleSpecifier(file) {
  return path.normalize(file).replaceAll('\\', '/');
}
function resolvePackage(spec) {
  try { return projectRequire.resolve(spec); } catch { return null; }
}
const routerSpec = config.router ?? {};
const routerRuntimeConfig = {
  pathFactories: Array.isArray(routerSpec.pathFactories) ? routerSpec.pathFactories : [],
  hashFactories: Array.isArray(routerSpec.hashFactories) ? routerSpec.hashFactories : [],
  routeComponent: typeof routerSpec.routeComponent === 'string' ? routerSpec.routeComponent : '',
};
function writeRouterFacade(file, original, domOriginal) {
  const runtime = bundleSpecifier(path.join(scratch, 'probe-runtime.mjs'));
  const originalModule = bundleSpecifier(original);
  const runtimePackage = routerSpec.runtimePackage;
  const routesComponent = routerSpec.routesComponent;
  const routesHook = routerSpec.routesHook;
  const libraryNames = [routerSpec.redirectComponent, routerSpec.routeComponent].filter((name) => typeof name === 'string' && name.length > 0);
  const libraryRegistrations = libraryNames
    .map((name) => `if (ns[${JSON.stringify(name)}]) registerLibraryComponent(${JSON.stringify(name)}, ns[${JSON.stringify(name)}]);`)
    .join('\n');
  const pathRouterExports = (Array.isArray(routerSpec.pathRouterComponents) ? routerSpec.pathRouterComponents : [])
    .map((name) => `export function ${name}(props) { noteRouterMode('path'); return ns[${JSON.stringify(name)}](props); }`)
    .join('\n');
  const hashRouterExports = (Array.isArray(routerSpec.hashRouterComponents) ? routerSpec.hashRouterComponents : [])
    .map((name) => `export function ${name}(props) { noteRouterMode('hash'); return ns[${JSON.stringify(name)}](props); }`)
    .join('\n');
  const factoryExports = (Array.isArray(routerSpec.factories) ? routerSpec.factories : [])
    .map((name) => `export function ${name}(...args) { return capture(${JSON.stringify(name)}, args); }`)
    .join('\n');
  const source = `import * as ns from ${JSON.stringify(originalModule)};
import * as RouterReact from ${JSON.stringify(runtimePackage)};
import { captureFactory, captureRoutes, configureRouter, noteRouterMode, registerLibraryComponent } from ${JSON.stringify(runtime)};
export * from ${JSON.stringify(originalModule)};
configureRouter(${JSON.stringify(routerRuntimeConfig)});
const RouteNestingContext = RouterReact.createContext({ depth: 0, base: null });
${libraryRegistrations}
function capture(factory, args) {
  captureFactory(factory, args, new Error().stack);
  return ns[factory](...args);
}
function routerContext() {
  const context = { pathnameBase: '/', location: globalThis.window?.location?.pathname || '/' };
  try {
    if (typeof ns.useMatches === 'function') {
      const matches = ns.useMatches() ?? [];
      const match = matches[matches.length - 1];
      if (match?.pathnameBase) context.pathnameBase = match.pathnameBase;
      if (match?.pathname) context.location = match.pathname;
    }
  } catch {
  }
  return context;
}
export function ${routesComponent}(props) {
  const parent = RouterReact.useContext(RouteNestingContext);
  const capture = captureRoutes(props?.children, routerContext(), new Error().stack, parent);
  const rendered = ns[${JSON.stringify(routesComponent)}](props);
  return RouterReact.createElement(
    RouteNestingContext.Provider,
    { value: { depth: (capture?.depth ?? parent.depth) + 1, base: capture?.childBase ?? parent.base } },
    rendered,
  );
}
export function ${routesHook}(routes, location) {
  const parent = RouterReact.useContext(RouteNestingContext);
  captureRoutes(routes, routerContext(), new Error().stack, parent);
  return ns[${JSON.stringify(routesHook)}](routes, location);
}
${pathRouterExports}
${hashRouterExports}
${factoryExports}
`;
  fs.writeFileSync(file, source);
}
function writeReactFacade(file, original) {
  const runtime = bundleSpecifier(path.join(scratch, 'probe-runtime.mjs'));
  const originalModule = bundleSpecifier(original);
  const source = `import * as ns from ${JSON.stringify(originalModule)};
import originalDefault from ${JSON.stringify(originalModule)};
import { captureLazy } from ${JSON.stringify(runtime)};
export * from ${JSON.stringify(originalModule)};
export function lazy(loader) {
  const type = ns.lazy(loader);
  captureLazy(type, loader);
  return type;
}
const defaultBase = originalDefault && (typeof originalDefault === 'object' || typeof originalDefault === 'function') ? originalDefault : ns;
const defaultExport = Object.assign(Object.create(Object.getPrototypeOf(defaultBase) ?? null), defaultBase, { lazy });
export default defaultExport;
`;
  fs.writeFileSync(file, source);
}
const facades = {};
function packageDirectory(file) {
  let current = path.dirname(file);
  while (current !== path.dirname(current)) {
    if (fs.existsSync(path.join(current, 'package.json'))) return current;
    current = path.dirname(current);
  }
  return null;
}
function addFacade(spec, file, original) {
  facades[spec] = file;
}
{
  const original = routerSpec.primaryPackage ? resolvePackage(routerSpec.primaryPackage) : null;
  if (original) {
    const file = path.join(scratch, 'facade-router.mjs');
    writeRouterFacade(file, original, routerSpec.domSubpath ? resolvePackage(routerSpec.domSubpath) : null);
    for (const spec of Array.isArray(routerSpec.packages) ? routerSpec.packages : []) addFacade(spec, file, original);
  }
}
{
  const original = routerSpec.runtimePackage ? resolvePackage(routerSpec.runtimePackage) : null;
  if (original) {
    const file = path.join(scratch, 'facade-react.mjs');
    writeReactFacade(file, original);
    addFacade(routerSpec.runtimePackage, file, original);
  }
  const domClient = routerSpec.domClientPackage ? resolvePackage(routerSpec.domClientPackage) : null;
  if (domClient) addFacade(routerSpec.domClientPackage, domClient, domClient);
}
function invokeStatements() {
  const lines = [];
  config.routers.forEach((router, index) => {
    for (const name of router.invokes) {
      lines.push(`if (Router${index} && typeof Router${index}[${JSON.stringify(name)}] === 'function') await invokeFactory(${JSON.stringify(`${router.path}#${name}`)}, () => Router${index}[${JSON.stringify(name)}]());`);
    }
  });
  return lines.join('\n');
}
function entrySource(registrations) {
  const runtime = bundleSpecifier(path.join(scratch, 'probe-runtime.mjs'));
  const routerImports = config.routers.map((router, index) => `let Router${index};
try { Router${index} = await import(${JSON.stringify(bundleSpecifier(router.absolute))}); }
catch (error) { recordModuleError(${JSON.stringify(router.path)}, error); }`).join('\n');
  const registerCalls = registrations.map((file) => `registerModule(${JSON.stringify(file.relative)}, await import(${JSON.stringify(bundleSpecifier(file.absolute))}));`).join('\n');
  const routerCalls = config.routers.map((router, index) => `if (Router${index}) registerModule(${JSON.stringify(router.path)}, Router${index});`).join('\n');
  const applicationImport = config.entry ? `let ApplicationEntry = null;
try { ApplicationEntry = await import(${JSON.stringify(bundleSpecifier(path.resolve(config.entry)))}); }
catch (error) { recordModuleError('application-entry', error); }` : 'let ApplicationEntry = null;';
  const rootCandidateImport = config.rootCandidate ? `let RootCandidate = null;
try { RootCandidate = await import(${JSON.stringify(bundleSpecifier(path.resolve(config.rootCandidate)))}); }
catch (error) { recordModuleError('application-root-candidate', error); }` : 'let RootCandidate = null;';
  return `import { configureRouter, finishProbe, invokeFactory, recordModuleError, registerModule, renderApplication } from ${JSON.stringify(runtime)};
import * as ProbeReact from ${JSON.stringify(routerSpec.runtimePackage)};
import { createRoot as probeCreateRoot } from ${JSON.stringify(routerSpec.domClientPackage)};
configureRouter(${JSON.stringify(routerRuntimeConfig)});
${applicationImport}
${rootCandidateImport}
${routerImports}
${routerCalls}
${registerCalls}
${invokeStatements()}
let rendered = false;
if (ApplicationEntry?.default) rendered = renderApplication(ProbeReact, probeCreateRoot, ApplicationEntry.default);
if (!rendered && RootCandidate?.default) renderApplication(ProbeReact, probeCreateRoot, RootCandidate.default);
await finishProbe();
`;
}
function decodeMappedSource(text) {
  try { return decodeURIComponent(text); } catch { return text; }
}
function mappedSourceFile(mapFile, source) {
  if (typeof source !== 'string' || !source || source.startsWith('\0')) return null;
  let text = decodeMappedSource(source);
  if (/^[a-z][a-z0-9+.-]*:\/\//i.test(text)) {
    try {
      if (!text.startsWith('file://')) return null;
      text = fileURLToPath(text);
    } catch {
      return null;
    }
  }
  text = text.replace(/^\.\//, '');
  if (!/\.(?:tsx?|mts|cts|mjs|cjs|jsx?)(?:\?.*)?$/.test(text)) return null;
  text = text.replace(/[?#].*$/, '');
  const absolute = path.isAbsolute(text) || /^[a-z]:[\\/]/i.test(text) || text.startsWith('\\\\')
    ? path.normalize(text)
    : path.resolve(path.dirname(mapFile), text);
  try { return fs.realpathSync(absolute); } catch { return null; }
}
function artifactSourceMaps(directory, depth = 0) {
  if (depth > 4) return [];
  let entries = [];
  try { entries = fs.readdirSync(directory, { withFileTypes: true }); } catch { return []; }
  const out = [];
  for (const entry of entries) {
    const file = path.join(directory, entry.name);
    if (entry.isDirectory()) out.push(...artifactSourceMaps(file, depth + 1));
    else if (entry.isFile() && entry.name.endsWith('.js.map')) out.push(file);
  }
  return out;
}
function projectInputFiles() {
  const files = new Map();
  let projectRoot;
  try { projectRoot = fs.realpathSync(sourceRoot); } catch { return []; }
  for (const mapFile of artifactSourceMaps(outdir)) {
    let map;
    try { map = JSON.parse(fs.readFileSync(mapFile, 'utf8')); } catch { continue; }
    for (const source of Array.isArray(map.sources) ? map.sources : []) {
      const real = mappedSourceFile(mapFile, source);
      if (!real) continue;
      if (!real.startsWith(projectRoot + path.sep)) continue;
      if (real.includes(`${path.sep}node_modules${path.sep}`)) continue;
      const relative = path.relative(projectRoot, real).replaceAll('\\', '/');
      if (!relative || relative.startsWith('../')) continue;
      files.set(relative, { absolute: real, relative });
    }
  }
  return [...files.values()].sort((a, b) => a.relative.localeCompare(b.relative));
}
async function buildWithVite(viteEntry, registrations) {
  const vite = await import(moduleSpecifier(viteEntry));
  fs.rmSync(outdir, { recursive: true, force: true });
  fs.mkdirSync(outdir, { recursive: true });
  const entry = path.join(scratch, 'probe-entry.mjs');
  fs.writeFileSync(entry, entrySource(registrations));
  const facadePlugin = {
    name: 'dui-route-probe-facades',
    enforce: 'pre',
    resolveId(id, importer) {
      const facade = facades[id];
      return facade ? { id: facade, moduleSideEffects: true } : null;
    },
  };
  await vite.build({
    root: project,
    appType: 'custom',
    cacheDir: path.join(scratch, 'vite-cache'),
    clearScreen: false,
    logLevel: 'silent',
    plugins: [facadePlugin],
    resolve: {
      alias: Object.entries(facades).map(([spec, file]) => ({
        find: new RegExp(`^${spec.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}$`),
        replacement: bundleSpecifier(file),
      })),
    },
    define: {
      'process.env.NODE_ENV': '"production"',
    },
    build: {
      target: 'es2022',
      outDir: outdir,
      emptyOutDir: true,
      copyPublicDir: false,
      sourcemap: true,
      minify: false,
      reportCompressedSize: false,
      lib: {
        entry,
        formats: ['es'],
        fileName: () => 'probe-entry.js',
      },
      rollupOptions: {
        external: [],
        output: {
          preserveModules: false,
        },
      },
    },
  });
}
function errorMessage(error) {
  if (error instanceof Error && error.message) return error.message;
  if (error && typeof error === 'object' && typeof error.message === 'string') return error.message;
  return String(error);
}
const buildTools = [
  {
    name: 'vite',
    resolve: () => resolveViteEntry(project),
    build: buildWithVite,
  },
];
function detectBuildTool() {
  const errors = [];
  for (const tool of buildTools) {
    try {
      const entry = tool.resolve();
      if (entry) return { ...tool, entry };
    } catch (error) {
      errors.push(`${tool.name}: ${errorMessage(error)}`);
    }
  }
  throw new Error(`the project does not expose a supported build tool through its installed dependencies (${errors.join('; ') || 'none detected'})`);
}
try {
  const tool = detectBuildTool();
  await tool.build(tool.entry, []);
  const registrations = projectInputFiles();
  await tool.build(tool.entry, registrations);
  if (!fs.existsSync(path.join(outdir, 'probe-entry.js'))) {
    throw new Error(`the ${tool.name} build did not emit probe-entry.js`);
  }
  console.log(JSON.stringify({ status: 'ok', buildTool: tool.name, routers: config.routers.length, registrations: registrations.length }));
} catch (error) {
  console.error(errorMessage(error));
  process.exit(1);
}

"##;

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn write(root: &Path, path: &str, text: &str) {
        let file = root.join(path);
        fs::create_dir_all(file.parent().expect("parent")).expect("mkdir");
        fs::write(file, text).expect(path);
    }

    fn copy_directory(source: &Path, target: &Path) {
        for entry in fs::read_dir(source).expect("read fixture directory") {
            let entry = entry.expect("fixture directory entry");
            let source_path = entry.path();
            let target_path = target.join(entry.file_name());
            if source_path.is_dir() {
                fs::create_dir_all(&target_path).expect("create copied fixture directory");
                copy_directory(&source_path, &target_path);
            } else {
                fs::copy(&source_path, &target_path).expect("copy fixture file");
            }
        }
    }

    fn write_router_fixture(root: &Path, vite_shim: bool) -> bool {
        write_named_router_fixture(root, "react-router-object", vite_shim)
    }

    fn write_named_router_fixture(root: &Path, fixture_name: &str, vite_shim: bool) -> bool {
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures")
            .join(fixture_name)
            .canonicalize()
            .expect("react router fixture");
        fs::create_dir_all(root).expect("create fixture copy root");
        copy_directory(&fixture, root);
        write(
            root,
            "node_modules/react/package.json",
            r#"{"name":"react","type":"module","exports":{".":"./index.mjs","./jsx-runtime":"./jsx-runtime.mjs"}}"#,
        );
        write(
            root,
            "node_modules/react/index.mjs",
            r#"
export function lazy(loader) { return { fixtureLazy: true, loader }; }
export function createElement(type, props, ...children) { return { type, props: { ...(props ?? {}), children } }; }
export function createContext(defaultValue) {
  const context = { current: defaultValue };
  context.Provider = function Provider(props) {
    const previous = context.current;
    context.current = props?.value;
    try { return props?.children; } finally { context.current = previous; }
  };
  return context;
}
export function useContext(context) { return context.current; }
const api = { lazy, createElement, createContext, useContext };
export default api;
"#,
        );
        write(
            root,
            "node_modules/react/jsx-runtime.mjs",
            r#"
export const Fragment = Symbol.for('fixture.fragment');
export function jsx(type, props) { return { type, props: props ?? {} }; }
export const jsxs = jsx;
"#,
        );
        write(
            root,
            "node_modules/react-dom/package.json",
            r#"{"name":"react-dom","type":"module","exports":{"./client":"./client.mjs"}}"#,
        );
        write(
            root,
            "node_modules/react-dom/client.mjs",
            r#"
function renderElement(value) {
  if (Array.isArray(value)) return value.map(renderElement);
  if (value && typeof value === 'object' && 'type' in value && 'props' in value && typeof value.type === 'function') {
    return renderElement(value.type(value.props ?? {}));
  }
  return value;
}
export function createRoot() {
  return {
    render(element) {
      const render = () => renderElement(element);
      globalThis.__fixtureRender = render;
      render();
    },
  };
}
"#,
        );
        write(
            root,
            "node_modules/react-router/package.json",
            r#"{"name":"react-router","type":"module","exports":{".":"./index.mjs","./dom":"./index.mjs"}}"#,
        );
        write(
            root,
            "node_modules/react-router/index.mjs",
            r#"
let matchStack = [];
let listening = false;
function readLocation() {
  const hash = globalThis.window?.location?.hash ?? '';
  if (hash.startsWith('#/')) return hash.slice(1).split(/[?#]/)[0] || '/';
  return globalThis.window?.location?.pathname || '/';
}
function normalize(path) {
  let out = path || '/';
  if (!out.startsWith('/')) out = `/${out}`;
  while (out.includes('//')) out = out.replaceAll('//', '/');
  while (out.length > 1 && out.endsWith('/')) out = out.slice(0, -1);
  return out;
}
function join(base, child) {
  if (!child) return normalize(base);
  if (child.startsWith('/')) return normalize(child);
  return normalize((!base || base === '/') ? `/${child}` : `${base}/${child}`);
}
function childList(value, out = []) {
  if (Array.isArray(value)) value.forEach((item) => childList(item, out));
  else if (value && typeof value === 'object' && 'type' in value && 'props' in value) out.push(value);
  return out;
}
function renderElement(value) {
  if (Array.isArray(value)) return value.map(renderElement);
  if (value && typeof value === 'object' && 'type' in value && 'props' in value && typeof value.type === 'function') {
    return renderElement(value.type(value.props ?? {}));
  }
  return value;
}
function parts(path) { return normalize(path).split('/').filter(Boolean); }
function exactMatch(pattern, current) {
  const left = parts(pattern);
  const right = parts(current);
  if (left.length !== right.length) return false;
  return left.every((part, index) => part.startsWith(':') || part.startsWith('$') || part === right[index]);
}
function matchRoute(route, base, current) {
  const props = route.props ?? {};
  if (props.index === true) return exactMatch(base, current) ? { pathname: current, pathnameBase: normalize(base) } : null;
  if (typeof props.path !== 'string') return null;
  const full = join(base, props.path);
  if (/(^|\/)\*\??$/.test(full)) {
    const prefix = normalize(full.replace(/(^|\/)\*\??$/, ''));
    if (current === prefix || current.startsWith(`${prefix}/`)) return { pathname: current, pathnameBase: prefix };
    return null;
  }
  return exactMatch(full, current) ? { pathname: current, pathnameBase: full } : null;
}
export function useMatches() {
  const current = readLocation();
  return matchStack.length ? [...matchStack] : [{ pathname: current, pathnameBase: '/' }];
}
export function BrowserRouter(props) {
  if (!listening && globalThis.window?.addEventListener) {
    listening = true;
    globalThis.window.addEventListener('popstate', () => globalThis.__fixtureRender?.());
    globalThis.window.addEventListener('hashchange', () => globalThis.__fixtureRender?.());
  }
  return renderElement(props?.children);
}
export function HashRouter(props) { return BrowserRouter(props); }
export function MemoryRouter(props) { return BrowserRouter(props); }
export function Routes(props) {
  const current = readLocation();
  const parent = useMatches()[useMatches().length - 1];
  const base = parent?.pathnameBase || '/';
  for (const route of childList(props?.children)) {
    const match = matchRoute(route, base, current);
    if (!match) continue;
    matchStack.push(match);
    try { return renderElement(route.props?.element); } finally { matchStack.pop(); }
  }
  return null;
}
export function useRoutes(routes) { return Routes({ children: routes }); }
export function createBrowserRouter(routes) { return { routes }; }
export function createHashRouter(routes) { return { routes }; }
export function createMemoryRouter(routes) { return { routes }; }
export function Navigate() { return null; }
export function Outlet() { return null; }
export function Route() { return null; }
"#,
        );
        if !vite_shim {
            return true;
        }
        let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .expect("repo root");
        let Some(vite) = [
            "fixtures/large-router/node_modules/vite/dist/node/index.js",
            "fixtures/toggle/node_modules/vite/dist/node/index.js",
            "apps/canvas/node_modules/vite/dist/node/index.js",
        ]
        .into_iter()
        .map(|candidate| repo.join(candidate))
        .find(|path| path.is_file()) else {
            return false;
        };
        write(
            root,
            "node_modules/vite/package.json",
            r#"{"name":"vite","type":"module","exports":{".":"./index.mjs","./package.json":"./package.json"}}"#,
        );
        let vite_url = url::Url::from_file_path(&vite).expect("vite module file URL");
        write(
            root,
            "node_modules/vite/index.mjs",
            &format!(r#"export * from "{vite_url}";"#),
        );
        true
    }

    #[test]
    fn route_factories_come_from_stacks_metadata_and_match_all_prior_factories() {
        assert_eq!(
            route_factories(),
            &[
                "createBrowserRouter".to_owned(),
                "createHashRouter".to_owned(),
                "createMemoryRouter".to_owned(),
            ]
        );
        for factory in route_factories() {
            let source = format!("export function buildRouter() {{ return {factory}([]); }}");
            assert_eq!(
                candidate_invokes(&source, true),
                vec!["buildRouter"],
                "expected {factory} to be detected"
            );
        }
        assert!(
            candidate_invokes(
                "export function buildRouter() { return createOther([]); }",
                true
            )
            .is_empty()
        );
    }

    #[test]
    fn probe_config_carries_router_metadata_from_stacks_toml() {
        let dir = tempfile::tempdir().expect("probe dir");
        write_probe_files(
            dir.path(),
            dir.path(),
            &dir.path().join("src/main.tsx"),
            None,
            &[],
        )
        .expect("write probe files");
        let config: Value = serde_json::from_str(
            &fs::read_to_string(dir.path().join("probe-config.json")).expect("read probe-config"),
        )
        .expect("parse probe-config");
        assert_eq!(config["router"]["stackId"], "react-router");
        assert_eq!(
            config["router"]["packages"],
            json!(["react-router", "react-router-dom"])
        );
        assert_eq!(
            config["router"]["factories"],
            json!([
                "createBrowserRouter",
                "createHashRouter",
                "createMemoryRouter"
            ])
        );
        assert_eq!(config["router"]["redirectComponent"], "Navigate");
    }

    #[test]
    fn router_factory_invocation_scan_accepts_only_exported_zero_argument_factories() {
        assert_eq!(
            candidate_invokes(
                "export function createRouter() { return createBrowserRouter([]); }",
                true
            ),
            vec!["createRouter"]
        );
        assert_eq!(
            candidate_invokes(
                "export const createRouter = () => createBrowserRouter([]);",
                true
            ),
            vec!["createRouter"]
        );
        assert!(
            candidate_invokes("export const router = createBrowserRouter([]);", true).is_empty()
        );
        assert!(candidate_invokes(
            "export function createRouter(options: Options) { return createBrowserRouter([]); }",
            true
        )
        .is_empty());
    }

    #[test]
    fn executed_route_table_resolves_helpers_wrappers_lazy_and_redirects() {
        let dir = tempfile::tempdir().expect("fixture");
        if !write_router_fixture(dir.path(), true) {
            eprintln!("skipping executed route test: repository Vite dependency is not installed");
            return;
        }
        let mut model = dui_lang_typescript::extract(dir.path(), Path::new("src/main.tsx"))
            .expect("static extraction");
        let report = apply(
            dir.path(),
            dir.path(),
            Path::new("src/main.tsx"),
            &mut model,
        );
        assert!(report.executed, "execution failed: {:?}", report.reason);
        assert_eq!(
            report.unresolved, 1,
            "diagnostics: {:#?}",
            model.diagnostics
        );
        assert_eq!(report.redirects, 1);
        sm::validate(&model).expect("executed source model remains valid");
        let mut routes: Vec<_> = model
            .screens
            .iter()
            .filter_map(|screen| screen.route.as_deref())
            .collect();
        routes.sort_unstable();
        assert_eq!(
            routes,
            vec![
                "/",
                "/broken-lazy",
                "/direct-component",
                "/guarded",
                "/lazy",
                "/lazy/panel",
                "/legacy",
                "/orders",
                "/react-lazy"
            ]
        );
        let screen = |route: &str| {
            model
                .screens
                .iter()
                .find(|screen| screen.route.as_deref() == Some(route))
                .expect(route)
        };
        assert_eq!(screen("/orders").component, "src/pages/Orders.tsx#Orders");
        assert_eq!(
            screen("/orders").layout_chain,
            vec!["src/pages/Shell.tsx#Shell"]
        );
        assert_eq!(
            screen("/guarded").component,
            "src/pages/Guarded.tsx#Guarded"
        );
        assert_eq!(
            screen("/guarded").layout_chain,
            vec![
                "src/pages/Shell.tsx#Shell",
                "src/pages/SessionGate.tsx#SessionGate"
            ]
        );
        assert_eq!(
            screen("/lazy").component,
            "src/pages/LazyPanel.tsx#LazyPanel"
        );
        assert_eq!(
            screen("/lazy/panel").component,
            "src/pages/LazyChild.tsx#LazyChild"
        );
        assert_eq!(
            screen("/lazy/panel").layout_chain,
            vec![
                "src/pages/Shell.tsx#Shell",
                "src/pages/LazyPanel.tsx#LazyPanel"
            ]
        );
        assert_eq!(
            screen("/react-lazy").component,
            "src/pages/Reports.tsx#Reports"
        );
        assert_eq!(
            screen("/direct-component").component,
            "src/pages/Orders.tsx#Orders"
        );
        assert!(
            !model
                .components
                .iter()
                .any(|component| component.id.starts_with("executed-route:")),
            "executed discovery must not synthesize route composition components"
        );
        let broken = screen("/broken-lazy");
        assert!(broken.name.contains("unresolved"));
        let broken_component = model
            .component(&broken.component)
            .expect("broken route component");
        assert!(matches!(broken_component.root, sm::Node::Placeholder(_)));
        assert_eq!(screen("/legacy").component, "src/pages/Legacy.tsx#Legacy");
        assert!(
            model
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "redirect-route"
                    && diagnostic.message == "/old-orders redirects to /orders")
        );
        assert!(
            model
                .screens
                .iter()
                .all(|screen| screen.route.as_deref() != Some("/old-orders")),
            "a declared redirect is not a screen"
        );
        assert_eq!(
            sm::resolve_redirect(&model, "/old-orders"),
            sm::RedirectResolution::Screen {
                chain: vec!["/old-orders".into(), "/orders".into()],
                screen: "route:/orders".into(),
            }
        );
        sm::validate(&model).expect("redirect edges validate");
    }

    #[test]
    fn runtime_registered_routes_are_enumerated_with_mock_inputs_and_unsupported_reasons() {
        let dir = tempfile::tempdir().expect("fixture");
        if !write_named_router_fixture(dir.path(), "react-router-runtime", true) {
            eprintln!("skipping runtime route test: repository Vite dependency is not installed");
            return;
        }
        let mut model = dui_lang_typescript::extract(dir.path(), Path::new("src/main.tsx"))
            .expect("static extraction");
        let report = apply(
            dir.path(),
            dir.path(),
            Path::new("src/main.tsx"),
            &mut model,
        );
        assert!(report.executed, "execution failed: {:?}", report.reason);
        sm::validate(&model).expect("executed source model remains valid");
        let mut concrete: Vec<_> = model
            .screens
            .iter()
            .filter_map(|screen| screen.route.as_deref())
            .collect();
        concrete.sort_unstable();
        assert_eq!(
            concrete,
            vec!["/orders", "/orders/create", "/reviews", "/segments"]
        );
        let mut templates: Vec<_> = model
            .screens
            .iter()
            .filter_map(|screen| screen.route_template.as_deref())
            .collect();
        templates.sort_unstable();
        assert_eq!(templates, vec!["/orders/:id", "/orders/:id/edit"]);
        assert!(
            model.diagnostics.iter().any(|diagnostic| {
                diagnostic.code == "unsupported-dynamic-route-generator"
                    && diagnostic
                        .message
                        .contains("route path is not enumerable as a string")
            }),
            "missing unsupported dynamic generator diagnostic: {:#?}",
            model.diagnostics
        );
        let screen = |route: &str| {
            model
                .screens
                .iter()
                .find(|screen| {
                    screen.route.as_deref() == Some(route)
                        || screen.route_template.as_deref() == Some(route)
                })
                .expect(route)
        };
        assert_eq!(
            screen("/orders").component,
            "src/pages/OrderList.tsx#OrderList"
        );
        assert_eq!(
            screen("/orders/:id").component,
            "src/pages/OrderDetail.tsx#OrderDetail"
        );
    }

    #[test]
    fn execution_failure_preserves_static_route_fallback() {
        let dir = tempfile::tempdir().expect("fixture");
        assert!(write_router_fixture(dir.path(), false));
        let mut model = dui_lang_typescript::extract(dir.path(), Path::new("src/main.tsx"))
            .expect("static extraction");
        let before = model.screens.clone();
        let report = apply(
            dir.path(),
            dir.path(),
            Path::new("src/main.tsx"),
            &mut model,
        );
        assert!(report.attempted);
        assert!(!report.executed);
        assert_eq!(model.screens, before);
        assert!(
            model
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "route-execution-unavailable")
        );
    }
}
