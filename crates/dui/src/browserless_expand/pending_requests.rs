//! Owns the requests an execution left unanswered and the mocks derived for them.

use super::probe_context::ProbeContext;
use crate::{graphql_shape, session_state};
use dui_core::source_model::SourceModel;
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path};

pub(super) fn pending_document_images_only(output: &Value) -> bool {
    output
        .pointer("/network/failed")
        .and_then(Value::as_array)
        .is_some_and(Vec::is_empty)
        && output
            .pointer("/network/pending")
            .and_then(Value::as_array)
            .is_some_and(|requests| {
                !requests.is_empty()
                    && requests.iter().all(|r| {
                        r["type"] == "img"
                            && r["method"] == "GET"
                            && r["hasBody"] == false
                            && r["explicitCredentials"] == false
                    })
            })
}

/// Method and deterministic resource key of one pending ledger entry: path plus query for a
/// same-origin request and the absolute URL for a cross-origin request.
fn pending_entry_method_key(
    base: &url::Url,
    entry: &Value,
) -> Option<(String, String, String, bool)> {
    let raw_url = entry.get("url").and_then(Value::as_str)?;
    let mut url = base
        .join(raw_url)
        .or_else(|_| url::Url::parse(raw_url))
        .ok()?;
    url.set_fragment(None);
    let same_origin = url.origin() == base.origin();
    let absolute_url = url.to_string();
    let key = if same_origin {
        let mut key = url.path().to_owned();
        if let Some(query) = url.query() {
            key.push('?');
            key.push_str(query);
        }
        key
    } else {
        absolute_url.clone()
    };
    let method = entry
        .get("method")
        .and_then(Value::as_str)
        .or_else(|| {
            entry
                .get("init")
                .and_then(|init| init.get("method"))
                .and_then(Value::as_str)
        })
        .unwrap_or("GET")
        .to_ascii_uppercase();
    Some((method, key, absolute_url, same_origin))
}

/// Response mocks derivable for the requests one execution output leaves pending, plus the
/// per-request unproven reasons. No pending requests means no derivation work at all.
pub(super) fn derived_response_mocks_for(
    model: &SourceModel,
    project_root: &Path,
    base_url: &str,
    output: &Value,
) -> (BTreeMap<String, Value>, Vec<String>) {
    let observed = observed_pending_requests(output, base_url);
    if observed.is_empty() {
        return (BTreeMap::new(), Vec::new());
    }
    let graphql_proofs = graphql_shape::prove_graphql_response_shapes(project_root, &observed);
    let (resources, _provenance, unresolved) =
        session_state::derive_response_mocks(model, &observed, &graphql_proofs);
    (resources, unresolved)
}

/// Label pending fetch/XHR entries whose shape proof was evaluated and failed. A request the
/// derivation could prove is never labelled unproven; an unevaluated request keeps the
/// executor's own reason.
pub(super) fn annotate_unproven_pending_requests(
    output: &mut Value,
    base_url: &str,
    unresolved: &[String],
) {
    let Some(base) = url::Url::parse(base_url).ok() else {
        return;
    };
    let Some(entries) = output
        .get_mut("network")
        .and_then(|network| network.get_mut("pending"))
        .and_then(Value::as_array_mut)
    else {
        return;
    };
    for entry in entries.iter_mut().filter_map(Value::as_object_mut) {
        let kind = entry.get("type").and_then(Value::as_str).unwrap_or("fetch");
        if !matches!(kind, "fetch" | "XMLHttpRequest") {
            continue;
        }
        if entry.get("reason").and_then(Value::as_str) == Some("response-shape-unproven") {
            continue;
        }
        let entry_value = Value::Object(entry.clone());
        let Some((method, key, _, _)) = pending_entry_method_key(&base, &entry_value) else {
            continue;
        };
        let prefix = format!("{method} {key}: response-shape-unproven: ");
        let Some(verdict) = unresolved
            .iter()
            .find_map(|reason| reason.strip_prefix(&prefix))
        else {
            continue;
        };
        let mut detail = verdict.to_owned();
        let original = entry
            .get("reason")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !original.is_empty() {
            detail.push_str(&format!("; executor detail: {original}"));
        }
        entry.insert("reason".into(), json!("response-shape-unproven"));
        entry.insert("detail".into(), json!(detail));
    }
}

fn graphql_get_operation(
    url: &url::Url,
    method: &str,
) -> (
    Option<session_state::ObservedGraphqlRequest>,
    Option<String>,
) {
    if method != "GET" {
        return (None, None);
    }
    let mut parameters = BTreeMap::<String, Vec<String>>::new();
    for (name, value) in url.query_pairs() {
        parameters
            .entry(name.into_owned())
            .or_default()
            .push(value.into_owned());
    }
    let Some(queries) = parameters.get("query") else {
        return (None, None);
    };
    for name in ["query", "operationName", "variables", "extensions"] {
        if parameters.get(name).is_some_and(|values| values.len() != 1) {
            return (None, Some(format!("duplicate-{name}-parameter")));
        }
    }
    let query = queries.first().cloned().unwrap_or_default();
    let operation_name = parameters
        .get("operationName")
        .and_then(|values| values.first())
        .filter(|value| !value.is_empty())
        .cloned();
    for name in ["variables", "extensions"] {
        let Some(encoded) = parameters.get(name).and_then(|values| values.first()) else {
            continue;
        };
        if encoded.is_empty() {
            continue;
        }
        let Ok(value) = serde_json::from_str::<Value>(encoded) else {
            return (None, Some(format!("{name}-not-json")));
        };
        if !value.is_object() {
            return (None, Some(format!("{name}-not-an-object")));
        }
    }
    (
        Some(session_state::ObservedGraphqlRequest {
            query,
            operation_name,
        }),
        None,
    )
}

pub(super) fn observed_pending_requests(
    output: &Value,
    base_url: &str,
) -> Vec<session_state::ObservedRequest> {
    let Some(base) = url::Url::parse(base_url).ok() else {
        return Vec::new();
    };
    let mut out = Vec::<session_state::ObservedRequest>::new();
    for entry in output
        .get("network")
        .and_then(|network| network.get("pending"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let kind = entry.get("type").and_then(Value::as_str).unwrap_or("fetch");
        if !matches!(kind, "fetch" | "XMLHttpRequest") {
            continue;
        }
        let Some(raw_url) = entry.get("url").and_then(Value::as_str) else {
            continue;
        };
        let Ok(mut url) = base.join(raw_url).or_else(|_| url::Url::parse(raw_url)) else {
            continue;
        };
        url.set_fragment(None);
        let same_origin = url.origin() == base.origin();
        let absolute_url = url.to_string();
        let key = if same_origin {
            let mut key = url.path().to_owned();
            if let Some(query) = url.query() {
                key.push('?');
                key.push_str(query);
            }
            key
        } else {
            absolute_url.clone()
        };
        let method = entry
            .get("method")
            .and_then(Value::as_str)
            .or_else(|| {
                entry
                    .get("init")
                    .and_then(|init| init.get("method"))
                    .and_then(Value::as_str)
            })
            .unwrap_or("GET")
            .to_ascii_uppercase();
        let graphql = entry
            .get("graphql")
            .and_then(Value::as_object)
            .and_then(|graphql| {
                let query = graphql.get("query")?.as_str()?.to_owned();
                let operation_name = match graphql.get("operationName") {
                    None | Some(Value::Null) => None,
                    Some(value) => Some(value.as_str().map(str::to_owned)?),
                };
                Some(session_state::ObservedGraphqlRequest {
                    query,
                    operation_name,
                })
            });
        let mut graphql_body = entry
            .get("graphqlBody")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let mut graphql = graphql;
        if graphql.is_none() {
            let (url_graphql, url_evidence) = graphql_get_operation(&url, &method);
            if url_graphql.is_some() {
                graphql = url_graphql;
            }
            if graphql_body.is_none() {
                graphql_body = url_evidence;
            }
        }
        out.push(session_state::ObservedRequest {
            method,
            url: key,
            absolute_url,
            same_origin,
            graphql,
            graphql_body,
        });
    }
    out.sort();
    out.dedup();
    out
}

/// Merge newly proven mock responses into the worker resources a re-execution reads.
/// Existing entries, declared or injected, always win; injection is monotonic.
pub(super) fn context_with_response_mocks(
    context: &ProbeContext,
    resources: &BTreeMap<String, Value>,
) -> ProbeContext {
    let mut next = context.clone();
    let environment = next.state["environment"]
        .as_object_mut()
        .expect("worker environment");
    let existing = environment
        .entry("resources")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .expect("worker resources object");
    for (key, entry) in resources {
        existing.entry(key.clone()).or_insert_with(|| entry.clone());
    }
    next
}

pub(super) fn response_mocks_absent_from_state(
    context: &ProbeContext,
    resources: &BTreeMap<String, Value>,
) -> BTreeMap<String, Value> {
    let declared = context
        .state
        .pointer("/environment/resources")
        .and_then(Value::as_object);
    resources
        .iter()
        .filter(|(key, _)| !declared.is_some_and(|entries| entries.contains_key(*key)))
        .map(|(key, entry)| (key.clone(), entry.clone()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::pending_document_images_only;
    use serde_json::json;

    #[test]
    fn pending_image_retry_rejects_failed_mixed_and_credentialed_requests() {
        let image =
            json!({"type":"img","method":"GET","hasBody":false,"explicitCredentials":false});
        let mut output = json!({"network":{"pending":[image],"failed":[]}});
        assert!(pending_document_images_only(&output));
        output["network"]["failed"] = json!([image]);
        assert!(!pending_document_images_only(&output));
        output["network"]["failed"] = json!([]);
        for key in ["type", "method", "hasBody", "explicitCredentials"] {
            let mut other = image.clone();
            other[key] = match key {
                "type" => json!("script"),
                "method" => json!("POST"),
                _ => json!(true),
            };
            output["network"]["pending"] = json!([image, other]);
            assert!(!pending_document_images_only(&output));
        }
    }
}
