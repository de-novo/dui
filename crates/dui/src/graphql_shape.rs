//! Invoke the embedded, bounded GraphQL operation-shape proof helper.
//!
//! The helper reads only local project text artifacts. It never imports or executes project
//! code, and the process itself is CPU-bounded like the other extraction shell helpers.

use crate::session_state::{
    GraphqlProofMap, GraphqlResponseProof, ObservedGraphqlRequest, ObservedRequest,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;
use std::time::Duration;

fn fail_all(requests: &[(String, ObservedGraphqlRequest)], reason: String) -> GraphqlProofMap {
    requests
        .iter()
        .map(|(method, request)| ((method.clone(), request.clone()), Err(reason.clone())))
        .collect()
}

fn clipped_error(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    let text = text.trim();
    if text.chars().count() <= 600 {
        text.to_owned()
    } else {
        format!("{}…", text.chars().take(600).collect::<String>())
    }
}

/// Runs the helper once for all requests; the results come in their order.
fn run_shape_proof(
    project_root: &Path,
    requests: &[(String, ObservedGraphqlRequest)],
) -> Result<Vec<Value>, String> {
    let project_root = project_root
        .to_str()
        .ok_or("project root path is not valid Unicode")?;
    let directory = tempfile::tempdir()
        .map_err(|e| format!("shape proof temporary directory could not be created: {e}"))?;
    let helper = directory.path().join("proof.mjs");
    let input_path = directory.path().join("input.json");
    std::fs::write(
        &helper,
        include_str!(concat!(env!("OUT_DIR"), "/graphql-shape-proof.mjs")),
    )
    .map_err(|e| format!("shape proof helper could not be written: {e}"))?;
    let input = json!({
        "projectRoot": project_root,
        "requests": requests.iter().map(|(method, request)| json!({
            "query": request.query,
            "operationName": request.operation_name,
            "method": method,
        })).collect::<Vec<_>>(),
    });
    let input = serde_json::to_vec(&input)
        .map_err(|e| format!("shape proof input could not be serialized: {e}"))?;
    std::fs::write(&input_path, input)
        .map_err(|e| format!("shape proof input could not be written: {e}"))?;
    let mut command = Command::new(crate::browserless_execution::node_program());
    command.arg(&helper).arg(&input_path);
    let output = crate::browserless_execution::run_bounded(
        &mut command,
        Duration::from_secs(10),
        "GraphQL response shape proof",
    )?;
    if !output.status.success() {
        return Err(format!(
            "shape proof helper failed with status {}: {}",
            output.status,
            clipped_error(&output.stderr)
        ));
    }
    let mut parsed: Value = serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("shape proof helper returned invalid JSON: {e}"))?;
    match parsed.get_mut("results").map(Value::take) {
        Some(Value::Array(results)) => Ok(results),
        _ => Err("shape proof helper returned no results array".to_owned()),
    }
}

fn shape_proof(result: Option<&Value>) -> Result<GraphqlResponseProof, String> {
    let result = result.ok_or("shape proof helper omitted this operation result")?;
    let text = |field: &str| result.get(field).and_then(Value::as_str);
    if text("status") != Some("proven") {
        return Err(text("reason")
            .unwrap_or("shape proof failed without a reason")
            .to_owned());
    }
    let shape = result
        .get("shape")
        .ok_or("shape proof omitted the response shape")?;
    if !shape.is_object() {
        return Err("shape proof returned a non-object response shape".to_owned());
    }
    Ok(GraphqlResponseProof {
        shape: shape.clone(),
        schema_path: text("schemaPath").unwrap_or("unknown").to_owned(),
        schema_kind: text("schemaKind").unwrap_or("unknown").to_owned(),
    })
}

/// Prove response shapes for the exact operation documents observed by the worker.
/// Every observed document receives either one proof or a reason; duplicate documents are
/// evaluated once because the proof depends only on the document and operation name.
pub(crate) fn prove_graphql_response_shapes(
    project_root: &Path,
    observed_requests: &[ObservedRequest],
) -> GraphqlProofMap {
    let mut seen = BTreeSet::new();
    let requests = observed_requests
        .iter()
        .filter_map(|request| Some((request.method.clone(), request.graphql.clone()?)))
        .filter(|request| seen.insert(request.clone()))
        .collect::<Vec<_>>();
    if requests.is_empty() {
        return BTreeMap::new();
    }
    match run_shape_proof(project_root, &requests) {
        Ok(results) => requests
            .into_iter()
            .enumerate()
            .map(|(index, request)| (request, shape_proof(results.get(index))))
            .collect(),
        Err(reason) => fail_all(&requests, reason),
    }
}
