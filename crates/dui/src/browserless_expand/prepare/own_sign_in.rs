//! Owns signing in with the form of the application itself. The worker submits the form as the page
//! shows it; what the application then stored opens its other screens too, so one sign-in serves all
//! of them until something that the sign-in was made of changes.

use super::{
    super::{
        execution_dependencies::hash_execution_dependencies, probe::execution_job,
        probe_context::ProbeContext,
    },
    cache_file,
};
use crate::served_inputs::{Reach, ServedFacts, ask, at_once, digest, keeps_updates, reach};
use dui_ports::Renderer as _;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
use url::Url;

/// Changes when the meaning of an entry does.
const FOLDER: &str = "sign-ins/v1";
/// Asks the worker to submit the form.
const SUBMIT: &str = "_duiSignIn";

/// What came of submitting the form.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(super) enum Outcome {
    /// The values by store, as a state supplies them.
    Stored(Map<String, Value>),
    /// The requests that only a backend answers.
    AsksBackend(Vec<String>),
    Nothing,
}

#[derive(Clone, Deserialize, Serialize)]
pub(super) struct SignIn {
    /// The page with the form.
    pub(super) page: String,
    pub(super) outcome: Outcome,
    /// The built files that the run read, with their digests.
    pub(super) files: BTreeMap<String, String>,
    /// What the run loaded from a running server, as the worker reports it.
    served: Value,
}

/// The address of the form that the page of `output` ends at, when a user could submit it as it is.
pub(super) fn filled_form(output: &Value) -> Option<&str> {
    let form = &output["signIn"];
    (form["filled"] == true)
        .then(|| form["address"].as_str())
        .flatten()
}

/// The route of a page: its path, and the route behind the hash when there is one. A query often
/// names the screen to go back to, which makes it no other form.
pub(super) fn page_of(address: &str) -> String {
    let Ok(url) = Url::parse(address) else {
        return address.to_owned();
    };
    let behind_hash = url.fragment().filter(|part| part.starts_with('/'));
    let fragment = behind_hash.map(|part| part.split('?').next().unwrap_or(part));
    let path = url.path();
    fragment.map_or_else(|| path.to_owned(), |fragment| format!("{path}#{fragment}"))
}

/// What the last sign-in with the form at `form` came to.
pub(super) fn last_sign_in(context: &ProbeContext, form: &str) -> Option<SignIn> {
    if context
        .state
        .get(super::super::action_replay::BINDING)
        .is_some()
    {
        return None;
    }
    cache_file::read(&place(context, form)?)
}

/// Signs in with the form at `form`, which the application shows instead of the screen of `context`.
pub(super) fn sign_in(context: &ProbeContext, form: &str) -> Option<SignIn> {
    if context
        .state
        .get(super::super::action_replay::BINDING)
        .is_some()
    {
        return None;
    }
    let done = submit(context, form)?;
    if let Some(place) = place(context, form) {
        cache_file::write(&place, &done);
    }
    Some(done)
}

fn submit(context: &ProbeContext, form: &str) -> Option<SignIn> {
    let mut context = context.clone();
    context.state[SUBMIT] = json!(true);
    let output = dui_render_browserless::BrowserlessRenderer::new()
        .execute_browserless(&execution_job(&context, None))
        .ok()?
        .output;
    let files = if context.served {
        BTreeMap::new()
    } else {
        // A page that the server entry rendered has a new place each time, and another one for
        // each screen. What signs in is in the scripts.
        let is_built = context.server_html_tempdir.is_none();
        let document = is_built.then_some(context.html.as_path());
        hash_execution_dependencies(&context.artifact_root, &files_of(document, &output))?
    };
    Some(SignIn {
        page: page_of(form),
        outcome: outcome_of(&output, form),
        files,
        served: output["served"]["inputs"].clone(),
    })
}

fn files_of(document: Option<&Path>, output: &Value) -> BTreeSet<String> {
    let reads = output["artifactReads"].as_array().into_iter().flatten();
    reads
        .filter_map(|read| read["relative"].as_str())
        .filter(|relative| !relative.is_empty())
        .map(str::to_owned)
        .chain(document.map(|document| document.to_string_lossy().into_owned()))
        .collect()
}

fn outcome_of(output: &Value, form: &str) -> Outcome {
    let report = &output["signIn"];
    let address = report["address"].as_str().unwrap_or_default();
    if page_of(address) != page_of(form) {
        return Outcome::Nothing;
    }
    match report["outcome"].as_str() {
        Some("stored") => report["stored"]
            .as_object()
            .map_or(Outcome::Nothing, |stored| Outcome::Stored(stored.clone())),
        Some("asks-a-backend") => {
            let asked = report["asked"].as_array().into_iter().flatten();
            Outcome::AsksBackend(asked.filter_map(Value::as_str).map(str::to_owned).collect())
        }
        Some(_) | None => Outcome::Nothing,
    }
}

impl SignIn {
    /// Whether another sign-in gives an application the same session.
    pub(super) fn gives_the_same_as(&self, other: &Self) -> bool {
        self.page == other.page && self.outcome == other.outcome
    }

    /// Whether everything that the sign-in was made of is still the same.
    pub(super) fn is_current(&self, context: &ProbeContext) -> bool {
        if !context.served {
            let files = self.files.keys().cloned().collect();
            return !self.files.is_empty()
                && hash_execution_dependencies(&context.artifact_root, &files).as_ref()
                    == Some(&self.files);
        }
        let mut loaded = ServedFacts::of(&json!({ "served": { "inputs": self.served } })).inputs;
        if keeps_updates(&loaded) {
            // A question for the document takes an update away from the developer's browser. What
            // signs in is in the scripts.
            loaded.retain(|input, _| !input.is_document());
        }
        Url::parse(&context.base_url)
            .ok()
            .and_then(|origin| {
                let wanted = loaded.keys().cloned().collect();
                ask(&origin, wanted, &at_once, |_, body| digest(&body))
            })
            .is_some_and(|now| !loaded.is_empty() && reach(&loaded, &now) == Reach::Same)
    }
}

/// The place of a sign-in: one for each form and for each set of answers that the page gets.
fn place(context: &ProbeContext, form: &str) -> Option<std::path::PathBuf> {
    let environment = &context.state["environment"];
    let given = [
        "language",
        "storage",
        "sessionStorage",
        "cookies",
        "resources",
        "requests",
    ];
    cache_file::place(
        FOLDER,
        &json!({
            "project": context.project_root,
            "artifacts": context.artifact_root,
            "served": context.served,
            "page": page_of(form),
            "given": given.map(|name| &environment[name]),
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::{Outcome, files_of, filled_form, outcome_of, page_of};
    use serde_json::json;
    use std::path::Path;

    const FORM: &str = "https://dui.local/login?next=%2F#now";

    #[test]
    fn a_form_counts_when_it_is_filled_in() {
        let page = |filled: bool| json!({"signIn":{"address":FORM,"filled":filled}});
        assert_eq!(filled_form(&page(true)), Some(FORM));
        assert_eq!(filled_form(&page(false)), None);
        assert_eq!(filled_form(&json!({})), None);
        assert_eq!(page_of(FORM), "/login");
        let behind_hash = "https://dui.local/app/#/login?next=%2F";
        assert_eq!(page_of(behind_hash), "/app/#/login");
    }

    #[test]
    fn a_page_of_the_server_entry_is_no_file_of_the_build() {
        let output = json!({"artifactReads":[{"relative":"app.js"},{"relative":""}]});
        let files = |document: Option<&Path>| files_of(document, &output);
        assert_eq!(files(None), ["app.js".to_owned()].into());
        let built = ["app.js", "/dist/index.html"].map(str::to_owned);
        assert_eq!(files(Some(Path::new("/dist/index.html"))), built.into());
    }

    #[test]
    fn only_what_the_expected_form_stored_is_taken() {
        let stored = json!({"storage":{"account":"ada"}});
        let report = |address: &str, outcome: &str| {
            json!({"signIn":{"address":address,"outcome":outcome,"stored":stored,
                "asked":["POST /api/login"]}})
        };
        let given = |address, outcome| outcome_of(&report(address, outcome), FORM);
        assert_eq!(
            given(FORM, "stored"),
            Outcome::Stored(stored.as_object().expect("stores").clone())
        );
        assert_eq!(
            given(FORM, "asks-a-backend"),
            Outcome::AsksBackend(vec!["POST /api/login".into()])
        );
        assert_eq!(given(FORM, "refused"), Outcome::Nothing);
        assert_eq!(given("https://dui.local/", "stored"), Outcome::Nothing);
    }
}
