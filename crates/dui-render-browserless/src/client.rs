//! The client worker: executes the built client graph of one document.

use crate::budget::ProcessBudget;
use crate::process::{
    old_space_mebibytes, resolve_program, rss_safety_cap_bytes, run_bounded_process, worker_output,
};
use crate::{last_words, running, stuck};
use dui_ports::{BrowserlessExecutionJob, BrowserlessExecutionOutput, ResizeMeasurement, TimeZone};
use serde_json::Value;
use std::{
    error::Error,
    fs,
    path::Path,
    process::{Command, Stdio},
    time::Duration,
};

const WORKER: &str = include_str!(concat!(env!("OUT_DIR"), "/browserless-worker.js"));
const XHR_SYNC_WORKER_STUB: &str = "\"use strict\";\n// Network-capable sync XHR is disabled in dui's sandbox.\nprocess.exit(0);\n";

#[cfg(not(rust_dom))]
#[test]
fn the_shipped_worker_has_no_rust_dom() {
    assert!(!WORKER.contains("the Rust DOM"), "DUI_RUST_DOM is off");
    assert!(WORKER.contains("jsdom"));
}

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
    node: &Path,
    job: &BrowserlessExecutionJob,
    directory: &Path,
) -> Command {
    // `rust-dom suites` counts the tests whose output has this line.
    #[cfg(rust_dom)]
    eprintln!("a page runs on the Rust DOM");
    let mut command = Command::new(resolve_program(node));
    command
        .arg("--experimental-vm-modules")
        .arg("--battery-saver-mode")
        .arg(format!(
            "--max-old-space-size={}",
            old_space_mebibytes(job.memory_cap_bytes)
        ))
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
        .arg(job.memory_cap_bytes.to_string())
        // The worker ends when this process is gone.
        .arg("--caller")
        .arg(std::process::id().to_string());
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
    if let Some(address) = job.served_address {
        command.arg("--served-address").arg(address.to_string());
    }
    if let Some(now) = job.fixed_now {
        command.arg("--fixed-now").arg(now.to_string());
    }
    command
        .current_dir(&job.artifact_root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(last_words::errors_of(directory))
        .env_clear()
        .env("HOME", directory);
    match &job.time_zone {
        TimeZone::Utc => command.env("TZ", "UTC"),
        TimeZone::Recorded(zone) => command.env("TZ", zone),
        // Without the variable the worker asks the system.
        TimeZone::Computer => command.envs(std::env::var_os("TZ").map(|zone| ("TZ", zone))),
    };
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

pub(crate) struct DiagnosticInputs {
    pub fixed_now: Option<i64>,
    pub seed: Option<u32>,
}

pub(crate) fn execute(
    node: &Path,
    job: &BrowserlessExecutionJob,
    measure: Option<&mut ResizeMeasurement<'_>>,
    watch: Option<&crate::OpeningWatch>,
    diagnostic: Option<DiagnosticInputs>,
) -> Result<BrowserlessExecutionOutput, Box<dyn Error>> {
    let directory = worker_directory(job)?;
    let mut command = worker_command(node, job, directory.path());
    if let Some(DiagnosticInputs { fixed_now, seed }) = diagnostic {
        // Keep the example's JSON data separate from annotated provenance probes.
        command.env("DUI_JSON_PROBE", "1");
        if let Some(now) = fixed_now {
            command.arg("--fixed-now").arg(now.to_string());
        }
        if let Some(seed) = seed {
            command.arg("--seed").arg(seed.to_string());
        }
    }
    if measure.is_some() {
        command.arg("--resize-measurement").stdin(Stdio::piped());
    }
    let (child, _running) = running::start(&mut command)?;
    let mut work = watch.map(|_| stuck::Work::opening(job.timeout));
    let mut sample = |usage| {
        if let (Some(work), Some(watch)) = (&mut work, watch)
            && let Some(stuck::Found::Long(over)) = work.sample(usage)
            && let Some(send) = watch.upgrade()
        {
            let _ = send.send((stuck::loaded_so_far(directory.path()), over));
        }
    };
    let ended = run_bounded_process(
        child,
        ProcessBudget::cpu(job.timeout)
            .with_wall_backstop(job.wall_backstop)
            .with_memory_cap(rss_safety_cap_bytes(job.memory_cap_bytes)),
        job.cancellation.as_ref(),
        measure,
        &mut sample,
    );
    if let Some(mut work) = work {
        work.end();
    }
    let ended = match ended {
        Ok(ended) => ended,
        Err(error) => {
            let reason = error.to_string();
            let output = stuck::report(&reason, directory.path()).filter(|_| job.served);
            return output
                .ok_or(error)
                .map(|output| BrowserlessExecutionOutput {
                    output,
                    stderr: String::new(),
                });
        }
    };
    let (mut value, stderr) = worker_output(
        &ended.output,
        &directory.path().join("execution.json"),
        job.output_size_cap_bytes,
        ("worker", "output tree"),
    )?;
    record_cpu(&mut value, ended.cpu);
    if let Some(refused) = ended.refused
        && let Some(metrics) = value.get_mut("metrics").and_then(Value::as_object_mut)
    {
        metrics.insert("layouts".into(), serde_json::json!({"refused": refused}));
    }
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
    fs::write(directory.path().join("worker.js"), WORKER)?;
    // jsdom resolves this file at module initialization. It is never used because the
    // controlled XHR below is installed before application code runs; the stub exists
    // only to satisfy that resolution without carrying a network-capable worker.
    fs::write(
        directory.path().join("xhr-sync-worker.js"),
        XHR_SYNC_WORKER_STUB,
    )?;
    fs::write(
        directory.path().join("state.json"),
        serde_json::to_vec(&worker_state(job))?,
    )?;
    Ok(directory)
}

/// The state of the job, with what dui's own HTML parser says about a page that repeats its
/// `html` or `body` tag. jsdom lets such a tag replace the values that are already there. The
/// worker reads a page of a running server itself.
fn worker_state(job: &BrowserlessExecutionJob) -> Value {
    const JOINED: &str = "_duiJoinedAttributes";
    let mut state = job.state.clone();
    let joined = match fs::read(&job.html) {
        Ok(html) if !job.served => {
            dui_core::html_parser::joined_structure_attributes(&String::from_utf8_lossy(&html))
        }
        _ => Vec::new(),
    };
    if let Some(fields) = state.as_object_mut() {
        fields.remove(JOINED);
        if !joined.is_empty() {
            fields.insert(JOINED.into(), serde_json::json!(joined));
        }
    }
    state
}
