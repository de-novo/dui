//! Keep the screen map aligned with the published screens.
use super::{rows, text};
use crate::{Result, overview};
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub(crate) fn normal_route(route: Option<&str>) -> Option<&str> {
    let route = route?.trim();
    if route.is_empty() {
        return None;
    }
    Some(match route.trim_end_matches('/') {
        "" => "/",
        route => route,
    })
}

pub(crate) fn prune(graph: &Value, screens: &[Value]) -> Result<Value> {
    // Refuse bad captures and links before pruning can conceal them.
    overview::decode(graph)?;
    let ids: BTreeSet<_> = screens.iter().map(|s| text(s, "id")).collect();
    let routes: BTreeSet<_> = screens
        .iter()
        .filter_map(|s| normal_route(s["route"].as_str()))
        .collect();
    let mut paths = BTreeSet::new();
    let mut removed = BTreeSet::new();
    for node in rows(&graph["nodes"]) {
        if node["kind"] != "screen" {
            continue;
        }
        let id = text(node, "id");
        let route = normal_route(node["path"].as_str().or(node["label"].as_str()));
        if ids.contains(id)
            || ids.contains(id.strip_prefix("screen:").unwrap_or(id))
            || node["screenId"].as_str().is_some_and(|id| ids.contains(id))
            || route.is_some_and(|route| routes.contains(route))
        {
            // Only model matching normalizes aliases. Captures use exact graph labels.
            paths.insert(text(node, "label"));
        } else {
            removed.insert(id);
        }
    }
    // A screen plans states, and each state renders at one or more widths. Only drop a
    // descendant when all of its owners were removed.
    for kind in ["plans", "rendersAt"] {
        let (mut discarded, mut shared) = (BTreeSet::new(), BTreeSet::new());
        for edge in rows(&graph["edges"]) {
            let (source, target) = (text(edge, "source"), text(edge, "target"));
            if edge["kind"] != kind || source.is_empty() || target.is_empty() {
                continue;
            }
            if removed.contains(source) {
                discarded.insert(target);
            } else {
                shared.insert(target);
            }
        }
        removed.extend(discarded.difference(&shared));
    }
    let select = |key: &str, keep: &dyn Fn(&Value) -> bool| -> Value {
        rows(&graph[key])
            .iter()
            .filter(|row| keep(row))
            .cloned()
            .collect()
    };
    let captured = |row: &Value| paths.contains(text(row, "path"));
    let mut result = graph.clone();
    result["nodes"] = select("nodes", &|node| !removed.contains(text(node, "id")));
    result["edges"] = select("edges", &|edge| {
        !removed.contains(text(edge, "source")) && !removed.contains(text(edge, "target"))
    });
    result["overview"] = select("overview", &captured);
    if graph.get("cells").is_some() {
        result["cells"] = select("cells", &captured);
    }
    Ok(result)
}

/// How many screens a published model keeps, and which come first.
#[derive(Default)]
pub(crate) struct Selection<'a> {
    pub(crate) limit: usize,
    pub(crate) start: Option<&'a str>,
    /// A reviewed inventory. It must survive changes in capture order and missing captures.
    pub(crate) routes: Option<&'a [String]>,
}

/// Pages that discovery found through navigation calls must not displace previously captured
/// screens under a fixed cap. These hints do not prove automatic redirects.
pub(crate) fn select(
    screens: &[Value],
    selection: &Selection,
    cells: &Value,
    discovery: &Value,
) -> Result<Vec<String>> {
    let limit = selection.limit;
    let mut chosen: Vec<String> = Vec::new();
    if let Some(routes) = selection.routes {
        for route in routes {
            let mut matches = screens.iter().filter(|screen| screen["route"] == **route);
            let (Some(screen), None) = (matches.next(), matches.next()) else {
                return Err(format!("Missing or ambiguous model route {route}").into());
            };
            let id = text(screen, "id").to_owned();
            if !chosen.contains(&id) {
                chosen.push(id);
            }
        }
        ensure!(
            chosen.len() == limit && routes.len() == limit,
            "Model routes do not match the archive limit"
        );
        return Ok(chosen);
    }
    let captured: BTreeSet<_> = rows(cells)
        .iter()
        .filter_map(|cell| normal_route(cell["path"].as_str()))
        .collect();
    let hints: BTreeSet<_> = discovery["navigationTargets"]
        .as_object()
        .into_iter()
        .flat_map(|targets| targets.keys())
        .filter_map(|route| normal_route(Some(route)))
        .collect();
    let start = normal_route(selection.start);
    let passes: [&dyn Fn(Option<&str>) -> bool; 4] = [
        &|route| route.is_some() && route == start,
        &|route| route == Some("/"),
        &|route| route.is_some_and(|route| captured.contains(route) && !hints.contains(route)),
        &|_| true,
    ];
    for matches in passes {
        for screen in screens {
            let id = text(screen, "id");
            if chosen.len() < limit
                && matches(normal_route(screen["route"].as_str()))
                && !chosen.iter().any(|chosen| chosen == id)
            {
                chosen.push(id.to_owned());
            }
        }
    }
    Ok(chosen)
}

pub(crate) fn check_screens(graph: &Value, screens: &[Value], label: &str) -> Result {
    let mut ids = Vec::new();
    for node in rows(&graph["nodes"]) {
        if node["kind"] == "screen" {
            ids.push(
                node["id"]
                    .as_str()
                    .ok_or_else(|| format!("{label} missing graph screen ID"))?,
            );
        }
    }
    let count = ids.len();
    ids.sort_unstable();
    ids.dedup();
    ensure!(ids.len() == count, "{label} duplicate graph screen ID");
    let mut expected: Vec<_> = screens.iter().map(|s| text(s, "id")).collect();
    expected.sort_unstable();
    ensure!(
        ids == expected,
        "{label} graph/model screen ID mismatch: {}",
        json!([ids, expected])
    );
    Ok(())
}
