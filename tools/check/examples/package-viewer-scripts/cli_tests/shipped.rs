//! Exercise the produced files with the CLI and its independent worker.
use super::{Fixture, PAGE, URL, digest};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::Value;
use sha2::{Digest, Sha384};
use std::{fs, path::Path, process::Command};

fn json(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).expect("read JSON")).expect("decode JSON")
}

fn button_text(node: &Value) -> Option<&str> {
    if node["props"]["id"]["value"] == "tab" {
        return node["children"][0]["parts"][0]["value"].as_str();
    }
    node["children"].as_array()?.iter().find_map(button_text)
}

#[test]
#[ignore = "set DUI_BIN to a built dui CLI with the browserless worker"]
fn executed_document_rechecks_the_offline_package() {
    let bin = std::env::var_os("DUI_BIN").expect("set DUI_BIN to the built CLI");
    let bin = Path::new(&bin).canonicalize().expect("dui binary");
    let fixture = Fixture::new();
    let root = fixture.root.path();
    let code = b"window.order+=document.currentScript.src.endsWith('?v=1')?'B':'wrong'";
    fs::write(fixture.capture("body"), code).expect("captured body");
    let sri = STANDARD.encode(Sha384::digest(code));
    let html = format!(
        r#"<!doctype html><html><head><title>Offline fixture</title>
<template><div><script src="https://unused.invalid/ignored.js"></script></div></template>
</head><body>
<button id="tab">Static</button>
<script>window.order='A'</script>
<script src="{URL}" crossorigin="anonymous" integrity="sha384-{sri}"></script>
<script src="./site.js"></script></body></html>"#
    );
    let page = root.join("index.html");
    fs::write(&page, html.as_bytes()).expect("page");
    fs::write(
        root.join("site.js"),
        "document.querySelector('#tab').textContent=window.order+'C'",
    )
    .expect("local script");
    let result = fixture.run(&[(PAGE, &page)]);
    assert!(result.status.success(), "{result:?}");
    let home = tempfile::tempdir().expect("empty home");
    let cli = || {
        let mut command = Command::new(&bin);
        command
            .current_dir(root)
            .env("HOME", home.path())
            .env("USERPROFILE", home.path())
            .arg("--offline");
        command
    };
    let mapped = cli()
        .args(["map", ".", "--html-dir", ".", "--direct-only"])
        .output()
        .expect("map");
    assert!(mapped.status.success(), "{mapped:?}");
    let map: Value = serde_json::from_slice(&mapped.stdout).expect("map result");
    assert!(map["browser"].is_null());
    let model = Path::new(map["output"].as_str().expect("run path")).join("source-model.json");
    fs::write(root.join("inputs.json"), r#"{"version":1,"defaultState":"default","states":{"default":{"slots":{},"expressions":{}}}}"#).expect("inputs");
    let expand = |label: &str, expected: &str| {
        let report_path = root.join(format!("{label}.report.json"));
        let screen_path = root.join(format!("{label}.screen.json"));
        let output = cli()
            .arg("expand")
            .arg(&model)
            .args([
                "--component",
                "index.html#document",
                "--inputs",
                "inputs.json",
                "--width",
                "390",
                "--height",
                "844",
                "--execute",
                "--execution-report",
            ])
            .arg(&report_path)
            .arg("--out")
            .arg(&screen_path)
            .output()
            .expect("expand");
        let result: Value = serde_json::from_slice(&output.stdout).expect("expansion result");
        assert_eq!(result["execution"]["status"], expected, "{result}");
        if expected == "executed" {
            assert!(output.status.success(), "{output:?}");
            let screen = json(&screen_path);
            assert_eq!(button_text(&screen["components"][0]["root"]), Some("ABC"));
            let report = json(&report_path);
            assert!(
                report["network"]["answered"]
                    .as_array()
                    .expect("answered requests")
                    .iter()
                    .any(|entry| entry["source"] == "recorded-script"
                        && entry["url"] == URL
                        && entry["sha256"] == digest(code))
            );
        } else {
            assert!(
                result["execution"]["reason"]
                    .as_str()
                    .is_some_and(|message| message.contains("offline document script package"))
            );
        }
        screen_path
    };
    let first = fs::read(expand("original", "executed")).expect("executed screen");
    let body = fixture.output.join(format!("{}.js", digest(code)));
    fs::write(&body, vec![b' '; code.len()]).expect("change body");
    expand("corrupt-body", "execution-failed");
    fs::write(&body, code).expect("restore body");
    assert_eq!(
        first,
        fs::read(expand("restored-body", "executed")).expect("restored screen")
    );
    let manifest = fixture
        .output
        .join(format!("{}.json", digest(html.as_bytes())));
    let binding = fs::read(&manifest).expect("document binding");
    fs::write(&manifest, "{}").expect("remove binding");
    expand("missing-binding", "execution-failed");
    fs::write(&manifest, binding).expect("restore binding");
    assert_eq!(
        first,
        fs::read(expand("restored-binding", "executed")).expect("restored screen")
    );
}
