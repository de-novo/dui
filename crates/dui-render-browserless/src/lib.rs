//! Browserless JavaScript execution probe behind the existing `Renderer` port.
//!
//! The adapter executes the already-built client module graph in a short-lived Node
//! process. It never starts a browser, app server, emulator, or dev server. The worker
//! bundle is self-contained apart from Node itself and is written only to a temporary
//! execution directory.

use dui_ports::{
    BrowserlessExecutionJob, BrowserlessExecutionOutput, BrowserlessServerRenderJob,
    BrowserlessServerRenderOutput, Renderer,
};
use serde_json::Value;
use std::{
    error::Error,
    fmt, fs,
    io::ErrorKind,
    path::PathBuf,
    process::{Child, Command, Output, Stdio},
    sync::{Arc, atomic::Ordering},
    thread,
    time::{Duration, Instant},
};

const WORKER: &str = include_str!(concat!(env!("OUT_DIR"), "/browserless-worker.js"));
const SERVER_WORKER: &str = include_str!(concat!(env!("OUT_DIR"), "/browserless-server-worker.js"));
const XHR_SYNC_WORKER_STUB: &str = "\"use strict\";\n// Network-capable sync XHR is disabled in dui's sandbox.\nprocess.exit(0);\n";

#[derive(Debug)]
struct ExecutionError(String);

impl fmt::Display for ExecutionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.description())
    }
}

impl ExecutionError {
    fn description(&self) -> &str {
        &self.0
    }
}

impl Error for ExecutionError {}

fn execution_error(reason: impl Into<String>) -> Box<dyn Error> {
    Box::new(ExecutionError(reason.into()))
}

#[derive(Default)]
pub struct BrowserlessRenderer {
    node: Option<PathBuf>,
}

impl BrowserlessRenderer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_node(node: PathBuf) -> Self {
        Self { node: Some(node) }
    }

    fn node(&self) -> PathBuf {
        self.node.clone().unwrap_or_else(|| PathBuf::from("node"))
    }
}

#[cfg(target_os = "linux")]
fn rss_bytes(pid: u32) -> Option<u64> {
    let status = fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    let line = status.lines().find(|line| line.starts_with("VmRSS:"))?;
    let kb = line.split_whitespace().nth(1)?.parse::<u64>().ok()?;
    Some(kb.saturating_mul(1024))
}

#[cfg(not(target_os = "linux"))]
fn rss_bytes(pid: u32) -> Option<u64> {
    let output = Command::new("ps")
        .args(["-o", "rss=", "-p"])
        .arg(pid.to_string())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let kb = String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse::<u64>()
        .ok()?;
    Some(kb.saturating_mul(1024))
}

fn resolve_program(program: &std::path::Path) -> PathBuf {
    if program.is_absolute() || program.components().count() > 1 {
        return program.to_path_buf();
    }
    let Some(paths) = std::env::var_os("PATH") else {
        return program.to_path_buf();
    };
    for directory in std::env::split_paths(&paths) {
        let candidate = directory.join(program);
        if candidate.is_file() {
            return candidate;
        }
    }
    program.to_path_buf()
}

fn old_space_mebibytes(memory_cap_bytes: u64) -> u64 {
    let mib = memory_cap_bytes / (1024 * 1024);
    (mib.saturating_mul(3) / 4).clamp(64, 384)
}

fn posix_locale(language: &str) -> String {
    let mut locale = language.replace('-', "_");
    if !locale.contains('.') {
        locale.push_str(".UTF-8");
    }
    locale
}

fn run_bounded_process(
    mut child: Child,
    timeout: Duration,
    memory_cap_bytes: u64,
    cancellation: Option<&Arc<std::sync::atomic::AtomicBool>>,
) -> Result<Output, Box<dyn Error>> {
    let started = Instant::now();
    let mut killed_reason = None;
    loop {
        if child.try_wait()?.is_some() {
            break;
        }
        let pid = child.id();
        let cancelled = cancellation
            .is_some_and(|flag| flag.load(Ordering::Relaxed))
            .then(|| "execution-cancelled: stale hot-reload generation".to_owned());
        if let Some(reason) = cancelled
            .or_else(|| terminated_reason(started, timeout, rss_bytes(pid), memory_cap_bytes))
        {
            let _ = child.kill();
            killed_reason = Some(reason);
            break;
        }
        thread::sleep(Duration::from_millis(5));
    }
    let output = child.wait_with_output()?;
    if let Some(reason) = killed_reason {
        return Err(execution_error(reason));
    }
    Ok(output)
}

fn permission_path(path: &std::path::Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| {
        let Some(parent) = path.parent().and_then(|parent| parent.canonicalize().ok()) else {
            return path.to_path_buf();
        };
        path.file_name()
            .map(|name| parent.join(name))
            .unwrap_or(parent)
    })
}

fn terminated_reason(
    started: Instant,
    timeout: Duration,
    rss: Option<u64>,
    memory_cap_bytes: u64,
) -> Option<String> {
    if started.elapsed() > timeout {
        return Some(format!("timeout-exceeded after {} ms", timeout.as_millis()));
    }
    if let Some(rss) = rss
        && rss > memory_cap_bytes
    {
        return Some(format!(
            "memory-cap-exceeded: rss {} bytes exceeds {} bytes",
            rss, memory_cap_bytes
        ));
    }
    None
}

impl Renderer for BrowserlessRenderer {
    fn capture(
        &mut self,
        _spec: &Value,
        _input: &Value,
        _width: u32,
        _image: &std::path::Path,
    ) -> Result<Value, Box<dyn Error>> {
        Err(execution_error(
            "browserless execution is a DOM probe, not a pixel capture renderer",
        ))
    }

    fn execute_browserless(
        &mut self,
        job: &BrowserlessExecutionJob,
    ) -> Result<BrowserlessExecutionOutput, Box<dyn Error>> {
        let directory = tempfile::tempdir()?;
        let worker = directory.path().join("worker.js");
        fs::write(&worker, WORKER)?;
        // jsdom resolves this file at module initialization. It is never used because the
        // controlled XHR below is installed before application code runs; the stub exists
        // only to satisfy that resolution without carrying a network-capable worker.
        fs::write(
            directory.path().join("xhr-sync-worker.js"),
            XHR_SYNC_WORKER_STUB,
        )?;
        let state = directory.path().join("state.json");
        fs::write(&state, serde_json::to_vec(&job.state)?)?;
        let output_path = directory.path().join("execution.json");
        let mut command = Command::new(resolve_program(&self.node()));
        command
            .arg("--experimental-vm-modules")
            .arg(format!(
                "--max-old-space-size={}",
                old_space_mebibytes(job.memory_cap_bytes)
            ))
            .arg(&worker)
            .arg("--html")
            .arg(&job.html)
            .arg("--root")
            .arg(&job.artifact_root)
            .arg("--out")
            .arg(&output_path)
            .arg("--base-url")
            .arg(&job.base_url)
            .arg("--width")
            .arg(job.width.to_string())
            .arg("--height")
            .arg(job.height.to_string())
            .arg("--state-json")
            .arg(&state);
        if let Some(project_root) = &job.project_root {
            command.arg("--project-root").arg(project_root);
        }
        if let Some(module) = &job.module {
            command.arg("--module").arg(module);
        }
        if let Some(bootstrap) = &job.bootstrap_js {
            command.arg("--bootstrap-js").arg(bootstrap);
        }
        if let Some(measurements) = &job.measurement_feedback {
            command.arg("--measurements").arg(measurements);
        }
        if let Some(probe_global) = &job.probe_global {
            command.arg("--probe-global").arg(probe_global);
        }
        if job.document_scripts {
            command.arg("--document-scripts");
        }
        if job.shell_classic_scripts {
            command.arg("--shell-classic-scripts");
        }
        command
            .current_dir(&job.artifact_root)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .env_clear()
            .env("TZ", "UTC")
            .env("HOME", directory.path());
        if let Some(language) = job
            .state
            .get("environment")
            .and_then(Value::as_object)
            .and_then(|environment| environment.get("language"))
            .and_then(Value::as_str)
        {
            let locale = posix_locale(language);
            command.env("LC_ALL", &locale).env("LANG", locale);
        }
        let child = command.spawn()?;
        let output = run_bounded_process(
            child,
            job.timeout,
            job.memory_cap_bytes,
            job.cancellation.as_ref(),
        )?;
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        if !output.status.success() {
            return Err(execution_error(format!(
                "execution-crashed: worker exited with {}: {}",
                output.status,
                stderr.trim()
            )));
        }
        let metadata = fs::metadata(&output_path).map_err(|error| {
            std::io::Error::new(
                ErrorKind::NotFound,
                format!("execution-crashed: no output tree: {error}"),
            )
        })?;
        if metadata.len() > job.output_size_cap_bytes {
            return Err(execution_error(format!(
                "output-size-cap-exceeded: {} bytes exceeds {} bytes",
                metadata.len(),
                job.output_size_cap_bytes
            )));
        }
        let bytes = fs::read(&output_path)?;
        let value: Value = serde_json::from_slice(&bytes)?;
        if let Some(module_error) = value.get("moduleError").and_then(Value::as_object) {
            let message = module_error
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("unknown module error");
            return Err(execution_error(format!("execution-crashed: {message}")));
        }
        Ok(BrowserlessExecutionOutput {
            output: value,
            stderr: stderr.to_string(),
        })
    }

    fn render_browserless_server(
        &mut self,
        job: &BrowserlessServerRenderJob,
    ) -> Result<BrowserlessServerRenderOutput, Box<dyn Error>> {
        let directory = tempfile::tempdir()?;
        let worker = directory.path().join("server-worker.js");
        fs::write(&worker, SERVER_WORKER)?;
        let state = directory.path().join("state.json");
        fs::write(&state, serde_json::to_vec(&job.state)?)?;
        let output_path = directory.path().join("server-render.json");
        let temp_root = permission_path(directory.path());
        let mut read_roots = vec![
            temp_root.clone(),
            permission_path(&job.build_output_root),
            permission_path(&job.server_entry),
        ];
        if let Some(values) = job.state.get("serverReadRoots").and_then(Value::as_array) {
            read_roots.extend(
                values
                    .iter()
                    .filter_map(Value::as_str)
                    .map(std::path::Path::new)
                    .map(permission_path),
            );
        }
        read_roots.sort();
        read_roots.dedup();
        let mut command = Command::new(resolve_program(&self.node()));
        command.arg("--permission");
        for root in read_roots {
            command.arg(format!("--allow-fs-read={}", root.display()));
        }
        command
            .arg(format!("--allow-fs-write={}", temp_root.display()))
            .arg(format!(
                "--max-old-space-size={}",
                old_space_mebibytes(job.memory_cap_bytes)
            ))
            .arg(permission_path(&worker))
            .arg("--root")
            .arg(permission_path(&job.build_output_root))
            .arg("--entry")
            .arg(permission_path(&job.server_entry))
            .arg("--url")
            .arg(&job.request_url)
            .arg("--state-json")
            .arg(permission_path(&state))
            .arg("--out")
            .arg(permission_path(&output_path))
            .current_dir(permission_path(&job.build_output_root))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .env_clear()
            .env("TZ", "UTC")
            .env("HOME", directory.path())
            .env("NODE_ENV", "production");
        let child = command.spawn()?;
        let output = run_bounded_process(
            child,
            job.timeout,
            job.memory_cap_bytes,
            job.cancellation.as_ref(),
        )?;
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        if !output.status.success() {
            return Err(execution_error(format!(
                "execution-crashed: server worker exited with {}: {}",
                output.status,
                stderr.trim()
            )));
        }
        let metadata = fs::metadata(&output_path).map_err(|error| {
            std::io::Error::new(
                ErrorKind::NotFound,
                format!("execution-crashed: no server-render output: {error}"),
            )
        })?;
        if metadata.len() > job.output_size_cap_bytes {
            return Err(execution_error(format!(
                "output-size-cap-exceeded: {} bytes exceeds {} bytes",
                metadata.len(),
                job.output_size_cap_bytes
            )));
        }
        let value: Value = serde_json::from_slice(&fs::read(&output_path)?)?;
        Ok(BrowserlessServerRenderOutput {
            output: value,
            stderr,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_space_leaves_headroom_inside_the_rss_cap() {
        assert_eq!(old_space_mebibytes(512 * 1024 * 1024), 384);
        assert_eq!(old_space_mebibytes(64 * 1024 * 1024), 64);
    }

    #[test]
    fn posix_locale_preserves_the_selected_bcp47_tag() {
        assert_eq!(posix_locale("ko-KR"), "ko_KR.UTF-8");
        assert_eq!(posix_locale("zh-Hant-TW"), "zh_Hant_TW.UTF-8");
    }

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
}
