//! Owns what the last execution of a screen learned about opening it: whether its route is behind
//! the hash and which stored keys it needs. The next execution, after a save for example, starts
//! with that and runs once where finding it out took three runs or more.
//!
//! What is remembered is only where to start. The run has to prove the screen as every run does,
//! and to ask for the same keys and the same part of its address; otherwise everything is found
//! out again.

use super::{
    super::{
        hashing::sha256_hex, probe_context::ProbeContext, request::PrepareModelRequest,
        routes::observed_routing_mode_from_output, runtime_rounds::context_with_hash_route,
        session_material::observed_storage_reads,
    },
    first_run::execute_first,
    plan::ExecutionPlan,
    sample_session::{Chosen, Search},
};
use crate::session_state::SampleKey;
use dui_core::source_model::SourceModel;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{fs, path::PathBuf};

/// Changes when the meaning of an entry does.
const FORMAT: u32 = 1;

#[derive(Debug, Deserialize, Eq, PartialEq, Serialize)]
enum Shown {
    /// The screen that was asked for, with nothing added.
    Screen,
    /// The screen with a sample under `keys`. Without it the application went to `settled_url`.
    Sample {
        keys: Vec<(String, String)>,
        settled_url: Value,
    },
    /// The screen that the application goes to without a session.
    SignedOut,
}

#[derive(Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(super) struct Opening {
    behind_hash: bool,
    shown: Shown,
}

impl Opening {
    fn of(plan: &ExecutionPlan, chosen: &Chosen) -> Self {
        let shown = if !chosen.keys.is_empty() {
            let evidence = chosen.run.active.session_evidence.as_ref();
            Shown::Sample {
                keys: chosen
                    .keys
                    .iter()
                    .map(|key| (key.store.to_owned(), key.key.clone()))
                    .collect(),
                settled_url: evidence.map_or(Value::Null, |all| all["defaultSettledUrl"].clone()),
            }
        } else if chosen.offered.is_some() {
            Shown::SignedOut
        } else {
            Shown::Screen
        };
        Self {
            behind_hash: is_behind_hash(&chosen.run.active) && !is_behind_hash(&plan.context),
            shown,
        }
    }

    /// Whether the plan itself would start in the same way.
    fn is_plain(&self) -> bool {
        !self.behind_hash && self.shown == Shown::Screen
    }

    /// The screen, opened with what was learned, when the run confirms it.
    fn reopen(
        &self,
        model: &SourceModel,
        request: &PrepareModelRequest<'_>,
        plan: &ExecutionPlan,
    ) -> Option<Chosen> {
        let context = if self.behind_hash {
            context_with_hash_route(&plan.context)?
        } else {
            plan.context.clone()
        };
        let search = Search::new(model, request, plan, context);
        let chosen = match &self.shown {
            Shown::Screen => Chosen::plain(
                execute_first(model, request, plan, &search.context)
                    .ok()
                    .filter(|run| run.output["metrics"]["archiveDestination"].is_null())?,
            ),
            Shown::Sample { keys, settled_url } => {
                let keys = keys
                    .iter()
                    .map(|(store, key)| SampleKey::read_by(model, store, key))
                    .collect::<Option<Vec<_>>>()?;
                search.reopened(keys, settled_url)?
            }
            Shown::SignedOut => search.signed_out()?,
        };
        let output = &chosen.run.output;
        (asks_for_keys(output, &chosen.keys)
            && (!self.behind_hash || keeps_routes_behind_hash(output)))
        .then_some(chosen)
    }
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

/// The screen that the last execution of the same request opened, opened in the same way.
pub(super) fn reopen(
    model: &SourceModel,
    request: &PrepareModelRequest<'_>,
    plan: &ExecutionPlan,
) -> Option<Chosen> {
    let bytes = fs::read(entry_path(request, plan)?).ok()?;
    serde_json::from_slice::<Opening>(&bytes)
        .ok()?
        .reopen(model, request, plan)
}

/// Keeps how `chosen` was opened for the next execution. A memory that cannot be written costs
/// that execution its search and nothing else.
pub(super) fn remember(request: &PrepareModelRequest<'_>, plan: &ExecutionPlan, chosen: &Chosen) {
    let Some(path) = entry_path(request, plan) else {
        return;
    };
    let opening = Opening::of(plan, chosen);
    if opening.is_plain() {
        // Nothing to remember; an entry of an earlier version of the application goes.
        fs::remove_file(path).unwrap_or_default();
        return;
    }
    let (Some(folder), Ok(bytes)) = (path.parent(), serde_json::to_vec(&opening)) else {
        return;
    };
    let temporary = path.with_extension(format!("tmp-{}", std::process::id()));
    fs::create_dir_all(folder)
        .and_then(|()| fs::write(&temporary, bytes))
        .and_then(|()| fs::rename(&temporary, &path))
        .unwrap_or_default();
}

/// The place of an entry. It names the request and not the build, because it is for the next one.
fn entry_path(request: &PrepareModelRequest<'_>, plan: &ExecutionPlan) -> Option<PathBuf> {
    let context = &plan.context;
    if context.redirect.is_some() {
        return None;
    }
    let key = json!({
        "format": FORMAT,
        "project": context.project_root,
        // A document that the server entry rendered has a new place each time.
        "document": context.server_html_tempdir.is_none().then_some(&context.html),
        "url": context.base_url,
        "component": request.component,
        "state": request.state,
        "inputs": request.inputs,
    });
    let name = sha256_hex(&serde_json::to_vec(&key).ok()?);
    Some(
        PathBuf::from(std::env::var_os("HOME")?)
            .join(".dui/cache/screen-openings/v1")
            .join(format!("{name}.json")),
    )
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
        };
        assert!(plain.is_plain());
    }

    #[test]
    fn an_application_that_changed_to_paths_is_not_opened_behind_the_hash() {
        let routing = |mode: &str, pathname: bool| json!({"routing":{"observedMode":mode,"addressReads":{"pathname":pathname}}});
        assert!(keeps_routes_behind_hash(&routing("path", false)));
        assert!(keeps_routes_behind_hash(&routing("hash", true)));
        assert!(!keeps_routes_behind_hash(&routing("path", true)));
    }
}
