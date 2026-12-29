//! Owns the graph nodes, links and discovery facts of a source model.

use dui_core::source_model::{EdgeTarget, SourceModel};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path};

pub(crate) struct SourceProjection {
    pub nodes: Vec<Value>,
    pub edges: Vec<Value>,
    pub discovery: Value,
}

/// Project a source model into the viewer's graph nodes, links and discovery metadata.
pub(crate) fn project_model(model: &SourceModel) -> SourceProjection {
    let nodes: Vec<_> = model
        .screens
        .iter()
        .map(|s| {
            let mut node=json!({
                "id":s.id, "kind":"screen", "label":s.route.as_ref().or(s.route_template.as_ref()).unwrap_or(&s.name), "name":s.name,
                "component":s.component, "location":s.location, "sourceModel":true
            });
            if let Some(template)=&s.route_template {node["routeTemplate"]=json!(template);}
            if !s.layout_chain.is_empty() {node["layoutChain"]=json!(s.layout_chain);}
            node
        })
        .collect();
    let by_id: BTreeMap<_, _> = model.edges.iter().map(|e| (&e.id, e)).collect();
    let mut edges = Vec::new();
    let mut unresolved = Vec::new();
    for relation in model.screen_edges() {
        let edge = by_id[&relation.edge];
        match &edge.to {
            EdgeTarget::Screen { screen } => edges.push(json!({
                "source":relation.from, "target":screen, "kind":"linksTo", "modelEdge":edge.id,
                "navigationKind":edge.kind, "origin":edge.origin, "location":edge.location
            })),
            EdgeTarget::Route { .. } | EdgeTarget::Opaque { .. } => unresolved.push(relation),
        }
    }
    let resolved_links = edges.len();
    let redirect_edges = crate::route_inventory::redirect_graph_edges(model);
    let redirect_count = redirect_edges.len();
    edges.extend(redirect_edges);
    let mut limitations = vec![
        "Only navigation declared in supported TSX syntax is mapped. Runtime-only navigation is unknown.",
        "Declarative object route tables are read when statically resolvable arrays flow into a call or JSX prop imported from outside the project. React Router object routes are additionally read by bundling the router module graph with the project's own detected build tool through its public API and configuration, then executing the temporary artifact in the confined browserless sandbox. When no supported build tool is installed or the build or execution fails, statically resolvable paths, nested children, element components and literal lazy imports remain as fallback. Wildcard routes are not named screens; components proven to render no UI remain unresolved with a reason; unresolvable executed routes stay visible as placeholders with reasons.",
        "Imperative navigation is mapped only when a useNavigate call is reachable from an onClick handler. Forwarded callbacks, effects and runtime-only navigation are not resolved.",
        "Executed React Router object routes keep the innermost routed source component as the screen and record enclosing layout and guard components as additive layout-chain evidence. Static fallback routes that resolve to the same path use the deepest leaf screen.",
    ];
    if nodes.is_empty() {
        limitations.push(
            "No supported route declaration or unambiguous root component was found at the entry.",
        );
    }
    let mut discovery = json!({"kind":"tsx-source","declared":nodes.len(),"resolvedRelations":resolved_links,
        "unresolvedRelations":unresolved,"limitations":limitations,"diagnostics":model.diagnostics});
    if redirect_count != 0 {
        discovery["redirects"] = json!(redirect_count);
    }
    let templates = model
        .screens
        .iter()
        .filter(|s| s.route_template.is_some())
        .count();
    if templates != 0 {
        discovery["routeTemplates"] = json!(templates);
        discovery["concreteRoutes"] =
            json!(model.screens.iter().filter(|s| s.route.is_some()).count());
    }
    SourceProjection {
        nodes,
        edges,
        discovery,
    }
}

pub(crate) fn record_member(discovery: &mut Value, root: &Path, project: &Path) {
    if let Ok(member) = project.strip_prefix(root)
        && !member.as_os_str().is_empty()
    {
        discovery["sourceWorkspaceMember"] = json!(member);
    }
}
