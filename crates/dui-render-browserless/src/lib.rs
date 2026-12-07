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
    fmt, fs,
    io::ErrorKind,
    path::PathBuf,
    process::{Command, Stdio},
    sync::atomic::Ordering,
    thread,
    time::{Duration, Instant},
};

const WORKER: &str = include_str!(concat!(env!("OUT_DIR"), "/browserless-worker.js"));
const SERVER_WORKER: &str = include_str!(concat!(env!("OUT_DIR"), "/browserless-server-worker.js"));
const XHR_SYNC_WORKER_STUB: &str = "\"use strict\";\n// Network-capable sync XHR is disabled in dui's sandbox.\nprocess.exit(0);\n";

#[derive(Debug)]
struct ExecutionError(String);

impl fmt::Display for ExecutionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.description())
    }
}

impl ExecutionError {
    fn description(&self) -> &str {
        &self.0
    }
}

impl Error for ExecutionError {}

fn execution_error(reason: impl Into<String>) -> Box<dyn Error> {
    Box::new(ExecutionError(reason.into()))
}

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

#[cfg(target_os = "linux")]
fn rss_bytes(pid: u32) -> Option<u64> {
    let status = fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    let line = status.lines().find(|line| line.starts_with("VmRSS:"))?;
    let kb = line.split_whitespace().nth(1)?.parse::<u64>().ok()?;
    Some(kb.saturating_mul(1024))
}

#[cfg(not(target_os = "linux"))]
fn rss_bytes(pid: u32) -> Option<u64> {
    let output = Command::new("ps")
        .args(["-o", "rss=", "-p"])
        .arg(pid.to_string())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let kb = String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse::<u64>()
        .ok()?;
    Some(kb.saturating_mul(1024))
}

fn resolve_program(program: &std::path::Path) -> PathBuf {
    if program.is_absolute() || program.components().count() > 1 {
        return program.to_path_buf();
    }
    let Some(paths) = std::env::var_os("PATH") else {
        return program.to_path_buf();
    };
    for directory in std::env::split_paths(&paths) {
        let candidate = directory.join(program);
        if candidate.is_file() {
            return candidate;
        }
    }
    program.to_path_buf()
}

fn old_space_mebibytes(memory_cap_bytes: u64) -> u64 {
    let mib = memory_cap_bytes / (1024 * 1024);
    (mib.saturating_mul(3) / 4).clamp(64, 384)
}

fn posix_locale(language: &str) -> String {
    let mut locale = language.replace('-', "_");
    if !locale.contains('.') {
        locale.push_str(".UTF-8");
    }
    locale
}

fn terminated_reason(
    started: Instant,
    timeout: Duration,
    rss: Option<u64>,
    memory_cap_bytes: u64,
) -> Option<String> {
    if started.elapsed() > timeout {
        return Some(format!("timeout-exceeded after {} ms", timeout.as_millis()));
    }
    if let Some(rss) = rss
        && rss > memory_cap_bytes
    {
        return Some(format!(
            "memory-cap-exceeded: rss {} bytes exceeds {} bytes",
            rss, memory_cap_bytes
        ));
    }
    None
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
            .arg(&state);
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
        let mut child = command.spawn()?;
        let started = Instant::now();
        let mut killed_reason = None;
        loop {
            if child.try_wait()?.is_some() {
                break;
            }
            let pid = child.id();
            let cancelled = job
                .cancellation
                .as_ref()
                .is_some_and(|flag| flag.load(Ordering::Relaxed))
                .then(|| "execution-cancelled: stale hot-reload generation".to_owned());
            if let Some(reason) = cancelled.or_else(|| {
                terminated_reason(started, job.timeout, rss_bytes(pid), job.memory_cap_bytes)
            }) {
                let _ = child.kill();
                killed_reason = Some(reason);
                break;
            }
            thread::sleep(Duration::from_millis(5));
        }
        let output = child.wait_with_output()?;
        if let Some(reason) = killed_reason {
            return Err(execution_error(reason));
        }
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
        let value: Value = serde_json::from_slice(&bytes)?;
        if let Some(module_error) = value.get("moduleError").and_then(Value::as_object) {
            let message = module_error
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("unknown module error");
            return Err(execution_error(format!("execution-crashed: {message}")));
        }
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
        let mut command = Command::new(resolve_program(&self.node()));
        command
            .arg(format!(
                "--max-old-space-size={}",
                old_space_mebibytes(job.memory_cap_bytes)
            ))
            .arg(&worker)
            .arg("--root")
            .arg(&job.build_output_root)
            .arg("--entry")
            .arg(&job.server_entry)
            .arg("--url")
            .arg(&job.request_url)
            .arg("--state-json")
            .arg(&state)
            .arg("--out")
            .arg(&output_path)
            .current_dir(&job.build_output_root)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .env_clear()
            .env("TZ", "UTC")
            .env("HOME", directory.path())
            .env("NODE_ENV", "production");
        let mut child = command.spawn()?;
        let started = Instant::now();
        let mut killed_reason = None;
        loop {
            if child.try_wait()?.is_some() {
                break;
            }
            let pid = child.id();
            let cancelled = job
                .cancellation
                .as_ref()
                .is_some_and(|flag| flag.load(Ordering::Relaxed))
                .then(|| "execution-cancelled: stale hot-reload generation".to_owned());
            if let Some(reason) = cancelled.or_else(|| {
                terminated_reason(started, job.timeout, rss_bytes(pid), job.memory_cap_bytes)
            }) {
                let _ = child.kill();
                killed_reason = Some(reason);
                break;
            }
            thread::sleep(Duration::from_millis(5));
        }
        let output = child.wait_with_output()?;
        if let Some(reason) = killed_reason {
            return Err(execution_error(reason));
        }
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
mod tests {
    use super::*;

    #[test]
    fn old_space_leaves_headroom_inside_the_rss_cap() {
        assert_eq!(old_space_mebibytes(512 * 1024 * 1024), 384);
        assert_eq!(old_space_mebibytes(64 * 1024 * 1024), 64);
    }

    #[test]
    fn posix_locale_preserves_the_selected_bcp47_tag() {
        assert_eq!(posix_locale("ko-KR"), "ko_KR.UTF-8");
        assert_eq!(posix_locale("zh-Hant-TW"), "zh_Hant_TW.UTF-8");
    }
}
