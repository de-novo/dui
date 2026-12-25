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
/// The third line of the script is line 5, column 3 of `main.ts`.
const MAP: &str = r#"{"version":3,"sources":["main.ts"],"names":[],"mappings":";;AAIE"}"#;
/// The script of the page and one that it imports.
const PARTS: [&str; 2] = ["/main.js", "/part.js"];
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
    asked: Arc<Mutex<BTreeMap<String, usize>>>,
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
        *self
            .asked
            .lock()
            .expect("asked")
            .entry(path.clone())
            .or_default() += 1;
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
        let kind = if path == "/" { "html" } else { "javascript" };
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

    /// How often `path` was asked for.
    fn asked(&self, path: &str) -> usize {
        let asked = self.asked.lock().expect("asked");
        asked.get(path).copied().unwrap_or_default()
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
        let directory = tempfile::tempdir().expect("directory");
        let root = directory.path();
        let project = root.join("project");
        fs::create_dir_all(&project).expect("project");
        fs::write(project.join("index.html"), PAGE).expect("page");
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

        let page = ("/".to_owned(), Some(PAGE.to_owned()));
        server.files.lock().expect("files").extend([page]);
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

    fn card(&self) -> Card {
        let run = &self.run;
        let query = format!("/api/live?run={run}&screen=route:/&width=400&height=300");
        let screen = &self.get(&query)["screens"][0];
        let text = |name: &str| screen[name].as_str().unwrap_or_default().to_owned();
        Card {
            condition: text("condition"),
            reason: text("reason"),
            picture: screen["picture"]["number"].as_u64(),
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

    server.give("/part.js", Some(String::new()));
    let fault = "import '/part.js'; throw new Error('no notes')";
    server.save(Some(script(fault, "")));
    let broken = viewer.until("the error shows", |card| card.condition == "failed");
    assert!(broken.reason.contains("no notes"), "{broken:?}");
    assert!(broken.reason.contains("main.ts:5"), "{broken:?}");
    assert_eq!(broken.picture, good.picture, "the last good picture stays");
    // Nothing changes while the error lasts, and the open page hears of the repair by itself.
    thread::sleep(Duration::from_secs(1));
    let openings = server.openings();
    let before = PARTS.map(|path| server.asked(path));
    thread::sleep(Duration::from_millis(2500));
    assert_eq!(viewer.card(), broken);
    assert_eq!(server.openings(), openings, "the same would fail again");
    assert_eq!(PARTS.map(|path| server.asked(path)), before);

    // The next save does not compile: the old error is over.
    server.save(None);
    let refused = viewer.until("the refusal shows", |card| {
        card.condition == "failed" && card.reason != broken.reason
    });
    assert!(refused.reason.contains("/main.js"), "{refused:?}");
    assert!(!refused.reason.contains("no notes"), "{refused:?}");
    assert_eq!(refused.picture, good.picture, "the last good picture stays");

    server.save(Some(script("", "")));
    let repaired = viewer.until("the repair shows", is_current);
    assert!(viewer.picture(&repaired).contains("three notes"));
}

#[test]
fn a_page_that_broke_before_it_listens_is_repaired_by_what_its_scripts_are() {
    let server = Server::default();
    let viewer = Viewer::open(&server);
    let good = viewer.until("the page opens", is_current);

    server.give("/part.js", Some(String::new()));
    server.save(Some(
        "import '/part.js';\n\nthrow new Error('no notes')".to_owned(),
    ));
    let broken = viewer.until("the error shows", |card| card.condition == "failed");
    assert!(broken.reason.contains("no notes"), "{broken:?}");
    assert_eq!(broken.picture, good.picture, "the last good picture stays");
    // Only the script that broke is asked for often.
    let before = PARTS.map(|path| server.asked(path));
    thread::sleep(Duration::from_millis(3000));
    let after = PARTS.map(|path| server.asked(path));
    assert_eq!(viewer.card(), broken);
    assert!(after[0] - before[0] >= 4, "{before:?} {after:?}");
    assert!(after[1] - before[1] <= 2, "{before:?} {after:?}");

    server.save(Some(script("", "")));
    let repaired = viewer.until("the repair shows", is_current);
    assert!(viewer.picture(&repaired).contains("three notes"));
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

/// How many pages were opened once no more of them follow for a while.
fn openings_at_rest(server: &Server) -> usize {
    let started = Instant::now();
    let (mut openings, mut since) = (server.openings(), Instant::now());
    while since.elapsed() < Duration::from_secs(3) {
        assert!(started.elapsed() < PATIENCE, "pages are opened on and on");
        thread::sleep(Duration::from_millis(50));
        if server.openings() != openings {
            (openings, since) = (server.openings(), Instant::now());
        }
    }
    openings
}

#[test]
fn a_page_that_logs_the_same_error_at_every_opening_is_opened_again_for_it_once() {
    let server = Server::default();
    let viewer = Viewer::open(&server);
    let first = viewer.until("the page opens", is_current);
    let notes = |count: u32| {
        let drawing = part(&format!("<p>{count} notes</p>"));
        format!("{drawing}\nconsole.error(new Error('no answer'));")
    };
    server.give("/part.js", Some(notes(1)));
    server.save(Some(script("", "import('/part.js')")));
    let mut last = next(&viewer, "the page with its part shows", &first);
    let mut openings = vec![openings_at_rest(&server)];
    for count in 2..=4 {
        server.give("/part.js", Some(notes(count)));
        server.update(&format!("/part.js?t={count}"), &notes(count));
        last = next(&viewer, "the save shows", &last);
        assert!(viewer.picture(&last).contains(&format!("{count} notes")));
        openings.push(openings_at_rest(&server));
        last = viewer.until("the page is at rest", is_current);
    }
    assert!(openings[1] > openings[0], "{openings:?}");
    assert_eq!(openings[1..], [openings[1]; 3], "{openings:?}");
}
