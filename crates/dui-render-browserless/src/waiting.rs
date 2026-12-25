//! A client worker started before its page is known: Node, the facts about the window and the DOM
//! engine are loaded, and nothing of a page (host/waiting-worker.mts). The next fresh page that
//! needs a worker of the same kind takes it instead of starting one, which saves the start of
//! Node and the loading of the engine. One page per worker stays the rule: a worker is given one
//! page and ends with it.
//!
//! At most one worker waits. Its kind is what is fixed for a process: the Node program, the heap
//! cap and the language (its locale). A worker that waits ends when it is replaced, and with dui:
//! its standard input closes then, and it ends without a page.

mod hold;

pub use hold::Hold;

use crate::budget::tree_usage;
use crate::client::{job_language, node_command, worker_arguments, write_program};
use dui_ports::BrowserlessExecutionJob;
use serde_json::json;
use std::{
    error::Error,
    io::Write as _,
    path::{Path, PathBuf},
    process::{Child, Stdio},
    sync::Mutex,
    time::Duration,
};

/// What is fixed for a worker's process.
#[derive(Clone, PartialEq, Eq)]
struct Kind {
    node: PathBuf,
    memory_cap_bytes: u64,
    language: Option<String>,
}

impl Kind {
    fn of(node: &Path, job: &BrowserlessExecutionJob) -> Self {
        Self {
            node: node.to_path_buf(),
            memory_cap_bytes: job.memory_cap_bytes,
            language: job_language(job).map(str::to_owned),
        }
    }
}

/// A started worker without a page.
pub(crate) struct Waiting {
    kind: Kind,
    /// None once the worker was given its page.
    worker: Option<Worker>,
}

/// A worker's process and the folder of its program, which it reads until it ends.
struct Worker {
    child: Child,
    program: tempfile::TempDir,
}

impl Drop for Waiting {
    fn drop(&mut self) {
        // A worker that was never given a page ends with its place.
        if let Some(mut worker) = self.worker.take() {
            let _ = worker.child.kill();
            let _ = worker.child.wait();
        }
    }
}

static WAITING: Mutex<Option<Waiting>> = Mutex::new(None);
static GATED: hold::Gated<Kind> = hold::Gated::new();

/// Keeps a new waiting worker from starting until the hold is dropped, for work that goes first,
/// such as the shown screen taking in a save. Several may be held at once; taking and dropping one
/// never waits. A worker wanted meanwhile starts when the last one is dropped.
pub fn hold() -> Hold {
    GATED.hold(start_waiting)
}

/// The waiting worker, when it is of the kind `job` needs and still runs.
pub(crate) fn take(node: &Path, job: &BrowserlessExecutionJob) -> Option<Waiting> {
    if !enabled() {
        return None;
    }
    let mut slot = WAITING.lock().ok()?;
    let kind = Kind::of(node, job);
    let fits = slot.as_mut().is_some_and(|waiting| {
        waiting.kind == kind
            && waiting
                .worker
                .as_mut()
                .is_some_and(|worker| matches!(worker.child.try_wait(), Ok(None)))
    });
    if fits { slot.take() } else { None }
}

/// Starts a worker that waits for the next page of the kind of `job`, unless one waits already.
/// A failure only means that the next page starts its own worker.
pub(crate) fn prepare(node: &Path, job: &BrowserlessExecutionJob) {
    if !enabled() {
        return;
    }
    let kind = Kind::of(node, job);
    let Ok(now) = GATED.gate.lock().map(|mut gate| gate.want(kind)) else {
        return;
    };
    if let Some(kind) = now {
        start_waiting(kind);
    }
}

/// Starts a worker of `kind` that waits, unless one of that kind waits already.
fn start_waiting(kind: Kind) {
    let Ok(mut slot) = WAITING.lock() else { return };
    if slot.as_ref().is_some_and(|waiting| waiting.kind == kind) {
        return;
    }
    *slot = start(kind).ok();
}

/// `DUI_READY_WORKER=0` turns waiting workers off; each page then starts its own, as before.
fn enabled() -> bool {
    std::env::var_os("DUI_READY_WORKER").is_none_or(|value| value != "0")
}

fn start(kind: Kind) -> Result<Waiting, Box<dyn Error>> {
    let program = tempfile::tempdir()?;
    write_program(program.path())?;
    let mut command = node_command(
        &kind.node,
        kind.memory_cap_bytes,
        kind.language.as_deref(),
        program.path(),
    );
    command
        .arg(program.path().join("waiting-worker.js"))
        .current_dir(program.path())
        .stdin(Stdio::piped());
    let child = command.spawn()?;
    Ok(Waiting {
        kind,
        worker: Some(Worker { child, program }),
    })
}

impl Waiting {
    /// Gives the worker its page: the arguments of `job` with its input and result in `directory`,
    /// its working folder and its home folder, as one line. Standard input then ends, unless the
    /// page measures a resize, which goes on on it.
    pub(crate) fn give(
        mut self,
        job: &BrowserlessExecutionJob,
        directory: &Path,
        resize_measurement: bool,
    ) -> Result<Given, Box<dyn Error>> {
        let Worker { mut child, program } = self
            .worker
            .take()
            .ok_or("the waiting worker was given a page already")?;
        let waited = tree_usage(child.id()).map_or(Duration::ZERO, |usage| usage.cpu);
        let mut argv: Vec<String> = worker_arguments(job, directory)
            .into_iter()
            .map(|argument| argument.to_string_lossy().into_owned())
            .collect();
        if resize_measurement {
            argv.push("--resize-measurement".into());
        }
        let page = json!({
            "argv": argv,
            "cwd": job.artifact_root.to_string_lossy(),
            "home": directory.to_string_lossy(),
        });
        let mut stdin = child
            .stdin
            .take()
            .ok_or("the waiting worker has no input")?;
        writeln!(stdin, "{page}")?;
        stdin.flush()?;
        if resize_measurement {
            child.stdin = Some(stdin);
        }
        Ok(Given {
            child,
            waited,
            program,
        })
    }
}

/// A worker that was given its page.
pub(crate) struct Given {
    pub(crate) child: Child,
    /// The processor time it used before the page, which the page's budget does not count.
    pub(crate) waited: Duration,
    /// Its program, which it reads until it ends: kept as long as the page runs.
    pub(crate) program: tempfile::TempDir,
}
