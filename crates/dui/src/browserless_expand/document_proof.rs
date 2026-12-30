//! Owns the proof that an executed document is the mapped static HTML document.

use super::{
    asset_prefix::valid_asset_prefix,
    component_proof::normalized_model_file,
    evidence_values::json_u64,
    mapped_page::static_document_component,
    routes::{normalized_url_path, settled_url_matches_route},
    shipped_identity::DocumentElements,
};
use dui_core::source_model::SourceModel;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::{fs, path::Path};

/// Whether a running server gave the document. It answered for the route itself, so its markup is
/// what the source says now, and not what a build or another request left.
pub(super) fn is_served(execution: &Value) -> bool {
    execution["served"].is_object()
}

pub(super) fn execution_completed_without_fatal_error(execution: &Value) -> bool {
    execution
        .get("completedWithoutFatalError")
        .and_then(Value::as_bool)
        == Some(true)
}

pub(super) fn validate_static_document_execution(
    execution: &Value,
    allow_module_scripts: bool,
) -> Result<(), String> {
    let mount = execution
        .get("mount")
        .and_then(Value::as_object)
        .ok_or_else(|| "execution-output-invalid: missing client mount evidence".to_owned())?;
    // A script can write the whole page. Without markup and without a script nothing ran.
    let ran = |kind| json_u64(execution["documentScripts"].get(kind)) > 0;
    if json_u64(mount.get("initialMeaningfulBodyElementCount")) == 0
        && !ran("executedInlineScriptCount")
        && !ran("executedExternalScriptCount")
    {
        return Err(
            "execution-input-missing: the static document has neither body markup nor a script"
                .to_owned(),
        );
    }
    if !allow_module_scripts && json_u64(mount.get("moduleScriptCount")) != 0 {
        return Err(
            "execution-input-missing: a module entry requires the client boot-data contract"
                .to_owned(),
        );
    }
    let scripts = execution
        .get("documentScripts")
        .and_then(Value::as_object)
        .ok_or_else(|| {
            "execution-output-invalid: missing static document script evidence".to_owned()
        })?;
    check_scripts_ran(execution, scripts)?;
    check_lifecycle(execution)?;
    // The scripts may change the document as they like: the executed page is the truth. Each element
    // that they added has to be told from the shipped ones.
    DocumentElements::of(execution).map(drop)
}

fn check_scripts_ran(execution: &Value, scripts: &Map<String, Value>) -> Result<(), String> {
    if scripts
        .get("failures")
        .and_then(Value::as_array)
        .is_some_and(|failures| !failures.is_empty())
    {
        if scripts["failures"][0]["source"] == "recorded-script" {
            return Err(
                "execution-input-missing: the offline document script package could not be verified"
                    .to_owned(),
            );
        }
        return Err("execution-input-missing: a document script could not be executed".to_owned());
    }
    if execution
        .get("errors")
        .and_then(Value::as_array)
        .is_some_and(|errors| {
            errors
                .iter()
                .any(|error| !worker_diagnostic(execution, error))
        })
    {
        return Err(
            "execution-failed: a static document script reported a runtime error".to_owned(),
        );
    }
    Ok(())
}

// A failure inside a loaded, separate worker does not undo a successful
// document script. Keep it in page-errors. A tag alone cannot establish
// what ran, and a second error in the document must still stop this proof.
fn worker_diagnostic(execution: &Value, error: &Value) -> bool {
    if !execution_completed_without_fatal_error(execution)
        || !matches!(
            error["type"].as_str(),
            Some("worker-error" | "worker-unhandled-rejection")
        )
    {
        return false;
    }
    let Some(url) = error["src"].as_str().filter(|url| !url.is_empty()) else {
        return false;
    };
    let network = &execution["network"];
    let (Some(jobs), Some(loads)) = (
        network["workers"].as_array(),
        network["answered"].as_array(),
    ) else {
        return false;
    };
    jobs.iter().any(|job| {
        job["url"] == url
            && job["id"].as_u64().is_some_and(|id| {
                id > 0
                    && loads.iter().any(|load| {
                        load["type"] == "Worker" && load["url"] == url && load["workerId"] == id
                    })
            })
    })
}

fn check_lifecycle(execution: &Value) -> Result<(), String> {
    // The worker runs one document lifecycle in HTML Standard order. Without
    // that evidence the events a script observed cannot be audited.
    let lifecycle_invalid =
        || "execution-output-invalid: missing or incomplete document lifecycle evidence".to_owned();
    let lifecycle = execution
        .get("lifecycle")
        .and_then(Value::as_object)
        .ok_or_else(lifecycle_invalid)?;
    if lifecycle.get("phases") != Some(&json!(["loading", "interactive", "complete"])) {
        return Err(lifecycle_invalid());
    }
    let expected_events = json!([
        {"type":"readystatechange","target":"document","readyState":"interactive"},
        {"type":"DOMContentLoaded","target":"document","readyState":"interactive"},
        {"type":"readystatechange","target":"document","readyState":"complete"},
        {"type":"load","target":"window","readyState":"complete"},
        {"type":"pageshow","target":"window","readyState":"complete","persisted":false},
    ]);
    if lifecycle.get("events") != Some(&expected_events) {
        return Err(lifecycle_invalid());
    }
    Ok(())
}

fn relative_path_under(file: &Path, base: &Path) -> Option<String> {
    if let Ok(relative) = file.strip_prefix(base) {
        return Some(
            relative
                .to_string_lossy()
                .replace('\\', "/")
                .trim_start_matches("./")
                .trim_start_matches('/')
                .to_owned(),
        );
    }
    let (Ok(file), Ok(base)) = (fs::canonicalize(file), fs::canonicalize(base)) else {
        return None;
    };
    file.strip_prefix(base).ok().map(|relative| {
        relative
            .to_string_lossy()
            .replace('\\', "/")
            .trim_start_matches("./")
            .trim_start_matches('/')
            .to_owned()
    })
}

fn executed_html_matches_document(
    execution: &Value,
    location: &dui_core::source_model::Location,
    project: Option<&Path>,
) -> bool {
    let expected = normalized_model_file(&location.file, project);
    if !expected.ends_with(".html") {
        return false;
    }
    let Some(executed_html) = execution
        .get("input")
        .and_then(|input| input.get("html"))
        .and_then(Value::as_str)
        .or_else(|| {
            execution
                .get("tree")
                .and_then(|tree| tree.get("provenance"))
                .and_then(|provenance| provenance.get("detail"))
                .and_then(Value::as_str)
        })
    else {
        return false;
    };
    let html_path = Path::new(executed_html);
    let actual = execution
        .get("input")
        .and_then(|input| input.get("root"))
        .and_then(Value::as_str)
        .and_then(|root| relative_path_under(html_path, Path::new(root)))
        .or_else(|| project.and_then(|project| relative_path_under(html_path, project)));
    let Some(actual) = actual else {
        return false;
    };
    if actual == expected {
        return true;
    }
    expected != "index.html"
        && !expected.ends_with("/index.html")
        && actual == format!("{}/index.html", expected.trim_end_matches(".html"))
}

/// The path the document is bound to a screen by. A document under a site prefix needs the
/// worker's word that its mapped route and content stayed at this exact URL.
fn proven_document_path<'a>(
    execution: &'a Value,
    location: &dui_core::source_model::Location,
    url: &'a url::Url,
    base_url: &str,
) -> Option<&'a str> {
    let Some(prefix) = execution
        .pointer("/input/sitePrefix")
        .and_then(Value::as_str)
    else {
        return Some(normalized_url_path(url));
    };
    let route = execution
        .pointer("/routing/retainedMappedRoute")
        .and_then(Value::as_str)?;
    (valid_asset_prefix(prefix)
        && url.path().strip_prefix(prefix) == route.strip_prefix('/')
        && route.strip_prefix('/') == Some(location.file.as_str())
        && execution["settledUrl"] == base_url)
        .then_some(route)
}

/// Whether the client put an element into the empty or replaced shell of the body.
fn mounted_into_body(mount: &Map<String, Value>, initial_markup_replaced: bool) -> bool {
    let is_true =
        |element: &Value, key: &str| element.get(key).and_then(Value::as_bool) == Some(true);
    let proves_mount = |element: &Value| {
        let parent_is_body_shell = element
            .get("parentXpath")
            .and_then(Value::as_str)
            .is_some_and(|xpath| {
                xpath == "/html[1]/body[1]" || xpath.starts_with("/html[1]/body[1]/")
            });
        let empty_or_replaced = is_true(element, "parentInitiallyEmpty")
            || (initial_markup_replaced
                && element
                    .get("parentInitialMarkupReplaced")
                    .and_then(Value::as_bool)
                    != Some(false));
        is_true(element, "parentWasShell")
            && is_true(element, "presentAtSettle")
            && parent_is_body_shell
            && empty_or_replaced
    };
    mount
        .get("addedElements")
        .and_then(Value::as_array)
        .is_some_and(|elements| elements.iter().any(proves_mount))
}

/// Only an explicit replay can carry the mapped document to a new address.
/// The host checks the exact URL before dispatch and the same live document
/// throughout. Require matching observed address changes on a validated path.
fn followed_replay_route(execution: &Value, base: &url::Url) -> bool {
    if execution["replayFromBase"] != true
        || execution["settled"] != true
        || !matches!(base.scheme(), "http" | "https")
        || !base.username().is_empty()
        || base.password().is_some()
    {
        return false;
    }
    let Some(end) = execution["settledUrl"]
        .as_str()
        .and_then(|s| url::Url::parse(s).ok())
    else {
        return false;
    };
    if base.origin() != end.origin() || !end.username().is_empty() || end.password().is_some() {
        return false;
    }
    let Ok(replay) = dui_core::action_replay::ReplayEvidence::deserialize(&execution["replay"])
    else {
        return false;
    };
    let moves = replay.steps.iter().flat_map(|step| &step.navigation);
    replay.validate().is_ok()
        && moves.clone().next().is_some()
        && (base.path() == end.path() || moves.clone().any(|m| m.path_changed))
        && (base.query() == end.query() || moves.clone().any(|m| m.query_changed))
        && (base.fragment() == end.fragment() || moves.into_iter().any(|m| m.fragment_changed))
}

pub(super) fn document_root_proof(
    execution: &Value,
    tree: &Value,
    model: &SourceModel,
    component_id: &str,
    location: &dui_core::source_model::Location,
    project: Option<&Path>,
    base_url: &str,
) -> bool {
    if !static_document_component(model, component_id) {
        return false;
    }
    let Ok(url) = url::Url::parse(base_url) else {
        return false;
    };
    let Some(path) = proven_document_path(execution, location, &url, base_url) else {
        return false;
    };
    let screen_bound = model.screens.iter().any(|screen| {
        screen.component == component_id
            && screen.layout_chain.is_empty()
            && screen
                .route
                .as_deref()
                .is_some_and(|route| route.trim_end_matches('/') == path || route == path)
    });
    if !screen_bound {
        return false;
    }
    let shell_html_root = tree.get("kind").and_then(Value::as_str) == Some("element")
        && tree.get("tag").and_then(Value::as_str) == Some("html")
        && tree
            .get("provenance")
            .and_then(Value::as_object)
            .is_some_and(|provenance| {
                provenance.get("label").and_then(Value::as_str) == Some("html-shell")
                    && provenance.get("confidence").and_then(Value::as_str) == Some("high")
            });
    // The answer of a server is saved under a name of dui's own; the address tells whose it is.
    let served = is_served(execution);
    if !shell_html_root
        || !(served || executed_html_matches_document(execution, location, project))
        || !(settled_url_matches_route(execution, base_url)
            || followed_replay_route(execution, &url))
    {
        return false;
    }
    if served {
        return execution_completed_without_fatal_error(execution);
    }
    let Some(mount) = execution.get("mount").and_then(Value::as_object) else {
        return false;
    };
    let executed_module = execution
        .get("modules")
        .and_then(Value::as_array)
        .is_some_and(|modules| !modules.is_empty())
        || json_u64(mount.get("moduleScriptCount")) > 0;
    if !executed_module || !execution_completed_without_fatal_error(execution) {
        return false;
    }
    let initial_markup_replaced = mount
        .get("initialShellMarkupReplaced")
        .and_then(Value::as_bool)
        == Some(true);
    let server_markup = mount.get("shellHasServerMarkup").and_then(Value::as_bool) == Some(true)
        && !initial_markup_replaced;
    if server_markup {
        return json_u64(mount.get("inlineScriptDataCount")) > 0;
    }
    mounted_into_body(mount, initial_markup_replaced)
}

pub(super) fn static_document_root_proof(node: &Value, tag: Option<&str>) -> bool {
    node.get("kind").and_then(Value::as_str) == Some("element")
        && tag.is_none_or(|expected| node.get("tag").and_then(Value::as_str) == Some(expected))
        && node
            .get("provenance")
            .and_then(Value::as_object)
            .is_some_and(|provenance| {
                provenance.get("label").and_then(Value::as_str) == Some("static-html-document")
                    && provenance.get("confidence").and_then(Value::as_str) == Some("high")
            })
}

#[cfg(test)]
mod worker_diagnostics {
    use super::check_scripts_ran;
    use serde_json::{Map, json};

    #[test]
    fn only_an_observed_worker_diagnostic_can_leave_the_document_intact() {
        let scripts = Map::new();
        let url = "https://dui.invalid/build/job.js";
        let execution = json!({
            "completedWithoutFatalError":true,
            "errors":[{"type":"worker-error","src":url}, {"type":"worker-unhandled-rejection","src":url}],
            "network":{"workers":[{"id":3,"url":url}],"answered":[{"type":"Worker","workerId":3,"url":url}]}
        });
        assert!(check_scripts_ran(&execution, &scripts).is_ok());
        for (location, bad) in [
            ("/completedWithoutFatalError", json!(false)),
            ("/errors/0/type", json!("script-error")),
            ("/errors/1/type", json!("unknown")),
            ("/errors/1/src", json!("https://dui.invalid/other.js")),
            ("/network/workers/0/id", json!(2)),
            ("/network/answered/0/type", json!("worker-import")),
            ("/network/answered/0/workerId", json!(1)),
            ("/network/answered", json!([])),
        ] {
            let mut broken = execution.clone();
            *broken.pointer_mut(location).expect("control field") = bad;
            assert!(check_scripts_ran(&broken, &scripts).is_err(), "{location}");
        }
        let mut failed = Map::new();
        failed.insert("failures".into(), json!([{"source":"script"}]));
        assert!(check_scripts_ran(&execution, &failed).is_err());
    }
}

#[cfg(test)]
mod replay_origin {
    use super::followed_replay_route;
    use serde_json::json;

    #[test]
    fn only_a_same_document_observed_route_can_extend_mount_proof() {
        let base = url::Url::parse("https://dui.invalid/").expect("base");
        let evidence = json!({
            "settled":true,"replayFromBase":true,"settledUrl":"https://dui.invalid/cart",
            "replay":{"initialState":"default","id":"go","steps":[
                {"kind":"click","targetId":"link","outcome":"changed",
                 "effects":{"markup":false,"focus":false,"control":false,"requests":false},
                 "navigation":[{"kind":"push",
                    "from":{"document":1,"entry":1,"index":0,"length":1},
                    "to":{"document":1,"entry":2,"index":1,"length":2},
                    "pathChanged":true,"queryChanged":false,"fragmentChanged":false}]}
            ]}
        });
        assert!(followed_replay_route(&evidence, &base));
        for (path, invalid) in [
            ("/settled", json!(false)),
            ("/replayFromBase", json!(false)),
            ("/settledUrl", json!("https://elsewhere.invalid/cart")),
            ("/settledUrl", json!("https://dui.invalid/cart?extra=1")),
            ("/settledUrl", json!("https://dui.invalid/cart#unseen")),
            ("/settledUrl", json!("https://user@dui.invalid/cart")),
            ("/replay/steps/0/navigation/0/pathChanged", json!(false)),
            ("/replay/steps/0/navigation/0/to/document", json!(2)),
            ("/replay/steps/0/navigation", json!([])),
        ] {
            let mut changed = evidence.clone();
            *changed.pointer_mut(path).expect("field") = invalid;
            assert!(!followed_replay_route(&changed, &base), "{path}");
        }
    }
}
