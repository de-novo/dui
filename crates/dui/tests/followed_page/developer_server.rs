//! A small server that stands for the developer's, and the viewer over a run of its page.

use serde_json::Value;
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{BufRead as _, BufReader, ErrorKind, Read as _, Write as _},
    iter,
    net::{SocketAddr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    process::{Child, Command, ExitStatus, Stdio},
    rc::Rc,
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant, SystemTime},
};

pub const PAGE: &str = r#"<!doctype html><html><head><title>Notes</title></head>
<body><main></main><script type="module" src="/main.js"></script></body></html>"#;
/// How long a slow machine may take for one step.
pub const PATIENCE: Duration = Duration::from_secs(60);

/// The developer's server. It refuses a file without a text.
#[derive(Clone, Default)]
pub struct Server {
    files: Arc<Mutex<BTreeMap<String, Option<String>>>>,
    /// What it answers for an address without a file.
    missing_page: Arc<Mutex<Option<String>>>,
    /// The files that are no text.
    bytes: Arc<Mutex<BTreeMap<String, Vec<u8>>>>,
    streams: Arc<Mutex<Vec<TcpStream>>>,
    /// Whether it tells all open pages of a file that it refuses, each time it is asked for.
    pub is_loud: Arc<AtomicBool>,
    /// How often each path was asked for.
    pub asked: Arc<Mutex<BTreeMap<String, usize>>>,
    worker_requests: Arc<Mutex<BTreeMap<String, usize>>>,
    comparisons: Arc<Mutex<BTreeMap<String, usize>>>,
    listening: Arc<Mutex<Vec<SocketAddr>>>,
    replying: Arc<AtomicUsize>,
    held: Arc<(Mutex<HeldFiles>, Condvar)>,
    /// The documents and files that it has rendered and does not render now, the latest one last.
    /// It tells all open pages of each change, when it does that at all.
    rendered: Arc<Mutex<Option<Vec<String>>>>,
    /// How long the answers for some paths take.
    delays: Arc<Mutex<BTreeMap<String, Duration>>>,
    gate: Arc<(Mutex<Gate>, Condvar)>,
    /// A single comparison whose reply is already fixed, independent of later edits.
    comparison: Arc<Mutex<Option<Comparison>>>,
    /// What it says to each page as soon as that listens.
    pub greeting: Arc<Mutex<Vec<String>>>,
    /// The updates that it keeps for the open pages. It drops them when anybody asks for a
    /// document, which has all of them already, and answers for a dropped one with an empty text.
    kept: Arc<Mutex<Kept>>,
    /// The `Date` of its answers, which it writes for `{{date}}` as well.
    pub date: Arc<Mutex<Option<String>>>,
    /// Whether each answer is two seconds later than the one before it, instead.
    pub ticks: Arc<AtomicBool>,
    /// The second at which the first of them is.
    pub first_second: Arc<AtomicUsize>,
    answers: Arc<AtomicUsize>,
    /// What it keeps as `next dev`, when it is one.
    next: Arc<Mutex<Option<Next>>>,
}

#[derive(Default)]
struct HeldFiles {
    all: BTreeSet<String>,
    first_workers: BTreeSet<String>,
}

struct Comparison {
    path: String,
    ready: mpsc::Sender<()>,
    go: mpsc::Receiver<()>,
    sent: mpsc::Sender<bool>,
}

pub(super) struct HeldReply {
    ready: mpsc::Receiver<()>,
    go: mpsc::Sender<()>,
    sent: mpsc::Receiver<bool>,
}

impl HeldReply {
    pub(super) fn await_request(&self) {
        self.ready
            .recv_timeout(PATIENCE)
            .expect("the old body is ready");
    }

    pub(super) fn release(self) {
        self.go.send(()).expect("allow the old reply");
        assert!(
            self.sent
                .recv_timeout(PATIENCE)
                .expect("the old reply was sent")
        );
    }
}

/// The connections of hot reload, and the documents that have their debug data already.
#[derive(Default)]
struct Next {
    sockets: Vec<TcpStream>,
    told: BTreeSet<String>,
}

/// An id of the same length for each request.
fn id_of(number: usize) -> String {
    let number = u64::try_from(number).expect("a number");
    format!("{:016x}", number.wrapping_mul(0x9e37_79b9_7f4a_7c15))
}

#[derive(Default)]
struct Kept {
    updates: BTreeSet<String>,
    announced: Option<Instant>,
    soonest: Option<Duration>,
}

/// Where pages wait until one after another is let through. What dui itself asks for passes.
#[derive(Default)]
struct Gate {
    path: Option<String>,
    arrived: usize,
    let_through: usize,
    answered: usize,
    /// What pages asked for since the gate is there, and when: for the message of a test.
    asked: Vec<(Instant, String)>,
}

impl Server {
    pub fn start(&self) -> String {
        self.start_at("127.0.0.1:0")
    }

    /// The same at the address that it had before [`Self::stop`].
    pub fn start_at(&self, address: &str) -> String {
        let listener = TcpListener::bind(address).expect("server");
        let address = listener.local_addr().expect("address");
        self.listening.lock().expect("listeners").push(address);
        let server = self.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                if !server
                    .listening
                    .lock()
                    .expect("listeners")
                    .contains(&address)
                {
                    break;
                }
                let server = server.clone();
                server.replying.fetch_add(1, Ordering::SeqCst);
                thread::spawn(move || {
                    server.answer(stream);
                    server.replying.fetch_sub(1, Ordering::SeqCst);
                });
            }
        });
        format!("http://{address}")
    }

    /// Includes requests that reached the listener before the handler started.
    pub fn replying(&self) -> bool {
        self.replying.load(Ordering::SeqCst) != 0
    }

    /// Where it listens.
    pub fn address(&self) -> String {
        let listening = self.listening.lock().expect("listeners");
        listening.first().expect("a server").to_string()
    }

    /// Stop accepting requests and close existing event streams.
    pub fn stop(&self) {
        let addresses = std::mem::take(&mut *self.listening.lock().expect("listeners"));
        for address in addresses {
            // Wake accept even if the page has not connected yet.
            let _ = TcpStream::connect(address);
        }
        self.streams.lock().expect("streams").clear();
        if let Some(next) = &mut *self.next.lock().expect("next dev") {
            next.sockets.clear();
        }
    }

    /// Says from now on over a WebSocket what `next dev` says to each page.
    pub fn speak_as_next_dev(&self) {
        *self.next.lock().expect("next dev") = Some(Next::default());
    }

    /// Says that `next dev` rendered something, which changes nothing in an open page.
    pub fn tell_as_next_dev(&self) {
        if let Some(next) = &mut *self.next.lock().expect("next dev") {
            next.sockets.iter_mut().for_each(next_dev::say_nothing_new);
        }
    }

    /// Whether the page that asked for `path` with this `key` has a connection now.
    fn connected(&self, stream: &mut TcpStream, path: &str, key: &str) -> bool {
        let mut next = self.next.lock().expect("next dev");
        let (Some(next), Some(page)) = (&mut *next, next_dev::page_of(path)) else {
            return false;
        };
        let is_first = next.told.insert(page.to_owned());
        next_dev::greet(stream, key, page, is_first);
        next.sockets.push(stream.try_clone().expect("connection"));
        true
    }

    fn answer(&self, mut stream: TcpStream) {
        let mut lines = BufReader::new(stream.try_clone().expect("stream")).lines();
        let Some(Ok(request)) = lines.next() else {
            return;
        };
        // The viewer also rechecks served inputs through dui-loopback.
        // Those GETs request identity encoding and close the connection.
        // Count any unfamiliar request as a load, so a changed
        // client cannot silently hide an extra application request.
        let mut identity = false;
        let mut close = false;
        let mut socket_key = None;
        for line in lines
            .map_while(Result::ok)
            .take_while(|line| !line.is_empty())
        {
            let Some((name, value)) = line.split_once(':') else {
                continue;
            };
            match name.to_ascii_lowercase().as_str() {
                "accept-encoding" => identity = value.trim().eq_ignore_ascii_case("identity"),
                "sec-websocket-key" => socket_key = Some(value.trim().to_owned()),
                "connection" => close = value.trim().eq_ignore_ascii_case("close"),
                _ => {}
            }
        }
        let path = request.split(' ').nth(1).unwrap_or("/").to_owned();
        if let Some(key) = socket_key
            && self.connected(&mut stream, &path, &key)
        {
            return;
        }
        let is_page = !(identity && close);
        let first_worker = if is_page {
            let mut loads = self.worker_requests.lock().expect("script loads");
            let count = loads.entry(path.clone()).or_default();
            *count += 1;
            *count == 1
        } else {
            let mut comparisons = self.comparisons.lock().expect("comparisons");
            *comparisons.entry(path.clone()).or_default() += 1;
            false
        };
        let mut asked = self.asked.lock().expect("asked");
        let number = asked.entry(path.clone()).or_default();
        *number += 1;
        let number = *number;
        drop(asked);
        self.wait_for_release(&path, first_worker);
        let delay = self.delays.lock().expect("delays").get(&path).copied();
        if path != "/events" {
            self.name_rendered(|rendered| rendered.retain(|it| *it != path));
            thread::sleep(delay.unwrap_or_default());
            self.name_rendered(|rendered| rendered.push(path.clone()));
        }
        let is_gated = is_page && self.wait_at_the_gate(&path);
        if path == "/events" {
            let head = "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\n\r\n: open\n\n";
            // Who reads that the stream is open is told of every save from then on.
            let mut streams = self.streams.lock().expect("streams");
            if self.listening.lock().expect("listeners").is_empty() {
                return;
            }
            // In one write: a page takes a pause between its first words for their end.
            let greeting = self.greeting.lock().expect("greeting").clone();
            let words = greeting.iter().map(|word| format!("data: {word}\n\n"));
            let answer: String = iter::once(head.to_owned()).chain(words).collect();
            stream.write_all(answer.as_bytes()).unwrap_or_default();
            streams.push(stream);
            if is_gated {
                self.gate.0.lock().expect("gate").answered += 1;
            }
            return;
        }
        let bytes = self.bytes.lock().expect("files").get(&path).cloned();
        if let Some(bytes) = bytes {
            let head = format!(
                "HTTP/1.1 200 OK\r\ncontent-type: font/ttf\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                bytes.len()
            );
            let answer = [head.as_bytes(), &bytes].concat();
            stream.write_all(&answer).unwrap_or_default();
            return;
        }
        let file = self.files.lock().expect("files").get(&path).cloned();
        if matches!(&file, Some(Some(text)) if text.starts_with("<!doctype html>")) {
            let mut kept = self.kept.lock().expect("kept updates");
            let since = kept.announced.map(|announced| announced.elapsed());
            kept.soonest = kept.soonest.into_iter().chain(since).min();
            let dropped = std::mem::take(&mut kept.updates);
            drop(kept);
            for update in dropped {
                self.give(&update, Some(String::new()));
            }
        }
        let mut date = self.date.lock().expect("date").clone();
        if self.ticks.load(Ordering::SeqCst) {
            let first = self.first_second.load(Ordering::SeqCst);
            let seconds = first + 2 * self.answers.fetch_add(1, Ordering::SeqCst);
            let (minutes, seconds) = (seconds / 60, seconds % 60);
            date = Some(format!("Thu, 31 Dec 2026 04:{minutes:02}:{seconds:02} GMT"));
        }
        let head = date.as_ref().map(|date| format!("date: {date}\r\n"));
        let head = head.unwrap_or_default();
        let (status, text) = match file {
            // What a server writes anew for each request: a word, or as many as nobody can foresee.
            Some(Some(text)) => {
                let text = text.replace("{{date}}", &date.unwrap_or_default());
                let text = text.replace("{{number}}", &number.to_string());
                let second = SystemTime::UNIX_EPOCH.elapsed().unwrap_or_default();
                let text = text.replace("{{second}}", &second.as_secs().to_string());
                let id = id_of(number);
                let text = text.replace("{{id}}", &id);
                let text =
                    text.replace("{{varying_id}}", &format!("{}{id}", "a".repeat(number % 7)));
                ("200 OK", text.replace("{{words}}", &"word ".repeat(number)))
            }
            Some(None) => {
                if self.is_loud.load(Ordering::SeqCst) {
                    self.tell(&path);
                }
                ("500 Broken", "it does not compile".to_owned())
            }
            None => {
                let page = self.missing_page.lock().expect("missing page");
                ("404 Not Found", page.clone().unwrap_or_default())
            }
        };
        let kind = if text.starts_with("<!doctype html>") {
            "text/html"
        } else if text.starts_with("<svg") {
            "image/svg+xml"
        } else if path
            .split('?')
            .next()
            .is_some_and(|path| path.ends_with(".css"))
        {
            "text/css"
        } else {
            "text/javascript"
        };
        let length = text.len();
        let answer = format!(
            "HTTP/1.1 {status}\r\ncontent-type: {kind}\r\n{head}content-length: {length}\r\nconnection: close\r\n\r\n{text}"
        );
        // Only a comparison pauses. Snapshot the body before the next save and
        // release the server locks before waiting for the test.
        let comparison = (!is_page)
            .then(|| {
                self.comparison
                    .lock()
                    .expect("comparison")
                    .take_if(|reply| reply.path == path)
            })
            .flatten();
        if let Some(reply) = comparison {
            let _ = reply.ready.send(());
            let _ = reply.go.recv_timeout(PATIENCE);
            let _ = reply.sent.send(stream.write_all(answer.as_bytes()).is_ok());
        } else {
            stream.write_all(answer.as_bytes()).unwrap_or_default();
        }
        if is_gated {
            self.gate.0.lock().expect("gate").answered += 1;
        }
    }

    /// Lets every page that asks for `path` wait from now on, or none any more.
    pub fn set_gate(&self, path: Option<&str>) {
        self.gate.0.lock().expect("gate").path = path.map(str::to_owned);
        self.gate.1.notify_all();
    }

    /// How many pages came to the gate so far.
    pub fn arrived(&self) -> usize {
        self.gate.0.lock().expect("gate").arrived
    }

    /// Whether a page waits at the gate.
    pub fn has_one_waiting(&self) -> bool {
        let gate = self.gate.0.lock().expect("gate");
        gate.arrived > gate.let_through
    }

    /// How many of them were let through one by one.
    pub fn let_through(&self) -> usize {
        self.gate.0.lock().expect("gate").let_through
    }

    /// Which pages wait at the gate, and all that pages asked for since it is there.
    pub fn gate_report(&self) -> String {
        let gate = self.gate.0.lock().expect("gate");
        let first = gate.asked.first().map(|(at, _)| *at);
        let asked = gate.asked.iter().map(|(at, path)| {
            let since = first.map_or(Duration::ZERO, |first| at.duration_since(first));
            format!("{:.2} s {path}", since.as_secs_f32())
        });
        format!(
            "{} came to {:?}, {} were let through, {} have the answer; asked: {}",
            gate.arrived,
            gate.path,
            gate.let_through,
            gate.answered,
            asked.collect::<Vec<_>>().join(", ")
        )
    }

    /// Lets the page that came next to the gate through, and waits until it has its answer.
    pub fn let_one_through(&self) {
        let mut gate = self.gate.0.lock().expect("gate");
        gate.let_through += 1;
        let page = gate.let_through;
        drop(gate);
        self.gate.1.notify_all();
        let started = Instant::now();
        while self.gate.0.lock().expect("gate").answered < page {
            let waits = started.elapsed() < PATIENCE;
            assert!(waits, "page {page} gets no answer: {}", self.gate_report());
            thread::sleep(Duration::from_millis(5));
        }
    }

    /// Whether it had to wait.
    fn wait_at_the_gate(&self, path: &str) -> bool {
        let mut gate = self.gate.0.lock().expect("gate");
        if gate.path.is_some() {
            gate.asked.push((Instant::now(), path.to_owned()));
        }
        if gate.path.as_deref() != Some(path) {
            return false;
        }
        gate.arrived += 1;
        let page = gate.arrived;
        let waited = self.gate.1.wait_while(gate, |gate| {
            gate.path.as_deref() == Some(path) && gate.let_through < page
        });
        drop(waited.expect("gate"));
        true
    }

    /// Gives `text` as the script from now on and has the open pages load themselves again.
    pub fn save(&self, text: Option<String>) {
        self.give("/main.js", text);
        self.tell("saved");
    }

    /// Gives `text` as another version of a part, which the open pages take in. Tells them until
    /// one asks for it: on a busy machine nobody sees from outside when a page listens.
    pub fn update(&self, part: &str, text: &str) {
        self.give(part, Some(text.to_owned()));
        let before = self.questions(part);
        let started = Instant::now();
        while self.questions(part) == before {
            assert!(started.elapsed() < PATIENCE, "no page is told of {part}");
            self.tell(part);
            let told = Instant::now();
            while self.questions(part) == before && told.elapsed() < Duration::from_secs(1) {
                thread::sleep(Duration::from_millis(20));
            }
        }
    }

    /// Keeps `text` for the open pages until somebody asks for a document, and tells them of it
    /// with `word`.
    pub fn announce_update(&self, path: &str, text: String, word: &str) {
        self.give(path, Some(text));
        let mut kept = self.kept.lock().expect("kept updates");
        kept.updates.insert(path.to_owned());
        kept.announced = Some(Instant::now());
        drop(kept);
        self.tell(word);
    }

    /// The shortest time from the word of an update to the next question for a document.
    pub fn soonest_document(&self) -> Option<Duration> {
        self.kept.lock().expect("kept updates").soonest
    }

    pub fn give(&self, path: &str, text: Option<String>) {
        let mut files = self.files.lock().expect("files");
        files.insert(path.to_owned(), text);
    }

    /// Answers with `page` for every address without a file.
    pub fn give_missing_page(&self, page: &str) {
        *self.missing_page.lock().expect("missing page") = Some(page.to_owned());
    }

    pub fn give_bytes(&self, path: &str, bytes: Vec<u8>) {
        let mut files = self.bytes.lock().expect("files");
        files.insert(path.to_owned(), bytes);
    }

    /// Lets everyone who asks for one of `paths` wait for the answer.
    pub fn hold(&self, paths: &[&str]) {
        let held = paths.iter().map(|path| (*path).to_owned());
        self.held.0.lock().expect("held files").all.extend(held);
    }

    /// Hold only the first application request per path. Comparisons and retries can finish.
    pub(super) fn hold_first_workers(&self, paths: &[String]) {
        let mut held = self.held.0.lock().expect("held files");
        held.first_workers.extend(paths.iter().cloned());
    }

    pub(super) fn hold_comparison(&self, path: &str) -> HeldReply {
        let (start, ready) = mpsc::channel();
        let (go, wait) = mpsc::channel();
        let (done, sent) = mpsc::channel();
        let reply = Comparison {
            path: path.to_owned(),
            ready: start,
            go: wait,
            sent: done,
        };
        let old = self.comparison.lock().expect("comparison").replace(reply);
        assert!(old.is_none());
        HeldReply { ready, go, sent }
    }

    /// Tells all open pages from now on what is rendered.
    pub fn name_rendered_ones(&self) {
        *self.rendered.lock().expect("rendered") = Some(Vec::new());
    }

    /// Tells what is rendered after a `change`.
    pub fn name_rendered(&self, change: impl FnOnce(&mut Vec<String>)) {
        let mut rendered = self.rendered.lock().expect("rendered");
        if let Some(rendered) = &mut *rendered {
            change(rendered);
            let named: Vec<_> = rendered.iter().map(|it| format!("{it:?}:true")).collect();
            self.tell(&format!(r#"{{"rendered":{{{}}}}}"#, named.join(",")));
        }
    }

    /// Answers for `path` only after `time`.
    pub fn delay(&self, path: &str, time: Duration) {
        let mut delays = self.delays.lock().expect("delays");
        delays.insert(path.to_owned(), time);
    }

    pub fn release(&self, path: &str) {
        let mut held = self.held.0.lock().expect("held files");
        held.all.remove(path);
        held.first_workers.remove(path);
        drop(held);
        self.held.1.notify_all();
    }

    fn wait_for_release(&self, path: &str, first_worker: bool) {
        let held = self.held.0.lock().expect("held files");
        let waited = self.held.1.wait_while(held, |held| {
            held.all.contains(path) || (first_worker && held.first_workers.contains(path))
        });
        drop(waited.expect("held files"));
    }

    pub fn worker_requests(&self, path: &str) -> usize {
        let loads = self.worker_requests.lock().expect("script loads");
        loads.get(path).copied().unwrap_or_default()
    }

    /// Count comparisons directly so a concurrent worker cannot skew the result.
    pub(super) fn comparisons(&self, path: &str) -> usize {
        let comparisons = self.comparisons.lock().expect("comparisons");
        comparisons.get(path).copied().unwrap_or_default()
    }

    /// How often `path` was asked for.
    pub fn questions(&self, path: &str) -> usize {
        let asked = self.asked.lock().expect("asked");
        asked.get(path).copied().unwrap_or_default()
    }

    /// Waits until the page that stays open listens: one is connected, and no other one opened for
    /// a while. The quiet alone says nothing. The page that gave the first picture has ended by
    /// then, and on a busy computer the one that stays can take longer than that to connect, so a
    /// word of the server would reach nobody.
    pub fn wait_for_the_open_page(&self) {
        let started = Instant::now();
        let mut before = None;
        while self.pages().is_empty() || before != Some(self.openings()) {
            assert!(started.elapsed() < PATIENCE, "no page stays open");
            before = Some(self.openings());
            thread::sleep(Duration::from_secs(1));
        }
    }

    /// How many pages were opened: each of them listens once.
    pub fn openings(&self) -> usize {
        self.streams.lock().expect("streams").len()
    }

    /// The openings whose pages are still there, counted from 0. A page that is executed once ends
    /// its connection, and one that stays open keeps it.
    pub fn pages(&self) -> Vec<usize> {
        let is_there = |stream: &TcpStream| {
            stream.set_nonblocking(true).expect("connection");
            let end = stream.peek(&mut [0]);
            stream.set_nonblocking(false).expect("connection");
            end.is_err_and(|error| error.kind() == ErrorKind::WouldBlock)
        };
        let streams = self.streams.lock().expect("streams");
        let pages = streams.iter().enumerate();
        let pages = pages.filter(|(_, stream)| is_there(stream));
        pages.map(|(page, _)| page).collect()
    }

    /// Sends `word` to all open pages.
    pub fn tell(&self, word: &str) {
        for stream in self.streams.lock().expect("streams").iter_mut() {
            let message = format!("data: {word}\n\n");
            stream.write_all(message.as_bytes()).unwrap_or_default();
        }
    }
}

/// `dui serve --server` over a run of the page.
pub struct Viewer {
    /// Ends with the viewer that started it.
    process: Option<Child>,
    /// Which of the open viewers it is.
    name: &'static str,
    address: String,
    run: String,
    /// The folder of the run.
    folder: PathBuf,
    /// The selected screen.
    screen: RefCell<String>,
    directory: Rc<tempfile::TempDir>,
}

impl Drop for Viewer {
    fn drop(&mut self) {
        // One that ended already cannot be killed.
        if let Some(process) = &mut self.process {
            process.kill().unwrap_or_default();
            process.wait().map(|_| ()).unwrap_or_default();
        }
    }
}

/// The condition and picture details of one screen in a single live response.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub condition: String,
    pub reason: String,
    pub picture: Option<u64>,
    pub partial: bool,
}

impl Viewer {
    /// Opens the page whose script is `script`.
    pub fn open(server: &Server, script: &str) -> Self {
        Self::open_using(server, script, Path::new(env!("CARGO_BIN_EXE_dui")))
    }

    pub fn open_using(server: &Server, script: &str, executable: &Path) -> Self {
        server.give("/", Some(PAGE.to_owned()));
        server.save(Some(script.to_owned()));
        let files = [("index.html", PAGE), ("main.js", script), ("main.ts", "")];
        Self::serve(
            Self::repository(&files),
            Some(server),
            &[],
            false,
            executable,
        )
    }

    /// The same for a project where dui sees no saved files.
    pub fn open_without_repository(server: &Server, script: &str) -> Self {
        server.save(Some(script.to_owned()));
        let files = [("index.html", PAGE), ("main.js", script), ("main.ts", "")];
        Self::from_project(Self::project(&files), Some(server), &[], false)
    }

    /// The same for a project whose build tool is the one of this repository.
    pub fn over_with_packages(server: &Server, files: &[(&str, &str)]) -> Self {
        let directory = Self::repository(files);
        let packages = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../node_modules");
        let packages = packages.canonicalize().expect("npm ci");
        std::os::unix::fs::symlink(packages, directory.path().join("project/node_modules"))
            .expect("packages");
        Self::from_project(directory, Some(server), &[], false)
    }

    /// Materialize the server's local assets before the first document is opened.
    pub fn with_fonts(server: &Server, files: &[(&str, &str)], assets: &[(&str, &[u8])]) -> Self {
        let directory = Self::project(files);
        let project = directory.path().join("project");
        for (name, bytes) in assets {
            let file = project.join(name);
            fs::create_dir_all(file.parent().expect("font directory")).expect("directory");
            fs::write(file, bytes).expect("font");
        }
        Self::from_project(directory, Some(server), &[], false)
    }

    /// Follows `server` over a run of a project with these `files`.
    pub fn over(server: &Server, files: &[(&str, &str)]) -> Self {
        Self::mapped(Some(server), files, &[])
    }

    /// The same in a folder where nobody sees saved files.
    pub fn outside_a_repository(server: &Server, files: &[(&str, &str)]) -> Self {
        Self::from_project(Self::project(files), Some(server), &[], false)
    }

    fn mapped(server: Option<&Server>, files: &[(&str, &str)], options: &[&str]) -> Self {
        Self::mapped_at(server, files, options, false)
    }

    fn mapped_at(
        server: Option<&Server>,
        files: &[(&str, &str)],
        options: &[&str],
        detached: bool,
    ) -> Self {
        Self::from_project(Self::repository(files), server, options, detached)
    }

    fn project(files: &[(&str, &str)]) -> tempfile::TempDir {
        let directory = tempfile::tempdir().expect("directory");
        let root = directory.path();
        let project = root.join("project");
        for (name, text) in files {
            let file = project.join(name);
            fs::create_dir_all(file.parent().expect("folder")).expect("project");
            fs::write(file, text).expect("source");
        }
        directory
    }

    fn repository(files: &[(&str, &str)]) -> tempfile::TempDir {
        let directory = Self::project(files);
        let project = directory.path().join("project");
        // Saved files are seen in a repository only.
        let repository = Command::new("git")
            .arg("-C")
            .arg(&project)
            .args(["init", "--quiet"])
            .status();
        assert!(repository.expect("git").success());
        directory
    }

    fn from_project(
        directory: tempfile::TempDir,
        server: Option<&Server>,
        options: &[&str],
        detached: bool,
    ) -> Self {
        Self::serve(
            directory,
            server,
            options,
            detached,
            Path::new(env!("CARGO_BIN_EXE_dui")),
        )
    }

    fn serve(
        directory: tempfile::TempDir,
        server: Option<&Server>,
        options: &[&str],
        detached: bool,
        executable: &Path,
    ) -> Self {
        let root = directory.path();
        let project = root.join("project");
        let web = root.join("web");
        fs::create_dir_all(&web).expect("viewer");
        fs::write(web.join("index.html"), "viewer").expect("viewer");
        fs::write(web.join("viewer.wasm"), "").expect("viewer");
        let mapped = dui(root)
            .arg("map")
            .arg(&project)
            .output()
            .expect("dui map");
        let mapped: Value = serde_json::from_slice(&mapped.stdout).expect("report of dui map");
        let mut run = mapped["output"].as_str().expect("run").to_owned();
        if detached {
            let path = root.join("removed-from-the-archive");
            fs::rename(&run, &path).expect("detach the saved run");
            run = path.to_str().expect("path").to_owned();
        }

        let mut command = dui_from(root, executable);
        command
            .env("DUI_GPUI_WEB_DIR", &web)
            .args(["serve", &run, "--port", "0"])
            .args(options);
        if let Some(server) = server {
            command.args(["--server", &server.start()]);
        }
        let mut process = command.stdout(Stdio::piped()).spawn().expect("dui serve");
        let mut address = String::new();
        BufReader::new(process.stdout.take().expect("stdout"))
            .read_line(&mut address)
            .expect("address");
        let address = address.trim().trim_start_matches("http://").to_owned();
        let mut viewer = Self {
            process: Some(process),
            name: "first",
            address,
            run: String::new(),
            screen: RefCell::new("route:/".to_owned()),
            folder: run.into(),
            directory: Rc::new(directory),
        };
        let runs = viewer.get("/archive/runs.json");
        viewer.run = runs[0]["key"].as_str().expect("key").to_owned();
        viewer
    }

    /// A second window with the same size that shows the same run.
    pub fn beside(&self) -> Self {
        Self {
            process: None,
            name: "second",
            address: self.address.clone(),
            run: self.run.clone(),
            screen: self.screen.clone(),
            folder: self.folder.clone(),
            directory: Rc::clone(&self.directory),
        }
    }

    /// The model of the first page as another `dui` reads it from the server at `origin`.
    pub fn expanded(&self, origin: &str) -> Value {
        let out = self.directory.path().join("expanded.json");
        let ended = dui(self.directory.path())
            .arg("expand")
            .arg(self.folder.join("source-model.json"))
            .args(["--screen", "route:/", "--width", "400", "--height", "300"])
            .args(["--execute", "--server", origin, "--omit-expansion-report"])
            .arg("--out")
            .arg(&out)
            .stdout(Stdio::null())
            .status();
        assert!(ended.expect("dui expand").success());
        let text = fs::read_to_string(&out).expect("the model");
        fs::remove_file(&out).expect("the model");
        serde_json::from_str(&text).expect("a model")
    }

    fn get(&self, path: &str) -> Value {
        let body = self.file_at(path);
        serde_json::from_str(&body).unwrap_or_else(|error| panic!("{path}: {error}: {body}"))
    }

    /// The text that the viewer answers at `path`.
    fn file_at(&self, path: &str) -> String {
        String::from_utf8(self.bytes_at(path)).expect("a text")
    }

    fn bytes_at(&self, path: &str) -> Vec<u8> {
        let mut stream = TcpStream::connect(&self.address).expect("viewer");
        let host = &self.address;
        let request = format!("GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n");
        stream.write_all(request.as_bytes()).expect("request");
        let mut answer = Vec::new();
        stream.read_to_end(&mut answer).expect("answer");
        let head = answer.windows(4).position(|end| end == b"\r\n\r\n");
        answer.split_off(head.expect("body") + 4)
    }

    /// A file that the viewer keeps for the pictures of the run.
    pub fn asset(&self, name: &str) -> String {
        String::from_utf8(self.asset_bytes(name)).expect("a text")
    }

    pub fn asset_bytes(&self, name: &str) -> Vec<u8> {
        self.bytes_at(&format!("/archive/{}/{name}", self.run))
    }

    /// The names of the files in the folder of the saved run.
    pub fn saved_run(&self) -> BTreeSet<String> {
        let files = fs::read_dir(&self.folder).expect("the run");
        let names = files.map(|file| file.expect("a file").file_name());
        names.filter_map(|name| name.into_string().ok()).collect()
    }

    /// Where dui puts its temporary files.
    pub fn temporary(&self) -> PathBuf {
        self.directory.path().join("temporary")
    }

    /// Asks dui to end, as the computer does when it shuts down, and waits for it.
    pub fn interrupt(&mut self) -> ExitStatus {
        let process = self.process.as_mut().expect("the viewer that started dui");
        let number = process.id().to_string();
        let asked = Command::new("kill").args(["-TERM", &number]).status();
        assert!(asked.expect("kill").success());
        process.wait().expect("the end of dui")
    }

    /// Ends dui without a chance to do anything.
    pub fn kill(&mut self) {
        let process = self.process.as_mut().expect("the viewer that started dui");
        process.kill().expect("kill");
        process.wait().expect("the end of dui");
    }

    /// Runs another dui beside this one, for a moment.
    pub fn run_another(&self) {
        let root = self.directory.path();
        let listed = dui(root).arg("history").stdout(Stdio::null()).status();
        assert!(listed.expect("dui history").success());
    }

    /// Shows `screen` from now on.
    pub fn select(&self, screen: &str) {
        screen.clone_into(&mut self.screen.borrow_mut());
        self.cards();
    }

    /// Saves a file of the project, which the server does not hear of.
    pub fn save_file(&self, name: &str, text: &str) {
        self.save_bytes(name, text.as_bytes());
    }

    pub fn save_bytes(&self, name: &str, content: &[u8]) {
        let file = self.directory.path().join("project").join(name);
        fs::create_dir_all(file.parent().expect("folder")).expect("project");
        fs::write(file, content).expect("source");
    }

    /// A file of the project.
    pub fn file(&self, name: &str) -> String {
        let file = self.directory.path().join("project").join(name);
        fs::read_to_string(file).expect("source")
    }

    /// The map and the model that the sources have by now, as text.
    pub fn sources(&self) -> String {
        self.get(&format!("/api/source-model?run={}", self.run))
            .to_string()
    }

    /// The screens that the viewer keeps on its map by now, those that it takes away, and how
    /// they lead to each other.
    pub fn map(&self) -> (BTreeSet<String>, BTreeSet<String>, BTreeSet<String>) {
        let map = &self.live()["map"];
        let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
        let list = |name: &str| map[name].as_array().cloned().unwrap_or_default();
        let links = list("edges");
        let links = links
            .iter()
            .map(|link| format!("{} -> {}", text(&link["source"]), text(&link["target"])));
        (
            list("nodes").iter().map(|node| text(&node["id"])).collect(),
            list("gone").iter().map(text).collect(),
            links.collect(),
        )
    }

    /// Where the sources have `screen`.
    pub fn place(&self, screen: &str) -> String {
        let answer = self.live();
        let mut screens = answer["screens"].as_array().expect("screens").iter();
        let screen = screens.find(|card| card["screen"] == screen);
        let place = screen.and_then(|screen| screen["place"].as_str());
        place.expect("a place").to_owned()
    }

    /// The card that is shown.
    pub fn card(&self) -> Card {
        let shown = self.screen.borrow();
        self.cards().remove(&*shown).expect("the shown screen")
    }

    /// What the viewer hears, with the selected card shown.
    pub(super) fn live(&self) -> Value {
        self.live_at(400)
    }

    /// Asks for another try of the shown card.
    pub(super) fn try_again(&self) -> Value {
        self.get(&(self.address_at(400) + "&tries=1"))
    }

    pub(super) fn live_at(&self, width: u32) -> Value {
        self.get(&self.address_at(width))
    }

    fn address_at(&self, width: u32) -> String {
        let run = &self.run;
        let screen = self.screen.borrow();
        let name = self.name;
        format!("/api/live?run={run}&screen={screen}&width={width}&height=300&viewer={name}")
    }

    /// All cards, with the selected one shown.
    pub fn cards(&self) -> BTreeMap<String, Card> {
        self.cards_at(400)
    }

    /// The same in a window of this `width`.
    pub fn cards_at(&self, width: u32) -> BTreeMap<String, Card> {
        let answer = self.live_at(width);
        let screens = answer["screens"].as_array().expect("screens");
        let name = |screen: &Value| screen["screen"].as_str().unwrap_or_default().to_owned();
        let cards = screens.iter().map(|screen| (name(screen), card(screen)));
        cards.collect()
    }

    /// The cards, as soon as each of them is what `wanted` describes.
    pub fn until_all(&self, what: &str, wanted: impl Fn(&Card) -> bool) -> BTreeMap<String, Card> {
        let started = Instant::now();
        loop {
            let cards = self.cards();
            if cards.values().all(&wanted) {
                return cards;
            }
            assert!(started.elapsed() < PATIENCE, "{what}: {cards:?}");
            thread::sleep(Duration::from_millis(50));
        }
    }

    /// The card, as soon as it is what `wanted` describes.
    pub fn until(&self, what: &str, mut wanted: impl FnMut(&Card) -> bool) -> Card {
        let started = Instant::now();
        loop {
            let card = self.card();
            if wanted(&card) {
                return card;
            }
            assert!(started.elapsed() < PATIENCE, "{what}: {card:?}");
            thread::sleep(Duration::from_millis(50));
        }
    }

    /// The card, as soon as dui is through with the opening of a page that imports what `server`
    /// names. A connection to the server is not enough for that: dui then asks once more for all
    /// that the page loaded, and takes a file that changed by then as saved before the page
    /// listened. A page says that it listens before it draws the first of two updates, and dui
    /// takes in the second one only after it.
    pub fn until_it_listens(&self, server: &Server, updates: [&str; 2]) -> Card {
        let mut card = self.until("the page opens", is_current);
        for (number, update) in updates.iter().enumerate() {
            server.update(&format!("/listens.js?{number}"), update);
            card = next(self, "the page listens", &card);
        }
        card
    }

    /// The model of the picture as text.
    pub fn picture(&self, card: &Card) -> String {
        let number = card.picture.expect("a picture");
        self.get(&format!("/api/live/model?number={number}"))
            .to_string()
    }
}

fn dui(root: &Path) -> Command {
    dui_from(root, Path::new(env!("CARGO_BIN_EXE_dui")))
}

fn dui_from(root: &Path, executable: &Path) -> Command {
    let temporary = root.join("temporary");
    fs::create_dir_all(&temporary).expect("temporary folder");
    let mut command = Command::new(executable);
    command
        .env("HOME", root.join("home"))
        .env("TMPDIR", temporary)
        // The page of a server has the zone of the computer.
        .env("TZ", "UTC")
        .stderr(Stdio::null());
    command
}

pub(super) fn card(screen: &Value) -> Card {
    let text = |name: &str| screen[name].as_str().unwrap_or_default().to_owned();
    Card {
        condition: text("condition"),
        reason: text("reason"),
        picture: screen["picture"]["number"].as_u64(),
        partial: screen["picture"]["times"]["partial"] == true,
    }
}

/// The next picture after `last`.
pub fn next(viewer: &Viewer, what: &str, last: &Card) -> Card {
    viewer.until(what, |card| {
        is_current(card) && card.picture != last.picture
    })
}

pub fn is_current(card: &Card) -> bool {
    card.condition == "current"
}

mod built;
mod next_dev;

#[test]
fn a_validation_between_script_loads_only_increments_the_total() {
    let server = Server::default();
    let path = "/last-update.js";
    server.give(path, Some("export default 2".into()));
    let origin = server.start();
    let address = origin
        .trim_start_matches("http://")
        .parse::<SocketAddr>()
        .expect("address");
    let load = || {
        let mut socket = TcpStream::connect(address).expect("worker connection");
        write!(socket, "GET {path} HTTP/1.1\r\nHost: {address}\r\nsec-fetch-dest: script\r\nConnection: keep-alive\r\n\r\n").expect("script request");
        let mut reply = String::new();
        socket.read_to_string(&mut reply).expect("script response");
        assert!(reply.ends_with("export default 2"));
    };
    load();
    assert_eq!(server.worker_requests(path), 1);
    let answer = dui_loopback::get(dui_loopback::Server::own(address.port()), path, "script")
        .expect("viewer recheck");
    assert_eq!(answer.body, b"export default 2");
    assert_eq!(server.questions(path), 2);
    assert_eq!(server.worker_requests(path), 1);
    load();
    assert_eq!(server.worker_requests(path), 2);
    assert_eq!(server.questions(path), 3);
    server.stop();
}
