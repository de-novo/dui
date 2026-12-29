//! Reviewed evidence and the rules that keep changed or private files out of it.
mod canvas;
pub(crate) mod fixture;
mod overview;
mod pack;
mod prepare;

use crate::{Result, catalog, repository, site};
use serde_json::{Value, json};

fn refused<T>(result: Result<T>, reason: &str) {
    let error = result.err().expect("refusal").to_string();
    assert!(error.contains(reason), "{error:?} lacks {reason:?}");
}

/// A copy of an object with some fields replaced.
fn with(base: &Value, change: &Value) -> Value {
    let mut copy = base.clone();
    for (key, value) in change.as_object().expect("change") {
        copy[key] = value.clone();
    }
    copy
}

fn entries() -> Vec<Value> {
    let file = repository().join("scripts/showcase-projects.json");
    let catalog: Value = crate::files::json(&file).expect("catalog");
    catalog["projects"].as_array().expect("projects").clone()
}

#[test]
fn the_catalog_rejects_duplicate_invalid_and_escaping_pins() {
    let entries = entries();
    assert_eq!(
        catalog::parse(entries.clone().into())
            .expect("reviewed catalog")
            .len(),
        entries.len()
    );
    let sample = &entries[0];
    let repo = sample["repo"].as_str().expect("repo");
    for change in [
        json!({"repo": format!("{repo}/other")}),
        json!({"commit": "main"}),
        json!({"licenseSha256": "0"}),
        json!({"license": "GPL-3.0"}),
        json!({"licenseFile": "../LICENSE"}),
        json!({"key": "../other"}),
        json!({"key": "-other"}),
        json!({"port": 80}),
        json!({"port": 65536}),
        json!({"name": " "}),
        json!({"subdir": "apps/../escape"}),
        json!({"staticSubdir": "/tmp/demo"}),
        json!({"staticSubdir": "."}),
        json!({"kind": "server"}),
        json!({"route": "//example.invalid/"}),
        json!({"route": "/\\example.invalid"}),
        json!({"route": "/a b"}),
        json!({"install": ["anything"]}),
        json!({"install": ["npm", ""]}),
        json!({"build": []}),
        json!({"build": [[]]}),
        json!({"buildEnv": {"PATH": "/tmp"}}),
        json!({"buildEnv": {"VITE_": "1"}}),
        json!({"buildEnv": {"VITE_MODE": 1}}),
        json!({"localStorage": {"user": 1}}),
        json!({"unknown": true}),
        json!({"canvasSha256": null, "chartCount": 0}),
        json!({"canvasSha256": null, "chartCount": 1.5}),
        json!({"canvasSha256": null, "chartCount": 9}),
    ] {
        refused(catalog::parse(json!([with(sample, &change)])), "Invalid");
    }
    let archived = entries
        .iter()
        .find(|entry| entry.get("archive").is_some())
        .expect("archived project");
    for archive in [
        json!({"kind": "server", "maxRoutes": 1}),
        json!({"kind": "static-build", "maxRoutes": 0}),
        json!({"kind": "static-build", "maxRoutes": 1, "startPath": "page"}),
        json!({"kind": "static-build", "maxRoutes": 2, "modelRoutes": ["/"]}),
        json!({"kind": "static-build", "maxRoutes": 2, "modelRoutes": ["/", "/"]}),
    ] {
        let entry = with(archived, &json!({"archive": archive}));
        refused(catalog::parse(json!([entry])), "Invalid");
    }
    let other = json!({"canvasSha256": null, "chartCount": 8});
    catalog::parse(json!([with(sample, &other)])).expect("eight charts");
    for change in [json!({"port": 12340}), json!({"key": "other"})] {
        refused(
            catalog::parse(json!([sample, with(sample, &change)])),
            "duplicate",
        );
    }
    refused(catalog::parse(json!([])), "Missing");
}

#[test]
fn the_published_gallery_matches_the_catalog() {
    site::run(&["--check".to_owned()]).expect("current gallery");
}

#[test]
fn a_command_that_writes_refuses_unexpected_values_before_it_starts() {
    let directory = tempfile::tempdir().expect("directory");
    let out = directory.path().join("out");
    let path = out.to_str().expect("path");
    let common = ["--projects", "missing", "--out", path, "coreui-charts"];
    type Command = fn(&[String]) -> Result;
    let cases: [(Command, &[&str]); 7] = [
        (crate::pack::run, &["--input", "missing"]),
        (crate::pack::run, &["--install", path]),
        (crate::pack::run, &["--check", "--install", path]),
        (crate::canvas::run, &["--capture", "--only", "excalidraw"]),
        (crate::reference::run, &["--capture"]),
        (
            crate::reconstruct::run,
            &["--capture", "--reference", "missing"],
        ),
        (crate::site::run, &["--check"]),
    ];
    for (run, options) in cases {
        // Only the options that the command knows, so that the stray value is what it refuses.
        let args = if options == ["--check"] {
            vec!["--check", "coreui-charts"]
        } else if options.contains(&"--install") {
            [options, &["coreui-charts"]].concat()
        } else {
            [options, &common[..]].concat()
        };
        let args: Vec<_> = args.into_iter().map(ToOwned::to_owned).collect();
        let error = run(&args).expect_err("refusal").to_string();
        assert_eq!(error, crate::USAGE, "{args:?}");
        assert!(!out.exists(), "{args:?}");
    }
}
