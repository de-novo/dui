//! Owns proving and reporting a redirect that only execution reveals.

use super::{
    probe::{execute_probe, structured_runtime_failure},
    probe_context::{ProbeContext, context_with_execution},
    routes::{
        concrete_route_path, normalize_route_path, route_from_url, settled_route_from_execution,
    },
    selected_state::worker_state,
    session_material::SessionExecutionCandidate,
    session_retry::{RedirectedFixtureSelection, redirected_fixture, redirected_observed_seed},
};
use crate::session_state;
use dui_core::source_model::{self as sm, SourceModel};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

/// The proof is bounded independently of the type-derived mock-state budget: the default
/// plus at most three applicable mock states. A larger deterministic set cannot be proven
/// on this path, so it fails closed before running an unbounded sequence.
const OBSERVED_REDIRECT_MAX_STATES: usize = 4;

pub(super) struct ObservedRedirectProof {
    pub(super) model: SourceModel,
    pub(super) target_component: String,
    pub(super) report: Value,
}

pub(super) enum ObservedRedirectDecision {
    Proven(Box<ObservedRedirectProof>),
    Rejected(Value),
}

pub(super) fn observed_redirect_report(
    status: &str,
    reason: Option<&str>,
    requested_route: &str,
    target_route: Option<&str>,
    state_runs: Vec<Value>,
    context: &ProbeContext,
) -> Value {
    let mut report = json!({
        "status": status,
        "requestedRoute": requested_route,
        "stateCount": state_runs.len(),
        "states": state_runs,
        "bounds": {
            "maxStates": OBSERVED_REDIRECT_MAX_STATES,
            "perStateTimeoutMs": context.timeout.as_millis(),
            "perStateMemoryCapBytes": context.memory_cap_bytes,
        },
    });
    if let Some(reason) = reason {
        report["reason"] = json!(reason);
    }
    if let Some(target_route) = target_route {
        report["targetRoute"] = json!(target_route);
    }
    if status == "proven" {
        report["evidence"] = json!("observed-all-states");
    }
    report
}

fn observed_state_runnable(inputs: Option<&Value>, state: &str, default_state: &str) -> bool {
    if state == default_state {
        return true;
    }
    inputs
        .and_then(|inputs| inputs.get("states"))
        .and_then(Value::as_object)
        .and_then(|states| states.get(state))
        .and_then(crate::source_inputs::executable_state_material)
        .is_some()
}

fn observed_navigation_entry(
    state: &str,
    requested_route: &str,
    output: Option<&Value>,
    proof_failure: Option<&str>,
    base_url: &str,
) -> Value {
    let mut entry = json!({
        "state": state,
        "requestedRoute": requested_route,
    });
    if let Some(reason) = proof_failure {
        entry["proofFailure"] = json!(reason);
    }
    let Some(output) = output else {
        entry["outcome"] = json!("failed-before-settle");
        entry["reason"] = json!("no execution output");
        return entry;
    };
    if let Some(url) = output
        .get("settledUrl")
        .and_then(Value::as_str)
        .or_else(|| output.pointer("/location/href").and_then(Value::as_str))
    {
        entry["settledUrl"] = json!(url);
    }
    let failed = output.get("settled").and_then(Value::as_bool) != Some(true)
        || structured_runtime_failure(output).is_some();
    if failed {
        entry["outcome"] = json!("failed-before-settle");
        if !entry
            .as_object()
            .is_some_and(|entry| entry.contains_key("proofFailure"))
        {
            entry["reason"] = json!("execution did not settle without a fatal error");
        }
        return entry;
    }
    let Some(settled_url) = entry.get("settledUrl").and_then(Value::as_str) else {
        entry["outcome"] = json!("unknown");
        entry["reason"] = json!("settled execution has no final URL");
        return entry;
    };
    let (Ok(base), Ok(settled)) = (url::Url::parse(base_url), url::Url::parse(settled_url)) else {
        entry["outcome"] = json!("unknown");
        entry["reason"] = json!("settled URL could not be parsed");
        return entry;
    };
    if settled.origin() != base.origin() {
        entry["outcome"] = json!("cross-origin");
        entry["reason"] = json!("navigation left the executed origin");
        return entry;
    }
    let Some(route) = settled_route_from_execution(output) else {
        entry["outcome"] = json!("unknown");
        entry["reason"] = json!("settled execution has no route");
        return entry;
    };
    entry["settledRoute"] = json!(route);
    entry["outcome"] = json!(if route == requested_route {
        "stayed"
    } else {
        "navigated"
    });
    entry
}

fn observed_state_context(
    base: &ProbeContext,
    inputs: Option<&Value>,
    state: &str,
    default_state: &str,
    forced_language: Option<&str>,
) -> ProbeContext {
    let mut context = base.clone();
    let (_selected, mut worker_input) = worker_state(inputs, Some(state));
    if let (Some(source), Some(target)) = (base.state.as_object(), worker_input.as_object_mut()) {
        for key in [
            "_duiRecordedScripts",
            "_duiDeferredScripts",
            "_duiMappedDocument",
            "_duiAssetPrefix",
            "archivedRoute",
            "virtualClock",
            "canvasFrame",
            "media",
            "executionTime",
        ] {
            if let Some(value) = source.get(key) {
                target.insert(key.to_owned(), value.clone());
            }
        }
        if let Some(remote) = source
            .get("environment")
            .and_then(Value::as_object)
            .and_then(|environment| environment.get("remoteResources"))
            && let Some(environment) = target
                .entry("environment".to_owned())
                .or_insert_with(|| json!({}))
                .as_object_mut()
        {
            environment.insert("remoteResources".into(), remote.clone());
        }
        if let Some(language) = forced_language
            && let Some(environment) = target
                .entry("environment".to_owned())
                .or_insert_with(|| json!({}))
                .as_object_mut()
        {
            environment.insert("language".into(), json!(language));
        }
    }
    context.state = worker_input;
    context.session_evidence = None;
    context.default_state = state == default_state;
    context
}

#[allow(clippy::too_many_arguments)]
fn execute_observed_state(
    base: &ProbeContext,
    model: &SourceModel,
    component: &str,
    inputs: Option<&Value>,
    state: &str,
    default_state: &str,
    forced_language: Option<&str>,
    requested_route: &str,
) -> Value {
    let context = observed_state_context(base, inputs, state, default_state, forced_language);
    match execute_probe(&context, model, component, None, "observed-state-input") {
        Ok((output, _)) => {
            observed_navigation_entry(state, requested_route, Some(&output), None, &base.base_url)
        }
        Err(failure) => observed_navigation_entry(
            state,
            requested_route,
            failure.output.as_ref(),
            Some(&failure.reason),
            &base.base_url,
        ),
    }
}

/// Execute the generated redirect-recovery candidate as one state of the deterministic
/// set. The worker input is the default execution input plus the candidate material,
/// exactly the input session recovery would execute for it.
fn execute_observed_candidate(
    base: &ProbeContext,
    model: &SourceModel,
    component: &str,
    candidate: &SessionExecutionCandidate,
    requested_route: &str,
) -> Value {
    let context = context_with_execution(base, &candidate.material);
    match execute_probe(&context, model, component, None, "observed-state-input") {
        Ok((output, _)) => observed_navigation_entry(
            &candidate.name,
            requested_route,
            Some(&output),
            None,
            &base.base_url,
        ),
        Err(failure) => observed_navigation_entry(
            &candidate.name,
            requested_route,
            failure.output.as_ref(),
            Some(&failure.reason),
            &base.base_url,
        ),
    }
}

/// The generated session state execution recovery would construct for this navigation, or
/// the declared fixture it would select. That state is deterministic for the app — the
/// same model and the same default run always produce it — so it belongs to the route's
/// deterministic state set even though no archive entry names it.
fn observed_redirect_candidate(
    inputs: Option<&Value>,
    model: &SourceModel,
    component: &str,
    context: &ProbeContext,
    default_output: &Value,
) -> Option<SessionExecutionCandidate> {
    match redirected_fixture(inputs, model, component, context, default_output) {
        RedirectedFixtureSelection::One(candidate) => Some(candidate),
        RedirectedFixtureSelection::None => {
            redirected_observed_seed(model, component, context, default_output)
        }
        RedirectedFixtureSelection::Ambiguous => None,
    }
}

fn unavailable_observed_state(state: &str, requested_route: &str, reason: &str) -> Value {
    json!({
        "state": state,
        "requestedRoute": requested_route,
        "outcome": "unavailable",
        "reason": reason,
    })
}

/// Storage keys of one execution material whose seeded value shape no compiler proof
/// backs. Response resources never appear here: derived resource mocks exist only when
/// a response shape is proven, and unproven requests stay unresolved instead. Keys whose
/// shape is unproven seed opaque deterministic strings, so a gate rejecting them says
/// nothing about the values the application actually writes.
fn unproven_material_keys(model: &SourceModel, material: &Map<String, Value>) -> Vec<String> {
    let mut out = Vec::new();
    for (field, mechanism) in [
        (
            "storage",
            dui_core::source_model::SessionReadMechanism::LocalStorage,
        ),
        (
            "sessionStorage",
            dui_core::source_model::SessionReadMechanism::SessionStorage,
        ),
        (
            "cookies",
            dui_core::source_model::SessionReadMechanism::CookieStore,
        ),
    ] {
        if let Some(values) = material.get(field).and_then(Value::as_object) {
            for key in values.keys() {
                if !session_state::storage_key_shape_proven(model, mechanism, key) {
                    out.push(format!("{field}.{key}"));
                }
            }
        }
    }
    out.sort();
    out
}

/// The seeded inputs of one deterministic-set state whose value shape is unproven. A
/// declared fixture is the project's own evidence and always counts as proven; a
/// generated state or candidate counts only when every seeded key is backed by a
/// compiler shape proof. States without execution material seed nothing.
fn observed_state_unproven_inputs(
    model: &SourceModel,
    inputs: Option<&Value>,
    state: &str,
    candidate: Option<&SessionExecutionCandidate>,
) -> Vec<String> {
    if let Some(candidate) = candidate.filter(|candidate| candidate.name == state) {
        if candidate.source == "declared" {
            return Vec::new();
        }
        return unproven_material_keys(model, &candidate.material);
    }
    let Some(state_value) = inputs
        .and_then(|inputs| inputs.get("states"))
        .and_then(Value::as_object)
        .and_then(|states| states.get(state))
    else {
        return Vec::new();
    };
    let generated = state_value.get("generated").and_then(Value::as_bool) == Some(true);
    if !generated {
        return Vec::new();
    }
    let Some(material) = crate::source_inputs::executable_state_material(state_value) else {
        return Vec::new();
    };
    unproven_material_keys(model, material)
}

fn revise_model_for_observed_redirect(
    model: &SourceModel,
    component: &str,
    source_route: &str,
    target_route: &str,
) -> Result<(SourceModel, String), String> {
    let source_route = normalize_route_path(source_route);
    let target_route = normalize_route_path(target_route);
    if !concrete_route_path(&target_route) {
        return Err("target-not-concrete".into());
    }
    let Some(component_model) = model.components.iter().find(|entry| entry.id == component) else {
        return Err("source-component-missing".into());
    };
    let removed: BTreeSet<String> = model
        .screens
        .iter()
        .filter(|screen| {
            screen
                .route
                .as_deref()
                .is_some_and(|route| sm::normalize_route(route) == source_route.as_str())
        })
        .map(|screen| screen.id.clone())
        .collect();
    if removed.is_empty() {
        return Err("source-screen-missing".into());
    }
    let mut revised = model.clone();
    revised
        .screens
        .retain(|screen| !removed.contains(&screen.id));
    for edge in &mut revised.edges {
        if let sm::EdgeTarget::Screen { screen } = &edge.to
            && removed.contains(screen)
        {
            edge.to = sm::EdgeTarget::Route {
                route: source_route.clone(),
            };
        }
    }
    revised.redirect_edges.push(sm::RedirectEdge {
        id: format!("redirect:{source_route}"),
        from: source_route.clone(),
        to: sm::RedirectTarget::Route {
            route: target_route,
        },
        origin: sm::Origin::Syntax,
        evidence: "observed-all-states".into(),
        location: component_model.location.clone(),
    });
    revised.redirect_edges.sort_by(|a, b| a.id.cmp(&b.id));
    if let Err(errors) = sm::validate(&revised) {
        return Err(format!(
            "revised-model-invalid:{}",
            errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(";")
        ));
    }
    match sm::resolve_redirect(&revised, &source_route) {
        sm::RedirectResolution::Screen { screen, .. } => {
            let target_component = revised
                .screens
                .iter()
                .find(|entry| entry.id == screen)
                .map(|target_screen| target_screen.component.clone())
                .ok_or_else(|| "target-screen-missing".to_owned())?;
            Ok((revised, target_component))
        }
        sm::RedirectResolution::NotRedirect | sm::RedirectResolution::Unknown { .. } => {
            Err("target-screen-unknown".into())
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn prove_observed_redirect(
    context: &ProbeContext,
    model: &SourceModel,
    component: &str,
    requested_route: &str,
    inputs: Option<&Value>,
    default_state: &str,
    forced_language: Option<&str>,
    initial_output: Option<&Value>,
    initial_failure: Option<&str>,
) -> ObservedRedirectDecision {
    let requested_route = normalize_route_path(requested_route);
    let mut state_names =
        crate::source_inputs::deterministic_state_names_for_route(inputs, model, component);
    // The generated or fixture-selected session state execution recovery would run for
    // this navigation belongs to the deterministic state set: it is the same for the same
    // app and model, and it is exactly the state that separates a gate from an
    // unconditional navigation. When the archive already names it, the archive definition
    // is the state and the candidate adds nothing.
    let candidate = initial_output
        .and_then(|output| observed_redirect_candidate(inputs, model, component, context, output))
        .filter(|candidate| !state_names.contains(&candidate.name));
    if let Some(candidate) = &candidate {
        let position = state_names
            .iter()
            .position(|name| name.as_str() > candidate.name.as_str())
            .unwrap_or(state_names.len());
        state_names.insert(position.max(1), candidate.name.clone());
    }
    let runnable_count = state_names
        .iter()
        .filter(|state| {
            observed_state_runnable(inputs, state, default_state)
                || candidate
                    .as_ref()
                    .is_some_and(|candidate| candidate.name.as_str() == state.as_str())
        })
        .count();
    let insufficient = runnable_count < 2;
    let over_limit = state_names.len() > OBSERVED_REDIRECT_MAX_STATES;
    let mut states = Vec::new();
    for state in &state_names {
        if state == default_state {
            states.push(observed_navigation_entry(
                state,
                &requested_route,
                initial_output,
                initial_failure,
                &context.base_url,
            ));
        } else if let Some(candidate) = candidate
            .as_ref()
            .filter(|candidate| candidate.name == *state)
        {
            if insufficient || over_limit {
                states.push(unavailable_observed_state(
                    state,
                    &requested_route,
                    "not run because the state set cannot prove a redirect",
                ));
            } else {
                states.push(execute_observed_candidate(
                    context,
                    model,
                    component,
                    candidate,
                    &requested_route,
                ));
            }
        } else if !observed_state_runnable(inputs, state, default_state) {
            states.push(unavailable_observed_state(
                state,
                &requested_route,
                "the state supplies no execution environment",
            ));
        } else if insufficient || over_limit {
            states.push(unavailable_observed_state(
                state,
                &requested_route,
                "not run because the state set cannot prove a redirect",
            ));
        } else {
            states.push(execute_observed_state(
                context,
                model,
                component,
                inputs,
                state,
                default_state,
                forced_language,
                &requested_route,
            ));
        }
    }
    // A state counts toward "every state settles at the same target" only when every
    // seeded input in it has a proven value shape: a declared fixture, or a generated
    // value backed by a compiler shape proof. An unproven opaque seed failing the app's
    // own gate says nothing about the values the application actually writes, so the
    // proof must fail closed. The per-state entries still carry their outcomes.
    let mut unproven: Vec<(String, Vec<String>)> = Vec::new();
    for (index, state) in state_names.iter().enumerate() {
        let keys = observed_state_unproven_inputs(model, inputs, state, candidate.as_ref());
        if keys.is_empty() {
            continue;
        }
        if let Some(entry) = states.get_mut(index)
            && let Some(object) = entry.as_object_mut()
        {
            object.insert("unprovenInputs".into(), json!(keys));
        }
        unproven.push((state.clone(), keys));
    }
    let reject = |reason: &str, target: Option<&str>| {
        ObservedRedirectDecision::Rejected(observed_redirect_report(
            "rejected",
            Some(reason),
            &requested_route,
            target,
            states.clone(),
            context,
        ))
    };
    if over_limit {
        return reject("state-set-limit-exceeded", None);
    }
    if insufficient {
        return reject("single-runnable-state", None);
    }
    if let Some((state, keys)) = unproven.first()
        && let Some(key) = keys.first()
    {
        return reject(
            &format!("state-input-unproven: {state}: {key} has no proven value shape"),
            None,
        );
    }
    if states
        .iter()
        .any(|state| state.get("outcome").and_then(Value::as_str) == Some("unavailable"))
    {
        return reject("state-execution-unavailable", None);
    }
    if states.iter().any(|state| {
        matches!(
            state.get("outcome").and_then(Value::as_str),
            Some("failed-before-settle" | "cross-origin" | "unknown")
        )
    }) {
        return reject("state-failed-before-settling", None);
    }
    let routes: Vec<&str> = states
        .iter()
        .filter_map(|state| state.get("settledRoute").and_then(Value::as_str))
        .collect();
    let Some(first) = routes.first().copied() else {
        return reject("state-failed-before-settling", None);
    };
    if routes.len() != states.len() || routes.iter().any(|route| *route != first) {
        return reject("states-disagree", None);
    }
    let target = normalize_route_path(first);
    if target == requested_route {
        return reject("no-navigation-observed", Some(&target));
    }
    match revise_model_for_observed_redirect(model, component, &requested_route, &target) {
        Ok((revised, target_component)) => {
            let report = observed_redirect_report(
                "proven",
                None,
                &requested_route,
                Some(&target),
                states,
                context,
            );
            ObservedRedirectDecision::Proven(Box::new(ObservedRedirectProof {
                model: revised,
                target_component,
                report,
            }))
        }
        Err(reason) => reject(&reason, Some(&target)),
    }
}

pub(super) fn attach_observed_redirect_report(output: &mut Value, report: &Value) {
    output["observedRedirect"] = report.clone();
    if let Some(metrics) = output.get_mut("metrics").and_then(Value::as_object_mut) {
        metrics.insert("observedRedirect".into(), report.clone());
    }
}

/// When session recovery proves the screen of a route the default run left, the recovered
/// state stayed while the default state navigated, so the states already disagree and no
/// redirect edge can ever be recorded for the route. The all-states rule still requires
/// each state's settled route to be reported for that state. This builds that report after
/// the success: the default and recovered runs are reused, and the remaining applicable
/// archive states execute once each under the same per-run bounds, so the report names
/// every state of the route's deterministic state set.
pub(super) fn report_observed_gate_states(
    context: &ProbeContext,
    model: &SourceModel,
    component: &str,
    inputs: Option<&Value>,
    forced_language: Option<&str>,
    execution_output: &mut Value,
) {
    let Some(evidence) = execution_output.get("authenticatedSession").cloned() else {
        return;
    };
    if evidence.get("redirectRecovery").and_then(Value::as_bool) != Some(true) {
        return;
    }
    let Some(recovered_state) = evidence.get("state").and_then(Value::as_str) else {
        return;
    };
    let Some(requested_route) = route_from_url(&context.base_url)
        .or_else(|| {
            execution_output
                .pointer("/routeProvenance/expectedRoute")
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .map(|route| normalize_route_path(&route))
    else {
        return;
    };
    let default_state = inputs
        .and_then(|inputs| inputs.get("defaultState"))
        .and_then(Value::as_str)
        .unwrap_or("default")
        .to_owned();
    let mut state_names =
        crate::source_inputs::deterministic_state_names_for_route(inputs, model, component);
    let recovered_in_archive = state_names.iter().any(|name| name == recovered_state);
    if !recovered_in_archive {
        let position = state_names
            .iter()
            .position(|name| name.as_str() > recovered_state)
            .unwrap_or(state_names.len());
        state_names.insert(position.max(1), recovered_state.to_owned());
    }
    let bounded = state_names.len() <= OBSERVED_REDIRECT_MAX_STATES;
    let mut states = Vec::new();
    for state in &state_names {
        if *state == default_state {
            let mut entry = json!({
                "state": state,
                "requestedRoute": requested_route,
            });
            if let Some(url) = evidence.get("defaultSettledUrl").and_then(Value::as_str) {
                entry["settledUrl"] = json!(url);
            }
            if let Some(route) = evidence.get("defaultSettledRoute").and_then(Value::as_str) {
                entry["settledRoute"] = json!(route);
                entry["outcome"] = json!(if route == requested_route {
                    "stayed"
                } else {
                    "navigated"
                });
            } else {
                entry["outcome"] = json!("unknown");
                entry["reason"] = json!("the default run's settled route was not recorded");
            }
            states.push(entry);
        } else if state == recovered_state && !recovered_in_archive {
            states.push(observed_navigation_entry(
                state,
                &requested_route,
                Some(execution_output),
                None,
                &context.base_url,
            ));
        } else if !bounded {
            states.push(unavailable_observed_state(
                state,
                &requested_route,
                "not run because the state set exceeds the report bound",
            ));
        } else if !observed_state_runnable(inputs, state, &default_state) {
            states.push(unavailable_observed_state(
                state,
                &requested_route,
                "the state supplies no execution environment",
            ));
        } else {
            states.push(execute_observed_state(
                context,
                model,
                component,
                inputs,
                state,
                &default_state,
                forced_language,
                &requested_route,
            ));
        }
    }
    let report = observed_redirect_report(
        "rejected",
        Some("states-disagree"),
        &requested_route,
        None,
        states,
        context,
    );
    attach_observed_redirect_report(execution_output, &report);
}
