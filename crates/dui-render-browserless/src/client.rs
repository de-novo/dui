//! The client worker: executes the built client graph of one document.

use crate::budget::ProcessBudget;
use crate::process::{
    old_space_mebibytes, resolve_program, rss_safety_cap_bytes, run_bounded_process, worker_output,
};
use dui_ports::{BrowserlessExecutionJob, BrowserlessExecutionOutput, ResizeMeasurement};
use serde_json::Value;
use std::{
    error::Error,
    fs,
    path::Path,
    process::{Command, Stdio},
    time::Duration,
};

const WORKER: &str = include_str!(concat!(env!("OUT_DIR"), "/browserless-worker.js"));
/// The same worker, with Node's module names answered by the V8 engine's shims.
#[cfg(feature = "v8")]
const V8_WORKER: &str = include_str!(concat!(env!("OUT_DIR"), "/browserless-worker-v8.js"));

/// The program that runs the worker bundle.
#[derive(Clone, Copy)]
pub(crate) enum Program<'a> {
    /// A Node executable.
    Node(&'a Path),
    /// `dui` itself, whose child command runs the bundle in embedded V8.
    #[cfg(feature = "v8")]
    V8(&'a Path),
}

impl Program<'_> {
    fn worker(self) -> &'static str {
        match self {
            Program::Node(_) => WORKER,
            #[cfg(feature = "v8")]
            Program::V8(_) => V8_WORKER,
        }
    }

    fn command(self, memory_cap_bytes: u64) -> Command {
        let heap = format!(
            "--max-old-space-size={}",
            old_space_mebibytes(memory_cap_bytes)
        );
        match self {
            Program::Node(node) => {
                let mut command = Command::new(resolve_program(node));
                command
                    .arg("--experimental-vm-modules")
                    .arg("--battery-saver-mode")
                    .arg(heap);
                command
            }
            #[cfg(feature = "v8")]
            Program::V8(dui) => {
                let mut command = Command::new(dui);
                // The same V8 flags as the Node worker gets.
                command
                    .arg(crate::v8_engine::CHILD_COMMAND)
                    .arg("--battery-saver-mode")
                    .arg(heap);
                command
            }
        }
    }
}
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

pub(crate) fn worker_command(
    program: Program<'_>,
    job: &BrowserlessExecutionJob,
    directory: &Path,
) -> Command {
    let mut command = program.command(job.memory_cap_bytes);
    command
        .arg(directory.join("worker.js"))
        .arg("--html")
        .arg(&job.html)
        .arg("--root")
        .arg(&job.artifact_root)
        .arg("--out")
        .arg(directory.join("execution.json"))
        .arg("--base-url")
        .arg(&job.base_url)
        .arg("--width")
        .arg(job.width.to_string())
        .arg("--height")
        .arg(job.height.to_string())
        .arg("--state-json")
        .arg(directory.join("state.json"))
        .arg("--heap-cap-bytes")
        .arg(job.memory_cap_bytes.to_string());
    if let Some(project_root) = &job.project_root {
        command.arg("--project-root").arg(project_root);
    }
    if let Some(module) = &job.module {
        command.arg("--module").arg(module);
    }
    if let Some(bootstrap) = &job.bootstrap_js {
        command.arg("--bootstrap-js").arg(bootstrap);
    }
    if let Some(measurements) = &job.measurement_feedback {
        command.arg("--measurements").arg(measurements);
    }
    if let Some(probe_global) = &job.probe_global {
        command.arg("--probe-global").arg(probe_global);
    }
    if job.document_scripts {
        command.arg("--document-scripts");
    }
    if job.shell_classic_scripts {
        command.arg("--shell-classic-scripts");
    }
    if job.served {
        command.arg("--served");
    }
    command
        .current_dir(&job.artifact_root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env_clear()
        .env("TZ", "UTC")
        .env("HOME", directory);
    if let Some(language) = job
        .state
        .get("environment")
        .and_then(Value::as_object)
        .and_then(|environment| environment.get("language"))
        .and_then(Value::as_str)
    {
        let locale = posix_locale(language);
        command.env("LC_ALL", &locale).env("LANG", locale);
    }
    command
}

pub(crate) fn execute(
    program: Program<'_>,
    job: &BrowserlessExecutionJob,
    measure: Option<&mut ResizeMeasurement<'_>>,
) -> Result<BrowserlessExecutionOutput, Box<dyn Error>> {
    let directory = worker_directory(program, job)?;
    let mut command = worker_command(program, job, directory.path());
    if measure.is_some() {
        command.arg("--resize-measurement").stdin(Stdio::piped());
    }
    let child = command.spawn()?;
    let (output, cpu) = run_bounded_process(
        child,
        ProcessBudget::cpu(job.timeout)
            .with_wall_backstop(job.wall_backstop)
            .with_memory_cap(rss_safety_cap_bytes(job.memory_cap_bytes)),
        job.cancellation.as_ref(),
        measure,
    )?;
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
    program: Program<'_>,
    job: &BrowserlessExecutionJob,
) -> Result<tempfile::TempDir, Box<dyn Error>> {
    let directory = tempfile::tempdir()?;
    fs::write(directory.path().join("worker.js"), program.worker())?;
    // jsdom resolves this file at module initialization. It is never used because the
    // controlled XHR below is installed before application code runs; the stub exists
    // only to satisfy that resolution without carrying a network-capable worker.
    fs::write(
        directory.path().join("xhr-sync-worker.js"),
        XHR_SYNC_WORKER_STUB,
    )?;
    fs::write(
        directory.path().join("state.json"),
        serde_json::to_vec(&job.state)?,
    )?;
    Ok(directory)
}
