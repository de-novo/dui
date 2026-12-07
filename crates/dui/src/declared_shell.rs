//! Declared client HTML shell and routing-mode discovery from project build configuration
//! or build-tool output manifests. Never walks output trees to guess a shell.

use serde_json::{Map, Value, json};
use std::{
    collections::{BTreeSet, VecDeque},
    fs,
    path::{Component, Path, PathBuf},
};

#[derive(Clone, Debug)]
pub(crate) struct ResolvedDeclaredShell {
    pub(crate) artifact_root: PathBuf,
    pub(crate) html: PathBuf,
    pub(crate) report: Value,
}

#[derive(Clone, Debug)]
struct DeclaredCandidate {
    source: String,
    project_name: String,
    locale: Option<String>,
    artifact_root: PathBuf,
    html: PathBuf,
    is_default_project: bool,
    is_root_project: bool,
    is_default_locale: bool,
}

fn normalize_lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push(component.as_os_str());
                }
            }
            Component::Prefix(_) | Component::RootDir | Component::Normal(_) => {
                out.push(component.as_os_str());
            }
        }
    }
    out
}

fn path_inside(candidate: &Path, root: &Path) -> bool {
    let lex_candidate = normalize_lexical(candidate);
    let lex_root = normalize_lexical(root);
    if lex_candidate == lex_root || lex_candidate.starts_with(&lex_root) {
        return true;
    }
    if let (Ok(canon_candidate), Ok(canon_root)) =
        (fs::canonicalize(candidate), fs::canonicalize(root))
    {
        return canon_candidate == canon_root || canon_candidate.starts_with(&canon_root);
    }
    false
}

fn safe_relative_join(base: &Path, relative: &str) -> Option<PathBuf> {
    let trimmed = relative.trim();
    if trimmed.is_empty() {
        return None;
    }
    let rel = Path::new(trimmed.trim_start_matches('/'));
    if rel.is_absolute()
        || rel
            .components()
            .any(|component| matches!(component, Component::ParentDir | Component::Prefix(_)))
    {
        return None;
    }
    Some(normalize_lexical(&base.join(rel)))
}

fn relative_display(path: &Path, project: &Path) -> String {
    let lex_path = normalize_lexical(path);
    let lex_project = normalize_lexical(project);
    lex_path
        .strip_prefix(&lex_project)
        .unwrap_or(&lex_path)
        .to_string_lossy()
        .replace('\\', "/")
}

fn merge_json_objects(base: &mut Map<String, Value>, overlay: &Map<String, Value>) {
    for (key, value) in overlay {
        match (
            base.get_mut(key).and_then(Value::as_object_mut),
            value.as_object(),
        ) {
            (Some(existing), Some(nested)) => merge_json_objects(existing, nested),
            _ => {
                base.insert(key.clone(), value.clone());
            }
        }
    }
}

fn effective_build_options(build: &Map<String, Value>) -> Map<String, Value> {
    let mut options = build
        .get("options")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let default_config = build
        .get("defaultConfiguration")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let configurations = build.get("configurations").and_then(Value::as_object);
    if let Some(configurations) = configurations {
        for name in default_config
            .split(',')
            .map(str::trim)
            .filter(|part| !part.is_empty())
        {
            if let Some(overlay) = configurations.get(name).and_then(Value::as_object) {
                merge_json_objects(&mut options, overlay);
            }
        }
    }
    options
}

fn find_package_dir(project: &Path, package_name: &str) -> Option<PathBuf> {
    let mut current = Some(project);
    while let Some(dir) = current {
        let candidate = dir.join("node_modules").join(package_name);
        if candidate.join("package.json").is_file() {
            return Some(candidate);
        }
        current = dir.parent();
    }
    None
}

fn read_builder_schema(project: &Path, builder_spec: &str) -> Option<Value> {
    let (package_name, builder_name) = builder_spec.split_once(':')?;
    if package_name.is_empty() || builder_name.is_empty() {
        return None;
    }
    let package_dir = find_package_dir(project, package_name)?;
    let pkg: Value =
        serde_json::from_slice(&fs::read(package_dir.join("package.json")).ok()?).ok()?;
    let manifest_rel = pkg
        .get("builders")
        .or_else(|| pkg.get("executors"))
        .and_then(Value::as_str)?;
    let manifest_path = safe_relative_join(&package_dir, manifest_rel)?;
    let manifest: Value = serde_json::from_slice(&fs::read(&manifest_path).ok()?).ok()?;
    let manifest_dir = manifest_path.parent()?;
    let schema_rel = manifest
        .get("builders")
        .or_else(|| manifest.get("executors"))
        .and_then(|entries| entries.get(builder_name))
        .and_then(|entry| entry.get("schema"))
        .and_then(Value::as_str)?;
    let schema_path = safe_relative_join(manifest_dir, schema_rel)?;
    serde_json::from_slice(&fs::read(schema_path).ok()?).ok()
}

fn schema_client_output_subdir(schema: &Value) -> Option<String> {
    let output_path = schema.get("properties")?.get("outputPath")?;
    let extract = |properties: &Map<String, Value>| -> Option<String> {
        for key in ["browser", "client"] {
            if let Some(default) = properties
                .get(key)
                .and_then(|prop| prop.get("default"))
                .and_then(Value::as_str)
                .filter(|value| !value.is_empty())
            {
                return Some(default.to_owned());
            }
        }
        None
    };
    if let Some(properties) = output_path.get("properties").and_then(Value::as_object)
        && let Some(found) = extract(properties)
    {
        return Some(found);
    }
    for branch_key in ["oneOf", "anyOf"] {
        if let Some(branches) = output_path.get(branch_key).and_then(Value::as_array) {
            for branch in branches {
                if let Some(properties) = branch.get("properties").and_then(Value::as_object)
                    && let Some(found) = extract(properties)
                {
                    return Some(found);
                }
            }
        }
    }
    None
}

fn schema_index_output_default(schema: &Value) -> Option<String> {
    let index = schema.get("properties")?.get("index")?;
    let extract = |properties: &Map<String, Value>| -> Option<String> {
        properties
            .get("output")
            .and_then(|prop| prop.get("default"))
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
    };
    if let Some(properties) = index.get("properties").and_then(Value::as_object)
        && let Some(found) = extract(properties)
    {
        return Some(found);
    }
    for branch_key in ["oneOf", "anyOf"] {
        if let Some(branches) = index.get(branch_key).and_then(Value::as_array) {
            for branch in branches {
                if let Some(properties) = branch.get("properties").and_then(Value::as_object)
                    && let Some(found) = extract(properties)
                {
                    return Some(found);
                }
            }
        }
    }
    None
}

enum IndexDeclaration {
    Disabled,
    OutputFile(String),
}

fn resolve_index_declaration(
    options: &Map<String, Value>,
    schema: Option<&Value>,
) -> IndexDeclaration {
    match options.get("index") {
        Some(Value::Bool(false)) => IndexDeclaration::Disabled,
        Some(Value::String(input)) => {
            let filename = Path::new(input)
                .file_name()
                .and_then(|name| name.to_str())
                .filter(|name| !name.is_empty())
                .unwrap_or("index.html");
            IndexDeclaration::OutputFile(filename.to_owned())
        }
        Some(Value::Object(obj)) => {
            if let Some(output) = obj
                .get("output")
                .and_then(Value::as_str)
                .filter(|value| !value.is_empty())
            {
                return IndexDeclaration::OutputFile(output.to_owned());
            }
            if let Some(input) = obj.get("input").and_then(Value::as_str)
                && let Some(filename) = Path::new(input)
                    .file_name()
                    .and_then(|name| name.to_str())
                    .filter(|name| !name.is_empty())
            {
                return IndexDeclaration::OutputFile(filename.to_owned());
            }
            let fallback = schema
                .and_then(schema_index_output_default)
                .unwrap_or_else(|| "index.html".to_owned());
            IndexDeclaration::OutputFile(fallback)
        }
        None | Some(Value::Null | Value::Bool(true) | Value::Number(_) | Value::Array(_)) => {
            let fallback = schema
                .and_then(schema_index_output_default)
                .unwrap_or_else(|| "index.html".to_owned());
            IndexDeclaration::OutputFile(fallback)
        }
    }
}

fn resolve_client_output_dir(
    project: &Path,
    options: &Map<String, Value>,
    schema: Option<&Value>,
) -> Option<PathBuf> {
    let raw = options.get("outputPath")?;
    match raw {
        Value::String(base) => {
            let base_dir = safe_relative_join(project, base)?;
            if let Some(subdir) = schema.and_then(schema_client_output_subdir) {
                safe_relative_join(&base_dir, &subdir)
            } else {
                Some(base_dir)
            }
        }
        Value::Object(obj) => {
            let base = obj.get("base").and_then(Value::as_str)?;
            let base_dir = safe_relative_join(project, base)?;
            let explicit_subdir = obj
                .get("browser")
                .or_else(|| obj.get("client"))
                .and_then(Value::as_str);
            match explicit_subdir {
                Some("") => Some(base_dir),
                Some(subdir) => safe_relative_join(&base_dir, subdir),
                None => {
                    if let Some(subdir) = schema.and_then(schema_client_output_subdir) {
                        safe_relative_join(&base_dir, &subdir)
                    } else {
                        Some(base_dir)
                    }
                }
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::Array(_) => None,
    }
}

fn declared_locales(
    project_entry: &Map<String, Value>,
    options: &Map<String, Value>,
) -> (Option<String>, Vec<String>) {
    let i18n = project_entry.get("i18n").and_then(Value::as_object);
    let source_locale = i18n.and_then(|i18n| match i18n.get("sourceLocale") {
        Some(Value::String(code)) if !code.trim().is_empty() => Some(code.trim().to_owned()),
        Some(Value::Object(obj)) => obj
            .get("code")
            .and_then(Value::as_str)
            .filter(|code| !code.trim().is_empty())
            .map(|code| code.trim().to_owned()),
        None
        | Some(
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_),
        ) => None,
    });
    let locales = match options.get("localize") {
        Some(Value::Array(entries)) => entries
            .iter()
            .filter_map(Value::as_str)
            .map(str::trim)
            .filter(|code| !code.is_empty())
            .map(str::to_owned)
            .collect::<Vec<_>>(),
        Some(Value::Bool(true)) => {
            let mut set = BTreeSet::new();
            if let Some(source) = &source_locale {
                set.insert(source.clone());
            }
            if let Some(map) = i18n
                .and_then(|i18n| i18n.get("locales"))
                .and_then(Value::as_object)
            {
                for code in map.keys() {
                    if !code.trim().is_empty() {
                        set.insert(code.trim().to_owned());
                    }
                }
            }
            set.into_iter().collect()
        }
        None
        | Some(
            Value::Null
            | Value::Bool(false)
            | Value::Number(_)
            | Value::String(_)
            | Value::Object(_),
        ) => Vec::new(),
    };
    (source_locale, locales)
}

fn collect_build_target_candidates(
    project: &Path,
    config_file: &str,
    project_name: &str,
    project_entry: &Map<String, Value>,
    is_default_project: bool,
    is_root_project: bool,
    out: &mut Vec<DeclaredCandidate>,
    disabled_targets: &mut Vec<String>,
) {
    let targets = project_entry
        .get("architect")
        .or_else(|| project_entry.get("targets"))
        .and_then(Value::as_object);
    let Some(build) = targets
        .and_then(|targets| targets.get("build"))
        .and_then(Value::as_object)
    else {
        return;
    };
    let options = effective_build_options(build);
    let builder_spec = build
        .get("builder")
        .or_else(|| build.get("executor"))
        .and_then(Value::as_str);
    let schema = builder_spec.and_then(|spec| read_builder_schema(project, spec));
    let Some(client_dir) = resolve_client_output_dir(project, &options, schema.as_ref()) else {
        return;
    };
    let index_output = match resolve_index_declaration(&options, schema.as_ref()) {
        IndexDeclaration::Disabled => {
            disabled_targets.push(project_name.to_owned());
            return;
        }
        IndexDeclaration::OutputFile(file) => file,
    };
    let (source_locale, locales) = declared_locales(project_entry, &options);
    if !locales.is_empty() {
        for locale in locales {
            let Some(locale_dir) = safe_relative_join(&client_dir, &locale) else {
                continue;
            };
            let Some(html) = safe_relative_join(&locale_dir, &index_output) else {
                continue;
            };
            out.push(DeclaredCandidate {
                source: config_file.to_owned(),
                project_name: project_name.to_owned(),
                is_default_locale: source_locale.as_deref() == Some(locale.as_str()),
                locale: Some(locale),
                artifact_root: locale_dir,
                html,
                is_default_project,
                is_root_project,
            });
        }
    } else if let Some(html) = safe_relative_join(&client_dir, &index_output) {
        out.push(DeclaredCandidate {
            source: config_file.to_owned(),
            project_name: project_name.to_owned(),
            locale: None,
            artifact_root: client_dir,
            html,
            is_default_project,
            is_root_project,
            is_default_locale: false,
        });
    }
}

fn workspace_config_candidates(project: &Path) -> (Vec<DeclaredCandidate>, Vec<String>) {
    let mut candidates = Vec::new();
    let mut disabled = Vec::new();
    for config_file in ["angular.json", "workspace.json", "project.json"] {
        let path = project.join(config_file);
        let Ok(bytes) = fs::read(&path) else {
            continue;
        };
        let Ok(parsed) = serde_json::from_slice::<Value>(&bytes) else {
            continue;
        };
        let Some(root_obj) = parsed.as_object() else {
            continue;
        };
        if config_file == "project.json" {
            let name = root_obj
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("default");
            collect_build_target_candidates(
                project,
                config_file,
                name,
                root_obj,
                true,
                true,
                &mut candidates,
                &mut disabled,
            );
            if !candidates.is_empty() || !disabled.is_empty() {
                return (candidates, disabled);
            }
            continue;
        }
        let Some(projects) = root_obj.get("projects").and_then(Value::as_object) else {
            continue;
        };
        let default_project = root_obj.get("defaultProject").and_then(Value::as_str);
        let mut names: Vec<&String> = projects.keys().collect();
        names.sort();
        for name in names {
            let Some(entry) = projects.get(name).and_then(Value::as_object) else {
                continue;
            };
            if entry.get("projectType").and_then(Value::as_str) == Some("library") {
                continue;
            }
            let root_value = entry
                .get("root")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or_default();
            let is_root = root_value.is_empty() || root_value == ".";
            collect_build_target_candidates(
                project,
                config_file,
                name,
                entry,
                default_project == Some(name.as_str()),
                is_root,
                &mut candidates,
                &mut disabled,
            );
        }
        if !candidates.is_empty() || !disabled.is_empty() {
            return (candidates, disabled);
        }
    }
    (candidates, disabled)
}

fn output_manifest_candidates(root: &Path) -> Vec<DeclaredCandidate> {
    let mut candidates = Vec::new();
    for relative in [
        ".vite/manifest.json",
        "manifest.json",
        "build-manifest.json",
        "output-manifest.json",
    ] {
        let path = root.join(relative);
        let Ok(bytes) = fs::read(&path) else {
            continue;
        };
        let Ok(parsed) = serde_json::from_slice::<Value>(&bytes) else {
            continue;
        };
        let Some(obj) = parsed.as_object() else {
            continue;
        };
        let default_shell = obj
            .get("defaultShell")
            .or_else(|| obj.get("default"))
            .and_then(Value::as_str);
        let mut push_html = |label: String, file_rel: &str, is_default: bool| {
            if !file_rel.ends_with(".html") && !file_rel.ends_with(".htm") {
                return;
            }
            let Some(html) = safe_relative_join(root, file_rel) else {
                return;
            };
            let artifact_root = html
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| root.to_path_buf());
            candidates.push(DeclaredCandidate {
                source: relative.to_owned(),
                project_name: label,
                locale: None,
                artifact_root,
                html,
                is_default_project: is_default,
                is_root_project: false,
                is_default_locale: false,
            });
        };
        for key in ["html", "shell", "index"] {
            if let Some(file_rel) = obj.get(key).and_then(Value::as_str) {
                push_html(key.to_owned(), file_rel, true);
            }
        }
        if let Some(shells) = obj.get("shells") {
            match shells {
                Value::Array(items) => {
                    for item in items {
                        if let Some(file_rel) = item.as_str() {
                            push_html(
                                file_rel.to_owned(),
                                file_rel,
                                default_shell == Some(file_rel),
                            );
                        } else if let Some(entry) = item.as_object()
                            && let Some(file_rel) = entry
                                .get("html")
                                .or_else(|| entry.get("file"))
                                .and_then(Value::as_str)
                        {
                            let name = entry
                                .get("name")
                                .and_then(Value::as_str)
                                .unwrap_or(file_rel);
                            let is_default = entry.get("default").and_then(Value::as_bool)
                                == Some(true)
                                || default_shell == Some(name)
                                || default_shell == Some(file_rel);
                            push_html(name.to_owned(), file_rel, is_default);
                        }
                    }
                }
                Value::Object(entries) => {
                    let mut keys: Vec<&String> = entries.keys().collect();
                    keys.sort();
                    for key in keys {
                        if let Some(file_rel) = entries.get(key).and_then(Value::as_str) {
                            let is_default = default_shell == Some(key.as_str())
                                || default_shell == Some(file_rel);
                            push_html(key.clone(), file_rel, is_default);
                        }
                    }
                }
                Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
            }
        }
        let mut entry_keys: Vec<&String> = obj.keys().collect();
        entry_keys.sort();
        for key in entry_keys {
            let Some(entry) = obj.get(key).and_then(Value::as_object) else {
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
            if let Some(file_rel) = entry.get("file").and_then(Value::as_str) {
                let is_default =
                    default_shell == Some(key.as_str()) || default_shell == Some(file_rel);
                push_html(key.clone(), file_rel, is_default);
            }
        }
        if !candidates.is_empty() {
            return candidates;
        }
    }
    candidates
}

fn select_declared_candidate(
    project: &Path,
    mut candidates: Vec<DeclaredCandidate>,
    explicit_root: Option<&Path>,
) -> Result<ResolvedDeclaredShell, String> {
    if let Some(root) = explicit_root {
        let outside: Vec<String> = candidates
            .iter()
            .filter(|candidate| !path_inside(&candidate.html, root))
            .map(|candidate| relative_display(&candidate.html, project))
            .collect();
        candidates.retain(|candidate| path_inside(&candidate.html, root));
        if candidates.is_empty() {
            return Err(format!(
                "execution-input-missing: declared client HTML shell(s) [{}] are outside the requested artifact root {}",
                outside.join(", "),
                root.display()
            ));
        }
    }
    candidates.sort_by(|left, right| {
        right
            .is_default_project
            .cmp(&left.is_default_project)
            .then_with(|| right.is_root_project.cmp(&left.is_root_project))
            .then_with(|| right.is_default_locale.cmp(&left.is_default_locale))
            .then_with(|| left.project_name.cmp(&right.project_name))
            .then_with(|| left.locale.cmp(&right.locale))
            .then_with(|| left.html.cmp(&right.html))
    });
    let declared_count = candidates.len();
    let chosen = &candidates[0];
    let reason = if declared_count == 1 {
        "single-declared-shell".to_owned()
    } else if chosen.is_default_project && candidates.iter().any(|item| !item.is_default_project) {
        "default-project".to_owned()
    } else if chosen.is_root_project && candidates.iter().any(|item| !item.is_root_project) {
        "root-project".to_owned()
    } else if chosen.is_default_locale && candidates.iter().any(|item| !item.is_default_locale) {
        "default-locale".to_owned()
    } else {
        "deterministic-first-declared".to_owned()
    };
    let selected_html_rel = relative_display(&chosen.html, project);
    let selected_root_rel = relative_display(&chosen.artifact_root, project);
    if !chosen.html.is_file() {
        return Err(format!(
            "execution-input-missing: declared client HTML shell {selected_html_rel} was not found (declared by {} for project {:?}, selection: {reason})",
            chosen.source, chosen.project_name
        ));
    }
    let declared_json: Vec<Value> = candidates
        .iter()
        .map(|candidate| {
            json!({
                "source": candidate.source,
                "project": candidate.project_name,
                "locale": candidate.locale,
                "artifactRoot": relative_display(&candidate.artifact_root, project),
                "html": relative_display(&candidate.html, project),
                "exists": candidate.html.is_file(),
            })
        })
        .collect();
    let report = json!({
        "source": chosen.source,
        "selected": {
            "project": chosen.project_name,
            "locale": chosen.locale,
            "artifactRoot": selected_root_rel,
            "html": selected_html_rel,
        },
        "reason": reason,
        "declaredCount": declared_count,
        "declared": declared_json,
    });
    Ok(ResolvedDeclaredShell {
        artifact_root: chosen.artifact_root.clone(),
        html: chosen.html.clone(),
        report,
    })
}

/// Discover a client HTML shell declared by the project's build configuration or output manifest.
/// Returns:
/// - `Ok(Some(shell))` when a build configuration or manifest declares a client shell and it exists.
/// - `Ok(None)` when no build configuration or output manifest declares a client HTML shell.
/// - `Err(reason)` when a build configuration or manifest declares a shell (or explicitly disables
///   it), and the declared shell is missing or outside `explicit_root`.
pub(crate) fn discover_declared_shell(
    project: &Path,
    explicit_root: Option<&Path>,
) -> Result<Option<ResolvedDeclaredShell>, String> {
    let (workspace_candidates, disabled_targets) = workspace_config_candidates(project);
    if !workspace_candidates.is_empty() {
        return select_declared_candidate(project, workspace_candidates, explicit_root).map(Some);
    }
    if !disabled_targets.is_empty() {
        return Err(format!(
            "execution-input-missing: build configuration disables HTML shell generation (index: false) for project(s) {}",
            disabled_targets.join(", ")
        ));
    }
    if let Some(root) = explicit_root {
        let manifest_candidates = output_manifest_candidates(root);
        if !manifest_candidates.is_empty() {
            return select_declared_candidate(project, manifest_candidates, Some(root)).map(Some);
        }
    }
    for dir in [
        project.join("dist/client"),
        project.join("dist"),
        project.join("build/client"),
        project.join("build"),
    ] {
        if !dir.is_dir() {
            continue;
        }
        let manifest_candidates = output_manifest_candidates(&dir);
        if !manifest_candidates.is_empty() {
            return select_declared_candidate(project, manifest_candidates, explicit_root)
                .map(Some);
        }
    }
    Ok(None)
}

fn declared_client_entry(project: &Path) -> Option<PathBuf> {
    for config_file in ["angular.json", "workspace.json", "project.json"] {
        let path = project.join(config_file);
        let Ok(bytes) = fs::read(&path) else {
            continue;
        };
        let Ok(parsed) = serde_json::from_slice::<Value>(&bytes) else {
            continue;
        };
        let Some(root_obj) = parsed.as_object() else {
            continue;
        };
        let entry_from_target = |target: &Map<String, Value>| -> Option<PathBuf> {
            let options = effective_build_options(target);
            let rel = options
                .get("browser")
                .or_else(|| options.get("main"))
                .and_then(Value::as_str)?;
            safe_relative_join(project, rel).filter(|file| file.is_file())
        };
        if config_file == "project.json" {
            let target = root_obj
                .get("targets")
                .or_else(|| root_obj.get("architect"))
                .and_then(|targets| targets.get("build"))
                .and_then(Value::as_object);
            if let Some(found) = target.and_then(entry_from_target) {
                return Some(found);
            }
            continue;
        }
        let Some(projects) = root_obj.get("projects").and_then(Value::as_object) else {
            continue;
        };
        let default_project = root_obj.get("defaultProject").and_then(Value::as_str);
        let mut names: Vec<&String> = projects.keys().collect();
        names.sort();
        names.sort_by_key(|name| default_project != Some(name.as_str()));
        for name in names {
            let Some(entry) = projects.get(name).and_then(Value::as_object) else {
                continue;
            };
            if entry.get("projectType").and_then(Value::as_str) == Some("library") {
                continue;
            }
            let target = entry
                .get("architect")
                .or_else(|| entry.get("targets"))
                .and_then(|targets| targets.get("build"))
                .and_then(Value::as_object);
            if let Some(found) = target.and_then(entry_from_target) {
                return Some(found);
            }
        }
    }
    None
}

fn local_import_specifiers(source: &str) -> Vec<String> {
    let mut specs = Vec::new();
    for line in source.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with("import") && !trimmed.starts_with("export") {
            continue;
        }
        for quote in ['\'', '"'] {
            let marker = format!("from {quote}");
            if let Some(idx) = trimmed.find(&marker) {
                let rest = &trimmed[idx + marker.len()..];
                if let Some(end) = rest.find(quote) {
                    let spec = &rest[..end];
                    if spec.starts_with('.') {
                        specs.push(spec.to_owned());
                    }
                }
            }
        }
    }
    specs
}

fn resolve_local_ts_js(base_dir: &Path, project: &Path, spec: &str) -> Option<PathBuf> {
    let raw = normalize_lexical(&base_dir.join(spec));
    let candidates = [
        raw.clone(),
        PathBuf::from(format!("{}.ts", raw.display())),
        PathBuf::from(format!("{}.tsx", raw.display())),
        PathBuf::from(format!("{}.js", raw.display())),
        PathBuf::from(format!("{}.mjs", raw.display())),
        raw.join("index.ts"),
        raw.join("index.tsx"),
        raw.join("index.js"),
    ];
    candidates
        .into_iter()
        .find(|candidate| candidate.is_file() && path_inside(candidate, project))
}

fn source_configures_hash_routing(source: &str) -> bool {
    source.contains("withHashLocation(")
        || source.contains("HashLocationStrategy")
        || source.contains("createHashRouter(")
        || source.contains("createWebHashHistory(")
        || (source.contains("useHash")
            && source.split("useHash").skip(1).any(|rest| {
                rest.trim_start().starts_with(':')
                    && rest.trim_start()[1..].trim_start().starts_with("true")
            }))
}

/// Detect whether the project's declared client application entry configures hash-based routing.
pub(crate) fn declared_hash_routing(project: &Path) -> bool {
    let mut queue = VecDeque::new();
    let mut visited = BTreeSet::new();
    if let Some(entry) = declared_client_entry(project) {
        queue.push_back((entry, 0usize));
    } else {
        for fallback in ["src/main.ts", "src/app/app.config.ts"] {
            let candidate = project.join(fallback);
            if candidate.is_file() {
                queue.push_back((candidate, 0usize));
            }
        }
    }
    while let Some((file, depth)) = queue.pop_front() {
        if visited.len() >= 16 || !visited.insert(file.clone()) {
            continue;
        }
        let Ok(metadata) = fs::metadata(&file) else {
            continue;
        };
        if metadata.len() > 256 * 1024 {
            continue;
        }
        let Ok(source) = fs::read_to_string(&file) else {
            continue;
        };
        if source_configures_hash_routing(&source) {
            return true;
        }
        if depth >= 3 {
            continue;
        }
        let Some(parent) = file.parent() else {
            continue;
        };
        for spec in local_import_specifiers(&source) {
            if let Some(next) = resolve_local_ts_js(parent, project, &spec) {
                queue.push_back((next, depth + 1));
            }
        }
    }
    false
}

/// Read an explicit simple custom-element tag selector declared in a component's source file
/// (for example `@Component({ selector: 'app-tables' })`), if unambiguous.
pub(crate) fn component_declared_tag_selector(
    project: Option<&Path>,
    relative_file: &str,
) -> Option<String> {
    let project = project?;
    let path = safe_relative_join(project, relative_file)?;
    let source = fs::read_to_string(path).ok()?;
    let decorator_start = source.find("@Component")?;
    let rest = &source[decorator_start..];
    let open = rest.find('{')?;
    let body = &rest[open + 1..];
    let close = body.find('}')?;
    let block = &body[..close];
    for line in block.lines() {
        let trimmed = line.trim();
        let Some(after) = trimmed.strip_prefix("selector") else {
            continue;
        };
        let after = after.trim_start();
        let Some(after) = after.strip_prefix(':') else {
            continue;
        };
        let after = after.trim_start();
        let quote = after.chars().next()?;
        if quote != '\'' && quote != '"' {
            continue;
        }
        let value = &after[1..];
        let end = value.find(quote)?;
        let selector = value[..end].trim();
        let is_simple_tag = !selector.is_empty()
            && selector
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
            && selector.as_bytes()[0].is_ascii_lowercase();
        if is_simple_tag {
            return Some(selector.to_owned());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn localized_shells_select_declared_source_locale_and_report_all_candidates() {
        let dir = tempfile::tempdir().expect("tempdir");
        let project = dir.path();
        fs::create_dir_all(project.join("dist/app/out/en")).expect("en dir");
        fs::create_dir_all(project.join("dist/app/out/fr")).expect("fr dir");
        fs::write(
            project.join("dist/app/out/en/index.html"),
            "<!doctype html><html><body>en</body></html>",
        )
        .expect("en html");
        fs::write(
            project.join("dist/app/out/fr/index.html"),
            "<!doctype html><html><body>fr</body></html>",
        )
        .expect("fr html");
        fs::write(
            project.join("angular.json"),
            r#"{
  "version": 1,
  "projects": {
    "localized": {
      "projectType": "application",
      "root": "",
      "i18n": {
        "sourceLocale": "en",
        "locales": { "fr": "src/locale/messages.fr.xlf" }
      },
      "architect": {
        "build": {
          "options": {
            "outputPath": { "base": "dist/app", "browser": "out" },
            "index": "src/index.html",
            "localize": ["fr", "en"]
          }
        }
      }
    }
  }
}"#,
        )
        .expect("angular.json");

        let resolved = discover_declared_shell(project, Some(&project.join("dist")))
            .expect("should resolve")
            .expect("should find declared shell");
        assert_eq!(resolved.report["declaredCount"], 2);
        assert_eq!(resolved.report["reason"], "default-locale");
        assert_eq!(resolved.report["selected"]["locale"], "en");
        assert_eq!(
            resolved.report["selected"]["html"],
            "dist/app/out/en/index.html"
        );
    }

    #[test]
    fn output_manifest_declares_nested_shell_and_default_selection() {
        let dir = tempfile::tempdir().expect("tempdir");
        let project = dir.path();
        fs::create_dir_all(project.join("dist/a")).expect("a dir");
        fs::create_dir_all(project.join("dist/b")).expect("b dir");
        fs::write(
            project.join("dist/a/index.html"),
            "<!doctype html><html><body>a</body></html>",
        )
        .expect("a html");
        fs::write(
            project.join("dist/b/app.html"),
            "<!doctype html><html><body>b</body></html>",
        )
        .expect("b html");
        fs::write(
            project.join("dist/output-manifest.json"),
            r#"{
  "defaultShell": "secondary",
  "shells": {
    "primary": "a/index.html",
    "secondary": "b/app.html"
  }
}"#,
        )
        .expect("output-manifest.json");

        let resolved = discover_declared_shell(project, Some(&project.join("dist")))
            .expect("should resolve")
            .expect("should find manifest shell");
        assert_eq!(resolved.report["declaredCount"], 2);
        assert_eq!(resolved.report["selected"]["project"], "secondary");
        assert_eq!(resolved.report["selected"]["html"], "dist/b/app.html");
    }

    #[test]
    fn disabled_index_reports_explicit_missing_shell_reason() {
        let dir = tempfile::tempdir().expect("tempdir");
        let project = dir.path();
        fs::write(
            project.join("angular.json"),
            r#"{
  "version": 1,
  "projects": {
    "no-shell": {
      "projectType": "application",
      "root": "",
      "architect": {
        "build": {
          "options": {
            "outputPath": "dist/no-shell",
            "index": false
          }
        }
      }
    }
  }
}"#,
        )
        .expect("angular.json");

        let err = discover_declared_shell(project, None).expect_err("must fail explicitly");
        assert!(
            err.contains("execution-input-missing") && err.contains("index: false"),
            "unexpected error: {err}"
        );
    }
}
