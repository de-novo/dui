//! The confined server worker: renders the HTML of one route from the built server entry.

use crate::process::{
    execution_error, old_space_mebibytes, permission_path, resolve_program, rss_safety_cap_bytes,
    run_bounded_process,
};
use dui_ports::{BrowserlessServerRenderJob, BrowserlessServerRenderOutput};
use serde_json::Value;
use std::{
    error::Error,
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

const SERVER_WORKER: &str = include_str!(concat!(env!("OUT_DIR"), "/browserless-server-worker.js"));

/// Every directory or file the permission model lets the server worker read.
fn read_roots(job: &BrowserlessServerRenderJob, directory: &Path) -> Vec<PathBuf> {
    let mut read_roots = vec![
        permission_path(directory),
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
    read_roots
}

fn worker_command(node: &Path, job: &BrowserlessServerRenderJob, directory: &Path) -> Command {
    let temp_root = permission_path(directory);
    let mut command = Command::new(resolve_program(node));
    command.arg("--permission").arg("--battery-saver-mode");
    for root in read_roots(job, directory) {
        command.arg(format!("--allow-fs-read={}", root.display()));
    }
    command
        .arg(format!("--allow-fs-write={}", temp_root.display()))
        .arg(format!(
            "--max-old-space-size={}",
            old_space_mebibytes(job.memory_cap_bytes)
        ))
        .arg(permission_path(&directory.join("server-worker.js")))
        .arg("--root")
        .arg(permission_path(&job.build_output_root))
        .arg("--entry")
        .arg(permission_path(&job.server_entry))
        .arg("--url")
        .arg(&job.request_url)
        .arg("--state-json")
        .arg(permission_path(&directory.join("state.json")))
        .arg("--heap-cap-bytes")
        .arg(job.memory_cap_bytes.to_string())
        .arg("--out")
        .arg(permission_path(&directory.join("server-render.json")))
        .current_dir(permission_path(&job.build_output_root))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env_clear()
        .env("TZ", "UTC")
        .env("HOME", directory)
        .env("NODE_ENV", "production");
    command
}

pub(crate) fn render(
    node: &Path,
    job: &BrowserlessServerRenderJob,
) -> Result<BrowserlessServerRenderOutput, Box<dyn Error>> {
    let directory = tempfile::tempdir()?;
    fs::write(directory.path().join("server-worker.js"), SERVER_WORKER)?;
    fs::write(
        directory.path().join("state.json"),
        serde_json::to_vec(&job.state)?,
    )?;
    let output_path = directory.path().join("server-render.json");
    let mut command = worker_command(node, job, directory.path());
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
