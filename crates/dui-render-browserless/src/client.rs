//! The client worker: executes the built client graph of one document.

use crate::budget::ProcessBudget;
use crate::process::{
    old_space_mebibytes, resolve_program, rss_safety_cap_bytes, run_bounded_process, worker_output,
};
use crate::waiting;
use dui_ports::{BrowserlessExecutionJob, BrowserlessExecutionOutput, ResizeMeasurement};
use serde_json::Value;
use std::{
    error::Error,
    ffi::{OsStr, OsString},
    fs,
    path::Path,
    process::{Command, Stdio},
    time::Duration,
};

/// The client worker's entry, the entry of a worker that waits for its page, and what both share.
const WORKER: &str = include_str!(concat!(env!("OUT_DIR"), "/browserless-worker/worker.js"));
const WAITING_WORKER: &str = include_str!(concat!(
    env!("OUT_DIR"),
    "/browserless-worker/waiting-worker.js"
));
const RUNTIME: &str = include_str!(concat!(env!("OUT_DIR"), "/browserless-worker/runtime.js"));
const XHR_SYNC_WORKER_STUB: &str = "\"use strict\";\n// Network-capable sync XHR is disabled in dui's sandbox.\nprocess.exit(0);\n";

pub(crate) fn posix_locale(language: &str) -> String {
    let mut locale = language.replace('-', "_");
    if !locale.contains('.') {
        locale.push_str(".UTF-8");
    }
    locale
}

/// Record the worker's CPU time next to its own wall-clock metrics, so a run shows how much of
/// its work budget it used.
fn record_cpu(value: &mut Value, cpu: Duration) {
    if let Some(metrics) = value.get_mut("metrics").and_then(Value::as_object_mut) {
        metrics.insert(
            "cpuMs".into(),
            Value::from(u64::try_from(cpu.as_millis()).unwrap_or(u64::MAX)),
        );
    }
}

/// Node with the flags of every client worker, the environment that is fixed for its process and
/// the given home folder; no program and no page yet.
pub(crate) fn node_command(
    node: &Path,
    memory_cap_bytes: u64,
    language: Option<&str>,
    home: &Path,
) -> Command {
    let mut command = Command::new(resolve_program(node));
    command
        .arg("--experimental-vm-modules")
        .arg("--battery-saver-mode")
        .arg(format!(
            "--max-old-space-size={}",
            old_space_mebibytes(memory_cap_bytes)
        ))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env_clear()
        .env("TZ", "UTC")
        .env("HOME", home);
    if let Some(language) = language {
        let locale = posix_locale(language);
        command.env("LC_ALL", &locale).env("LANG", locale);
    }
    command
}

/// The language of the page's state: fixed for a worker's process (its locale).
pub(crate) fn job_language(job: &BrowserlessExecutionJob) -> Option<&str> {
    job.state
        .get("environment")
        .and_then(Value::as_object)
        .and_then(|environment| environment.get("language"))
        .and_then(Value::as_str)
}

pub(crate) fn worker_command(
    node: &Path,
    job: &BrowserlessExecutionJob,
    directory: &Path,
) -> Command {
    let mut command = node_command(node, job.memory_cap_bytes, job_language(job), directory);
    command
        .arg(directory.join("worker.js"))
        .args(worker_arguments(job, directory))
        .current_dir(&job.artifact_root)
        .stdin(Stdio::null());
    command
}

/// The worker's own arguments for `job`, with its input and result in `directory`.
pub(crate) fn worker_arguments(job: &BrowserlessExecutionJob, directory: &Path) -> Vec<OsString> {
    let mut arguments: Vec<OsString> = Vec::new();
    let mut pair = |name: &str, value: &OsStr| {
        arguments.push(name.into());
        arguments.push(value.to_os_string());
    };
    pair("--html", job.html.as_os_str());
    pair("--root", job.artifact_root.as_os_str());
    pair("--out", directory.join("execution.json").as_os_str());
    pair("--base-url", OsStr::new(&job.base_url));
    pair("--width", OsStr::new(&job.width.to_string()));
    pair("--height", OsStr::new(&job.height.to_string()));
    pair("--state-json", directory.join("state.json").as_os_str());
    pair(
        "--heap-cap-bytes",
        OsStr::new(&job.memory_cap_bytes.to_string()),
    );
    if let Some(project_root) = &job.project_root {
        pair("--project-root", project_root.as_os_str());
    }
    if let Some(module) = &job.module {
        pair("--module", OsStr::new(module));
    }
    if let Some(bootstrap) = &job.bootstrap_js {
        pair("--bootstrap-js", bootstrap.as_os_str());
    }
    if let Some(measurements) = &job.measurement_feedback {
        pair("--measurements", measurements.as_os_str());
    }
    if let Some(probe_global) = &job.probe_global {
        pair("--probe-global", OsStr::new(probe_global));
    }
    for (on, flag) in [
        (job.document_scripts, "--document-scripts"),
        (job.shell_classic_scripts, "--shell-classic-scripts"),
        (job.served, "--served"),
    ] {
        if on {
            arguments.push(flag.into());
        }
    }
    arguments
}

pub(crate) fn execute(
    node: &Path,
    job: &BrowserlessExecutionJob,
    measure: Option<&mut ResizeMeasurement<'_>>,
) -> Result<BrowserlessExecutionOutput, Box<dyn Error>> {
    let directory = worker_directory(job)?;
    // A worker that already waits for a page of this kind takes this one; else one starts now.
    // A worker that was waiting reads its program from its own folder, kept until it ends.
    let (child, waited, _program) = match waiting::take(node, job) {
        Some(worker) => {
            let given = worker.give(job, directory.path(), measure.is_some())?;
            (given.child, given.waited, Some(given.program))
        }
        None => {
            let mut command = worker_command(node, job, directory.path());
            if measure.is_some() {
                command.arg("--resize-measurement").stdin(Stdio::piped());
            }
            (command.spawn()?, Duration::ZERO, None)
        }
    };
    // The next page finds a worker waiting: it starts as soon as this page has its worker, so that it
    // has loaded when a page that follows at once needs it.
    waiting::prepare(node, job);
    let ran = run_bounded_process(
        child,
        // The budget counts from the page: what a waiting worker used before is added to it.
        ProcessBudget::cpu(job.timeout + waited)
            .with_wall_backstop(job.wall_backstop)
            .with_memory_cap(rss_safety_cap_bytes(job.memory_cap_bytes)),
        job.cancellation.as_ref(),
        measure,
    );
    let (output, cpu) = ran?;
    let cpu = cpu.saturating_sub(waited);
    let (mut value, stderr) = worker_output(
        &output,
        &directory.path().join("execution.json"),
        job.output_size_cap_bytes,
        ("worker", "output tree"),
    )?;
    record_cpu(&mut value, cpu);
    Ok(BrowserlessExecutionOutput {
        output: value,
        stderr,
    })
}

/// The private folder of one worker: its program, its input and later its result.
pub(crate) fn worker_directory(
    job: &BrowserlessExecutionJob,
) -> Result<tempfile::TempDir, Box<dyn Error>> {
    let directory = tempfile::tempdir()?;
    write_program(directory.path())?;
    fs::write(
        directory.path().join("state.json"),
        serde_json::to_vec(&job.state)?,
    )?;
    Ok(directory)
}

/// The worker's program files in `directory`: both entries and what they share.
pub(crate) fn write_program(directory: &Path) -> Result<(), Box<dyn Error>> {
    fs::write(directory.join("worker.js"), WORKER)?;
    fs::write(directory.join("waiting-worker.js"), WAITING_WORKER)?;
    fs::write(directory.join("runtime.js"), RUNTIME)?;
    // jsdom resolves this file at module initialization. It is never used because the
    // controlled XHR below is installed before application code runs; the stub exists
    // only to satisfy that resolution without carrying a network-capable worker.
    fs::write(directory.join("xhr-sync-worker.js"), XHR_SYNC_WORKER_STUB)?;
    Ok(())
}
