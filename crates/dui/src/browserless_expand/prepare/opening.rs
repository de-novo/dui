//! Owns what the last execution of a screen learned about opening it: whether its route is behind
//! the hash, which stored keys it needs and which outside files it reads. The next execution, after
//! a save for example, starts with that and runs once where finding it out took two runs or more.
//!
//! What is remembered is only where to start. The run has to prove the screen as every run does,
//! and to ask for the same keys and the same part of its address; otherwise everything is found
//! out again.

use super::{
    super::{
        probe_context::{ProbeContext, ProbeFailure},
        request::PrepareModelRequest,
        routes::observed_routing_mode_from_output,
        runtime_rounds::{context_with_hash_route, context_with_runtime_resource_intake},
        session_material::observed_storage_reads,
    },
    cache_file,
    first_run::execute_first,
    kept_answers::StartingAnswers,
    opened_before,
    plan::ExecutionPlan,
    session_search::{Chosen, Search, Session, choose_run, shows_sign_in},
};
use crate::{
    remote_resources::{OutsideFile, exceeds_bounds, held_outside_files, outside_files_read},
    session_state::SampleKey,
};
use dui_core::source_model::SourceModel;
use dui_render_browserless::budget::resource_limit_of;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{path::PathBuf, sync::Arc};

/// Changes when the meaning of an entry does.
const FOLDER: &str = "screen-openings/v1";

#[derive(Debug, Deserialize, Eq, PartialEq, Serialize)]
enum Shown {
    /// The screen that was asked for, with nothing added.
    Screen,
    /// The screen with a sample under `keys`. Without it the application went to `settled_url`.
    Sample {
        keys: Vec<(String, String)>,
        settled_url: Value,
    },
    /// The screen after signing in with the application's form at `form`.
    SignedIn { form: String },
    /// The screen that the application goes to without a session.
    SignedOut,
    /// Another page, where the application goes from this address.
    Elsewhere { route: String },
}

#[derive(Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(super) struct Opening {
    behind_hash: bool,
    shown: Shown,
    /// Pictures and the like of other addresses, which are asked for only while the page runs.
    #[serde(default)]
    outside_files: Vec<OutsideFile>,
}

impl Opening {
    fn of(plan: &ExecutionPlan, chosen: &Chosen) -> Self {
        let evidence = chosen.run.active.session_evidence.as_ref();
        let settled_url = evidence.map_or(Value::Null, |all| all["defaultSettledUrl"].clone());
        let shown = match &chosen.session {
            Session::Sample(keys) => Shown::Sample {
                keys: keys
                    .iter()
                    .map(|key| (key.store.to_owned(), key.key.clone()))
                    .collect(),
                settled_url,
            },
            Session::Own { form } => Shown::SignedIn { form: form.clone() },
            Session::None if chosen.offered.is_some() => Shown::SignedOut,
            Session::None => match chosen.run.output["metrics"]["archiveDestination"].as_str() {
                Some(route) if !shows_sign_in(&chosen.run.output) => Shown::Elsewhere {
                    route: route.to_owned(),
                },
                _ => Shown::Screen,
            },
        };
        Self {
            behind_hash: is_behind_hash(&chosen.run.active) && !is_behind_hash(&plan.context),
            shown,
            outside_files: outside_files_of(chosen),
        }
    }

    /// Whether the plan itself would start in the same way.
    fn is_plain(&self) -> bool {
        !self.behind_hash && self.shown == Shown::Screen && self.outside_files.is_empty()
    }

    fn keep(&self, place: &PathBuf) {
        if self.is_plain() {
            // Nothing to remember; an entry of an earlier version of the application goes.
            cache_file::remove(place);
        } else {
            cache_file::write(place, self);
        }
    }

    /// `context` with the outside files that the cache still holds.
    fn with_outside_files(&self, context: ProbeContext) -> ProbeContext {
        if self.outside_files.is_empty() {
            return context;
        }
        let held = held_outside_files(
            &self.outside_files,
            context.served,
            &context.base_url,
            &context.state,
            &context.initial_remote_records,
        );
        context_with_runtime_resource_intake(&context, held)
    }

    /// Whether a file that the page no longer reads took the place of one that it asks for.
    fn crowds_out(&self, chosen: &Chosen) -> bool {
        let read = outside_files_of(chosen);
        exceeds_bounds(&chosen.run.active.remote_unavailable)
            && self.outside_files.iter().any(|file| !read.contains(file))
    }

    /// The screen, opened with what was learned, when the run confirms it. Otherwise the failure of
    /// the run, where one tells of the screen itself.
    fn reopen(
        &self,
        model: &SourceModel,
        request: &PrepareModelRequest<'_>,
        plan: &ExecutionPlan,
        answers: Option<Arc<StartingAnswers>>,
    ) -> Result<Chosen, Option<ProbeFailure>> {
        let mut context = if self.behind_hash {
            context_with_hash_route(&plan.context).ok_or(None)?
        } else {
            plan.context.clone()
        };
        context = self.with_outside_files(context);
        context.starting_answers = answers;
        let search = Search::new(model, request, plan, context);
        let chosen = match &self.shown {
            Shown::Screen => {
                let run = execute_first(model, request, plan, &search.context).map_err(Some)?;
                if !run.output["metrics"]["archiveDestination"].is_null() {
                    return Err(None);
                }
                Chosen::plain(run)
            }
            Shown::Sample { keys, settled_url } => {
                let keys = keys
                    .iter()
                    .map(|(store, key)| SampleKey::read_by(model, store, key))
                    .collect::<Option<Vec<_>>>()
                    .ok_or(None)?;
                search.reopened(keys, settled_url).ok_or(None)?
            }
            Shown::SignedIn { form } => search.signed_in(form).map_err(|_| None)?,
            Shown::SignedOut => search.signed_out().ok_or(None)?,
            Shown::Elsewhere { route } => search.forwarded_to(route).ok_or(None)?,
        };
        let output = &chosen.run.output;
        (asks_for_keys(output, chosen.session.sample_keys())
            && (!self.behind_hash || keeps_routes_behind_hash(output))
            && !self.crowds_out(&chosen))
        .then_some(chosen)
        .ok_or(None)
    }
}

fn outside_files_of(chosen: &Chosen) -> Vec<OutsideFile> {
    let context = &chosen.run.active;
    outside_files_read(
        &context.remote_records,
        &chosen.run.output,
        &context.initial_remote_records,
    )
}

fn is_behind_hash(context: &ProbeContext) -> bool {
    context.base_url.contains("#/")
}

/// Whether the application still looks for its route behind the hash. One that changed to paths
/// draws its start page there.
fn keeps_routes_behind_hash(output: &Value) -> bool {
    output["routing"]["addressReads"]["pathname"] == false
        || observed_routing_mode_from_output(output) == Some("hash")
}

fn asks_for_keys(output: &Value, keys: &[SampleKey]) -> bool {
    let reads = observed_storage_reads(output);
    keys.iter()
        .all(|key| reads.iter().any(|read| key.is_read_by(read)))
}

/// The screen as the last execution opened it, or as a search finds it.
pub(super) fn open(
    model: &SourceModel,
    request: &PrepareModelRequest<'_>,
    plan: &ExecutionPlan,
) -> Result<Chosen, ProbeFailure> {
    match start_again(model, request, plan) {
        Ok(chosen) => return Ok(chosen),
        // The remembered answers played no part in it: another run would end in the same way.
        Err(Some(failure)) if asked_nothing(&failure) && broke_since(request, plan, &failure) => {
            return Err(failure);
        }
        Err(_) => {}
    }
    let first = execute_first(model, request, plan, &plan.context);
    let chosen = match first {
        // Every other way to open it would compute for as long again.
        Err(failure) if is_stuck(&failure) || broke_since(request, plan, &failure) => {
            return Err(failure);
        }
        first => choose_run(model, request, plan, first)?,
    };
    remember(request, plan, &chosen);
    opened_before::remember(request, plan, &chosen);
    Ok(chosen)
}

/// Whether the page came to its end without a question for the layout.
fn asked_nothing(failure: &ProbeFailure) -> bool {
    let output = failure.output.as_ref();
    output.is_some_and(|output| output["measurementReads"]["count"] == 0)
}

fn is_stuck(failure: &ProbeFailure) -> bool {
    failure.output.is_some() && resource_limit_of(&failure.reason).is_some()
}

fn broke_since(
    request: &PrepareModelRequest<'_>,
    plan: &ExecutionPlan,
    failure: &ProbeFailure,
) -> bool {
    let output = failure.output.as_ref();
    output.is_some_and(|output| opened_before::broke_since(request, plan, output))
}

/// The screen that the last execution of the same request opened, opened in the same way and with
/// the layout answers that it agreed with.
pub(super) fn reopen(
    model: &SourceModel,
    request: &PrepareModelRequest<'_>,
    plan: &ExecutionPlan,
) -> Option<Chosen> {
    start_again(model, request, plan).ok()
}

fn start_again(
    model: &SourceModel,
    request: &PrepareModelRequest<'_>,
    plan: &ExecutionPlan,
) -> Result<Chosen, Option<ProbeFailure>> {
    let place = place(request, plan).ok_or(None)?;
    let known = cache_file::read::<Opening>(&place);
    let is_known = known.is_some();
    let opening = known.unwrap_or(Opening {
        behind_hash: false,
        shown: Shown::Screen,
        outside_files: Vec::new(),
    });
    let again = |answers| opening.reopen(model, request, plan, answers);
    let answered =
        StartingAnswers::read(request, plan).map_or(Err(None), |answers| again(Some(answers)));
    let chosen = if is_known {
        answered.or_else(|_| again(None))
    } else {
        answered
    }?;
    let outside_files = outside_files_of(&chosen);
    if outside_files != opening.outside_files {
        let opening = Opening {
            outside_files,
            ..opening
        };
        opening.keep(&place);
    }
    Ok(chosen)
}

/// Keeps how `chosen` was opened for the next execution.
pub(super) fn remember(request: &PrepareModelRequest<'_>, plan: &ExecutionPlan, chosen: &Chosen) {
    let Some(place) = place(request, plan) else {
        return;
    };
    Opening::of(plan, chosen).keep(&place);
}

/// The place of an entry. It names the request and not the build, because it is for the next one.
fn place(request: &PrepareModelRequest<'_>, plan: &ExecutionPlan) -> Option<PathBuf> {
    cache_file::place(FOLDER, &request_key(request, plan)?)
}

/// What names the request to the executions after it.
pub(super) fn request_key(
    request: &PrepareModelRequest<'_>,
    plan: &ExecutionPlan,
) -> Option<Value> {
    let context = &plan.context;
    if context.redirect.is_some() || super::super::action_replay::exploring(&context.state) {
        return None;
    }
    // A document that a server gave has a new place each time.
    let is_built = context.server_html_tempdir.is_none() && !context.served;
    Some(json!({
        "project": context.project_root,
        "document": is_built.then_some(&context.html),
        "url": context.base_url,
        "component": request.component,
        "state": request.state,
        "inputs": request.inputs,
    }))
}

/// The same for what holds only for one size of the window and one environment.
pub(super) fn window_key(request: &PrepareModelRequest<'_>, plan: &ExecutionPlan) -> Option<Value> {
    let context = &plan.context;
    let mut key = request_key(request, plan)?;
    key["window"] = json!([context.width, context.height]);
    key["given"] = context.state["environment"].clone();
    Some(key)
}

#[cfg(test)]
mod tests {
    use super::{Opening, Shown, keeps_routes_behind_hash};
    use serde_json::json;

    #[test]
    fn an_entry_keeps_the_address_and_the_keys() {
        let opening = Opening {
            behind_hash: true,
            shown: Shown::Sample {
                keys: vec![("storage".into(), "account".into())],
                settled_url: json!("https://dui.local/#/login"),
            },
            outside_files: Vec::new(),
        };
        let text = serde_json::to_string(&opening).expect("entry");
        assert_eq!(
            serde_json::from_str::<Opening>(&text).expect("entry"),
            opening
        );
        assert!(!opening.is_plain());
        let plain = Opening {
            behind_hash: false,
            shown: Shown::Screen,
            outside_files: Vec::new(),
        };
        assert!(plain.is_plain());
        let earlier = r#"{"behind_hash":false,"shown":"Screen"}"#;
        assert_eq!(
            serde_json::from_str::<Opening>(earlier).expect("an entry without files"),
            plain
        );
        let file = json!({"url":"https://a.example/1.png","kind":"img"});
        let with_file = Opening {
            outside_files: vec![serde_json::from_value(file).expect("file")],
            ..plain
        };
        assert!(!with_file.is_plain());
    }

    #[test]
    fn an_application_that_changed_to_paths_is_not_opened_behind_the_hash() {
        let routing = |mode: &str, pathname: bool| json!({"routing":{"observedMode":mode,"addressReads":{"pathname":pathname}}});
        assert!(keeps_routes_behind_hash(&routing("path", false)));
        assert!(keeps_routes_behind_hash(&routing("hash", true)));
        assert!(!keeps_routes_behind_hash(&routing("path", true)));
    }
}
