//! The confined server worker.

mod compression;
mod entry;
mod inputs;
mod request;
use super::run_timer_fixture;
use crate::BrowserlessRenderer;
use dui_ports::{BrowserlessServerRenderJob, Renderer as _};
use std::{fs, time::Duration};

fn server_fixture(entry_source: &str) -> (tempfile::TempDir, BrowserlessServerRenderJob) {
    let directory = tempfile::tempdir().expect("fixture");
    let build = directory.path().join("build");
    fs::create_dir_all(&build).expect("build");
    let entry = build.join("server-entry.cjs");
    fs::write(&entry, entry_source).expect("server entry");
    let state = serde_json::json!({
        "serverReadRoots": [build.canonicalize().expect("canonical build")],
        "serverRoute": "/users/[id]",
        "serverContract": {"export":"handler","construct":"direct","invoke":"node"},
        "serverRouteMatcher": {
            "page": "/users/[id]",
            "regex": "^/users/([^/]+?)(?:/)?$",
            "namedRegex": "^/users/(?<nxtPid>[^/]+?)(?:/)?$",
            "routeKeys": {"nxtPid":"nxtPid"}
        },
        "environment": {"resources": {}}
    });
    (
        directory,
        BrowserlessServerRenderJob {
            build_output_root: build,
            server_entry: entry,
            request_url: "/users/42".into(),
            state,
            timeout: Duration::from_secs(10),
            memory_cap_bytes: 512 * 1024 * 1024,
            output_size_cap_bytes: 64 * 1024 * 1024,
            cancellation: None,
        },
    )
}

#[test]
fn server_failure_keeps_only_the_application_frames_and_recovers() {
    let (_directory, job) = server_fixture(
        r#"exports.handler = function list() {
            throw new Error("missing item 📦");
        };"#,
    );
    let mut renderer = BrowserlessRenderer::new();
    let failed = renderer
        .render_browserless_server(&job)
        .expect("server reply")
        .output;
    let error = &failed["error"];
    assert_eq!(failed["status"], 0, "{failed}");
    assert_eq!(error["message"], "missing item 📦");
    let frames = error["stack"].as_array().expect("application stack");
    assert_eq!(frames[0], "Error: missing item 📦");
    assert!(
        frames.iter().any(|f| f
            .as_str()
            .is_some_and(|s| s.contains("at list (") && s.contains("server-entry.cjs:2:"))),
        "{frames:?}"
    );
    assert!(frames.len() <= 8);
    for frame in frames {
        let line = frame.as_str().expect("frame");
        assert!(
            !line.contains("dui-runtime")
                && !line.contains("server-worker.js")
                && !line.contains("node:"),
            "{line}"
        );
    }

    let (_updated, ok) =
        server_fixture(r#"exports.handler = (_, res) => res.end("<p>Ready</p>");"#);
    let recovered = renderer
        .render_browserless_server(&ok)
        .expect("fresh server reply")
        .output;
    assert_eq!(recovered["status"], 200);
    assert_eq!(recovered["html"], "<p>Ready</p>");
    assert!(
        recovered
            .get("error")
            .is_none_or(serde_json::Value::is_null)
    );
}

#[test]
fn server_and_client_share_the_clock_before_module_initialization() {
    let sample = r#"
const now = new Date();
const methods = Object.getOwnPropertyDescriptors(Date);
class Derived extends Date {}
const evidence = [
  now.toISOString(), Date.now(), Date() === now.toString(),
  new Derived().getTime(), new Date(0).getTime(), new Date("2000-01-01").getUTCFullYear(),
  methods.parse.value("1970-01-01"), methods.UTC.value(1970, 0, 1), Number.isNaN(new Date(undefined).getTime()),
  new Derived() instanceof Date, now.constructor === Date,
].join("|");
"#;
    let expected =
        "2025-01-01T00:00:00.000Z|1735689600000|true|1735689600000|0|2000|0|0|true|true|true";
    let (_directory, job) = server_fixture(&format!(
        "{sample}\nexports.handler = (_, res) => res.end('<main>' + evidence + '</main>');"
    ));
    let mut renderer = BrowserlessRenderer::new();
    let output = renderer
        .render_browserless_server(&job)
        .expect("server render");
    assert_eq!(output.output["html"], format!("<main>{expected}</main>"));
    let client = run_timer_fixture(&format!("{sample}\ndocument.body.textContent = evidence;"));
    assert_eq!(client["completedWithoutFatalError"], true, "{client}");
    assert!(
        client["html"]
            .as_str()
            .expect("client html")
            .contains(&format!("<body>{expected}</body>"))
    );
}

#[test]
fn time_filtered_server_markup_and_client_branch_match_without_hiding_errors() {
    let (_directory, job) = server_fixture(
        r#"const cutoff = Date.parse('2025-01-02T00:00:00Z');
const content = Date.now() < cutoff ? '<p>Open</p>' : '<ul><li>Expired</li></ul>';
exports.handler = (_, res) => res.end('<main>' + content + '</main>');"#,
    );
    let mut renderer = BrowserlessRenderer::new();
    let output = renderer
        .render_browserless_server(&job)
        .expect("server render");
    let markup = output.output["html"].as_str().expect("markup");
    assert_eq!(markup, "<main><p>Open</p></main>");
    for (cutoff, succeeds) in [("2025-01-02", true), ("2024-12-31", false)] {
        let client = run_timer_fixture(&format!(
            r#"document.body.innerHTML = '{markup}';
const branch = new Date() < new Date('{cutoff}') ? 'p' : 'ul';
if (!document.querySelector('main > ' + branch)) throw new Error('different branch');"#,
        ));
        assert_eq!(client["completedWithoutFatalError"], succeeds, "{client}");
        if !succeeds {
            assert!(
                client["failure"]["error"]["message"]
                    .as_str()
                    .expect("error")
                    .contains("different branch")
            );
        }
    }
}

#[test]
fn retained_external_bytes_fail_after_the_handler_and_match_the_last_sample() {
    let (_directory, mut job) = server_fixture(
        r#"exports.handler = (_, res) => {
  globalThis.retained = new Uint8Array(64 * 1024 * 1024);
  res.end('done');
};"#,
    );
    job.memory_cap_bytes = 64 * 1024 * 1024;
    let output = BrowserlessRenderer::new()
        .render_browserless_server(&job)
        .expect("structured memory failure")
        .output;
    let error = &output["error"];
    assert_eq!(error["code"], "memory-cap-exceeded", "{output}");
    assert_eq!(error["checkpoint"], "render-complete", "{output}");
    let checks = output["memory"]["checkpoints"].as_array().expect("samples");
    let last = checks.last().expect("final sample");
    assert_eq!(last["checkpoint"], error["checkpoint"]);
    assert_eq!(last["measuredBytes"], error["measuredBytes"]);
    assert_eq!(last, &output["memory"]["peak"]);
    // A server entry keeps its collection at every checkpoint.
    assert!(checks.iter().all(|sample| sample["collected"] == true));
    let external = last["externalBytes"].as_u64().expect("external");
    assert!(external >= job.memory_cap_bytes);
    assert_eq!(
        last["measuredBytes"],
        external + last["heapBytes"].as_u64().expect("heap")
    );
}

#[test]
fn server_worker_memory_cap_reports_the_measured_heap_and_checkpoint() {
    let (_directory, mut job) = server_fixture(
        r#"exports.handler = (req, res) => {
  res.statusCode = 200;
  res.end('<!doctype html><html><body>memory</body></html>');
};
"#,
    );
    job.memory_cap_bytes = 1024 * 1024;
    let mut renderer = BrowserlessRenderer::new();
    let output = renderer
        .render_browserless_server(&job)
        .expect("structured memory failure");
    super::limits::check_memory_evidence(&output.output);
    let error = output.output["error"].as_object().expect("memory error");
    assert_eq!(error["code"], "memory-cap-exceeded", "{error:?}");
    assert_eq!(error["capBytes"], 1024 * 1024, "{error:?}");
    assert!(
        error["measuredBytes"].as_u64().unwrap_or_default() > 1024 * 1024,
        "{error:?}"
    );
    assert!(
        error["message"]
            .as_str()
            .is_some_and(|message| message.contains("heap+external")
                && message.contains("bytes exceeds 1048576 bytes at checkpoint")),
        "{error:?}"
    );
    assert!(
        output.output["memory"]["checkpoints"]
            .as_array()
            .is_some_and(|checkpoints| !checkpoints.is_empty()),
        "{}",
        output.output
    );
}

#[test]
fn server_worker_renders_node_style_route_html_in_process() {
    let (_directory, mut job) = server_fixture(
        r#"exports.handler = (req, res) => {
  res.statusCode = 200;
  res.setHeader('content-type', 'text/html; charset=utf-8');
  res.end('<!doctype html><html><body><main>dynamic user ' + req.url + '</main></body></html>');
};
"#,
    );
    job.request_url = "/users/42?tab=profile".into();
    let mut renderer = BrowserlessRenderer::new();
    let output = renderer
        .render_browserless_server(&job)
        .expect("server render");
    super::limits::check_memory_evidence(&output.output);
    assert_eq!(output.output["status"], 200);
    assert!(
        output.output["html"]
            .as_str()
            .expect("html")
            .contains("dynamic user /users/42?tab=profile")
    );
    assert_eq!(
        output.output["diagnostics"]["unresolvedInputs"]
            .as_array()
            .expect("unresolved")
            .len(),
        0
    );
}

#[test]
fn server_worker_renders_fetch_style_route_html_with_request_inputs() {
    let (_directory, mut job) = server_fixture(
        r#"exports.respond = async (request, context) => {
  const url = new URL(request.url);
  context.waitUntil(Promise.resolve());
  const res = '<!doctype html><html><body>' + request.method + ' ' + url.pathname + url.search + ' cookie=' + request.headers.get('cookie') + '</body></html>';
  return new Response(res, { status: 200, headers: { 'content-type': 'text/html; charset=utf-8' } });
};
"#,
    );
    job.request_url = "/users/42".into();
    job.state["serverContract"] =
        serde_json::json!({"export":"respond","construct":"direct","invoke":"respond"});
    job.state["request"] = serde_json::json!({
        "method": "POST",
        "cookies": {"session":"mock-session"},
        "searchParams": {"tab":["profile"]},
        "provenance": {"cookies":"mock","searchParams":"mock"}
    });
    let mut renderer = BrowserlessRenderer::new();
    let output = renderer
        .render_browserless_server(&job)
        .expect("server render");
    assert_eq!(output.output["status"], 200);
    let html = output.output["html"].as_str().expect("html");
    assert!(
        html.contains("POST /users/42?tab=profile cookie=session=mock-session"),
        "{html}"
    );
    assert!(
        output.output["diagnostics"]["appliedInputs"]
            .as_array()
            .expect("applied inputs")
            .iter()
            .any(|input| input["type"] == "cookies" && input["provenance"] == "mock"),
        "{}",
        output.output
    );
}

#[test]
fn server_worker_loads_an_es_module_handler_entry() {
    let (_directory, mut job) = server_fixture(
            "await Promise.resolve();
export async function respond(request) {
  return new Response('<!doctype html><html><body>esm ' + new URL(request.url).pathname + '</body></html>');
}
",
        );
    let esm_entry = job
        .server_entry
        .parent()
        .expect("entry parent")
        .join("server-entry.mjs");
    fs::rename(&job.server_entry, &esm_entry).expect("rename esm entry");
    job.server_entry = esm_entry;
    job.state["serverContract"] =
        serde_json::json!({"export":"respond","construct":"direct","invoke":"respond"});
    let mut renderer = BrowserlessRenderer::new();
    let output = renderer
        .render_browserless_server(&job)
        .expect("server render");
    assert_eq!(output.output["status"], 200);
    assert!(
        output.output["html"]
            .as_str()
            .expect("html")
            .contains("esm /users/42"),
        "{}",
        output.output
    );
}

#[test]
fn server_worker_permission_boundary_blocks_processes_workers_and_outside_reads() {
    let (directory, mut job) = server_fixture(
        r#"const results = {};
for (const name of ['net', 'http', 'child_process', 'worker_threads']) {
  try {
    const mod = require('node:' + name);
    if (name === 'net') mod.connect(9, '127.0.0.1');
    if (name === 'http') mod.get('http://127.0.0.1/');
    if (name === 'child_process') mod.execSync('echo no');
    if (name === 'worker_threads') new mod.Worker('console.log(1)', { eval: true });
    results[name] = 'unexpected-ok';
  } catch (error) {
    results[name] = `${error.code || 'ERROR'}:${error.message}`;
  }
}
try {
  require(process.env.OUTSIDE_MODULE);
  results.outsideModule = 'unexpected-ok';
} catch (error) {
  results.outsideModule = `${error.code || 'ERROR'}:${error.message}`;
}
try {
  require('node:fs').writeFileSync(process.env.OUTSIDE_WRITE, 'no');
  results.outsideWrite = 'unexpected-ok';
} catch (error) {
  results.outsideWrite = `${error.code || 'ERROR'}:${error.message}`;
}
exports.handler = async (req, res) => {
  for (const name of ['net', 'http', 'child_process', 'worker_threads']) {
    try {
      await import('node:' + name);
      results['import:' + name] = 'unexpected-ok';
    } catch (error) {
      results['import:' + name] = `${error.code || 'ERROR'}:${error.message}`;
    }
    try {
      process.getBuiltinModule('node:' + name);
      results['builtin:' + name] = 'unexpected-ok';
    } catch (error) {
      results['builtin:' + name] = `${error.code || 'ERROR'}:${error.message}`;
    }
  }
  try {
    new WebSocket('ws://127.0.0.1/');
    results.websocket = 'unexpected-ok';
  } catch (error) {
    results.websocket = `${error.code || 'ERROR'}:${error.message}`;
  }
  res.statusCode = 200;
  res.end('<!doctype html><html><body><script type="application/json" id="result">' + JSON.stringify(results).replaceAll('<', '\u003c') + '</script></body></html>');
};
"#,
    );
    let outside = directory.path().join("outside");
    fs::create_dir_all(&outside).expect("outside");
    let outside_module = outside.join("outside.cjs");
    fs::write(&outside_module, "module.exports = 1;").expect("outside module");
    let outside_write = outside.join("written.txt");
    job.state["environment"]["outsideModule"] = serde_json::json!(outside_module);
    job.state["environment"]["outsideWrite"] = serde_json::json!(outside_write);
    let original = fs::read_to_string(&job.server_entry).expect("entry");
    fs::write(
        &job.server_entry,
        format!(
            "process.env.OUTSIDE_MODULE = {}; process.env.OUTSIDE_WRITE = {};
{original}",
            serde_json::to_string(&outside_module.to_string_lossy()).expect("json"),
            serde_json::to_string(&outside_write.to_string_lossy()).expect("json")
        ),
    )
    .expect("wrapped entry");
    let mut renderer = BrowserlessRenderer::new();
    let output = renderer
        .render_browserless_server(&job)
        .expect("server render");
    let html = output.output["html"].as_str().expect("html").to_owned();
    for name in ["net", "http", "child_process", "worker_threads"] {
        for prefix in ["", "import:", "builtin:"] {
            let key = format!("{prefix}{name}");
            assert!(
                html.contains(&format!("&quot;{key}&quot;:&quot;ERR_DUI_BLOCKED_BUILTIN"))
                    || html.contains(&format!("\"{key}\":\"ERR_DUI_BLOCKED_BUILTIN")),
                "{key} was not blocked: {html}"
            );
        }
    }
    assert!(
        html.contains("&quot;websocket&quot;:&quot;ERR_DUI_BLOCKED_NETWORK")
            || html.contains("\"websocket\":\"ERR_DUI_BLOCKED_NETWORK"),
        "WebSocket was not blocked: {html}"
    );
    assert!(
        html.contains("outsideModule")
            && (html.contains("ERR_ACCESS_DENIED") || html.contains("ERR_DUI_CONFINED_FS")),
        "outside module read was not denied: {html}"
    );
    assert!(
        html.contains("outsideWrite")
            && (html.contains("ERR_ACCESS_DENIED") || html.contains("ERR_DUI_CONFINED_FS")),
        "outside write was not denied: {html}"
    );
    assert!(
        !outside_write.exists(),
        "server wrote outside its temp directory"
    );
}

#[test]
fn server_worker_rejects_a_wrong_route_before_invoking_the_entry() {
    let (_directory, mut job) =
        server_fixture("exports.handler=(req,res)=>{res.end('<html>wrong</html>')};\n");
    job.request_url = "/other-route".into();
    let mut renderer = BrowserlessRenderer::new();
    let output = renderer
        .render_browserless_server(&job)
        .expect("server render output");
    assert_eq!(output.output["status"], 0);
    assert_eq!(
        output.output["diagnostics"]["unresolvedInputs"][0]["type"],
        "route-mismatch"
    );
    assert_eq!(output.output["html"], "");
}

#[test]
fn server_worker_rejects_a_route_without_official_matcher() {
    let (_directory, mut job) = server_fixture(
        "exports.handler=(req,res)=>{res.end('<html>wrong</html>')};
",
    );
    job.state["serverRouteMatcher"] = serde_json::Value::Null;
    let mut renderer = BrowserlessRenderer::new();
    let output = renderer
        .render_browserless_server(&job)
        .expect("server render output");
    assert_eq!(output.output["status"], 0);
    assert_eq!(
        output.output["diagnostics"]["unresolvedInputs"][0]["type"],
        "route-matcher-missing"
    );
    assert_eq!(output.output["html"], "");
}
