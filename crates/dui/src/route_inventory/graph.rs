//! The screens and the edges of the route graph.

use crate::failure;
use dui_core::source_model::{EdgeTarget, ScreenEdge, SourceModel};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Graph edges for declared redirects. A redirect source is not a screen node, so the edge
/// names it by route; `target` is present only when the declared chain reaches one screen.
pub(crate) fn redirect_graph_edges(model: &SourceModel) -> Vec<Value> {
    use dui_core::source_model::{RedirectResolution, resolve_redirect};
    model
        .redirect_edges
        .iter()
        .map(|edge| {
            let mut out = json!({
                "kind":"redirectsTo",
                "source":edge.id,
                "from":edge.from,
                "modelRedirect":edge.id,
                "origin":edge.origin,
                "evidence":edge.evidence,
                "location":edge.location,
            });
            match resolve_redirect(model, &edge.from) {
                RedirectResolution::Screen { chain, screen } => {
                    out["target"] = json!(screen);
                    out["chain"] = json!(chain);
                }
                RedirectResolution::Unknown { chain, reason } => {
                    out["chain"] = json!(chain);
                    out["reason"] = json!(reason);
                }
                RedirectResolution::NotRedirect => {}
            }
            out
        })
        .collect()
}

pub(crate) fn navigation_graph_edges(model: &SourceModel) -> (Vec<Value>, Vec<ScreenEdge>) {
    let by_id: BTreeMap<&str, &dui_core::source_model::Edge> = model
        .edges
        .iter()
        .map(|edge| (edge.id.as_str(), edge))
        .collect();
    let mut resolved = Vec::new();
    let mut unresolved = Vec::new();
    for relation in model.screen_edges() {
        let Some(edge) = by_id.get(relation.edge.as_str()).copied() else {
            continue;
        };
        match &edge.to {
            EdgeTarget::Screen { screen } => resolved.push(json!({
                "source": relation.from,
                "target": screen,
                "kind": "linksTo",
                "modelEdge": edge.id,
                "navigationKind": edge.kind,
                "origin": edge.origin,
                "location": edge.location,
            })),
            EdgeTarget::Route { .. } | EdgeTarget::Opaque { .. } => unresolved.push(relation),
        }
    }
    (resolved, unresolved)
}

fn screen_node(screen: &dui_core::source_model::Screen) -> Value {
    let mut node = json!({
        "id": screen.id,
        "kind": "screen",
        "label": screen
            .route
            .as_ref()
            .or(screen.route_template.as_ref())
            .unwrap_or(&screen.name),
        "name": screen.name,
        "component": screen.component,
        "location": screen.location,
        "sourceModel": true,
    });
    if let Some(template) = &screen.route_template {
        node["routeTemplate"] = json!(template);
    }
    if !screen.layout_chain.is_empty() {
        node["layoutChain"] = json!(screen.layout_chain);
    }
    node
}

pub(super) fn projection(
    model: &SourceModel,
    mut discovery: Value,
) -> (Vec<Value>, Vec<Value>, Value) {
    let nodes: Vec<_> = model.screens.iter().map(screen_node).collect();
    let (mut edges, unresolved) = navigation_graph_edges(model);
    edges.extend(redirect_graph_edges(model));
    let resolved_relations = edges
        .iter()
        .filter(|edge| edge["kind"] == "linksTo")
        .count();
    if discovery.is_null() {
        discovery = json!({"kind":"framework-route-inventory"});
    }
    discovery["declared"] = json!(nodes.len());
    discovery["resolvedRelations"] = json!(resolved_relations);
    discovery["unresolvedRelations"] = json!(unresolved);
    discovery["redirectEdges"] = json!(model.redirect_edges.len());
    discovery["diagnostics"] = json!(model.diagnostics);
    (nodes, edges, discovery)
}

/// Puts what the source model says about each screen on its node, and adds the screens the
/// capture did not reach.
pub(super) fn attach_model_screens(
    graph: &mut Value,
    model: &SourceModel,
) -> Result<(), (u8, Value)> {
    let by_id: BTreeMap<&str, &dui_core::source_model::Screen> = model
        .screens
        .iter()
        .map(|screen| (screen.id.as_str(), screen))
        .collect();
    let mut seen_nodes = BTreeSet::new();
    if let Some(nodes) = graph["nodes"].as_array_mut() {
        for node in nodes.iter_mut() {
            let Some(id) = node["id"].as_str().map(str::to_owned) else {
                continue;
            };
            seen_nodes.insert(id.clone());
            if let Some(screen) = by_id.get(id.as_str()).copied() {
                node["component"] = json!(screen.component);
                node["name"] = json!(screen.name);
                node["location"] = serde_json::to_value(&screen.location)
                    .map_err(|e| failure(3, &e.to_string()))?;
                node["sourceModel"] = json!(true);
                if let Some(template) = &screen.route_template {
                    node["routeTemplate"] = json!(template);
                }
                if !screen.layout_chain.is_empty() {
                    node["layoutChain"] = json!(screen.layout_chain);
                }
            }
        }
        for screen in &model.screens {
            if !seen_nodes.contains(&screen.id) {
                nodes.push(screen_node(screen));
            }
        }
    }
    Ok(())
}

/// Adds the navigation the source declares. An edge the capture observed keeps its evidence
/// and receives the declaration.
pub(super) fn attach_model_edges(
    graph: &mut Value,
    nav_edges: &[Value],
    redirect_edges: Vec<Value>,
) {
    if graph.get("edges").and_then(Value::as_array).is_none() {
        graph["edges"] = json!([]);
    }
    if let Some(edges) = graph["edges"].as_array_mut() {
        let mut seen_model_edges = BTreeSet::new();
        for edge in edges.iter() {
            if let Some(model_edge) = edge["modelEdge"].as_str() {
                let source = edge["source"].as_str().unwrap_or_default();
                let target = edge["target"].as_str().unwrap_or_default();
                seen_model_edges.insert((
                    source.to_owned(),
                    target.to_owned(),
                    model_edge.to_owned(),
                ));
            }
        }
        for nav in nav_edges {
            let source = nav["source"].as_str().unwrap_or_default();
            let target = nav["target"].as_str().unwrap_or_default();
            let model_edge = nav["modelEdge"].as_str().unwrap_or_default();
            if !seen_model_edges.insert((
                source.to_owned(),
                target.to_owned(),
                model_edge.to_owned(),
            )) {
                continue;
            }
            if let Some(existing) = edges.iter_mut().find(|edge| {
                edge["kind"] == "linksTo"
                    && edge["source"].as_str() == Some(source)
                    && edge["target"].as_str() == Some(target)
                    && edge.get("modelEdge").is_none()
            }) {
                existing["modelEdge"] = nav["modelEdge"].clone();
                existing["navigationKind"] = nav["navigationKind"].clone();
                existing["origin"] = nav["origin"].clone();
                existing["location"] = nav["location"].clone();
            } else {
                edges.push(nav.clone());
            }
        }
        let mut seen_redirects: BTreeSet<String> = edges
            .iter()
            .filter_map(|edge| edge["modelRedirect"].as_str().map(str::to_owned))
            .collect();
        for redirect in redirect_edges {
            if let Some(id) = redirect["modelRedirect"].as_str()
                && seen_redirects.insert(id.to_owned())
            {
                edges.push(redirect);
            }
        }
    }
}
