//! The time of a page is that of the answer which brought its document.
use super::{Server, job};
use dui_ports::Renderer;
use dui_render_browserless::BrowserlessRenderer;
use std::{
    fs,
    time::{SystemTime, UNIX_EPOCH},
};

const PAGE: &str = "<!doctype html><p></p>
<script>document.querySelector('p').textContent = new Date().toISOString();</script>";
/// 2026-12-31, 04:05:06 in UTC.
const NEW_YEARS_EVE: &str = "Thu, 31 Dec 2026 04:05:06 GMT";
const NEW_YEARS_EVE_MS: i64 = 1_798_689_906_000;
const NEW_YEAR: &str = "Fri, 01 Jan 2027 04:05:06 GMT";

/// One page over executions in the same folder, as dui opens it again and again.
struct Again(Server, tempfile::TempDir);

impl Again {
    fn new() -> Self {
        Self(Server::new(PAGE, &[]), tempfile::tempdir().expect("folder"))
    }

    /// The text of the page, and the time that the report names.
    fn run(&self, fixed_now: Option<i64>) -> (String, i64) {
        let mut job = job(self.0.address, self.1.path(), None);
        job.fixed_now = fixed_now;
        let ran = BrowserlessRenderer::new().execute_browserless(&job);
        let output = ran.expect("served worker").output;
        let html = output["html"].as_str().expect("page");
        let text = html.split("<p>").nth(1).and_then(|it| it.split('<').next());
        let now = output["determinism"]["fixedNow"].as_i64();
        (text.expect("text").to_owned(), now.expect("time"))
    }
}

fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    i64::try_from(since.expect("time").as_millis()).expect("time")
}

#[test]
fn the_clock_stands_at_the_date_of_the_document() {
    let page = Again::new();
    page.0.date(Some(NEW_YEARS_EVE));
    let first = page.run(None);
    assert_eq!(
        first,
        ("2026-12-31T04:05:06.000Z".to_owned(), NEW_YEARS_EVE_MS)
    );
    // The same document a day later is the same page.
    page.0.date(Some(NEW_YEAR));
    assert_eq!(page.run(None), first);
    // Another document has its own time.
    page.0.set("/", "text/html", &PAGE.replace("<p>", "<p>\n"));
    let (_, later) = page.run(None);
    assert_eq!(later, NEW_YEARS_EVE_MS + 86_400_000);
    // An earlier run is repeated with what it recorded.
    assert_eq!(page.run(Some(NEW_YEARS_EVE_MS)).1, NEW_YEARS_EVE_MS);
}

#[test]
fn an_answer_without_a_readable_date_has_the_time_at_which_it_came() {
    for date in [None, Some("yesterday")] {
        let page = Again::new();
        page.0.date(date);
        let before = now();
        let (_, first) = page.run(None);
        assert!((before..=now()).contains(&first), "{date:?}: {first}");
        assert_eq!(page.run(None).1, first);
    }
}

#[test]
fn another_answer_for_the_same_html_keeps_only_the_clock() {
    let page = Again::new();
    let html = page.1.path().join("index.html");
    let file = html.with_extension("html.from");
    fs::write(&html, PAGE).expect("document");
    let old = serde_json::json!({
        "status": 404, "final": format!("http://{}/earlier", page.0.address),
        "type": "text/html", "date": NEW_YEARS_EVE, "receivedAt": 1,
    });
    fs::write(&file, old.to_string()).expect("first answer");
    let mut answer = serde_json::json!({
        "status": 200, "final": format!("http://{}/", page.0.address),
        "type": "text/html; charset=utf-8", "date": NEW_YEAR, "receivedAt": 2,
    });
    fs::write(html.with_extension("html.answer"), answer.to_string()).expect("next answer");
    assert_eq!(page.run(None).1, NEW_YEARS_EVE_MS);
    assert!(page.0.asked().is_empty());
    answer["date"] = old["date"].clone();
    answer["receivedAt"] = old["receivedAt"].clone();
    let kept = fs::read(file).expect("origin");
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&kept).expect("reply"),
        answer
    );
}

#[test]
fn a_document_that_dui_gives_keeps_the_time_of_its_answer() {
    let page = Again::new();
    page.0.date(Some(NEW_YEAR));
    fs::write(page.1.path().join("index.html"), PAGE).expect("document");
    let origin = serde_json::json!({
        "status": 200, "final": format!("http://{}/", page.0.address), "type": "text/html",
        "date": NEW_YEARS_EVE, "receivedAt": 1,
    });
    for name in ["index.html.from", "index.html.answer"] {
        fs::write(page.1.path().join(name), origin.to_string()).expect("answer");
    }
    assert_eq!(page.run(None).1, NEW_YEARS_EVE_MS);
    assert!(page.0.asked().is_empty());
}
