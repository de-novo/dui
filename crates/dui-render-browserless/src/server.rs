//! The confined server worker: renders the HTML of one route from the built server entry.

mod ecma;
mod entry;
mod request;

use crate::budget::ProcessBudget;
use crate::process::{
    old_space_mebibytes, permission_path, resolve_program, rss_safety_cap_bytes,
    run_bounded_process, worker_output,
};
use crate::{last_words, running};
use dui_ports::{BrowserlessServerRenderJob, BrowserlessServerRenderOutput};
use serde_json::Value;
use std::{
    error::Error,
    fs,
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
        .stderr(last_words::errors_of(directory))
        .env_clear()
        .env("TZ", "UTC")
        .env("HOME", &temp_root)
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
        request::encode(&job.state)?,
    )?;
    let mut command = worker_command(node, job, directory.path());
    let (child, _running) = running::start(&mut command)?;
    let (output, _cpu) = run_bounded_process(
        child,
        ProcessBudget::cpu(job.timeout).with_memory_cap(rss_safety_cap_bytes(job.memory_cap_bytes)),
        job.cancellation.as_ref(),
        None,
        &mut |_| {},
    )?;
    let (value, stderr) = worker_output(
        &output,
        &directory.path().join("server-render.json"),
        job.output_size_cap_bytes,
        ("server worker", "server-render output"),
    )?;
    Ok(BrowserlessServerRenderOutput {
        output: value,
        stderr,
    })
}
