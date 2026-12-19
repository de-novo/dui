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
        .filter_map(|request| {
            request
                .graphql
                .clone()
                .map(|graphql| (request.method.clone(), graphql))
        })
        .filter(|(method, request)| seen.insert((method.clone(), request.clone())))
        .collect::<Vec<_>>();
    if requests.is_empty() {
        return BTreeMap::new();
    }
    let Some(project_root) = project_root.to_str() else {
        return fail_all(
            &requests,
            "project root path is not valid Unicode".to_owned(),
        );
    };
    let directory = match tempfile::tempdir() {
        Ok(directory) => directory,
        Err(error) => {
            return fail_all(
                &requests,
                format!("shape proof temporary directory could not be created: {error}"),
            );
        }
    };
    let helper = directory.path().join("proof.mjs");
    let input_path = directory.path().join("input.json");
    if let Err(error) = std::fs::write(
        &helper,
        include_str!(concat!(env!("OUT_DIR"), "/graphql-shape-proof.mjs")),
    ) {
        return fail_all(
            &requests,
            format!("shape proof helper could not be written: {error}"),
        );
    }
    let input = json!({
        "projectRoot": project_root,
        "requests": requests.iter().map(|(method, request)| json!({
            "query": request.query,
            "operationName": request.operation_name,
            "method": method,
        })).collect::<Vec<_>>(),
    });
    let input_bytes = match serde_json::to_vec(&input) {
        Ok(bytes) => bytes,
        Err(error) => {
            return fail_all(
                &requests,
                format!("shape proof input could not be serialized: {error}"),
            );
        }
    };
    if let Err(error) = std::fs::write(&input_path, input_bytes) {
        return fail_all(
            &requests,
            format!("shape proof input could not be written: {error}"),
        );
    }
    let mut command = Command::new(crate::browserless_execution::node_program());
    command.arg(&helper).arg(&input_path);
    let output = match crate::browserless_execution::run_bounded(
        &mut command,
        Duration::from_secs(10),
        "GraphQL response shape proof",
    ) {
        Ok(output) => output,
        Err(error) => return fail_all(&requests, error),
    };
    if !output.status.success() {
        return fail_all(
            &requests,
            format!(
                "shape proof helper failed with status {}: {}",
                output.status,
                clipped_error(&output.stderr)
            ),
        );
    }
    let parsed: Value = match serde_json::from_slice(&output.stdout) {
        Ok(parsed) => parsed,
        Err(error) => {
            return fail_all(
                &requests,
                format!("shape proof helper returned invalid JSON: {error}"),
            );
        }
    };
    let Some(results) = parsed.get("results").and_then(Value::as_array) else {
        return fail_all(
            &requests,
            "shape proof helper returned no results array".to_owned(),
        );
    };
    let mut out = BTreeMap::new();
    for (index, (_, request)) in requests.iter().enumerate() {
        let result = match results.get(index) {
            Some(result) if result.get("status").and_then(Value::as_str) == Some("proven") => {
                match result.get("shape").cloned() {
                    Some(shape) if shape.is_object() => Ok(GraphqlResponseProof {
                        shape,
                        schema_path: result
                            .get("schemaPath")
                            .and_then(Value::as_str)
                            .unwrap_or("unknown")
                            .to_owned(),
                        schema_kind: result
                            .get("schemaKind")
                            .and_then(Value::as_str)
                            .unwrap_or("unknown")
                            .to_owned(),
                    }),
                    Some(_) => Err("shape proof returned a non-object response shape".to_owned()),
                    None => Err("shape proof omitted the response shape".to_owned()),
                }
            }
            Some(result) => Err(result
                .get("reason")
                .and_then(Value::as_str)
                .unwrap_or("shape proof failed without a reason")
                .to_owned()),
            None => Err("shape proof helper omitted this operation result".to_owned()),
        };
        out.insert((requests[index].0.clone(), request.clone()), result);
    }
    out
}
