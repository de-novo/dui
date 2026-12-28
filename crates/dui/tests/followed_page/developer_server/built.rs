//! The actual map and serve entry points, with no development server.
use super::{Card, PATIENCE, Viewer, card, is_current};
use serde_json::{Value, json};
use std::{
    fs, thread,
    time::{Duration, Instant},
};

const HTML: &str = r#"<!doctype html><html><head><title>Account</title></head>
<body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
const CLIENT: &str = r#"
const main = document.querySelector('main');
const label = document.createElement('label');
label.textContent = 'Account ' + localStorage.getItem('account');
const input = document.createElement('input');
input.type = 'text';
input.id = 'identifier';
label.appendChild(input);
main.appendChild(label);
const size = document.createElement('p');
size.textContent = `Built viewport ${innerWidth} x ${innerHeight}`;
main.appendChild(size);
"#;

fn built_document(options: &[&str], client: &str) -> Viewer {
    let inputs = json!({"sourceInputs": {
        "defaultState": "guest",
        "states": {
            "guest": {"execution":{"storage":{"account":"Guest"}}},
            "member": {"execution":{"storage":{"account":"Ada"}}}
        }
    }});
    Viewer::mapped(
        None,
        &[
            ("dui.json", &inputs.to_string()),
            ("index.html", HTML),
            ("dist/index.html", HTML),
            ("dist/assets/index.js", client),
        ],
        options,
    )
}

const MOBILE: &str = "width=390&height=844";
const DESKTOP: &str = "width=1440&height=920";

fn poll(viewer: &Viewer, query: &str) -> Value {
    viewer.get(&format!(
        "/api/live?run={}&screen=route%3A%2F&{query}",
        viewer.run
    ))
}

fn root_screen(answer: &Value) -> &Value {
    answer["screens"]
        .as_array()
        .expect("screens")
        .iter()
        .find(|screen| screen["screen"] == "route:/")
        .unwrap_or_else(|| panic!("missing root screen: {answer}"))
}

fn terminal(viewer: &Viewer, query: &str) -> Card {
    let started = Instant::now();
    let mut answer = poll(viewer, query);
    loop {
        let shown = card(root_screen(&answer));
        if shown.condition != "loading" {
            return shown;
        }
        assert!(shown.picture.is_none());
        assert!(started.elapsed() < PATIENCE, "built picture: {shown:?}");
        let since = answer["revision"].as_u64().expect("revision");
        answer = poll(viewer, &format!("{query}&since={since}"));
        if answer["revision"] == since {
            assert_eq!(answer["screens"], json!([]));
            thread::sleep(Duration::from_millis(20));
            answer = poll(viewer, query);
        }
    }
}

#[test]
fn a_built_document_publishes_its_executed_picture_without_a_server() {
    let viewer = built_document(&[], CLIENT);
    assert_eq!(viewer.get("/archive/runs.json")[0]["builtExecution"], true);
    let path = viewer.folder.join("source-model.json");
    let saved = fs::read(&path).expect("mapped shell");
    let shell: Value = serde_json::from_slice(&saved).expect("static model");
    assert!(!shell["components"].to_string().contains("Built viewport"));
    let first = poll(&viewer, MOBILE);
    assert_eq!(root_screen(&first)["condition"], "loading");
    assert!(root_screen(&first)["picture"].is_null());
    let shown = terminal(&viewer, MOBILE);
    assert!(is_current(&shown) && shown.picture.is_some(), "{shown:?}");
    let model = viewer.picture(&shown);
    for text in ["identifier", "Account Guest", "Built viewport 390 x 844"] {
        assert!(model.contains(text), "missing {text}: {model}");
    }
    let next = poll(&viewer, MOBILE);
    assert_ne!(first["revision"], next["revision"]);
    assert_eq!(card(root_screen(&next)).picture, shown.picture);
    assert!(root_screen(&next)["picture"]["modelRevision"].is_u64());
    assert_eq!(saved, fs::read(path).expect("still a static archive"));
}

#[test]
fn a_built_document_keeps_viewports_and_states_separate() {
    let viewer = built_document(&[], CLIENT);
    let guest = terminal(&viewer, &format!("{MOBILE}&state=guest"));
    let member = terminal(&viewer, &format!("{MOBILE}&state=member"));
    let desktop = terminal(&viewer, &format!("{DESKTOP}&state=member"));
    assert_ne!(guest.picture, member.picture);
    assert_ne!(desktop.picture, member.picture);
    for (shown, name, size) in [
        (&member, "Ada", "390 x 844"),
        (&desktop, "Ada", "1440 x 920"),
        (&guest, "Guest", "390 x 844"),
    ] {
        let model = viewer.picture(shown);
        assert!(model.contains(&format!("Account {name}")), "{model}");
        assert!(model.contains(&format!("Built viewport {size}")), "{model}");
    }
    assert_eq!(
        terminal(&viewer, &format!("{MOBILE}&state=guest")).picture,
        guest.picture
    );
}

#[test]
fn a_linked_run_executes_its_own_build_instead_of_the_primary_checkout() {
    use std::process::Command;
    let directory = tempfile::tempdir().expect("home");
    let primary = directory.path().join("primary");
    let linked = directory.path().join("project");
    fs::create_dir(&primary).expect("primary");
    let git = |args: &[&str]| {
        let result = Command::new("git")
            .current_dir(&primary)
            .args([
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=fixture@example.org",
            ])
            .args(args)
            .output()
            .expect("run git");
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
    };
    git(&["init", "--quiet"]);
    git(&[
        "commit",
        "--allow-empty",
        "--no-gpg-sign",
        "-s",
        "-m",
        "test: create fixture",
    ]);
    git(&[
        "worktree",
        "add",
        "--detach",
        linked.to_str().expect("path"),
        "HEAD",
    ]);
    for (root, marker) in [(&primary, "Primary"), (&linked, "Linked")] {
        fs::create_dir_all(root.join("dist/assets")).expect("assets");
        fs::write(root.join("index.html"), HTML).expect("source");
        fs::write(root.join("dist/index.html"), HTML).expect("shell");
        fs::write(
            root.join("dist/assets/index.js"),
            CLIENT.replace("Account", marker),
        )
        .expect("distinct client");
    }
    let viewer = Viewer::from_project(directory, None, &[], false);
    let shown = terminal(&viewer, MOBILE);
    assert!(is_current(&shown), "{shown:?}");
    let picture = viewer.picture(&shown);
    assert!(
        picture.contains("Linked"),
        "wrong build, primary = {}",
        picture.contains("Primary")
    );
    assert!(!picture.contains("Primary"));

    // Git retains the administrative entry until it prunes missing links.
    // The detached directory, its files and the old model are still present.
    let number = shown.picture.expect("linked result");
    fs::remove_file(linked.join(".git")).expect("unlink the worktree");
    assert_eq!(
        viewer.get(&format!("/api/live/model?number={number}"))["reason"],
        "picture-replaced"
    );
    assert_ne!(viewer.get("/archive/runs.json")[0]["builtExecution"], true);
    assert!(card(root_screen(&poll(&viewer, MOBILE))).picture.is_none());
}

#[test]
fn a_built_document_stays_static_with_no_execute() {
    let viewer = built_document(&["--no-execute"], CLIENT);
    let shown = card(root_screen(&poll(&viewer, MOBILE)));
    assert!(is_current(&shown), "{shown:?}");
    assert_eq!(shown.picture, None);
    assert_ne!(viewer.get("/archive/runs.json")[0]["builtExecution"], true);
}

#[test]
fn a_built_document_reports_a_failed_client_without_replacing_the_preview() {
    let viewer = built_document(&[], "throw new Error('unavailable');");
    let shown = terminal(&viewer, MOBILE);
    assert_eq!(shown.condition, "failed", "{shown:?}");
    assert!(!shown.reason.is_empty());
    assert_eq!(shown.picture, None);
}

#[test]
fn a_newer_build_retires_the_old_picture_until_the_run_is_mapped_again() {
    let viewer = built_document(&[], CLIENT);
    let first = terminal(&viewer, MOBILE);
    let old = first.picture.expect("first execution");
    let client = viewer.directory.path().join("project/dist/assets/index.js");
    for next in [
        "throw new Error('incomplete client');",
        &CLIENT.replace("Account ", "Restored "),
    ] {
        fs::write(&client, next).expect("replace the build");
        let stale = terminal(&viewer, MOBILE);
        assert_eq!(stale.condition, "unbuilt", "{stale:?}");
        assert!(stale.picture.is_none());
        assert!(stale.reason.contains("dui map"), "{stale:?}");
        assert_eq!(
            viewer.get(&format!("/api/live/model?number={old}"))["reason"],
            "picture-replaced"
        );
    }
}

#[test]
fn a_missing_checkout_retires_the_picture_and_a_restored_checkout_can_run() {
    let viewer = built_document(&[], CLIENT);
    let first = terminal(&viewer, MOBILE);
    let number = first.picture.expect("initial result");
    let project = viewer.directory.path().join("project");
    let away = viewer.directory.path().join("elsewhere");
    fs::rename(&project, &away).expect("move project");
    assert_eq!(
        viewer.get(&format!("/api/live/model?number={number}"))["reason"],
        "picture-replaced"
    );
    let missing = card(root_screen(&poll(&viewer, MOBILE)));
    assert_eq!(missing.condition, "unbuilt", "{missing:?}");
    assert!(missing.picture.is_none());
    assert!(missing.reason.contains("project"), "{missing:?}");
    fs::rename(away, project).expect("restore project");
    let restored = terminal(&viewer, MOBILE);
    assert!(is_current(&restored), "{restored:?}");
    assert!(viewer.picture(&restored).contains("Account Guest"));
}

#[test]
fn a_built_document_with_a_newer_source_retires_its_picture() {
    let viewer = built_document(&[], CLIENT);
    let shown = terminal(&viewer, MOBILE);
    let picture = shown.picture.expect("executed picture");
    let path = viewer.directory.path().join("project/index.html");
    fs::write(path, "<main>Needs a new build</main>").expect("save");
    let old = viewer.get(&format!("/api/live/model?number={picture}"));
    assert_eq!(old["reason"], "picture-replaced");
    let saved = card(root_screen(&poll(&viewer, MOBILE)));
    assert_eq!(saved.condition, "unbuilt", "{saved:?}");
    assert!(saved.picture.is_none());
}

#[test]
fn a_detached_archive_never_executes_even_if_its_project_is_still_available() {
    let viewer = Viewer::mapped_at(
        None,
        &[
            ("index.html", HTML),
            ("dist/index.html", HTML),
            ("dist/assets/index.js", CLIENT),
        ],
        &[],
        true,
    );
    let shown = card(root_screen(&poll(&viewer, MOBILE)));
    assert_eq!(shown.condition, "current");
    assert_eq!(shown.picture, None);
    assert_ne!(viewer.get("/archive/runs.json")[0]["builtExecution"], true);
    assert_eq!(
        viewer.get("/api/live/model?number=1")["reason"],
        "picture-replaced"
    );
}

#[test]
fn a_missing_build_or_unknown_state_keeps_the_static_model() {
    let missing = Viewer::mapped(None, &[("index.html", HTML)], &[]);
    let shown = terminal(&missing, MOBILE);
    assert_eq!(shown.condition, "failed", "{shown:?}");
    assert!(!shown.reason.is_empty());
    assert_eq!(shown.picture, None);
    let viewer = built_document(&[], CLIENT);
    let unknown = terminal(&viewer, &format!("{MOBILE}&state=absent"));
    assert_eq!(unknown.condition, "failed", "{unknown:?}");
    assert!(unknown.reason.contains("selected state"), "{unknown:?}");
    assert_eq!(unknown.picture, None);
}

#[test]
fn a_numbered_picture_expires_when_the_archived_inputs_change() {
    let viewer = built_document(&[], CLIENT);
    let shown = terminal(&viewer, MOBILE);
    let number = shown.picture.expect("executed picture");
    let input = viewer.folder.join("source-inputs.json");
    let mut inputs: Value =
        serde_json::from_slice(&fs::read(&input).expect("inputs")).expect("json");
    fs::write(&input, "{").expect("interrupt an input write");
    let broken = terminal(&viewer, MOBILE);
    assert_eq!(broken.condition, "failed", "{broken:?}");
    assert!(broken.picture.is_none());
    assert!(broken.reason.contains("sourceInputs"), "{broken:?}");
    assert_eq!(
        viewer.get(&format!("/api/live/model?number={number}"))["reason"],
        "picture-replaced"
    );
    inputs["states"]["guest"]["execution"]["storage"]["account"] = json!("Updated");
    fs::write(input, inputs.to_string()).expect("update the fixture");
    let old = viewer.get(&format!("/api/live/model?number={number}"));
    assert_eq!(old["reason"], "picture-replaced");
    let updated = terminal(&viewer, MOBILE);
    assert!(is_current(&updated), "{updated:?}");
    assert!(updated.picture.expect("new execution") > number);
    assert!(viewer.picture(&updated).contains("Account Updated"));
}
