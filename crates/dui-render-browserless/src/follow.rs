//! A served document that stays open: the worker applies what the server sends, and every
//! settled change comes back as one more result.

use crate::client::{worker_command, worker_directory};
use dui_ports::{BrowserlessExecutionJob, BrowserlessExecutionOutput, FollowEnd};
use serde_json::Value;
use std::{
    error::Error,
    fs,
    io::{BufRead as _, BufReader},
    path::Path,
    process::{Child, Stdio},
};

/// The worker ends with its follower, whatever ends that.
struct Worker(Child);

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub(crate) fn follow(
    node: &Path,
    job: &BrowserlessExecutionJob,
    take: &mut dyn FnMut(BrowserlessExecutionOutput) -> bool,
) -> Result<FollowEnd, Box<dyn Error>> {
    let directory = worker_directory(job)?;
    let mut command = worker_command(node, job, directory.path());
    command.arg("--follow").stderr(Stdio::null());
    let mut worker = Worker(command.spawn()?);
    let Some(lines) = worker.0.stdout.take() else {
        return Ok(FollowEnd::Closed);
    };
    for line in BufReader::new(lines).lines() {
        // The application writes to the same stream; only the worker's own lines are JSON facts.
        let Ok(fact) = serde_json::from_str::<Value>(&line?) else {
            continue;
        };
        if fact["follow"] == "reload" {
            return Ok(FollowEnd::Reload);
        }
        let Some(file) = fact["result"].as_str().map(Path::new) else {
            continue;
        };
        if file.parent() != Some(directory.path()) {
            continue;
        }
        let mut output: Value = serde_json::from_slice(&fs::read(file)?)?;
        fs::remove_file(file)?;
        output["metrics"]["follow"] = fact.clone();
        let result = BrowserlessExecutionOutput {
            output,
            stderr: String::new(),
        };
        if !take(result) {
            return Ok(FollowEnd::Stopped);
        }
    }
    Ok(FollowEnd::Closed)
}
