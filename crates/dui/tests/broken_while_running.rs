//! What the card of a followed page says when a save breaks the page while it runs, and that the
//! repair brings the page back. A small server stands for the developer's.

use serde_json::Value;
use std::{
    collections::BTreeMap,
    fs,
    io::{BufRead as _, BufReader, Read as _, Write as _},
    net::{TcpListener, TcpStream},
    path::Path,
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

const PAGE: &str = r#"<!doctype html><html><head><title>Notes</title></head>
<body><main></main><script type="module" src="/main.js"></script></body></html>"#;
/// The same page with a link to a second one, which runs the same script.
const FIRST: &str = r#"<!doctype html><html><head><title>Notes</title></head>
<body><main></main><a href="about.html">About</a><script type="module" src="/main.js"></script></body></html>"#;
/// The third line of the script is line 5, column 3 of `main.ts`.
const MAP: &str = r#"{"version":3,"sources":["main.ts"],"names":[],"mappings":";;AAIE"}"#;
/// How long a slow machine may take for one step.
const PATIENCE: Duration = Duration::from_secs(60);

/// The script of the page as the server gives it: `before` runs on its third line, before
/// anything is drawn, and `after` at its end.
fn script(before: &str, after: &str) -> String {
    let map: String = MAP.bytes().map(|byte| format!("%{byte:02x}")).collect();
    format!(
        "new EventSource('/events').onmessage = ({{ data }}) =>
  data === 'saved' ? location.reload() : import(data);
{before};
const note = document.createElement('p');
note.textContent = 'three notes';
document.querySelector('main').append(note);
{after};
//# sourceMappingURL=data:application/json,{map}"
    )
}

/// The developer's server. It refuses a file without a text.
#[derive(Clone, Default)]
struct Server {
    files: Arc<Mutex<BTreeMap<String, Option<String>>>>,
    streams: Arc<Mutex<Vec<TcpStream>>>,
}

impl Server {
    fn start(&self) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").expect("server");
        let address = listener.local_addr().expect("address");
        let server = self.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let server = server.clone();
                thread::spawn(move || server.answer(stream));
            }
        });
        format!("http://{address}")
    }

    fn answer(&self, mut stream: TcpStream) {
        let mut lines = BufReader::new(stream.try_clone().expect("stream")).lines();
        let Some(Ok(request)) = lines.next() else {
            return;
        };
        while lines
            .next()
            .is_some_and(|line| line.is_ok_and(|line| !line.is_empty()))
        {}
        let path = request.split(' ').nth(1).unwrap_or("/").to_owned();
        if path == "/events" {
            let head = "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\n\r\n: open\n\n";
            stream.write_all(head.as_bytes()).unwrap_or_default();
            self.streams.lock().expect("streams").push(stream);
            return;
        }
        let file = self.files.lock().expect("files").get(&path).cloned();
        let (status, text) = match file {
            Some(Some(text)) => ("200 OK", text),
            Some(None) => ("500 Broken", "it does not compile".to_owned()),
            None => ("404 Not Found", String::new()),
        };
        let is_page = path == "/" || path.ends_with(".html");
        let kind = if is_page { "html" } else { "javascript" };
        let length = text.len();
        let answer = format!(
            "HTTP/1.1 {status}\r\ncontent-type: text/{kind}\r\ncontent-length: {length}\r\nconnection: close\r\n\r\n{text}"
        );
        stream.write_all(answer.as_bytes()).unwrap_or_default();
    }

    /// Gives `text` as the script from now on and has the open pages load themselves again.
    fn save(&self, text: Option<String>) {
        self.give("/main.js", text);
        self.tell("saved");
    }

    /// Gives `text` as another version of a part, which the open pages take in.
    fn update(&self, part: &str, text: &str) {
        self.give(part, Some(text.to_owned()));
        self.tell(part);
    }

    fn give(&self, path: &str, text: Option<String>) {
        let mut files = self.files.lock().expect("files");
        files.insert(path.to_owned(), text);
    }

    /// How many pages were opened: each of them listens once.
    fn openings(&self) -> usize {
        self.streams.lock().expect("streams").len()
    }

    fn tell(&self, word: &str) {
        for stream in self.streams.lock().expect("streams").iter_mut() {
            let message = format!("data: {word}\n\n");
            stream.write_all(message.as_bytes()).unwrap_or_default();
        }
    }
}

/// `dui serve --server` over a run of the page.
struct Viewer {
    process: Child,
    address: String,
    run: String,
    _directory: tempfile::TempDir,
}

impl Drop for Viewer {
    fn drop(&mut self) {
        self.process.kill().unwrap_or_default();
        self.process.wait().map(|_| ()).unwrap_or_default();
    }
}

/// What the card shows: its condition, the reason and the number of its picture.
#[derive(Clone, Debug, PartialEq)]
struct Card {
    condition: String,
    reason: String,
    picture: Option<u64>,
}

impl Viewer {
    fn open(server: &Server) -> Self {
        Self::over(server, &[("index.html", PAGE)])
    }

    /// Follows a server with these `pages`, of which the first one is shown.
    fn over(server: &Server, pages: &[(&str, &str)]) -> Self {
        let directory = tempfile::tempdir().expect("directory");
        let root = directory.path();
        let project = root.join("project");
        fs::create_dir_all(&project).expect("project");
        for (name, text) in pages {
            fs::write(project.join(name), text).expect("page");
            server.give(&format!("/{name}"), Some((*text).to_owned()));
        }
        fs::write(project.join("main.js"), script("", "")).expect("script");
        fs::write(project.join("main.ts"), "").expect("source");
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

        server.give("/", Some(pages[0].1.to_owned()));
        server.save(Some(script("", "")));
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
            process,
            address,
            run: String::new(),
            _directory: directory,
        };
        let runs = viewer.get("/archive/runs.json");
        viewer.run = runs[0]["key"].as_str().expect("key").to_owned();
        viewer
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

    /// The card that is shown.
    fn card(&self) -> Card {
        self.cards().remove("route:/").expect("the first screen")
    }

    /// All cards, while the first one is shown.
    fn cards(&self) -> BTreeMap<String, Card> {
        let run = &self.run;
        let query = format!("/api/live?run={run}&screen=route:/&width=400&height=300");
        let answer = self.get(&query);
        let screens = answer["screens"].as_array().expect("screens");
        let name = |screen: &Value| screen["screen"].as_str().unwrap_or_default().to_owned();
        let cards = screens.iter().map(|screen| (name(screen), card(screen)));
        cards.collect()
    }

    /// The cards, as soon as each of them is what `wanted` describes.
    fn until_all(&self, what: &str, wanted: impl Fn(&Card) -> bool) -> BTreeMap<String, Card> {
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
    fn until(&self, what: &str, wanted: impl Fn(&Card) -> bool) -> Card {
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
    fn picture(&self, card: &Card) -> String {
        let number = card.picture.expect("a picture");
        self.get(&format!("/api/live/model?number={number}"))
            .to_string()
    }
}

fn dui(root: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dui"));
    command.env("HOME", root.join("home")).stderr(Stdio::null());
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
fn next(viewer: &Viewer, what: &str, last: &Card) -> Card {
    viewer.until(what, |card| {
        is_current(card) && card.picture != last.picture
    })
}

fn is_current(card: &Card) -> bool {
    card.condition == "current"
}

#[test]
fn an_error_before_anything_is_drawn_stands_over_the_last_picture_until_the_repair() {
    let server = Server::default();
    let viewer = Viewer::open(&server);
    let good = viewer.until("the page opens", is_current);
    assert!(viewer.picture(&good).contains("three notes"));

    server.save(Some(script("throw new Error('no notes')", "")));
    let broken = viewer.until("the error shows", |card| card.condition == "failed");
    assert!(broken.reason.contains("no notes"), "{broken:?}");
    assert!(broken.reason.contains("main.ts:5"), "{broken:?}");
    assert_eq!(broken.picture, good.picture, "the last good picture stays");
    // Nothing changes while the error lasts, although the page can be tried again.
    thread::sleep(Duration::from_millis(1500));
    assert_eq!(viewer.card(), broken);

    // The next save does not compile: the old error is over.
    server.save(None);
    let refused = viewer.until("the refusal shows", |card| {
        card.condition == "failed" && card.reason != broken.reason
    });
    assert!(refused.reason.contains("/main.js"), "{refused:?}");

    server.save(Some(script("", "")));
    let repaired = viewer.until("the repair shows", is_current);
    assert!(viewer.picture(&repaired).contains("three notes"));
}

#[test]
fn a_shared_script_that_breaks_opens_each_screen_once_and_the_next_fault_has_its_own_words() {
    let server = Server::default();
    let viewer = Viewer::over(&server, &[("index.html", FIRST), ("about.html", PAGE)]);
    let good = viewer.until_all("the pages open", is_current);
    assert_eq!(good.len(), 2);

    server.save(Some(script("throw new Error('no notes')", "")));
    let broken = viewer.until_all("the error shows", |card| card.reason.contains("no notes"));
    for (name, card) in &broken {
        assert!(card.reason.contains("main.ts:5"), "{name}: {card:?}");
        assert_eq!(card.picture, good[name].picture, "the last good picture");
    }
    thread::sleep(Duration::from_millis(500));
    let openings = server.openings();
    thread::sleep(Duration::from_millis(3000));
    assert_eq!(server.openings(), openings, "nothing opens them again");
    assert_eq!(viewer.cards(), broken);

    server.save(None);
    let refused = viewer.until_all("the refusal shows", |card| card.reason.contains("/main.js"));
    for (name, card) in &refused {
        assert!(!card.reason.contains("no notes"), "{name}: {card:?}");
        assert_eq!(card.picture, good[name].picture, "the last good picture");
    }

    server.save(Some(script("", "")));
    viewer.until_all("the repair shows", is_current);
}

#[test]
fn a_late_error_leaves_the_page_and_is_listed_until_the_repair() {
    let server = Server::default();
    let viewer = Viewer::open(&server);
    let mut last = viewer.until("the page opens", is_current);
    for fault in [
        "Promise.reject(new Error('too late'))",
        "setTimeout(() => { throw new Error('too late') }, 20)",
    ] {
        server.save(Some(script("", fault)));
        let broken = next(&viewer, "the page with the error shows", &last);
        let picture = viewer.picture(&broken);
        assert!(picture.contains("three notes"), "{fault}");
        assert!(picture.contains("The first: Error: too late"), "{fault}");
        server.save(Some(script("", "")));
        last = next(&viewer, "the repair shows", &broken);
        let picture = viewer.picture(&last);
        assert!(picture.contains("three notes"), "{fault}");
        assert!(!picture.contains("too late"), "{fault}");
    }
}

/// A part that draws `drawing` in place of the page and asks how high the first element is then.
fn part(drawing: &str) -> String {
    format!(
        "const main = document.querySelector('main');
main.innerHTML = '{drawing}';
main.title = main.firstElementChild.getBoundingClientRect().height;"
    )
}

#[test]
fn a_page_that_draws_an_error_itself_stays_open_for_the_repair() {
    let server = Server::default();
    let viewer = Viewer::open(&server);
    let good = part("<p style=\"height:40px\">three notes</p>");
    server.give("/part.js", Some(good.clone()));
    let first = viewer.until("the page opens", is_current);
    server.save(Some(script("", "import('/part.js')")));
    let drawn = next(&viewer, "the page with its part shows", &first);
    assert!(viewer.picture(&drawn).contains("three notes"));

    let caught = "console.error(new Error('no notes'));";
    let sorry = part("<h1 style=\"height:90px\">sorry</h1>");
    server.update("/part.js?t=1", &format!("{sorry}\n{caught}"));
    let broken = next(&viewer, "the page with its own error shows", &drawn);
    let picture = viewer.picture(&broken);
    assert!(picture.contains("sorry"));
    assert!(picture.contains("The first: Error: no notes"));

    let openings = server.openings();
    server.update("/part.js?t=2", &good);
    let repaired = next(&viewer, "the repair shows", &broken);
    let picture = viewer.picture(&repaired);
    assert!(picture.contains("three notes"));
    assert!(!picture.contains("no notes"));
    thread::sleep(Duration::from_millis(1500));
    assert_eq!(server.openings(), openings, "it is the same page");
    assert_eq!(viewer.card(), repaired);
}
