//! Missing modules and errors while rendering.

use crate::fixture::{run_expand, write_fixture};
use serde_json::Value;
use std::fs;

#[test]
fn missing_module_roles_come_from_the_loader_and_keep_static_fallback() {
    for (label, script, role) in [
        ("entry", "", Some("entry")),
        ("mounted-entry", "", Some("entry")),
        ("import", "import './absent.js';", Some("dependency")),
        (
            "dynamic",
            "await import(new URL('./absent.js', import.meta.url));",
            Some("dependency"),
        ),
        ("inline", "import './absent.js';", Some("dependency")),
        ("async", "void import('./absent.js');", Some("dependency")),
        (
            "rethrow",
            "try { await import('./absent.js'); } catch (e) { e.message = 'private path'; e.missingModule = 'entry'; throw e; }",
            Some("dependency"),
        ),
        (
            "application",
            "throw Object.assign(new Error('module not found: /private (from entry)'), {phase: 'module-load', missingModule: 'entry'});",
            None,
        ),
    ] {
        let dir = tempfile::tempdir().expect("tempdir");
        write_fixture(dir.path(), script);
        let build = dir.path().join("project/dist");
        let mut args = vec!["--execute"];
        if matches!(label, "entry" | "mounted-entry") {
            fs::remove_file(build.join("assets/index.js")).expect("remove only the fixture entry");
        }
        if label == "mounted-entry" {
            args.extend(["--execute-asset-prefix", "/static/"]);
            let shell = build.join("index.html");
            let html = fs::read_to_string(&shell).expect("fixture html");
            fs::write(
                shell,
                html.replace("/assets/index.js", "/static/assets/index.js"),
            )
            .expect("mount");
        }
        if label == "inline" {
            let shell = build.join("index.html");
            let html = fs::read_to_string(&shell).expect("fixture html");
            fs::write(
                shell,
                html.replace(" src=\"/assets/index.js\">", &format!(">{script}")),
            )
            .expect("inline");
        }
        let out = dir.path().join("out.json");
        let (result, stderr) = run_expand(dir.path(), &out, &args);
        let execution = &result["execution"];
        assert_eq!(
            execution["status"], "execution-failed",
            "{label} {stderr} {execution}"
        );
        assert_eq!(
            execution["fallback"], "static-labelled",
            "{label} {execution}"
        );
        let evidence = &execution["evidence"];
        let expected_code = if label == "async" {
            "execution-runtime-error"
        } else {
            "execution-module-error"
        };
        assert_eq!(evidence["code"], expected_code, "{label} {execution}");
        let error = &evidence["error"];
        assert_eq!(error["missingModule"].as_str(), role, "{label} {error}");
        if role.is_some() {
            assert_eq!(error["phase"], "module-load");
            assert!(error.get("stack").is_none());
            let reason = execution["reason"].as_str().expect("failure");
            assert!(reason.contains("compiled output"), "{label} {reason}");
            for private in [
                "private path",
                "absent.js",
                "index.js",
                "assets/",
                "://",
                dir.path().to_str().expect("path"),
            ] {
                assert!(
                    !reason.contains(private) && !error.to_string().contains(private),
                    "{label} {execution}"
                );
            }
        } else {
            assert!(error.get("phase").is_none(), "{error}");
        }
    }
}

#[cfg(unix)]
#[test]
fn missing_module_does_not_follow_a_directory_link_to_diagnose_absence() {
    let dir = tempfile::tempdir().expect("fixture");
    write_fixture(dir.path(), "import './linked/unknown.js';");
    let elsewhere = dir.path().join("outside");
    fs::create_dir(&elsewhere).expect("sibling");
    std::os::unix::fs::symlink(&elsewhere, dir.path().join("project/dist/assets/linked"))
        .expect("fixture link");
    let (result, _) = run_expand(dir.path(), &dir.path().join("out.json"), &["--execute"]);
    let execution = &result["execution"];
    assert_eq!(execution["status"], "execution-failed", "{execution}");
    let error = &execution["evidence"]["error"];
    assert_eq!(error["phase"], "module-load", "{execution}");
    assert!(error.get("missingModule").is_none(), "{error}");
    assert!(
        !execution["reason"]
            .as_str()
            .expect("reason")
            .contains("unknown.js")
    );
}

#[test]
fn a_failing_entry_returns_structured_failure_with_partial_dom_and_static_fallback() {
    let cases = [(
        "sync-module",
        "execution-module-error",
        r#"
const root = document.getElementById('root');
const main = document.createElement('main');
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const p = document.createElement('p');
p.id = 'partial-heading';
p.textContent = 'Partial before sync failure';
main.appendChild(p);
root.appendChild(main);
throw new TypeError('sync module render failure');
"#,
        "sync module render failure",
        "Partial before sync failure",
    )];

    for (label, expected_code, script, expected_message, expected_partial_text) in cases {
        let directory = tempfile::tempdir().expect("tempdir");
        write_fixture(directory.path(), script);
        let out = directory.path().join(format!("{label}.json"));
        let report_path = directory.path().join(format!("{label}-report.json"));
        let (response, stderr) = run_expand(
            directory.path(),
            &out,
            &[
                "--execute",
                "--execution-report",
                report_path.to_str().expect("report path"),
            ],
        );
        assert_eq!(response["status"], "ok", "{label}: {stderr} {response}");
        assert_eq!(
            response["execution"]["status"], "execution-failed",
            "{label}: {response}"
        );
        assert_eq!(
            response["execution"]["fallback"], "static-labelled",
            "{label}: {response}"
        );
        let reason = response["execution"]["reason"]
            .as_str()
            .expect("failure reason");
        assert!(
            reason.starts_with(expected_code) && reason.contains(expected_message),
            "{label}: unexpected reason: {reason}"
        );
        assert!(
            !reason.contains("worker exited"),
            "{label}: worker must not crash: {reason}"
        );

        let evidence = &response["execution"]["evidence"];
        assert_eq!(evidence["code"], expected_code, "{label}: {evidence}");
        assert_eq!(
            evidence["error"]["name"], "TypeError",
            "{label}: {evidence}"
        );
        assert_eq!(
            evidence["error"]["message"], expected_message,
            "{label}: {evidence}"
        );
        assert!(
            evidence["error"]["stack"]
                .as_str()
                .is_some_and(|stack| stack.contains(expected_message)),
            "{label}: missing stack in evidence: {evidence}"
        );
        assert!(
            evidence["missingBrowserApis"].is_array(),
            "{label}: missingBrowserApis must be an array: {evidence}"
        );
        assert!(
            evidence["partialDom"]["elementCount"]
                .as_u64()
                .is_some_and(|count| count > 0),
            "{label}: expected partial DOM elementCount > 0: {evidence}"
        );
        assert_eq!(
            evidence["partialDom"]["clientMounted"], true,
            "{label}: {evidence}"
        );

        let report: Value = serde_json::from_slice(
            &fs::read(&report_path).expect("structured failure execution report"),
        )
        .expect("report json");
        assert_eq!(
            report["completedWithoutFatalError"], false,
            "{label}: {report}"
        );
        assert_eq!(
            report["failure"]["code"], expected_code,
            "{label}: {report}"
        );
        assert_eq!(
            report["failure"]["error"]["message"], expected_message,
            "{label}: {report}"
        );
        assert!(
            report["failure"]["error"]["stack"]
                .as_str()
                .is_some_and(|stack| stack.contains(expected_message)),
            "{label}: missing stack in report: {report}"
        );
        assert!(report["missingBrowserApis"].is_array(), "{label}: {report}");
        assert!(
            report["html"]
                .as_str()
                .is_some_and(|html| html.contains(expected_partial_text)),
            "{label}: report must carry partially settled DOM"
        );

        let expanded = fs::read_to_string(&out).expect("fallback expanded model");
        assert!(
            expanded.contains("static expansion used as the labelled fallback"),
            "{label}: static fallback diagnostic missing"
        );
    }
}

/// A browser keeps the page that is drawn when something fails later.
#[test]
fn an_error_after_the_page_is_drawn_does_not_end_it() {
    for fault in [
        "Promise.reject(new TypeError('no label'));",
        "setTimeout(() => { throw new TypeError('no label'); }, 50);",
        "main.onclick = () => { throw new TypeError('no label'); }; main.click();",
    ] {
        let page = format!(
            r#"
const main = document.createElement('main');
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
main.textContent = 'the drawn page';
document.getElementById('root').appendChild(main);
{fault}
"#
        );
        let dir = tempfile::tempdir().expect("tempdir");
        write_fixture(dir.path(), &page);
        let out = dir.path().join("out.json");
        let (result, stderr) = run_expand(dir.path(), &out, &["--execute"]);
        let execution = &result["execution"];
        assert_eq!(execution["status"], "executed", "{fault} {stderr} {result}");
        let expanded = fs::read_to_string(&out).expect("expanded model");
        assert!(expanded.contains("the drawn page"));
        assert!(
            expanded.contains("raised 1 error(s) and went on. The first: TypeError: no label"),
            "{fault}"
        );
    }
}

/// A framework that draws a part again after a fault hands the fault to `reportError()` and goes
/// on. A browser shows the page it ends with.
#[test]
fn an_error_that_the_page_reports_itself_does_not_end_it() {
    let page = r#"
const root = document.getElementById('root');
const main = document.createElement('main');
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
main.textContent = 'text of the server';
root.appendChild(main);
reportError(new Error('texts differ'));
main.textContent = 'text of the page';
"#;
    let dir = tempfile::tempdir().expect("tempdir");
    write_fixture(dir.path(), page);
    let out = dir.path().join("out.json");
    let (result, stderr) = run_expand(dir.path(), &out, &["--execute"]);
    assert_eq!(
        result["execution"]["status"], "executed",
        "{stderr} {result}"
    );
    let expanded = fs::read_to_string(&out).expect("expanded model");
    assert!(expanded.contains("text of the page"));
    let model: Value = serde_json::from_str(&expanded).expect("model json");
    let note = model["diagnostics"]
        .as_array()
        .expect("diagnostics")
        .iter()
        .find(|entry| entry["code"] == "page-errors")
        .expect("a note about the error");
    let message = note["message"].as_str().expect("message");
    assert!(message.ends_with("Error: texts differ"), "{message}");
}

#[test]
fn a_page_that_reports_an_error_and_draws_nothing_tells_the_error() {
    let dir = tempfile::tempdir().expect("tempdir");
    write_fixture(
        dir.path(),
        "reportError(new TypeError('label is undefined'));",
    );
    let (result, _) = run_expand(dir.path(), &dir.path().join("out.json"), &["--execute"]);
    let execution = &result["execution"];
    assert_eq!(execution["status"], "execution-failed", "{execution}");
    let reason = execution["reason"].as_str().expect("reason");
    assert!(
        reason.contains("the page raised TypeError: label is undefined"),
        "{reason}"
    );
}
