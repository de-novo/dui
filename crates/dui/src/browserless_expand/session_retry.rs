//! Owns executing a gated screen again with session material.

use super::{
    navigation::redirect_recovery_context_valid,
    probe::execute_probe,
    probe_context::{ProbeContext, context_with_execution},
    routes::{route_from_url, settled_route_from_execution},
    session_evidence::{attach_session_evidence, confirmed_fixture},
    session_material::{
        SessionExecutionCandidate, declared_session_candidates, derived_session_key_names,
        material_from_derived_session, merge_observed_session_material, mocked_execution_values,
        needed_session_keys, observed_absent_storage_reads, observed_absent_web_storage_reads,
        session_execution_materials_for, states_supplying,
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
// fixtures remain the strongest evidence, but the values that the source states for the absent
// storage keys of the run may seed one bounded retry under the same destination proof.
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

/// The recovery of one screen whose default execution failed.
struct SessionRecovery<'a> {
    context: &'a ProbeContext,
    model: &'a SourceModel,
    component: &'a str,
    default_output: &'a Value,
    input_provenance: &'a str,
    /// Whether the default execution left the requested route.
    redirected: bool,
}

enum SessionAttempt {
    Proven(Box<(ProbeContext, Value, SourceModel)>),
    /// The screen appeared, but nothing shows that the fixture is what made it appear.
    Unconfirmed,
    Failed(String),
}

impl SessionRecovery<'_> {
    /// The one candidate that explains a redirect.
    fn redirect_candidate(&self, inputs: Option<&Value>) -> Option<SessionExecutionCandidate> {
        let (model, component, context) = (self.model, self.component, self.context);
        match redirected_fixture(inputs, model, component, context, self.default_output) {
            RedirectedFixtureSelection::One(candidate) => Some(candidate),
            RedirectedFixtureSelection::None => {
                redirected_observed_seed(model, component, context, self.default_output)
            }
            RedirectedFixtureSelection::Ambiguous => None,
        }
    }

    /// Adds the storage keys that a failed run read and did not find. Returns whether there
    /// was one to add.
    fn seed_observed_keys(
        &self,
        candidate: &mut SessionExecutionCandidate,
        failure_output: &Value,
    ) -> bool {
        let observed_reads = if self.redirected {
            observed_absent_web_storage_reads(failure_output)
        } else {
            observed_absent_storage_reads(failure_output)
        };
        let Some(observed) =
            session_state::derive_observed_storage_session(self.model, &observed_reads)
        else {
            return false;
        };
        let added = merge_observed_session_material(
            &mut candidate.material,
            &mut candidate.provenance,
            &observed,
        );
        candidate
            .runtime_observed_keys
            .extend(added.iter().cloned());
        let any = !added.is_empty();
        for key in added {
            candidate.key_sources.insert(key, "runtime-observed");
        }
        any
    }

    fn evidence(&self, candidate: &SessionExecutionCandidate, seeding_rounds: u32) -> Value {
        let material = &candidate.material;
        let mut key_names = Map::new();
        for field in ["storage", "sessionStorage", "cookies", "resources"] {
            let keys = material
                .get(field)
                .and_then(Value::as_object)
                .map(|values| values.keys().cloned().collect::<Vec<_>>())
                .unwrap_or_default();
            key_names.insert(field.into(), json!(keys));
        }
        let key_sources = candidate
            .key_sources
            .iter()
            .map(|(key, key_source)| (key.clone(), json!(key_source)))
            .collect::<Map<String, Value>>();
        let mut evidence = json!({
            "state": candidate.name,
            "source": candidate.source,
            "gate": "behavioral: default execution failed requested-route proof",
            "redirectRecovery": self.redirected,
            "keys": key_names,
            "keySources": key_sources,
            "provenance": candidate.provenance,
            "mockValues": mocked_execution_values(material, &candidate.provenance),
            "unresolvedRequests": candidate.unresolved_requests,
            "runtimeObservedKeys": candidate.runtime_observed_keys,
            "runtimeSeedingRounds": seeding_rounds,
        });
        if self.redirected {
            // The all-states report built after success needs where the default
            // state settled; the failed default output does not escape this
            // recovery path in any other form.
            let output = self.default_output;
            if let Some(url) = output.get("settledUrl").and_then(Value::as_str) {
                evidence["defaultSettledUrl"] = json!(url);
            }
            if let Some(route) = settled_route_from_execution(output) {
                evidence["defaultSettledRoute"] = json!(route);
            }
        }
        evidence
    }

    /// Executes the screen with a candidate, up to three times when its runs read more keys.
    fn attempt(&self, mut candidate: SessionExecutionCandidate) -> SessionAttempt {
        let mut seeding_rounds = 0u32;
        loop {
            let mut context =
                context_with_execution(self.context, &candidate.material, &candidate.name);
            let failure = match execute_probe(
                &context,
                self.model,
                self.component,
                None,
                self.input_provenance,
            ) {
                Ok((mut accepted, converted)) => {
                    candidate.runtime_observed_keys.sort();
                    candidate.runtime_observed_keys.dedup();
                    let evidence = self.evidence(&candidate, seeding_rounds);
                    if self.redirected
                        && !confirmed_fixture(&accepted, &self.context.base_url, &evidence)
                    {
                        return SessionAttempt::Unconfirmed;
                    }
                    attach_session_evidence(&mut accepted, &evidence);
                    context.session_evidence = Some(evidence);
                    return SessionAttempt::Proven(Box::new((context, accepted, converted)));
                }
                Err(failure) => failure,
            };
            let can_seed_more = failure.reason.starts_with("execution-proof-missing")
                && seeding_rounds < 2
                && failure
                    .output
                    .as_ref()
                    .is_some_and(|output| self.seed_observed_keys(&mut candidate, output));
            if !can_seed_more {
                return SessionAttempt::Failed(format!("{}: {}", candidate.name, failure.reason));
            }
            seeding_rounds += 1;
        }
    }
}

/// Whether the run ended at another route than the one that was asked for. The address decides, not
/// the reason of the failure: a page that lacks the screen can be the login page.
fn is_sent_elsewhere(context: &ProbeContext, output: &Value) -> bool {
    let settled = settled_route_from_execution(output);
    settled.is_some() && settled != route_from_url(&context.base_url)
}

/// Whether the end of a failed run shows that it needs a session: it was sent to another route, or
/// the page has a sign-in form. Many applications draw that form at the address that was asked for.
pub(super) fn lacks_a_session(context: &ProbeContext, output: &Value) -> bool {
    is_sent_elsewhere(context, output) || output["signIn"].is_object()
}

/// What to say about stored values that a run looked for and that the source does not state. Only a
/// run that `lacks_a_session` shows that it needs one. Otherwise the values can be preferences, such
/// as a theme, that have nothing to do with the failure.
fn needed_session_text(
    inputs: Option<&Value>,
    keys: &[String],
    lacks_a_session: bool,
) -> Option<String> {
    if keys.is_empty() {
        return None;
    }
    let read = keys.join(", ");
    let states = states_supplying(inputs, keys);
    Some(if !states.is_empty() {
        let states = states.join(", ");
        format!("the app read {read}, which these states supply: {states}")
    } else if lacks_a_session {
        format!("needs a session: the app read {read} and nothing states what it holds")
    } else {
        format!("the app also found nothing under {read}, which may not be why it failed")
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
    let needed = needed_session_keys(model, output);
    let unresolved = |details: Vec<String>| {
        let needs = needed_session_text(inputs, &needed, lacks_a_session(context, output));
        let details = needs.into_iter().chain(details).collect::<Vec<_>>();
        Err(format!(
            "{reason}; authenticated-session-unresolved: {}",
            details.join(" | ")
        ))
    };
    let recovery = SessionRecovery {
        context,
        model,
        component,
        default_output: output,
        input_provenance,
        redirected,
    };
    let (candidates, unproven_requests) = if redirected {
        match recovery.redirect_candidate(inputs) {
            Some(candidate) => (vec![candidate], Vec::new()),
            None if needed.is_empty() => return Err(reason.to_owned()),
            None => return unresolved(Vec::new()),
        }
    } else {
        session_execution_materials_for(inputs, model, context, output)
    };
    if candidates.is_empty() && unproven_requests.is_empty() && needed.is_empty() {
        return unresolved(vec![
            "no declared or derivable storage, cookie, or typed response material".to_owned(),
        ]);
    }
    let mut details = Vec::new();
    for candidate in candidates.into_iter().take(4) {
        match recovery.attempt(candidate) {
            SessionAttempt::Proven(proven) => return Ok(*proven),
            SessionAttempt::Unconfirmed => return Err(reason.to_owned()),
            SessionAttempt::Failed(detail) => details.push(detail),
        }
    }
    details.extend(unproven_requests);
    unresolved(details)
}
