use super::{isolated, prepare::prepare};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

#[test]
fn actions_outputs_stay_with_the_driver() {
    let command = isolated("dui", Path::new("/capture"));
    let variables = command
        .get_envs()
        .collect::<std::collections::BTreeMap<_, _>>();
    assert_eq!(
        variables.get(std::ffi::OsStr::new("HOME")),
        Some(&Some(std::ffi::OsStr::new("/capture")))
    );
    for key in [
        "GITHUB_ENV",
        "GITHUB_PATH",
        "GITHUB_OUTPUT",
        "GITHUB_STATE",
        "GITHUB_STEP_SUMMARY",
    ] {
        assert_eq!(variables.get(std::ffi::OsStr::new(key)), Some(&None));
    }
}

fn package(project: &Path, build: &str) {
    let manifest = json!({"name": "fixture", "scripts": {"build": build}});
    let lock = json!({"name":"fixture","lockfileVersion":3,"packages":{"":{"name":"fixture"}}});
    fs::write(project.join("package.json"), manifest.to_string()).expect("package");
    fs::write(project.join("package-lock.json"), lock.to_string()).expect("lock");
}

#[test]
fn npm_follows_the_selected_command() {
    let dir = tempfile::tempdir().expect("project");
    let stage = tempfile::tempdir().expect("stage");
    let project = dir.path();
    let select = || prepare(project, "app", stage.path(), Path::new("unused"));
    let profile = project.join("dui.capture.json");
    let command = json!({"command":["example"]});
    let manifest = project.join("dui.json");
    assert_eq!(select().expect("static"), None);
    fs::write(&manifest, command.to_string()).expect("manifest");
    package(project, "git init -q built");
    assert_eq!(select().expect("command"), None);
    assert!(project.join("built/.git").exists());
    fs::remove_dir_all(project.join("built")).expect("clear");
    for spec in [
        json!({"host":"static"}),
        json!({"command":["example"],"url":"http://127.0.0.1:5012"}),
    ] {
        fs::write(&profile, spec.to_string()).expect("override");
        assert_eq!(select().expect("profile").as_ref(), Some(&profile));
        assert!(!project.join("built").exists());
    }
    fs::write(&manifest, r#"{"host":"static"}"#).expect("manifest");
    fs::write(&profile, command.to_string()).expect("override");
    package(project, "git rev-parse --verify refs/heads/absent");
    assert!(
        select()
            .expect_err("failed build")
            .contains("npm run build")
    );
    fs::write(project.join("package.json"), "{}").expect("no build");
    assert_eq!(select().expect("optional build"), Some(profile));
    assert!(!project.join("built").exists());
}

#[test]
fn workspace_uses_only_indexed_inputs_and_the_same_four_routes() {
    let repo = tempfile::tempdir().expect("repo");
    let stage = tempfile::tempdir().expect("stage");
    let app = "adapters/render-gpui/fixtures/workspace";
    let project = repo.path().join(app);
    fs::create_dir_all(&project).expect("project");
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .current_dir(repo.path())
            .args(args)
            .output()
            .expect("git");
        assert!(out.status.success(), "{out:?}");
        out.stdout
    };
    git(&["init", "-q"]);
    package(&project, "git init -q built");
    fs::write(project.join("input file"), "tracked").expect("input");
    git(&["add", "."]);
    fs::write(project.join("input file"), "local edit").expect("edit");
    fs::write(project.join("local-only"), "untracked").expect("local");
    let before = git(&["status", "--porcelain"]);
    let selected = prepare(&project, app, stage.path(), Path::new("host"))
        .expect("isolated build")
        .expect("profile");
    let spec: Value = serde_json::from_slice(&fs::read(selected).expect("read")).expect("parse");
    assert_eq!(spec["widths"], json!([390, 1440]));
    assert_eq!(
        spec["scenarios"],
        json!([
            {"path":"/overview"},{"path":"/orders"},{"path":"/orders/detail"},{"path":"/settings"}
        ])
    );
    let copy = stage.path().join("client").join(app);
    assert_eq!(spec["command"], json!(["host", "--serve", copy]));
    assert_eq!(
        fs::read_to_string(copy.join("input file")).expect("staged"),
        "tracked"
    );
    assert!(!copy.join("local-only").exists());
    assert!(copy.join("built/.git").is_dir());
    assert_eq!(git(&["status", "--porcelain"]), before);
}

#[test]
fn summary_write_failure_preserves_a_confirmed_regression() {
    let dir = tempfile::tempdir().expect("directory, not a file");
    let publish = |code| {
        let report = super::Report {
            code,
            markdown: "evidence".into(),
        };
        super::publish(report, Some(dir.path().as_os_str().to_owned()), true)
    };
    assert_eq!(publish(5), 5);
    assert_eq!(publish(0), 2);
    assert_eq!(publish(2), 2);
}
