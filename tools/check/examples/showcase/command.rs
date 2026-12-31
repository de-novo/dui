//! Child processes with a deadline. Their standard error stays visible.
use crate::Result;
use std::{
    env, fs,
    io::{Read, Seek},
    path::PathBuf,
    process::{Command, ExitStatus, Stdio},
    thread,
    time::{Duration, Instant},
};

/// Runs a command and returns its standard output.
pub(crate) fn output(command: &mut Command, timeout: Duration, limit: u64) -> Result<String> {
    let (status, text) = report(command, timeout, limit)?;
    let name = command.get_program().to_string_lossy();
    ensure!(status.success(), "{name} failed with {status}\n{text}");
    Ok(text)
}

/// Runs a command that also reports its findings by its exit status.
pub(crate) fn report(
    command: &mut Command,
    timeout: Duration,
    limit: u64,
) -> Result<(ExitStatus, String)> {
    // The output can exceed a pipe. A private, unlinked file also lets one thread wait.
    let mut stdout = tempfile::tempfile()?;
    let name = command.get_program().to_string_lossy().into_owned();
    let mut child = command
        .stdin(Stdio::null())
        .stdout(stdout.try_clone()?)
        .spawn()
        .map_err(|error| format!("{name}: {error}"))?;
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        let failure = if start.elapsed() >= timeout {
            format!("{name} timed out after {timeout:?}")
        } else if stdout.metadata()?.len() > limit {
            format!("{name} printed more than {limit} bytes")
        } else {
            thread::sleep(Duration::from_millis(20));
            continue;
        };
        let _ = child.kill();
        let _ = child.wait();
        return Err(failure.into());
    };
    stdout.rewind()?;
    let mut bytes = Vec::new();
    stdout.take(limit + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= limit,
        "{name} printed more than {limit} bytes"
    );
    let text = String::from_utf8_lossy(&bytes).into_owned();
    Ok((status, text))
}

/// The CLI under test: `DUI_BIN`, or the release build.
pub(crate) fn dui() -> Result<PathBuf> {
    let binary = env::var_os("DUI_BIN")
        .filter(|s| !s.is_empty())
        .map_or_else(|| PathBuf::from("target/release/dui"), PathBuf::from);
    Ok(std::path::absolute(binary)?)
}

/// The executed command line tool reports where it wrote its run.
pub(crate) fn mapped(report: &serde_json::Value) -> Result<PathBuf> {
    let run = report["output"].as_str().ok_or("dui map named no output")?;
    ensure!(fs::metadata(run)?.is_dir(), "Missing run {run}");
    Ok(run.into())
}
