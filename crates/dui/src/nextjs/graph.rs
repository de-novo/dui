//! Merges the projected source model into the nodes and edges of a map graph.

use dui_core::source_model as sm;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

fn merge_model_nodes(graph_nodes: &mut Vec<Value>, projected: Vec<Value>) {
    let mut indices = BTreeMap::new();
    for (index, node) in graph_nodes.iter().enumerate() {
        if let Some(id) = node["id"].as_str() {
            indices.entry(id.to_owned()).or_insert(index);
        }
    }
    for projected_node in projected {
        let id = projected_node["id"].as_str().unwrap_or_default().to_owned();
        if let Some(&index) = indices.get(&id) {
            let existing = &mut graph_nodes[index];
            let discovered = existing.get("discoveredFrom").cloned();
            *existing = projected_node;
            if let Some(discovered) = discovered {
                existing["discoveredFrom"] = discovered;
            }
        } else {
            indices.insert(id, graph_nodes.len());
            graph_nodes.push(projected_node);
        }
    }
}

fn merge_model_edges(graph_edges: &mut Vec<Value>, projected: Vec<Value>) {
    graph_edges
        .retain(|edge| edge.get("modelEdge").is_none() && edge.get("modelRedirect").is_none());
    for edge in projected {
        let duplicate = graph_edges.iter().any(|existing| {
            existing["source"] == edge["source"]
                && existing["target"] == edge["target"]
                && existing["kind"] == edge["kind"]
                && existing.get("modelEdge") == edge.get("modelEdge")
                && existing.get("modelRedirect") == edge.get("modelRedirect")
        });
        if !duplicate {
            graph_edges.push(edge);
        }
    }
}

pub(crate) fn merge_projected_graph(
    nodes: &[Value],
    edges: &[Value],
    model: &sm::SourceModel,
) -> (Vec<Value>, Vec<Value>) {
    let projection = crate::tsx_map::project_model(model);
    let redirect_node_ids: BTreeSet<String> = model
        .redirect_edges
        .iter()
        .map(|edge| format!("route:{}", edge.from))
        .collect();
    let mut nodes: Vec<Value> = nodes
        .iter()
        .filter(|node| {
            node["id"]
                .as_str()
                .is_none_or(|id| !redirect_node_ids.contains(id))
        })
        .cloned()
        .collect();
    let mut edges = edges.to_vec();
    merge_model_nodes(&mut nodes, projection.nodes);
    merge_model_edges(&mut edges, projection.edges);
    (nodes, edges)
}
