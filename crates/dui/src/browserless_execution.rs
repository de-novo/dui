//! Shared bounded process and browserless probe execution helpers for source extraction shells.

use dui_ports::{BrowserlessExecutionJob, BrowserlessExecutionOutput};
use dui_render_browserless::budget;
use serde_json::json;
use std::{
    path::PathBuf,
    process::{Command, Stdio},
    time::Duration,
};

mod media;
mod pipe;
#[cfg(test)]
mod toolchain_pipes;
pub(crate) use media::bind_media;

pub(crate) fn node_program() -> String {
    if let Some(paths) = std::env::var_os("PATH") {
        for directory in std::env::split_paths(&paths) {
            for name in ["node", "node.exe"] {
                let candidate = directory.join(name);
                if candidate.is_file() {
                    return candidate.to_string_lossy().into_owned();
                }
            }
        }
    }
    "node".into()
}

/// Run `command` inside a CPU-time work budget (see `dui_render_browserless::budget`). A hit
/// returns `<reason> (<label>)`, whose reason starts with the limit's machine-readable code.
pub(crate) fn run_bounded(
    command: &mut Command,
    budget: Duration,
    label: &str,
) -> Result<std::process::Output, String> {
    run_within(command, budget::ProcessBudget::cpu(budget), label)
}

/// The same with a wall limit of its own.
pub(crate) fn run_within(
    command: &mut Command,
    limits: budget::ProcessBudget,
    label: &str,
) -> Result<std::process::Output, String> {
    command.stdin(Stdio::null());
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let (mut child, group) = crate::interrupt::spawn_private(command).map_err(|e| e.to_string())?;
    let deadline = pipe::Deadline::new(limits.wall_backstop);
    let stdout = child.stdout.take().expect("piped stdout");
    let stderr = child.stderr.take().expect("piped stderr");
    let stdout_reader = std::thread::spawn(move || pipe::drain(deadline, stdout, 64 << 20));
    let stderr_reader = std::thread::spawn(move || pipe::diagnostics(deadline, stderr));
    let waited = budget::wait_within(&mut child, limits, None);
    // A Vite plugin may have spawned a helper which still owns both output pipes.
    drop(group);
    let status = child.wait().map_err(|e| e.to_string())?;
    let stdout = stdout_reader
        .join()
        .map_err(|_| "toolchain output reader stopped")?;
    let stderr = stderr_reader
        .join()
        .map_err(|_| "toolchain diagnostic reader stopped")?;
    let usage = waited
        .map_err(|e| e.to_string())?
        .map_err(|hit| format!("{hit} ({label})"))?;
    if deadline.elapsed() {
        let hit = budget::LimitHit::WallClock {
            limit: limits.wall_backstop,
            cpu: Some(usage.cpu),
        };
        return Err(format!("{hit} ({label})"));
    }
    let (stdout, overflow) = stdout.map_err(|e| e.to_string())?;
    if overflow {
        return Err(format!(
            "output-size-cap-exceeded: toolchain stdout exceeds 64 MiB ({label})"
        ));
    }
    let stderr = stderr.map_err(|e| e.to_string())?;
    Ok(std::process::Output {
        status,
        stdout,
        stderr,
    })
}

/// Execute one already-built module graph in the confined browserless worker and return its
/// serialized evidence. The artifact root remains read-only to the worker; mutable worker files
/// live in the renderer's own temporary directory.
pub(crate) fn execute_browserless_probe(
    artifact_root: PathBuf,
    html: PathBuf,
    module: Option<String>,
    project_root: Option<PathBuf>,
    probe_global: Option<String>,
    budget: budget::ProcessBudget,
) -> Result<BrowserlessExecutionOutput, String> {
    execute_browserless_probe_with_state(
        artifact_root,
        html,
        module,
        project_root,
        probe_global,
        budget,
        json!({"environment":{"language":"en-US"}}),
    )
}

pub(crate) fn execute_browserless_probe_with_state(
    artifact_root: PathBuf,
    html: PathBuf,
    module: Option<String>,
    project_root: Option<PathBuf>,
    probe_global: Option<String>,
    budget: budget::ProcessBudget,
    mut state: serde_json::Value,
) -> Result<BrowserlessExecutionOutput, String> {
    // Route probes have no viewport selection. Give them the same discrete
    // answers as a default expansion, preserving explicit legacy probe input.
    if state.is_object() && state.get("media").is_none() {
        bind_media(
            &mut state,
            Default::default(),
            dui_core::source_model::ColorScheme::Light,
        );
    }
    let mut renderer = dui_render_browserless::BrowserlessRenderer::new();
    let job = BrowserlessExecutionJob {
        artifact_root,
        html,
        module,
        project_root,
        base_url: "https://dui.local/".into(),
        served: false,
        served_address: None,
        time_zone: dui_ports::TimeZone::Utc,
        fixed_now: None,
        width: 1440,
        height: 920,
        state,
        bootstrap_js: None,
        measurement_feedback: None,
        probe_global,
        document_scripts: false,
        shell_classic_scripts: false,
        timeout: budget.cpu,
        wall_backstop: Some(budget.wall_backstop),
        memory_cap_bytes: 384 * 1024 * 1024,
        output_size_cap_bytes: 64 * 1024 * 1024,
        opened_with: None,
        cancellation: None,
    };
    dui_ports::Renderer::execute_browserless(&mut renderer, &job).map_err(|error| error.to_string())
}

/// `failure(3, "<context>: <reason>")` for a bounded step. When `reason` is a resource limit,
/// the body also names it as `resourceLimit`, so "ran out of its work budget" is never read
/// as "this project cannot be mapped".
pub(crate) fn step_failure(context: &str, reason: &str) -> (u8, serde_json::Value) {
    let (code, mut body) = crate::failure(3, &format!("{context}: {reason}"));
    if let Some(limit) = budget::resource_limit_of(reason) {
        body["resourceLimit"] = json!(limit);
    }
    (code, body)
}
