//! Exercise the same document worker as the original network tests, keeping
//! observations from the page separate from the worker's request report.
use serde_json::{Value, json};
use std::fs;
use std::{path::Path, process::Command};
mod fetch;
#[cfg(unix)]
mod served;
mod shared;
mod storage;
mod xhr;
fn run(script: &str, state: Value, files: &[(&str, &[u8])]) -> Value {
    let site = tempfile::tempdir().expect("document root");
    let html = site.path().join("index.html");
    fs::write(
        &html,
        format!("<!doctype html><html><body><p>first</p><script>{script}</script></body></html>"),
    )
    .expect("page");
    for (name, data) in files {
        fs::write(site.path().join(name), data).expect("local artifact");
    }
    // Preserve runWorker's entry point and flags. In particular it does not
    // force a collection between creating a Request and aborting its signal.
    let input = site.path().join("state.json");
    let output = site.path().join("out.json");
    fs::write(&input, state.to_string()).expect("selected state");
    let worker =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../adapters/browserless-execute/worker.mjs");
    let child = Command::new("node")
        .env("TZ", "UTC")
        .env("LC_ALL", "en_US.UTF-8")
        .arg("--experimental-vm-modules")
        .arg(worker)
        .arg("--html")
        .arg(html)
        .arg("--document-scripts")
        .arg("--root")
        .arg(site.path())
        .arg("--state-json")
        .arg(input)
        .arg("--out")
        .arg(&output)
        .output()
        .expect("run document worker");
    assert!(
        child.status.success(),
        "{}",
        String::from_utf8_lossy(&child.stderr)
    );
    let result: Value =
        serde_json::from_slice(&fs::read(output).expect("worker report")).expect("report JSON");
    assert_eq!(
        result["completedWithoutFatalError"], true,
        "{}",
        result["errors"]
    );
    result
}
fn observed(result: &Value) -> Option<Value> {
    result["tree"]["children"][1]["attributes"]["data-result"]
        .as_str()
        .map(|s| serde_json::from_str(s).expect("result JSON"))
}
fn evaluate(script: &str, state: Value, files: &[(&str, &[u8])]) -> Value {
    let result = run(
        &format!(
            "(async()=>{{{script}}})().then(value=>document.body.dataset.result=JSON.stringify(value));"
        ),
        state,
        files,
    );
    observed(&result)
        .unwrap_or_else(|| panic!("no result in {}: {}", result["html"], result["errors"]))
}
fn count(report: &Value, kind: &str) -> usize {
    report["network"][kind]
        .as_array()
        .expect("request records")
        .len()
}
