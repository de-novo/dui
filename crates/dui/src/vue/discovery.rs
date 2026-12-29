//! Derive routes without importing the application. Only literal navigation
//! and page metadata provide evidence. A navigation target is not a redirect.
use super::routes::{self, Route};
use regex::Regex;
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    fs,
    path::{Component, Path, PathBuf},
    sync::LazyLock,
};

pub(super) fn resolve(root: &Path, name: &str) -> PathBuf {
    let mut out = PathBuf::new();
    for part in root.join(name).components() {
        match part {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            _ => out.push(part),
        }
    }
    out
}

fn convention(app: &Path) -> Vec<Route> {
    let mut dirs = vec![app.join("src/pages")];
    let mut pages = Vec::new();
    while let Some(dir) = dirs.pop() {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for item in entries.flatten() {
            let file = item.file_name();
            let name = file.to_string_lossy();
            if name.starts_with('.')
                || matches!(
                    name.as_ref(),
                    "node_modules"
                        | "dist"
                        | "build"
                        | "target"
                        | "coverage"
                        | "__tests__"
                        | "__fixtures__"
                )
            {
                continue;
            }
            let path = item.path();
            if item.file_type().is_ok_and(|kind| kind.is_dir()) {
                dirs.push(path);
            } else if name.ends_with(".vue")
                && let Ok(rel) = path.strip_prefix(app)
            {
                pages.push(
                    rel.to_string_lossy()
                        .replace(std::path::MAIN_SEPARATOR, "/"),
                );
            }
        }
    }
    pages.sort_by_cached_key(|s| s.encode_utf16().collect::<Vec<_>>());
    pages
        .into_iter()
        .map(|file| {
            let inner = file
                .trim_start_matches("src/pages/")
                .strip_suffix(".vue")
                .unwrap_or_default();
            let page = if inner == "index" {
                ""
            } else {
                inner.strip_suffix("/index").unwrap_or(inner)
            };
            let path = format!("/{page}");
            let name = if page != inner && path != "/" {
                format!("{path}/")
            } else {
                path.clone()
            };
            Route {
                name,
                path,
                file: Some(file),
            }
        })
        .collect()
}

static ROUTE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s)<route(?:\s+[^>]*)?>(.*?)</route>").expect("route block"));
static TEMPLATE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?s)<template(?:\s+[^>]*)?>(.*?)</template>").expect("template block")
});
static COMMENT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s)<!--.*?-->").expect("template comment"));
static META: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^\s*meta\s*:\s*\n").expect("metadata"));
static AUTH: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^\s*auth\s*:\s*true\s*$").expect("auth"));
static NAVIGATION: LazyLock<[Regex; 2]> = LazyLock::new(|| {
    [
        Regex::new(r#"router\.(?:replace|push)\(\s*(?:'(/[^'"]*)'|"(/[^'"]*)")\s*\)"#)
            .expect("literal navigation"),
        Regex::new(
            r#"router\.(?:replace|push)\(\s*\{\s*name\s*:\s*(?:'(/[^'"]*)'|"(/[^'"]*)")\s*\}\s*\)"#,
        )
        .expect("named navigation"),
    ]
});

fn facts(source: &str) -> (bool, bool, Option<&str>) {
    let route = ROUTE
        .captures(source)
        .and_then(|m| m.get(1))
        .map_or("", |m| m.as_str());
    let auth = META.find(route).is_some_and(|m| {
        let body = &route[m.end()..];
        let end = body
            .match_indices('\n')
            .find(|(i, _)| body[i + 1..].starts_with(|c: char| !c.is_whitespace()))
            .map_or(body.len(), |(i, _)| i);
        AUTH.is_match(&body[..end])
    });
    let template = TEMPLATE
        .captures(source)
        .and_then(|m| m.get(1))
        .map_or("", |m| m.as_str());
    let compact = COMMENT
        .replace_all(template, "")
        .split_whitespace()
        .collect::<String>()
        .to_lowercase();
    let tag = compact.strip_suffix("</router-view>").unwrap_or(&compact);
    let layout = matches!(
        tag,
        "<router-view>" | "<routerview>" | "<router-view/>" | "<routerview/>"
    );
    let target = NAVIGATION.iter().find_map(|re| {
        re.captures(source)
            .and_then(|m| m.get(1).or_else(|| m.get(2)))
            .map(|m| m.as_str())
    });
    (auth, layout, target)
}

fn fallback(value: &Value, default: Value) -> Value {
    if value.is_null() {
        default
    } else {
        value.clone()
    }
}
fn truthy(value: &Value) -> bool {
    !value.is_null() && value != false && value != "" && value.as_f64() != Some(0.)
}
fn overlay(target: &mut Value, source: &Value) {
    if let (Some(dest), Some(src)) = (target.as_object_mut(), source.as_object()) {
        dest.extend(src.clone());
    }
}

const READY: &str = "main *, [role=main] *, h1, nav a[href], form input, canvas, article, table";
fn screen(profile: &Value, path: &str, auth: &BTreeSet<&str>) -> Value {
    let options = &profile["routeOptions"][path];
    let mut row = json!({});
    overlay(&mut row, options);
    row["path"] = json!(path);
    row["cookies"] = fallback(
        &options["cookies"],
        fallback(&profile["cookies"], json!({})),
    );
    row["readySelector"] = fallback(
        &options["readySelector"],
        fallback(&profile["readySelector"], json!(READY)),
    );
    row["hasScreenAssertion"] =
        json!(truthy(&options["readySelector"]) || truthy(&profile["readySelector"]));
    if auth.contains(path) {
        row["requiresAuthentication"] = json!(true);
    }
    row
}

pub(super) fn discover(root: &Path) -> Result<Value, String> {
    let config = root.join("dui.json");
    let profile: Value = if config.exists() {
        serde_json::from_slice(&fs::read(config).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?
    } else {
        json!({})
    };
    if !profile.is_object() {
        return Err("dui.json must be an object".into());
    }
    let app = resolve(root, super::configured_root(&profile)?);
    let Ok(rel) = app.strip_prefix(root) else {
        return Err("appRoot must point to a package.json inside the project".into());
    };
    if !app.join("package.json").exists() {
        return Err("appRoot must point to a package.json inside the project".into());
    }
    let (_, mut routes) = routes::generated(&app).map_err(|e| e.to_string())?;
    if routes.is_empty() {
        routes = convention(&app);
    }
    let (by_path, unknown) = routes::screens(&routes);
    let mut missing = unknown.into_iter().map(str::to_owned).collect::<Vec<_>>();
    let mut paths: Vec<String> = routes::ordered(&routes, &by_path)
        .into_iter()
        .map(|r| r.path.clone())
        .filter(|p| p != "/")
        .collect();
    // The same order on every machine. A language has its own.
    paths.sort_by_cached_key(|s| s.encode_utf16().collect::<Vec<_>>());
    if by_path.contains_key("/") {
        paths.insert(0, "/".into());
    }
    let entry = paths
        .first()
        .map(String::as_str)
        .or_else(|| profile["path"].as_str())
        .unwrap_or("/");
    if !entry.starts_with('/')
        || (paths.is_empty() && !profile["path"].is_null() && !profile["path"].is_string())
    {
        return Err("entry path must be a same-origin absolute path".into());
    }
    let mut model = Vec::new();
    let mut layouts = json!({});
    let mut navigation = json!({});
    let mut sources = json!({});
    let mut auth = BTreeSet::new();
    for path in &paths {
        let route = by_path[path.as_str()];
        let Some(file) = route.file.as_deref().filter(|f| app.join(f).exists()) else {
            missing.push(format!(
                "{path} (missing {})",
                route.file.as_deref().unwrap_or("page file")
            ));
            sources[path] = json!({"kind":"router"});
            continue;
        };
        sources[path] = json!(file);
        let bytes = fs::read(app.join(file)).map_err(|e| e.to_string())?;
        let text = String::from_utf8_lossy(&bytes);
        let (guarded, layout, target) = facts(&text);
        let mut row = json!({"name":route.name,"path":path,"file":file});
        if guarded {
            row["requiresAuthentication"] = json!(true);
            auth.insert(path.as_str());
        }
        if layout {
            row["layout"] = json!(true);
            layouts[path] = json!({"source":file});
        }
        if let Some(to) = target {
            row["navigationTarget"] = json!(to);
            navigation[path] = json!({"to":to,"source":file});
        }
        model.push(row);
    }
    let screens = paths
        .iter()
        .map(String::as_str)
        .filter(|&p| layouts.get(p).is_none())
        .collect::<Vec<_>>();
    let capture = screens.first().copied().unwrap_or(entry);
    let mut seen = BTreeSet::from([capture]);
    let mut scenarios = Vec::new();
    for path in screens {
        if seen.insert(path) {
            scenarios.push(screen(&profile, path, &auth));
        }
    }
    for extra in profile["scenarios"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|s| s.is_object())
    {
        let path = extra["path"].as_str().unwrap_or(capture);
        if !path.starts_with('/') {
            continue;
        }
        let custom = extra["name"].is_string()
            || [
                "mockResponses",
                "cookies",
                "requiredRequests",
                "responseChecks",
                "expectedApiErrors",
                "apiMode",
            ]
            .iter()
            .any(|key| extra.get(*key).is_some());
        if !seen.insert(path) && !custom {
            continue;
        }
        let mut row = screen(&profile, path, &auth);
        let assertion = truthy(&extra["readySelector"]) || row["hasScreenAssertion"] == true;
        overlay(&mut row, extra);
        row["path"] = json!(path);
        row["hasScreenAssertion"] = json!(assertion);
        scenarios.push(row);
        if sources.get(path).is_none() {
            sources[path] = json!("dui.json");
        }
    }
    missing.sort_by_cached_key(|s| s.encode_utf16().collect::<Vec<_>>());
    missing.dedup();
    let mut discovery = json!({"sources":sources,"unresolved":missing,"parseFailures":[],"mode":if paths.is_empty(){"links"}else{"router"},"router":"vue-router"});
    if !model.is_empty() {
        discovery["routeModel"] = json!(model);
    }
    if layouts != json!({}) {
        discovery["layouts"] = layouts;
    }
    if navigation != json!({}) {
        discovery["navigationTargets"] = navigation;
    }
    let mut result = profile.clone();
    result["appRoot"] = if rel.as_os_str().is_empty() {
        json!(".")
    } else {
        json!(rel)
    };
    result["widths"] = fallback(&profile["widths"], json!([375, 1280]));
    let ts = if app.join("tsconfig.app.json").exists() {
        "tsconfig.app.json"
    } else {
        "tsconfig.json"
    };
    result["tsconfig"] = fallback(&profile["tsconfig"], json!(rel.join(ts)));
    overlay(&mut result, &screen(&profile, capture, &auth));
    result["scenarios"] = json!(scenarios);
    result["screenDiscovery"] = discovery;
    if profile["routeSelector"] == false {
        if let Some(config) = result.as_object_mut() {
            config.remove("routeSelector");
        }
    } else {
        let mut defaults = json!({"cookies":fallback(&profile["cookies"],json!({})),"readySelector":fallback(&profile["readySelector"],json!(READY)),"hasScreenAssertion":truthy(&profile["readySelector"])});
        if let Some(mock) = profile.get("mockResponses") {
            defaults["mockResponses"] = mock.clone();
        }
        result["linkDefaults"] = defaults;
        result["routeSelector"] = json!(
            profile["routeSelector"]
                .as_str()
                .unwrap_or("main a[href], nav a[href], aside a[href], header a[href]")
        );
    }
    if profile["discoverOverlays"] != false {
        result["discoverOverlays"] = json!(true);
    }
    for key in ["mockPreload", "storageState", "localesDir"] {
        if truthy(&result[key]) {
            let path = result[key]
                .as_str()
                .ok_or_else(|| format!("{key} must be a string"))?;
            result[key] = json!(resolve(root, path));
        }
    }
    if truthy(&result["rulePacks"]) {
        let packs = result["rulePacks"]
            .as_array_mut()
            .ok_or("rulePacks must be an array")?;
        for path in packs {
            let file = path.as_str().ok_or("rulePacks entries must be strings")?;
            *path = json!(resolve(root, file));
        }
    }
    Ok(result)
}
