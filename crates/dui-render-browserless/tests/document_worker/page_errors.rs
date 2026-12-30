//! What a page hears of its own errors, and what the report says of those that it dealt with.
use super::{attribute, html, run};
use dui_ports::{BrowserlessExecutionJob, Renderer};
use dui_render_browserless::BrowserlessRenderer;
use serde_json::{Value, json};
use std::fs;

const HEARS: &str = "<script>
  window.heard = [];
  const write = () => document.body.setAttribute('data-heard', JSON.stringify(heard));
  const hear = (event) => {
    heard.push([event.type, event.message ?? String(event.reason), event.isTrusted]);
    write();
    if (window.deals) event.preventDefault();
  };
  addEventListener('error', hear);
  addEventListener('unhandledrejection', hear);
</script>";
const DEALS: &str = "window.deals = true";
const REJECTED: &str = "unhandledRejection";

#[track_caller]
fn page(script: &str, before: &str) -> Value {
    run(
        &format!(
            "<!doctype html><body>{HEARS}<script>{before}</script><script>{script}</script></body>"
        ),
        json!({}),
    )
}

fn heard(report: &Value) -> Value {
    attribute(report, "data-heard").unwrap_or_else(|| json!([]))
}

/// The type and the message of every error in the list `name` of the report.
fn listed(report: &Value, name: &str) -> Value {
    let errors = report[name].as_array().expect("list of errors");
    errors
        .iter()
        .map(|error| json!([error["type"], error["message"]]))
        .collect()
}

#[track_caller]
fn is_heard_once(script: &str, kind: &str) {
    let report = page(script, "");
    let event = if kind == REJECTED {
        json!(["unhandledrejection", "TypeError: broken", true])
    } else {
        json!(["error", "Uncaught TypeError: broken", true])
    };
    assert_eq!(heard(&report), json!([event]));
    assert_eq!(listed(&report, "errors"), json!([[kind, "broken"]]));
    assert_eq!(report["loggedErrors"], json!([]));
}

#[track_caller]
fn is_dealt_with(script: &str, kind: &str) {
    let report = page(script, DEALS);
    assert_eq!(heard(&report).as_array().map(Vec::len), Some(1));
    assert_eq!(report["errors"], json!([]));
    assert_eq!(report["uncaughtErrors"], json!([]));
    assert_eq!(listed(&report, "loggedErrors"), json!([[kind, "broken"]]));
    assert_eq!(report["completedWithoutFatalError"], true);
}

macro_rules! faults {
    ($($name:ident: $script:expr, $kind:expr;)*) => {
        mod page_hears_once_of_an_error_in {
            $(#[test] fn $name() { super::is_heard_once($script, $kind); })*
        }
        mod page_that_cancels_the_event_has_dealt_with_an_error_in {
            $(#[test] fn $name() { super::is_dealt_with($script, $kind); })*
        }
    };
}
faults! {
    script: "throw new TypeError('broken')", "script-error";
    timer: "setTimeout(() => { throw new TypeError('broken'); }, 5)", "timer-error";
    animation_frame: "requestAnimationFrame(() => { throw new TypeError('broken'); })", "timer-error";
    microtask: "queueMicrotask(() => { throw new TypeError('broken'); })", "error";
    listener: "addEventListener('part', () => { throw new TypeError('broken'); }); dispatchEvent(new Event('part'))", "error";
    promise: "Promise.reject(new TypeError('broken'))", super::REJECTED;
}

#[test]
fn module_that_throws_tells_the_page_and_is_still_what_ends_it() {
    let report = run(
        &format!(
            r#"<!doctype html><body>{HEARS}<script type="module">throw new TypeError('broken')</script></body>"#
        ),
        json!({}),
    );
    assert_eq!(
        heard(&report),
        json!([["error", "Uncaught TypeError: broken", true]])
    );
    assert_eq!(report["completedWithoutFatalError"], false);
}

#[test]
fn onerror_gets_the_words_the_address_and_the_error_and_true_cancels() {
    let report = page(
        "setTimeout(() => { throw 'text'; })",
        "onerror = (...given) => {
      document.body.title = JSON.stringify([given.length, given[0], given[1] === location.href, given[4]]);
      return true;
    };",
    );
    assert_eq!(
        attribute(&report, "title"),
        Some(json!([5, "Uncaught text", true, "text"]))
    );
    assert_eq!(report["errors"], json!([]));
}

#[test]
fn error_in_the_listener_for_errors_is_not_told_again_and_ends_nothing() {
    let report = page(
        "setTimeout(() => { throw new Error('first'); })",
        "let turns = 0; addEventListener('error', () => { turns += 1; document.body.title = turns; throw new Error('second'); })",
    );
    assert!(html(&report).contains(r#"title="1""#));
    let errors = report["errors"].as_array().expect("errors");
    let messages: Vec<_> = errors.iter().map(|error| &error["message"]).collect();
    assert_eq!(messages, ["first"]);
}

#[test]
fn page_can_throw_what_is_no_error() {
    let report = page(
        "setTimeout(() => { throw null; }); Promise.reject(undefined)",
        "",
    );
    let all = heard(&report);
    let mut words: Vec<_> = all
        .as_array()
        .expect("events")
        .iter()
        .map(|event| (event[0].as_str(), event[1].as_str()))
        .collect();
    words.sort_unstable();
    assert_eq!(
        words,
        [
            (Some("error"), Some("Uncaught null")),
            (Some("unhandledrejection"), Some("undefined")),
        ]
    );
    assert_eq!(report["errors"].as_array().map(Vec::len), Some(2));
}

#[test]
fn event_that_the_page_makes_itself_is_no_error_of_it() {
    let report = page(
        "dispatchEvent(new ErrorEvent('error', { message: 'mine' }))",
        "",
    );
    assert_eq!(heard(&report), json!([["error", "mine", false]]));
    assert_eq!(report["errors"], json!([]));
    assert_eq!(report["loggedErrors"], json!([]));
}

#[test]
fn report_error_lists_what_the_page_reports_also_when_a_listener_cancels_it() {
    for (before, list) in [("", "errors"), (DEALS, "loggedErrors")] {
        let report = page("reportError(new TypeError('broken'))", before);
        assert_eq!(
            heard(&report),
            json!([["error", "Uncaught TypeError: broken", true]])
        );
        assert_eq!(listed(&report, list), json!([["reported-error", "broken"]]));
        assert_eq!(report["reportedErrors"].as_array().map(Vec::len), Some(1));
        assert_eq!(report["completedWithoutFatalError"], true);
    }
}

/// Runs a page whose report cannot be made, and gives what the worker says about it.
fn reason(body: &str) -> String {
    let site = tempfile::tempdir().expect("build");
    let job = BrowserlessExecutionJob {
        artifact_root: site.path().to_owned(),
        html: site.path().join("index.html"),
        document_scripts: true,
        state: json!({}),
        ..BrowserlessExecutionJob::default()
    };
    fs::write(&job.html, format!("<!doctype html><body>{body}</body>")).expect("document");
    BrowserlessRenderer::new()
        .execute_browserless(&job)
        .expect_err("a page without a report")
        .to_string()
}

#[test]
fn a_page_that_breaks_the_report_ends_with_the_reason() {
    // The worker reads the attributes of every element for its report.
    let error = reason(
        "<p id=a><script>
  Element.prototype.getAttribute = () => { throw new Error('the page took it away'); };
</script>",
    );
    assert!(error.contains("the page took it away"), "{error}");
}

#[test]
fn a_page_cannot_go_on_after_the_document_broke() {
    // Too deep for the stack of the report on jsdom, and for that of the document in Rust.
    let error = reason(
        "<p id=a>x</p><script>
  const root = document.createElement('div');
  let last = root;
  for (let i = 0; i < 20000; i++) last = last.appendChild(document.createElement('div'));
  document.body.append(root);
  try { root.querySelectorAll('div div div b'); } catch { a.textContent = 'went on'; }
</script>",
    );
    let known = ["RangeError: Maximum call stack", "RuntimeError: "];
    assert!(known.iter().any(|name| error.contains(name)), "{error}");
}
