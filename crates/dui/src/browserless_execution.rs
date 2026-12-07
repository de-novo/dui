//! Shared bounded process and browserless probe execution helpers for source extraction shells.

use dui_ports::{BrowserlessExecutionJob, BrowserlessExecutionOutput};
use serde_json::json;
use std::{
    io::Read as _,
    path::PathBuf,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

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

pub(crate) fn run_bounded(
    command: &mut Command,
    timeout: Duration,
    label: &str,
) -> Result<std::process::Output, String> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn().map_err(|e| e.to_string())?;
    let mut stdout_pipe = child.stdout.take();
    let mut stderr_pipe = child.stderr.take();
    let stdout_reader = std::thread::spawn(move || {
        let mut out = Vec::new();
        if let Some(pipe) = stdout_pipe.as_mut() {
            let _ = pipe.read_to_end(&mut out);
        }
        out
    });
    let stderr_reader = std::thread::spawn(move || {
        let mut out = Vec::new();
        if let Some(pipe) = stderr_pipe.as_mut() {
            let _ = pipe.read_to_end(&mut out);
        }
        out
    });
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        if started.elapsed() > timeout {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!(
                "{label} timed out after {} ms",
                timeout.as_millis()
            ));
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    Ok(std::process::Output {
        status,
        stdout: stdout_reader.join().unwrap_or_default(),
        stderr: stderr_reader.join().unwrap_or_default(),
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
    timeout: Duration,
) -> Result<BrowserlessExecutionOutput, String> {
    let mut renderer = dui_render_browserless::BrowserlessRenderer::new();
    let job = BrowserlessExecutionJob {
        artifact_root,
        html,
        module,
        project_root,
        base_url: "https://dui.local/".into(),
        width: 1440,
        height: 920,
        state: json!({"environment":{"language":"en-US"}}),
        bootstrap_js: None,
        measurement_feedback: None,
        probe_global,
        document_scripts: false,
        shell_classic_scripts: false,
        timeout,
        memory_cap_bytes: 512 * 1024 * 1024,
        output_size_cap_bytes: 64 * 1024 * 1024,
        cancellation: None,
    };
    dui_ports::Renderer::execute_browserless(&mut renderer, &job).map_err(|error| error.to_string())
}
