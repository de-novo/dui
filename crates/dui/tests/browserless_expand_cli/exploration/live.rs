//! Exercise the shipped CLI against a running copy of the compiled catalog.
use super::{App, Command, Value, fs, json, report_json};
use std::{
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    process::Output,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
};

/// Give the worker real HTTP resources, including independent copies of the
/// same application on distinct origins. The test controls the edit boundary.
const NEW_YEARS_EVE: &str = "Thu, 31 Dec 2026 04:05:06 GMT";

pub(super) struct Server {
    pub(super) origin: String,
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
    scripts: Arc<AtomicUsize>,
    /// The `Date` of its answers. Without one, each answer has a later one than the last.
    date: Arc<Mutex<Option<&'static str>>>,
}

impl Server {
    pub(super) fn start(app: &App, edit_after: Option<usize>) -> Self {
        Self::serve(app, edit_after, |_| {})
    }

    fn serve(
        app: &App,
        edit_after: Option<usize>,
        mut on_request: impl FnMut(&str) + Send + 'static,
    ) -> Self {
        let root = app.root.path().join("dist");
        let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
        let origin = format!("http://{}", listener.local_addr().expect("address"));
        let stop = Arc::new(AtomicBool::new(false));
        let done = stop.clone();
        let scripts = Arc::new(AtomicUsize::new(0));
        let count = scripts.clone();
        let date = Arc::new(Mutex::new(Some(NEW_YEARS_EVE)));
        let clock = date.clone();
        let mut answers = 0_u32;
        let worker = thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                if done.load(Ordering::Acquire) {
                    break;
                }
                let mut lines = BufReader::new(&stream).lines();
                let Some(Ok(request)) = lines.next() else {
                    continue;
                };
                while lines.next().is_some_and(|l| l.is_ok_and(|s| !s.is_empty())) {}
                let path = request.split_whitespace().nth(1).unwrap_or("");
                let (name, kind) = match path.split('?').next().unwrap_or("") {
                    "/" | "/catalog" => ("index.html", "text/html"),
                    "/history.js" => ("history.js", "text/javascript"),
                    "/client.js" => ("client.js", "text/javascript"),
                    "/refresh.js" => ("refresh.js", "text/javascript"),
                    "/details.js" => ("details.js", "text/javascript"),
                    "/catalog.built.css" => ("catalog.built.css", "text/css"),
                    _ => {
                        let _ = stream
                            .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
                        continue;
                    }
                };
                let Ok(mut body) = fs::read_to_string(root.join(name)) else {
                    let _ =
                        stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
                    continue;
                };
                on_request(name);
                if name == "client.js" {
                    let n = count.fetch_add(1, Ordering::Relaxed);
                    if edit_after.is_some_and(|after| n >= after) {
                        body = body.replace("Guest", "Edited guest");
                    }
                }
                let date = *clock.lock().expect("date");
                let date = date.map_or_else(
                    || {
                        answers += 1;
                        let (hour, rest) = (answers / 3600, answers % 3600);
                        format!(
                            "Fri, 01 Jan 2027 {hour:02}:{:02}:{:02} GMT",
                            rest / 60,
                            rest % 60
                        )
                    },
                    str::to_owned,
                );
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nDate: {date}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        Self {
            origin,
            stop,
            worker: Some(worker),
            scripts,
            date,
        }
    }
}
impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        drop(TcpStream::connect(
            self.origin.trim_start_matches("http://"),
        ));
        self.worker
            .take()
            .expect("worker")
            .join()
            .expect("stop server");
    }
}

const SEARCH: &[&str] = &[
    "--explore",
    "--explore-depth",
    "1",
    "--explore-runs",
    "2",
    "--out",
    "graph.json",
];
const RESTORE: &[&str] = &[
    "--replay",
    "graph.json",
    "--replay-id",
    "r1",
    "--out",
    "restored.json",
];

pub(super) fn expand(app: &App, origin: &str, size: (u32, u32), args: &[&str]) -> Output {
    command(app, origin, size)
        .args(args)
        .output()
        .expect("run expand")
}

fn command(app: &App, origin: &str, size: (u32, u32)) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_dui"));
    cmd.env("HOME", app.root.path())
        // The page of a server has the zone of the computer.
        .env("TZ", "UTC")
        .current_dir(app.root.path())
        .args(["--offline", "expand"])
        .arg(&app.model)
        .args([
            "--component",
            "index.html#document",
            "--execute",
            "--width",
            &size.0.to_string(),
            "--height",
            &size.1.to_string(),
            "--inputs",
            "case.json",
        ]);
    if !origin.is_empty() {
        cmd.args(["--server", origin]);
    }
    cmd
}

pub(super) fn success(output: Output) -> Value {
    assert!(
        output.status.success(),
        "{} {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("summary")
}

fn prefix(app: &App, length: usize) {
    let mut inputs = app.inputs.clone();
    let execution = &mut inputs["states"]["default"]["execution"];
    execution["replay"]["steps"]
        .as_array_mut()
        .expect("steps")
        .truncate(length);
    execution["replay"]["steps"][1]["value"] = json!("private-sample-text");
    execution["sessionStorage"] = json!({"sample":"guest-only-for-test"});
    fs::write(app.root.path().join("case.json"), inputs.to_string()).expect("inputs");
}

#[test]
fn served_paths_match_a_clean_run_and_reject_other_origins_and_handler_edits() {
    let app = App::build();
    let root = app.root.path();
    let server = Server::start(&app, None);
    let matrix = report_json(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../rules/support-matrix.v1.json"),
    );
    for size in [(1440, 920), (390, 844)] {
        let id = format!("web.catalog.live.{}x{}", size.0, size.1);
        let row = matrix["replayCases"]["rows"]
            .as_array()
            .expect("cases")
            .iter()
            .find(|r| r["caseId"] == id)
            .expect("served case");
        assert_eq!(row["server"], true);
        prefix(&app, 3);
        let summary = success(expand(&app, &server.origin, size, SEARCH));
        assert_eq!(summary["exploration"]["repeatedPaths"], 2, "{summary}");
        let graph = report_json(&root.join("graph.json"));
        let encoded = graph.to_string();
        for omitted in [
            &server.origin[..],
            "private-sample-text",
            "guest-only-for-test",
            "client.js",
            "catalog.built.css",
        ] {
            assert!(!encoded.contains(omitted), "{omitted}");
        }
        assert_eq!(graph["transitions"][2]["markupChanged"], false);
        assert_eq!(
            graph["replays"][1]["trace"]["replay"]["steps"][3]["targetId"],
            "submit"
        );
        let replay = success(expand(&app, &server.origin, size, RESTORE));
        assert_eq!(
            replay["replay"],
            json!({"id":"r1", "matched":true, "steps":4})
        );
        let restored = report_json(&root.join("restored.json"));
        let result = crate::expanded::expanded_text_by_id(
            &restored.to_string(),
            "index.html#document",
            "result",
        )
        .expect("result");
        assert_eq!(row["expectedText"], result);
        let steps = &restored["executedDocument"]["replay"]["steps"];
        let actions: Vec<_> = steps
            .as_array()
            .expect("actions")
            .iter()
            .map(|step| {
                format!(
                    "{} {}",
                    step["kind"].as_str().expect("kind"),
                    step["targetId"].as_str().expect("control")
                )
            })
            .collect();
        assert_eq!(row["actions"], json!(actions));
        prefix(&app, 4);
        success(expand(&app, &server.origin, size, &["--out", "clean.json"]));
        let fresh = report_json(&root.join("clean.json"));
        assert_eq!(
            fresh["executedDocument"]["replay"],
            restored["executedDocument"]["replay"]
        );
        assert_eq!(fresh, restored);
    }
    prefix(&app, 3);
    let previous = fs::read(root.join("restored.json")).expect("previous");
    let other = Server::start(&app, None);
    let mismatch = expand(&app, &other.origin, (390, 844), RESTORE);
    assert!(!mismatch.status.success());
    assert!(String::from_utf8_lossy(&mismatch.stdout).contains("replay-mismatch"));
    let wrong_route = [RESTORE, &["--execute-route", "/?variant=other"]].concat();
    assert!(
        !expand(&app, &server.origin, (390, 844), &wrong_route)
            .status
            .success()
    );
    let script = root.join("dist/client.js");
    let original = fs::read_to_string(&script).expect("client");
    // The edited handler is not dispatched on this path.
    fs::write(&script, original.replace("/retry", "/retry-next")).expect("save");
    let changed = expand(&app, &server.origin, (390, 844), RESTORE);
    assert!(!changed.status.success(), "old graph after handler edit");
    assert!(String::from_utf8_lossy(&changed.stdout).contains("replay-mismatch"));
    assert_eq!(
        fs::read(root.join("restored.json")).expect("output"),
        previous
    );
}

#[test]
fn a_save_during_search_keeps_the_old_graph() {
    let app = App::build();
    prefix(&app, 3);
    let file = app.root.path().join("graph.json");
    fs::write(&file, "last graph").expect("graph");
    let server = Server::start(&app, Some(2));
    let result = expand(&app, &server.origin, (390, 844), SEARCH);
    assert!(
        !result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stdout)
    );
    assert!(server.scripts.load(Ordering::Relaxed) > 2);
    assert_eq!(fs::read_to_string(&file).expect("old graph"), "last graph");
    let origin = server.origin.clone();
    drop(server);
    let missing = expand(&app, &origin, (390, 844), SEARCH);
    assert!(!missing.status.success());
    assert_eq!(fs::read_to_string(&file).expect("old graph"), "last graph");
}

#[test]
fn discovery_starts_without_a_plan_and_requires_the_same_styles() {
    let app = App::build();
    let root = app.root.path();
    let server = Server::start(&app, None);
    fs::write(root.join("case.json"), r#"{"states":{"default":{}}}"#).expect("no plan");
    let size = (390, 844);
    let first = success(expand(&app, &server.origin, size, SEARCH));
    assert_eq!(first["exploration"]["repeatedPaths"], 2);
    let graph = report_json(&root.join("graph.json"));
    assert_eq!(
        graph["configurations"][0]["availableActions"],
        json!(["focus query"])
    );
    assert_eq!(graph["replays"][1]["explicitSteps"], 0);
    success(expand(&app, &server.origin, size, SEARCH));
    assert_eq!(report_json(&root.join("graph.json")), graph);
    fs::write(root.join("dist/catalog.built.css"), "button {color: red}").expect("saved sheet");
    let stale = expand(&app, &server.origin, size, RESTORE);
    assert!(!stale.status.success());
    assert!(String::from_utf8_lossy(&stale.stdout).contains("replay-mismatch"));
    assert!(!root.join("restored.json").exists());
    for origin in [
        "https://localhost",
        "http://example.org",
        "http://user@localhost",
    ] {
        assert!(!expand(&app, origin, size, SEARCH).status.success());
    }
    for incompatible in [
        &["--execute-html", "index.html"][..],
        &["--execute-root", "."],
    ] {
        let output = expand(&app, &server.origin, size, &[SEARCH, incompatible].concat());
        assert_eq!(output.status.code(), Some(2));
    }
    assert_eq!(report_json(&root.join("graph.json")), graph);
    let conflict = expand(
        &app,
        &server.origin,
        size,
        &[RESTORE, &["--follow"]].concat(),
    );
    assert_eq!(conflict.status.code(), Some(2));
}

mod clock;
mod refresh;
mod zone;
