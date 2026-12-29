//! A served document that stays open: the worker applies what the server sends, and every
//! settled change comes back as one more result.

use crate::client::{worker_command, worker_directory};
use crate::running;
use crate::stuck::{self, Found, Work};
use dui_ports::{
    BrowserlessExecutionJob, BrowserlessExecutionOutput, FOLLOW_PATIENCE, FOLLOW_QUIET, FollowEnd,
    FollowQueue, FollowRevision, FollowStep,
};
use serde_json::Value;
use std::{
    error::Error,
    fs,
    io::{BufRead as _, BufReader, Read},
    path::{Path, PathBuf},
    process::{Child, Stdio},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError, Weak,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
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
        facts: Weak<mpsc::Sender<Notice>>,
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
    fn is_exceeded(&self, facts: &Weak<mpsc::Sender<Notice>>) -> bool {
        let found = locked(&self.work).look(self.worker);
        match found {
            Some(Found::Excess(reason)) => {
                *locked(&self.excess) = Some(reason);
                true
            }
            Some(Found::Long(over)) => {
                if let Some(facts) = facts.upgrade() {
                    let _ = facts.send(Notice::Computing(over));
                }
                false
            }
            None => false,
        }
    }

    /// Follows from what the worker says when it computes and when it waits.
    fn hear(&self, fact: &Fact) {
        let mut work = locked(&self.work);
        match fact {
            Fact::Heard => work.begin(self.worker),
            // It says so while it takes a word of the server in.
            Fact::Listens => {}
            Fact::Settled { .. }
            | Fact::Broken { .. }
            | Fact::Unchanged
            | Fact::Reload
            | Fact::Renewed => work.end(),
        }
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
    // Standalone hosts use EOF. The Unix CLI owns the process group even during startup.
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
    let mut deferred = None;
    let mut is_quiet = false;
    loop {
        let next = match is_quiet {
            true => facts
                .recv()
                .map_err(|_| mpsc::RecvTimeoutError::Disconnected),
            false => facts.recv_timeout(FOLLOW_QUIET),
        };
        is_quiet = matches!(next, Err(mpsc::RecvTimeoutError::Timeout));
        let first = match next {
            Ok(first) => first,
            Err(mpsc::RecvTimeoutError::Timeout) if take(FollowStep::Quiet) => continue,
            Err(mpsc::RecvTimeoutError::Timeout) => return Ok(FollowEnd::Stopped),
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        };
        let (said, renewed) = Said::drain(first, &facts, &mut deferred, Instant::now());
        if job
            .cancellation
            .as_ref()
            .is_some_and(|flag| flag.load(Ordering::SeqCst))
        {
            return Ok(FollowEnd::Stopped);
        }
        let last = match said.last {
            Some((Fact::Unchanged, revision)) => Some(FollowStep::Unchanged(revision)),
            Some((Fact::Reload, _)) => return Ok(FollowEnd::Reload),
            Some((Fact::Broken { reason }, revision)) => {
                Some(FollowStep::Broken { reason, revision })
            }
            Some((Fact::Settled { file, fact }, revision)) => {
                Some(FollowStep::Settled(settled(&file, fact)?, revision))
            }
            Some((Fact::Renewed, _)) => return Ok(FollowEnd::Renewed),
            Some((Fact::Heard | Fact::Listens, _)) | None => None,
        };
        let listens = said.listens.then_some(FollowStep::Listens);
        let heard = said.heard.then_some(FollowStep::Heard);
        let computing = said.computing.filter(|over| !over.load(Ordering::SeqCst));
        let computing = computing.map(|over| FollowStep::Computing {
            output: stuck::loaded_so_far(directory.path()),
            over,
        });
        let steps = last.into_iter().chain(listens).chain(heard);
        for step in steps.chain(computing) {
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

/// What counts of the facts that came while somebody was drawing.
#[derive(Default)]
struct Said {
    last: Option<(Fact, FollowRevision)>,
    /// The page listens since then. Nothing that comes later makes that old.
    listens: bool,
    /// The page takes in something that came after it.
    heard: bool,
    /// It computes for long over that, until the flag is set.
    computing: Option<Arc<AtomicBool>>,
}

impl Said {
    /// Leave a cancellation point even when the worker produces messages continuously.
    fn drain(
        first: Notice,
        facts: &mpsc::Receiver<Notice>,
        deferred: &mut Option<(Fact, FollowRevision)>,
        now: Instant,
    ) -> (Self, bool) {
        const LIMIT: usize = 64;
        let mut said = Self {
            last: deferred.take(),
            ..Self::default()
        };
        said.add(first);
        for newer in facts.try_iter().take(LIMIT - 1) {
            // A renewal keeps the last real result. A reload discards it.
            if matches!(newer, Notice::Worker(Fact::Renewed, _)) {
                return (said, true);
            }
            said.add(newer);
        }
        // A later batch is already due. Leave the file unread until that batch
        // either supersedes it or confirms it unchanged. The opening still has
        // to establish who is listening and which page the worker opened. When the
        // batches do not stop, one is read all the same.
        if let Some((Fact::Settled { fact, .. }, revision)) = &said.last
            && fact["follow"] == "changed"
            && !revision.is_current()
            && now.duration_since(revision.refused_since(now)) < FOLLOW_PATIENCE
        {
            *deferred = said.last.take();
        }
        (said, false)
    }

    fn add(&mut self, notice: Notice) {
        let (fact, revision) = match notice {
            Notice::Computing(over) => {
                self.computing = Some(over);
                return;
            }
            Notice::Worker(fact, revision) => (fact, revision),
        };
        match fact {
            Fact::Listens => self.listens = true,
            Fact::Heard => self.heard = true,
            Fact::Settled { .. }
            | Fact::Broken { .. }
            | Fact::Unchanged
            | Fact::Reload
            | Fact::Renewed => {
                self.heard = false;
                // Unchanged keeps the earlier picture and confirms it through this batch.
                let last = match self.last.take() {
                    Some((older, _)) => older.or_newer(fact),
                    None => fact,
                };
                self.last = Some((last, revision));
            }
        }
    }
}

enum Notice {
    Worker(Fact, FollowRevision),
    /// Sent independently by the watchdog, even when the worker is blocked.
    Computing(Arc<AtomicBool>),
}

/// What the worker says on a line of its own.
enum Fact {
    /// It takes in a word of the server and computes until its next result.
    Heard,
    Listens,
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
}

impl Fact {
    /// The application writes to the same stream; only a JSON object that names a step of the
    /// follower, and a result in the worker's private folder, is a fact.
    fn read(line: &str, folder: &Path, queue: &FollowQueue) -> Option<Self> {
        let fact: Value = serde_json::from_str(line).ok()?;
        match fact["follow"].as_str()? {
            "reload" if matches!(fact["because"].as_str(), Some("memory" | "errors")) => {
                Some(Self::Renewed)
            }
            "reload" => Some(Self::Reload),
            "queued" => {
                queue.queued();
                None
            }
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

fn read_facts(lines: impl Read, folder: &Path, watch: &Watch, facts: &mpsc::Sender<Notice>) {
    let lines = BufReader::new(lines).lines().map_while(Result::ok);
    let queue = FollowQueue::default();
    let mut revision = queue.batch();
    for line in lines {
        let Some(fact) = Fact::read(&line, folder, &queue) else {
            continue;
        };
        // "heard" and removing the batch are synchronous on the host. Later arrivals
        // supersede this batch even when the reader is ahead of the caller.
        if matches!(fact, Fact::Heard) {
            revision = queue.batch();
        }
        watch.hear(&fact);
        if facts.send(Notice::Worker(fact, revision.clone())).is_err() {
            break;
        }
    }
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
        let queue = FollowQueue::default();
        let read = |line: &str| Fact::read(line, folder, &queue);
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
    fn queued_supersedes_an_opening_before_the_document_hears_the_batch() {
        let queue = FollowQueue::default();
        let opening = queue.batch();
        let folder = Path::new("/private/worker");
        assert!(Fact::read(r#"{"follow":"queued"}"#, folder, &queue).is_none());
        assert_eq!(opening.publish(1, |_| panic!("old opening")), Err(1));
        assert!(matches!(
            Fact::read(r#"{"follow":"heard"}"#, folder, &queue),
            Some(Fact::Heard)
        ));
        assert_eq!(queue.batch().publish(2, |n| assert_eq!(n, 2)), Ok(()));
    }

    #[test]
    fn a_receipt_during_a_change_defers_its_file_until_the_unchanged_reply() {
        let dir = tempfile::tempdir().expect("worker folder");
        let file = dir.path().join("out.1");
        fs::write(&file, br#"{"marker":"last change"}"#).expect("worker result");
        let changed = serde_json::json!({"follow":"changed","result":file});
        // The worker acknowledges the second message before finishing the first.
        // Feed the wire order directly so this does not depend on socket scheduling.
        let lines = [
            r#"{"follow":"queued"}"#,
            r#"{"follow":"heard"}"#,
            r#"{"follow":"queued"}"#,
            &changed.to_string(),
            r#"{"follow":"heard"}"#,
            r#"{"follow":"unchanged"}"#,
        ]
        .join("\n");
        let watch = Watch {
            worker: std::process::id(),
            work: Mutex::new(Work::opening(Duration::from_secs(10))),
            excess: Mutex::default(),
        };
        let (tx, rx) = mpsc::channel();
        read_facts(lines.as_bytes(), dir.path(), &watch, &tx);
        // Let the consumer run between every pair of replies.
        let (_, empty) = mpsc::channel();
        let mut deferred = None;
        let mut read = || {
            Said::drain(
                rx.try_recv().expect("worker reply"),
                &empty,
                &mut deferred,
                Instant::now(),
            )
            .0
        };
        assert!(read().heard);
        assert!(read().last.is_none(), "published before the queued message");
        let hearing = read();
        assert!(hearing.heard && hearing.last.is_none());
        assert!(file.is_file());
        let Some((Fact::Settled { file, fact }, revision)) = read().last else {
            panic!("unchanged lost the deferred result");
        };
        assert!(revision.is_current());
        let result = settled(&file, fact).expect("read the confirmed file");
        assert_eq!(result.output["marker"], "last change");
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn an_unchanged_tail_confirms_the_last_file_through_its_own_batch() {
        let dir = tempfile::tempdir().expect("worker folder");
        let queue = FollowQueue::default();
        let (sender, facts) = mpsc::channel();
        let result = |name: &str| {
            let file = dir.path().join(name);
            fs::write(&file, "{}").expect("worker result");
            Notice::Worker(
                Fact::Settled {
                    file,
                    fact: Value::Null,
                },
                queue.batch(),
            )
        };
        let first = result("old");
        queue.queued();
        sender.send(result("new")).expect("second result");
        queue.queued();
        let consumed = queue.batch();
        sender
            .send(Notice::Worker(Fact::Unchanged, consumed.clone()))
            .expect("unchanged");
        let (said, renewed) = Said::drain(first, &facts, &mut None, Instant::now());
        assert!(!renewed && !said.heard);
        assert!(!dir.path().join("old").exists());
        let Some((Fact::Settled { file, .. }, revision)) = said.last else {
            panic!("missing result");
        };
        assert_eq!(file, dir.path().join("new"));
        assert!(file.exists());
        assert!(revision.covers(&consumed));
        assert!(revision.publish((), |()| {}).is_ok());
    }

    #[test]
    fn a_pending_change_waits_on_disk_until_the_newer_batch_reports() {
        let dir = tempfile::tempdir().expect("worker folder");
        let queue = FollowQueue::default();
        let (_tx, facts) = mpsc::channel();
        let mut deferred = None;
        let result = |name: &str| {
            let file = dir.path().join(name);
            fs::write(&file, "{}").expect("worker result");
            Notice::Worker(
                Fact::Settled {
                    file,
                    fact: serde_json::json!({"follow":"changed"}),
                },
                queue.batch(),
            )
        };
        let first = result("one");
        queue.queued();
        let (said, _) = Said::drain(first, &facts, &mut deferred, Instant::now());
        assert!(said.last.is_none());
        assert!(dir.path().join("one").is_file());
        let heard = Notice::Worker(Fact::Heard, queue.batch());
        let (said, _) = Said::drain(heard, &facts, &mut deferred, Instant::now());
        assert!(said.heard && said.last.is_none());
        let second = result("two");
        queue.queued();
        let (said, _) = Said::drain(second, &facts, &mut deferred, Instant::now());
        assert!(said.last.is_none());
        assert!(!dir.path().join("one").exists());
        assert!(dir.path().join("two").is_file());
        let same = Notice::Worker(Fact::Unchanged, queue.batch());
        let (said, _) = Said::drain(same, &facts, &mut deferred, Instant::now());
        assert!(deferred.is_none());
        let Some((Fact::Settled { file, .. }, revision)) = said.last else {
            panic!("missing change");
        };
        assert!(revision.is_current());
        assert_eq!(file, dir.path().join("two"));
        let _ = settled(&file, Value::Null).expect("read once");
        assert!(!file.exists());
    }

    /// Each batch is behind before it is read, as when saves follow each other faster than
    /// the page takes them in.
    #[test]
    fn steady_batches_are_read_after_a_limited_time() {
        let dir = tempfile::tempdir().expect("worker folder");
        let queue = FollowQueue::default();
        let (_tx, facts) = mpsc::channel();
        let mut deferred = None;
        let start = Instant::now();
        let mut read = Vec::new();
        for second in 0..10 {
            let file = dir.path().join(second.to_string());
            fs::write(&file, "{}").expect("worker result");
            let fact = serde_json::json!({"follow":"changed"});
            let result = Notice::Worker(Fact::Settled { file, fact }, queue.batch());
            queue.queued();
            let now = start + Duration::from_secs(second);
            let (said, _) = Said::drain(result, &facts, &mut deferred, now);
            if let Some((_, revision)) = said.last {
                assert!(deferred.is_none());
                assert_eq!(revision.updates(), [second, 1]);
                revision.shown_late();
                read.push(second);
            }
        }
        assert_eq!(read, [3, 7]);
    }

    #[test]
    fn a_busy_reader_revisits_cancellation_before_the_next_drain() {
        let queue = FollowQueue::default();
        let (sender, facts) = mpsc::channel();
        let first = Notice::Worker(Fact::Heard, queue.batch());
        for _ in 0..128 {
            queue.queued();
            sender
                .send(Notice::Worker(Fact::Unchanged, queue.batch()))
                .expect("event");
        }
        let (said, renewed) = Said::drain(first, &facts, &mut None, Instant::now());
        assert!(!renewed);
        let (_, receipt) = said.last.expect("processed some results");
        assert_eq!(receipt.publish(1, |_| panic!("still behind")), Err(1));
        assert_eq!(facts.try_iter().count(), 65);
    }

    #[test]
    fn a_page_that_hears_the_server_says_so_until_it_took_that_in() {
        let said = |facts: Vec<Fact>| {
            let mut said = Said::default();
            let queue = FollowQueue::default();
            facts
                .into_iter()
                .for_each(|fact| said.add(Notice::Worker(fact, queue.batch())));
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
            let queue = FollowQueue::default();
            facts
                .into_iter()
                .for_each(|fact| said.add(Notice::Worker(fact, queue.batch())));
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
