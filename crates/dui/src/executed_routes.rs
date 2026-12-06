//! Execution-assisted React Router discovery for the browserless source map.
//!
//! Static extraction remains the fallback. This shell code builds the already declared router
//! module graph with the project's installed bundler dependency, executes it in the existing
//! confined worker, and converts only the resulting route-table evidence into source-model data.

use dui_core::source_model as sm;
use dui_ports::BrowserlessExecutionJob;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

const ROUTE_FACTORIES: &[&str] = &[
    "createBrowserRouter",
    "createHashRouter",
    "createMemoryRouter",
];
const PROBE_GLOBAL: &str = "__duiRouteProbe";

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
                        && ROUTE_FACTORIES.contains(&callee.utf8_text(src.as_bytes()).unwrap_or(""))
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
        if !ROUTE_FACTORIES.iter().any(|factory| src.contains(factory))
            || !(src.contains("react-router") || src.contains("react-router-dom"))
        {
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

fn write_probe_files(
    directory: &Path,
    source_root: &Path,
    candidates: &[RouterCandidate],
) -> Result<(), String> {
    let config = json!({
        "sourceRoot": source_root,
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
        "<!doctype html><html><body></body></html>",
    )
    .map_err(|e| e.to_string())?;
    fs::write(directory.join("probe-runtime.mjs"), PROBE_RUNTIME).map_err(|e| e.to_string())?;
    fs::write(directory.join("build-probe.mjs"), PROBE_BUILD).map_err(|e| e.to_string())?;
    Ok(())
}

fn node_program() -> String {
    if let Some(paths) = std::env::var_os("PATH") {
        for directory in std::env::split_paths(&paths) {
            for name in ["node", "node.exe"] {
                let candidate = directory.join(name);
                if candidate.is_file() {
                    return candidate.to_string_lossy().into_owned();
                }
            }
        }
    }
    "node".into()
}

fn run_bounded(command: &mut Command, timeout: Duration) -> Result<std::process::Output, String> {
    use std::io::Read;

    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn().map_err(|e| e.to_string())?;
    let mut stdout_pipe = child.stdout.take();
    let mut stderr_pipe = child.stderr.take();
    let stdout_reader = std::thread::spawn(move || {
        let mut out = Vec::new();
        if let Some(pipe) = stdout_pipe.as_mut() {
            let _ = pipe.read_to_end(&mut out);
        }
        out
    });
    let stderr_reader = std::thread::spawn(move || {
        let mut out = Vec::new();
        if let Some(pipe) = stderr_pipe.as_mut() {
            let _ = pipe.read_to_end(&mut out);
        }
        out
    });
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        if started.elapsed() > timeout {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!(
                "route probe build timed out after {} ms",
                timeout.as_millis()
            ));
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    Ok(std::process::Output {
        status,
        stdout: stdout_reader.join().unwrap_or_default(),
        stderr: stderr_reader.join().unwrap_or_default(),
    })
}

fn execute_probe(
    project: &Path,
    source_root: &Path,
    candidates: &[RouterCandidate],
) -> Result<Value, String> {
    let directory = tempfile::tempdir().map_err(|e| e.to_string())?;
    write_probe_files(directory.path(), source_root, candidates)?;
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
    let output = run_bounded(&mut command, Duration::from_secs(20))?;
    if !output.status.success() {
        return Err(format!(
            "route probe build failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let artifact = directory.path().join("artifact");
    let html = directory.path().join("index.html");
    let mut renderer = dui_render_browserless::BrowserlessRenderer::new();
    let job = BrowserlessExecutionJob {
        artifact_root: artifact,
        html,
        module: Some("/probe-entry.js".into()),
        project_root: Some(source_root.to_path_buf()),
        base_url: "https://dui.local/".into(),
        width: 1440,
        height: 920,
        state: json!({"environment":{"language":"en-US"}}),
        bootstrap_js: None,
        measurement_feedback: None,
        probe_global: Some(PROBE_GLOBAL.into()),
        document_scripts: false,
        timeout: Duration::from_secs(10),
        memory_cap_bytes: 512 * 1024 * 1024,
        output_size_cap_bytes: 64 * 1024 * 1024,
        cancellation: None,
    };
    let execution = dui_ports::Renderer::execute_browserless(&mut renderer, &job)
        .map_err(|error| format!("route probe execution failed: {error}"))?;
    Ok(execution
        .output
        .get("probe")
        .cloned()
        .unwrap_or(Value::Null))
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
    if export == "default" {
        if let Ok(src) = fs::read_to_string(module_source_path(model, module, source_root)?) {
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

fn analyze_element(
    element: &Value,
    model: &sm::SourceModel,
    project_root: &Path,
) -> Result<(Option<String>, Vec<String>, Option<String>), String> {
    let type_ref = element.get("type").cloned().unwrap_or(Value::Null);
    if type_ref.get("kind").and_then(Value::as_str) == Some("library")
        && type_ref.get("name").and_then(Value::as_str) == Some("Navigate")
    {
        let target = element
            .get("props")
            .and_then(|props| props.get("to"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        return Ok((None, Vec::new(), Some(target.unwrap_or_default())));
    }
    let own = component_use(&type_ref, model, project_root)?;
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
) -> VisitResult {
    let path_value = route.get("path");
    let has_path = path_value.is_some();
    let path = path_value.and_then(Value::as_str).map(str::to_owned);
    let index = route.get("index").and_then(Value::as_bool) == Some(true);
    let base = if let Some(path) = &path {
        join_route(parent, path)
    } else if index || !parent.is_empty() {
        normalize_route(parent)
    } else {
        parent.to_owned()
    };
    if path
        .as_deref()
        .is_some_and(|path| path == "*" || path.ends_with("/*"))
    {
        return VisitResult {
            screens: Vec::new(),
            redirects: Vec::new(),
            unsupported: vec![(
                base.clone(),
                "wildcard routes are not named screens".into(),
                location.clone(),
            )],
        };
    }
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
            route: base.clone(),
            component,
            chain,
            reason,
            location,
        });
    }
    result
}

fn compose_chain(
    chain: &[String],
    index: usize,
    owner: &str,
    suffix: String,
    location: &sm::Location,
) -> sm::Node {
    let children = if index + 1 < chain.len() {
        vec![compose_chain(
            chain,
            index + 1,
            owner,
            format!("{suffix}.0"),
            location,
        )]
    } else {
        Vec::new()
    };
    sm::Node::Instance(sm::Instance {
        prop_sources: Vec::new(),
        id: format!("{owner}@{suffix}"),
        component: chain[index].clone(),
        props: BTreeMap::new(),
        children,
        location: location.clone(),
    })
}

fn screen_component(model: &mut sm::SourceModel, screen: &FlatScreen) -> Option<String> {
    let component = screen.component.clone()?;
    if screen.chain.is_empty() {
        return Some(component);
    }
    let mut full = screen.chain.clone();
    full.push(component);
    let id = format!("executed-route:{}#route", screen.route);
    if model.component(&id).is_none() {
        let root = compose_chain(&full, 0, &id, "0".into(), &screen.location);
        model.components.push(sm::Component {
            id: id.clone(),
            name: format!("{} route", screen.route),
            location: screen.location.clone(),
            slots: Vec::new(),
            root,
        });
    }
    Some(id)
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
            for route in routes {
                let nested = visit_route(route, "", &[], model, project_root, &location);
                visit.screens.extend(nested.screens);
                visit.redirects.extend(nested.redirects);
                visit.unsupported.extend(nested.unsupported);
            }
        }
    }
    if visit.screens.is_empty() && visit.redirects.is_empty() && visit.unsupported.is_empty() {
        return Err("executed router modules did not declare routes".into());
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
    for mut screen in visit.screens {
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
            let leaf = screen.component.clone();
            let Some(component) = screen_component(model, &screen) else {
                continue;
            };
            let name = leaf
                .as_ref()
                .and_then(|leaf| model.component(leaf))
                .map(|component| component.name.clone())
                .unwrap_or_else(|| screen.route.clone());
            (component, name)
        };
        screen.component = Some(component.clone());
        model.screens.push(sm::Screen {
            route_template: None,
            id: format!("route:{}", screen.route),
            name,
            route: Some(screen.route.clone()),
            component,
            origin: sm::Origin::Syntax,
            location: screen.location.clone(),
        });
    }
    for (from, target, location) in &visit.redirects {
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
    model.components.sort_by(|a, b| a.id.cmp(&b.id));
    model.screens.sort_by(|a, b| a.id.cmp(&b.id));
    Ok((seen.len(), unresolved, visit.redirects.len()))
}

/// Replace static React Router screens with executed route-table evidence when the probe is
/// available. Failure leaves the already extracted static model untouched.
pub(crate) fn apply(
    project: &Path,
    source_root: &Path,
    model: &mut sm::SourceModel,
) -> ExecutedRouteReport {
    let candidates = router_candidates(source_root, model);
    if candidates.is_empty() {
        return ExecutedRouteReport::default();
    }
    let mut report = ExecutedRouteReport {
        attempted: true,
        ..ExecutedRouteReport::default()
    };
    match execute_probe(project, source_root, &candidates) {
        Ok(probe) => match merge_executed_routes(&probe, model, source_root) {
            Ok((screens, unresolved, redirects)) => {
                report.executed = true;
                report.screens = screens;
                report.unresolved = unresolved;
                report.redirects = redirects;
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
  identities: new WeakMap(),
  libraryTypes: new WeakMap(),
  lazyLoaders: new WeakMap(),
  lazyResults: new WeakMap(),
  invocations: [],
  moduleErrors: [],
};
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
export function captureFactory(factory, args, stack) {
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
  for (const key of ['to', 'replace', 'caseSensitive']) {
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
export async function finishProbe() {
  try {
    await resolveLazyLoaders();
    probe.status = 'ok';
    probe.result = {
      captures: internal.captures.map((capture) => ({
        factory: capture.factory,
        stack: capture.stack,
        routes: Array.isArray(capture.routes) ? capture.routes.map((route) => serializeRoute(route)) : [],
      })),
      invocations: internal.invocations,
      moduleErrors: internal.moduleErrors,
    };
  } catch (error) {
    probe.status = 'error';
    probe.error = error instanceof Error ? error.message : String(error);
  }
}
"##;

const PROBE_BUILD: &str = r##"
import { createRequire } from 'node:module';
import fs from 'node:fs';
import path from 'node:path';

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
let esbuild;
try {
  esbuild = projectRequire('esbuild');
} catch {
  try {
    const vitePackage = projectRequire.resolve('vite/package.json');
    esbuild = createRequire(vitePackage)('esbuild');
  } catch (error) {
    throw new Error(`the project does not expose its installed esbuild dependency: ${error.message}`);
  }
}
function resolvePackage(spec) {
  try { return projectRequire.resolve(spec); } catch { return null; }
}
function writeRouterFacade(file, original) {
  const runtime = path.join(scratch, 'probe-runtime.mjs').replaceAll('\\', '/');
  const source = `import * as ns from ${JSON.stringify(original)};
import { captureFactory, registerLibraryComponent } from ${JSON.stringify(runtime)};
export * from ${JSON.stringify(original)};
if (ns.Navigate) registerLibraryComponent('Navigate', ns.Navigate);
function capture(factory, args) {
  captureFactory(factory, args, new Error().stack);
  return ns[factory](...args);
}
export function createBrowserRouter(...args) { return capture('createBrowserRouter', args); }
export function createHashRouter(...args) { return capture('createHashRouter', args); }
export function createMemoryRouter(...args) { return capture('createMemoryRouter', args); }
`;
  fs.writeFileSync(file, source);
}
function writeReactFacade(file, original) {
  const runtime = path.join(scratch, 'probe-runtime.mjs').replaceAll('\\', '/');
  const source = `import * as ns from ${JSON.stringify(original)};
import originalDefault from ${JSON.stringify(original)};
import { captureLazy } from ${JSON.stringify(runtime)};
export * from ${JSON.stringify(original)};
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
for (const spec of ['react-router', 'react-router-dom', 'react-router/dom']) {
  const original = resolvePackage(spec);
  if (!original) continue;
  const file = path.join(scratch, `facade-${spec.replaceAll(/[^a-z0-9]+/gi, '-')}.mjs`);
  writeRouterFacade(file, original);
  facades[spec] = file;
}
{
  const original = resolvePackage('react');
  if (original) {
    const file = path.join(scratch, 'facade-react.mjs');
    writeReactFacade(file, original);
    facades.react = file;
  }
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
  const runtime = path.join(scratch, 'probe-runtime.mjs').replaceAll('\\', '/');
  const routerImports = config.routers.map((router, index) => `let Router${index};
try { Router${index} = await import(${JSON.stringify(router.absolute)}); }
catch (error) { recordModuleError(${JSON.stringify(router.path)}, error); }`).join('\n');
  const registerCalls = registrations.map((file) => `registerModule(${JSON.stringify(file.relative)}, await import(${JSON.stringify(file.absolute)}));`).join('\n');
  const routerCalls = config.routers.map((router, index) => `if (Router${index}) registerModule(${JSON.stringify(router.path)}, Router${index});`).join('\n');
  return `import { finishProbe, invokeFactory, recordModuleError, registerModule } from ${JSON.stringify(runtime)};
${routerImports}
${routerCalls}
${registerCalls}
${invokeStatements()}
await finishProbe();
`;
}
function projectInputFiles(metafile) {
  const files = [];
  const projectRoot = fs.realpathSync(sourceRoot);
  for (const key of Object.keys(metafile.inputs ?? {})) {
    const absolute = path.resolve(project, key);
    let real = absolute;
    try { real = fs.realpathSync(absolute); } catch { continue; }
    if (!real.startsWith(projectRoot + path.sep) && real !== projectRoot) continue;
    if (real.includes(`${path.sep}node_modules${path.sep}`)) continue;
    if (!/\.(tsx?|mjs|jsx?)$/.test(real)) continue;
    files.push({ absolute: real, relative: path.relative(projectRoot, real).replaceAll('\\', '/') });
  }
  files.sort((a, b) => a.relative.localeCompare(b.relative));
  return files;
}
async function build(registrations) {
  fs.rmSync(outdir, { recursive: true, force: true });
  fs.mkdirSync(outdir, { recursive: true });
  const entry = path.join(scratch, 'probe-entry.mjs');
  fs.writeFileSync(entry, entrySource(registrations));
  const result = await esbuild.build({
    absWorkingDir: project,
    entryPoints: [entry],
    outdir,
    bundle: true,
    format: 'esm',
    platform: 'browser',
    target: 'es2022',
    sourcemap: true,
    splitting: true,
    metafile: true,
    treeShaking: false,
    minify: false,
    keepNames: true,
    logLevel: 'silent',
    plugins: [{
      name: 'dui-route-probe-facades',
      setup(build) {
        build.onResolve({ filter: /^[^./]/ }, (args) => (
          Object.prototype.hasOwnProperty.call(facades, args.path) ? { path: facades[args.path] } : undefined
        ));
      },
    }],
    define: {
      'process.env.NODE_ENV': '"production"',
      'import.meta.env.MODE': '"production"',
      'import.meta.env.PROD': 'true',
      'import.meta.env.DEV': 'false',
    },
    loader: {
      '.png': 'file', '.jpg': 'file', '.jpeg': 'file', '.gif': 'file', '.webp': 'file', '.avif': 'file', '.svg': 'file',
      '.woff': 'file', '.woff2': 'file', '.ttf': 'file', '.otf': 'file', '.mp4': 'file', '.webm': 'file',
      '.scss': 'empty', '.sass': 'empty', '.less': 'empty', '.styl': 'empty', '.wasm': 'empty',
    },
  });
  return result;
}
const first = await build([]);
const registrations = projectInputFiles(first.metafile);
await build(registrations);
console.log(JSON.stringify({ status: 'ok', routers: config.routers.length, registrations: registrations.length }));
"##;

#[cfg(test)]
mod tests {
    use super::*;
    use dui_core::source_model::Node;
    use std::path::Path;

    fn write(root: &Path, path: &str, text: &str) {
        let file = root.join(path);
        fs::create_dir_all(file.parent().expect("parent")).expect("mkdir");
        fs::write(file, text).expect(path);
    }

    fn write_router_fixture(root: &Path, esbuild_shim: bool) -> bool {
        write(root, "package.json", r#"{"private":true,"type":"module"}"#);
        write(
            root,
            "tsconfig.json",
            r#"{"compilerOptions":{"target":"ES2022","jsx":"react-jsx","module":"ESNext","moduleResolution":"Bundler"}}"#,
        );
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
const api = { lazy, createElement };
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
            "node_modules/react-router/package.json",
            r#"{"name":"react-router","type":"module","exports":{".":"./index.mjs","./dom":"./index.mjs"}}"#,
        );
        write(
            root,
            "node_modules/react-router/index.mjs",
            r#"
export function createBrowserRouter(routes) { return { routes }; }
export function createHashRouter(routes) { return { routes }; }
export function createMemoryRouter(routes) { return { routes }; }
export function Navigate() { return null; }
export function Outlet() { return null; }
export function Route() { return null; }
export function Routes() { return null; }
"#,
        );
        if esbuild_shim {
            let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .canonicalize()
                .expect("repo root");
            let main = repo.join("node_modules/esbuild/lib/main.js");
            if !main.is_file() {
                return false;
            }
            write(
                root,
                "node_modules/esbuild/package.json",
                r#"{"name":"esbuild","main":"./index.js"}"#,
            );
            write(
                root,
                "node_modules/esbuild/index.js",
                &format!(
                    "module.exports = require({});",
                    serde_json::to_string(&main.to_string_lossy()).expect("json")
                ),
            );
        }
        write(
            root,
            "src/main.tsx",
            r#"import { Route, Routes } from "react-router";
import { router } from "./router";
import { Legacy } from "./pages/Legacy";
console.log(router);
export function App() { return <Routes><Route path="/legacy" element={<Legacy />} /></Routes>; }
"#,
        );
        write(
            root,
            "src/helpers.tsx",
            r#"import type { ReactElement } from "react";
export function routeElement(element: ReactElement) { return element; }
"#,
        );
        write(
            root,
            "src/router.tsx",
            r#"import { lazy } from "react";
import { createBrowserRouter, Navigate } from "react-router";
import { routeElement } from "./helpers";
import { Shell } from "./pages/Shell";
import { Home } from "./pages/Home";
import { Orders } from "./pages/index";
import { Guarded } from "./pages/Guarded";
import { SessionGate } from "./pages/SessionGate";
import { LazyChild } from "./pages/LazyChild";
const LazyReports = lazy(() => import("./pages/Reports"));
export const router = createBrowserRouter([
  { path: "/", element: <Shell />, children: [
    { index: true, element: <Home /> },
    { path: "orders", element: routeElement(<Orders />) },
    { path: "guarded", element: <SessionGate><Guarded /></SessionGate> },
    { path: "lazy", lazy: async () => ({ Component: (await import("./pages/LazyPanel")).LazyPanel }), children: [
      { path: "panel", element: <LazyChild /> },
    ] },
    { path: "react-lazy", element: <LazyReports /> },
    { path: "old-orders", element: <Navigate to="/orders" replace /> },
  ] },
]);
"#,
        );
        write(
            root,
            "src/pages/index.tsx",
            "export { Orders } from \"./Orders\";\n",
        );
        write(
            root,
            "src/pages/Legacy.tsx",
            "export function Legacy() { return <section />; }\n",
        );
        write(
            root,
            "src/pages/Shell.tsx",
            "export function Shell() { return <main />; }\n",
        );
        write(
            root,
            "src/pages/Home.tsx",
            "export function Home() { return <section />; }\n",
        );
        write(
            root,
            "src/pages/Orders.tsx",
            "export function Orders() { return <section />; }\n",
        );
        write(
            root,
            "src/pages/Guarded.tsx",
            "export function Guarded() { return <section />; }\n",
        );
        write(
            root,
            "src/pages/SessionGate.tsx",
            "export function SessionGate({ children }: { children?: unknown }) { return <div>{children}</div>; }\n",
        );
        write(
            root,
            "src/pages/LazyChild.tsx",
            "export function LazyChild() { return <section />; }\n",
        );
        write(
            root,
            "src/pages/LazyPanel.tsx",
            "export function LazyPanel() { return <section />; }\n",
        );
        write(
            root,
            "src/pages/Reports.tsx",
            "export default function Reports() { return <section />; }\n",
        );
        true
    }

    fn chain(model: &sm::SourceModel, component: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut node = &model.component(component).expect("component").root;
        loop {
            let Node::Instance(instance) = node else {
                break;
            };
            out.push(instance.component.clone());
            if let [child] = instance.children.as_slice() {
                node = child;
            } else {
                break;
            }
        }
        out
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
            eprintln!(
                "skipping executed route test: repository esbuild dependency is not installed"
            );
            return;
        }
        let mut model = dui_lang_typescript::extract(dir.path(), Path::new("src/main.tsx"))
            .expect("static extraction");
        let report = apply(dir.path(), dir.path(), &mut model);
        assert!(report.executed, "execution failed: {:?}", report.reason);
        assert_eq!(
            report.unresolved, 0,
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
        assert_eq!(
            chain(&model, &screen("/orders").component),
            vec!["src/pages/Shell.tsx#Shell", "src/pages/Orders.tsx#Orders"]
        );
        assert_eq!(
            chain(&model, &screen("/guarded").component),
            vec![
                "src/pages/Shell.tsx#Shell",
                "src/pages/SessionGate.tsx#SessionGate",
                "src/pages/Guarded.tsx#Guarded"
            ]
        );
        assert!(
            chain(&model, &screen("/lazy").component)
                .contains(&"src/pages/LazyPanel.tsx#LazyPanel".to_owned())
        );
        assert!(
            chain(&model, &screen("/lazy/panel").component)
                .contains(&"src/pages/LazyChild.tsx#LazyChild".to_owned())
        );
        assert!(
            chain(&model, &screen("/react-lazy").component)
                .contains(&"src/pages/Reports.tsx#Reports".to_owned())
        );
        assert_eq!(screen("/legacy").component, "src/pages/Legacy.tsx#Legacy");
        assert!(
            model
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "redirect-route"
                    && diagnostic.message == "/old-orders redirects to /orders")
        );
    }

    #[test]
    fn execution_failure_preserves_static_route_fallback() {
        let dir = tempfile::tempdir().expect("fixture");
        assert!(write_router_fixture(dir.path(), false));
        let mut model = dui_lang_typescript::extract(dir.path(), Path::new("src/main.tsx"))
            .expect("static extraction");
        let before = model.screens.clone();
        let report = apply(dir.path(), dir.path(), &mut model);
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
