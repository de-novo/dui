//! Compare every published graph with a clean execution of the same revision.
use super::{App, Server, Value, command, expand, fs, json, report_json, success};
use std::{
    io::{BufRead, BufReader},
    process::{Child, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};

struct Follower {
    child: Child,
    updates: mpsc::Receiver<String>,
}

impl Follower {
    fn start(app: &App, origin: &str, size: (u32, u32)) -> Self {
        let mut child = command(app, origin, size)
            .args([
                "--explore",
                "--follow",
                "--explore-depth",
                "1",
                "--explore-runs",
                "3",
                "--out",
                "following.json",
            ])
            .stdout(Stdio::piped())
            .spawn()
            .expect("start follower");
        let stdout = child.stdout.take().expect("stdout");
        let (send, updates) = mpsc::channel();
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if send.send(line).is_err() {
                    break;
                }
            }
        });
        Self { child, updates }
    }

    fn event(&self) -> Value {
        let line = self
            .updates
            .recv_timeout(Duration::from_secs(80))
            .expect("expected a follow event");
        let value: Value = serde_json::from_str(&line).expect("one event");
        eprintln!("{value}");
        value
    }
    fn published(&self, n: u64, reused: u64) -> Value {
        let value = self.event();
        assert_eq!(value["status"], "ok", "{value}");
        assert_eq!(value["number"], n);
        assert_eq!(value["refresh"]["reusedPaths"], reused);
        assert_eq!(value["refresh"]["executedPaths"], 3 - reused);
        value
    }
}
impl Drop for Follower {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn check(app: &App, origin: &str, size: (u32, u32), label: &str) {
    compare(app, origin, size, label, false);
}

/// Gives `other` the time of `one`. Everything else has to be equal.
fn at_the_same_time(one: &Value, other: &mut Value, time: &str) {
    let recorded = one.pointer(time).expect("a time");
    assert!(recorded.is_i64(), "{recorded}");
    *other.pointer_mut(time).expect("a time") = recorded.clone();
}

fn compare(app: &App, origin: &str, size: (u32, u32), label: &str, time_moves: bool) {
    let compared = success(expand(
        app,
        origin,
        size,
        &[
            "--explore",
            "--explore-depth",
            "1",
            "--explore-runs",
            "3",
            "--out",
            "clean.json",
        ],
    ));
    eprintln!(
        "{}",
        json!({"clean": compared["exploration"], "viewport": size})
    );
    let root = app.root.path();
    let followed = report_json(&root.join("following.json"));
    let mut clean = report_json(&root.join("clean.json"));
    if time_moves {
        at_the_same_time(&followed, &mut clean, "/environment/fixedNow");
    }
    for field in [
        "revision",
        "replays",
        "transitions",
        "configurations",
        "unvisited",
        "failed",
    ] {
        assert_eq!(followed[field], clean[field], "mismatch in {field}");
    }
    assert_eq!(followed, clean);
    for (graph, model) in [
        ("following.json", "restored.json"),
        ("clean.json", "fresh.json"),
    ] {
        let result = success(expand(
            app,
            origin,
            size,
            &["--replay", graph, "--replay-id", "r1", "--out", model],
        ));
        assert_eq!(result["replay"]["matched"], true);
    }
    let restored = report_json(&root.join("restored.json"));
    let mut fresh = report_json(&root.join("fresh.json"));
    if time_moves {
        let time = "/executedDocument/determinism/fixedNow";
        at_the_same_time(&restored, &mut fresh, time);
    }
    assert_eq!(restored, fresh);
    assert_eq!(
        crate::expanded::expanded_text_by_id(
            &restored.to_string(),
            "index.html#document",
            "result"
        )
        .expect("details"),
        label
    );
}

#[test]
fn refresh_only_the_affected_branch_and_preserve_the_graph_on_failure() {
    let app = App::entry("refresh.html", "refresh.ts");
    let root = app.root.path();
    let dist = root.join("dist");
    let server = Server::start(&app, None);
    let details = dist.join("details.js");
    let shared = dist.join("refresh.js");
    let original = fs::read_to_string(&details).expect("details");
    let initial = fs::read_to_string(&shared).expect("entry");
    let inputs = root.join("case.json");
    let matrix = report_json(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../rules/support-matrix.v1.json"),
    );
    for size in [(390, 844), (1440, 920)] {
        let id = format!("web.catalog.refresh.{}x{}", size.0, size.1);
        let row = matrix["replayCases"]["rows"]
            .as_array()
            .expect("cases")
            .iter()
            .find(|case| case["caseId"] == id)
            .expect("refresh");
        assert_eq!(row["server"], true);
        assert_eq!(row["actions"], json!(["click submit"]));
        fs::write(&inputs, json!({"states":{"default":{}}}).to_string()).expect("inputs");
        fs::write(&details, &original).expect("initial details");
        fs::write(&shared, &initial).expect("entry");
        let session = Follower::start(&app, &server.origin, size);
        let first = session.published(1, 0);
        assert_eq!(first["exploration"]["failed"], 0);
        let graph = root.join("following.json");
        let before = fs::read(&graph).expect("graph");
        fs::write(&details, &original).expect("same contents");
        assert!(matches!(
            session.updates.recv_timeout(Duration::from_millis(1400)),
            Err(mpsc::RecvTimeoutError::Timeout)
        ));
        assert_eq!(fs::read(&graph).expect("same graph"), before);
        check(
            &app,
            &server.origin,
            size,
            row["expectedText"].as_str().expect("details"),
        );
        fs::write(&details, original.replace("Details", "Blue")).expect("details");
        let updated = session.published(2, 2);
        assert_ne!(updated["refresh"]["revision"], first["refresh"]["revision"]);
        check(&app, &server.origin, size, "Blue");
        if size.0 == 1440 {
            continue;
        }
        fs::write(&shared, initial.replace("Summary", "New summary")).expect("handler edit");
        session.published(3, 0);
        let previous = fs::read(&graph).expect("before refusal");
        fs::remove_file(&details).expect("remove dependency");
        let waiting = session.event();
        assert_eq!(waiting["status"], "waiting");
        assert_eq!(fs::read(&graph).expect("kept"), previous);
        for index in 1..=20 {
            fs::write(
                &details,
                original.replace("Details", &format!("Edition {index}")),
            )
            .expect("save");
        }
        session.published(4, 0);
        check(&app, &server.origin, size, "Edition 20");
        fs::write(
            &inputs,
            json!({"states":{"default":{"execution":{"sessionStorage":{"sample":"changed"}}}}})
                .to_string(),
        )
        .expect("change sample");
        session.published(5, 0);
        check(&app, &server.origin, size, "Edition 20");
    }
}

#[test]
fn follow_a_local_build_and_refresh_the_action_that_reads_a_lazy_import() {
    let app = App::entry("refresh.html", "refresh.ts");
    let root = app.root.path();
    let details = root.join("dist/details.js");
    fs::write(root.join("case.json"), r#"{"states":{"default":{}}}"#).expect("case");
    let size = (390, 844);
    let session = Follower::start(&app, "", size);
    session.published(1, 0);
    let first = fs::read_to_string(&details).expect("details");
    fs::write(&details, first.replace("Details", "Teal")).expect("edit");
    session.published(2, 2);
    check(&app, "", size, "Teal");
    // Evolving archive metadata invalidates every path, even without a code edit.
    let snapshot = app.model.with_file_name("snapshot.json");
    let mut bytes = fs::read(&snapshot).expect("archive");
    bytes.push(b'\n');
    fs::write(&snapshot, bytes).expect("remap");
    session.published(3, 0);
}

#[test]
fn a_save_during_a_request_cannot_publish_the_old_revision() {
    let app = App::entry("refresh.html", "refresh.ts");
    let root = app.root.path();
    let input = root.join("case.json");
    fs::write(&input, r#"{"states":{"default":{}}}"#).expect("initial inputs");
    let output = root.join("following.json");
    fs::write(&output, b"previous report").expect("old graph");
    let mut armed = true;
    let server = Server::serve(&app, None, move |name| {
        if name == "details.js" && armed {
            armed = false;
            fs::write(
                &input,
                r#"{"states":{"default":{"execution":{"sessionStorage":{"sample":"latest"}}}}}"#,
            )
            .expect("new revision");
        }
    });
    let size = (390, 844);
    let session = Follower::start(&app, &server.origin, size);
    let event = session.event();
    assert_eq!(event["status"], "waiting", "{event}");
    assert!(
        event["reason"]
            .as_str()
            .is_some_and(|s| s.starts_with("exploration-stale")),
        "{event}"
    );
    assert_eq!(event["published"], 0);
    assert_eq!(
        fs::read(&output).expect("preserve old graph"),
        b"previous report"
    );
    session.published(1, 0);
    check(&app, &server.origin, size, "Details");
}

#[test]
fn a_path_that_always_fails_does_not_hold_back_the_others() {
    follow_a_failing_path(false, false);
}

#[test]
fn a_path_that_always_fails_on_a_server_does_not_hold_back_the_others() {
    follow_a_failing_path(true, false);
}

#[test]
fn a_path_that_always_fails_is_not_published_again_for_a_later_time() {
    follow_a_failing_path(true, true);
}

#[test]
fn a_refresh_runs_at_the_time_of_the_paths_that_it_keeps() {
    let app = App::entry("refresh.html", "refresh.ts");
    let root = app.root.path();
    fs::write(root.join("case.json"), r#"{"states":{"default":{}}}"#).expect("case");
    let [details, script] = ["dist/details.js", "dist/refresh.js"].map(|name| root.join(name));
    let [part, whole] = [&details, &script].map(|file| fs::read_to_string(file).expect("build"));
    let server = Server::start(&app, None);
    *server.date.lock().expect("date") = None;
    let size = (390, 844);
    let session = Follower::start(&app, &server.origin, size);
    let time = || report_json(&root.join("following.json"))["environment"]["fixedNow"].clone();
    session.published(1, 0);
    compare(&app, &server.origin, size, "Details", true);
    let first = time();
    fs::write(&details, part.replace("Details", "Blue")).expect("details");
    session.published(2, 2);
    compare(&app, &server.origin, size, "Blue", true);
    assert_eq!(time(), first, "one result has two times");
    // Nothing is kept after this one.
    fs::write(&script, whole.replace("Summary", "New summary")).expect("entry");
    session.published(3, 0);
    compare(&app, &server.origin, size, "Blue", true);
    assert_ne!(time(), first, "a new search has an old time");
}

fn follow_a_failing_path(is_served: bool, time_moves: bool) {
    let app = App::entry("refresh.html", "refresh.ts");
    let root = app.root.path();
    fs::write(root.join("case.json"), r#"{"states":{"default":{}}}"#).expect("case");
    let [details, script] = ["dist/details.js", "dist/refresh.js"].map(|name| root.join(name));
    let [first_text, whole] =
        [&details, &script].map(|file| fs::read_to_string(file).expect("build"));
    let broken = whole.replace(
        r#"result.textContent = "Summary";"#,
        r#"void import("./history.js").then(() => document.documentElement.remove());"#,
    );
    assert_ne!(broken, whole);
    // Only the path that fails loads this file. The server gives another one each time.
    let changing = root.join("dist/history.js");
    fs::write(&changing, "export const visit = 0;").expect("changing answer");
    let mut visit = 0;
    let answer_differently = move |name: &str| {
        if name == "history.js" {
            visit += 1;
            fs::write(&changing, format!("export const visit = {visit};")).expect("next answer");
        }
    };
    fs::write(&script, broken).expect("break a path");
    let size = (390, 844);
    let server = is_served.then(|| Server::serve(&app, None, answer_differently));
    if let Some(server) = server.as_ref().filter(|_| time_moves) {
        *server.date.lock().expect("date") = None;
    }
    let origin = server.as_ref().map_or("", |server| &server.origin);
    let session = Follower::start(&app, origin, size);
    let published = |number: u64, failed: u64, label: &str| {
        let event = loop {
            let event = session.event();
            if event["status"] != "waiting" {
                break event;
            }
            // The save came in the middle of a search.
            let reason = event["reason"].as_str().expect("reason");
            let stale = ["exploration-stale", "execution-input-missing"];
            assert!(stale.iter().any(|kind| reason.starts_with(kind)), "{event}");
        };
        assert_eq!(event["status"], "ok", "{event}");
        assert_eq!(event["number"], number, "{event}");
        assert_eq!(event["exploration"]["failed"], failed, "{event}");
        compare(&app, origin, size, label, time_moves);
        let graph = report_json(&root.join("following.json"));
        assert_eq!(
            graph["failed"].as_array().map(Vec::len),
            Some(failed as usize)
        );
        graph
    };
    let save = |file: &std::path::Path, text: &str| {
        // In one step, so that no search can begin with a part of the file.
        let edited = root.join("edited.js");
        fs::write(&edited, text).expect("edit");
        fs::rename(&edited, file).expect("save");
    };
    let graph = published(1, 1, "Details");
    assert_eq!(graph["failed"][0]["action"]["targetId"], "retry", "{graph}");
    // The same result is not published again, so this save has the next number.
    save(&details, &first_text.replace("Details", "Teal"));
    published(2, 1, "Teal");
    let mut number = 3;
    if is_served {
        let graph = root.join("following.json");
        let before = fs::read(&graph).expect("graph");
        fs::remove_file(&details).expect("a build in progress");
        let first = session.event();
        assert_eq!(first["status"], "waiting", "{first}");
        // The next passes find it missing too.
        while let Ok(line) = session.updates.recv_timeout(Duration::from_secs(4)) {
            assert!(line.contains(r#""status":"waiting""#), "{line}");
        }
        assert_eq!(fs::read(&graph).expect("kept"), before);
        save(&details, &first_text.replace("Details", "Blue"));
        published(number, 1, "Blue");
        number += 1;
    }
    save(&script, &whole);
    published(number, 0, if is_served { "Blue" } else { "Teal" });
}

/// The click shrinks the container of the button, so its box is another one at each visit.
#[test]
fn follow_a_local_build_whose_controls_move_like_a_clean_search() {
    let app = App::styled("shrinking.html", "shrinking.ts", "shrinking.built.css");
    let root = app.root.path();
    // With variants every pass searches again, and the save could come in the middle of one.
    let mut inputs: Value = serde_json::from_str(include_str!(
        "../../../../../../fixtures/state-replay/shrinking.json"
    ))
    .expect("inputs");
    let execution = inputs["states"]["default"]["execution"].as_object_mut();
    execution.expect("execution").remove("variants");
    fs::write(root.join("case.json"), inputs.to_string()).expect("case");
    let size = (390, 844);
    let session = Follower::start(&app, "", size);
    session.published(1, 0);
    check(&app, "", size, "Ready");
    let script = root.join("dist/shrinking.js");
    let first = fs::read_to_string(&script).expect("script");
    // In one step, so that no search can begin with a part of the file.
    let edited = root.join("edited.js");
    fs::write(&edited, first.replace("Ready", "Open")).expect("edit");
    fs::rename(&edited, &script).expect("save");
    session.published(2, 0);
    check(&app, "", size, "Open");
    drop(session);

    let refused = |graph: &str| {
        let restore = ["--replay", graph, "--replay-id", "r1", "--out", "no.json"];
        let output = expand(&app, "", size, &restore);
        let reply: Value = serde_json::from_slice(&output.stdout).expect("reply");
        assert!(!output.status.success(), "{reply}");
        let reason = reply["reason"].as_str().expect("reason");
        assert!(reason.starts_with("replay-mismatch"), "{reason}");
        assert!(reason.contains("search again"), "{reason}");
        assert!(!root.join("no.json").exists());
    };
    // Half of the button is visible after the click. A graph with its first box is of another build.
    let mut other = report_json(&root.join("following.json"));
    let pages = &mut other["replays"][1]["trace"]["pages"];
    let first_point = pages[0]["controls"][0]["access"]["point"].clone();
    assert_eq!(first_point, json!([60, 20]), "{pages}");
    let access = &mut pages[1]["controls"][0]["access"];
    assert_eq!(access["point"], json!([60, 10]), "{access}");
    access["point"] = first_point;
    fs::write(root.join("other.json"), other.to_string()).expect("other graph");
    refused("other.json");
    fs::write(&script, first).expect("another build");
    refused("following.json");
}
