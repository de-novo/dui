//! Builds the route probe with the project's build tool and runs it in the confined worker.

use super::candidates::{RouterCandidate, application_root_candidate};
use crate::browserless_execution::execute_browserless_probe_with_state;

use dui_core::source_model as sm;
use dui_render_browserless::budget::{ProcessBudget, resource_limit_of};
use serde_json::{Value, json};
use std::{fs, path::Path, time::Duration};

mod bindings;
pub(crate) use bindings::bridge;
pub(crate) mod build;
mod facades;
pub(super) mod generated;
mod inputs;
mod plan;
mod registration;
mod scan;

const PROBE_GLOBAL: &str = "__duiRouteProbe";

fn write_probe_files(
    directory: &Path,
    project: &Path,
    entry: &Path,
    root_candidate: Option<&Path>,
    candidates: &[RouterCandidate],
) -> Result<(), String> {
    let config = plan::config(directory, entry, root_candidate, candidates)?;
    fs::write(
        directory.join("probe-config.json"),
        serde_json::to_vec_pretty(&config).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    fs::write(
        directory.join("index.html"),
        "<!doctype html><html><body><div id=\"root\"></div></body></html>",
    )
    .map_err(|e| e.to_string())?;
    bindings::stage(directory, project)
}

fn inventory_execution_state(model: &sm::SourceModel) -> (Value, Value) {
    let mut environment = json!({"language":"en-US"});
    let mut evidence = json!({});
    if let Some(derived) = crate::session_state::derive_storage_session(model) {
        if !derived.storage.is_empty() {
            environment["storage"] = json!(derived.storage);
        }
        if !derived.session_storage.is_empty() {
            environment["sessionStorage"] = json!(derived.session_storage);
        }
        if !derived.cookies.is_empty() {
            environment["cookies"] = json!(derived.cookies);
        }
        evidence = json!({"provenance":derived.provenance});
    }
    (json!({"environment":environment}), evidence)
}

pub(super) fn execute_probe(
    project: &Path,
    source_root: &Path,
    entry: &Path,
    model: &sm::SourceModel,
    candidates: &[RouterCandidate],
    generated: &mut Vec<generated::Generated>,
) -> Result<Value, String> {
    let directory = tempfile::tempdir().map_err(|e| e.to_string())?;
    let _cleanup = crate::interrupt::remove_on_interrupt(directory.path());
    let entry = if entry.is_absolute() {
        entry.to_path_buf()
    } else {
        source_root.join(entry)
    };
    let root_candidate = application_root_candidate(source_root, &entry, model, candidates);
    write_probe_files(
        directory.path(),
        project,
        &entry,
        root_candidate.as_deref(),
        candidates,
    )?;
    let built = build::with_registrations(project, source_root, directory.path());
    *generated = generated::missing(directory.path(), project, source_root, model);
    let artifact = built?;
    let html = directory.path().join("index.html");
    let (state, session_evidence) = inventory_execution_state(model);
    let execution = execute_browserless_probe_with_state(
        artifact,
        html,
        Some("/probe-entry.js".into()),
        Some(source_root.to_path_buf()),
        Some(PROBE_GLOBAL.into()),
        ProcessBudget::cpu(Duration::from_secs(30)),
        state,
    )
    .map_err(|error| {
        let error = error.to_string();
        // The code of a limit comes first, as after the build.
        match resource_limit_of(&error) {
            Some(_) => format!("{error} (route probe execution)"),
            None => format!("route probe execution failed: {error}"),
        }
    })?;
    let mut probe = execution
        .output
        .get("probe")
        .cloned()
        .unwrap_or(Value::Null);
    if let Some(result) = probe.get_mut("result").and_then(Value::as_object_mut) {
        if !session_evidence
            .get("provenance")
            .and_then(Value::as_object)
            .is_none_or(|provenance| provenance.is_empty())
        {
            result.insert("mockSessionInputs".into(), session_evidence);
        }
        result.insert(
            "executionEvidence".into(),
            json!({
                "errors": execution.output.get("errors").cloned().unwrap_or(Value::Null),
                "moduleError": execution.output.get("moduleError").cloned().unwrap_or(Value::Null),
                "uncaughtErrors": execution.output.get("uncaughtErrors").cloned().unwrap_or(Value::Null),
                "missingBrowserApis": execution.output.get("missingBrowserApis").cloned().unwrap_or(Value::Null),
                "settled": execution.output.get("settled").cloned().unwrap_or(Value::Null),
                "completedWithoutFatalError": execution.output.get("completedWithoutFatalError").cloned().unwrap_or(Value::Null),
            }),
        );
    }
    Ok(probe)
}

#[cfg(test)]
mod tests {
    use super::write_probe_files;
    use serde_json::{Value, json};
    use std::fs;

    #[test]
    fn probe_config_carries_router_metadata_from_stacks_toml() {
        let dir = tempfile::tempdir().expect("probe dir");
        write_probe_files(
            dir.path(),
            dir.path(),
            &dir.path().join("src/main.tsx"),
            None,
            &[],
        )
        .expect("write probe files");
        let config: Value = serde_json::from_str(
            &fs::read_to_string(dir.path().join("probe-config.json")).expect("read probe-config"),
        )
        .expect("parse probe-config");
        assert_eq!(config["router"]["stackId"], "react-router");
        assert_eq!(
            config["router"]["packages"],
            json!(["react-router", "react-router-dom"])
        );
        assert_eq!(
            config["router"]["factories"],
            json!([
                "createBrowserRouter",
                "createHashRouter",
                "createMemoryRouter"
            ])
        );
        assert_eq!(config["router"]["redirectComponent"], "Navigate");
    }
}
