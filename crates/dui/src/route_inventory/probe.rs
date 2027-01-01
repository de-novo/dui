//! Runs the two steps that need JavaScript: the bundler of the project, and its route module in
//! the bounded runtime.

use crate::browserless_execution::{
    execute_browserless_probe, node_program, run_bounded, step_failure,
};
use crate::failure;
use crate::replay::io;
use dui_render_browserless::budget::ProcessBudget;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

const PROBE_GLOBAL: &str = "__duiFrameworkRouteProbe";
const BUNDLE: &str = include_str!(concat!(env!("OUT_DIR"), "/route-inventory/bundle.mjs"));

type Step<T> = Result<T, (u8, Value)>;

pub(super) fn failed(reason: impl std::fmt::Display) -> (u8, Value) {
    failure(3, &format!("framework route inventory failed: {reason}"))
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

/// One bundle to write. `followed` names the dynamic imports that become part of it.
#[derive(Serialize)]
pub(super) struct Build {
    pub options: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub followed: Option<Value>,
}

/// A file that the bundler wrote, and the module that it stands for.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Output {
    pub file: String,
    pub entry_point: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct Built {
    pub error: Option<String>,
    #[serde(default)]
    pub outputs: Vec<Output>,
}

/// Bundles with the esbuild of the project. The answer is `None` if it has none.
pub(super) fn bundle(
    app: &Path,
    work: &Path,
    packages: &[String],
    builds: &[Build],
) -> Step<Option<Vec<Built>>> {
    #[derive(Deserialize)]
    struct Answer {
        found: bool,
        builds: Vec<Built>,
    }
    let (script, job) = (work.join("bundle.mjs"), work.join("bundle.json"));
    fs::write(&script, BUNDLE).map_err(io)?;
    let text = json!({"app":app,"packages":packages,"builds":builds}).to_string();
    fs::write(&job, text).map_err(io)?;
    let mut command = Command::new(node_program());
    command
        .arg("--max-old-space-size=512")
        .args([&script, &job])
        .current_dir(work)
        .env_clear()
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .env("HOME", work);
    let limit = Duration::from_secs(30);
    let output = run_bounded(&mut command, limit, "framework route inventory")
        .map_err(|e| step_failure("framework route inventory failed", &e))?;
    if !output.status.success() {
        return Err(failed(String::from_utf8_lossy(&output.stderr).trim()));
    }
    let answer: Answer =
        serde_json::from_slice(&output.stdout).map_err(|e| failure(3, &e.to_string()))?;
    Ok(answer.found.then_some(answer.builds))
}

/// The work the routes module of a project may do, the one step that runs code of the project.
pub(super) fn probe_budget() -> ProcessBudget {
    ProcessBudget::cpu(Duration::from_secs(10))
}

/// What the worker saw in the route module.
pub(super) struct Observation {
    probe: Value,
    /// Requests and errors of the module, for the report.
    pub execution: Option<Value>,
}
impl Observation {
    /// The data of the route module, or why it has none.
    pub fn result<T: for<'a> Deserialize<'a>>(&self) -> Result<T, String> {
        let reason = if self.probe["status"] == "ok" {
            match serde_json::from_str(self.probe["result"].as_str().unwrap_or_default()) {
                Ok(result) => return Ok(result),
                Err(error) => error.to_string(),
            }
        } else {
            let texts = ["error", "message"].map(|key| self.probe[key].as_str());
            let reason = texts.into_iter().flatten().find(|text| !text.is_empty());
            let absent = "the confined route probe did not produce evidence";
            reason.unwrap_or(absent).to_owned()
        };
        Err(execution_failed(reason))
    }
    /// The setup modules that threw: their specifiers and errors.
    pub fn setup_errors(&self) -> impl Iterator<Item = (&str, &str)> {
        let rows = self.probe["setupErrors"].as_array().into_iter().flatten();
        rows.filter_map(|row| Some((row["specifier"].as_str()?, row["error"].as_str()?)))
    }
}
pub(super) fn execution_failed(reason: impl std::fmt::Display) -> String {
    format!("framework route inventory execution failed: {reason}")
}

/// Executes the prepared modules in the artifact folder and returns what they told.
pub(super) fn observe(
    project: &Path,
    work: &Path,
    artifact: &Path,
    evidence: &Value,
    budget: ProcessBudget,
) -> Step<Observation> {
    let html = work.join("index.html");
    fs::write(&html, "<!doctype html><html><body></body></html>").map_err(io)?;
    // Only JavaScript has the dynamic import expression.
    let bridge = crate::executed_routes::route_bridge().map_err(failed)?;
    let import = "module => import(module)";
    let call = format!("{bridge}await observeTable({evidence}, {PROBE_GLOBAL:?}, {import});\n");
    fs::write(artifact.join("probe-entry.js"), call).map_err(io)?;
    let mut output = execute_browserless_probe(
        artifact.to_path_buf(),
        html,
        Some("/probe-entry.js".into()),
        Some(project.to_path_buf()),
        Some(PROBE_GLOBAL.into()),
        budget,
    )
    .map_err(|error| step_failure("framework route inventory execution failed", &error))?
    .output;
    let mut execution = serde_json::Map::new();
    for key in ["network", "errors"] {
        let value = output[key].take();
        if value.is_object() || value.as_array().is_some_and(|list| !list.is_empty()) {
            execution.insert(key.into(), value);
        }
    }
    Ok(Observation {
        probe: output["probe"].take(),
        execution: (!execution.is_empty()).then_some(Value::Object(execution)),
    })
}
