//! One confined worker process: its limits, its pipes and the reason it failed.

use crate::{
    budget, last_words,
    snapshot::{Exchanged, answer_worker},
};
use serde_json::Value;
use std::{
    error::Error,
    fmt, fs,
    io::{ErrorKind, Read as _},
    path::{Path, PathBuf},
    process::{Child, Output},
    sync::Arc,
    thread,
    time::Duration,
};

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

pub(crate) fn execution_error(reason: impl Into<String>) -> Box<dyn Error> {
    Box::new(ExecutionError(reason.into()))
}

pub(crate) fn resolve_program(program: &Path) -> PathBuf {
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

pub(crate) fn old_space_mebibytes(memory_cap_bytes: u64) -> u64 {
    let mib = memory_cap_bytes / (1024 * 1024);
    (mib.saturating_mul(3) / 4).clamp(64, 384)
}

/// RSS remains a host-protection backstop rather than the deterministic contract. It must
/// leave room for Node, native pages, allocator retention, and the garbage that can exist
/// between two fixed worker checkpoints; small explicit heap caps still need the absolute
/// floor because an empty confined Node plus jsdom process is already tens of MiB.
pub(crate) fn rss_safety_cap_bytes(heap_cap_bytes: u64) -> u64 {
    heap_cap_bytes.saturating_mul(2).max(512 * 1024 * 1024)
}

/// A worker that ended by itself.
pub(crate) struct Ended {
    pub(crate) output: Output,
    pub(crate) cpu: Duration,
    /// Why it got no more layouts.
    pub(crate) refused: Option<&'static str>,
}

/// Wait for `child` inside its work budget and RSS safety cap, draining its pipes while
/// it runs so a chatty worker never blocks on a full pipe. Returns the output, the CPU
/// time the process tree used and whether it was refused a layout.
pub(crate) fn run_bounded_process(
    mut child: Child,
    budget: budget::ProcessBudget,
    cancellation: Option<&Arc<std::sync::atomic::AtomicBool>>,
    measure: Option<&mut dui_ports::ResizeMeasurement<'_>>,
    sample: &mut (dyn FnMut(budget::Usage) + Send),
) -> Result<Ended, Box<dyn Error>> {
    let drain = |pipe: Option<Box<dyn std::io::Read + Send>>| {
        thread::spawn(move || {
            let mut bytes = Vec::new();
            if let Some(mut pipe) = pipe {
                let _ = pipe.read_to_end(&mut bytes);
            }
            bytes
        })
    };
    let mut stdout = child.stdout.take();
    let stdin = child.stdin.take();
    // The watchdog stays active even when the child is awaiting a response.
    // Layout runs on the caller's stack, just like ordinary feedback.
    let (waited, exchanged) =
        if let (Some(measure), Some(input), Some(output)) = (measure, stdin, stdout.as_mut()) {
            thread::scope(|scope| {
                let watch = scope
                    .spawn(|| budget::wait_for_worker(&mut child, budget, cancellation, sample));
                let exchanged = answer_worker(output, input, measure);
                (watch.join().expect("worker watchdog"), exchanged)
            })
        } else {
            let reader = drain(stdout.map(|pipe| Box::new(pipe) as Box<dyn std::io::Read + Send>));
            let waited = budget::wait_for_worker(&mut child, budget, cancellation, sample);
            let exchanged = Exchanged {
                output: reader.join().unwrap_or_default(),
                refused: None,
            };
            (waited, exchanged)
        };
    let waited = waited?;
    let status = child.wait()?;
    let output = Output {
        status,
        stdout: exchanged.output,
        // It is in the folder of the worker.
        stderr: Vec::new(),
    };
    match waited {
        Ok(usage) => Ok(Ended {
            output,
            cpu: usage.cpu,
            refused: exchanged.refused,
        }),
        // The limit alone would hide why the worker got no further.
        Err(hit) => Err(execution_error(match exchanged.refused {
            Some(refused) => format!("{hit}, after {refused}"),
            None => hit.to_string(),
        })),
    }
}

pub(crate) fn permission_path(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| {
        let Some(parent) = path.parent().and_then(|parent| parent.canonicalize().ok()) else {
            return path.to_path_buf();
        };
        path.file_name()
            .map(|name| parent.join(name))
            .unwrap_or(parent)
    })
}

/// The JSON a worker wrote to `path` in its folder and what it said on stderr, once it exited cleanly and stayed inside its size cap.
/// `worker` and `artifact` name the process and its output in a failure reason.
pub(crate) fn worker_output(
    process: &Output,
    path: &Path,
    size_cap_bytes: u64,
    (worker, artifact): (&str, &str),
) -> Result<(Value, String), Box<dyn Error>> {
    let stderr = path.parent().map(last_words::read).unwrap_or_default();
    if !process.status.success() {
        // A test that expects some error would pass without the missing API.
        #[cfg(rust_dom)]
        eprintln!("{}", last_words::without_source(&stderr).trim());
        let mut reason = format!("execution-crashed: {worker} exited with {}", process.status);
        let said = last_words::reason(&stderr);
        if !said.is_empty() {
            reason.push_str(": ");
            reason.push_str(&said);
        }
        return Err(execution_error(reason));
    }
    let metadata = fs::metadata(path).map_err(|error| {
        std::io::Error::new(
            ErrorKind::NotFound,
            format!("execution-crashed: no {artifact}: {error}"),
        )
    })?;
    if metadata.len() > size_cap_bytes {
        return Err(execution_error(format!(
            "output-size-cap-exceeded: {} bytes exceeds {size_cap_bytes} bytes",
            metadata.len()
        )));
    }
    Ok((serde_json::from_slice(&fs::read(path)?)?, stderr))
}
