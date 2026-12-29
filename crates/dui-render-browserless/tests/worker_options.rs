//! Read the actual Node entry with the same process arguments as a worker.
//! Keep expectations independent of the generated Wasm option table.
use serde_json::{Value, json};
use std::{
    env,
    process::{Command, Output},
    time::Instant,
};

fn read(args: &[&str]) -> Output {
    run("console.log(JSON.stringify(options));", args)
}

fn run(script: &str, args: &[&str]) -> Output {
    let import =
        r#"import * as options from "../../adapters/browserless-execute/host/options.mts";"#;
    Command::new("node")
        .args(["--input-type=module", "--eval"])
        .arg(format!("{import}{script}"))
        .args(["--", "worker.mjs"])
        .args(args)
        .output()
        .expect("read document worker arguments")
}

#[track_caller]
fn options(args: &[&str]) -> Value {
    let before = Instant::now();
    let output = read(args);
    let elapsed_ms = before.elapsed().as_secs_f64() * 1000.;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut parsed: Value = serde_json::from_slice(&output.stdout).expect("worker options");
    let started = parsed["started"].as_f64().expect("process clock");
    assert!((0.0..=elapsed_ms).contains(&started));
    parsed.as_object_mut().expect("options").remove("started");
    parsed
}

#[test]
fn defaults_use_the_document_directory_and_the_real_caller() {
    let cwd = env::current_dir().expect("crate root");
    assert_eq!(
        options(&["--html", "folder/index.html"]),
        json!({
            "htmlPath": "folder/index.html", "root": cwd.join("folder"),
            "out": cwd.join("browserless-dom.json"), "baseUrl": "https://dui.local/",
            "width": 1440, "height": 920, "fixedNow": 1_735_689_600_000u64,
            "seed": 0x762762, "heapCapBytes": 0, "callerProcess": std::process::id(),
            "projectRoot": null, "documentScriptsMode": false, "followMode": false,
            "liveResizeEnabled": false, "readsCaller": false, "servedMode": false, "shellClassicScriptsMode": false
        })
    );
}

#[test]
fn followed_page_uses_the_served_entry_and_keeps_the_opening_error_path() {
    let cwd = env::current_dir().expect("crate root");
    let loaded = options(&[
        "--html",
        "main/index.html",
        "--served-address",
        "127.0.0.1",
        "--module",
        "local.js",
        "--follow",
        "--base-url",
        "http://localhost:8123/",
        "--opened-with",
        "error path.json",
        "--state-json",
        "replay.json",
        "--project-root",
        "project",
        "--document-scripts",
        "--root",
        "public",
        "--out",
        "result.json",
        "--bootstrap-js",
        "script.js",
        "--measurements",
        "layout.json",
        "--probe-global",
        "record",
        "--resize-measurement",
        "--caller",
        "123",
        "--width",
        "390",
        "--height",
        "844",
        "--heap-cap-bytes",
        "4096",
        "--seed",
        "-1",
        "--fixed-now",
        "0",
        "--served",
    ]);
    assert_eq!(
        loaded,
        json!({
            "htmlPath": "main/index.html", "root": cwd.join("public"), "out": cwd.join("result.json"),
            "baseUrl": "http://localhost:8123/", "servedAddress":"127.0.0.1", "servedMode":true,
            "openedWithPath":"error path.json", "projectRoot": cwd.join("project"),
            "statePath":"replay.json", "bootstrapPath":"script.js", "measurementsPath":"layout.json",
            "probeGlobalName":"record", "documentScriptsMode":true, "shellClassicScriptsMode":true,
            "followMode":true, "liveResizeEnabled":false, "readsCaller":true, "callerProcess":123, "width":390, "height":844,
            "fixedNow":0, "seed":-1, "heapCapBytes":4096
        })
    );
}

/// A followed page opens with the measurements of the execution before it. Only what it
/// measures afterwards is laid out by the caller. A page that does not stay open is asked at once.
#[test]
fn a_followed_page_asks_for_layouts_only_after_it_opened() {
    for (args, opening, open) in [
        (&["--follow", "--resize-measurement"][..], false, true),
        (&["--follow"], false, false),
        (&["--resize-measurement"], true, true),
    ] {
        let script = "const opening = options.liveResizeEnabled;
            const asks = options.askForLayouts();
            console.log(JSON.stringify([opening, asks, options.liveResizeEnabled]));";
        let output = run(script, &[&["--html", "index.html"], args].concat());
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let told: Value = serde_json::from_slice(&output.stdout).expect("what the page asks");
        assert_eq!(told, json!([opening, open, open]), "{args:?}");
    }
}

#[test]
fn first_occurrence_and_empty_or_missing_values_remain_distinct() {
    let cwd = env::current_dir().expect("crate root");
    let parsed = options(&[
        "--html",
        "built/문서🙂.html",
        "--html",
        "ignored",
        "--root",
        "",
        "--base-url",
        "",
        "--project-root",
        "",
        "--served-mode",
        "--unknown",
        "--followed",
        "--module",
        "app.js",
        "--shell-classic-scripts",
        "--width",
        "0x190",
        "--width",
        "3",
        "--heap-cap-bytes",
        "Infinity",
        "--caller",
        "0",
        "--height",
        "-40",
        "--seed",
        "invalid",
        "--fixed-now",
        "",
        "--opened-with",
    ]);
    assert_eq!(parsed["htmlPath"], "built/문서🙂.html");
    assert_eq!(parsed["root"], json!(cwd));
    assert_eq!(parsed["projectRoot"], Value::Null);
    assert_eq!(parsed["baseUrl"], "");
    assert_eq!(parsed["entryOverride"], "app.js");
    assert_eq!(parsed["shellClassicScriptsMode"], true);
    assert_eq!(parsed["servedMode"], false);
    assert_eq!(parsed["followMode"], false);
    assert_eq!(parsed["width"], 400);
    assert_eq!(parsed["height"], 920);
    assert_eq!(parsed["heapCapBytes"], 0);
    assert_eq!(parsed["callerProcess"], std::process::id());
    assert_eq!(parsed.get("seed"), Some(&Value::Null));
    assert_eq!(parsed["fixedNow"], 0);
    assert!(parsed.get("openedWithPath").is_none());
}

#[test]
fn a_missing_html_value_preserves_the_usage_error() {
    for args in [&[][..], &["--html"], &["--html", ""]] {
        let got = read(args);
        assert_eq!(got.status.code(), Some(2));
        assert!(got.stdout.is_empty());
        assert_eq!(
            String::from_utf8_lossy(&got.stderr).trim(),
            "usage: execute-browserless.mjs --html index.html --root DIR [--module assets/x.js] [--state-json state.json] [--bootstrap-js bootstrap.js] --out dom.json"
        );
    }
}
