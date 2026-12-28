//! Owns showing a screen behind a login when nothing states what the application stores there.
//!
//! A state that supplies a key comes first, then the application's own sign-in form, then a sample.
//! The values of both are named as what they are wherever they appear. A sample is used only when the
//! runs prove that the application needs something under the key and not what: two different samples
//! have to end in the same page.

use super::{
    super::{
        evidence_values::record_evidence,
        probe_context::{ProbeContext, ProbeFailure, context_with_execution},
        request::PrepareModelRequest,
        routes::{route_from_url, settled_route_from_execution},
        runtime_rounds::hash_retry_context,
        session_evidence::attach_session_evidence,
        session_material::{needed_session_keys, observed_absent_storage_reads, states_supplying},
    },
    first_run::{FirstRun, execute_first},
    own_sign_in::{Outcome, SignIn, filled_form, last_sign_in, sign_in},
    plan::ExecutionPlan,
    session_values::{Origin, SessionValue, material_of, read_values, session_evidence, values_of},
};
use crate::{
    session_state::{SampleKey, sample_keys},
    source_inputs::sample_session_name,
};
use dui_core::source_model::SourceModel;
use serde_json::{Value, json};
use std::{collections::BTreeSet, thread};

/// The evidence that names the state with a sample session that a screen has.
const SESSION_STATES: &str = "sessionStates";
/// The runs that may be spent on finding the keys that open a screen.
const MAX_TRIALS: usize = 6;
/// Two texts that differ in their last character only, so that a page that shows its length, its
/// first letter or its case looks the same with both.
const SAMPLES: [&str; 2] = ["sample-1", "sample-2"];

/// The session that a run was given beside what the source states.
pub(super) enum Session {
    None,
    /// What the application stored when its form at this address was submitted.
    Own {
        form: String,
    },
    /// A sample under these keys.
    Sample(Vec<SampleKey>),
}

impl Session {
    pub(super) fn sample_keys(&self) -> &[SampleKey] {
        match self {
            Self::Sample(keys) => keys,
            Self::None | Self::Own { .. } => &[],
        }
    }
}

/// What a screen is drawn from, and the state with a session that it has.
pub(super) struct Chosen {
    pub(super) run: FirstRun,
    pub(super) offered: Option<String>,
    pub(super) session: Session,
    /// The built files that the session comes from.
    pub(super) files: BTreeSet<String>,
}

impl Chosen {
    pub(super) fn plain(run: FirstRun) -> Self {
        Self {
            run,
            offered: None,
            session: Session::None,
            files: BTreeSet::new(),
        }
    }

    /// The name of the state that the screen shows, for the states that belong to it.
    pub(super) fn state_name<'a>(&'a self, requested: Option<&'a str>) -> Option<&'a str> {
        match self.session {
            Session::None => requested,
            Session::Own { .. } | Session::Sample(_) => self.offered.as_deref(),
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
    let mut asked = None;
    let opened = output.and_then(|output| match search.own_session(output) {
        Ok(signed_in) => Some(signed_in),
        Err(reason) => {
            asked = reason;
            let (keys, sample) = search.sample_run(output)?;
            Some(search.offering(sample, Session::Sample(keys)))
        }
    });
    let Some(opened) = opened else {
        return match first {
            Ok(run) => Ok(Chosen::plain(search.behind_its_form(run))),
            Err(mut failure) => {
                if let Some(asked) = asked {
                    failure.reason = format!("{}; {asked}", failure.reason);
                }
                Err(failure)
            }
        };
    };
    if plan.shows_sample_session {
        return Ok(opened);
    }
    match first.or_else(|failure| search.signed_out_run().ok_or(failure)) {
        Ok(run) => Ok(search.offering(run, Session::None)),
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

    fn offering(&self, run: FirstRun, session: Session) -> Chosen {
        Chosen {
            offered: Some(self.name.clone()),
            session,
            ..Chosen::plain(run)
        }
    }

    /// The screen with a sample under `keys`, which an earlier search found. Without the sample
    /// the application went to `settled_url`.
    pub(super) fn reopened(&self, keys: Vec<SampleKey>, settled_url: &Value) -> Option<Chosen> {
        let samples = samples_of(&keys, SAMPLES[0]);
        let run = self.run_with(&samples).ok()?;
        let run = self.with_evidence(run, &samples, settled_url);
        Some(self.offering(run, Session::Sample(keys)))
    }

    /// Where the application goes without a session, beside the state with one.
    pub(super) fn signed_out(&self) -> Option<Chosen> {
        let run = self.signed_out_run()?;
        (!run.output["metrics"]["archiveDestination"].is_null())
            .then(|| self.offering(run, Session::None))
    }

    /// `run`, with the keys that its screen needs when it ended at a sign-in form instead.
    fn behind_its_form(&self, mut run: FirstRun) -> FirstRun {
        if !run.output["metrics"]["archiveDestination"].is_null() && shows_sign_in(&run.output) {
            let keys = needed_session_keys(self.model, &run.output);
            if !keys.is_empty() {
                run.output["metrics"]["needsSession"] = json!(keys);
            }
        }
        run
    }

    /// The page at `route`, where the application went from this address before.
    pub(super) fn forwarded_to(&self, route: &str) -> Option<Chosen> {
        // One screen that is asked for alone is never answered with another page.
        let run = self
            .plan
            .context
            .archive_navigation
            .then(|| self.signed_out_run())??;
        (run.output["metrics"]["archiveDestination"] == route && !shows_sign_in(&run.output))
            .then(|| Chosen::plain(run))
    }

    /// The screen after signing in with the form that the run with `output` ended at, or what the
    /// sign-in asked for.
    fn own_session(&self, output: &Value) -> Result<Chosen, Option<String>> {
        let form = filled_form(output).ok_or(None)?;
        let needed = needed_session_keys(self.model, output);
        if !self.takes_a_session() || !states_supplying(self.request.inputs, &needed).is_empty() {
            return Err(None);
        }
        self.signed_in(form)
    }

    /// The screen after signing in with the application's form at `form`.
    pub(super) fn signed_in(&self, form: &str) -> Result<Chosen, Option<String>> {
        let Some(last) = last_sign_in(&self.context, form) else {
            return self.opened_by_sign_in(sign_in(&self.context, form).ok_or(None)?, form);
        };
        if last.is_current(&self.context) {
            return self.opened_by_sign_in(last, form);
        }
        // Something that the sign-in was made of changed. The form is submitted again, and
        // the screen opens meanwhile with what it stored before. That counts only when the
        // form stores the same again.
        thread::scope(|scope| {
            let again = scope.spawn(|| sign_in(&self.context, form));
            let ahead = self.opened_by_sign_in(last.clone(), form);
            let now = again.join().ok().flatten().ok_or(None)?;
            if !now.gives_the_same_as(&last) {
                return self.opened_by_sign_in(now, form);
            }
            ahead.map(|mut chosen| {
                chosen.files = now.files.into_keys().collect();
                chosen
            })
        })
    }

    /// The screen with what `done`, a sign-in with the form at `form`, stored.
    fn opened_by_sign_in(&self, done: SignIn, form: &str) -> Result<Chosen, Option<String>> {
        let SignIn {
            page,
            outcome,
            files,
            ..
        } = done;
        let stored = match outcome {
            Outcome::Stored(stored) => stored,
            Outcome::AsksBackend(asked) => {
                let asked = asked.join(", ");
                return Err(Some(format!(
                    "the sign-in at {page} asks a backend ({asked})"
                )));
            }
            Outcome::Nothing => return Err(None),
        };
        let values = values_of(&stored, &page);
        let run = self.run_with(&values).map_err(|_| None)?;
        // A screen that reads nothing of it is not open because of it.
        if read_values(&values, &run.output).next().is_none() {
            return Err(None);
        }
        let run = self.with_evidence(run, &values, &json!(form));
        let mut chosen = self.offering(
            run,
            Session::Own {
                form: form.to_owned(),
            },
        );
        chosen.files.extend(files.into_keys());
        Ok(chosen)
    }

    /// `run` with what it says about its session. Without one the application went to `settled_url`.
    fn with_evidence(
        &self,
        mut run: FirstRun,
        values: &[SessionValue],
        settled_url: &Value,
    ) -> FirstRun {
        let settled = settled_url.as_str().and_then(route_from_url);
        let origin = Origin {
            state: &self.name,
            settled_url,
            redirected: settled.is_some() && settled != self.plan.requested_route(),
            settled,
        };
        let evidence = session_evidence(
            &origin,
            values,
            &run.output,
            run.active.session_evidence.as_ref(),
        );
        attach_session_evidence(&mut run.output, &evidence);
        run.active.session_evidence = Some(evidence);
        run
    }

    /// Whether a run of this document can differ with what a browser stores.
    fn takes_a_session(&self) -> bool {
        !self.context.static_document && self.context.redirect.is_none()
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
        if !self.takes_a_session() {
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
        let other = self.run_with(&samples_of(&keys, SAMPLES[1])).ok()?;
        if page_without_sample(&run.output, SAMPLES[0])
            != page_without_sample(&other.output, SAMPLES[1])
        {
            return None;
        }
        let samples = samples_of(&keys, SAMPLES[0]);
        let run = self.with_evidence(run, &samples, &output["settledUrl"]);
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
            let output = match self.run_with(&samples_of(&keys, SAMPLES[0])) {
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

    fn run_with(&self, values: &[SessionValue]) -> Result<FirstRun, ProbeFailure> {
        // An explicit generated state can include a response variant such
        // as @empty. Automatic selection only names the new session here.
        let state = if self.request.state.is_some() {
            &self.plan.selected_state
        } else {
            &self.name
        };
        let mut context = context_with_execution(&self.context, &material_of(values), state);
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
}

/// Whether a run ended at a form that asks who the user is.
pub(super) fn shows_sign_in(output: &Value) -> bool {
    output["signIn"].is_object()
}

fn samples_of(keys: &[SampleKey], sample: &str) -> Vec<SessionValue> {
    keys.iter()
        .map(|key| SessionValue::sample(key, sample))
        .collect()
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
