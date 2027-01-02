//! Discover navigable routes of a Vite project without importing application modules.
//! The project's own parser supplies syntax through `adapters/vite/discover.mts`. This module
//! selects the files, reads the route declarations and assembles the capture manifest.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Component, Path, PathBuf},
    process::Command,
};

mod declarations;
mod manifest;
mod registry;
mod syntax;
mod url_path;

pub use syntax::Parsed;

#[derive(Clone)]
struct Route {
    pattern: String,
    source: String,
}

struct Redirect {
    to: String,
    source: String,
}

/// Everything the sources declare, before parameters select concrete screens.
#[derive(Default)]
struct Found {
    routes: Vec<Route>,
    /// Concrete URLs from template literals over a literal table, in first-seen order.
    candidates: Vec<(String, String)>,
    unresolved: BTreeSet<String>,
    /// Route objects that group children without rendering a screen of their own.
    layouts: BTreeMap<String, String>,
    /// Routes whose element is a static `<Navigate to>`. Neither is captured as a screen.
    redirects: BTreeMap<String, Redirect>,
    parse_failures: Vec<String>,
}

#[derive(Deserialize)]
struct RouteRule {
    package: String,
    symbol: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Reply {
    /// Missing if the project's Vite has no parser.
    files: Option<Vec<Parsed>>,
    dev_server: Option<DevServer>,
}

/// Dev-server behaviour that a production build served by dui's static host does not have.
/// Reported so a blank capture can name it.
#[derive(Deserialize)]
struct DevServer {
    plugins: Vec<String>,
    proxy: Vec<String>,
}

/// A source for the parser.
#[derive(Serialize)]
pub struct Source {
    /// The path from the app.
    pub file: String,
    pub path: PathBuf,
    /// Whether the nodes matter. Otherwise the file is only parsed for its errors.
    pub nodes: bool,
}

/// Parses the sources of an app.
type Parse<'a> = dyn Fn(&Path, &[Source]) -> Result<Vec<Parsed>, String> + 'a;

/// How to read the syntax of a project.
pub struct Toolchain<'a> {
    /// The directory of the emitted `discover.mjs`, which also receives its request and reply.
    pub binding: &'a Path,
    /// The manifest from which the app resolves its Vite.
    pub vite: &'a dyn Fn(&Path) -> Result<PathBuf, String>,
    /// Parses the sources of an app whose Vite has no parser.
    pub typescript: &'a Parse<'a>,
}

const EXCLUDED: [&str; 9] = [
    "node_modules",
    ".git",
    ".dui",
    "dist",
    "build",
    "target",
    "coverage",
    "__tests__",
    "__fixtures__",
];

pub fn discover(root: &Path, tools: &Toolchain) -> Result<Value, String> {
    let profile = read_profile(root)?;
    let app = match &profile["appRoot"] {
        Value::Null => root.to_path_buf(),
        Value::String(path) => resolve(root, path),
        Value::Bool(_) | Value::Number(_) | Value::Array(_) | Value::Object(_) => {
            return Err("appRoot must be a string".into());
        }
    };
    if !app.starts_with(root) || !app.join("package.json").exists() {
        return Err("appRoot must point to a package.json inside the project".into());
    }
    let rules = route_rules(root, &profile)?;
    let mut files = Vec::new();
    collect_files(&app, "", &mut files)?;
    files.sort_by(|a, b| utf16(a, b));

    let mut found = Found::default();
    let registered = registry::read(root, &app, &files, &mut found.routes)?;
    let mut sources = Vec::new();
    for file in &files {
        if is_test(file) {
            continue;
        }
        let path = app.join(file);
        let text = read_text(&path)?;
        let imports_router = rules.iter().any(|rule| text.contains(&rule.package));
        if !imports_router && !text.contains("${") {
            continue;
        }
        // Without a router only a template that starts with `/` matters. A file that has none
        // is parsed for its errors alone.
        let nodes = imports_router || text.contains("`/") || text.contains("`\\");
        sources.push(Source {
            file: file.clone(),
            path,
            nodes,
        });
    }
    let reply = parse(&app, &sources, tools)?;
    let parsed = match reply.files {
        Some(files) => files,
        None => (tools.typescript)(&app, &sources)?,
    };
    if parsed.len() != sources.len() {
        return Err("the Vite parser did not answer for every source".into());
    }
    for (source, parsed) in sources.iter().zip(parsed) {
        let file = relative(root, &app.join(&source.file));
        if parsed.invalid {
            found.parse_failures.push(file);
            continue;
        }
        let tree = syntax::Tree::new(parsed);
        declarations::read(&tree, &file, &rules, registered, &profile, &mut found)?;
    }
    manifest::assemble(root, &app, profile, found, reply.dev_server)
}

fn read_profile(root: &Path) -> Result<Value, String> {
    let path = root.join("dui.json");
    let profile = if path.exists() {
        read_json(&path)?
    } else {
        json!({})
    };
    if profile.is_object() {
        Ok(profile)
    } else {
        Err("dui.json must be an object".into())
    }
}

fn route_rules(root: &Path, profile: &Value) -> Result<Vec<RouteRule>, String> {
    let builtin = include_str!("../../../../rules/web.json");
    let mut packs = vec![serde_json::from_str(builtin).map_err(|e| e.to_string())?];
    match &profile["rulePacks"] {
        Value::Null => {}
        Value::Array(paths) => {
            for path in paths {
                let path = path.as_str().ok_or("rulePacks must list paths")?;
                packs.push(read_json(&resolve(root, path))?);
            }
        }
        Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Object(_) => {
            return Err("rulePacks must list paths".into());
        }
    }
    packs
        .iter()
        .flat_map(|pack| pack["rules"].as_array().into_iter().flatten())
        .filter(|rule| rule["kind"] == "route")
        .map(|rule| RouteRule::deserialize(rule).map_err(|e| format!("invalid route rule: {e}")))
        .collect()
}

/// TypeScript sources below `dir`, relative to the app. Linked directories are not followed.
fn collect_files(dir: &Path, prefix: &str, out: &mut Vec<String>) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("{}: {e}", dir.display()))?;
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if name.starts_with('.') || EXCLUDED.contains(&name.as_str()) {
            continue;
        }
        let path = format!("{prefix}{name}");
        let kind = entry.file_type().map_err(|e| format!("{path}: {e}"))?;
        if kind.is_dir() {
            let prefix = format!("{path}{}", std::path::MAIN_SEPARATOR);
            collect_files(&entry.path(), &prefix, out)?;
        } else if [".ts", ".tsx", ".mts"]
            .iter()
            .any(|end| name.ends_with(end))
            && entry.path().is_file()
        {
            out.push(path);
        }
    }
    Ok(())
}

/// `name.test.ts`, `name.spec.tsx`, `name.stories.ts`.
fn is_test(file: &str) -> bool {
    let mut parts = file.rsplit('.');
    parts.next();
    let kind = parts.next();
    parts.next().is_some() && matches!(kind, Some("test" | "spec" | "stories"))
}

fn parse(app: &Path, sources: &[Source], tools: &Toolchain) -> Result<Reply, String> {
    let binding = tools.binding;
    let request = binding.join("routes-request.json");
    // A Vite config may print to standard output, so the reply has its own file.
    let reply = binding.join("routes-reply.json");
    let body = json!({"app": app, "vite": (tools.vite)(app)?, "sources": sources});
    fs::write(&request, body.to_string()).map_err(|e| e.to_string())?;
    dui_render_browserless::node::check(Path::new("node"))?;
    let output = Command::new("node")
        .arg(binding.join("discover.mjs"))
        .args([&request, &reply])
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }
    let reply = fs::read(&reply).map_err(|e| e.to_string())?;
    serde_json::from_slice(&reply).map_err(|e| e.to_string())
}

fn read_text(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn read_json(path: &Path) -> Result<Value, String> {
    serde_json::from_str(&read_text(path)?).map_err(|e| format!("{}: {e}", path.display()))
}

/// Join and normalize without touching the file system.
fn resolve(root: &Path, path: &str) -> PathBuf {
    let mut out = PathBuf::new();
    for part in root.join(path).components() {
        match part {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            Component::Prefix(_) | Component::RootDir | Component::Normal(_) => out.push(part),
        }
    }
    out
}

fn relative(root: &Path, path: &Path) -> String {
    let path = path.strip_prefix(root).unwrap_or(path);
    path.to_string_lossy().into_owned()
}

/// JavaScript's default string order.
fn utf16(a: &str, b: &str) -> std::cmp::Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

#[cfg(test)]
mod tests;
