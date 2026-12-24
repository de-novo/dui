//! A served document that stays open: the worker applies what the server sends, and every
//! settled change comes back as one more result.

use crate::client::{worker_command, worker_directory};
use dui_ports::{BrowserlessExecutionJob, BrowserlessExecutionOutput, FollowEnd, FollowStep};
use serde_json::Value;
use std::{
    error::Error,
    fs,
    io::{BufRead as _, BufReader},
    path::{Path, PathBuf},
    process::{Child, ChildStdout, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

const CANCELLATION_CHECK: Duration = Duration::from_millis(50);

/// The worker ends with its follower, whatever ends that, and when it is cancelled while the
/// follower waits for the server.
struct Worker {
    child: Arc<Mutex<Child>>,
    ended: Arc<AtomicBool>,
}

impl Worker {
    fn new(child: Child, cancellation: Option<Arc<AtomicBool>>) -> Self {
        let worker = Self {
            child: Arc::new(Mutex::new(child)),
            ended: Arc::default(),
        };
        if let Some(cancelled) = cancellation {
            let (child, ended) = (Arc::clone(&worker.child), Arc::clone(&worker.ended));
            thread::spawn(move || {
                while !ended.load(Ordering::SeqCst) {
                    if cancelled.load(Ordering::SeqCst) {
                        return stop(&child);
                    }
                    thread::sleep(CANCELLATION_CHECK);
                }
            });
        }
        worker
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.ended.store(true, Ordering::SeqCst);
        stop(&self.child);
    }
}

fn stop(child: &Mutex<Child>) {
    if let Ok(mut child) = child.lock() {
        let _ = child.kill();
        let _ = child.wait();
    }
}

pub(crate) fn follow(
    node: &Path,
    job: &BrowserlessExecutionJob,
    take: &mut dyn FnMut(FollowStep) -> bool,
) -> Result<FollowEnd, Box<dyn Error>> {
    let directory = worker_directory(job)?;
    let mut command = worker_command(node, job, directory.path());
    command.arg("--follow").stderr(Stdio::null());
    let mut child = command.spawn()?;
    let lines = child.stdout.take();
    let _worker = Worker::new(child, job.cancellation.clone());
    let Some(lines) = lines else {
        return Ok(FollowEnd::Closed);
    };
    let folder = directory.path().to_owned();
    let (sender, facts) = mpsc::channel();
    thread::spawn(move || read_facts(lines, &folder, &sender));
    while let Ok(mut fact) = facts.recv() {
        // Whoever draws is slower than a developer who saves many times: only the last counts.
        while let Ok(newer) = facts.try_recv() {
            fact.discard();
            fact = newer;
        }
        let step = match fact {
            Fact::Reload => return Ok(FollowEnd::Reload),
            Fact::Broken { reason } => FollowStep::Broken { reason },
            Fact::Settled { file, fact } => FollowStep::Settled(settled(&file, fact)?),
        };
        if !take(step) {
            return Ok(FollowEnd::Stopped);
        }
    }
    Ok(FollowEnd::Closed)
}

/// What the worker says on a line of its own.
enum Fact {
    Settled { file: PathBuf, fact: Value },
    Broken { reason: String },
    Reload,
}

impl Fact {
    /// The application writes to the same stream; only a JSON object that names a step of the
    /// follower, and a result in the worker's private folder, is a fact.
    fn read(line: &str, folder: &Path) -> Option<Self> {
        let fact: Value = serde_json::from_str(line).ok()?;
        match fact["follow"].as_str()? {
            "reload" => Some(Self::Reload),
            "broken" => Some(Self::Broken {
                reason: fact["reason"].as_str()?.to_owned(),
            }),
            "opened" | "changed" => {
                let file = PathBuf::from(fact["result"].as_str()?);
                (file.parent() == Some(folder)).then_some(Self::Settled { file, fact })
            }
            _ => None,
        }
    }

    /// Nobody will read this one.
    fn discard(&self) {
        match self {
            Self::Settled { file, .. } => {
                let _ = fs::remove_file(file);
            }
            Self::Broken { .. } | Self::Reload => {}
        }
    }
}

fn read_facts(lines: ChildStdout, folder: &Path, facts: &mpsc::Sender<Fact>) {
    for line in BufReader::new(lines).lines() {
        let Ok(line) = line else { return };
        if let Some(fact) = Fact::read(&line, folder)
            && facts.send(fact).is_err()
        {
            return;
        }
    }
}

fn settled(file: &Path, fact: Value) -> Result<BrowserlessExecutionOutput, Box<dyn Error>> {
    let mut output: Value = serde_json::from_slice(&fs::read(file)?)?;
    fs::remove_file(file)?;
    output["metrics"]["follow"] = fact;
    Ok(BrowserlessExecutionOutput {
        output,
        stderr: String::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_worker_s_own_lines_are_facts() {
        let folder = Path::new("/private/worker");
        let read = |line: &str| Fact::read(line, folder);
        assert!(matches!(
            read(r#"{"follow":"changed","result":"/private/worker/out.1"}"#),
            Some(Fact::Settled { file, .. }) if file == Path::new("/private/worker/out.1")
        ));
        assert!(matches!(read(r#"{"follow":"reload"}"#), Some(Fact::Reload)));
        assert!(matches!(
            read(r#"{"follow":"broken","reason":"a.ts:1:2"}"#),
            Some(Fact::Broken { reason }) if reason == "a.ts:1:2"
        ));
        for line in [
            "saved",
            r#"{"follow":"unchanged"}"#,
            r#"{"follow":"changed","result":"/etc/passwd"}"#,
            r#"{"result":"/private/worker/out.1"}"#,
        ] {
            assert!(read(line).is_none(), "{line}");
        }
    }
}
