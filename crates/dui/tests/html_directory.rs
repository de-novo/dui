//! The directory scope is part of the archived map, including after restart.
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

#[test]
fn direct_only_archives_the_selected_level_and_preserves_the_default() {
    let dir = tempfile::tempdir().expect("fixture");
    let project = dir.path().join("site");
    let home = dir.path().join("home");
    fs::create_dir_all(project.join("section/sub")).expect("folders");
    fs::create_dir(&home).expect("home");
    for path in [
        "index.html",
        "section/index.html",
        "section/sub/nested.html",
    ] {
        fs::write(
            project.join(path),
            "<html><head><title>Page</title></head><body><main>Content</main></body></html>",
        )
        .expect("document");
    }
    let map = |args: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_dui"))
            .current_dir(&project)
            .env("HOME", &home)
            .env("USERPROFILE", &home)
            .env("DUI_OFFLINE", "1")
            .arg("map")
            .args(args)
            .output()
            .expect("map");
        let report = serde_json::from_slice::<Value>(&output.stdout).expect("report");
        (output.status.code(), report)
    };
    let (status, direct) = map(&[".", "--html-dir", "section", "--direct-only"]);
    assert_eq!(status, Some(0), "{direct}");
    assert_eq!(direct["browser"], Value::Null);
    assert_eq!(direct["sourceEntries"], json!(["section/index.html"]));
    assert_eq!(direct["screenDiscovery"]["htmlDirectory"], "section");
    assert_eq!(direct["screenDiscovery"]["htmlDirectoryScope"], "direct");
    let out = Path::new(direct["output"].as_str().expect("run"));
    for file in ["graph.json", "report.json"] {
        let stored: Value =
            serde_json::from_slice(&fs::read(out.join(file)).expect("read")).expect("archive");
        assert_eq!(stored["sourceEntries"], direct["sourceEntries"]);
        assert_eq!(stored["screenDiscovery"], direct["screenDiscovery"]);
    }
    let (status, recursive) = map(&["--html-dir", "section"]);
    assert_eq!(status, Some(0), "{recursive}");
    assert_eq!(
        recursive["sourceEntries"],
        json!(["section/index.html", "section/sub/nested.html"])
    );
    assert!(
        recursive["screenDiscovery"]
            .get("htmlDirectoryScope")
            .is_none()
    );
    let (status, root) = map(&["--html-dir", ".", "--direct-only"]);
    assert_eq!(status, Some(0), "{root}");
    assert_eq!(root["sourceEntries"], json!(["index.html"]));
    for args in [
        &["--direct-only"][..],
        &["--html-dir", ".", "--direct-only", "--capture"],
        &["--entry", "index.html", "--direct-only"],
        &["--html-dir", ".", "--direct-only", "--direct-only"],
    ] {
        assert_eq!(map(args).0, Some(2), "{args:?}");
    }
    assert!(!project.join(".dui").exists());
}
