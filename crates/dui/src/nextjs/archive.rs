//! Writes the source model of the routes into a finished map archive and its report.

use super::{execution_inputs::attach_execution_inputs, graph::merge_projected_graph};
use dui_core::source_model as sm;
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub(super) fn integrate_archive_model(
    report: &mut Value,
    project: &Path,
    out: &Path,
    mut model: sm::SourceModel,
    entries: &[PathBuf],
) -> Result<(), String> {
    let mut inputs = crate::source_inputs::configured(project, &model)
        .map_err(|(_, error)| error.to_string())?;
    if let Some(inputs) = inputs.as_mut() {
        attach_execution_inputs(project, out, &mut model, inputs)?;
        crate::source_inputs::store_archive(&out.join(crate::source_inputs::ARCHIVE_FILE), inputs)
            .map_err(|(_, error)| error.to_string())?;
    }
    crate::analysis::store_serialized(&out.join("source-model.json"), &model)
        .map_err(|(_, error)| error.to_string())?;
    crate::tsx_map::copy_font_assets(project, out, &model)?;
    let mut graph: Value = serde_json::from_slice(
        &fs::read(out.join("graph.json")).map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())?;
    let nodes = graph["nodes"].as_array().cloned().unwrap_or_default();
    let edges = graph["edges"].as_array().cloned().unwrap_or_default();
    let (nodes, edges) = merge_projected_graph(&nodes, &edges, &model);
    graph["nodes"] = json!(nodes);
    graph["edges"] = json!(edges);
    let entry_values: Vec<Value> = entries
        .iter()
        .filter_map(|entry| entry.to_str().map(|entry| json!(entry)))
        .collect();
    graph["sourceModel"] = json!("source-model.json");
    graph["sourceEntries"] = json!(entry_values);
    if let Some(first) = entry_values.first() {
        graph["sourceEntry"] = first.clone();
    }
    if out.join(crate::source_inputs::ARCHIVE_FILE).is_file() {
        graph["sourceInputs"] = json!(crate::source_inputs::ARCHIVE_FILE);
    }
    let projection = crate::tsx_map::project_model(&model);
    graph["screenDiscovery"] = report["screenDiscovery"].clone();
    let mut source_model_discovery = json!({
        "kind":"next-app-router",
        "declared":model.screens.len(),
        "resolvedRelations":projection.discovery["resolvedRelations"],
        "unresolvedRelations":projection.discovery["unresolvedRelations"],
        "diagnostics":model.diagnostics,
    });
    if let Some(redirects) = projection.discovery.get("redirects") {
        source_model_discovery["redirects"] = redirects.clone();
    }
    if let Some(templates) = projection.discovery.get("routeTemplates") {
        source_model_discovery["routeTemplates"] = templates.clone();
    }
    if let Some(concrete) = projection.discovery.get("concreteRoutes") {
        source_model_discovery["concreteRoutes"] = concrete.clone();
    }
    graph["screenDiscovery"]["sourceModel"] = source_model_discovery;
    report["screenDiscovery"] = graph["screenDiscovery"].clone();
    report["sourceModel"] = graph["sourceModel"].clone();
    report["sourceEntries"] = graph["sourceEntries"].clone();
    if let Some(first) = graph.get("sourceEntry") {
        report["sourceEntry"] = first.clone();
    }
    if graph.get("sourceInputs").is_some() {
        report["sourceInputs"] = json!(crate::source_inputs::ARCHIVE_FILE);
    }
    crate::expanded_archive::attach_to_archive(out, &model, inputs.as_ref(), &mut graph, report)
        .map_err(|(_, error)| error.to_string())?;
    crate::analysis::store(&out.join("graph.json"), &graph)
        .map_err(|(_, error)| error.to_string())?;
    Ok(())
}
