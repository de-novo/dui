//! What dui remembers about opening a screen, and what a save makes of it.

use crate::redirect_edges::write_observed_redirect_fixture;
use crate::route_fixture::{compiler_session_read, patch_session_model};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

/// An application with a login that draws `text`. Its routes are behind the hash, unless
/// `reads_the_path`.
fn application(key: &str, text: &str, reads_the_path: bool) -> String {
    let route = if reads_the_path {
        "location.pathname"
    } else {
        "location.hash.slice(1)"
    };
    let login = if reads_the_path { "/login" } else { "#/login" };
    format!(
        "addEventListener('popstate', () => {{}});
         const account = localStorage.getItem('{key}');
         if (account === null) history.replaceState(null, '', '{login}');
         const main = document.createElement('main');
         main.textContent = '{text} at ' + ({route} || 'the start page');
         document.body.replaceChildren(main);"
    )
}

pub(crate) struct App {
    directory: tempfile::TempDir,
}

impl App {
    pub(crate) fn new(script: &str) -> Self {
        let routes = [("/admin", "Admin"), ("/login", "Login")];
        Self::with(script, &routes, json!({"default":{}}))
    }

    pub(crate) fn with(script: &str, routes: &[(&str, &str)], states: Value) -> Self {
        let directory = tempfile::tempdir().expect("fixture");
        write_observed_redirect_fixture(directory.path(), script, routes, states);
        let app = Self { directory };
        let read = |key: &str, id: &str| {
            let mut read = compiler_session_read(json!(key), json!({"kind":"string"}));
            read["id"] = json!(id);
            read
        };
        let reads = json!([read("account", "a"), read("tenant", "b")]);
        patch_session_model(app.root(), reads, json!([]));
        app
    }

    pub(crate) fn root(&self) -> &Path {
        self.directory.path()
    }

    pub(crate) fn save(&self, script: &str) {
        fs::write(self.root().join("project/dist/main.js"), script).expect("built script");
    }

    /// The execution of `/admin` in `state` and the text of its expanded model.
    pub(crate) fn show(&self, state: Option<&str>) -> (Value, String) {
        self.show_route("/admin", state)
    }

    pub(crate) fn show_route(&self, route: &str, state: Option<&str>) -> (Value, String) {
        let out = self.root().join("out.json");
        let mut command = Command::new(env!("CARGO_BIN_EXE_dui"));
        command
            .env("HOME", self.root().join("home"))
            .arg("expand")
            .arg(self.root().join("model/source-model.json"))
            .args([
                "--screen",
                &format!("route:{route}"),
                "--width",
                "1440",
                "--height",
                "920",
            ])
            .arg("--execute")
            .arg("--execution-report")
            .arg(self.root().join("report.json"))
            .arg("--out")
            .arg(&out);
        if let Some(state) = state {
            command.args(["--state", state]);
        }
        let output = command.output().expect("dui expand runs");
        let report: Value = serde_json::from_slice(&output.stdout).expect("report");
        let expanded = fs::read_to_string(&out).expect("expanded");
        (report["execution"].clone(), expanded)
    }

    /// What dui keeps for the next execution under this name, in the folder of any version.
    pub(crate) fn kept(&self, name: &str) -> Vec<PathBuf> {
        let inside = |folder: PathBuf| {
            let entries = fs::read_dir(folder).into_iter().flatten().flatten();
            entries.map(|entry| entry.path())
        };
        let versions = inside(self.root().join("home/.dui/cache").join(name));
        versions.flat_map(inside).collect()
    }
}

#[test]
fn after_a_save_a_screen_opens_with_what_the_last_run_learned() {
    let app = App::new(&application("account", "First", false));
    let (execution, expanded) = app.show(None);
    assert_eq!(execution["status"], "executed", "{execution}");
    assert!(expanded.contains("First at /admin"), "{expanded}");
    let [entry] = &app.kept("screen-openings")[..] else {
        panic!("one entry for one screen");
    };
    // A mark that only an execution that starts from the entry can show.
    let text = fs::read_to_string(entry).expect("entry");
    fs::write(entry, text.replace("dui.local", "remembered.local")).expect("entry");
    app.save(&application("account", "Second", false));
    let (execution, expanded) = app.show(None);
    assert!(expanded.contains("Second at /admin"), "{expanded}");
    let session = &execution["evidence"]["authenticatedSession"];
    let settled = "https://remembered.local/#/login";
    assert_eq!(session["defaultSettledUrl"], settled, "{execution}");
    assert_eq!(session["keys"]["storage"], json!(["account"]));
    assert_eq!(
        execution["evidence"]["sessionStates"],
        json!(["default@session"])
    );
}

#[test]
fn what_an_application_no_longer_does_is_found_out_again() {
    for (saved, keys) in [
        (application("tenant", "Second", false), json!(["tenant"])),
        (application("account", "Second", true), json!(["account"])),
    ] {
        let app = App::new(&application("account", "First", false));
        assert_eq!(app.show(None).0["status"], "executed");
        app.save(&saved);
        let (execution, expanded) = app.show(None);
        assert!(expanded.contains("Second at /admin"), "{expanded}");
        let session = &execution["evidence"]["authenticatedSession"];
        assert_eq!(session["keys"]["storage"], keys, "{execution}");
    }
    let app = App::new(&application("account", "First", false));
    assert_eq!(app.show(None).0["status"], "executed");
    // A sample that the application still looks for and no longer needs changes nothing.
    app.save(&application("account", "Open", false).replace("account === null", "false"));
    let (execution, expanded) = app.show(None);
    assert!(expanded.contains("Open at /admin"), "{expanded}");
    assert_eq!(execution["status"], "executed", "{execution}");
}

#[test]
fn the_page_without_a_session_opens_at_once_too() {
    let app = App::new(&application("account", "First", false));
    let (_, expanded) = app.show(Some("default"));
    assert!(expanded.contains("First at /login"), "{expanded}");
    assert_eq!(app.kept("screen-openings").len(), 1);
    app.save(&application("account", "Second", false));
    let (execution, expanded) = app.show(Some("default"));
    assert!(expanded.contains("Second at /login"), "{expanded}");
    assert_eq!(
        execution["evidence"]["sessionStates"],
        json!(["default@session"])
    );
}
