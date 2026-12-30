//! Which scripts of a static document run, and in which order.

use crate::expanded::{
    element_with_id, expanded_root, expanded_text_by_id, find_element_by_tag, read_expanded,
    report_json, style_entries,
};
use crate::fixture::{
    run_execute_with_report, run_static_expand, run_static_expand_component, write_fixture,
    write_static_fixture,
};
use serde_json::Value;
use std::{fs, path::Path, process::Command};

#[test]
fn concurrent_graphs_share_transitive_links_and_nested_evaluation_stays_live() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_fixture(
        root,
        r#"
const main=document.body.appendChild(document.createElement('main'));
main.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
Promise.all([
  import('./a.js'),import('./b.js'),import('./common.js'),
  import('./bad.js').then(()=>false,()=>true),import('./nested.js')
]).then(([a,b,c,failed,nested])=>{
  main.textContent = [a.value,b.value,c.read(),failed,nested.value,globalThis.initCount].join('|');
}).catch(err=>{main.textContent='failed '+err.message;});
"#,
    );
    for (file, contents) in [
        (
            "a.js",
            "import {read} from './common.js'; export const value='a'+read();",
        ),
        (
            "b.js",
            "import {read} from './extra.js'; export const value='b'+read();",
        ),
        ("extra.js", "export {read} from './common.js';"),
        (
            "common.js",
            "import {child} from './child.js'; globalThis.initCount=(globalThis.initCount??0)+1; export const suffix='!'; export function read(){return child();}",
        ),
        (
            "child.js",
            "import {suffix} from './common.js'; export function child(){return 'shared'+suffix;}",
        ),
        (
            "bad.js",
            "import {absent} from './common.js'; export const x=absent;",
        ),
        (
            "nested.js",
            "export const value=(await import('./final.js')).value;",
        ),
        ("final.js", "export const value='done';"),
    ] {
        fs::write(root.join("project/dist/assets").join(file), contents).expect("chunk");
    }
    let path = root.join("report.json");
    let (response, stderr) = run_execute_with_report(root, &root.join("expanded.json"), &path);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&path);
    let html = report["html"].as_str().expect("html");
    assert!(
        html.contains("ashared!|bshared!|shared!|true|done|1"),
        "{html}"
    );
}

#[test]
fn static_document_classic_scripts_use_the_first_preceding_base_href() {
    for (label, tags, expected) in [
        (
            "first",
            r#"<base target="_self"><template><base href="/ignored/"></template><base href="./assets/"><base href="/later/"><script src="site.js"></script>"#,
            "Bound to assets",
        ),
        (
            "root",
            r#"<base href="./assets/"><script src="/site.js"></script>"#,
            "Bound to root",
        ),
        (
            "late",
            r#"<script src="site.js"></script><base href="./assets/">"#,
            "Bound to root",
        ),
        (
            "empty",
            r#"<base href=""><base href="./assets/"><script src="site.js"></script>"#,
            "Bound to root",
        ),
        (
            "encoded",
            r#"<base href="&#47;assets/"><script src="site.js"></script>"#,
            "Bound to assets",
        ),
        (
            "mounted",
            r#"<base href="/site/v1/assets/"><script src="site.js"></script>"#,
            "Bound to assets",
        ),
    ] {
        let dir = tempfile::tempdir().expect("fixture");
        write_static_fixture(
            dir.path(),
            "document.querySelector('#tab').textContent='Bound to root';",
            tags,
        );
        let project = dir.path().join("static-project");
        fs::create_dir(project.join("assets")).expect("assets");
        fs::write(
            project.join("assets/site.js"),
            "document.querySelector('#tab').textContent='Bound to assets';",
        )
        .expect("script");
        let report = dir.path().join("report.json");
        let out = dir.path().join("out.json");
        let mut args = vec![
            "--execute",
            "--execution-report",
            report.to_str().expect("report"),
        ];
        if label == "mounted" {
            args.extend(["--execute-asset-prefix", "/site/v1/"]);
        }
        let (response, stderr) = run_static_expand(dir.path(), &out, &args);
        assert_eq!(
            response["execution"]["status"], "executed",
            "{label} {stderr} {}",
            response["execution"]["reason"]
        );
        let expanded = fs::read_to_string(&out).expect("expanded");
        assert!(expanded.contains(expected), "{label} {expected}");
        let evidence: Value =
            serde_json::from_slice(&fs::read(report).expect("report")).expect("json");
        let script = evidence["network"]["answered"]
            .as_array()
            .expect("network")
            .iter()
            .find(|row| row["type"] == "script")
            .expect("script answer");
        let path = if label == "mounted" {
            "/site/v1/assets/site.js"
        } else if expected == "Bound to assets" {
            "/assets/site.js"
        } else {
            "/site.js"
        };
        assert_eq!(
            url::Url::parse(script["url"].as_str().expect("url"))
                .expect("resolved")
                .path(),
            path,
            "{label} {script}"
        );
    }
}

#[test]
fn static_document_base_never_licenses_external_or_missing_classic_scripts() {
    for (href, reason) in [
        (
            "https://other.invalid/assets/",
            "outside the document origin",
        ),
        ("./missing/", "absent from the artifact root"),
        ("https://user@dui.local/", "credentialed script URL"),
    ] {
        let dir = tempfile::tempdir().expect("fixture");
        write_static_fixture(
            dir.path(),
            "throw new Error('wrong local copy');",
            &format!(r#"<base href="{href}"><script src="site.js"></script>"#),
        );
        let out = dir.path().join("out.json");
        let (response, stderr) = run_static_expand(dir.path(), &out, &["--execute"]);
        let execution = &response["execution"];
        assert_eq!(
            execution["status"], "execution-failed",
            "{href} {stderr} {execution}"
        );
        assert!(
            execution["reason"]
                .as_str()
                .is_some_and(|s| s.contains(reason)),
            "{href} {execution}"
        );
        assert_eq!(execution["fallback"], "static-labelled");
    }
}

#[test]
fn static_document_base_change_cannot_substitute_another_local_script() {
    let dir = tempfile::tempdir().expect("fixture");
    write_static_fixture(
        dir.path(),
        "document.querySelector('#tab').textContent='Original';",
        r#"<base href="./"><script>document.querySelector('base').href='./other/'</script><script src="site.js"></script>"#,
    );
    let other = dir.path().join("static-project/other");
    fs::create_dir(&other).expect("other directory");
    fs::write(
        other.join("site.js"),
        "document.querySelector('#tab').textContent='Substitution';",
    )
    .expect("decoy");
    let report = dir.path().join("report.json");
    let (result, _) = run_static_expand(
        dir.path(),
        &dir.path().join("out.json"),
        &[
            "--execute",
            "--execution-report",
            report.to_str().expect("report"),
        ],
    );
    assert_eq!(result["execution"]["status"], "execution-failed");
    let value: Value = serde_json::from_slice(&fs::read(report).expect("report")).expect("json");
    assert_eq!(value["documentScripts"]["executedExternalScriptCount"], 0);
    assert_eq!(
        value["documentScripts"]["failures"][0]["reason"],
        "script-url-changed"
    );
}

#[test]
fn static_document_executes_same_origin_classic_scripts_without_boot_data() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_static_fixture(
        directory.path(),
        r#"const tab = document.querySelector('#tab');
tab.setAttribute('aria-selected', 'true');
tab.textContent = 'Executed static document';"#,
        r#"<script src="./site.js"></script>"#,
    );
    let out = directory.path().join("static-executed.json");
    let (response, stderr) = run_static_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed");
    let expanded = fs::read_to_string(&out).expect("expanded output");
    assert!(expanded.contains("Executed static document"), "{expanded}");
    assert!(expanded.contains("margin-top: 10px"), "{expanded}");
    assert!(expanded.contains("static-html-document"), "{expanded}");
    assert!(expanded.contains("data-dui-provenance"), "{expanded}");

    let examples_out = directory.path().join("examples-executed.json");
    let (examples_response, examples_stderr) = run_static_expand_component(
        directory.path(),
        "examples.html#document",
        &examples_out,
        &["--execute"],
    );
    assert_eq!(examples_response["status"], "ok", "{examples_stderr}");
    let examples_expanded = fs::read_to_string(&examples_out).expect("examples output");
    assert!(
        examples_expanded.contains("Example page"),
        "{examples_expanded}"
    );
    assert!(
        examples_expanded.contains("static-html-document"),
        "{examples_expanded}"
    );
}

#[test]
fn static_document_executes_inline_scripts_with_javascript_mime_types() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_static_fixture(
        directory.path(),
        "// the external file is unused by this inline-script fixture",
        r#"<script type="application/javascript">document.querySelector('#tab').textContent = 'Inline MIME script executed';</script>"#,
    );
    let out = directory.path().join("static-inline-mime.json");
    let (response, stderr) = run_static_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed");
    let expanded = fs::read_to_string(&out).expect("expanded output");
    assert!(
        expanded.contains("Inline MIME script executed"),
        "{expanded}"
    );
}

#[test]
fn static_document_executes_inline_scripts_without_a_javascript_file() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_static_fixture(
        directory.path(),
        "// removed before execution",
        r#"<script>document.querySelector('#tab').textContent = 'Inline-only static document';</script>"#,
    );
    fs::remove_file(directory.path().join("static-project/site.js")).expect("remove unused script");
    let out = directory.path().join("static-inline-only.json");
    let (response, stderr) = run_static_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed");
    let expanded = fs::read_to_string(&out).expect("expanded output");
    assert!(
        expanded.contains("Inline-only static document"),
        "{expanded}"
    );
}

#[test]
fn static_document_nomodule_classic_scripts_do_not_execute() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_static_fixture(
        directory.path(),
        "// modern engines do not execute nomodule scripts",
        r#"<script nomodule>document.querySelector('#tab').textContent = 'Executed nomodule script';</script><script src="./site.js"></script>"#,
    );
    let out = directory.path().join("static-nomodule.json");
    let (response, stderr) = run_static_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed");
    let expanded = fs::read_to_string(&out).expect("expanded output");
    assert_eq!(
        expanded_text_by_id(&expanded, "index.html#document", "tab").as_deref(),
        Some("Static"),
        "{expanded}"
    );
}

#[test]
fn static_document_classic_scripts_share_global_lexical_bindings() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_static_fixture(
        directory.path(),
        "let sharedStaticValue = 'shared across classic scripts';",
        r#"<script src="./site.js"></script><script>document.querySelector('#tab').textContent = sharedStaticValue;</script>"#,
    );
    let out = directory.path().join("static-shared-lexical.json");
    let (response, stderr) = run_static_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed");
    let expanded = fs::read_to_string(&out).expect("expanded output");
    assert!(
        expanded.contains("shared across classic scripts"),
        "{expanded}"
    );
}

fn script_record(
    root: &Path,
    url: &str,
    code: &[u8],
) -> (std::path::PathBuf, std::path::PathBuf, Value) {
    use sha2::{Digest, Sha256};
    let project = root.join("static-project");
    let folder = project.join("dui-scripts");
    fs::create_dir_all(&folder).expect("archive");
    let html = fs::read(project.join("index.html")).expect("html");
    let html_hash = format!("{:x}", Sha256::digest(&html));
    let digest = format!("{:x}", Sha256::digest(code));
    let file = folder.join(format!("{digest}.js"));
    let manifest = folder.join(format!("{html_hash}.json"));
    let value = serde_json::json!({
        "version":1, "htmlSha256":html_hash, "responses":[{
            "url":url, "finalUrl":url, "sha256":digest, "status":200, "redirected":false,
            "contentType":"application/javascript; charset=utf-8", "accessControlAllowOrigin":"*"
        }]
    });
    fs::write(&file, code).expect("js");
    fs::write(&manifest, value.to_string()).expect("record");
    (manifest, file, value)
}

#[test]
fn static_document_recorded_scripts_keep_order_and_revalidate_bytes() {
    use base64::Engine;
    use sha2::{Digest, Sha384};
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    let url = "https://assets.invalid/lib.js?v=2";
    let code = b"window.order += document.currentScript.src.endsWith('?v=2') ? 'B' : 'wrong';";
    let sri = base64::engine::general_purpose::STANDARD.encode(Sha384::digest(code));
    let scripts = format!(
        r#"<script>window.order='A'</script><script crossorigin="anonymous" integrity="sha384-{sri}" src="{url}"></script><script src="./site.js"></script>"#
    );
    write_static_fixture(
        root,
        "document.querySelector('#tab').textContent=window.order+'C';",
        &scripts,
    );
    let (manifest, file, record) = script_record(root, url, code);
    let out = root.join("screen.json");
    let report = root.join("execution.json");
    let (response, stderr) = run_static_expand(
        root,
        &out,
        &[
            "--execute",
            "--execution-report",
            report.to_str().expect("report"),
        ],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{response} {stderr}"
    );
    let expanded = fs::read_to_string(&out).expect("expanded");
    assert_eq!(
        expanded_text_by_id(&expanded, "index.html#document", "tab").as_deref(),
        Some("ABC")
    );
    let raw = read_expanded(&report);
    let hit = raw["network"]["answered"]
        .as_array()
        .expect("answered")
        .iter()
        .find(|r| r["source"] == "recorded-script")
        .expect("recorded response");
    assert_eq!(hit["url"], url);
    assert_eq!(hit["sha256"], record["responses"][0]["sha256"]);
    let run = || run_static_expand(root, &out, &["--execute"]).0["execution"]["status"].clone();
    assert_eq!(run(), "executed");
    fs::write(&file, vec![b' '; code.len()]).expect("replace");
    assert_eq!(run(), "execution-failed");
    fs::write(&file, code).expect("restore");
    assert_eq!(run(), "executed");
    fs::write(&manifest, "{}").expect("remove proof");
    assert_eq!(run(), "execution-failed");
}

#[test]
fn static_document_recorded_scripts_require_exact_public_anonymous_inputs() {
    let url = "https://assets.invalid/lib.js";
    for (name, attr, field, invalid) in [
        (
            "integrity",
            r#"integrity="sha384-mismatch""#,
            "",
            Value::Null,
        ),
        ("order", "async", "", Value::Null),
        ("defer", "defer", "", Value::Null),
        ("mime", "", "contentType", Value::from("text/html")),
        (
            "origin",
            "",
            "accessControlAllowOrigin",
            Value::from("https://elsewhere.invalid"),
        ),
        (
            "query",
            "",
            "url",
            Value::from("https://assets.invalid/lib.js?q"),
        ),
        (
            "destination",
            "",
            "finalUrl",
            Value::from("https://other.invalid/lib.js"),
        ),
        ("redirect", "", "redirected", Value::Bool(true)),
        ("status", "", "status", Value::from(404)),
        ("path", "", "sha256", Value::from("../site")),
        ("oversized", "", "", Value::Null),
        ("unmatched", "", "", Value::Null),
        ("duplicate", "", "", Value::Null),
        ("credentials", "", "", Value::Null),
        ("html", "", "", Value::Null),
        ("missing", "", "", Value::Null),
    ] {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        let cors = if name == "credentials" {
            "use-credentials"
        } else {
            "anonymous"
        };
        let scripts = format!(
            r#"<script>throw Error("must not execute partial inputs")</script><script crossorigin="{cors}" {attr} src="{url}"></script>"#
        );
        write_static_fixture(root, "", &scripts);
        let (manifest, file, mut record) = script_record(root, url, b"throw Error('unexpected');");
        if !field.is_empty() {
            record["responses"][0][field] = invalid;
        }
        if name == "duplicate" {
            let duplicate = record["responses"][0].clone();
            record["responses"]
                .as_array_mut()
                .expect("responses")
                .push(duplicate);
        }
        if name == "html" {
            record["htmlSha256"] = Value::from("wrong");
        }
        if name == "oversized" {
            fs::File::create(&file)
                .expect("create")
                .set_len(2 * 1024 * 1024 + 1)
                .expect("size");
        }
        if name == "unmatched" {
            record["responses"][0]["url"] = Value::from("https://assets.invalid/lib.js?other");
            record["responses"][0]["finalUrl"] = record["responses"][0]["url"].clone();
        }
        if name == "missing" {
            fs::remove_file(file).expect("remove body");
        }
        fs::write(manifest, record.to_string()).expect("record");
        let report = root.join("report.json");
        let (response, stderr) = run_static_expand(
            root,
            &root.join("out.json"),
            &[
                "--execute",
                "--execution-report",
                report.to_str().expect("report"),
            ],
        );
        assert_eq!(
            response["execution"]["status"], "execution-failed",
            "{name}: {response} {stderr}"
        );
        assert_eq!(
            response["execution"]["fallback"], "static-labelled",
            "{name}"
        );
        if report.exists() {
            let raw = read_expanded(&report);
            assert_eq!(raw["errors"], serde_json::json!([]), "{name}");
            assert_eq!(
                raw["documentScripts"]["failures"][0]["type"], "external-script-unavailable",
                "{name}: {}",
                raw["documentScripts"]
            );
        }
    }
}

#[test]
fn static_document_recorded_scripts_never_follow_mutated_requests() {
    let url = "https://assets.invalid/lib.js";
    // No script finds the one behind it. An observer hears of it before it runs.
    for change in [
        "s.remove()",
        "s.src='./site.js'",
        "s.crossOrigin='use-credentials'",
        "s.removeAttribute('integrity')",
    ] {
        use base64::Engine;
        use sha2::{Digest, Sha256};
        let root = tempfile::tempdir().expect("directory");
        let code = b"window.changed=true";
        let digest = base64::engine::general_purpose::STANDARD.encode(Sha256::digest(code));
        let tags = format!(
            r#"<script>new MutationObserver(()=>{{const s=document.querySelector('#external');if(s){{{change}}}}}).observe(document,{{childList:true,subtree:true}})</script><script id="external" src="{url}" crossorigin="anonymous" integrity="sha256-{digest}"></script>"#
        );
        write_static_fixture(root.path(), "throw Error('substituted')", &tags);
        script_record(root.path(), url, code);
        let report = root.path().join("report.json");
        let (response, stderr) = run_static_expand(
            root.path(),
            &root.path().join("out.json"),
            &[
                "--execute",
                "--execution-report",
                report.to_str().expect("report"),
            ],
        );
        assert_eq!(
            response["execution"]["status"], "execution-failed",
            "{change}: {response} {stderr}"
        );
        let raw = read_expanded(&report);
        assert_eq!(
            raw["documentScripts"]["executedExternalScriptCount"], 0,
            "{change}"
        );
        assert_eq!(raw["errors"], serde_json::json!([]), "{change}");
    }
}

#[test]
fn static_document_script_blockers_are_structured_redacted_and_do_not_change_order() {
    for (scripts, expected) in [
        (
            r#"<script async src="https://other.invalid/secret.js"></script><script defer src="absent.js"></script><script type="importmap">{}</script>"#,
            serde_json::json!([
                "script-file",
                "script-import-map",
                "script-order",
                "script-origin"
            ]),
        ),
        (
            r#"<script src="/private; script src is outside the document origin: fake"></script><script src="/missing.js"></script>"#,
            serde_json::json!(["script-file"]),
        ),
        (
            r#"<script async src="https://elsewhere.invalid/private"></script>"#,
            serde_json::json!(["script-order", "script-origin"]),
        ),
    ] {
        let dir = tempfile::tempdir().expect("tempdir");
        write_static_fixture(dir.path(), "throw Error('must not run')", scripts);
        let (response, stderr) =
            run_static_expand(dir.path(), &dir.path().join("out.json"), &["--execute"]);
        assert_eq!(
            response["execution"]["status"], "execution-failed",
            "{response} {stderr}"
        );
        assert_eq!(response["execution"]["fallback"], "static-labelled");
        assert_eq!(
            response["execution"]["evidence"]["scriptBlockers"], expected,
            "{response}"
        );
        assert_eq!(
            response["execution"]["evidence"]["primaryScriptBlocker"],
            if scripts.contains("async") {
                "script-order"
            } else {
                "script-file"
            }
        );
        if scripts.contains("async") {
            assert!(response["execution"]["reason"].as_str().is_some_and(|r| r.starts_with("execution-input-missing: static document script evidence is unsupported: an asynchronous")));
        }
    }
}

#[test]
fn static_document_sync_classics_observe_readiness_and_apply_load_styles_once() {
    let dir = tempfile::tempdir().expect("fixture");
    let root = dir.path();
    write_static_fixture(
        root,
        r#"const phases = [document.readyState];
           document.currentScript.onload = () => phases.push("external");
           Promise.resolve().then(() => phases.push("micro"));
           document.addEventListener("DOMContentLoaded", () => phases.push(document.readyState));
           window.addEventListener("load", () => {
             phases.push(document.readyState);
             const tab = document.getElementById("tab");
             tab.style.display = "none";
             tab.textContent = phases.join("/");
           });"#,
        r#"<style>#tab { display: flex }</style>
           <script src="site.js"></script><script>phases.push("inline")</script>"#,
    );
    let out = root.join("out.json");
    let (response, stderr) = run_static_expand(root, &out, &["--execute"]);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{response} {stderr}"
    );
    let expanded = fs::read_to_string(&out).expect("model");
    assert_eq!(
        expanded_text_by_id(&expanded, "index.html#document", "tab").as_deref(),
        Some("loading/micro/external/inline/interactive/complete")
    );
    let tree = expanded_root(&out, "index.html#document");
    let tab = element_with_id(&tree, "tab").expect("load target");
    let display = style_entries(tab, "display");
    assert_eq!(display.len(), 1);
    assert_eq!(display[0]["value"]["value"], "none", "{display:?}");
    assert_eq!(display[0]["from"]["syntax"], "inline");
}

#[test]
fn static_document_sync_microtask_cannot_change_a_pending_script() {
    let dir = tempfile::tempdir().expect("fixture");
    let root = dir.path();
    write_static_fixture(
        root,
        "document.title='stale'",
        r#"<script>
         Promise.resolve().then(()=>document.getElementById('next').removeAttribute('src'));
       </script><script id="next" src="site.js"></script>"#,
    );
    let (response, stderr) = run_static_expand(root, &root.join("out.json"), &["--execute"]);
    assert_eq!(
        response["execution"]["status"], "execution-failed",
        "{response} {stderr}"
    );
}

#[test]
fn static_document_deferred_classics_follow_sync_scripts_and_precede_readiness() {
    let dir = tempfile::tempdir().expect("fixture");
    let root = dir.path();
    write_static_fixture(
        root,
        r#"log.push(document.currentScript.id,document.readyState);
           Promise.resolve().then(()=>Promise.resolve()).then(()=>log.push('micro'));"#,
        r#"<script defer src="site.js" id="first"></script>
           <script async defer>const log=[document.readyState];</script>
           <script defer src="second.js" id="second"></script>
           <script>
             log.push('sync');
             document.addEventListener('readystatechange',()=>log.push(document.readyState));
             document.addEventListener('DOMContentLoaded',()=>log.push('dom'));
             window.addEventListener('load',()=>document.getElementById('tab').textContent=log.join('/'));
           </script>"#,
    );
    fs::write(root.join("static-project/second.js"),
        "log.push(document.currentScript.id); document.currentScript.onload=()=>log.push('loaded');").expect("second script");
    let out = root.join("out.json");
    let report = root.join("report.json");
    let (response, stderr) = run_static_expand(
        root,
        &out,
        &[
            "--execute",
            "--execution-report",
            report.to_str().expect("path"),
        ],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{response} {stderr}"
    );
    let expanded = fs::read_to_string(out).expect("expanded");
    assert_eq!(
        expanded_text_by_id(&expanded, "index.html#document", "tab").as_deref(),
        Some("loading/sync/interactive/first/interactive/micro/second/loaded/dom/complete")
    );
    let evidence = &read_expanded(&report)["documentScripts"];
    assert_eq!(evidence["executedDeferredScriptCount"], 2);
    assert_eq!(evidence["executedExternalScriptCount"], 2);
    assert_eq!(evidence["executedInlineScriptCount"], 2);
}

#[test]
fn static_document_deferred_classic_integrity_tracks_the_bytes_across_cache_hits() {
    use base64::Engine;
    use sha2::{Digest, Sha256};

    let dir = tempfile::tempdir().expect("fixture");
    let root = dir.path();
    let code = "document.getElementById('tab').textContent='checked'";
    let digest = base64::engine::general_purpose::STANDARD.encode(Sha256::digest(code));
    write_static_fixture(
        root,
        code,
        &format!(r#"<script defer src="site.js" integrity="sha256-{digest}"></script>"#),
    );
    let out = root.join("out.json");
    let run = || run_static_expand(root, &out, &["--execute"]).0["execution"]["status"].clone();
    assert_eq!(run(), "executed");
    assert_eq!(run(), "executed");
    fs::write(root.join("static-project/site.js"), format!("{code};")).expect("change bytes");
    assert_eq!(run(), "execution-failed");
}

#[test]
fn static_document_deferred_classics_reject_ambiguous_or_changed_inputs() {
    for markup in [
        r#"<script async defer src="site.js"></script>"#,
        r#"<script>document.querySelector('#s').defer=true</script><script id="s" src="site.js"></script>"#,
        r#"<script defer src="site.js"></script><script async src="site.js"></script>"#,
        r#"<script type="module"></script><script defer src="site.js"></script>"#,
        r#"<script defer src="https://example.invalid/site.js"></script>"#,
        r#"<script defer src="missing.js"></script>"#,
        r#"<script defer src="site.js" integrity="sha256-YQ=="></script>"#,
        r#"<script defer src="site.js" charset="windows-1252"></script>"#,
        r#"<script id="s" defer src="site.js"></script><script>document.querySelector('#s').removeAttribute('defer')</script>"#,
        r#"<script id="s" defer src="site.js"></script><script>Promise.resolve().then(()=>document.querySelector('#s').src='other.js')</script>"#,
        r#"<script id="s" defer src="site.js"></script><script>document.querySelector('#s').remove()</script>"#,
    ] {
        let dir = tempfile::tempdir().expect("fixture");
        write_static_fixture(
            dir.path(),
            "document.querySelector('#tab').textContent='unexpected';",
            markup,
        );
        let (response, stderr) =
            run_static_expand(dir.path(), &dir.path().join("out.json"), &["--execute"]);
        assert_eq!(
            response["execution"]["status"], "execution-failed",
            "{markup} {response} {stderr}"
        );
        assert_eq!(
            response["execution"]["fallback"], "static-labelled",
            "{markup}"
        );
    }
}

#[test]
fn the_folder_of_a_document_may_be_given_relative_to_the_current_one() {
    let dir = tempfile::tempdir().expect("dir");
    write_static_fixture(
        dir.path(),
        "document.querySelector('#tab').title='seen'",
        r#"<script src="./site.js"></script>"#,
    );
    let output = Command::new(env!("CARGO_BIN_EXE_dui"))
        .current_dir(dir.path())
        .args(["expand", "static-model/source-model.json", "--component"])
        .args(["index.html#document", "--execute", "--execute-root"])
        .args(["static-project", "--out", "out.json"])
        .output()
        .expect("dui expand runs");
    let response: Value = serde_json::from_slice(&output.stdout).expect("response");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
}

/// Runs the scripts of `html`, which stands at the address of a static document.
fn run_document(html: &str) -> (Value, Option<Value>) {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    let script = "document.querySelector('#tab').textContent = document.documentElement.lang + '|'
        + document.body.className + '|' + document.head.children.length + '|'
        + document.querySelectorAll('html, head, body').length;";
    write_static_fixture(root, script, "");
    let project = root.join("static-project");
    fs::write(project.join("index.html"), html).expect("document");
    let model = dui_lang_html::extract(&project, Path::new("index.html")).expect("model");
    fs::write(
        root.join("static-model/source-model.json"),
        serde_json::to_vec(&model).expect("model json"),
    )
    .expect("source model");
    let out = root.join("expanded.json");
    let (response, _) = run_static_expand(root, &out, &["--execute"]);
    let execution = response["execution"].clone();
    let shown = (execution["status"] == "executed")
        .then(|| expanded_root(&out, "index.html#document"))
        .and_then(|tree| element_with_id(&tree, "tab").cloned());
    (execution, shown)
}

#[test]
fn a_document_with_a_charset_before_its_html_tag_runs_its_scripts() {
    let content = "<main><button id=tab>Static</button></main><script src=site.js></script>";
    for (label, html, expected) in [
        (
            "written after the charset",
            format!(
                "<!doctype html>\n<meta charset=utf-8>\n<html lang=en>\n<head>\n<title>T</title>\n</head>\n<body class=a>{content}</body></html>"
            ),
            "en|a|2|3",
        ),
        (
            "left out",
            format!("<!doctype html><meta charset=utf-8><title>T</title>{content}"),
            "||2|3",
        ),
        (
            "written in order",
            format!(
                "<!doctype html><html lang=en><head><meta charset=utf-8><title>T</title></head><body class=a>{content}</body></html>"
            ),
            "en|a|2|3",
        ),
    ] {
        let (execution, shown) = run_document(&html);
        assert_eq!(execution["status"], "executed", "{label}: {execution}");
        let shown = shown.expect("button").to_string();
        assert!(shown.contains(expected), "{label}: {shown}");
    }
}

#[test]
fn a_document_that_proves_too_little_says_why_and_stays_static() {
    let start = "<!doctype html><meta charset=utf-8><html><head><title>T</title>";
    let content = "<main><button id=tab>Static</button></main><script src=site.js></script>";
    for (html, reason) in [
        (
            format!("{start}<script>document.title = 'ran';</script>"),
            "the static document has no shipped body markup",
        ),
        (
            format!("{start}</head><body>{content}<div class='"),
            "cannot parse HTML document completely",
        ),
        (
            format!("{start}</head><body>{content}<script src=a src=b></script></body></html>"),
            "cannot parse HTML document completely",
        ),
    ] {
        let (execution, _) = run_document(&html);
        assert_ne!(execution["status"], "executed", "{html}");
        let said = execution["reason"].as_str().unwrap_or_default();
        assert!(said.contains(reason), "{html}: {execution}");
    }
}

#[test]
fn a_repeated_html_or_body_tag_keeps_the_first_values_in_the_model_and_in_the_run() {
    let page = |script: &str| {
        format!(
            "<!doctype html><html lang=en><head><title>T</title></head><body class=page title='A &amp; B'><html lang=ko dir=ltr><body class=other id=orders title=late><main><button id=tab>Static</button></main>{script}</body></html>"
        )
    };
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    let script = "const facts = (node) => node.getAttributeNames().sort()
        .map((name) => name + '=' + node.getAttribute(name)).join(' ');
        document.querySelector('#tab').textContent =
          facts(document.documentElement) + '|' + facts(document.body);";
    write_static_fixture(root, script, "");
    let project = root.join("static-project");
    let map = |html: String| {
        fs::write(project.join("index.html"), html).expect("document");
        let model = dui_lang_html::extract(&project, Path::new("index.html")).expect("model");
        serde_json::to_value(&model).expect("model json")
    };
    // A script could change the attributes, so only a page without one proves them statically.
    let shipped = map(page("")).pointer("/components/0/root").cloned();
    let shipped = shipped.expect("static document");
    let model = map(page("<script src=site.js></script>"));
    fs::write(
        root.join("static-model/source-model.json"),
        model.to_string(),
    )
    .expect("model");
    let out = root.join("expanded.json");
    let (response, stderr) = run_static_expand(root, &out, &["--execute"]);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{response} {stderr}"
    );
    let executed = expanded_root(&out, "index.html#document");
    // What the scripts of the page read.
    let tab = element_with_id(&executed, "tab")
        .expect("button")
        .to_string();
    assert!(
        tab.contains("dir=ltr lang=en|class=page id=orders title=A & B"),
        "{tab}"
    );
    let props = |tree: &Value, tag: &str, names: &[&str]| {
        let element = find_element_by_tag(tree, tag).expect("element");
        let value = |name: &&str| element["props"][*name]["value"].clone();
        names.iter().map(value).collect::<Vec<_>>()
    };
    for (tag, names, expected) in [
        ("html", &["lang", "dir"][..], &["en", "ltr"][..]),
        (
            "body",
            &["class", "id", "title"],
            &["page", "orders", "A & B"],
        ),
    ] {
        assert_eq!(props(&shipped, tag, names), expected, "static {tag}");
        assert_eq!(props(&executed, tag, names), expected, "executed {tag}");
    }
}
