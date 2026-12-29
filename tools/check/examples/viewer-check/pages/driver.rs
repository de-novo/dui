//! Bound each opt-in capture and audit. Exit 5 carries a partial report for diagnostics.
use crate::Result;
use serde_json::Value;
use std::{
    fs::File,
    io::{Read, Seek},
    process::{Child, Command, ExitStatus, Stdio},
    thread,
    time::{Duration, Instant},
};

const LIMIT: u64 = 64 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(120);

fn read_output(mut file: File, limit: u64) -> Result<Vec<u8>> {
    file.rewind()?;
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(format!("output exceeds {limit} bytes").into());
    }
    Ok(bytes)
}

fn wait(
    child: &mut Child,
    streams: [&File; 2],
    timeout: Duration,
    limit: u64,
) -> Result<ExitStatus> {
    let start = Instant::now();
    loop {
        for stream in streams {
            if stream.metadata()?.len() > limit {
                return Err(format!("output exceeds {limit} bytes").into());
            }
        }
        if let Some(status) = finished(child)? {
            return Ok(status);
        }
        if start.elapsed() >= timeout {
            return Err(format!("timed out after {timeout:?}").into());
        }
        thread::sleep(Duration::from_millis(20));
    }
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn has_exited(child: &Child) -> rustix::io::Result<bool> {
    use rustix::process::{Pid, WaitId, WaitIdOptions, waitid};
    let options = WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT;
    let pid = Pid::from_child(child);
    rustix::io::retry_on_intr(|| waitid(WaitId::Pid(pid), options)).map(|status| status.is_some())
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn finished(child: &mut Child) -> Result<Option<ExitStatus>> {
    use rustix::process::{Pid, Signal, kill_process_group};
    // Leave the leader waitable until its helpers are gone. Reaping first would
    // allow the OS to recycle the group identifier before the signal.
    if !has_exited(child)? {
        return Ok(None);
    }
    let pid = Pid::from_child(child);
    match kill_process_group(pid, Signal::KILL) {
        Ok(()) | Err(rustix::io::Errno::SRCH) => (),
        // Darwin also returns EPERM for a group with only the exited leader.
        #[cfg(target_os = "macos")]
        Err(rustix::io::Errno::PERM) => (),
        Err(error) => return Err(format!("stopping remaining processes: {error}").into()),
    }
    Ok(Some(child.wait()?))
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn finished(child: &mut Child) -> Result<Option<ExitStatus>> {
    Ok(child.try_wait()?)
}

fn stop(child: &mut Child) {
    // A different reaper or automatic reaping can invalidate the group ID.
    // Keep the original wait error and never signal if ownership cannot be proven.
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    if has_exited(child).is_err() {
        return;
    }
    #[cfg(unix)]
    {
        use rustix::process::{Pid, Signal, kill_process_group};
        let _ = kill_process_group(Pid::from_child(child), Signal::KILL);
    }
    let _ = child.kill();
    let _ = child.wait();
}

pub(super) fn run(command: &mut Command, mode: &str, route: &str) -> Result<(i32, Value)> {
    bounded(command, TIMEOUT, LIMIT)
        .map_err(|err| format!("dui {mode} failed for {route}: {err}").into())
}

fn bounded(command: &mut Command, timeout: Duration, limit: u64) -> Result<(i32, Value)> {
    // The captured tree can exceed pipe capacity. Use private, unlinked files.
    let stdout = tempfile::tempfile()?;
    let stderr = tempfile::tempfile()?;
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(command, 0);
    let mut child = command
        .stdin(Stdio::null())
        .stdout(stdout.try_clone()?)
        .stderr(stderr.try_clone()?)
        .spawn()?;
    let status =
        wait(&mut child, [&stdout, &stderr], timeout, limit).inspect_err(|_| stop(&mut child))?;
    let code = status.code().ok_or("terminated by signal")?;
    let output = read_output(stdout, limit)?;
    let errors = read_output(stderr, limit)?;
    if !matches!(code, 0 | 5) {
        let message = if errors.is_empty() { &output } else { &errors };
        return Err(format!("exit {code}: {}", String::from_utf8_lossy(message)).into());
    }
    Ok((code, serde_json::from_slice(&output)?))
}

#[cfg(test)]
mod tests;
