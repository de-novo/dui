//! A served document that stays open: the worker applies what the server sends, and every
//! settled change comes back as one more result.

use crate::client::{worker_command, worker_directory};
use crate::running;
use crate::snapshot::{decode_snapshot, notice, reply, request};
use crate::stuck::{self, Found, Work};
use dui_ports::{
    BrowserlessExecutionJob, BrowserlessExecutionOutput, FOLLOW_PATIENCE, FOLLOW_QUIET, FollowEnd,
    FollowQueue, FollowRevision, FollowStep, OpenLayout, Words,
};
use serde_json::Value;
use std::{
    error::Error,
    fs,
    io::{BufRead as _, BufReader, Read, Write},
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
    news: Mutex<News>,
}

/// When the page last had something to say. What the server repeats is none of it, nor that the
/// page took it in without a change: a server that never stops would hide that nothing comes.
struct News {
    last: Instant,
    /// The page takes in something new.
    is_open: bool,
}

impl Default for News {
    fn default() -> Self {
        Self {
            last: Instant::now(),
            is_open: false,
        }
    }
}

impl News {
    fn hear(&mut self, fact: &Fact, now: Instant) {
        let is_news = match fact {
            Fact::Heard(words) => *words == Words::New,
            Fact::Unchanged { .. } => self.is_open,
            // dui itself set that off.
            Fact::Resizes => false,
            Fact::Listens
            | Fact::Settled { .. }
            | Fact::Broken { .. }
            | Fact::Reload
            | Fact::Renewed => true,
        };
        if is_news {
            self.last = now;
            self.is_open =
                matches!(fact, Fact::Heard(_)) || (self.is_open && matches!(fact, Fact::Listens));
        }
    }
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
            news: Mutex::default(),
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
        locked(&self.news).hear(fact, Instant::now());
        let mut work = locked(&self.work);
        match fact {
            Fact::Heard(_) | Fact::Resizes => work.begin(self.worker),
            // It says so while it takes a word of the server in.
            Fact::Listens => {}
            Fact::Settled { .. }
            | Fact::Broken { .. }
            | Fact::Unchanged { .. }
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
    layout: Option<&mut dyn OpenLayout>,
    take: &mut dyn FnMut(FollowStep) -> bool,
) -> Result<FollowEnd, Box<dyn Error>> {
    let directory = worker_directory(job)?;
    let mut command = worker_command(node, job, directory.path());
    // Standalone hosts use EOF. The Unix CLI owns the process group even during startup.
    command
        .arg("--follow")
        .stdin(Stdio::piped())
        .stderr(Stdio::null());
    if layout.is_some() {
        command.arg("--resize-measurement");
    }
    if let Some(file) = &job.opened_with {
        command.arg("--opened-with").arg(file);
    }
    let (mut child, _running) = running::start(&mut command)?;
    let lines = child.stdout.take();
    // The worker has its end as long as the page is open, also when nobody writes to it.
    let answers = child.stdin.take().map(Mutex::new);
    let outdated = layout.as_ref().map(|layout| layout.outdated());
    let layouts = match (layout, &answers) {
        (Some(layout), Some(pipe)) => Some(Layouts { layout, pipe }),
        _ => None,
    };
    let sizes = outdated.zip(answers.as_ref());
    let (sender, facts) = mpsc::channel();
    // Only the reader keeps the channel open.
    let sender = Arc::new(sender);
    let told = Arc::downgrade(&sender);
    thread::scope(|scope| {
        // The end of the page also ends its reader, which this scope waits for.
        let worker = Worker::new(child, job.timeout, job.cancellation.clone(), told);
        let Some(lines) = lines else {
            return Ok(FollowEnd::Closed);
        };
        let (folder, watch) = (directory.path(), Arc::clone(&worker.watch));
        scope.spawn(move || read_facts(lines, folder, &watch, &sender, layouts));
        take_facts(job, folder, &worker, &facts, &mut |step| {
            let goes_on = take(step);
            // A page that is gone needs no size, and its reader sees that it is.
            if let Some((outdated, pipe)) = &sizes
                && let Some(boxes) = outdated.take()
            {
                let _ = notice(&mut *locked(pipe), &boxes);
            }
            goes_on
        })
    })
}

/// Gives the caller what the page comes to until one of them ends.
fn take_facts(
    job: &BrowserlessExecutionJob,
    folder: &Path,
    worker: &Worker,
    facts: &mpsc::Receiver<Notice>,
    take: &mut dyn FnMut(FollowStep) -> bool,
) -> Result<FollowEnd, Box<dyn Error>> {
    let mut deferred = None;
    // After which news the silence was told.
    let mut told = None;
    loop {
        let news = locked(&worker.watch.news).last;
        let next = match told == Some(news) {
            true => facts
                .recv()
                .map_err(|_| mpsc::RecvTimeoutError::Disconnected),
            false => facts.recv_timeout(FOLLOW_QUIET.saturating_sub(news.elapsed())),
        };
        let first = match next {
            Ok(first) => first,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                // Something can have come in the meantime.
                if locked(&worker.watch.news).last == news {
                    told = Some(news);
                    if !take(FollowStep::Quiet) {
                        return Ok(FollowEnd::Stopped);
                    }
                }
                continue;
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        };
        let (said, renewed) = Said::drain(first, facts, &mut deferred, Instant::now());
        if job
            .cancellation
            .as_ref()
            .is_some_and(|flag| flag.load(Ordering::SeqCst))
        {
            return Ok(FollowEnd::Stopped);
        }
        let last = match said.last {
            Some((Fact::Unchanged { loaded }, revision)) => {
                Some(FollowStep::Unchanged { revision, loaded })
            }
            Some((Fact::Reload, _)) => return Ok(FollowEnd::Reload),
            Some((Fact::Broken { reason }, revision)) => {
                Some(FollowStep::Broken { reason, revision })
            }
            Some((Fact::Settled { file, fact }, revision)) => {
                Some(FollowStep::Settled(settled(&file, fact)?, revision))
            }
            Some((Fact::Renewed, _)) => return Ok(FollowEnd::Renewed),
            Some((Fact::Heard(_) | Fact::Listens | Fact::Resizes, _)) | None => None,
        };
        let listens = said.listens.map(FollowStep::Listens);
        let heard = said.heard.map(FollowStep::Heard);
        let taken_in = said.taken_in.map(FollowStep::Heard);
        let computing = said.computing.filter(|over| !over.load(Ordering::SeqCst));
        let computing = computing.map(|over| FollowStep::Computing {
            output: stuck::loaded_so_far(folder),
            over,
        });
        let steps = taken_in.into_iter().chain(last);
        let steps = steps.chain(listens).chain(heard);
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
        && let Some(output) = stuck::report(&reason, folder)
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
    /// What the page heard before that and nobody was told yet. Without it a result counts as news.
    taken_in: Option<Words>,
    /// The page listens since then. Nothing that comes later makes that old.
    listens: Option<FollowRevision>,
    /// The page takes in something that came after it.
    heard: Option<Words>,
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
            Fact::Listens => self.listens = Some(revision),
            Fact::Resizes => {}
            Fact::Heard(words) => {
                // Two batches without a result between them say something new when one does.
                self.heard = self.heard.max(Some(words));
            }
            Fact::Settled { .. }
            | Fact::Broken { .. }
            | Fact::Unchanged { .. }
            | Fact::Reload
            | Fact::Renewed => {
                self.taken_in = self.taken_in.max(self.heard.take());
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
    Heard(Words),
    Listens,
    /// It calls observers again and computes until its next result.
    Resizes,
    Settled {
        file: PathBuf,
        fact: Value,
    },
    Broken {
        reason: String,
    },
    Unchanged {
        loaded: bool,
    },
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
                match fact["word"].as_str() {
                    Some(word) => queue.said(word),
                    None => queue.queued(),
                }
                None
            }
            "heard" => Some(Self::Heard(queue.arrived(fact["refused"] == true))),
            "listens" => Some(Self::Listens),
            "resizes" => Some(Self::Resizes),
            "unchanged" => Some(Self::Unchanged {
                loaded: fact["requests"].as_u64().is_some_and(|count| count > 0),
            }),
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
            (Self::Unchanged { loaded: false }, Self::Unchanged { .. }) => newer,
            (_, Self::Heard(_) | Self::Listens | Self::Resizes | Self::Unchanged { .. }) => self,
            (
                Self::Settled { file, .. },
                Self::Settled { .. } | Self::Broken { .. } | Self::Reload | Self::Renewed,
            ) => {
                // Nobody will read this one.
                let _ = fs::remove_file(file);
                newer
            }
            (
                Self::Heard(_)
                | Self::Listens
                | Self::Resizes
                | Self::Broken { .. }
                | Self::Unchanged { .. }
                | Self::Reload
                | Self::Renewed,
                _,
            ) => newer,
        }
    }
}

/// Answers what an open page measures.
struct Layouts<'l, W> {
    layout: &'l mut dyn OpenLayout,
    pipe: &'l Mutex<W>,
}

/// Reads what the worker writes: its lines, and between them the documents that it wants laid
/// out. Such a request begins with its length, whose first byte is zero and begins no line.
fn read_facts(
    from_worker: impl Read,
    folder: &Path,
    watch: &Watch,
    facts: &mpsc::Sender<Notice>,
    mut layouts: Option<Layouts<'_, impl Write>>,
) {
    let mut from_worker = BufReader::new(from_worker);
    let queue = FollowQueue::default();
    let mut revision = queue.batch();
    let mut line = String::new();
    while let Ok([first, ..]) = from_worker.fill_buf() {
        if *first == 0 {
            // Whoever cannot be answered waits for ever, so the page ends with its reader.
            let answered = layouts
                .as_mut()
                .is_some_and(|layouts| layouts.answer(&mut from_worker).is_ok());
            if !answered {
                break;
            }
            continue;
        }
        line.clear();
        if from_worker.read_line(&mut line).is_err() {
            break;
        }
        let Some(mut fact) = Fact::read(line.trim_end(), folder, &queue) else {
            continue;
        };
        // "heard" and removing the batch are synchronous on the host. Later arrivals
        // supersede this batch even when the reader is ahead of the caller.
        if matches!(fact, Fact::Heard(_)) {
            revision = queue.batch();
        }
        if let Some(Layouts { layout, .. }) = &mut layouts {
            match &mut fact {
                Fact::Heard(_) => layout.begin(),
                Fact::Settled { fact, .. } => {
                    if let Some(report) = layout.report() {
                        fact["layouts"] = report;
                    }
                }
                Fact::Listens
                | Fact::Resizes
                | Fact::Broken { .. }
                | Fact::Unchanged { .. }
                | Fact::Reload
                | Fact::Renewed => {}
            }
        }
        watch.hear(&fact);
        if facts.send(Notice::Worker(fact, revision.clone())).is_err() {
            break;
        }
    }
    // Nobody computes any more.
    locked(&watch.work).end();
}

impl<W: Write> Layouts<'_, W> {
    fn answer(&mut self, from_worker: &mut impl Read) -> std::io::Result<()> {
        let mut length = [0; 4];
        from_worker.read_exact(&mut length)?;
        let request = request(from_worker, u32::from_be_bytes(length))?;
        let snapshot = decode_snapshot(&request);
        let answer = snapshot.and_then(|snapshot| self.layout.measure(&snapshot));
        reply(&mut *locked(self.pipe), answer.as_ref())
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
    use dui_ports::OutdatedSizes;

    const HEARD: Fact = Fact::Heard(Words::New);

    const NOBODY: Option<Layouts<'static, Vec<u8>>> = None;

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
        assert!(matches!(
            read(r#"{"follow":"heard"}"#),
            Some(Fact::Heard(_))
        ));
        assert!(matches!(
            read(r#"{"follow":"listens"}"#),
            Some(Fact::Listens)
        ));
        assert!(matches!(
            read(r#"{"follow":"unchanged"}"#),
            Some(Fact::Unchanged { loaded: false })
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
            Some(Fact::Heard(Words::New))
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
            news: Mutex::default(),
        };
        let (tx, rx) = mpsc::channel();
        read_facts(lines.as_bytes(), dir.path(), &watch, &tx, NOBODY);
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
        assert!(read().heard.is_some());
        assert!(read().last.is_none(), "published before the queued message");
        let hearing = read();
        assert!(hearing.heard.is_some() && hearing.last.is_none());
        assert!(file.is_file());
        let Some((Fact::Settled { file, fact }, revision)) = read().last else {
            panic!("unchanged lost the deferred result");
        };
        assert!(revision.is_current());
        let result = settled(&file, fact).expect("read the confirmed file");
        assert_eq!(result.output["marker"], "last change");
        assert!(rx.try_recv().is_err());
    }

    /// Doubles what a document says of itself, up to a limit for each message.
    #[derive(Default)]
    struct Doubles(u64);

    impl OpenLayout for Doubles {
        fn begin(&mut self) {
            self.0 = 0;
        }
        fn measure(&mut self, snapshot: &Value) -> Option<Value> {
            self.0 += 1;
            let size = snapshot["size"].as_u64()?;
            (self.0 < 2).then(|| serde_json::json!(size * 2))
        }
        fn report(&self) -> Option<Value> {
            Some(serde_json::json!(self.0))
        }
        fn outdated(&self) -> OutdatedSizes {
            OutdatedSizes::default()
        }
    }

    fn answered(stream: &[u8]) -> (Vec<u8>, Vec<Fact>) {
        let watch = Watch {
            worker: std::process::id(),
            work: Mutex::new(Work::opening(Duration::from_secs(10))),
            excess: Mutex::default(),
            news: Mutex::default(),
        };
        let (tx, rx) = mpsc::channel();
        let (mut layout, pipe) = (Doubles::default(), Mutex::default());
        let layouts = Layouts {
            layout: &mut layout,
            pipe: &pipe,
        };
        read_facts(stream, Path::new("/w"), &watch, &tx, Some(layouts));
        drop(tx);
        let facts = rx.iter().filter_map(|notice| match notice {
            Notice::Worker(fact, _) => Some(fact),
            Notice::Computing(_) => None,
        });
        (pipe.into_inner().expect("replies"), facts.collect())
    }

    #[test]
    fn an_open_page_is_answered_between_its_lines() {
        let ask = |size: u64| {
            let body = serde_json::to_vec(&serde_json::json!({"size": size})).expect("request");
            let length = u32::try_from(body.len()).expect("length").to_be_bytes();
            [length.as_slice(), &body].concat()
        };
        let heard = b"{\"follow\":\"heard\"}\n".as_slice();
        let changed = b"{\"follow\":\"changed\",\"result\":\"/w/out.1\"}\n".as_slice();
        let (pipe, facts) = answered(&[heard, &ask(4), &ask(5), changed, heard, &ask(6)].concat());
        // The second answer of the first message is empty. The next message begins anew.
        assert_eq!(pipe, b"\0\0\0\x018\0\0\0\0\0\0\0\x0212");
        let [Fact::Heard(_), Fact::Settled { fact, .. }, Fact::Heard(_)] = facts.as_slice() else {
            panic!("the lines beside the requests are facts");
        };
        assert_eq!(fact["layouts"], 2);
    }

    #[test]
    fn a_request_that_is_cut_off_or_too_large_ends_the_reader() {
        let heard = b"{\"follow\":\"heard\"}\n".as_slice();
        let too_large = [b"\0\xff\xff\xff", heard].concat();
        for broken in [b"\0\0\0\x09{}".as_slice(), &too_large] {
            let (pipe, facts) = answered(broken);
            assert!(pipe.is_empty() && facts.is_empty());
        }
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
            .send(Notice::Worker(
                Fact::Unchanged { loaded: false },
                consumed.clone(),
            ))
            .expect("unchanged");
        let (said, renewed) = Said::drain(first, &facts, &mut None, Instant::now());
        assert!(!renewed && said.heard.is_none());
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
        let heard = Notice::Worker(Fact::Heard(Words::New), queue.batch());
        let (said, _) = Said::drain(heard, &facts, &mut deferred, Instant::now());
        assert!(said.heard.is_some() && said.last.is_none());
        let second = result("two");
        queue.queued();
        let (said, _) = Said::drain(second, &facts, &mut deferred, Instant::now());
        assert!(said.last.is_none());
        assert!(!dir.path().join("one").exists());
        assert!(dir.path().join("two").is_file());
        let same = Notice::Worker(Fact::Unchanged { loaded: false }, queue.batch());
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
        let first = Notice::Worker(Fact::Heard(Words::New), queue.batch());
        for _ in 0..128 {
            queue.queued();
            sender
                .send(Notice::Worker(
                    Fact::Unchanged { loaded: false },
                    queue.batch(),
                ))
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
            (said.last.is_some(), said.heard.is_some())
        };
        assert_eq!(said(vec![HEARD]), (false, true));
        assert_eq!(
            said(vec![HEARD, Fact::Unchanged { loaded: false }]),
            (true, false)
        );
        assert_eq!(
            said(vec![Fact::Unchanged { loaded: false }, HEARD]),
            (true, true)
        );
    }

    /// A page that finishes at once is read together with what it heard.
    #[test]
    fn a_result_comes_after_what_the_page_heard_for_it() {
        let taken_in = |words: &[Words]| {
            let mut said = Said::default();
            let queue = FollowQueue::default();
            for word in words {
                for fact in [Fact::Heard(*word), Fact::Unchanged] {
                    said.add(Notice::Worker(fact, queue.batch()));
                }
            }
            assert!(said.heard.is_none());
            said.taken_in
        };
        assert_eq!(taken_in(&[]), None);
        assert_eq!(taken_in(&[Words::Nothing]), Some(Words::Nothing));
        let several = [Words::New, Words::Repeated, Words::Nothing];
        assert_eq!(taken_in(&several[1..]), Some(Words::Repeated));
        assert_eq!(taken_in(&several), Some(Words::New), "news stays news");
    }

    #[test]
    fn what_the_server_repeats_does_not_break_the_silence() {
        let mut news = News::default();
        let start = news.last;
        let mut hear = |fact: Fact, second| {
            news.hear(&fact, start + Duration::from_secs(second));
            news.last.duration_since(start).as_secs()
        };
        assert_eq!(hear(Fact::Heard(Words::Repeated), 1), 0);
        assert_eq!(hear(Fact::Unchanged { loaded: false }, 2), 0);
        assert_eq!(hear(Fact::Heard(Words::New), 3), 3);
        assert_eq!(hear(Fact::Heard(Words::Repeated), 4), 3);
        assert_eq!(
            hear(Fact::Unchanged { loaded: false }, 5),
            5,
            "it took the news in"
        );
        assert_eq!(hear(Fact::Heard(Words::Repeated), 6), 5);
        let reason = "refused".to_owned();
        assert_eq!(hear(Fact::Broken { reason }, 7), 7);
        assert_eq!(hear(Fact::Unchanged { loaded: false }, 8), 7);
    }

    #[test]
    fn what_the_server_repeats_supersedes_no_result() {
        let queue = FollowQueue::default();
        let queued = |word: &str| {
            let line = format!(r#"{{"follow":"queued","word":"{word}"}}"#);
            assert!(Fact::read(&line, Path::new("/"), &queue).is_none());
        };
        queued("refused");
        let result = queue.batch();
        queued("refused");
        assert!(result.is_current());
        queued("saved");
        assert!(!result.is_current());
    }

    #[test]
    fn what_the_page_hears_is_new_when_any_of_it_is() {
        let folder = Path::new("/");
        let queue = FollowQueue::default();
        let mut said = Said::default();
        let mut hear = |words: &[&str]| {
            for word in words {
                let line = format!(r#"{{"follow":"queued","word":"{word}"}}"#);
                assert!(Fact::read(&line, folder, &queue).is_none());
            }
            let heard = Fact::read(r#"{"follow":"heard"}"#, folder, &queue).expect("a batch");
            said.add(Notice::Worker(heard, queue.batch()));
            said.heard
        };
        assert_eq!(hear(&["error"]), Some(Words::New));
        assert_eq!(hear(&["error"]), Some(Words::New), "the first one is open");
        said.add(Notice::Worker(
            Fact::Unchanged { loaded: false },
            queue.batch(),
        ));
        let mut hear = |word: &str| {
            queue.said(word);
            said.add(Notice::Worker(
                Fact::Heard(queue.arrived(false)),
                queue.batch(),
            ));
            said.heard
        };
        assert_eq!(hear("error"), Some(Words::Repeated));
        assert_eq!(hear("error"), Some(Words::Repeated));
        assert_eq!(hear("saved"), Some(Words::New));
    }

    #[test]
    fn a_connection_that_is_refused_is_no_word_of_the_server() {
        let queue = FollowQueue::default();
        let read = |line| match Fact::read(line, Path::new("/"), &queue) {
            Some(Fact::Heard(words)) => Some(words),
            _ => None,
        };
        let refused = r#"{"follow":"heard","refused":true}"#;
        assert_eq!(read(refused), Some(Words::Nothing));
        queue.said("saved");
        assert_eq!(read(refused), Some(Words::New), "a word came as well");
    }

    #[test]
    fn nothing_hides_that_the_page_listens() {
        let said = |facts: Vec<Fact>| {
            let mut said = Said::default();
            let queue = FollowQueue::default();
            facts
                .into_iter()
                .for_each(|fact| said.add(Notice::Worker(fact, queue.batch())));
            (
                said.last.is_some(),
                said.listens.is_some(),
                said.heard.is_some(),
            )
        };
        assert_eq!(said(vec![HEARD]), (false, false, true));
        assert_eq!(said(vec![HEARD, Fact::Listens]), (false, true, true));
        let busy = vec![
            Fact::Unchanged { loaded: false },
            HEARD,
            Fact::Listens,
            Fact::Unchanged { loaded: false },
        ];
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
        let fact = settled("0").or_newer(Fact::Unchanged { loaded: false });
        assert!(matches!(&fact, Fact::Settled { file, .. } if file.exists()));
        let newer = fact.or_newer(settled("1"));
        assert!(matches!(&newer, Fact::Settled { file, .. } if file.ends_with("1")));
        assert!(!folder.path().join("0").exists(), "nobody reads it");
    }
}
