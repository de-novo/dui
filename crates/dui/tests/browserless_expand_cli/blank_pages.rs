//! Pages of a build that draw nothing after their scripts ran, as the card of the viewer and as
//! the model that `dui expand` gives.

use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead as _, BufReader, Read as _, Write as _},
    net::TcpStream,
    path::{Path, PathBuf},
    process::{Child, Command, Output, Stdio},
    thread,
    time::{Duration, Instant},
};

const SIZES: [(u32, u32); 2] = [(390, 844), (1440, 920)];

/// The name of a page, its style sheet, its body and its script. Without a script there is no tag.
pub(super) type Source = (&'static str, &'static str, &'static str, &'static str);

const HEADING: &str = "<main class=gone><h1>Orders</h1></main>";
const TITLE: &str = "document.title = 'Ready';";

const BLANK: [Source; 6] = [
    ("no-display", ".gone { display: none }", HEADING, TITLE),
    ("invisible", ".gone { visibility: hidden }", HEADING, TITLE),
    ("see-through", ".gone { opacity: 0 }", HEADING, TITLE),
    (
        "emptied",
        "",
        "<main><h1>Orders</h1><p>Loading</p></main>",
        "document.querySelector('main').textContent = '';",
    ),
    // Its own script tag goes too, so no element of the body has a place in the source.
    (
        "emptied-body",
        "",
        "<main><h1>Orders</h1><p>Loading</p></main>",
        "document.body.textContent = '';",
    ),
    (
        "unfilled-root",
        "",
        "<div id=root></div>",
        "document.querySelector('#root').dataset.started = 'yes';",
    ),
];

/// Each has one thing to see.
const DRAWN: [Source; 8] = [
    ("text", "", "<p>Orders</p>", TITLE),
    (
        "background",
        "div { background: teal; height: 9px }",
        "<div></div>",
        TITLE,
    ),
    (
        "border",
        "div { border: 1px solid; height: 9px }",
        "<div></div>",
        TITLE,
    ),
    (
        "shadow",
        "div { box-shadow: 0 0 9px red; height: 9px }",
        "<div></div>",
        TITLE,
    ),
    (
        "picture",
        "",
        "<img width=9 height=9 src='data:image/gif;base64,R0lGODlhAQABAIAAAP8AAAAAACH5BAAAAAAALAAAAAABAAEAAAICRAEAOw=='>",
        TITLE,
    ),
    (
        "canvas",
        "",
        "<canvas width=20 height=20></canvas>",
        "document.querySelector('canvas').getContext('2d').fillRect(0, 0, 20, 20);",
    ),
    (
        "written",
        "",
        "<div id=root></div>",
        "document.querySelector('#root').textContent = 'Three open orders';",
    ),
    // The body ships only a text beside the script.
    (
        "text-and-script",
        "",
        "Loading",
        "document.body.innerHTML = '<p>Three open orders</p>';",
    ),
];

/// A body without any element. Nothing runs, and the static preview has only the text.
const ONLY_TEXT: Source = ("only-text", "", "hello", "");

/// A mapped project of static pages.
pub(super) struct Site {
    pub(super) directory: tempfile::TempDir,
    /// What `dui map` said.
    map: Value,
    pub(super) archive: PathBuf,
}

impl Site {
    pub(super) fn of(pages: &[Source]) -> Self {
        let mut files = Vec::new();
        for (name, style, body, script) in pages {
            let tag = if script.is_empty() {
                String::new()
            } else {
                files.push((format!("{name}.js"), (*script).to_owned()));
                format!("<script src={name}.js></script>")
            };
            let html = format!(
                "<!doctype html><html lang=en><head><meta charset=utf-8><title>Orders</title><style>{style}</style></head><body>{body}{tag}</body></html>"
            );
            files.push((format!("{name}.html"), html));
        }
        Self::of_files(&files)
    }

    fn of_files(files: &[(impl AsRef<Path>, impl AsRef<[u8]>)]) -> Self {
        let (mut site, map) = Self::map(files);
        site.map = serde_json::from_slice(&map.stdout).expect("map JSON");
        site.archive = site.map["output"].as_str().expect("archive").into();
        site
    }

    /// A folder with these files, and what `dui map` answered.
    fn map(files: &[(impl AsRef<Path>, impl AsRef<[u8]>)]) -> (Self, Output) {
        let directory = tempfile::tempdir().expect("site");
        let project = directory.path().join("project");
        fs::create_dir(&project).expect("project");
        for (name, text) in files {
            fs::write(project.join(name), text).expect("file");
        }
        let site = Self {
            directory,
            map: Value::Null,
            archive: PathBuf::new(),
        };
        let map = site.dui().args(["map", ".", "--html-dir", "."]).output();
        (site, map.expect("map"))
    }

    pub(super) fn dui(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_dui"));
        command
            .current_dir(self.directory.path().join("project"))
            .env("HOME", self.directory.path().join("home"))
            .env("DUI_OFFLINE", "1");
        command
    }

    /// What `dui expand --execute` says about the execution of the page.
    fn expanded(&self, page: &str, (width, height): (u32, u32)) -> Value {
        let output = self
            .dui()
            .arg("expand")
            .arg(self.archive.join("source-model.json"))
            .args(["--component", &component(page), "--execute"])
            .args(["--width", &width.to_string()])
            .args(["--height", &height.to_string()])
            .arg("--out")
            .arg(self.directory.path().join("expanded.json"))
            .output()
            .expect("expand");
        let response: Value = serde_json::from_slice(&output.stdout).expect("expand JSON");
        response["execution"].clone()
    }

    /// What an archive of all screens says about the execution of each page.
    fn archived(&self, (width, height): (u32, u32)) -> Vec<String> {
        let file = self.directory.path().join("archive.json");
        let output = self
            .dui()
            .args(["expand", "--all-screens"])
            .arg(self.archive.join("source-model.json"))
            .args(["--width", &width.to_string()])
            .args(["--height", &height.to_string()])
            .arg("--out")
            .arg(&file)
            .arg("--execute")
            .output()
            .expect("archive");
        assert!(output.status.success(), "{output:?}");
        let archive: Value =
            serde_json::from_slice(&fs::read(file).expect("archive")).expect("archive JSON");
        let diagnostics = archive["diagnostics"].as_array().expect("diagnostics");
        let of_execution = diagnostics.iter().filter(|diagnostic| {
            ["execution-failed", "browserless-execution"]
                .map(Value::from)
                .contains(&diagnostic["code"])
        });
        of_execution
            .map(|diagnostic| diagnostic["message"].as_str().expect("message").to_owned())
            .collect()
    }

    fn viewer(&self) -> Viewer {
        self.viewer_of(self.dui())
    }

    pub(super) fn viewer_of(&self, mut dui: Command) -> Viewer {
        let web = self.directory.path().join("web");
        fs::create_dir_all(&web).expect("viewer directory");
        fs::write(web.join("index.html"), "<!doctype html>").expect("viewer page");
        fs::write(web.join("app.wasm"), b"\0asm\x01\0\0\0").expect("viewer module");
        let mut server = dui
            .env("DUI_GPUI_WEB_DIR", web)
            .args(["open", "--viewer", "gpui", "--no-open"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("viewer");
        let mut line = String::new();
        BufReader::new(server.stdout.take().expect("output"))
            .read_line(&mut line)
            .expect("address");
        let address = line.trim().trim_start_matches("http://");
        let host = address.split('/').next().unwrap_or_default();
        Viewer {
            server,
            host: host.to_owned(),
        }
    }
}

fn component(page: &str) -> String {
    format!("{page}.html#document")
}

/// The viewer of all runs in the home directory of a site.
pub(super) struct Viewer {
    server: Child,
    host: String,
}

impl Viewer {
    /// What the card of the page gets, once it was executed.
    pub(super) fn card(&self, page: &str, (width, height): (u32, u32)) -> Value {
        let component = component(page).replace('#', "%23");
        let path = format!(
            "/api/source-model?execute=1&component={component}&width={width}&height={height}"
        );
        let started = Instant::now();
        loop {
            let card = self.get(&path);
            if card["execution"]["status"] != "pending" {
                return card;
            }
            assert!(started.elapsed() < Duration::from_secs(60), "{card}");
            thread::sleep(Duration::from_millis(50));
        }
    }

    fn get(&self, path: &str) -> Value {
        let mut stream = TcpStream::connect(&self.host).expect("viewer");
        let request = format!(
            "GET {path} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n\r\n",
            self.host
        );
        stream.write_all(request.as_bytes()).expect("request");
        let mut answer = String::new();
        stream.read_to_string(&mut answer).expect("answer");
        let (_, body) = answer.split_once("\r\n\r\n").expect("body");
        serde_json::from_str(body).unwrap_or_else(|error| panic!("{error}: {answer}"))
    }
}

impl Drop for Viewer {
    fn drop(&mut self) {
        drop(self.server.kill());
        drop(self.server.wait());
    }
}

#[test]
fn the_card_of_a_blank_page_gives_the_reason_and_expand_gives_the_model_that_says_so() {
    let site = Site::of(&BLANK);
    assert_eq!(site.map["expandedModelError"], json!(null));
    for (page, ..) in BLANK {
        for size in SIZES {
            // The second one comes from the cache.
            for _ in 0..2 {
                let execution = site.expanded(page, size);
                assert_eq!(execution["status"], "executed", "{page}: {execution}");
                assert_eq!(
                    execution["evidence"]["drawsNothing"], "it draws nothing",
                    "{page}"
                );
            }
        }
    }
    // The second viewer finds what the first one left on the disk.
    for _ in 0..2 {
        let viewer = site.viewer();
        for (page, ..) in BLANK {
            for size in SIZES {
                let card = viewer.card(page, size);
                let execution = &card["execution"];
                assert_eq!(
                    execution["status"], "execution-failed",
                    "{page}: {execution}"
                );
                assert_eq!(execution["result"], "static", "{page}");
                assert_eq!(
                    execution["reason"],
                    "execution-mount-unproven: nothing in the body can be seen; it draws nothing",
                    "{page}"
                );
            }
        }
    }
}

#[test]
fn an_archive_says_which_pages_draw_nothing() {
    let mut pages = BLANK.to_vec();
    pages.extend([DRAWN[0], ONLY_TEXT]);
    let site = Site::of(&pages);
    for size in SIZES {
        let messages = site.archived(size);
        assert_eq!(messages.len(), pages.len(), "{messages:?}");
        let ending = |end: &str| messages.iter().filter(|text| text.ends_with(end)).count();
        assert_eq!(ending("(draws-nothing)"), BLANK.len(), "{messages:?}");
        assert_eq!(ending(": executed"), 1, "{messages:?}");
        assert_eq!(ending("(input-missing)"), 1, "{messages:?}");
    }
}

#[test]
fn a_page_with_only_text_keeps_its_preview_and_the_reason_of_its_execution() {
    const REASON: &str =
        "execution-input-missing: the static document has neither body markup nor a script";
    let site = Site::of(&[ONLY_TEXT]);
    assert_eq!(site.map["expandedModelError"], json!(null));
    let viewer = site.viewer();
    let (page, _, text, _) = ONLY_TEXT;
    for size in SIZES {
        let execution = site.expanded(page, size);
        assert_eq!(execution["status"], "execution-failed", "{execution}");
        assert_eq!(execution["reason"], REASON);
        let file = site.directory.path().join("expanded.json");
        let model = fs::read_to_string(&file).expect("the preview");
        fs::remove_file(file).expect("the preview");
        let card = viewer.card(page, size);
        assert_eq!(card["execution"]["status"], "execution-failed", "{card}");
        assert_eq!(card["execution"]["result"], "static");
        assert_eq!(card["execution"]["reason"], REASON);
        for preview in [model, card["model"].to_string()] {
            assert!(preview.contains(text), "{preview}");
        }
    }
}

#[test]
fn a_page_with_one_thing_to_see_keeps_its_picture() {
    let site = Site::of(&DRAWN);
    let viewer = site.viewer();
    for (page, ..) in DRAWN {
        let card = viewer.card(page, SIZES[0]);
        let execution = &card["execution"];
        assert_eq!(execution["status"], "executed", "{page}: {execution}");
        assert_eq!(execution["evidence"]["drawsNothing"], json!(null), "{page}");
        let execution = site.expanded(page, SIZES[0]);
        assert_eq!(execution["status"], "executed", "{page}: {execution}");
        assert_eq!(execution["evidence"]["drawsNothing"], json!(null), "{page}");
    }
}

const SCRIPT_PAGE: &str =
    "<!doctype html>\n<meta charset=utf-8>\n<title>Orders</title>\n<script src=site.js></script>\n";
const WRITES: &str = "addEventListener('load', () => {
  document.body.innerHTML = '<main><h1>Orders</h1><p>Three open orders</p></main>';
});";

#[test]
fn a_page_that_only_a_script_in_its_head_writes_is_mapped_and_drawn() {
    let inline = SCRIPT_PAGE.replace(" src=site.js>", &format!(">{WRITES}"));
    let module = SCRIPT_PAGE.replace("<script ", "<script type=module ");
    let site = Site::of_files(&[
        ("external.html", SCRIPT_PAGE),
        ("inline.html", &inline),
        ("module.html", &module),
        ("site.js", WRITES),
    ]);
    assert_eq!(site.map["expandedModelError"], json!(null));
    let viewer = site.viewer();
    for page in ["external", "inline", "module"] {
        for size in SIZES {
            let execution = site.expanded(page, size);
            assert_eq!(execution["status"], "executed", "{page}: {execution}");
            let card = viewer.card(page, size);
            assert_eq!(card["execution"]["status"], "executed", "{page}: {card}");
            let model = card["model"].to_string();
            for text in ["Orders", "Three open orders"] {
                assert!(model.contains(text), "{page}: {model}");
            }
        }
    }
}

#[test]
fn a_script_that_writes_nothing_leaves_a_page_that_draws_nothing() {
    let site = Site::of_files(&[("page.html", SCRIPT_PAGE), ("site.js", TITLE)]);
    let viewer = site.viewer();
    for size in SIZES {
        let card = viewer.card("page", size);
        assert_eq!(
            card["execution"]["reason"],
            "execution-mount-unproven: nothing in the body can be seen; it draws nothing",
            "{card}"
        );
    }
}

#[test]
fn a_file_that_is_no_page_is_named_with_the_reason() {
    let data = SCRIPT_PAGE.replace("<script ", "<script type=application/json ");
    let files = [
        ("data.html", data.as_str()),
        (
            "empty.html",
            "<!doctype html><html><head><title>T</title></head><body></body></html>",
        ),
        (
            "moved.html",
            "<!doctype html><meta http-equiv=refresh content='0;url=a.html'><title>T</title>",
        ),
        ("part.html", "<title>T</title><main>Part</main>"),
        ("untitled.html", "<!doctype html><p>Text</p>"),
    ];
    let reasons = [
        "left out of the map: part.html (it has neither a doctype nor an html tag)",
        "left out of the map: untitled.html (it has no title)",
        "left out of the map: moved.html (it leads to another page at once)",
        "left out of the map: data.html, empty.html (it has neither content nor a script)",
    ];
    let mut with_page = files.to_vec();
    with_page.extend([("page.html", SCRIPT_PAGE), ("site.js", WRITES)]);
    let map = Site::of_files(&with_page).map;
    let diagnostics = map["screenDiscovery"]["diagnostics"].as_array();
    let left_out = diagnostics.expect("diagnostics").iter();
    let left_out = left_out.filter(|one| one["code"] == "static-html-left-out");
    let messages: Vec<_> = left_out.map(|one| one["message"].clone()).collect();
    assert_eq!(messages, reasons);
    // Without any page the map fails with the same reasons.
    let said = String::from_utf8(Site::map(&files).1.stdout).expect("text");
    for reason in reasons {
        assert!(said.contains(reason), "{said}");
    }
}

#[test]
fn an_empty_frame_is_a_part_of_the_picture_around_it() {
    let site = Site::of(&[
        BLANK[0],
        (
            "around",
            "",
            "<p>Orders</p><iframe src=no-display.html></iframe>",
            TITLE,
        ),
    ]);
    let card = site.viewer().card("around", SIZES[0]);
    let text = card.to_string();
    assert_eq!(card["execution"]["status"], "executed", "{text}");
    assert!(!text.contains("nothing in the body can be seen"), "{text}");
}
