//! A small server that stands for the developer's, and the viewer over a run of its page.

use serde_json::Value;
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{BufRead as _, BufReader, Read as _, Write as _},
    net::{Shutdown, SocketAddr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    process::{Child, Command, ExitStatus, Stdio},
    rc::Rc,
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

const PAGE: &str = r#"<!doctype html><html><head><title>Notes</title></head>
<body><main></main><script type="module" src="/main.js"></script></body></html>"#;
/// How long a slow machine may take for one step.
pub const PATIENCE: Duration = Duration::from_secs(60);

/// The developer's server. It refuses a file without a text.
#[derive(Default)]
pub struct Server {
    listeners: Mutex<Vec<(SocketAddr, thread::JoinHandle<()>)>>,
    shared: Arc<Shared>,
}

/// Only the test owns the listeners. The workers share the answers and the open connections.
#[derive(Default)]
pub struct Shared {
    files: Mutex<BTreeMap<String, Option<String>>>,
    /// What only the first question for a path gets.
    firsts: Mutex<BTreeMap<String, String>>,
    connections: Mutex<Connections>,
    /// Whether it tells all open pages of a file that it refuses, each time it is asked for.
    pub is_loud: AtomicBool,
    /// How often each path was asked for.
    pub asked: Mutex<BTreeMap<String, usize>>,
    held: (Mutex<BTreeSet<String>>, Condvar),
}

#[derive(Default)]
struct Connections {
    closing: bool,
    openings: usize,
    clients: Vec<Arc<TcpStream>>,
    streams: Vec<Arc<TcpStream>>,
}

impl std::ops::Deref for Server {
    type Target = Shared;

    fn deref(&self) -> &Shared {
        &self.shared
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        {
            let mut connections = self.connections.lock().expect("connections");
            connections.closing = true;
            for client in &connections.clients {
                let _ = client.shutdown(Shutdown::Both);
            }
        }
        self.held.0.lock().expect("held files").clear();
        self.held.1.notify_all();
        for (address, worker) in self.listeners.get_mut().expect("listeners").drain(..) {
            // Wake accept even when no page asks again.
            let _ = TcpStream::connect(address);
            worker.join().expect("server");
        }
    }
}

impl Server {
    pub fn start(&self) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").expect("server");
        let address = listener.local_addr().expect("address");
        let server = Arc::clone(&self.shared);
        let worker = thread::spawn(move || {
            thread::scope(|scope| {
                for stream in listener.incoming() {
                    let stream = Arc::new(stream.expect("connection"));
                    let mut connections = server.connections.lock().expect("connections");
                    if connections.closing {
                        break;
                    }
                    connections.clients.push(Arc::clone(&stream));
                    drop(connections);
                    let server = &server;
                    scope.spawn(move || {
                        server.answer(&stream);
                        let mut connections = server.connections.lock().expect("connections");
                        let other = |client: &Arc<TcpStream>| !Arc::ptr_eq(client, &stream);
                        connections.clients.retain(other);
                        connections.streams.retain(other);
                    });
                }
            });
        });
        self.listeners
            .lock()
            .expect("listeners")
            .push((address, worker));
        format!("http://{address}")
    }
}

impl Shared {
    fn answer(&self, client: &Arc<TcpStream>) {
        let mut stream = &**client;
        let mut lines = BufReader::new(stream).lines();
        let Some(Ok(request)) = lines.next() else {
            return;
        };
        while lines
            .next()
            .is_some_and(|line| line.is_ok_and(|line| !line.is_empty()))
        {}
        let path = request.split(' ').nth(1).unwrap_or("/").to_owned();
        let mut asked = self.asked.lock().expect("asked");
        *asked.entry(path.clone()).or_default() += 1;
        drop(asked);
        self.wait_for_release(&path);
        if path == "/events" {
            let head = "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\n\r\n: open\n\n";
            // Who reads that the stream is open is told of every save from then on.
            let mut connections = self.connections.lock().expect("connections");
            stream.write_all(head.as_bytes()).unwrap_or_default();
            connections.openings += 1;
            connections.streams.push(Arc::clone(client));
            drop(connections);
            // Keep the count, but release the socket as soon as this page closes.
            let _ = stream.read(&mut [0]);
            return;
        }
        let first = self.firsts.lock().expect("firsts").remove(&path);
        let file = self.files.lock().expect("files").get(&path).cloned();
        let file = first.map(Some).or(file);
        let (status, text) = match file {
            Some(Some(text)) => ("200 OK", text),
            Some(None) => {
                if self.is_loud.load(Ordering::SeqCst) {
                    self.tell(&path);
                }
                ("500 Broken", "it does not compile".to_owned())
            }
            None => ("404 Not Found", String::new()),
        };
        let is_page = text.starts_with("<!doctype html>");
        let kind = if is_page { "html" } else { "javascript" };
        let length = text.len();
        let answer = format!(
            "HTTP/1.1 {status}\r\ncontent-type: text/{kind}\r\ncontent-length: {length}\r\nconnection: close\r\n\r\n{text}"
        );
        stream.write_all(answer.as_bytes()).unwrap_or_default();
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

    pub fn give(&self, path: &str, text: Option<String>) {
        let mut files = self.files.lock().expect("files");
        files.insert(path.to_owned(), text);
    }

    /// Gives `text` to whoever asks first for `path`, and `later` to all others.
    pub fn give_once(&self, path: &str, text: String, later: &str) {
        self.give(path, Some(later.to_owned()));
        let mut firsts = self.firsts.lock().expect("firsts");
        firsts.insert(path.to_owned(), text);
    }

    /// Lets everyone who asks for one of `paths` wait for the answer.
    pub fn hold(&self, paths: &[&str]) {
        let held = paths.iter().map(|path| (*path).to_owned());
        self.held.0.lock().expect("held files").extend(held);
    }

    pub fn release(&self, path: &str) {
        self.held.0.lock().expect("held files").remove(path);
        self.held.1.notify_all();
    }

    fn wait_for_release(&self, path: &str) {
        let held = self.held.0.lock().expect("held files");
        let waited = self.held.1.wait_while(held, |held| held.contains(path));
        drop(waited.expect("held files"));
    }

    /// How often `path` was asked for.
    pub fn questions(&self, path: &str) -> usize {
        let asked = self.asked.lock().expect("asked");
        asked.get(path).copied().unwrap_or_default()
    }

    /// Waits for a pause in openings. A pause alone does not say which page listens.
    pub fn wait_for_the_open_page(&self) {
        let started = Instant::now();
        let mut before = 0;
        while before == 0 || before != self.openings() {
            assert!(started.elapsed() < PATIENCE, "no page stays open");
            before = self.openings();
            thread::sleep(Duration::from_secs(1));
        }
    }

    /// How many pages were opened: each of them listens once.
    pub fn openings(&self) -> usize {
        self.connections.lock().expect("connections").openings
    }

    /// Sends `word` to all open pages.
    pub fn tell(&self, word: &str) {
        let message = format!("data: {word}\n\n");
        for stream in &self.connections.lock().expect("connections").streams {
            let _ = (&**stream).write_all(message.as_bytes());
        }
    }
}

#[test]
fn dropping_the_server_closes_its_listeners_and_event_streams() {
    for _ in 0..16 {
        let server = Server::default();
        let shared = Arc::downgrade(&server.shared);
        let connect = || {
            let origin = server.start();
            TcpStream::connect(origin.trim_start_matches("http://")).expect("connect")
        };
        let mut events = connect();
        events
            .write_all(b"GET /events HTTP/1.1\r\n\r\n")
            .expect("request");
        let mut lines = BufReader::new(events).lines();
        assert!(
            lines
                .by_ref()
                .map_while(Result::ok)
                .any(|line| line == ": open")
        );
        assert_eq!(server.openings(), 1);
        server.hold(&["/waiting"]);
        let mut held = connect();
        held.write_all(b"GET /waiting HTTP/1.1\r\n\r\n")
            .expect("request");
        super::routes::wait_until("the request waits", || server.questions("/waiting") == 1);
        drop(server);
        assert!(shared.upgrade().is_none(), "a worker kept the server alive");
        assert_eq!(
            lines.next().transpose().expect("end of event"),
            Some(String::new())
        );
        assert!(lines.next().is_none(), "the stream stays open");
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

/// What the card shows: its condition, the reason and the number of its picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub condition: String,
    pub reason: String,
    pub picture: Option<u64>,
}

impl Viewer {
    /// Opens the page whose script is `script`.
    pub fn open(server: &Server, script: &str) -> Self {
        server.give("/", Some(PAGE.to_owned()));
        server.save(Some(script.to_owned()));
        Self::over(
            server,
            &[("index.html", PAGE), ("main.js", script), ("main.ts", "")],
        )
    }

    /// Follows `server` over a run of a project with these `files`.
    pub fn over(server: &Server, files: &[(&str, &str)]) -> Self {
        let directory = tempfile::tempdir().expect("directory");
        let root = directory.path();
        let project = root.join("project");
        for (name, text) in files {
            let file = project.join(name);
            fs::create_dir_all(file.parent().expect("folder")).expect("project");
            fs::write(file, text).expect("source");
        }
        // Saved files are seen in a repository only.
        let repository = Command::new("git")
            .arg("-C")
            .arg(&project)
            .args(["init", "--quiet"])
            .status();
        assert!(repository.expect("git").success());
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
        let run = mapped["output"].as_str().expect("run").to_owned();

        let mut process = dui(root)
            .env("DUI_GPUI_WEB_DIR", &web)
            .args(["serve", &run, "--port", "0", "--server", &server.start()])
            .stdout(Stdio::piped())
            .spawn()
            .expect("dui serve");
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
        let mut stream = TcpStream::connect(&self.address).expect("viewer");
        let host = &self.address;
        let request = format!("GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n");
        stream.write_all(request.as_bytes()).expect("request");
        let mut answer = String::new();
        stream.read_to_string(&mut answer).expect("answer");
        let (_, body) = answer.split_once("\r\n\r\n").expect("body");
        serde_json::from_str(body).unwrap_or_else(|error| panic!("{path}: {error}: {answer}"))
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

    /// The screen whose page stays open, whichever viewer asks.
    pub fn shown(&self) -> Value {
        self.live()["shown"].clone()
    }

    /// Saves a file of the project, which the server does not hear of.
    pub fn save_file(&self, name: &str, text: &str) {
        let file = self.directory.path().join("project").join(name);
        fs::write(file, text).expect("source");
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
    fn live(&self) -> Value {
        let run = &self.run;
        let screen = self.screen.borrow();
        let name = self.name;
        let query =
            format!("/api/live?run={run}&screen={screen}&width=400&height=300&viewer={name}");
        self.get(&query)
    }

    /// All cards, with the selected one shown.
    pub fn cards(&self) -> BTreeMap<String, Card> {
        let answer = self.live();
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
    pub fn until(&self, what: &str, wanted: impl Fn(&Card) -> bool) -> Card {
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

    /// The model of the picture as text.
    pub fn picture(&self, card: &Card) -> String {
        let number = card.picture.expect("a picture");
        self.get(&format!("/api/live/model?number={number}"))
            .to_string()
    }
}

fn dui(root: &Path) -> Command {
    let temporary = root.join("temporary");
    fs::create_dir_all(&temporary).expect("temporary folder");
    let mut command = Command::new(env!("CARGO_BIN_EXE_dui"));
    command
        .env("HOME", root.join("home"))
        .env("TMPDIR", temporary)
        .stderr(Stdio::null());
    command
}

fn card(screen: &Value) -> Card {
    let text = |name: &str| screen[name].as_str().unwrap_or_default().to_owned();
    Card {
        condition: text("condition"),
        reason: text("reason"),
        picture: screen["picture"]["number"].as_u64(),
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
