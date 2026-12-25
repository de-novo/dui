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

const SERVER_GONE: &str = "The local server is gone";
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
    // The worker ends when this pipe closes, also when dui is killed and drops nothing.
    command
        .arg("--follow")
        .stdin(Stdio::piped())
        .stderr(Stdio::null());
    if let Some(file) = &job.opened_with {
        command.arg("--opened-with").arg(file);
    }
    let mut child = command.spawn()?;
    let lines = child.stdout.take();
    let _worker = Worker::new(child, job.cancellation.clone());
    let Some(lines) = lines else {
        return Ok(FollowEnd::Closed);
    };
    let folder = directory.path().to_owned();
    let (sender, facts) = mpsc::channel();
    thread::spawn(move || read_facts(lines, &folder, &sender));
    let mut renewed = false;
    while let Ok(fact) = facts.recv() {
        let mut said = Said::default();
        said.add(fact);
        // Whoever draws is slower than a developer who saves many times: only the last counts.
        while let Ok(newer) = facts.try_recv() {
            // The worker's last word. What it said before is still right.
            if matches!(newer, Fact::Renewed) {
                renewed = true;
                break;
            }
            said.add(newer);
        }
        let last = match said.last {
            Some(Fact::Unchanged) => Some(FollowStep::Unchanged),
            Some(Fact::Reload) => return Ok(FollowEnd::Reload),
            Some(Fact::Broken { reason }) => Some(FollowStep::Broken { reason }),
            Some(Fact::Settled { file, fact }) => Some(FollowStep::Settled(settled(&file, fact)?)),
            Some(Fact::Renewed) => return Ok(FollowEnd::Renewed),
            Some(Fact::Heard | Fact::Listens) | None => None,
        };
        let listens = said.listens.then_some(FollowStep::Listens);
        let heard = said.heard.then_some(FollowStep::Heard);
        for step in last.into_iter().chain(listens).chain(heard) {
            if !take(step) {
                return Ok(FollowEnd::Stopped);
            }
        }
        if renewed {
            return Ok(FollowEnd::Renewed);
        }
    }
    Ok(FollowEnd::Closed)
}

/// What counts of the facts that came while somebody was drawing.
#[derive(Default)]
struct Said {
    last: Option<Fact>,
    /// The page listens since then. Nothing that comes later makes that old.
    listens: bool,
    /// The page takes in something that came after it.
    heard: bool,
}

impl Said {
    fn add(&mut self, fact: Fact) {
        if matches!(fact, Fact::Listens) {
            self.listens = true;
            return;
        }
        self.heard = matches!(fact, Fact::Heard);
        if !self.heard {
            self.last = Some(match self.last.take() {
                Some(older) => older.or_newer(fact),
                None => fact,
            });
        }
    }
}

/// What the worker says on a line of its own.
enum Fact {
    Heard,
    Listens,
    Settled { file: PathBuf, fact: Value },
    Broken { reason: String },
    Unchanged,
    Reload,
    Renewed,
}

impl Fact {
    /// The application writes to the same stream; only a JSON object that names a step of the
    /// follower, and a result in the worker's private folder, is a fact.
    fn read(line: &str, folder: &Path) -> Option<Self> {
        let fact: Value = serde_json::from_str(line).ok()?;
        match fact["follow"].as_str()? {
            "reload" if matches!(fact["because"].as_str(), Some("memory" | "errors")) => {
                Some(Self::Renewed)
            }
            "reload" => Some(Self::Reload),
            "heard" => Some(Self::Heard),
            "listens" => Some(Self::Listens),
            "unchanged" => Some(Self::Unchanged),
            // The worker waits until the server is back, and asks for a reload then.
            "lost" => Some(Self::Broken {
                reason: SERVER_GONE.to_owned(),
            }),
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

    /// What counts of this fact and the next one.
    fn or_newer(self, newer: Self) -> Self {
        match (&self, &newer) {
            (_, Self::Heard | Self::Listens | Self::Unchanged) => self,
            (
                Self::Settled { file, .. },
                Self::Settled { .. } | Self::Broken { .. } | Self::Reload | Self::Renewed,
            ) => {
                // Nobody will read this one.
                let _ = fs::remove_file(file);
                newer
            }
            (
                Self::Heard
                | Self::Listens
                | Self::Broken { .. }
                | Self::Unchanged
                | Self::Reload
                | Self::Renewed,
                _,
            ) => newer,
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
        for because in ["memory", "errors"] {
            let line = format!(r#"{{"follow":"reload","because":"{because}"}}"#);
            assert!(matches!(read(&line), Some(Fact::Renewed)), "{because}");
        }
        assert!(matches!(
            read(r#"{"follow":"broken","reason":"a.ts:1:2"}"#),
            Some(Fact::Broken { reason }) if reason == "a.ts:1:2"
        ));
        assert!(matches!(
            read(r#"{"follow":"lost","connections":0}"#),
            Some(Fact::Broken { reason }) if reason == SERVER_GONE
        ));
        assert!(matches!(read(r#"{"follow":"heard"}"#), Some(Fact::Heard)));
        assert!(matches!(
            read(r#"{"follow":"listens"}"#),
            Some(Fact::Listens)
        ));
        assert!(matches!(
            read(r#"{"follow":"unchanged"}"#),
            Some(Fact::Unchanged)
        ));
        for line in [
            "saved",
            r#"{"follow":"changed","result":"/etc/passwd"}"#,
            r#"{"result":"/private/worker/out.1"}"#,
        ] {
            assert!(read(line).is_none(), "{line}");
        }
    }

    #[test]
    fn a_page_that_hears_the_server_says_so_until_it_took_that_in() {
        let said = |facts: Vec<Fact>| {
            let mut said = Said::default();
            facts.into_iter().for_each(|fact| said.add(fact));
            (said.last.is_some(), said.heard)
        };
        assert_eq!(said(vec![Fact::Heard]), (false, true));
        assert_eq!(said(vec![Fact::Heard, Fact::Unchanged]), (true, false));
        assert_eq!(said(vec![Fact::Unchanged, Fact::Heard]), (true, true));
    }

    #[test]
    fn nothing_hides_that_the_page_listens() {
        let said = |facts: Vec<Fact>| {
            let mut said = Said::default();
            facts.into_iter().for_each(|fact| said.add(fact));
            (said.last.is_some(), said.listens, said.heard)
        };
        assert_eq!(said(vec![Fact::Heard]), (false, false, true));
        assert_eq!(said(vec![Fact::Heard, Fact::Listens]), (false, true, true));
        let busy = vec![Fact::Unchanged, Fact::Heard, Fact::Listens, Fact::Unchanged];
        assert_eq!(said(busy), (true, true, false));
    }

    #[test]
    fn a_word_without_a_change_does_not_hide_the_result_before_it() {
        let folder = tempfile::tempdir().expect("folder");
        let settled = |name: &str| {
            let file = folder.path().join(name);
            fs::write(&file, "{}").expect("result");
            Fact::Settled {
                file,
                fact: Value::Null,
            }
        };
        let fact = settled("0").or_newer(Fact::Unchanged);
        assert!(matches!(&fact, Fact::Settled { file, .. } if file.exists()));
        let newer = fact.or_newer(settled("1"));
        assert!(matches!(&newer, Fact::Settled { file, .. } if file.ends_with("1")));
        assert!(!folder.path().join("0").exists(), "nobody reads it");
    }
}
