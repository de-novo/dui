//! Runs the route module of a project in the bounded runtime.

use crate::browserless_execution::{
    execute_browserless_probe, node_program, run_bounded, step_failure,
};
use crate::failure;
use crate::replay::io;
use dui_render_browserless::budget::ProcessBudget;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

const PROBE_GLOBAL: &str = "__duiFrameworkRouteProbe";

pub(super) fn run_inventory_step(
    script: &Path,
    project: &Path,
    work: &Path,
    mode: &str,
) -> Result<Value, (u8, Value)> {
    let mut command = Command::new(node_program());
    command
        .arg("--max-old-space-size=512")
        .arg(script)
        .arg(mode)
        .arg(project)
        .arg(work)
        .current_dir(work)
        .env_clear()
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .env("HOME", work);
    let output = run_bounded(
        &mut command,
        Duration::from_secs(30),
        "framework route inventory",
    )
    .map_err(|e| step_failure("framework route inventory failed", &e))?;
    if !output.status.success() {
        return Err(failure(
            3,
            &format!(
                "framework route inventory failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ),
        ));
    }
    serde_json::from_slice(&output.stdout).map_err(|e| failure(3, &e.to_string()))
}

pub(super) fn checked_body(body: Value) -> Result<Value, (u8, Value)> {
    if body["status"] == "error" {
        let message = body["message"]
            .as_str()
            .unwrap_or("unknown extraction error");
        return Err(failure(
            3,
            &format!("framework route inventory failed: {message}"),
        ));
    }
    if body["status"] != "ok" {
        return Err(failure(
            3,
            "framework route inventory returned an unknown status",
        ));
    }
    Ok(body)
}

fn write_json(path: &Path, value: &Value) -> Result<(), (u8, Value)> {
    let bytes = serde_json::to_vec_pretty(value).map_err(|e| failure(3, &e.to_string()))?;
    fs::write(path, bytes).map_err(io)
}

pub(super) fn package_declares_framework(project: &Path) -> bool {
    let Ok(text) = fs::read_to_string(project.join("package.json")) else {
        return false;
    };
    let Ok(package) = serde_json::from_str::<Value>(&text) else {
        return false;
    };
    crate::stacks::package_declares_any(&package, crate::stacks::route_inventory_packages(), true)
}

/// Writes the adapter and the facts it reads; the answer is the program to run.
pub(super) fn write_adapter(work: &Path) -> Result<PathBuf, (u8, Value)> {
    for (name, text) in [
        (
            "inventory.mjs",
            include_str!(concat!(env!("OUT_DIR"), "/route-inventory/inventory.mjs")),
        ),
        (
            "navigation.mjs",
            include_str!(concat!(env!("OUT_DIR"), "/route-inventory/navigation.mjs")),
        ),
        (
            "server-contracts.json",
            include_str!("../../../../rules/server-render.json"),
        ),
        ("stacks-metadata.json", crate::stacks::METADATA_JSON),
        (
            "build-configs.json",
            include_str!(concat!(env!("OUT_DIR"), "/stacks-build-configs.json")),
        ),
        (
            "route-records.json",
            include_str!(concat!(env!("OUT_DIR"), "/stacks-route-records.json")),
        ),
    ] {
        fs::write(work.join(name), text).map_err(io)?;
    }
    Ok(work.join("inventory.mjs"))
}

/// The work the routes module of a project may do, the one step that runs code of the project.
pub(super) fn probe_budget() -> ProcessBudget {
    ProcessBudget::cpu(Duration::from_secs(10))
}

/// Executes the prepared module and leaves what it told for the adapter.
pub(super) fn probe_routes(
    project: &Path,
    work: &Path,
    artifact_root: PathBuf,
    html: PathBuf,
    module: String,
    budget: ProcessBudget,
) -> Result<(), (u8, Value)> {
    let execution = execute_browserless_probe(
        artifact_root,
        html,
        Some(module),
        Some(project.to_path_buf()),
        Some(PROBE_GLOBAL.into()),
        budget,
    )
    .map_err(|error| step_failure("framework route inventory execution failed", &error))?;
    let probe = execution
        .output
        .get("probe")
        .cloned()
        .unwrap_or(Value::Null);
    write_json(&work.join("probe.json"), &probe)?;
    let execution_evidence = json!({
        "errors": execution.output.get("errors").cloned().unwrap_or(Value::Null),
        "moduleError": execution.output.get("moduleError").cloned().unwrap_or(Value::Null),
        "modules": execution.output.get("modules").cloned().unwrap_or(Value::Null),
        "network": execution.output.get("network").cloned().unwrap_or(Value::Null),
    });
    write_json(&work.join("execution-evidence.json"), &execution_evidence)
}
