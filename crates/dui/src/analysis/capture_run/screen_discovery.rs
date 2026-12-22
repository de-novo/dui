//! Reports how the screens of a run were found and why some may be missing.

use super::{run_inputs::RunInputs, scenario_queue::LinkedRoutes};
use serde_json::{Value, json};

/// The routes a router or framework inventory declared, with the followed links on top, or the
/// links alone. `None` when the run looked for no further screens.
pub(super) fn screen_discovery(
    inputs: &RunInputs<'_>,
    links: &LinkedRoutes,
    cells: &[Value],
    mock_diagnostics: &[Value],
) -> Option<Value> {
    let selector = inputs.spec["routeSelector"].as_str();
    let mut discovery = match (inputs.spec.get("screenDiscovery"), selector) {
        (Some(declared), _) => declared_routes(declared, inputs.spec, links, cells),
        (None, Some(selector)) => linked_routes(selector, inputs.spec, links, cells),
        (None, None) => return None,
    };
    // A map read from HTML alone did not run the app's scripts, so links they add are missing.
    if inputs.plan_only && cells.iter().any(|c| c["observation"]["renderer"] == "html") {
        add_limitation(
            &mut discovery,
            "Links are read from the HTML the server sends, without running scripts; links that only scripts add appear with `dui map --capture`.",
        );
    }
    if discovery.is_object() {
        for message in mock_diagnostics
            .iter()
            .filter_map(|diagnostic| diagnostic["message"].as_str())
        {
            let known = discovery["limitations"]
                .as_array()
                .is_some_and(|limits| limits.iter().any(|item| item.as_str() == Some(message)));
            if !known {
                add_limitation(&mut discovery, message);
            }
        }
    }
    Some(discovery)
}

fn add_limitation(discovery: &mut Value, note: &str) {
    match discovery["limitations"].as_array_mut() {
        Some(limits) => limits.push(json!(note)),
        None => discovery["limitations"] = json!([note]),
    }
}

fn declared_routes(declared: &Value, spec: &Value, links: &LinkedRoutes, cells: &[Value]) -> Value {
    let mut discovery = declared.clone();
    let selector = spec["routeSelector"].as_str();
    if selector.is_some() {
        if discovery["mode"] == "router" {
            discovery["mode"] = json!("router+links");
        } else if discovery["mode"] == "route-inventory" {
            discovery["mode"] = json!("route-inventory+links");
        }
    }
    if let Some(hint) = dev_server_hint(&discovery, spec, cells) {
        discovery["devServerHint"] = json!(hint);
    }
    for path in &links.paths {
        let from = links
            .origins
            .get(path)
            .map_or_else(|| spec["path"].clone(), |origin| json!(origin));
        let mut source = json!({"kind": "anchor", "from": from});
        if let Some(selector) = selector {
            source["selector"] = json!(selector);
        }
        discovery["sources"][path] = source;
    }
    discovery["capturedCells"] = json!(captured_cells(cells));
    discovery
}

fn linked_routes(selector: &str, spec: &Value, links: &LinkedRoutes, cells: &[Value]) -> Value {
    let entry_path = spec["path"].as_str().unwrap_or("/");
    let mut sources = serde_json::Map::new();
    sources.insert(entry_path.to_owned(), json!({"kind": "entry"}));
    for path in &links.paths {
        let from = links.origins.get(path).map_or(entry_path, String::as_str);
        sources.insert(
            path.clone(),
            json!({"kind": "anchor", "from": from, "selector": selector}),
        );
    }
    json!({
        "mode": "links",
        "sources": sources,
        "capturedCells": captured_cells(cells),
    })
}

fn captured_cells(cells: &[Value]) -> usize {
    cells.iter().filter(|c| c["image"].is_string()).count()
}

/// The built-in host serves a production build, without the dev server's middleware or proxy.
/// When the app relies on them and screens came out blank, this says so.
fn dev_server_hint(discovery: &Value, spec: &Value, cells: &[Value]) -> Option<String> {
    let dev = discovery.get("devServer").filter(|d| d.is_object())?;
    let blank =
        |c: &Value| c["observation"]["emptyMount"] == true || c["observation"]["ready"] == false;
    if spec["host"] == "url" || !cells.iter().any(blank) {
        return None;
    }
    let listed = |field: &str| {
        let names = dev[field].as_array().filter(|names| !names.is_empty())?;
        let names: Vec<_> = names.iter().filter_map(Value::as_str).collect();
        Some(names.join(", "))
    };
    let needs: Vec<String> = [
        listed("configureServer").map(|names| format!("configureServer middleware ({names})")),
        listed("proxy").map(|prefixes| format!("server.proxy ({prefixes})")),
    ]
    .into_iter()
    .flatten()
    .collect();
    Some(format!(
        "Some screens rendered blank. The app's Vite config uses {}, which only the dev \
         server runs. Start the dev server and map it with `dui map --url URL`; the \
         router routes are still read.",
        needs.join(" and ")
    ))
}
