//! Builds the route probe with the project's build tool and runs it in the confined worker.

use super::candidates::{RouterCandidate, application_root_candidate};
use crate::browserless_execution::{
    execute_browserless_probe_with_state, node_program, run_bounded,
};
use dui_core::source_model as sm;
use dui_render_browserless::budget::ProcessBudget;
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command, time::Duration};

const PROBE_GLOBAL: &str = "__duiRouteProbe";
const VITE_MODULE_RESOLUTION: &str =
    include_str!(concat!(env!("OUT_DIR"), "/vite/module-resolution.mjs"));
/// Runs inside the probe artifact: records the route tables and lazy modules the app creates.
const PROBE_RUNTIME: &str = include_str!("probe-runtime.mjs");
/// Runs in Node: builds the app's router modules with the project's own build tool.
const PROBE_BUILD: &str = include_str!("probe-build.mjs");

fn write_probe_files(
    directory: &Path,
    source_root: &Path,
    entry: &Path,
    root_candidate: Option<&Path>,
    candidates: &[RouterCandidate],
) -> Result<(), String> {
    let Some((router_stack, router_exec)) = crate::stacks::route_execution_stacks().next() else {
        return Err("no route-execution stack is declared in stacks.toml".into());
    };
    let config = json!({
        "sourceRoot": source_root,
        "entry": entry,
        "rootCandidate": root_candidate,
        "router": {
            "stackId": router_stack.id,
            "packages": router_stack.packages,
            "primaryPackage": router_exec.primary_package,
            "domSubpath": router_exec.dom_subpath,
            "runtimePackage": router_exec.runtime_package,
            "domClientPackage": router_exec.dom_client_package,
            "factories": router_exec.factories,
            "pathFactories": router_exec.path_factories,
            "hashFactories": router_exec.hash_factories,
            "routesComponent": router_exec.routes_component,
            "routesHook": router_exec.routes_hook,
            "pathRouterComponents": router_exec.path_router_components,
            "hashRouterComponents": router_exec.hash_router_components,
            "routeComponent": router_exec.route_component,
            "redirectComponent": router_exec.redirect_component,
        },
        "routers": candidates.iter().map(|candidate| json!({
            "path": candidate.path,
            "absolute": candidate.absolute,
            "invokes": candidate.invokes,
        })).collect::<Vec<_>>()
    });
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
    fs::write(directory.join("probe-runtime.mjs"), PROBE_RUNTIME).map_err(|e| e.to_string())?;
    fs::write(
        directory.join("module-resolution.mjs"),
        VITE_MODULE_RESOLUTION,
    )
    .map_err(|e| e.to_string())?;
    fs::write(directory.join("build-probe.mjs"), PROBE_BUILD).map_err(|e| e.to_string())?;
    Ok(())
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
) -> Result<Value, String> {
    let directory = tempfile::tempdir().map_err(|e| e.to_string())?;
    let entry = if entry.is_absolute() {
        entry.to_path_buf()
    } else {
        source_root.join(entry)
    };
    let root_candidate = application_root_candidate(source_root, &entry, model, candidates);
    write_probe_files(
        directory.path(),
        source_root,
        &entry,
        root_candidate.as_deref(),
        candidates,
    )?;
    let build = directory.path().join("build-probe.mjs");
    let mut command = Command::new(node_program());
    command
        .arg(&build)
        .arg("--project")
        .arg(project)
        .arg("--config")
        .arg(directory.path().join("probe-config.json"))
        .arg("--out")
        .arg(directory.path().join("artifact"))
        .current_dir(directory.path())
        .env_clear()
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .env("HOME", directory.path());
    let output = run_bounded(&mut command, Duration::from_secs(20), "route probe build")?;
    if !output.status.success() {
        return Err(format!(
            "route probe build failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let artifact = directory.path().join("artifact");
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
    .map_err(|error| format!("route probe execution failed: {error}"))?;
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
