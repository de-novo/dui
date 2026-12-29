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

/// Runs every mode with stray values, a missing value and each option of the other modes.
#[test]
fn a_contradictory_command_is_refused_before_it_writes() {
    type Command = fn(&[String]) -> Result;
    let directory = tempfile::tempdir().expect("directory");
    let path = |name: &str| directory.path().join(name).display().to_string();
    let pack = repository().join("fixtures/showcase");
    let (canvas, comparison) = (
        pack.join("excalidraw").display().to_string(),
        pack.join("coreui-charts").display().to_string(),
    );
    let out = path("out");
    let refuse = |run: Command, args: &[&str]| {
        let args: Vec<_> = args.iter().map(ToString::to_string).collect();
        let error = run(&args).expect_err("refusal").to_string();
        assert_eq!(error, crate::USAGE, "{args:?}");
        assert_eq!(
            directory.path().read_dir().expect("directory").count(),
            0,
            "{args:?} wrote"
        );
    };
    let options = |names: &[&'static str]| -> Vec<Vec<String>> {
        names
            .iter()
            .map(|name| match *name {
                "capture" | "check" => vec![format!("--{name}")],
                "only" => vec!["--only".into(), "coreui-charts".into()],
                "accept-tracked-diff" => vec!["--accept-tracked-diff".into(), "0".repeat(64)],
                _ => vec![format!("--{name}"), out.clone()],
            })
            .collect()
    };
    let write = ["--projects", &out, "--out", &out];
    let captured = [&["--capture", "--only", "excalidraw"], &write[..]].concat();
    let packed = [&["--input", &out], &write[..]].concat();
    // A valid mode, then the options that belong to the other modes of the same command.
    let modes: [(Command, Vec<&str>, Vec<Vec<String>>); 6] = [
        (crate::canvas::run, captured, options(&["check", "install"])),
        (
            crate::canvas::run,
            vec!["--check", "excalidraw", &canvas],
            options(&["install", "projects", "out", "only"]),
        ),
        (
            crate::canvas::run,
            vec!["--install", &out, "excalidraw", &canvas],
            options(&["check", "projects", "out", "only"]),
        ),
        (
            crate::pack::run,
            vec!["--check", "coreui-charts", &comparison],
            options(&[
                "install",
                "projects",
                "input",
                "out",
                "only",
                "accept-tracked-diff",
            ]),
        ),
        (
            crate::pack::run,
            vec!["--install", &out],
            options(&["check", "projects", "input", "out", "accept-tracked-diff"]),
        ),
        (crate::pack::run, packed, options(&["check", "install"])),
    ];
    for (run, valid, others) in &modes {
        refuse(*run, &[&valid[..], &["stray"]].concat());
        for other in others {
            let other: Vec<_> = other.iter().map(String::as_str).collect();
            refuse(*run, &[&other[..], valid].concat());
        }
    }
    for args in [
        &["--check", "excalidraw"][..],
        &["excalidraw", &canvas],
        &[],
    ] {
        refuse(crate::canvas::run, args);
    }
    refuse(crate::pack::run, &["--check", "coreui-charts"]);
    let capture = [&["--capture"], &write[..], &["stray"]].concat();
    refuse(crate::reference::run, &capture);
    refuse(
        crate::reconstruct::run,
        &[&["--reference", &out], &capture[..]].concat(),
    );
    refuse(crate::reference::run, &write);
    refuse(crate::site::run, &["--check", "stray"]);
    for modes in [
        &[][..],
        &["--verify-only", "--build"],
        &["--checkout", "--rebuild"],
    ] {
        refuse(crate::prepare::run, &[&["--root", &out], modes].concat());
    }
}
