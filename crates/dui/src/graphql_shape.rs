//! Rust selects local artifacts and proves the exact operation shape. The
//! bounded host invokes only the bundled GraphQL parser and validator.
mod operation;
mod process;
mod scan;
pub(crate) use process::child;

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

fn validate(
    candidates: &mut [scan::Candidate],
    requests: &[(String, ObservedGraphqlRequest)],
) -> Result<Value, String> {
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
        "schemas": candidates.iter_mut().map(|c| c.source.take()).collect::<Vec<_>>(),
        "queries": requests.iter().map(|(_, request)| &request.query).collect::<Vec<_>>(),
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
    serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("shape proof helper returned invalid JSON: {e}"))
}

fn canonicalize(value: &mut Value) {
    match value {
        Value::Object(fields) => {
            for key in [
                "description",
                "deprecationReason",
                "isDeprecated",
                "specifiedByURL",
                "isOneOf",
            ] {
                fields.remove(key);
            }
            for nested in fields.values_mut() {
                canonicalize(nested);
            }
        }
        Value::Array(items) => items.iter_mut().for_each(canonicalize),
        _ => {}
    }
}

struct Validated<'a> {
    candidate: &'a scan::Candidate,
    schema: Value,
}
fn distinct<'a>(
    candidates: &'a [scan::Candidate],
    schemas: &mut Value,
) -> Result<Vec<Validated<'a>>, String> {
    let rows = schemas
        .as_array_mut()
        .filter(|r| r.len() == candidates.len())
        .ok_or("GraphQL helper returned incomplete schema evidence")?;
    let mut seen = BTreeSet::new();
    let mut result = Vec::new();
    for (candidate, row) in candidates.iter().zip(rows) {
        let Some(mut identity) = row.get_mut("identity").map(Value::take) else {
            continue;
        };
        canonicalize(&mut identity);
        if seen.insert(identity.to_string()) {
            result.push(Validated {
                candidate,
                schema: row.take(),
            });
        }
    }
    result.sort_by(|a, b| {
        a.candidate
            .path
            .encode_utf16()
            .cmp(b.candidate.path.encode_utf16())
            .then(a.candidate.kind.cmp(b.candidate.kind))
    });
    Ok(result)
}

fn proof(
    schemas: &[Validated<'_>],
    doc: &Value,
    i: usize,
    method: &str,
    request: &ObservedGraphqlRequest,
) -> Result<GraphqlResponseProof, String> {
    if let Some(message) = doc["error"].as_str() {
        return Err(format!("operation document does not parse: {message}"));
    }
    let document = doc
        .get("document")
        .ok_or("shape proof helper omitted this operation result")?;
    let mut validating = schemas.iter().filter(|s| {
        s.schema["validation"][i]
            .as_array()
            .is_some_and(Vec::is_empty)
    });
    let Some(first) = validating.next() else {
        return Err(match schemas {
            [] => "no GraphQL schema candidate was found in the project".into(),
            [single] => format!(
                "operation document fails GraphQL validation: {}",
                single.schema["validation"][i][0]
                    .as_str()
                    .unwrap_or("unknown validation error")
            ),
            _ => "no GraphQL schema candidate validates the operation document".into(),
        });
    };
    let compute =
        |s: &Validated<'_>| operation::prove(&s.schema["types"], document, method, request);
    let shape = compute(first)?;
    let mut count = 1;
    let mut agrees = true;
    for schema in validating {
        count += 1;
        agrees &= compute(schema)? == shape;
    }
    if !agrees {
        return Err(format!(
            "{count} GraphQL schema candidates validate the operation document and differ in its answer"
        ));
    }
    Ok(GraphqlResponseProof {
        shape,
        schema_path: first.candidate.path.clone(),
        schema_kind: first.candidate.kind.to_owned(),
    })
}

fn run_shape_proof(
    root: &Path,
    requests: &[(String, ObservedGraphqlRequest)],
) -> Result<GraphqlProofMap, String> {
    root.to_str()
        .ok_or("project root path is not valid Unicode")?;
    let mut candidates = scan::candidates(root)?;
    let mut result = validate(&mut candidates, requests)?;
    let distinct = distinct(&candidates, &mut result["schemas"])?;
    Ok(requests
        .iter()
        .enumerate()
        .map(|(i, request)| {
            (
                request.clone(),
                proof(
                    &distinct,
                    &result["documents"][i],
                    i,
                    &request.0,
                    &request.1,
                ),
            )
        })
        .collect())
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
    process::bounded(project_root, &requests).unwrap_or_else(|reason| fail_all(&requests, reason))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(query: &str) -> (String, ObservedGraphqlRequest) {
        (
            "POST".into(),
            ObservedGraphqlRequest {
                query: query.into(),
                operation_name: None,
            },
        )
    }

    #[test]
    fn deep_selection_does_not_discard_an_adjacent_proof() {
        let root = tempfile::tempdir().expect("project");
        let schema =
            "type Query { item: Item! } type Item { next: Item, id: ID!, active: Boolean! }";
        std::fs::write(root.path().join("b"), schema).expect("schema");
        std::fs::write(
            root.path().join("a"),
            format!("\u{feff}# earlier\n{schema}"),
        )
        .expect("duplicate");
        let deep = request(&format!(
            "{{item{{{}id{}",
            "next{".repeat(60),
            "}".repeat(62)
        ));
        let merged = request("{ item { a:id ...F } } fragment F on Item { active a:id }");
        let proofs = run_shape_proof(root.path(), &[deep.clone(), merged.clone()]).expect("proofs");
        assert_eq!(
            proofs[&deep].as_ref().err().map(String::as_str),
            Some("selection proof exceeds 32 nested levels")
        );
        let proof = proofs[&merged].as_ref().expect("merged");
        assert_eq!(proof.schema_path, "a");
        assert_eq!(
            proof.shape["fields"][0]["shape"]["fields"][0]["shape"]["fields"],
            json!([
                {"name":"a","shape":{"kind":"string"}},
                {"name":"active","shape":{"kind":"boolean"}}
            ])
        );
    }

    #[test]
    fn validating_schemas_must_agree_on_enum_order() {
        let root = tempfile::tempdir().expect("project");
        for (path, values) in [("one", "A B"), ("two", "B A")] {
            std::fs::write(
                root.path().join(path),
                format!("type Query {{ flag: Flag }} enum Flag {{ {values} }}"),
            )
            .expect("schema");
        }
        // Sorting for schema identity collapses equivalent enum definitions.
        // The output still uses the first artifact's original order.
        let query = request("{flag}");
        let run = || run_shape_proof(root.path(), std::slice::from_ref(&query)).expect("proofs");
        let results = run();
        let proof = results[&query].as_ref().expect("equivalent");
        assert_eq!(
            proof.shape["fields"][0]["shape"]["fields"][0]["shape"]["members"][0]["members"][0]["value"],
            "A"
        );
        std::fs::write(
            root.path().join("two"),
            "type Query { flag: Flag other: Int } enum Flag { B A }",
        )
        .expect("different schema");
        assert_eq!(
            run()[&query].as_ref().err().map(String::as_str),
            Some(
                "2 GraphQL schema candidates validate the operation document and differ in its answer"
            )
        );
    }
}
