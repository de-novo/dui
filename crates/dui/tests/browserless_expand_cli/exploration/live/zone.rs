//! The local days of a page: those of the computer beside a running server, and UTC without one.
use super::{super::App, Server, Value, command, fs, report_json, success};

const SIZE: (u32, u32) = (390, 844);
/// Four hours before midnight in UTC.
const DAY: &str = r#"
const day = new Date(Date.UTC(2024, 11, 31, 20)).toDateString();
const note = document.body.appendChild(document.createElement("p"));
note.id = "day";
note.textContent = day === document.body.dataset.day ? "the day of the server" : day;
"#;

/// Runs the page on a computer in `zone`. Gives its note of the day and the recorded zone.
fn day_in(app: &App, origin: &str, zone: &str, args: &[&str], out: &str) -> (String, Value) {
    let mut run = command(app, origin, SIZE);
    run.env("TZ", zone).args(args).args(["--out", out]);
    success(run.output().expect("run expand"));
    let model = report_json(&app.root.path().join(out));
    let day =
        crate::expanded::expanded_text_by_id(&model.to_string(), "index.html#document", "day");
    let zone = model["executedDocument"]["determinism"]["timezone"].clone();
    (day.expect("the note").to_owned(), zone)
}

#[test]
fn a_page_of_a_running_server_has_the_days_of_the_computer() {
    let app = App::entry("refresh.html", "refresh.ts");
    let root = app.root.path();
    fs::write(root.join("case.json"), r#"{"states":{"default":{}}}"#).expect("case");
    let script = root.join("dist/refresh.js");
    let text = fs::read_to_string(&script).expect("script");
    fs::write(&script, text + DAY).expect("script");
    let page = root.join("dist/index.html");
    let text = fs::read_to_string(&page).expect("page");
    // A server in Seoul writes this day.
    let served = text.replacen("<body", r#"<body data-day="Wed Jan 01 2025""#, 1);
    assert_ne!(served, text);
    fs::write(&page, served).expect("page");

    let server = Server::start(&app, None);
    let seoul = ("the day of the server".to_owned(), "Asia/Seoul".into());
    let live = day_in(&app, &server.origin, "Asia/Seoul", &[], "live.json");
    assert_eq!(live, seoul);
    let built = day_in(&app, "", "Asia/Seoul", &[], "built.json");
    assert_eq!(built, ("Tue Dec 31 2024".to_owned(), "UTC".into()));

    let mut search = command(&app, &server.origin, SIZE);
    search
        .env("TZ", "Asia/Seoul")
        .args(["--explore", "--explore-depth", "1", "--explore-runs", "1"])
        .args(["--out", "graph.json"]);
    success(search.output().expect("explore"));
    let graph = report_json(&root.join("graph.json"));
    assert_eq!(graph["environment"]["timezone"], "Asia/Seoul");
    // Another computer runs the stored path again.
    let replay = ["--replay", "graph.json", "--replay-id", "r0"];
    let replayed = day_in(
        &app,
        &server.origin,
        "America/New_York",
        &replay,
        "again.json",
    );
    assert_eq!(replayed, seoul);
}
