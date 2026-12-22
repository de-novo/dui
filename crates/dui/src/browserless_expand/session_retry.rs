//! Owns executing a gated screen again with session material.

use super::{
    navigation::redirect_recovery_context_valid,
    probe::execute_probe,
    probe_context::{ProbeContext, context_with_execution},
    routes::settled_route_from_execution,
    session_evidence::{attach_session_evidence, confirmed_fixture},
    session_material::{
        SessionExecutionCandidate, declared_session_candidates, derived_session_key_names,
        material_from_derived_session, merge_observed_session_material, mocked_execution_values,
        observed_absent_storage_reads, observed_absent_web_storage_reads,
        session_execution_materials_for,
    },
};
use crate::session_state;
use dui_core::source_model::SourceModel;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

fn executed_tree_has_content(output: &Value) -> bool {
    fn count(node: &Value, depth: usize) -> usize {
        if depth > 80 {
            return 0;
        }
        let own = match node.get("kind").and_then(Value::as_str) {
            Some("element") => 1,
            Some("text")
                if node
                    .get("text")
                    .and_then(Value::as_str)
                    .is_some_and(|text| !text.trim().is_empty()) =>
            {
                1
            }
            _ => 0,
        };
        own + node
            .get("children")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|child| count(child, depth + 1))
            .sum::<usize>()
    }
    output
        .get("tree")
        .map(|tree| count(tree, 0) > 2)
        .unwrap_or(false)
        && output.get("mount").is_some_and(|mount| {
            mount.get("clientMounted").and_then(Value::as_bool) == Some(true)
                || mount.get("shellHasServerMarkup").and_then(Value::as_bool) == Some(true)
        })
}

// A redirect by itself is not an authentication signal. Explicitly supplied mock
// fixtures remain the strongest evidence, but deterministic derived or runtime-observed
// absent storage reads may seed one bounded retry under the same destination proof.
pub(super) enum RedirectedFixtureSelection {
    None,
    One(SessionExecutionCandidate),
    Ambiguous,
}

pub(super) fn redirected_fixture(
    inputs: Option<&Value>,
    model: &SourceModel,
    component: &str,
    context: &ProbeContext,
    output: &Value,
) -> RedirectedFixtureSelection {
    if !redirect_recovery_context_valid(model, component, context, output) {
        return RedirectedFixtureSelection::None;
    }
    let absent_reads = observed_absent_storage_reads(output);
    let mut matches = declared_session_candidates(inputs, true)
        .into_iter()
        .filter(|candidate| {
            candidate.name.starts_with("mock:")
                && candidate.material.iter().all(|(field, group)| {
                    let mechanism = match field.as_str() {
                        "storage" => dui_core::source_model::SessionReadMechanism::LocalStorage,
                        "sessionStorage" => {
                            dui_core::source_model::SessionReadMechanism::SessionStorage
                        }
                        _ => return false,
                    };
                    group.as_object().is_some_and(|values| {
                        !values.is_empty()
                            && values.iter().all(|(key, value)| {
                                !key.is_empty()
                                    && value.is_string()
                                    && context.state["environment"][field].get(key).is_none()
                                    && candidate.provenance[field][key]
                                        .as_str()
                                        .is_some_and(|p| p.starts_with("mock:"))
                                    && absent_reads.iter().any(|read| {
                                        read.mechanism == mechanism
                                            && read.key.as_str() == key.as_str()
                                    })
                            })
                    })
                })
        });
    let Some(only) = matches.next() else {
        return RedirectedFixtureSelection::None;
    };
    if matches.next().is_some() {
        RedirectedFixtureSelection::Ambiguous
    } else {
        RedirectedFixtureSelection::One(only)
    }
}

fn observed_seed_material_key(read: &session_state::ObservedStorageRead) -> Option<String> {
    let field = match read.mechanism {
        dui_core::source_model::SessionReadMechanism::LocalStorage => "storage",
        dui_core::source_model::SessionReadMechanism::SessionStorage => "sessionStorage",
        dui_core::source_model::SessionReadMechanism::CookieStore
        | dui_core::source_model::SessionReadMechanism::DocumentCookie => return None,
    };
    Some(format!("{field}.{}", read.key))
}

pub(super) fn redirected_observed_seed(
    model: &SourceModel,
    component: &str,
    context: &ProbeContext,
    output: &Value,
) -> Option<SessionExecutionCandidate> {
    if !redirect_recovery_context_valid(model, component, context, output) {
        return None;
    }
    let absent_reads = observed_absent_web_storage_reads(output);
    if absent_reads.is_empty() {
        return None;
    }

    let mut material = Map::new();
    let mut provenance = json!({});
    let mut key_sources = BTreeMap::new();
    let mut runtime_observed_keys = Vec::new();
    if let Some(derived) = session_state::derive_storage_session(model) {
        let filtered =
            session_state::filter_derived_session_to_observed_keys(&derived, &absent_reads);
        let derived_keys = derived_session_key_names(&filtered);
        if !derived_keys.is_empty() {
            let (derived_material, derived_provenance) = material_from_derived_session(&filtered);
            material = derived_material;
            provenance = derived_provenance;
            for key in derived_keys {
                key_sources.insert(key, "derived");
            }
        }
    }

    let covered = key_sources.keys().cloned().collect::<BTreeSet<_>>();
    let remaining_reads = absent_reads
        .iter()
        .filter(|read| observed_seed_material_key(read).is_some_and(|key| !covered.contains(&key)))
        .cloned()
        .collect::<Vec<_>>();
    if let Some(observed) = session_state::derive_observed_storage_session(model, &remaining_reads)
    {
        let added = merge_observed_session_material(&mut material, &mut provenance, &observed);
        for key in added {
            key_sources.insert(key.clone(), "runtime-observed");
            runtime_observed_keys.push(key);
        }
    }
    if key_sources.is_empty() {
        return None;
    }
    runtime_observed_keys.sort();
    runtime_observed_keys.dedup();
    let source = if runtime_observed_keys.is_empty() {
        "derived"
    } else {
        "runtime-observed"
    };
    Some(SessionExecutionCandidate {
        source,
        name: "mock:authenticated-session".into(),
        material,
        provenance,
        unresolved_requests: Vec::new(),
        runtime_observed_keys,
        key_sources,
    })
}

pub(super) fn session_retry(
    context: &ProbeContext,
    model: &SourceModel,
    component: &str,
    inputs: Option<&Value>,
    output: &Value,
    reason: &str,
    input_provenance: &str,
) -> Result<(ProbeContext, Value, SourceModel), String> {
    if context.session_evidence.is_some() || !executed_tree_has_content(output) {
        return Err(reason.to_owned());
    }
    let redirected = reason.starts_with("execution-route-mismatch: requested route ")
        && reason.contains(" settled at ");
    if !redirected && !reason.starts_with("execution-proof-missing") {
        return Err(reason.to_owned());
    }
    let (candidates, unproven_requests) = if redirected {
        let candidate = match redirected_fixture(inputs, model, component, context, output) {
            RedirectedFixtureSelection::One(candidate) => Some(candidate),
            RedirectedFixtureSelection::None => {
                redirected_observed_seed(model, component, context, output)
            }
            RedirectedFixtureSelection::Ambiguous => None,
        };
        let Some(candidate) = candidate else {
            return Err(reason.to_owned());
        };
        (vec![candidate], Vec::new())
    } else {
        session_execution_materials_for(inputs, model, context, output)
    };
    if candidates.is_empty() {
        let detail = if unproven_requests.is_empty() {
            "no declared or derivable storage, cookie, or typed response material".to_owned()
        } else {
            unproven_requests.join(" | ")
        };
        return Err(format!(
            "{reason}; authenticated-session-unresolved: {detail}"
        ));
    }
    let mut unresolved = Vec::new();
    for candidate in candidates.into_iter().take(4) {
        let SessionExecutionCandidate {
            source,
            name,
            mut material,
            mut provenance,
            unresolved_requests,
            runtime_observed_keys,
            mut key_sources,
        } = candidate;
        let mut last_failure = "session candidate was not executed".to_owned();
        let mut runtime_seeded_keys = runtime_observed_keys;
        let mut seeding_rounds = 0u32;
        for round in 0..3 {
            let mut candidate_context = context_with_execution(context, &material);
            match execute_probe(&candidate_context, model, component, None, input_provenance) {
                Ok((mut accepted, converted)) => {
                    let mut key_names = Map::new();
                    for field in ["storage", "sessionStorage", "cookies", "resources"] {
                        let keys = material
                            .get(field)
                            .and_then(Value::as_object)
                            .map(|values| values.keys().cloned().collect::<Vec<_>>())
                            .unwrap_or_default();
                        key_names.insert(field.into(), json!(keys));
                    }
                    runtime_seeded_keys.sort();
                    runtime_seeded_keys.dedup();
                    let mocked_values = mocked_execution_values(&material, &provenance);
                    let key_source_evidence = key_sources
                        .iter()
                        .map(|(key, key_source)| (key.clone(), json!(key_source)))
                        .collect::<Map<String, Value>>();
                    let mut evidence = json!({
                        "state": name,
                        "source": source,
                        "gate": "behavioral: default execution failed requested-route proof",
                        "redirectRecovery": redirected,
                        "keys": key_names,
                        "keySources": key_source_evidence,
                        "provenance": provenance,
                        "mockValues": mocked_values,
                        "unresolvedRequests": unresolved_requests,
                        "runtimeObservedKeys": runtime_seeded_keys,
                        "runtimeSeedingRounds": seeding_rounds,
                    });
                    if redirected {
                        // The all-states report built after success needs where the default
                        // state settled; the failed default output does not escape this
                        // recovery path in any other form.
                        if let Some(url) = output.get("settledUrl").and_then(Value::as_str) {
                            evidence["defaultSettledUrl"] = json!(url);
                        }
                        if let Some(route) = settled_route_from_execution(output) {
                            evidence["defaultSettledRoute"] = json!(route);
                        }
                    }
                    if redirected && !confirmed_fixture(&accepted, &context.base_url, &evidence) {
                        return Err(reason.to_owned());
                    }
                    attach_session_evidence(&mut accepted, &evidence);
                    candidate_context.session_evidence = Some(evidence);
                    return Ok((candidate_context, accepted, converted));
                }
                Err(error) => {
                    let can_seed_more = error.reason.starts_with("execution-proof-missing")
                        && round + 1 < 3
                        && error.output.as_ref().is_some_and(|failure_output| {
                            let observed_reads = if redirected {
                                observed_absent_web_storage_reads(failure_output)
                            } else {
                                observed_absent_storage_reads(failure_output)
                            };
                            let observed = session_state::derive_observed_storage_session(
                                model,
                                &observed_reads,
                            );
                            if let Some(observed) = observed {
                                let added = merge_observed_session_material(
                                    &mut material,
                                    &mut provenance,
                                    &observed,
                                );
                                if !added.is_empty() {
                                    runtime_seeded_keys.extend(added.iter().cloned());
                                    for key in added {
                                        key_sources.insert(key, "runtime-observed");
                                    }
                                    seeding_rounds += 1;
                                    return true;
                                }
                            }
                            false
                        });
                    last_failure = error.reason;
                    if !can_seed_more {
                        break;
                    }
                }
            }
        }
        unresolved.push(format!("{name}: {last_failure}"));
    }
    let mut detail = unresolved.join(" | ");
    if !unproven_requests.is_empty() {
        if !detail.is_empty() {
            detail.push_str(" | ");
        }
        detail.push_str(&unproven_requests.join(" | "));
    }
    Err(format!(
        "{reason}; authenticated-session-unresolved: {detail}"
    ))
}
