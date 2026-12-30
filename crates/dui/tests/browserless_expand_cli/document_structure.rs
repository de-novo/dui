//! The pages of `fixtures/document-structure`. Each isolates one precondition of running a built
//! document. The `document-structure` example of `dui-check` compares the same pages with Chrome.

use super::html_inputs::map;
use serde_json::Value;
use std::{fs, path::Path, process::Command};

/// What each page shows after its scripts, as Chrome has it, or why the page stays static.
const PAGES: [(&str, Result<[&str; 3], &str>); 10] = [
    (
        "charset-first",
        Ok(["order: ", "state: loading", "folder: /"]),
    ),
    (
        "tags-left-out",
        Ok(["order: ", "state: loading", "folder: /"]),
    ),
    (
        "repeated-tags",
        Ok(["order: ", "state: loading", "folder: /"]),
    ),
    (
        "base-first",
        Ok(["order: ", "state: loading", "folder: /shared/"]),
    ),
    // The first script finds nothing of what stands behind it, the second one the `base`.
    (
        "base-after-script",
        Ok(["folder: /", "script: /site.js", "script: /shared/site.js"]),
    ),
    (
        "script-inside",
        Ok([
            "order: head without body: true",
            "state: loading",
            "script: /site.js",
        ]),
    ),
    (
        "script-order",
        Ok(["order: head, body", "state: interactive", "folder: /"]),
    ),
    (
        "head-only",
        Err("the static document has no shipped body markup"),
    ),
    ("cut-short", Err("cannot parse HTML document completely")),
    ("repeated-src", Err("cannot parse HTML document completely")),
];

#[test]
fn each_page_of_the_document_structure_app_runs_or_says_why_not() {
    let site = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/document-structure");
    let site = site.canonicalize().expect("fixture");
    let home = tempfile::tempdir().expect("home");
    let mapped = map(&site, home.path(), &[], 0);
    let model = Path::new(mapped["output"].as_str().expect("map")).join("source-model.json");
    for (page, expected) in PAGES {
        for (width, height) in [("390", "844"), ("1440", "920")] {
            let name = format!("{page} {width}x{height}");
            let report = home.path().join("report.json");
            let output = Command::new(env!("CARGO_BIN_EXE_dui"))
                .env("HOME", home.path())
                .args(["--offline", "expand"])
                .arg(&model)
                .args(["--component", &format!("{page}.html#document")])
                .args(["--execute", "--execute-root"])
                .arg(&site)
                .args(["--width", width, "--height", height, "--out"])
                .arg(home.path().join("out.json"))
                .arg("--execution-report")
                .arg(&report)
                .output()
                .expect("dui expand runs");
            let answer: Value = serde_json::from_slice(&output.stdout).expect("response");
            let execution = &answer["execution"];
            match expected {
                Ok(lines) => {
                    assert_eq!(execution["status"], "executed", "{name}: {execution}");
                    let report = fs::read(&report).expect("report");
                    let report: Value = serde_json::from_slice(&report).expect("report");
                    let html = report["html"].as_str().expect("document");
                    assert!(html.contains("Three open orders"), "{name}: {html}");
                    for line in lines {
                        assert!(
                            html.contains(&format!("{line}\n")),
                            "{name}: {line}: {html}"
                        );
                    }
                }
                Err(reason) => {
                    assert_ne!(execution["status"], "executed", "{name}");
                    let said = execution["reason"].as_str().unwrap_or_default();
                    assert!(said.contains(reason), "{name}: {execution}");
                }
            }
        }
    }
}
