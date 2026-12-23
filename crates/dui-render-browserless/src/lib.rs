//! Browserless JavaScript execution probe behind the existing `Renderer` port.
//!
//! The adapter executes the already-built client module graph in a short-lived Node
//! process. It never starts a browser, app server, emulator, or dev server. The worker
//! bundle is self-contained apart from Node itself and is written only to a temporary
//! execution directory.

use dui_ports::{
    BrowserlessExecutionJob, BrowserlessExecutionOutput, BrowserlessServerRenderJob,
    BrowserlessServerRenderOutput, Renderer,
};
use serde_json::Value;
use std::{
    error::Error,
    fs,
    io::ErrorKind,
    path::PathBuf,
    process::{Command, Stdio},
    time::Duration,
};

pub mod budget;
mod process;
mod snapshot;

use process::{
    execution_error, old_space_mebibytes, permission_path, resolve_program, rss_safety_cap_bytes,
    run_bounded_process,
};

const WORKER: &str = include_str!(concat!(env!("OUT_DIR"), "/browserless-worker.js"));
const SERVER_WORKER: &str = include_str!(concat!(env!("OUT_DIR"), "/browserless-server-worker.js"));
const XHR_SYNC_WORKER_STUB: &str = "\"use strict\";\n// Network-capable sync XHR is disabled in dui's sandbox.\nprocess.exit(0);\n";

#[derive(Default)]
pub struct BrowserlessRenderer {
    node: Option<PathBuf>,
}

impl BrowserlessRenderer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_node(node: PathBuf) -> Self {
        Self { node: Some(node) }
    }

    fn node(&self) -> PathBuf {
        self.node.clone().unwrap_or_else(|| PathBuf::from("node"))
    }
}

fn posix_locale(language: &str) -> String {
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

impl Renderer for BrowserlessRenderer {
    fn capture(
        &mut self,
        _spec: &Value,
        _input: &Value,
        _width: u32,
        _image: &std::path::Path,
    ) -> Result<Value, Box<dyn Error>> {
        Err(execution_error(
            "browserless execution is a DOM probe, not a pixel capture renderer",
        ))
    }

    fn execute_browserless(
        &mut self,
        job: &BrowserlessExecutionJob,
    ) -> Result<BrowserlessExecutionOutput, Box<dyn Error>> {
        self.execute_browserless_with_resize(job, None)
    }

    fn execute_browserless_with_resize(
        &mut self,
        job: &BrowserlessExecutionJob,
        measure: Option<&mut dui_ports::ResizeMeasurement<'_>>,
    ) -> Result<BrowserlessExecutionOutput, Box<dyn Error>> {
        let directory = tempfile::tempdir()?;
        let worker = directory.path().join("worker.js");
        fs::write(&worker, WORKER)?;
        // jsdom resolves this file at module initialization. It is never used because the
        // controlled XHR below is installed before application code runs; the stub exists
        // only to satisfy that resolution without carrying a network-capable worker.
        fs::write(
            directory.path().join("xhr-sync-worker.js"),
            XHR_SYNC_WORKER_STUB,
        )?;
        let state = directory.path().join("state.json");
        fs::write(&state, serde_json::to_vec(&job.state)?)?;
        let output_path = directory.path().join("execution.json");
        let mut command = Command::new(resolve_program(&self.node()));
        command
            .arg("--experimental-vm-modules")
            .arg("--battery-saver-mode")
            .arg(format!(
                "--max-old-space-size={}",
                old_space_mebibytes(job.memory_cap_bytes)
            ))
            .arg(&worker)
            .arg("--html")
            .arg(&job.html)
            .arg("--root")
            .arg(&job.artifact_root)
            .arg("--out")
            .arg(&output_path)
            .arg("--base-url")
            .arg(&job.base_url)
            .arg("--width")
            .arg(job.width.to_string())
            .arg("--height")
            .arg(job.height.to_string())
            .arg("--state-json")
            .arg(&state)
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
        command
            .current_dir(&job.artifact_root)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .env_clear()
            .env("TZ", "UTC")
            .env("HOME", directory.path());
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
        if measure.is_some() {
            command.arg("--resize-measurement").stdin(Stdio::piped());
        }
        let child = command.spawn()?;
        let (output, cpu) = run_bounded_process(
            child,
            job.timeout,
            rss_safety_cap_bytes(job.memory_cap_bytes),
            job.cancellation.as_ref(),
            measure,
        )?;
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        if !output.status.success() {
            return Err(execution_error(format!(
                "execution-crashed: worker exited with {}: {}",
                output.status,
                stderr.trim()
            )));
        }
        let metadata = fs::metadata(&output_path).map_err(|error| {
            std::io::Error::new(
                ErrorKind::NotFound,
                format!("execution-crashed: no output tree: {error}"),
            )
        })?;
        if metadata.len() > job.output_size_cap_bytes {
            return Err(execution_error(format!(
                "output-size-cap-exceeded: {} bytes exceeds {} bytes",
                metadata.len(),
                job.output_size_cap_bytes
            )));
        }
        let bytes = fs::read(&output_path)?;
        let mut value: Value = serde_json::from_slice(&bytes)?;
        record_cpu(&mut value, cpu);
        Ok(BrowserlessExecutionOutput {
            output: value,
            stderr: stderr.to_string(),
        })
    }

    fn render_browserless_server(
        &mut self,
        job: &BrowserlessServerRenderJob,
    ) -> Result<BrowserlessServerRenderOutput, Box<dyn Error>> {
        let directory = tempfile::tempdir()?;
        let worker = directory.path().join("server-worker.js");
        fs::write(&worker, SERVER_WORKER)?;
        let state = directory.path().join("state.json");
        fs::write(&state, serde_json::to_vec(&job.state)?)?;
        let output_path = directory.path().join("server-render.json");
        let temp_root = permission_path(directory.path());
        let mut read_roots = vec![
            temp_root.clone(),
            permission_path(&job.build_output_root),
            permission_path(&job.server_entry),
        ];
        if let Some(values) = job.state.get("serverReadRoots").and_then(Value::as_array) {
            read_roots.extend(
                values
                    .iter()
                    .filter_map(Value::as_str)
                    .map(std::path::Path::new)
                    .map(permission_path),
            );
        }
        read_roots.sort();
        read_roots.dedup();
        let mut command = Command::new(resolve_program(&self.node()));
        command.arg("--permission").arg("--battery-saver-mode");
        for root in read_roots {
            command.arg(format!("--allow-fs-read={}", root.display()));
        }
        command
            .arg(format!("--allow-fs-write={}", temp_root.display()))
            .arg(format!(
                "--max-old-space-size={}",
                old_space_mebibytes(job.memory_cap_bytes)
            ))
            .arg(permission_path(&worker))
            .arg("--root")
            .arg(permission_path(&job.build_output_root))
            .arg("--entry")
            .arg(permission_path(&job.server_entry))
            .arg("--url")
            .arg(&job.request_url)
            .arg("--state-json")
            .arg(permission_path(&state))
            .arg("--heap-cap-bytes")
            .arg(job.memory_cap_bytes.to_string())
            .arg("--out")
            .arg(permission_path(&output_path))
            .current_dir(permission_path(&job.build_output_root))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .env_clear()
            .env("TZ", "UTC")
            .env("HOME", directory.path())
            .env("NODE_ENV", "production");
        let child = command.spawn()?;
        let (output, _cpu) = run_bounded_process(
            child,
            job.timeout,
            rss_safety_cap_bytes(job.memory_cap_bytes),
            job.cancellation.as_ref(),
            None,
        )?;
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        if !output.status.success() {
            return Err(execution_error(format!(
                "execution-crashed: server worker exited with {}: {}",
                output.status,
                stderr.trim()
            )));
        }
        let metadata = fs::metadata(&output_path).map_err(|error| {
            std::io::Error::new(
                ErrorKind::NotFound,
                format!("execution-crashed: no server-render output: {error}"),
            )
        })?;
        if metadata.len() > job.output_size_cap_bytes {
            return Err(execution_error(format!(
                "output-size-cap-exceeded: {} bytes exceeds {} bytes",
                metadata.len(),
                job.output_size_cap_bytes
            )));
        }
        let value: Value = serde_json::from_slice(&fs::read(&output_path)?)?;
        Ok(BrowserlessServerRenderOutput {
            output: value,
            stderr,
        })
    }
}

#[cfg(test)]
mod tests;
