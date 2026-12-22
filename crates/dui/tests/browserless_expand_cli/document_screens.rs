//! Screens whose component is a document.

use crate::document_fixture::{run_document_app_expand, write_document_app_fixture};
use crate::expanded::{expanded_text_by_id, report_json};
use crate::fixture::{run_expand, write_fixture};
use serde_json::Value;
use std::{fs, process::Command};

#[test]
fn document_screen_uses_the_mapped_member_not_a_competing_workspace_shell() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    let html = r#"<!doctype html><html><head><script type="module" src="/assets/index.js"></script></head><body><div id="app"></div></body></html>"#;
    write_document_app_fixture(
        root,
        html,
        html,
        "const h = document.createElement('h1'); h.textContent = 'Wrong workspace'; document.querySelector('#app').append(h);",
        &[],
    );
    let project = root.join("doc-app");
    let member = project.join("packages/site/output");
    fs::create_dir_all(member.join("assets")).expect("member");
    fs::write(member.join("index.html"), html).expect("html");
    fs::write(
        member.join("assets/index.js"),
        "const h = document.createElement('h1'); h.textContent = 'Selected member'; document.querySelector('#app').append(h);",
    )
    .expect("member module");
    let out = root.join("expanded.json");
    let expand = |app: &str| {
        fs::write(
            root.join("doc-model/snapshot.json"),
            serde_json::json!({"projectRoot":project,"app":app}).to_string(),
        )
        .expect("snapshot");
        let result = Command::new(env!("CARGO_BIN_EXE_dui"))
            .arg("expand")
            .arg(root.join("doc-model/source-model.json"))
            .args(["--component", "index.html#document", "--execute", "--out"])
            .arg(&out)
            .output()
            .expect("expand");
        serde_json::from_slice::<Value>(&result.stdout).expect("report")
    };
    let report = expand("packages/site/output");
    assert_eq!(report["execution"]["status"], "executed", "{report}");
    let text = fs::read_to_string(&out).expect("model");
    assert!(text.contains("Selected member") && !text.contains("Wrong workspace"));
    for invalid in ["packages/missing", "../doc-app", "/tmp", "packages/../dist"] {
        let report = expand(invalid);
        assert_eq!(
            report["execution"]["status"], "execution-failed",
            "{report}"
        );
        assert!(
            report["execution"]["reason"]
                .as_str()
                .expect("reason")
                .contains("mapped app directory")
        );
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(project.join("dist"), project.join("link")).expect("link");
        assert_eq!(expand("link")["execution"]["status"], "execution-failed");
    }
    let (explicit, _) = run_document_app_expand(root, "index.html#document", &out, &[]);
    assert_eq!(explicit["execution"]["status"], "executed", "{explicit}");
    assert!(
        fs::read_to_string(&out)
            .expect("override")
            .contains("Wrong workspace")
    );
}

#[test]
fn document_screen_empty_shell_client_mount_is_accepted() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_document_app_fixture(
        directory.path(),
        r#"<!doctype html><html lang="en"><head><title>App</title></head><body><div id="app"></div><script type="module" src="/src/main.js"></script></body></html>"#,
        r#"<!doctype html><html lang="en"><head><title>App</title><script type="module" src="/assets/index.js"></script></head><body><div id="app"></div></body></html>"#,
        r#"
const host = document.getElementById('app');
const shell = document.createElement('div');
shell.id = 'mounted-app';
const heading = document.createElement('h1');
heading.textContent = 'Mounted document app';
shell.appendChild(heading);
host.appendChild(shell);
"#,
        &[],
    );
    let out = directory.path().join("doc-empty-mount.json");
    let (response, stderr) =
        run_document_app_expand(directory.path(), "index.html#document", &out, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let expanded = fs::read_to_string(&out).expect("expanded json");
    assert_eq!(
        expanded_text_by_id(&expanded, "index.html#document", "mounted-app").as_deref(),
        Some("Mounted document app"),
        "{expanded}"
    );
}

#[test]
fn document_screen_replaced_placeholder_mount_is_accepted() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_document_app_fixture(
        directory.path(),
        r#"<!doctype html><html lang="en"><head><title>App</title></head><body><div id="app"><div class="loading">Booting</div></div><script type="module" src="/src/main.js"></script></body></html>"#,
        r#"<!doctype html><html lang="en"><head><title>App</title><script type="module" src="/assets/index.js"></script></head><body><div id="app"><div class="loading">Booting</div></div></body></html>"#,
        r#"
const host = document.getElementById('app');
const main = document.createElement('main');
main.id = 'replaced-app';
main.textContent = 'Replaced placeholder content';
host.replaceChildren(main);
"#,
        &[],
    );
    let out = directory.path().join("doc-replaced-mount.json");
    let report_path = directory.path().join("doc-replaced-report.json");
    let (response, stderr) = run_document_app_expand(
        directory.path(),
        "index.html#document",
        &out,
        &[
            "--execution-report",
            report_path.to_str().expect("report path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let expanded = fs::read_to_string(&out).expect("expanded json");
    assert_eq!(
        expanded_text_by_id(&expanded, "index.html#document", "replaced-app").as_deref(),
        Some("Replaced placeholder content"),
        "{expanded}"
    );
    assert!(!expanded.contains("Booting"), "{expanded}");
    let report = report_json(&report_path);
    assert_eq!(report["mount"]["initialShellMarkupReplaced"], true);
    assert_eq!(
        report["mount"]["addedElements"][0]["parentInitialMarkupReplaced"],
        true
    );
}

#[test]
fn document_screen_prerendered_hydrated_shell_with_boot_data_is_accepted() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_document_app_fixture(
        directory.path(),
        r#"<!doctype html><html lang="en"><head><title>App</title></head><body><div id="app"></div><script type="module" src="/src/main.js"></script></body></html>"#,
        r#"<!doctype html><html lang="en"><head><title>App</title><script type="module" src="/assets/index.js"></script></head><body><div id="app"><header>Prerendered</header><main><p id="hydrated-text">Initial</p></main><script type="application/json" id="prerender-data">{"ready":true}</script></div></body></html>"#,
        r#"
const target = document.getElementById('hydrated-text');
if (target && target.firstChild) {
  target.firstChild.data = 'Hydrated in place';
}
"#,
        &[],
    );
    let out = directory.path().join("doc-hydrated.json");
    let (response, stderr) =
        run_document_app_expand(directory.path(), "index.html#document", &out, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let expanded = fs::read_to_string(&out).expect("expanded json");
    assert_eq!(
        expanded_text_by_id(&expanded, "index.html#document", "hydrated-text").as_deref(),
        Some("Hydrated in place"),
        "{expanded}"
    );
}

#[test]
fn document_screen_mismatched_shell_document_rejects_with_execution_proof_missing() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_document_app_fixture(
        directory.path(),
        r#"<!doctype html><html lang="en"><head><title>Home</title></head><body><a href="./about.html">About</a><div id="app"></div><script type="module" src="/src/main.js"></script></body></html>"#,
        r#"<!doctype html><html lang="en"><head><title>Home</title><script type="module" src="/assets/index.js"></script></head><body><div id="app"></div></body></html>"#,
        r#"
const host = document.getElementById('app');
const div = document.createElement('div');
div.textContent = 'Home shell content';
host.appendChild(div);
"#,
        &[(
            "about.html",
            r#"<!doctype html><html lang="en"><head><title>About</title></head><body><div id="app"></div><script type="module" src="/src/main.js"></script></body></html>"#,
        )],
    );
    let out = directory.path().join("doc-mismatch.json");
    let (response, stderr) =
        run_document_app_expand(directory.path(), "about.html#document", &out, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "execution-failed",
        "{response}"
    );
    assert!(
        response["execution"]["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("execution-proof-missing")),
        "{response}"
    );
}

#[test]
fn document_screen_login_gate_redirect_rejects_with_execution_proof_missing() {
    for (name, script) in [
        (
            "history-redirect",
            r#"
window.history.replaceState(null, '', '/login');
const host = document.getElementById('app');
const form = document.createElement('form');
form.textContent = 'Sign in';
host.appendChild(form);
"#,
        ),
        (
            "hash-redirect",
            r#"
window.location.hash = '#/login';
const host = document.getElementById('app');
const form = document.createElement('form');
form.textContent = 'Sign in';
host.appendChild(form);
"#,
        ),
    ] {
        let directory = tempfile::tempdir().expect("tempdir");
        write_document_app_fixture(
            directory.path(),
            r#"<!doctype html><html lang="en"><head><title>App</title></head><body><div id="app"></div><script type="module" src="/src/main.js"></script></body></html>"#,
            r#"<!doctype html><html lang="en"><head><title>App</title><script type="module" src="/assets/index.js"></script></head><body><div id="app"></div></body></html>"#,
            script,
            &[],
        );
        let out = directory.path().join(format!("doc-{name}.json"));
        let (response, stderr) =
            run_document_app_expand(directory.path(), "index.html#document", &out, &[]);
        assert_eq!(response["status"], "ok", "{name}: {stderr} {response}");
        assert_eq!(
            response["execution"]["status"], "execution-failed",
            "{name}: {response}"
        );
        assert!(
            response["execution"]["reason"]
                .as_str()
                .is_some_and(|reason| reason.contains("execution-proof-missing")),
            "{name}: {response}"
        );
    }
}

#[test]
fn non_document_screen_login_gate_placeholder_replacement_rejects_with_execution_proof_missing() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const root = document.getElementById('root');
const gate = document.createElement('div');
gate.className = 'auth-gate';
const form = document.createElement('form');
form.textContent = 'Sign in required';
gate.appendChild(form);
root.replaceChildren(gate);
"#,
    );
    fs::write(
        directory.path().join("project/dist/index.html"),
        r#"<!doctype html><html><head><title>fixture</title></head><body><div id="root"><div class="loader">Loading</div></div><script type="module" src="/assets/index.js"></script></body></html>"#,
    )
    .expect("shell with loader placeholder");
    let out = directory.path().join("login-gate-replacement.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "execution-failed",
        "{response}"
    );
    assert!(
        response["execution"]["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("execution-proof-missing")),
        "{response}"
    );
}
