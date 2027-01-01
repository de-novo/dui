//! Owns proving and reporting a redirect that only execution reveals.

use super::{
    evidence_values::record_evidence,
    probe::{execute_probe, structured_runtime_failure},
    probe_context::{ProbeContext, context_with_execution},
    replay_page::opened_address,
    routes::{
        concrete_route_path, normalize_route_path, route_from_url, settled_route_from_execution,
    },
    selected_state::worker_state,
    session_material::{SessionExecutionCandidate, needed_session_keys, states_supplying},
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
    let opened = opened_address(output);
    if let Some(url) = opened
        .get("settledUrl")
        .and_then(Value::as_str)
        .or_else(|| opened.pointer("/location/href").and_then(Value::as_str))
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
    let Some(route) = settled_route_from_execution(opened) else {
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
            "_duiPublicFolder",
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

/// The route whose states are executed to see where each of them settles.
pub(super) struct ObservedRoute<'a> {
    pub(super) context: &'a ProbeContext,
    pub(super) model: &'a SourceModel,
    pub(super) component: &'a str,
    pub(super) inputs: Option<&'a Value>,
    pub(super) default_state: &'a str,
    pub(super) forced_language: Option<&'a str>,
    /// The requested route, normalized.
    pub(super) requested: String,
}

impl ObservedRoute<'_> {
    fn navigation(
        &self,
        state: &str,
        output: Option<&Value>,
        proof_failure: Option<&str>,
    ) -> Value {
        observed_navigation_entry(
            state,
            &self.requested,
            output,
            proof_failure,
            &self.context.base_url,
        )
    }

    fn unavailable(&self, state: &str, reason: &str) -> Value {
        json!({
            "state": state,
            "requestedRoute": self.requested,
            "outcome": "unavailable",
            "reason": reason,
        })
    }

    fn runnable(&self, state: &str) -> bool {
        observed_state_runnable(self.inputs, state, self.default_state)
    }

    fn execute(&self, state: &str) -> Value {
        let context = observed_state_context(
            self.context,
            self.inputs,
            state,
            self.default_state,
            self.forced_language,
        );
        self.execute_in(&context, state)
    }

    /// Execute the generated redirect-recovery candidate as one state of the deterministic
    /// set. The worker input is the default execution input plus the candidate material,
    /// exactly the input session recovery would execute for it.
    fn execute_candidate(&self, candidate: &SessionExecutionCandidate) -> Value {
        let context = context_with_execution(self.context, &candidate.material, &candidate.name);
        self.execute_in(&context, &candidate.name)
    }

    fn execute_in(&self, context: &ProbeContext, state: &str) -> Value {
        match execute_probe(
            context,
            self.model,
            self.component,
            None,
            "observed-state-input",
        ) {
            Ok((output, _)) => self.navigation(state, Some(&output), None),
            Err(failure) => self.navigation(state, failure.output.as_ref(), Some(&failure.reason)),
        }
    }

    /// The names of the route's deterministic states, the default one first.
    fn state_names(&self) -> Vec<String> {
        crate::source_inputs::deterministic_state_names_for_route(
            self.inputs,
            self.model,
            self.component,
        )
    }
}

/// Adds a state in name order, but never before the default one.
fn insert_state_name(names: &mut Vec<String>, name: &str) {
    let position = names
        .iter()
        .position(|other| other.as_str() > name)
        .unwrap_or(names.len());
    names.insert(position.max(1), name.to_owned());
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

/// Storage keys of one execution material whose seeded value shape no compiler proof
/// backs. Response resources never appear here: derived resource mocks exist only when
/// a response shape is proven, and unproven requests stay unresolved instead. A gate that
/// rejects a value without a proof says nothing about the values the application actually
/// writes.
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

/// The link leads to the address it holds, or to the route of the screen that is gone.
fn lead_to_route(edge: &mut sm::Edge, route: &str) {
    let address = edge.address.take();
    let route =
        (address.filter(|address| address.starts_with('/'))).unwrap_or_else(|| route.to_owned());
    edge.to = sm::EdgeTarget::Route { route };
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
            lead_to_route(edge, &source_route);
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

/// The states of the route in name order, and the candidate among them that no archive names.
///
/// The generated or fixture-selected session state execution recovery would run for this
/// navigation belongs to the deterministic state set: it is the same for the same app and
/// model, and it is exactly the state that separates a gate from an unconditional
/// navigation. When the archive already names it, the archive definition is the state and the
/// candidate adds nothing.
fn states_with_candidate(
    route: &ObservedRoute<'_>,
    initial_output: Option<&Value>,
) -> (Vec<String>, Option<SessionExecutionCandidate>) {
    let mut names = route.state_names();
    let candidate = initial_output
        .and_then(|output| {
            observed_redirect_candidate(
                route.inputs,
                route.model,
                route.component,
                route.context,
                output,
            )
        })
        .filter(|candidate| !names.contains(&candidate.name));
    if let Some(candidate) = &candidate {
        insert_state_name(&mut names, &candidate.name);
    }
    (names, candidate)
}

/// Adds the unproven inputs of each state to its entry and returns those of the first state
/// that has any.
///
/// A state counts toward "every state settles at the same target" only when every seeded
/// input in it has a proven value shape: a declared fixture, or a generated value backed by a
/// compiler shape proof. An unproven opaque seed failing the app's own gate says nothing about
/// the values the application actually writes, so the proof must fail closed. The per-state
/// entries still carry their outcomes.
fn note_unproven_inputs(
    route: &ObservedRoute<'_>,
    names: &[String],
    candidate: Option<&SessionExecutionCandidate>,
    states: &mut [Value],
) -> Option<(String, String)> {
    let mut first = None;
    for (state, entry) in names.iter().zip(states) {
        let keys = observed_state_unproven_inputs(route.model, route.inputs, state, candidate);
        let Some(key) = keys.first() else {
            continue;
        };
        first.get_or_insert_with(|| (state.clone(), key.clone()));
        if let Some(object) = entry.as_object_mut() {
            object.insert("unprovenInputs".into(), json!(keys));
        }
    }
    first
}

/// The one route at which every state settled, or why there is none.
fn common_settled_route(states: &[Value]) -> Result<String, &'static str> {
    fn outcome(state: &Value) -> Option<&str> {
        state.get("outcome").and_then(Value::as_str)
    }
    if (states.iter()).any(|state| outcome(state) == Some("unavailable")) {
        return Err("state-execution-unavailable");
    }
    if states.iter().any(|state| {
        matches!(
            outcome(state),
            Some("failed-before-settle" | "cross-origin" | "unknown")
        )
    }) {
        return Err("state-failed-before-settling");
    }
    let routes: Vec<&str> = states
        .iter()
        .filter_map(|state| state.get("settledRoute").and_then(Value::as_str))
        .collect();
    let Some(first) = routes.first().copied() else {
        return Err("state-failed-before-settling");
    };
    if routes.len() != states.len() || routes.iter().any(|route| *route != first) {
        return Err("states-disagree");
    }
    Ok(normalize_route_path(first))
}

/// The stored values that the default run looked for and that nothing states, unless the project
/// declares a state with one of them. No state shows what the route does with the others, so
/// the states that exist cannot prove that it always redirects.
fn undeclared_session_keys(route: &ObservedRoute<'_>, output: &Value) -> Vec<String> {
    let keys = needed_session_keys(route.model, output);
    if states_supplying(route.inputs, &keys).is_empty() {
        keys
    } else {
        Vec::new()
    }
}

pub(super) fn prove_observed_redirect(
    route: &ObservedRoute<'_>,
    initial_output: Option<&Value>,
    initial_failure: Option<&str>,
) -> ObservedRedirectDecision {
    let (names, candidate) = states_with_candidate(route, initial_output);
    let candidate_named = |state: &str| {
        candidate
            .as_ref()
            .filter(|candidate| candidate.name == state)
    };
    let runnable_count = names
        .iter()
        .filter(|state| route.runnable(state) || candidate_named(state).is_some())
        .count();
    let insufficient = runnable_count < 2;
    let over_limit = names.len() > OBSERVED_REDIRECT_MAX_STATES;
    let run = |state: &String| {
        let named = candidate_named(state);
        if state == route.default_state {
            route.navigation(state, initial_output, initial_failure)
        } else if named.is_none() && !route.runnable(state) {
            route.unavailable(state, "the state supplies no execution environment")
        } else if insufficient || over_limit {
            route.unavailable(
                state,
                "not run because the state set cannot prove a redirect",
            )
        } else if let Some(candidate) = named {
            route.execute_candidate(candidate)
        } else {
            route.execute(state)
        }
    };
    let mut states: Vec<Value> = names.iter().map(run).collect();
    let unproven = note_unproven_inputs(route, &names, candidate.as_ref(), &mut states);
    let needed = initial_output
        .map(|output| undeclared_session_keys(route, output))
        .unwrap_or_default();
    let settled = if over_limit {
        Err("state-set-limit-exceeded".to_owned())
    } else if let Some((state, key)) = unproven {
        Err(format!(
            "state-input-unproven: {state}: {key} has no proven value shape"
        ))
    } else if !needed.is_empty() {
        Err(format!(
            "needs-session: nothing states what {} holds",
            needed.join(", ")
        ))
    } else if insufficient {
        Err("single-runnable-state".to_owned())
    } else {
        common_settled_route(&states).map_err(str::to_owned)
    };
    let report = |status: &str, reason: Option<&str>, target: Option<&str>| {
        observed_redirect_report(
            status,
            reason,
            &route.requested,
            target,
            states,
            route.context,
        )
    };
    let target = match settled {
        Ok(target) => target,
        Err(reason) => {
            return ObservedRedirectDecision::Rejected(report("rejected", Some(&reason), None));
        }
    };
    let revised = if target == route.requested {
        Err("no-navigation-observed".to_owned())
    } else {
        revise_model_for_observed_redirect(route.model, route.component, &route.requested, &target)
    };
    match revised {
        Ok((model, target_component)) => {
            ObservedRedirectDecision::Proven(Box::new(ObservedRedirectProof {
                model,
                target_component,
                report: report("proven", None, Some(&target)),
            }))
        }
        Err(reason) => {
            ObservedRedirectDecision::Rejected(report("rejected", Some(&reason), Some(&target)))
        }
    }
}

pub(super) fn attach_observed_redirect_report(output: &mut Value, report: &Value) {
    record_evidence(output, "observedRedirect", report.clone());
}

/// Where the default run settled, as session recovery recorded it.
fn recorded_default_navigation(route: &ObservedRoute<'_>, evidence: &Value) -> Value {
    let mut entry = json!({
        "state": route.default_state,
        "requestedRoute": route.requested,
    });
    if let Some(url) = evidence.get("defaultSettledUrl").and_then(Value::as_str) {
        entry["settledUrl"] = json!(url);
    }
    if let Some(settled) = evidence.get("defaultSettledRoute").and_then(Value::as_str) {
        entry["settledRoute"] = json!(settled);
        entry["outcome"] = json!(if settled == route.requested {
            "stayed"
        } else {
            "navigated"
        });
    } else {
        entry["outcome"] = json!("unknown");
        entry["reason"] = json!("the default run's settled route was not recorded");
    }
    entry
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
    let Some(requested) = route_from_url(&context.base_url).or_else(|| {
        execution_output
            .pointer("/routeProvenance/expectedRoute")
            .and_then(Value::as_str)
            .map(str::to_owned)
    }) else {
        return;
    };
    let route = ObservedRoute {
        context,
        model,
        component,
        inputs,
        default_state: inputs
            .and_then(|inputs| inputs.get("defaultState"))
            .and_then(Value::as_str)
            .unwrap_or("default"),
        forced_language,
        requested: normalize_route_path(&requested),
    };
    let mut names = route.state_names();
    let recovered_in_archive = names.iter().any(|name| name == recovered_state);
    if !recovered_in_archive {
        insert_state_name(&mut names, recovered_state);
    }
    let bounded = names.len() <= OBSERVED_REDIRECT_MAX_STATES;
    let run = |state: &String| {
        if state == route.default_state {
            recorded_default_navigation(&route, &evidence)
        } else if state == recovered_state && !recovered_in_archive {
            route.navigation(state, Some(execution_output), None)
        } else if !bounded {
            route.unavailable(
                state,
                "not run because the state set exceeds the report bound",
            )
        } else if !route.runnable(state) {
            route.unavailable(state, "the state supplies no execution environment")
        } else {
            route.execute(state)
        }
    };
    let states = names.iter().map(run).collect();
    let report = observed_redirect_report(
        "rejected",
        Some("states-disagree"),
        &route.requested,
        None,
        states,
        context,
    );
    attach_observed_redirect_report(execution_output, &report);
}

#[cfg(test)]
mod tests {
    use super::{lead_to_route, sm};
    use serde_json::json;

    #[test]
    fn a_link_to_a_screen_that_is_gone_keeps_its_address() {
        for (address, route) in [
            (Some("/orders?tab=a"), "/orders?tab=a"),
            (Some("#/orders"), "/orders"),
            (None, "/orders"),
        ] {
            let mut edge: sm::Edge = serde_json::from_value(json!({
                "id": "link", "from": "node", "kind": "link", "origin": "syntax",
                "to": {"kind": "screen", "screen": "route:/orders"}, "address": address,
                "location": {"file": "app.tsx", "line": 1, "column": 1, "start": 0, "end": 0}
            }))
            .expect("an edge");
            lead_to_route(&mut edge, "/orders");
            assert_eq!(json!(edge.to), json!({"kind": "route", "route": route}));
            assert_eq!(edge.address, None);
        }
    }
}
