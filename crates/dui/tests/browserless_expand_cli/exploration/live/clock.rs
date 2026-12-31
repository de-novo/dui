//! The time of a page: that of the answer of its running server, and the recorded one afterwards.
use super::{super::App, Server, Value, command, fs, report_json, success};

const SIZE: (u32, u32) = (390, 844);
const NOTE: &str = r#"
const note = document.body.appendChild(document.createElement("p"));
note.id = "time";
note.textContent = new Date().toUTCString();
"#;
const NEW_YEARS_EVE: &str = "Thu, 31 Dec 2026 04:05:06 GMT";
const NEW_YEAR: &str = "Fri, 01 Jan 2027 04:05:06 GMT";

/// Runs the page and gives its model with the time that it shows.
fn run(app: &App, origin: &str, args: &[&str], out: &str) -> (Value, String) {
    let mut run = command(app, origin, SIZE);
    success(
        run.args(args)
            .args(["--out", out])
            .output()
            .expect("run expand"),
    );
    let model = report_json(&app.root.path().join(out));
    let text = model.to_string();
    let time = crate::expanded::expanded_text_by_id(&text, "index.html#document", "time");
    let time = time.expect("the note").to_owned();
    (model, time)
}

#[test]
fn a_stored_path_runs_at_the_time_that_it_was_found_at() {
    let app = App::entry("refresh.html", "refresh.ts");
    let root = app.root.path();
    fs::write(root.join("case.json"), r#"{"states":{"default":{}}}"#).expect("case");
    let script = root.join("dist/refresh.js");
    let text = fs::read_to_string(&script).expect("script");
    fs::write(&script, text + NOTE).expect("script");
    let server = Server::start(&app, None);
    *server.date.lock().expect("date") = Some(NEW_YEARS_EVE);
    let mut search = command(&app, &server.origin, SIZE);
    search
        .args(["--explore", "--explore-depth", "1", "--explore-runs", "1"])
        .args(["--out", "graph.json"]);
    success(search.output().expect("explore"));
    let graph = report_json(&root.join("graph.json"));
    assert_eq!(graph["environment"]["fixedNow"], 1_798_689_906_000_u64);

    let replay = ["--replay", "graph.json", "--replay-id", "r0"];
    let same_day = run(&app, &server.origin, &replay, "same-day.json");
    assert_eq!(same_day.1, NEW_YEARS_EVE);
    *server.date.lock().expect("date") = Some(NEW_YEAR);
    let next_day = run(&app, &server.origin, &replay, "next-day.json");
    assert_eq!(next_day, same_day, "the stored path has another picture");

    let (live, time) = run(&app, &server.origin, &[], "live.json");
    assert_eq!(time, NEW_YEAR);
    let recorded = &live["executedDocument"]["determinism"]["fixedNow"];
    assert_eq!(*recorded, 1_798_776_306_000_u64);
    let (built, time) = run(&app, "", &[], "built.json");
    assert_eq!(time, "Wed, 01 Jan 2025 00:00:00 GMT");
    let recorded = &built["executedDocument"]["determinism"]["fixedNow"];
    assert_eq!(*recorded, 1_735_689_600_000_u64);
}
