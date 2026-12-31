//! Runs the first screen of a built app on jsdom and on the DOM in Rust, and lists what differs.
use crate::Result;
use serde_json::Value;
use std::{fs, path::Path, process::Command};

/// These differ between any two runs.
const MEASURED: &[&str] = &["/metrics", "/memory"];
/// The bundle of jsdom looks for this file, which only a synchronous request over the network needs.
const UNUSED: &str = "xhr-sync-worker.js";

/// The result of the page in `app/index.html` on the document that the switch selects.
fn page(app: &Path, switch: &str) -> Result<Value> {
    let build = Command::new(env!("CARGO"))
        .args(["build", "--locked", "-p", "dui-render-browserless"])
        .arg("--message-format=json-render-diagnostics")
        .env("DUI_RUST_DOM", switch)
        .stderr(std::process::Stdio::inherit())
        .output()?;
    let folder = String::from_utf8(build.stdout)?
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|entry| entry["reason"] == "build-script-executed")
        .filter_map(|entry| entry["out_dir"].as_str().map(str::to_owned))
        .find(|folder| Path::new(folder).join("browserless-worker.js").is_file())
        .ok_or("the document worker did not build")?;
    let own = tempfile::tempdir()?;
    let [worker, state, out] =
        ["worker.mjs", "state.json", "result.json"].map(|n| own.path().join(n));
    fs::copy(Path::new(&folder).join("browserless-worker.js"), &worker)?;
    fs::write(own.path().join(UNUSED), "")?;
    fs::write(&state, "{}")?;
    let run = Command::new("node")
        .args([
            "--experimental-vm-modules",
            "--disable-warning=ExperimentalWarning",
        ])
        .arg(&worker)
        .arg("--html")
        .arg(app.join("index.html"))
        .arg("--root")
        .arg(app)
        .arg("--out")
        .arg(&out)
        .arg("--state-json")
        .arg(&state)
        .args([
            "--base-url",
            "https://app.test/",
            "--width",
            "1440",
            "--height",
            "920",
        ])
        .args(["--heap-cap-bytes", "700000000", "--document-scripts"])
        .args(["--caller", &std::process::id().to_string()])
        .output()?;
    if !run.status.success() {
        return Err(String::from_utf8_lossy(&run.stderr).into());
    }
    Ok(serde_json::from_slice(&fs::read(out)?)?)
}

/// One line for each value that is not the same.
fn differences(place: &str, jsdom: &Value, rust: &Value, found: &mut Vec<String>) {
    if jsdom == rust || MEASURED.contains(&place) {
        return;
    }
    match (jsdom, rust) {
        (Value::Object(one), Value::Object(other)) => {
            let own = other.keys().filter(|key| !one.contains_key(*key));
            for key in one.keys().chain(own) {
                differences(&format!("{place}/{key}"), &jsdom[key], &rust[key], found);
            }
        }
        (Value::Array(one), Value::Array(other)) => {
            for at in 0..one.len().max(other.len()) {
                differences(&format!("{place}/{at}"), &jsdom[at], &rust[at], found);
            }
        }
        _ => found.push(format!(
            "{place}: {jsdom} on jsdom, {rust} on the Rust DOM\n"
        )),
    }
}

/// One line for each API that the page used and that is missing.
fn marks(document: &str, result: &Value, found: &mut Vec<String>) {
    let page = &result["settledUrl"];
    let mut add = |name: &Value, by: &Value| {
        found.push(format!(
            "not supported on {document}: {name}, used by {by} on {page}\n"
        ));
    };
    for api in result["usedMissingApis"].as_array().into_iter().flatten() {
        add(&api["name"], &api["by"]);
    }
    for canvas in result["canvases"].as_array().into_iter().flatten() {
        let kinds = canvas["unsupportedContextRequests"].as_array();
        for kind in kinds
            .into_iter()
            .flatten()
            .filter(|_| canvas["connected"] == true)
        {
            add(kind, &canvas["xpath"]);
        }
    }
}

/// Fails if anything differs but time and memory, or if the page used a missing API.
pub fn run(app: &Path) -> Result<String> {
    let app = app.canonicalize()?;
    let (jsdom, rust) = (page(&app, "0")?, page(&app, "1")?);
    let mut found = Vec::new();
    differences("", &jsdom, &rust, &mut found);
    marks("jsdom", &jsdom, &mut found);
    marks("the Rust DOM", &rust, &mut found);
    if found.is_empty() {
        return Ok("the results are the same but for time and memory\n".into());
    }
    Err(found.concat().into())
}

#[test]
fn a_difference_is_named_by_its_place() {
    let [one, other] = [
        r#"{"memory":1,"tree":[{"a":1},{"b":2}],"gone":true}"#,
        r#"{"memory":2,"tree":[{"a":1},{"b":3}]}"#,
    ]
    .map(|text| serde_json::from_str(text).expect("JSON"));
    let mut found = Vec::new();
    differences("", &one, &other, &mut found);
    found.sort();
    assert_eq!(
        found,
        [
            "/gone: true on jsdom, null on the Rust DOM\n",
            "/tree/1/b: 2 on jsdom, 3 on the Rust DOM\n"
        ]
    );
}

#[test]
fn a_missing_api_that_a_page_used_is_named_with_its_page() {
    let result = serde_json::json!({"settledUrl": "https://app.test/map",
        "missingBrowserApis": ["Asked"], "usedMissingApis": [{"name": "Used", "by": "app.js:1:2"}],
        "canvases": [{"connected": true, "xpath": "/canvas", "unsupportedContextRequests": ["webgl"]}]});
    let mut found = Vec::new();
    marks("jsdom", &result, &mut found);
    assert_eq!(
        found,
        [
            "not supported on jsdom: \"Used\", used by \"app.js:1:2\" on \"https://app.test/map\"\n",
            "not supported on jsdom: \"webgl\", used by \"/canvas\" on \"https://app.test/map\"\n"
        ]
    );
}
