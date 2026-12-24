//! Owns showing a screen behind a login when nothing states what the application stores there.
//!
//! The stored values are samples and are named as such wherever they appear. A sample is used only
//! when the runs prove that the application needs something under the key and not what: two
//! different samples have to end in the same page. A state that supplies a key comes first.

use super::{
    super::{
        evidence_values::record_evidence,
        probe_context::{ProbeContext, ProbeFailure, context_with_execution},
        request::PrepareModelRequest,
        routes::settled_route_from_execution,
        runtime_rounds::hash_retry_context,
        session_evidence::attach_session_evidence,
        session_material::{needed_session_keys, observed_absent_storage_reads, states_supplying},
    },
    first_run::{FirstRun, execute_first},
    plan::ExecutionPlan,
};
use crate::{
    session_state::{SampleKey, sample_keys},
    source_inputs::sample_session_name,
};
use dui_core::source_model::SourceModel;
use serde_json::{Map, Value, json};

/// The evidence that names the state with a sample session that a screen has.
const SESSION_STATES: &str = "sessionStates";
/// The runs that may be spent on finding the keys that open a screen.
const MAX_TRIALS: usize = 6;
/// Two texts that differ in their last character only, so that a page that shows its length, its
/// first letter or its case looks the same with both.
const SAMPLES: [&str; 2] = ["sample-1", "sample-2"];

/// What a screen is drawn from, and the state with a sample session that it has.
pub(super) struct Chosen {
    pub(super) run: FirstRun,
    pub(super) offered: Option<String>,
    /// The keys that hold a sample in this run.
    pub(super) keys: Vec<SampleKey>,
}

impl Chosen {
    pub(super) fn plain(run: FirstRun) -> Self {
        Self {
            run,
            offered: None,
            keys: Vec::new(),
        }
    }

    /// The name of the state that the screen shows, for the states that belong to it.
    pub(super) fn state_name<'a>(&'a self, requested: Option<&'a str>) -> Option<&'a str> {
        match self.run.active.session_evidence.as_ref() {
            Some(evidence) if evidence["source"] == "sample" => self.offered.as_deref(),
            Some(_) | None => requested,
        }
    }
}

pub(super) fn record_session_states(output: &mut Value, offered: Option<&str>) {
    if let Some(name) = offered {
        record_evidence(output, SESSION_STATES, json!([name]));
    }
}

/// Decides what a screen shows once its plan ran: the screen itself, the screen with a sample
/// session, or, in a state that was named, where the application goes without one.
pub(super) fn choose_run(
    model: &SourceModel,
    request: &PrepareModelRequest<'_>,
    plan: &ExecutionPlan,
    first: Result<FirstRun, ProbeFailure>,
) -> Result<Chosen, ProbeFailure> {
    let output = match &first {
        Ok(run) if run.output["metrics"]["archiveDestination"].is_null() => None,
        Ok(run) => Some(&run.output),
        Err(failure) => failure.output.as_ref(),
    };
    let context = output
        .filter(|_| plan.detect_hash_routing)
        .and_then(|output| hash_retry_context(&plan.context, output))
        .unwrap_or_else(|| plan.context.clone());
    let search = Search::new(model, request, plan, context);
    let Some((keys, sample)) = output.and_then(|output| search.sample_run(output)) else {
        return first.map(Chosen::plain);
    };
    if plan.shows_sample_session {
        return Ok(search.offering(sample, keys));
    }
    match first.or_else(|failure| search.signed_out_run().ok_or(failure)) {
        Ok(run) => Ok(search.offering(run, Vec::new())),
        Err(mut failure) => {
            failure.evidence.get_or_insert_with(|| json!({}))[SESSION_STATES] =
                json!([search.name]);
            Err(failure)
        }
    }
}

pub(super) struct Search<'a> {
    model: &'a SourceModel,
    request: &'a PrepareModelRequest<'a>,
    plan: &'a ExecutionPlan,
    /// Where the runs open the screen: behind the hash when the run without a session showed that
    /// the application keeps its routes there. With a session it can draw its start page at the
    /// plain address and say nothing about it.
    pub(super) context: ProbeContext,
    /// The name of the state with the sample session.
    name: String,
}

impl<'a> Search<'a> {
    pub(super) fn new(
        model: &'a SourceModel,
        request: &'a PrepareModelRequest<'a>,
        plan: &'a ExecutionPlan,
        context: ProbeContext,
    ) -> Self {
        Self {
            model,
            request,
            plan,
            context,
            name: sample_session_name(request.state.unwrap_or("default")),
        }
    }

    fn offering(&self, run: FirstRun, keys: Vec<SampleKey>) -> Chosen {
        Chosen {
            run,
            offered: Some(self.name.clone()),
            keys,
        }
    }

    /// The screen with a sample under `keys`, which an earlier search found. Without the sample
    /// the application went to `settled_url`.
    pub(super) fn reopened(&self, keys: Vec<SampleKey>, settled_url: &Value) -> Option<Chosen> {
        let run = self.run_with(&keys, SAMPLES[0]).ok()?;
        let settled = json!({ "settledUrl": settled_url });
        Some(self.offering(self.with_evidence(run, &keys, &settled), keys))
    }

    /// Where the application goes without a session, beside the state with a sample.
    pub(super) fn signed_out(&self) -> Option<Chosen> {
        let run = self.signed_out_run()?;
        (!run.output["metrics"]["archiveDestination"].is_null())
            .then(|| self.offering(run, Vec::new()))
    }

    /// `run` with what it says about its sample. `signed_out` is the run without one.
    fn with_evidence(&self, mut run: FirstRun, keys: &[SampleKey], signed_out: &Value) -> FirstRun {
        let evidence = self.evidence(keys, signed_out, run.active.session_evidence.as_ref());
        attach_session_evidence(&mut run.output, &evidence);
        run.active.session_evidence = Some(evidence);
        run
    }

    /// The keys without which the run with `output` did not reach its screen, and that a sample
    /// can answer.
    fn missing_keys(&self, output: &Value) -> Vec<SampleKey> {
        let needed = needed_session_keys(self.model, output);
        if !states_supplying(self.request.inputs, &needed).is_empty() {
            return Vec::new();
        }
        sample_keys(self.model, &observed_absent_storage_reads(output))
    }

    /// The screen with samples, when two different ones end in the same page.
    fn sample_run(&self, output: &Value) -> Option<(Vec<SampleKey>, FirstRun)> {
        let context = &self.context;
        if context.static_document || context.redirect.is_some() {
            return None;
        }
        let keys = self.missing_keys(output);
        let alone = keys.iter().filter(|_| keys.len() > 1).cloned();
        let mut attempts: Vec<Vec<SampleKey>> = alone.map(|key| vec![key]).collect();
        attempts.push(keys);
        let mut trials = MAX_TRIALS;
        let (keys, run) = attempts
            .into_iter()
            .find_map(|keys| self.opened_by(keys, &mut trials))?;
        let other = self.run_with(&keys, SAMPLES[1]).ok()?;
        if page_without_sample(&run.output, SAMPLES[0])
            != page_without_sample(&other.output, SAMPLES[1])
        {
            return None;
        }
        let run = self.with_evidence(run, &keys, output);
        Some((keys, run))
    }

    /// Runs the screen with a sample under `keys` and under what it then asks for as well.
    fn opened_by(
        &self,
        mut keys: Vec<SampleKey>,
        trials: &mut usize,
    ) -> Option<(Vec<SampleKey>, FirstRun)> {
        while !keys.is_empty() && *trials > 0 {
            *trials -= 1;
            let output = match self.run_with(&keys, SAMPLES[0]) {
                Ok(run) => return Some((keys, run)),
                Err(failure) => failure.output?,
            };
            let more = self.missing_keys(&output);
            let known = keys.len();
            keys.extend(
                more.into_iter()
                    .filter(|key| !keys.contains(key))
                    .collect::<Vec<_>>(),
            );
            if keys.len() == known {
                return None;
            }
        }
        None
    }

    fn run_with(&self, keys: &[SampleKey], sample: &str) -> Result<FirstRun, ProbeFailure> {
        let mut material = Map::new();
        for key in keys {
            insert(&mut material, key, json!(sample));
        }
        let mut context = context_with_execution(&self.context, &material);
        context.archive_navigation = false;
        execute_first(self.model, self.request, self.plan, &context)
    }

    /// The screen of the model that the application goes to without a session.
    fn signed_out_run(&self) -> Option<FirstRun> {
        let context = ProbeContext {
            archive_navigation: true,
            ..self.context.clone()
        };
        execute_first(self.model, self.request, self.plan, &context).ok()
    }

    /// What the runs say about the sample, beside the session that the source itself states.
    fn evidence(&self, keys: &[SampleKey], output: &Value, stated: Option<&Value>) -> Value {
        let settled = settled_route_from_execution(output);
        let mut evidence = json!({
            "state": self.name,
            "source": "sample",
            "gate": "behavioral: the screen opens once the application finds something under the keys",
            "redirectRecovery": settled.is_some() && settled != self.plan.requested_route(),
            "keys": {"storage": [], "sessionStorage": [], "cookies": [], "resources": []},
            "keySources": {},
            "provenance": {},
            "mockValues": [],
            "unresolvedRequests": [],
            "runtimeObservedKeys": [],
            "runtimeSeedingRounds": 0,
            "defaultSettledUrl": output["settledUrl"],
            "defaultSettledRoute": settled,
        });
        for (name, value) in stated.and_then(Value::as_object).into_iter().flatten() {
            if matches!(
                name.as_str(),
                "keys" | "keySources" | "provenance" | "mockValues"
            ) {
                evidence[name] = value.clone();
            }
        }
        for key in keys {
            let provenance = format!(
                "mock: sample session, made by dui, for the key read at {}",
                key.read_at
            );
            if let Some(names) = evidence["keys"][key.store].as_array_mut() {
                names.push(json!(key.key));
            }
            evidence["keySources"][key.name()] = json!("sample");
            if let Some(all) = evidence["provenance"].as_object_mut() {
                insert(all, key, json!(provenance));
            }
            if let Some(values) = evidence["mockValues"].as_array_mut() {
                values.push(json!({
                    "expression": format!("execution.{}", key.name()),
                    "value": SAMPLES[0],
                    "provenance": provenance,
                }));
            }
        }
        evidence
    }
}

/// Puts a value under the store of a key.
fn insert(stores: &mut Map<String, Value>, key: &SampleKey, value: Value) {
    let store = stores.entry(key.store).or_insert_with(|| json!({}));
    if let Some(store) = store.as_object_mut() {
        store.insert(key.key.clone(), value);
    }
}

/// The page a run ended in, without the text of the sample itself.
fn page_without_sample(output: &Value, sample: &str) -> (String, Option<String>) {
    let tree = output["tree"].to_string().replace(sample, "");
    (tree, settled_route_from_execution(output))
}

#[cfg(test)]
mod tests {
    use super::{SAMPLES, page_without_sample};
    use serde_json::json;

    #[test]
    fn a_page_may_show_the_sample_but_not_depend_on_it() {
        let page = |sample: &str, items: usize| {
            json!({"location":{"href":"https://dui.local/orders"},
                "tree":{"text":format!("Hello {sample}"),"items":items}})
        };
        let same = |left: usize, right: usize| {
            page_without_sample(&page(SAMPLES[0], left), SAMPLES[0])
                == page_without_sample(&page(SAMPLES[1], right), SAMPLES[1])
        };
        assert!(same(3, 3));
        assert!(!same(3, 4));
    }
}
