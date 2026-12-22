//! The clipboard interface and where it exists.

use crate::expanded::expanded_text_by_id;
use crate::fixture::{run_expand, write_fixture};
use serde_json::Value;
use std::{fs, process::Command};

#[test]
fn secure_context_exposes_clipboard_api_records_writes_and_denies_reads() {
    let sentinel = "dui-clipboard-sandbox-sentinel-892";
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        &format!(
            r#"
const main = document.createElement('main');
main.id = 'executed-card';
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const out = document.createElement('p');
out.id = 'clipboard-summary';
main.appendChild(out);
document.body.appendChild(main);

let illegalConstructorThrew = false;
try {{
  new Clipboard();
}} catch (error) {{
  illegalConstructorThrew = error instanceof TypeError;
}}

const checks = [
  window.isSecureContext === true,
  'clipboard' in navigator,
  navigator.clipboard === navigator.clipboard,
  navigator.clipboard instanceof Clipboard,
  navigator.clipboard instanceof EventTarget,
  Object.prototype.toString.call(navigator.clipboard) === '[object Clipboard]',
  typeof navigator.clipboard.readText === 'function',
  typeof navigator.clipboard.writeText === 'function',
  typeof navigator.clipboard.read === 'function',
  typeof navigator.clipboard.write === 'function',
  illegalConstructorThrew,
];

(async () => {{
  const writeTextResult = await navigator.clipboard.writeText('{sentinel}');
  const item = new ClipboardItem({{ 'text/plain': 'rich-payload' }});
  const writeResult = await navigator.clipboard.write([item]);
  let readTextError = 'none';
  try {{
    await navigator.clipboard.readText();
  }} catch (error) {{
    readTextError = `${{error instanceof DOMException}}:${{error?.name}}`;
  }}
  let readError = 'none';
  try {{
    await navigator.clipboard.read();
  }} catch (error) {{
    readError = `${{error instanceof DOMException}}:${{error?.name}}`;
  }}
  let missingArgError = 'none';
  try {{
    await navigator.clipboard.writeText();
  }} catch (error) {{
    missingArgError = error?.name ?? 'unknown';
  }}
  out.textContent = `shape=${{checks.every(Boolean)}} wt=${{writeTextResult === undefined}} w=${{writeResult === undefined}} rt=${{readTextError}} r=${{readError}} arg=${{missingArgError}}`;
}})();
"#
        ),
    );

    let out = directory.path().join("clipboard-secure.json");
    let report_path = directory.path().join("clipboard-secure-report.json");
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &[
            "--execute",
            "--execution-report",
            report_path.to_str().expect("report path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");

    let expanded = fs::read_to_string(&out).expect("expanded json");
    let summary = expanded_text_by_id(
        &expanded,
        "src/routes/login.tsx#LoginCard",
        "clipboard-summary",
    )
    .expect("clipboard summary element");
    assert_eq!(
        summary,
        "shape=true wt=true w=true rt=true:NotAllowedError r=true:NotAllowedError arg=TypeError",
        "unexpected clipboard summary: {summary}"
    );

    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    assert_eq!(report["settled"], true);
    assert_eq!(report["input"]["isSecureContext"], true);
    let writes = report["clipboard"]["writes"]
        .as_array()
        .expect("clipboard writes array");
    assert_eq!(writes.len(), 2, "{report}");
    assert_eq!(writes[0]["method"], "writeText");
    assert_eq!(writes[0]["text"], sentinel);
    assert_eq!(writes[1]["method"], "write");
    assert_eq!(
        writes[1]["items"][0]["types"],
        serde_json::json!(["text/plain"])
    );

    let reads = report["clipboard"]["reads"]
        .as_array()
        .expect("clipboard reads array");
    assert_eq!(reads.len(), 2, "{report}");
    assert_eq!(reads[0]["method"], "readText");
    assert_eq!(reads[0]["status"], "denied");
    assert_eq!(reads[0]["error"], "NotAllowedError");
    assert_eq!(reads[1]["method"], "read");
    assert_eq!(reads[1]["status"], "denied");
    assert_eq!(reads[1]["error"], "NotAllowedError");

    if let Ok(output) = Command::new("pbpaste").output()
        && output.status.success()
    {
        assert_ne!(
            output.stdout,
            sentinel.as_bytes(),
            "sandbox must never write to the host clipboard"
        );
    }
}

#[test]
fn clipboard_api_follows_origin_trustworthiness_for_loopback_and_insecure_http() {
    let cases = [
        ("http://127.0.0.1:4173/demo", true),
        ("http://localhost:3000/demo", true),
        ("http://[::1]:8080/demo", true),
        ("http://example.com/demo", false),
    ];

    for (index, (base_url, expect_secure)) in cases.iter().enumerate() {
        let directory = tempfile::tempdir().expect("tempdir");
        write_fixture(
            directory.path(),
            r#"
const main = document.createElement('main');
main.id = 'executed-card';
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const out = document.createElement('p');
out.id = 'origin-summary';
const hasClipboard = 'clipboard' in navigator;
const hasWriteText = typeof navigator.clipboard?.writeText === 'function';
const hasClass = typeof Clipboard === 'function' && typeof ClipboardItem === 'function';
out.textContent = `secure=${window.isSecureContext} in=${hasClipboard} writeText=${hasWriteText} ctor=${hasClass}`;
main.appendChild(out);
document.body.appendChild(main);
"#,
        );

        let out = directory
            .path()
            .join(format!("clipboard-origin-{index}.json"));
        let report_path = directory
            .path()
            .join(format!("clipboard-origin-report-{index}.json"));
        let (response, stderr) = run_expand(
            directory.path(),
            &out,
            &[
                "--execute",
                "--execute-base-url",
                base_url,
                "--execution-report",
                report_path.to_str().expect("report path"),
            ],
        );
        assert_eq!(response["status"], "ok", "{base_url}: {stderr}");
        assert_eq!(
            response["execution"]["status"], "executed",
            "{base_url}: {response}"
        );

        let expanded = fs::read_to_string(&out).expect("expanded json");
        let summary = expanded_text_by_id(
            &expanded,
            "src/routes/login.tsx#LoginCard",
            "origin-summary",
        )
        .expect("origin summary element");
        let expected = format!(
            "secure={expect_secure} in={expect_secure} writeText={expect_secure} ctor={expect_secure}"
        );
        assert_eq!(summary, expected, "unexpected summary for {base_url}");

        let report: Value =
            serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
        assert_eq!(
            report["input"]["isSecureContext"], *expect_secure,
            "{base_url}"
        );
    }
}
