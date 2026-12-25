//! A served document that stays open: the worker applies what the server sends, and every
//! settled change comes back as one more result.

use crate::client::{worker_command, worker_directory};
use crate::running;
use crate::stuck::{self, Found, Work};
use dui_ports::{BrowserlessExecutionJob, BrowserlessExecutionOutput, FollowEnd, FollowStep};
use serde_json::Value;
use std::{
    error::Error,
    fs,
    io::{BufRead as _, BufReader},
    path::{Path, PathBuf},
    process::{Child, ChildStdout, Stdio},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError, Weak,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

const SERVER_GONE: &str = "The local server is gone";
const CANCELLATION_CHECK: Duration = Duration::from_millis(50);

/// How often it is looked at what a page computes. Some systems start a process for that.
const WORK_CHECKS: u32 = 4;

/// The worker ends with its follower, whatever ends that, when it is cancelled while the follower
/// waits for the server, and when its page does not come to rest.
struct Worker {
    child: Arc<Mutex<Child>>,
    ended: Arc<AtomicBool>,
    watch: Arc<Watch>,
}

struct Watch {
    worker: u32,
    work: Mutex<Work>,
    /// Why the page was ended.
    excess: Mutex<Option<String>>,
}

impl Worker {
    fn new(
        child: Child,
        budget: Duration,
        cancelled: Option<Arc<AtomicBool>>,
        facts: Weak<mpsc::Sender<Fact>>,
    ) -> Self {
        let watch = Arc::new(Watch {
            worker: child.id(),
            work: Mutex::new(Work::opening(budget)),
            excess: Mutex::default(),
        });
        let worker = Self {
            child: Arc::new(Mutex::new(child)),
            ended: Arc::default(),
            watch,
        };
        let (child, ended) = (Arc::clone(&worker.child), Arc::clone(&worker.ended));
        let watch = Arc::clone(&worker.watch);
        thread::spawn(move || {
            let is_cancelled = || {
                cancelled
                    .as_ref()
                    .is_some_and(|it| it.load(Ordering::SeqCst))
            };
            for check in 1_u32.. {
                if ended.load(Ordering::SeqCst) {
                    return;
                }
                if is_cancelled() || (check % WORK_CHECKS == 0 && watch.is_exceeded(&facts)) {
                    return stop(&child);
                }
                thread::sleep(CANCELLATION_CHECK);
            }
        });
        worker
    }
}

impl Watch {
    /// Whether the page must end. Tells the follower of a long piece of work before that.
    fn is_exceeded(&self, facts: &Weak<mpsc::Sender<Fact>>) -> bool {
        let found = locked(&self.work).look(self.worker);
        match found {
            Some(Found::Excess(reason)) => {
                *locked(&self.excess) = Some(reason);
                true
            }
            Some(Found::Long(over)) => {
                if let Some(facts) = facts.upgrade() {
                    let _ = facts.send(Fact::Computing(over));
                }
                false
            }
            None => false,
        }
    }

    /// Takes in what the worker says of its work; every other fact is for the follower.
    fn hear(&self, fact: Fact) -> Option<Fact> {
        let mut work = locked(&self.work);
        if matches!(fact, Fact::Working) {
            work.begin(self.worker);
            return None;
        }
        work.end();
        Some(fact)
    }
}

fn locked<T>(state: &Mutex<T>) -> MutexGuard<'_, T> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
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
    let (mut child, _running) = running::start(&mut command)?;
    let lines = child.stdout.take();
    let (sender, facts) = mpsc::channel();
    // Only the reader keeps the channel open.
    let sender = Arc::new(sender);
    let told = Arc::downgrade(&sender);
    let worker = Worker::new(child, job.timeout, job.cancellation.clone(), told);
    let Some(lines) = lines else {
        return Ok(FollowEnd::Closed);
    };
    let folder = directory.path().to_owned();
    let watch = Arc::clone(&worker.watch);
    thread::spawn(move || read_facts(lines, &folder, &watch, &sender));
    let mut renewed = false;
    while let Ok(mut fact) = facts.recv() {
        let mut computing = None;
        // Whoever draws is slower than a developer who saves many times: only the last counts.
        while let Ok(newer) = facts.try_recv() {
            // The worker's last word. What it said before is still right.
            if matches!(newer, Fact::Renewed) {
                renewed = true;
                break;
            }
            if let Fact::Computing(over) = newer {
                computing = Some(over);
                continue;
            }
            fact = fact.or_newer(newer);
        }
        let step = match fact {
            Fact::Unchanged => Some(FollowStep::Unchanged),
            Fact::Reload => return Ok(FollowEnd::Reload),
            Fact::Broken { reason } => Some(FollowStep::Broken { reason }),
            Fact::Settled { file, fact } => Some(FollowStep::Settled(settled(&file, fact)?)),
            Fact::Renewed => return Ok(FollowEnd::Renewed),
            Fact::Computing(over) => {
                computing = Some(over);
                None
            }
            // It is no news for the follower.
            Fact::Working => None,
        };
        let computing = computing.filter(|over| !over.load(Ordering::SeqCst));
        let computing = computing.map(|over| FollowStep::Computing {
            output: stuck::loaded_so_far(directory.path()),
            over,
        });
        for step in step.into_iter().chain(computing) {
            if !take(step) {
                return Ok(FollowEnd::Stopped);
            }
        }
        if renewed {
            return Ok(FollowEnd::Renewed);
        }
    }
    let excess = locked(&worker.watch.excess).take();
    if let Some(reason) = excess
        && let Some(output) = stuck::report(&reason, directory.path())
    {
        take(FollowStep::Stuck { reason, output });
        return Ok(FollowEnd::Stuck);
    }
    Ok(FollowEnd::Closed)
}

/// What the worker says on a line of its own.
enum Fact {
    Settled {
        file: PathBuf,
        fact: Value,
    },
    Broken {
        reason: String,
    },
    Unchanged,
    Reload,
    Renewed,
    /// It took in a word of the server and computes until its next fact.
    Working,
    /// It computes for long already. The flag is set when that is over.
    Computing(Arc<AtomicBool>),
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
            "unchanged" => Some(Self::Unchanged),
            "working" => Some(Self::Working),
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
            (_, Self::Unchanged | Self::Working | Self::Computing(_)) => self,
            (
                Self::Settled { file, .. },
                Self::Settled { .. } | Self::Broken { .. } | Self::Reload | Self::Renewed,
            ) => {
                // Nobody will read this one.
                let _ = fs::remove_file(file);
                newer
            }
            (
                Self::Broken { .. }
                | Self::Unchanged
                | Self::Reload
                | Self::Renewed
                | Self::Working
                | Self::Computing(_),
                _,
            ) => newer,
        }
    }
}

fn read_facts(lines: ChildStdout, folder: &Path, watch: &Watch, facts: &mpsc::Sender<Fact>) {
    let lines = BufReader::new(lines).lines().map_while(Result::ok);
    let mut heard = lines
        .filter_map(|line| Fact::read(&line, folder))
        .filter_map(|fact| watch.hear(fact));
    let _ = heard.try_for_each(|fact| facts.send(fact));
    // Nobody computes any more.
    locked(&watch.work).end();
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
