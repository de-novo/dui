//! Select concrete screens from the declared routes and write them into the capture manifest.
use super::{DevServer, Found, relative, resolve, url_path, utf16};
use serde_json::{Map, Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

const DEFAULT_READY: &str = "main *, [role=main] *, h1, nav a[href], form input, canvas, article";

pub(super) fn assemble(
    root: &Path,
    app: &Path,
    profile: Value,
    mut found: Found,
    dev_server: Option<DevServer>,
) -> Result<Value, String> {
    let screens = screens(&profile, &mut found);
    let paths: Vec<&str> = screens.keys().map(String::as_str).collect();
    let entry = match (paths.first(), &profile["path"]) {
        (Some(first), _) => Some(*first),
        (None, Value::Null) => Some("/"),
        (None, path) => path.as_str(),
    };
    let entry = entry
        .filter(|entry| url_path::is_local(without_query(entry)))
        .ok_or("entry path must be a same-origin absolute path")?
        .to_owned();
    let mut sources: Map<String, Value> = screens
        .iter()
        .map(|(path, source)| (path.clone(), json!(source)))
        .collect();
    if sources.is_empty() {
        sources.insert(entry.clone(), json!({"kind": "entry"}));
    }
    let mut discovered: BTreeSet<String> = screens.keys().cloned().collect();
    discovered.insert(entry.clone());
    let mut scenarios: Vec<Value> = paths
        .iter()
        .skip(1)
        .map(|path| Value::Object(screen(&profile, path)))
        .collect();
    for extra in list(&profile["scenarios"])
        .iter()
        .filter_map(Value::as_object)
    {
        if let Some((path, scenario)) = extra_scenario(&profile, extra, &entry, &discovered) {
            sources.entry(&path).or_insert_with(|| json!("dui.json"));
            discovered.insert(path);
            scenarios.push(scenario);
        }
    }

    let mut unresolved: Vec<String> = found.unresolved.into_iter().collect();
    unresolved.sort_by(|a, b| utf16(a, b));
    let mut discovery = json!({
        "sources": sources,
        "unresolved": unresolved,
        "parseFailures": found.parse_failures,
        "mode": if paths.is_empty() { "links" } else { "router" },
    });
    // Not captured as screens, so they are not in the coverage denominator.
    if !found.layouts.is_empty() {
        let mut layouts = found.layouts;
        layouts.retain(|path, _| !discovered.contains(path));
        discovery["layouts"] = json!(layouts);
    }
    if !found.redirects.is_empty() {
        let entries = found.redirects.into_iter();
        discovery["redirects"] = entries
            .map(|(from, r)| (from, json!({"to": r.to, "source": r.source})))
            .collect();
    }
    if let Some(DevServer {
        mut plugins,
        mut proxy,
    }) = dev_server
        && !(plugins.is_empty() && proxy.is_empty())
    {
        plugins.sort_by(|a, b| utf16(a, b));
        proxy.sort_by(|a, b| utf16(a, b));
        discovery["devServer"] = json!({"configureServer": plugins, "proxy": proxy});
    }

    let mut config = profile.clone();
    let app_root = relative(root, app);
    config["appRoot"] = json!(if app_root.is_empty() { "." } else { &app_root });
    config["widths"] = or(&profile["widths"], || json!([375, 1280]));
    config["tsconfig"] = or(&profile["tsconfig"], || {
        let own = app.join("tsconfig.app.json");
        let tsconfig = if own.exists() {
            own
        } else {
            app.join("tsconfig.json")
        };
        json!(relative(root, &tsconfig))
    });
    for (key, value) in screen(&profile, &entry) {
        config[key] = value;
    }
    config["scenarios"] = json!(scenarios);
    config["screenDiscovery"] = discovery;
    links(&profile, &mut config);
    if profile["discoverOverlays"] != false {
        config["discoverOverlays"] = json!(true);
    }
    for key in ["mockPreload", "storageState", "localesDir"] {
        if let Some(path) = config[key].as_str().filter(|path| !path.is_empty()) {
            config[key] = json!(resolve(root, path));
        }
    }
    if let Some(packs) = config.get_mut("rulePacks").and_then(Value::as_array_mut) {
        for pack in packs {
            *pack = json!(resolve(root, pack.as_str().unwrap_or_default()));
        }
    }
    Ok(config)
}

/// How screens reached through links are captured.
fn links(profile: &Value, config: &mut Value) {
    let selector = &profile["routeSelector"];
    if *selector == false {
        if let Some(fields) = config.as_object_mut() {
            fields.remove("routeSelector");
        }
        return;
    }
    let mut defaults = json!({
        "cookies": or(&profile["cookies"], || json!({})),
        "readySelector": or(&profile["readySelector"], || json!(DEFAULT_READY)),
        "hasScreenAssertion": truthy(&profile["readySelector"]),
    });
    if let Some(responses) = profile.get("mockResponses") {
        defaults["mockResponses"] = responses.clone();
    }
    config["linkDefaults"] = defaults;
    config["routeSelector"] = json!(
        selector
            .as_str()
            .unwrap_or("main a[href], nav a[href], aside a[href], header a[href]")
    );
}

/// Concrete screens with their sources. Patterns that need more facts stay unresolved.
fn screens(profile: &Value, found: &mut Found) -> BTreeMap<String, String> {
    let mut screens = BTreeMap::new();
    for route in &found.routes {
        let pattern = &route.pattern;
        if !url_path::is_local(pattern) || pattern.contains(['{', '}']) {
            found.unresolved.insert(pattern.clone());
            continue;
        }
        let mut parts: Vec<&str> = pattern
            .split('/')
            .filter(|part| !part.is_empty() && !part.starts_with('_'))
            .collect();
        let splat = matches!(parts.last(), Some(&("$" | "*")));
        if splat {
            parts.pop();
        }
        let segments: Option<Vec<String>> = parts
            .into_iter()
            .map(|part| {
                let part = part.strip_suffix('_').unwrap_or(part);
                if let Some(name) = part.strip_prefix('$') {
                    url_path::parameter(profile, name)
                } else if let Some(name) = part.strip_prefix(':') {
                    url_path::parameter(profile, name.strip_suffix('?').unwrap_or(name))
                } else {
                    Some(part.to_owned())
                }
            })
            .collect();
        let Some(segments) = segments else {
            found.unresolved.insert(pattern.clone());
            continue;
        };
        let prefix = format!("/{}", segments.join("/"));
        if !splat {
            screens.insert(prefix, route.source.clone());
            continue;
        }
        let parent = format!("{}/", prefix.strip_suffix('/').unwrap_or(&prefix));
        for (url, source) in &found.candidates {
            if url_path::is_local(url) && url.starts_with(&parent) {
                let url = url.strip_suffix('/').unwrap_or(url);
                screens.insert(url_path::or_root(url).to_owned(), source.clone());
            }
        }
        // A finite table supplies examples, but an open splat may accept other values.
        found.unresolved.insert(pattern.clone());
    }
    screens
}

fn screen(profile: &Value, path: &str) -> Map<String, Value> {
    let options = &profile["routeOptions"][path];
    let mut screen = options.as_object().cloned().unwrap_or_default();
    let choose =
        |key: &str, default: Value| or(&options[key], || or(&profile[key], || default.clone()));
    let asserted = truthy(&options["readySelector"]) || truthy(&profile["readySelector"]);
    screen.insert("path".into(), json!(path));
    screen.insert("cookies".into(), choose("cookies", json!({})));
    let ready = choose("readySelector", json!(DEFAULT_READY));
    screen.insert("readySelector".into(), ready);
    screen.insert("hasScreenAssertion".into(), json!(asserted));
    screen
}

/// A scenario of the profile that adds a screen or another state of a discovered one.
fn extra_scenario(
    profile: &Value,
    extra: &Map<String, Value>,
    entry: &str,
    discovered: &BTreeSet<String>,
) -> Option<(String, Value)> {
    let path = extra.get("path").and_then(Value::as_str).unwrap_or(entry);
    if !url_path::is_local(without_query(path)) {
        return None;
    }
    let changes_state = extra.get("name").is_some_and(Value::is_string)
        || [
            "mockResponses",
            "cookies",
            "requiredRequests",
            "responseChecks",
            "expectedApiErrors",
            "apiMode",
        ]
        .iter()
        .any(|key| extra.contains_key(*key));
    if discovered.contains(path) && !changes_state {
        return None;
    }
    let mut scenario = screen(profile, path);
    let asserted =
        scenario["hasScreenAssertion"] == true || extra.get("readySelector").is_some_and(truthy);
    scenario.extend(extra.clone());
    scenario.insert("path".into(), json!(path));
    scenario.insert("hasScreenAssertion".into(), json!(asserted));
    Some((path.to_owned(), Value::Object(scenario)))
}

fn without_query(path: &str) -> &str {
    path.split(['?', '#']).next().unwrap_or_default()
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

fn or(value: &Value, default: impl FnOnce() -> Value) -> Value {
    if value.is_null() {
        default()
    } else {
        value.clone()
    }
}

/// JavaScript truthiness of a JSON value.
fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(value) => *value,
        Value::Number(value) => value.as_f64() != Some(0.0),
        Value::String(value) => !value.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}
