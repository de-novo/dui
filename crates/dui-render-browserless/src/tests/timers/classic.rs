//! Classic scripts, timer receivers and the deadline selected in a worker report.
use super::super::{BrowserlessExecutionJob, BrowserlessRenderer, tree_node_with_id};
use dui_ports::Renderer;
use serde_json::{Value, json};
use std::fs;

fn run(script: &str, state: Value) -> Value {
    let root = tempfile::tempdir().expect("timer page");
    let html = root.path().join("index.html");
    fs::write(
        &html,
        format!("<!doctype html><body><script>{script}</script></body>"),
    )
    .expect("classic document");
    BrowserlessRenderer::new()
        .execute_browserless(&BrowserlessExecutionJob {
            html,
            artifact_root: root.path().to_owned(),
            state,
            document_scripts: true,
            ..BrowserlessExecutionJob::default()
        })
        .expect("execute timer page")
        .output
}

fn evaluate(body: &str) -> Value {
    let script = format!(
        r#"document.body.id = 'result';
        (async () => {{ {body} }})().then(
            value => document.body.setAttribute('data-result', JSON.stringify({{ value }})),
            error => document.body.setAttribute('data-result', JSON.stringify({{ error: String(error) }})),
        );"#
    );
    let report = run(&script, json!({}));
    let result = tree_node_with_id(&report["tree"], "result").expect("document body");
    let serialized = result["attributes"]["data-result"]
        .as_str()
        .unwrap_or_else(|| panic!("{report}"));
    let mut outcome: Value = serde_json::from_str(serialized).expect("timer outcome");
    assert!(outcome.get("error").is_none(), "{outcome}");
    outcome["value"].take()
}

#[test]
fn text_handlers_use_the_page_global_environment_and_support_cancellation() {
    let result = evaluate(
        r#"
    const local = 'closure';
    globalThis.order = [];
    const ids = [
      setTimeout('order.push([typeof local, this === window, performance.now()]); var declared = 1; let lexical = 2;', 20),
      setTimeout(`order.push([declared, lexical, new Function('return typeof process')()])`, 30),
      setTimeout('order.push("cancelled")', 5),
      setTimeout(null), setTimeout({ toString: () => 'order.push("text")' }),
    ];
    clearTimeout(ids[2]);
    globalThis.left = 2;
    globalThis.interval = setInterval('order.push("tick"); if (--left === 0) clearInterval(interval)', 8);
    await new Promise((resolve) => setTimeout(resolve, 100));
    return { order, ids: ids.every((id) => id > 0), declared: window.declared };"#,
    );
    assert_eq!(
        result,
        json!({
            "order":["text","tick","tick",["undefined",true,20],[1,2,"undefined"]],
            "ids":true,
            "declared":1,
        })
    );
}

#[test]
fn text_handlers_report_invalid_scripts_and_stop_a_recurring_text_chain() {
    let report = run(
        r#"
    setTimeout('not a script', 1);
    setTimeout('import("node:fs").catch((error) => document.body.setAttribute("data-import", error.name))', 2);
    var turns = 0;
    function turn() { turns += 1; setTimeout('turn()', 1000); }
    turn();"#,
        json!({}),
    );
    let errors = report["errors"].as_array().expect("document errors");
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0]["type"], "timer-error");
    assert_eq!(errors[0]["name"], "SyntaxError");
    let name = report["html"]
        .as_str()
        .and_then(|html| html.split_once("data-import=\""))
        .and_then(|(_, tail)| tail.split_once('"'))
        .expect("the import was rejected")
        .0;
    assert!(
        name.ends_with("Error") && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'),
        "{name}"
    );
    assert_eq!(report["settled"], true);
    assert!(report["timerDrain"]["fired"].as_u64().expect("fired") <= 512);
}

#[test]
fn text_handlers_of_a_child_frame_declare_names_in_that_frame() {
    assert_eq!(
        evaluate(
            r#"
    const { contentWindow: frame } = document.body.appendChild(document.createElement('iframe'));
    frame.setTimeout('var inFrame = this === window && window !== parent', 1);
    await new Promise((resolve) => setTimeout(resolve, 5));
    return [frame.inFrame, typeof inFrame];"#
        ),
        json!([true, "undefined"])
    );
}

fn step(name: &str, ms: u32) -> String {
    format!("setTimeout(() => {{ document.body.dataset.step = '{name}'; }}, {ms});")
}

fn check_shown(script: &str, mode: &str, id: &str, step: &str) {
    let report = run(script, json!({"executionTime":{"selection":"shown"}}));
    let states = &report["timeStates"];
    assert_eq!(states["shown"], mode, "{script}");
    assert_eq!(states["selection"]["id"], id, "{script}");
    assert_eq!(states.get("selectionError"), Some(&Value::Null));
    assert!(
        report["html"]
            .as_str()
            .expect("document")
            .contains(&format!("data-step=\"{step}\"")),
        "{script}"
    );
}

#[test]
fn the_shown_page_follows_last_change_rest_or_settle() {
    let first = step("first", 0);
    let update =
        |ms: u32| format!("setInterval(() => {{ document.body.dataset.step += 'x'; }}, {ms});");
    check_shown(&first, "last-change", "settle", "first");
    check_shown(
        &format!("{first}{}{}", step("second", 2000), step("last", 4000)),
        "last-change",
        "t4000",
        "last",
    );
    check_shown(
        &format!("{first}{}", update(3000)),
        "settled",
        "settle",
        "first",
    );
    check_shown(
        &format!("{first}{}{}", step("last", 900), update(60_000)),
        "rest",
        "t900",
        "last",
    );
    check_shown(
        &format!("{first}{}", update(60_000)),
        "settled",
        "settle",
        "first",
    );
}

#[test]
fn an_unsettled_page_keeps_its_final_document_without_a_selection() {
    let report = run(
        "let n = 0; setInterval(() => { document.body.dataset.step = 'n' + n++; }, 100);",
        json!({"executionTime":{"selection":"shown"}}),
    );
    let states = &report["timeStates"];
    assert!(states.get("shown").is_none());
    assert!(
        states
            .get("selection")
            .and_then(|selection| selection.get("id"))
            .is_none()
    );
    assert_eq!(states.get("selectionError"), Some(&Value::Null));
    assert!(
        report["html"]
            .as_str()
            .expect("document")
            .contains("data-step=\"n99\"")
    );
}

#[test]
fn repeated_passes_do_not_extend_the_deadline_of_a_shown_picture() {
    let report = run(
        "let n = 0; setInterval(() => document.body.dataset.tick = ++n, 101);",
        json!({"executionTime":{"selection":"shown"}}),
    );
    assert_eq!(report["timerDrain"]["virtualNow"], 10000);
    assert_eq!(report["settle"]["pendingTimers"], 1);
    assert_eq!(report["timeStates"]["beyondHorizon"], true);
    assert!(
        report["html"]
            .as_str()
            .expect("html")
            .contains("data-tick=\"99\"")
    );
}

#[test]
fn a_shown_picture_keeps_the_quiet_gap_before_a_distant_chain() {
    let report = run(
        "function poll(){ document.body.dataset.late = 'yes'; setTimeout(poll, 30000); } setTimeout(poll, 30000);",
        json!({"executionTime":{"selection":"shown"}}),
    );
    assert_eq!(report["settle"]["virtualTime"], 500);
    assert_eq!(report["timeStates"]["beyondHorizon"], true);
    assert_eq!(report["timerDrain"]["fired"], 0);
    assert!(!report["html"].as_str().expect("html").contains("data-late"));
}
