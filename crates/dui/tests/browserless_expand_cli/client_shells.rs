//! When a client-rendered page counts as mounted.

use crate::expanded::expanded_text_by_id;
use crate::fixture::{run_expand, successful_script, write_fixture};
use serde_json::Value;
use std::fs;

#[test]
fn html_shell_module_scripts_execute_in_document_order() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), successful_script());
    fs::write(
        directory.path().join("project/dist/assets/last.js"),
        "document.querySelector('#executed-card')?.appendChild(Object.assign(document.createElement('span'), { textContent: 'last external module' }));",
    )
    .expect("last module");
    fs::write(
        directory.path().join("project/dist/index.html"),
        r#"<!doctype html><html><head><title>fixture</title></head><body><div id="root"></div><script type="module" src="/assets/index.js"></script><script type="module">document.querySelector('#executed-card')?.appendChild(Object.assign(document.createElement('em'), { textContent: 'inline module' }));</script><script type="module" src="/assets/last.js"></script></body></html>"#,
    )
    .expect("multi-module shell");
    let out = directory.path().join("multi-module-executed.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed");
    let expanded = fs::read_to_string(&out).expect("expanded output");
    assert_eq!(
        expanded_text_by_id(&expanded, "src/routes/login.tsx#LoginCard", "executed-card")
            .as_deref(),
        Some("Executed smokeinline modulelast external module"),
        "{expanded}"
    );
}

#[test]
fn circular_module_chunks_finish_linking_and_execute() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), "// replaced below");
    fs::write(
        directory.path().join("project/dist/assets/index.js"),
        "import { report } from './shared-a.js'; const root = document.createElement('main'); root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard'); root.id = 'executed-card'; root.textContent = report(); document.body.appendChild(root);",
    )
    .expect("circular entry");
    fs::write(
        directory.path().join("project/dist/assets/shared-a.js"),
        "import { readB } from './shared-b.js'; export const a = 'a'; export function report() { return `circular ${readB()}`; }",
    )
    .expect("shared chunk a");
    fs::write(
        directory.path().join("project/dist/assets/shared-b.js"),
        "import { a } from './shared-a.js'; export function readB() { return `linked ${a}`; }",
    )
    .expect("shared chunk b");
    let out = directory.path().join("circular-module-executed.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "executed",
        "{}",
        response["execution"]["reason"]
    );
    let expanded = fs::read_to_string(&out).expect("expanded output");
    assert!(expanded.contains("circular linked a"), "{expanded}");
}

#[test]
fn missing_client_html_shell_reports_client_only_boundary() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), "// no html shell will remain");
    fs::remove_file(directory.path().join("project/dist/index.html")).expect("remove html shell");
    let out = directory.path().join("missing-html.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "execution-failed");
    assert!(
        response["execution"]["reason"]
            .as_str()
            .is_some_and(|reason| {
                reason.contains("no HTML shell was found in the client build output")
                    && reason.contains("execution is client-only")
            }),
        "{}",
        response["execution"]["reason"]
    );
}

#[test]
fn evidenced_static_html_fragment_executes_document_module_scripts() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        "// static document behavior leaves shipped markup unchanged",
    );
    fs::write(
        directory.path().join("project/dist/index.html"),
        r#"<!doctype html><html><head><title>fixture</title></head><body><main data-dui-component="src/routes/login.tsx#LoginCard"><strong>shipped static markup</strong></main><script type="module" src="/assets/index.js"></script><script type="module">document.documentElement.dataset.inlineModule = 'executed';</script></body></html>"#,
    )
    .expect("evidenced static html");
    let model_path = directory.path().join("model/source-model.json");
    let mut model: Value =
        serde_json::from_slice(&fs::read(&model_path).expect("model")).expect("model json");
    let root = model["components"][0]["root"].clone();
    model["components"][0]["root"] = serde_json::json!({
        "kind": "fragment",
        "id": "src/routes/login.tsx#LoginCard#root",
        "location": {"file":"dist/index.html","line":1,"column":1,"start":0,"end":1},
        "children": [root]
    });
    fs::write(&model_path, serde_json::to_vec(&model).expect("model json")).expect("write model");
    let out = directory.path().join("evidenced-static-fragment.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed");
    let expanded: Value =
        serde_json::from_slice(&fs::read(&out).expect("expanded output")).expect("expanded json");
    // The body stays around the contents: its own styles lay them out.
    let root = &expanded["components"][0]["root"];
    assert_eq!(root["tag"], "body", "{expanded}");
    assert_eq!(root["children"][0]["tag"], "main", "{expanded}");
    assert!(
        expanded.to_string().contains("shipped static markup"),
        "{expanded}"
    );
}

#[test]
fn evidenced_static_html_runs_mixed_defer_and_module_scripts_in_document_order() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), "window.__order.push('external-module');");
    fs::write(
        directory.path().join("project/dist/assets/defer.js"),
        "window.__order.push('defer-classic');",
    )
    .expect("deferred classic");
    fs::write(
        directory.path().join("project/dist/index.html"),
        r#"<!doctype html><html><head><title>fixture</title></head><body><main data-dui-component="src/routes/login.tsx#LoginCard"><strong>shipped static markup</strong></main><script>window.__order=[];</script><script defer src="/assets/defer.js"></script><script type="module" src="/assets/index.js"></script><script type="module">window.__order.push('inline-module');</script><script type="module">window.addEventListener('pageshow',()=>{document.querySelector('main').dataset.order=window.__order.join(',');});</script></body></html>"#,
    )
    .expect("evidenced static html");
    let model_path = directory.path().join("model/source-model.json");
    let mut model: Value =
        serde_json::from_slice(&fs::read(&model_path).expect("model")).expect("model json");
    let root = model["components"][0]["root"].clone();
    model["components"][0]["root"] = serde_json::json!({
        "kind": "fragment",
        "id": "src/routes/login.tsx#LoginCard#root",
        "location": {"file":"dist/index.html","line":1,"column":1,"start":0,"end":1},
        "children": [root]
    });
    fs::write(&model_path, serde_json::to_vec(&model).expect("model json")).expect("write model");
    let out = directory.path().join("evidenced-static-mixed.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let expanded: Value =
        serde_json::from_slice(&fs::read(&out).expect("expanded output")).expect("expanded json");
    assert!(
        expanded
            .to_string()
            .contains("defer-classic,external-module,inline-module"),
        "{expanded}"
    );
}

#[test]
fn client_shell_that_never_mounts_fails_closed_with_static_fallback() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), "// the entry evaluates but never mounts");
    let out = directory.path().join("never-mounted.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "execution-failed");
    assert!(
        response["execution"]["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("execution-mount-unproven")),
        "{}",
        response["execution"]["reason"]
    );
    let bytes = fs::read(out).expect("fallback output");
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains("static expansion used as the labelled fallback"));
    assert!(!text.contains("data-dui-provenance"));
}

#[test]
fn shell_script_mutations_do_not_count_as_client_mount() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), "// the entry evaluates but never mounts");
    fs::write(
        directory.path().join("project/dist/index.html"),
        r#"<!doctype html><html><head><title>fixture</title></head><body><div id="root"></div><script>document.getElementById('root').appendChild(document.createElement('main'));</script><script type="module" src="/assets/index.js"></script></body></html>"#,
    )
    .expect("shell with pre-entry mutation");
    let out = directory.path().join("shell-mutation.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "execution-failed");
    assert!(
        response["execution"]["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("execution-mount-unproven")),
        "{}",
        response["execution"]["reason"]
    );
}

#[test]
fn server_rendered_client_shell_executes_when_boot_contract_and_root_marker_are_present() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        "// hydration module evaluates without changing matching markup",
    );
    fs::create_dir_all(directory.path().join("project/dist/demo")).expect("route shell directory");
    fs::write(
        directory.path().join("project/dist/demo/index.html"),
        r#"<!doctype html><html><head><title>fixture</title></head><body><div id="root"><main data-dui-component="src/routes/login.tsx#LoginCard"><form><label>Email address</label></form></main></div><script type="application/json" id="boot-data">{"route":"/demo"}</script><script type="module" src="/assets/index.js"></script></body></html>"#,
    )
    .expect("server-rendered shell");
    let out = directory.path().join("ssr-executed.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed");
    let bytes = fs::read(out).expect("executed output");
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains("data-dui-provenance"));
    assert!(text.contains("component-marker"), "{text}");
    assert!(text.contains("Email address"), "{text}");
}

#[test]
fn server_rendered_shell_without_boot_data_fails_closed() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), "// hydration module evaluates");
    fs::write(
        directory.path().join("project/dist/index.html"),
        r#"<!doctype html><html><head><title>fixture</title></head><body><div id="root"><main data-dui-component="src/routes/login.tsx#LoginCard">server markup</main></div><script type="module" src="/assets/index.js"></script></body></html>"#,
    )
    .expect("server-rendered shell without boot data");
    let out = directory.path().join("ssr-no-boot.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "execution-failed");
    assert!(
        response["execution"]["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("serialized boot-data contract")),
        "{}",
        response["execution"]["reason"]
    );
}

#[test]
fn premount_placeholder_replaced_on_mount_executes_without_boot_data() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const root = document.getElementById('root');
root.replaceChildren();
const main = document.createElement('main');
main.id = 'mounted-card';
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const strong = document.createElement('strong');
strong.textContent = 'Mounted after placeholder';
main.appendChild(strong);
root.appendChild(main);
"#,
    );
    fs::write(
        directory.path().join("project/dist/index.html"),
        r#"<!doctype html><html><head><title>fixture</title></head><body><noscript>Enable JavaScript</noscript><div id="root"><div class="placeholder-wrap"><div class="placeholder-inner">Initial placeholder</div></div></div><script type="module" src="/assets/index.js"></script></body></html>"#,
    )
    .expect("shell with pre-mount placeholder");
    let out = directory.path().join("placeholder-replaced.json");
    let report_path = directory.path().join("placeholder-replaced-report.json");
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &[
            "--execute",
            "--execution-report",
            report_path.to_str().expect("report path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let expanded = fs::read_to_string(&out).expect("expanded output");
    assert_eq!(
        expanded_text_by_id(&expanded, "src/routes/login.tsx#LoginCard", "mounted-card").as_deref(),
        Some("Mounted after placeholder"),
        "{expanded}"
    );
    assert!(!expanded.contains("Initial placeholder"), "{expanded}");
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    assert_eq!(report["mount"]["shellHasInitialMarkup"], true, "{report}");
    assert_eq!(
        report["mount"]["initialShellMarkupNodeCount"], 1,
        "{report}"
    );
    assert_eq!(
        report["mount"]["removedShellMarkupNodeCount"], 1,
        "{report}"
    );
    assert_eq!(
        report["mount"]["survivingShellMarkupNodeCount"], 0,
        "{report}"
    );
    assert_eq!(
        report["mount"]["initialShellMarkupReplaced"], true,
        "{report}"
    );
    assert_eq!(report["mount"]["shellHasServerMarkup"], false, "{report}");
    assert_eq!(report["mount"]["clientMounted"], true, "{report}");

    let text_directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        text_directory.path(),
        r#"
const root = document.getElementById('root');
const main = document.createElement('main');
main.id = 'mounted-text-card';
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
main.textContent = 'Replaced text placeholder';
root.replaceChildren(main);
"#,
    );
    fs::write(
        text_directory.path().join("project/dist/index.html"),
        r#"<!doctype html><html><head><title>fixture</title></head><body><div id="root">Initial text</div><script type="module" src="/assets/index.js"></script></body></html>"#,
    )
    .expect("shell with text pre-mount placeholder");
    let text_out = text_directory.path().join("text-placeholder-replaced.json");
    let (text_response, text_stderr) = run_expand(text_directory.path(), &text_out, &["--execute"]);
    assert_eq!(
        text_response["status"], "ok",
        "{text_stderr} {text_response}"
    );
    assert_eq!(
        text_response["execution"]["status"], "executed",
        "{text_response}"
    );
    let text_expanded = fs::read_to_string(&text_out).expect("expanded output");
    assert_eq!(
        expanded_text_by_id(
            &text_expanded,
            "src/routes/login.tsx#LoginCard",
            "mounted-text-card"
        )
        .as_deref(),
        Some("Replaced text placeholder"),
        "{text_expanded}"
    );
}

#[test]
fn shell_with_adopted_or_untouched_markup_still_requires_boot_data() {
    let adopted_dir = tempfile::tempdir().expect("tempdir");
    write_fixture(
        adopted_dir.path(),
        r#"
const main = document.querySelector('main');
main.setAttribute('data-hydrated', 'true');
const badge = document.createElement('span');
badge.textContent = 'adopted child';
main.appendChild(badge);
"#,
    );
    fs::write(
        adopted_dir.path().join("project/dist/index.html"),
        r#"<!doctype html><html><head><title>fixture</title></head><body><div id="root"><main data-dui-component="src/routes/login.tsx#LoginCard">server markup</main></div><script type="module" src="/assets/index.js"></script></body></html>"#,
    )
    .expect("adopted server-rendered shell");
    let adopted_out = adopted_dir.path().join("adopted-no-boot.json");
    let (adopted_response, adopted_stderr) =
        run_expand(adopted_dir.path(), &adopted_out, &["--execute"]);
    assert_eq!(
        adopted_response["status"], "ok",
        "{adopted_stderr} {adopted_response}"
    );
    assert_eq!(
        adopted_response["execution"]["status"], "execution-failed",
        "{adopted_response}"
    );
    assert!(
        adopted_response["execution"]["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("serialized boot-data contract")),
        "{}",
        adopted_response["execution"]["reason"]
    );

    let untouched_dir = tempfile::tempdir().expect("tempdir");
    write_fixture(
        untouched_dir.path(),
        r#"
const main = document.createElement('main');
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
main.textContent = 'Appended elsewhere';
document.body.appendChild(main);
"#,
    );
    fs::write(
        untouched_dir.path().join("project/dist/index.html"),
        r#"<!doctype html><html><head><title>fixture</title></head><body><div id="root"><div class="existing">Untouched shell markup</div></div><script type="module" src="/assets/index.js"></script></body></html>"#,
    )
    .expect("untouched shell markup");
    let untouched_out = untouched_dir.path().join("untouched-no-boot.json");
    let (untouched_response, untouched_stderr) =
        run_expand(untouched_dir.path(), &untouched_out, &["--execute"]);
    assert_eq!(
        untouched_response["status"], "ok",
        "{untouched_stderr} {untouched_response}"
    );
    assert_eq!(
        untouched_response["execution"]["status"], "execution-failed",
        "{untouched_response}"
    );
    assert!(
        untouched_response["execution"]["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("serialized boot-data contract")),
        "{}",
        untouched_response["execution"]["reason"]
    );
}
