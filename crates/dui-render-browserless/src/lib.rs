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
    io::{ErrorKind, Read as _},
    path::PathBuf,
    process::{Child, Command, Output, Stdio},
    sync::Arc,
    thread,
    time::Duration,
};

pub mod budget;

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

/// RSS remains a host-protection backstop rather than the deterministic contract. It must
/// leave room for Node, native pages, allocator retention, and the garbage that can exist
/// between two fixed worker checkpoints; small explicit heap caps still need the absolute
/// floor because an empty confined Node plus jsdom process is already tens of MiB.
fn rss_safety_cap_bytes(heap_cap_bytes: u64) -> u64 {
    heap_cap_bytes.saturating_mul(2).max(512 * 1024 * 1024)
}

fn posix_locale(language: &str) -> String {
    let mut locale = language.replace('-', "_");
    if !locale.contains('.') {
        locale.push_str(".UTF-8");
    }
    locale
}

// The frame cap also applies to compressed requests. Never allocate an
// unbounded decoded document, even when the compressed frame is tiny.
fn decode_snapshot(request: &[u8]) -> Option<Value> {
    if let Some(payload) = request.strip_prefix(&[0]) {
        let decoded =
            miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(payload, 8 * 1_048_576).ok()?;
        serde_json::from_slice(&decoded).ok()
    } else {
        serde_json::from_slice(request).ok()
    }
}

// Only the host worker can issue these length-prefixed frames. The normal
// completion line starts with JSON and is drained without invoking layout.
fn snapshot_exchange(
    mut from_worker: impl std::io::Read,
    mut to_worker: impl std::io::Write,
    measure: &mut dui_ports::ResizeMeasurement<'_>,
) -> std::io::Result<Vec<u8>> {
    let mut header = [0; 4];
    from_worker.read_exact(&mut header)?;
    let mut output = Vec::new();
    // Count a compact, uncompressed rectangle as half a frame. Even
    // with twelve of them there is room for a full observer delivery.
    let mut units = 14usize;
    for _ in 0..13 {
        if header[0] != 0 {
            break;
        }
        let len = u32::from_be_bytes(header) as usize;
        if len > 1_048_576 {
            return Err(std::io::Error::from(ErrorKind::InvalidData));
        }
        let mut request = vec![0; len];
        from_worker.read_exact(&mut request)?;
        let snapshot = decode_snapshot(&request);
        let compact = len <= 524_288
            && request.first() != Some(&0)
            && snapshot.as_ref().is_some_and(|s| s["rectangle"] == true);
        units = units
            .checked_sub(if compact { 1 } else { 2 })
            .ok_or(ErrorKind::InvalidData)?;
        let reply = snapshot
            .and_then(|snapshot| measure(&snapshot))
            .and_then(|answer| serde_json::to_vec(&answer).ok())
            .filter(|bytes| bytes.len() <= 262_144)
            .unwrap_or_default();
        to_worker.write_all(&(reply.len() as u32).to_be_bytes())?;
        to_worker.write_all(&reply)?;
        match from_worker.read_exact(&mut header) {
            Ok(()) => {}
            Err(err) if err.kind() == ErrorKind::UnexpectedEof => return Ok(output),
            Err(err) => return Err(err),
        }
    }
    if header[0] == 0 {
        return Err(std::io::Error::from(ErrorKind::InvalidData));
    }
    output.extend_from_slice(&header);
    drop(to_worker);
    from_worker.read_to_end(&mut output)?;
    Ok(output)
}

/// Wait for `child` inside its CPU work budget and RSS safety cap, draining its pipes while
/// it runs so a chatty worker never blocks on a full pipe. Returns the output and the CPU
/// time the process tree used.
fn run_bounded_process(
    mut child: Child,
    timeout: Duration,
    rss_cap_bytes: u64,
    cancellation: Option<&Arc<std::sync::atomic::AtomicBool>>,
    measure: Option<&mut dui_ports::ResizeMeasurement<'_>>,
) -> Result<(Output, Duration), Box<dyn Error>> {
    let drain = |pipe: Option<Box<dyn std::io::Read + Send>>| {
        thread::spawn(move || {
            let mut bytes = Vec::new();
            if let Some(mut pipe) = pipe {
                let _ = pipe.read_to_end(&mut bytes);
            }
            bytes
        })
    };
    let mut stdout = child.stdout.take();
    let stdin = child.stdin.take();
    let stderr = drain(
        child
            .stderr
            .take()
            .map(|pipe| Box::new(pipe) as Box<dyn std::io::Read + Send>),
    );
    let budget = budget::ProcessBudget::cpu(timeout).with_memory_cap(rss_cap_bytes);
    // The watchdog stays active even when the child is awaiting a response.
    // Layout runs on the caller's stack, just like ordinary feedback.
    let (waited, stdout) =
        if let (Some(measure), Some(input), Some(output)) = (measure, stdin, stdout.as_mut()) {
            thread::scope(|scope| {
                let watch = scope.spawn(|| budget::wait_within(&mut child, budget, cancellation));
                let bytes = snapshot_exchange(output, input, measure).unwrap_or_default();
                (watch.join().expect("worker watchdog"), bytes)
            })
        } else {
            let reader = drain(stdout.map(|pipe| Box::new(pipe) as Box<dyn std::io::Read + Send>));
            let waited = budget::wait_within(&mut child, budget, cancellation);
            (waited, reader.join().unwrap_or_default())
        };
    let waited = waited?;
    let status = child.wait()?;
    let output = Output {
        status,
        stdout,
        stderr: stderr.join().unwrap_or_default(),
    };
    match waited {
        Ok(usage) => Ok((output, usage.cpu)),
        Err(hit) => Err(execution_error(hit.to_string())),
    }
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

/// Record the worker's CPU time next to its own wall-clock metrics, so a run shows how much of
/// its work budget it used.
fn record_cpu(value: &mut Value, cpu: Duration) {
    if let Some(metrics) = value.get_mut("metrics").and_then(Value::as_object_mut) {
        metrics.insert(
            "cpuMs".into(),
            Value::from(u64::try_from(cpu.as_millis()).unwrap_or(u64::MAX)),
        );
    }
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
        self.execute_browserless_with_resize(job, None)
    }

    fn execute_browserless_with_resize(
        &mut self,
        job: &BrowserlessExecutionJob,
        measure: Option<&mut dui_ports::ResizeMeasurement<'_>>,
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
            .arg("--battery-saver-mode")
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
            .arg(&state)
            .arg("--heap-cap-bytes")
            .arg(job.memory_cap_bytes.to_string());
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
        if measure.is_some() {
            command.arg("--resize-measurement").stdin(Stdio::piped());
        }
        let child = command.spawn()?;
        let (output, cpu) = run_bounded_process(
            child,
            job.timeout,
            rss_safety_cap_bytes(job.memory_cap_bytes),
            job.cancellation.as_ref(),
            measure,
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
        let mut value: Value = serde_json::from_slice(&bytes)?;
        record_cpu(&mut value, cpu);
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
        command.arg("--permission").arg("--battery-saver-mode");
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
            .arg("--heap-cap-bytes")
            .arg(job.memory_cap_bytes.to_string())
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
        let (output, _cpu) = run_bounded_process(
            child,
            job.timeout,
            rss_safety_cap_bytes(job.memory_cap_bytes),
            job.cancellation.as_ref(),
            None,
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
    fn compressed_snapshot_rejects_corruption_and_excess_decoded_data() {
        use miniz_oxide::deflate::compress_to_vec_zlib;
        let mut bytes = b"{}".to_vec();
        bytes.resize(8 * 1_048_576, b' ');
        let frame = |raw: &[u8]| {
            let mut frame = vec![0];
            frame.extend(compress_to_vec_zlib(raw, 1));
            frame
        };
        assert_eq!(decode_snapshot(&frame(&bytes)), Some(serde_json::json!({})));
        bytes.push(b' ');
        assert!(decode_snapshot(&frame(&bytes)).is_none());
        let mut broken = frame(b"{}");
        broken.pop();
        assert!(decode_snapshot(&broken).is_none());
    }

    #[test]
    fn resize_pipe_accepts_one_frame_and_preserves_the_completion_line() {
        let mut request = vec![0, 0, 0, 2];
        request.extend_from_slice(b"{}");
        let completion = br#"{"settled":true}"#;
        request.extend_from_slice(completion);
        let mut reply = Vec::new();
        let stdout = snapshot_exchange(request.as_slice(), &mut reply, &mut |doc| {
            assert_eq!(doc, &serde_json::json!({}));
            Some(serde_json::json!({"w":72}))
        })
        .expect("exchange");
        assert_eq!(reply, b"\0\0\0\x08{\"w\":72}");
        assert_eq!(stdout, completion);
        let stdout = snapshot_exchange(completion.as_slice(), Vec::new(), &mut |_| {
            panic!("an ordinary completion is not a layout request")
        })
        .expect("ordinary output");
        assert_eq!(stdout, completion);
    }

    #[test]
    fn compact_rectangles_share_a_bounded_pipe_with_one_delivery() {
        let doc = br#"{"rectangle":true}"#;
        let frame = [&(doc.len() as u32).to_be_bytes()[..], doc].concat();
        let mut input = frame.repeat(12);
        input.extend_from_slice(b"\0\0\0\x02{}");
        let mut extra = input.clone();
        extra.extend_from_slice(&frame);
        for (mut data, valid) in [(input, true), (extra, false)] {
            data.extend_from_slice(br#"{"settled":true}"#);
            let mut reply = Vec::new();
            let result = snapshot_exchange(data.as_slice(), &mut reply, &mut |_| None);
            assert_eq!(result.is_ok(), valid);
            assert_eq!(reply.len(), 13 * 4);
        }
    }

    #[test]
    fn snapshot_pipe_reserves_delivery_and_rejects_extra_frames() {
        let frame = b"\0\0\0\x02{}";
        let completion = br#"{"settled":true}"#;
        for count in [7, 8] {
            let mut input = frame.repeat(count);
            input.extend_from_slice(completion);
            let mut reply = Vec::new();
            let output = snapshot_exchange(input.as_slice(), &mut reply, &mut |_| None);
            assert_eq!(reply, [0; 7 * 4]);
            if count == 7 {
                assert_eq!(output.expect("completion"), completion);
            } else {
                assert!(output.is_err());
            }
        }
    }

    #[test]
    fn resize_pipe_bounds_both_frames_and_rejects_incomplete_input() {
        for input in [&[0, 16, 0, 1][..], &[0, 0, 0, 2, b'{']] {
            assert!(
                snapshot_exchange(input, Vec::new(), &mut |_| {
                    panic!("oversized or truncated request")
                })
                .is_err()
            );
        }
        for input in [&b"\0\0\0\x02{}"[..], b"\0\0\0\x02xx"] {
            let mut reply = Vec::new();
            snapshot_exchange(input, &mut reply, &mut |_| {
                Some(Value::String("x".repeat(262_144)))
            })
            .expect("withhold reply");
            assert_eq!(reply, [0; 4]);
        }
    }

    #[test]
    fn old_space_leaves_headroom_inside_the_heap_cap() {
        assert_eq!(old_space_mebibytes(512 * 1024 * 1024), 384);
        assert_eq!(old_space_mebibytes(384 * 1024 * 1024), 288);
        assert_eq!(old_space_mebibytes(64 * 1024 * 1024), 64);
    }

    #[test]
    fn rss_safety_cap_stays_above_the_deterministic_heap_cap() {
        assert_eq!(rss_safety_cap_bytes(384 * 1024 * 1024), 768 * 1024 * 1024);
        assert_eq!(rss_safety_cap_bytes(64 * 1024 * 1024), 512 * 1024 * 1024);
    }

    #[test]
    fn posix_locale_preserves_the_selected_bcp47_tag() {
        assert_eq!(posix_locale("ko-KR"), "ko_KR.UTF-8");
        assert_eq!(posix_locale("zh-Hant-TW"), "zh_Hant_TW.UTF-8");
    }

    #[test]
    fn client_modules_resolve_assets_against_web_urls_without_exposing_local_files() {
        let directory = tempfile::tempdir().expect("fixture");
        let build = directory.path().join("build");
        fs::create_dir_all(build.join("assets")).expect("build");
        let html = build.join("index.html");
        fs::write(
            &html,
            r#"<!doctype html><html><body>
<script type="module">document.body.dataset.inline = import.meta.url;</script>
<script type="module" src="/assets/Main.js"></script></body></html>"#,
        )
        .expect("html");
        fs::write(
            build.join("assets/Main.js"),
            r#"
document.body.dataset.image = new URL('./My Icon.SVG', import.meta.url).href;
const chunk = await import(new URL('./chunk.js', import.meta.url).href);
document.body.dataset.chunk = chunk.url;
try { await import('https://elsewhere.example/assets/chunk.js') }
catch { document.body.dataset.external = 'blocked' }
"#,
        )
        .expect("module");
        fs::write(
            build.join("assets/chunk.js"),
            "export const url = import.meta.url",
        )
        .expect("chunk");
        let job = BrowserlessExecutionJob {
            artifact_root: build.clone(),
            html,
            module: None,
            project_root: None,
            base_url: "https://site.example/catalog/start/".into(),
            width: 800,
            height: 600,
            state: serde_json::json!({"environment":{"resources":{}}}),
            bootstrap_js: None,
            measurement_feedback: None,
            probe_global: None,
            document_scripts: true,
            shell_classic_scripts: false,
            timeout: Duration::from_secs(10),
            memory_cap_bytes: 512 * 1024 * 1024,
            output_size_cap_bytes: 64 * 1024 * 1024,
            cancellation: None,
        };
        let mut renderer = BrowserlessRenderer::new();
        let output = renderer.execute_browserless(&job).expect("execution");
        assert_eq!(output.output["settled"], true, "{}", output.output);
        let document = output.output["html"].as_str().expect("html");
        for expected in [
            "data-inline=\"https://site.example/catalog/start/\"",
            "data-image=\"https://site.example/assets/My%20Icon.SVG\"",
            "data-chunk=\"https://site.example/assets/chunk.js\"",
            "data-external=\"blocked\"",
        ] {
            assert!(document.contains(expected), "{document}");
        }
        assert!(!document.contains("file://"));
    }

    #[test]
    fn stylesheet_load_and_error_handlers_execute_and_settle_media() {
        let directory = tempfile::tempdir().expect("fixture");
        let build = directory.path().join("build");
        fs::create_dir_all(&build).expect("build");
        fs::write(build.join("print-load.css"), "body { color: red; }").expect("sheet");
        fs::write(build.join("print-plain.css"), "body { color: blue; }").expect("sheet");
        fs::write(build.join("dynamic.css"), "body { color: green; }").expect("sheet");
        let html = build.join("index.html");
        fs::write(
            &html,
            r#"<!doctype html><html><head>
<link rel="stylesheet" href="/print-load.css" media="print" onload="this.onload=null;this.removeAttribute('media')">
<link rel="stylesheet" href="/print-plain.css" media="print">
<link rel="stylesheet" href="/missing.css" media="print" onerror="this.setAttribute('data-error-ran','yes')">
<script type="module">
const link = document.createElement('link');
link.rel = 'stylesheet';
link.href = '/dynamic.css';
link.media = 'print';
link.setAttribute('onload', "this.media='all'");
document.head.appendChild(link);
</script>
</head><body><main>fixture</main></body></html>"#,
        )
        .expect("html");
        let job = BrowserlessExecutionJob {
            artifact_root: build.clone(),
            html,
            module: None,
            project_root: None,
            base_url: "https://dui.local/".into(),
            width: 800,
            height: 600,
            state: serde_json::json!({"environment":{"resources":{}}}),
            bootstrap_js: None,
            measurement_feedback: None,
            probe_global: None,
            document_scripts: true,
            shell_classic_scripts: false,
            timeout: Duration::from_secs(10),
            memory_cap_bytes: 512 * 1024 * 1024,
            output_size_cap_bytes: 64 * 1024 * 1024,
            cancellation: None,
        };
        let mut renderer = BrowserlessRenderer::new();
        let output = renderer.execute_browserless(&job).expect("execution");
        assert_eq!(output.output["settled"], true, "{}", output.output);
        let sheets = output.output["stylesheets"]
            .as_array()
            .expect("stylesheets");
        let media = |href: &str| {
            sheets
                .iter()
                .find(|sheet| sheet["href"] == href)
                .map(|sheet| (sheet["status"].clone(), sheet["media"].clone()))
        };
        assert_eq!(
            media("/print-load.css"),
            Some((serde_json::json!("readable"), serde_json::json!(""))),
            "{sheets:?}"
        );
        assert_eq!(
            media("/print-plain.css"),
            Some((serde_json::json!("readable"), serde_json::json!("print"))),
            "{sheets:?}"
        );
        assert_eq!(
            media("/dynamic.css"),
            Some((serde_json::json!("readable"), serde_json::json!("all"))),
            "{sheets:?}"
        );
        assert_eq!(
            media("/missing.css").map(|(status, _)| status),
            Some(serde_json::json!("unreadable")),
            "{sheets:?}"
        );
        assert!(
            output.output["html"]
                .as_str()
                .expect("html")
                .contains("data-error-ran=\"yes\""),
            "{}",
            output.output["html"]
        );
    }

    #[test]
    fn microtask_continuations_finish_before_later_virtual_timers() {
        let directory = tempfile::tempdir().expect("fixture");
        let build = directory.path().join("build");
        fs::create_dir_all(&build).expect("build");
        let html = build.join("index.html");
        fs::write(
            &html,
            r#"<!doctype html><html><head><script type="module">
const status = document.createElement('div');
status.id = 'status';
status.textContent = 'loading';
document.body.appendChild(status);
setTimeout(() => {
  Promise.resolve()
    .then(() => Promise.resolve())
    .then(() => {
      setTimeout(() => {
        const row = document.createElement('div');
        row.id = 'row';
        row.textContent = 'loaded row';
        document.body.appendChild(row);
      }, 0);
    });
}, 1000);
setTimeout(() => {
  document.body.setAttribute('data-' + 'late', 'yes');
}, 300000);
</script></head><body></body></html>"#,
        )
        .expect("html");
        let job = BrowserlessExecutionJob {
            artifact_root: build.clone(),
            html,
            module: None,
            project_root: None,
            base_url: "https://dui.local/".into(),
            width: 800,
            height: 600,
            state: serde_json::json!({
                "executionTime": {"selection": "time", "timeMs": 1000},
                "environment": {"resources": {}}
            }),
            bootstrap_js: None,
            measurement_feedback: None,
            probe_global: None,
            document_scripts: true,
            shell_classic_scripts: false,
            timeout: Duration::from_secs(10),
            memory_cap_bytes: 512 * 1024 * 1024,
            output_size_cap_bytes: 64 * 1024 * 1024,
            cancellation: None,
        };
        let mut renderer = BrowserlessRenderer::new();
        let output = renderer.execute_browserless(&job).expect("execution");
        assert_eq!(output.output["settled"], true, "{}", output.output);
        assert_eq!(
            output.output["timeStates"]["selection"]["timeMs"],
            serde_json::json!(1000),
            "{}",
            output.output
        );
        assert_eq!(
            output.output["timeStates"]["selectionError"],
            serde_json::Value::Null,
            "{}",
            output.output
        );
        let html = output.output["html"].as_str().expect("html");
        assert!(html.contains(r#"id="row""#), "{html}");
        assert!(!html.contains("data-late"), "{html}");
    }

    fn tree_node_with_id<'a>(node: &'a Value, id: &str) -> Option<&'a Value> {
        if node
            .get("attributes")
            .and_then(|attributes| attributes.get("id"))
            .and_then(Value::as_str)
            == Some(id)
        {
            return Some(node);
        }
        if let Some(children) = node.get("children").and_then(Value::as_array) {
            for child in children {
                if let Some(found) = tree_node_with_id(child, id) {
                    return Some(found);
                }
            }
        }
        None
    }

    #[test]
    fn memory_checkpoints_are_reported_without_exposing_gc_to_the_guest() {
        let directory = tempfile::tempdir().expect("fixture");
        let build = directory.path().join("build");
        fs::create_dir_all(&build).expect("build");
        let html = build.join("index.html");
        fs::write(
            &html,
            r#"<!doctype html><html><head><script type="module">
const probe = document.createElement('div');
probe.id = 'gc-probe';
probe.setAttribute('data-gc', typeof gc);
document.body.appendChild(probe);
</script></head><body></body></html>"#,
        )
        .expect("html");
        let job = BrowserlessExecutionJob {
            artifact_root: build.clone(),
            html,
            module: None,
            project_root: None,
            base_url: "https://dui.local/".into(),
            width: 800,
            height: 600,
            state: serde_json::json!({"environment":{"resources":{}}}),
            bootstrap_js: None,
            measurement_feedback: None,
            probe_global: None,
            document_scripts: false,
            shell_classic_scripts: false,
            timeout: Duration::from_secs(10),
            memory_cap_bytes: 512 * 1024 * 1024,
            output_size_cap_bytes: 64 * 1024 * 1024,
            cancellation: None,
        };
        let mut renderer = BrowserlessRenderer::new();
        let output = renderer.execute_browserless(&job).expect("execution");
        assert_eq!(output.output["settled"], true, "{}", output.output);
        let probe = tree_node_with_id(&output.output["tree"], "gc-probe").expect("probe");
        assert_eq!(probe["attributes"]["data-gc"], "undefined", "{probe}");
        let memory = output.output["memory"]
            .as_object()
            .expect("memory evidence");
        assert_eq!(memory["capBytes"], 512 * 1024 * 1024, "{memory:?}");
        assert_eq!(
            memory["measured"], "v8-heap-used-plus-external-after-forced-gc",
            "{memory:?}"
        );
        let checkpoints = memory["checkpoints"].as_array().expect("checkpoints");
        assert!(
            checkpoints
                .iter()
                .any(|entry| entry["checkpoint"] == "output"),
            "{checkpoints:?}"
        );
        assert!(
            checkpoints
                .iter()
                .all(|entry| entry["measuredBytes"].as_u64().unwrap_or(u64::MAX)
                    <= 512 * 1024 * 1024),
            "{checkpoints:?}"
        );
    }

    #[test]
    fn intersection_observer_continuations_finish_before_post_settle_timers() {
        let directory = tempfile::tempdir().expect("fixture");
        let build = directory.path().join("build");
        fs::create_dir_all(&build).expect("build");
        let measurements = directory.path().join("measurements.json");
        fs::write(
            &measurements,
            serde_json::to_vec_pretty(&serde_json::json!({
                "round": 1,
                "boxes": {
                    "/html[1]/body[1]/div[1]": {"x": 0, "y": 800, "width": 800, "height": 100}
                },
                "lookups": []
            }))
            .expect("measurements json"),
        )
        .expect("measurements");
        let html = build.join("index.html");
        fs::write(
            &html,
            r#"<!doctype html><html><head></head><body><div id="target">target</div></body></html>"#,
        )
        .expect("html");
        fs::write(
            build.join("app.js"),
            r#"const target = document.getElementById('target');
const observer = new IntersectionObserver((entries) => {
  if (!entries.length || !entries[0].isIntersecting) return;
  Promise.resolve()
    .then(() => Promise.resolve())
    .then(() => {
      const marker = document.createElement('div');
      marker.id = 'scroll-marker';
      marker.textContent = 'scroll mutation';
      document.body.appendChild(marker);
    });
  setTimeout(() => {
    document.body.setAttribute('data-' + 'late-timer', 'yes');
  }, 1000);
});
observer.observe(target);
"#,
        )
        .expect("module");
        let job = BrowserlessExecutionJob {
            artifact_root: build.clone(),
            html,
            module: Some("app.js".into()),
            project_root: None,
            base_url: "https://dui.local/".into(),
            width: 800,
            height: 600,
            state: serde_json::json!({"environment": {"resources": {}}}),
            bootstrap_js: None,
            measurement_feedback: Some(measurements),
            probe_global: None,
            document_scripts: true,
            shell_classic_scripts: false,
            timeout: Duration::from_secs(10),
            memory_cap_bytes: 512 * 1024 * 1024,
            output_size_cap_bytes: 64 * 1024 * 1024,
            cancellation: None,
        };
        let mut renderer = BrowserlessRenderer::new();
        let output = renderer.execute_browserless(&job).expect("execution");
        assert_eq!(output.output["settled"], true, "{}", output.output);
        assert_eq!(
            output.output["viewportScrollThrough"]["scrolled"],
            serde_json::json!(true),
            "{}",
            output.output["viewportScrollThrough"]
        );
        let html = output.output["html"].as_str().expect("html");
        assert!(html.contains(r#"id="scroll-marker""#), "{html}");
        assert!(html.contains("data-late-timer"), "{html}");
        assert!(
            output.output["timeStates"]["offered"]
                .as_array()
                .expect("offered time states")
                .iter()
                .any(|state| state["id"] == serde_json::json!("t1000")),
            "{}",
            output.output["timeStates"]
        );
        let marker = tree_node_with_id(&output.output["tree"], "scroll-marker")
            .expect("scroll marker in serialized tree");
        assert!(
            marker.get("timeDependent").is_none(),
            "scroll mutation was stamped as time-dependent: {marker}"
        );
    }

    #[test]
    fn animation_frame_requested_by_a_scroll_listener_belongs_to_the_scroll_frame() {
        let directory = tempfile::tempdir().expect("fixture");
        let build = directory.path().join("build");
        fs::create_dir_all(&build).expect("build");
        let measurements = directory.path().join("measurements.json");
        fs::write(
            &measurements,
            serde_json::to_vec_pretty(&serde_json::json!({
                "round": 1,
                "boxes": {
                    "/html[1]/body[1]/div[1]": {"x": 0, "y": 0, "width": 800, "height": 40},
                    "/html[1]/body[1]/div[2]": {"x": 0, "y": 40, "width": 800, "height": 40},
                    "/html[1]/body[1]/div[3]": {"x": 0, "y": 1400, "width": 800, "height": 100}
                },
                "lookups": []
            }))
            .expect("measurements json"),
        )
        .expect("measurements");
        let html = build.join("index.html");
        fs::write(
            &html,
            r#"<!doctype html><html><head></head><body><div id="bar">bar</div><div id="animated">animated</div><div id="far">far</div></body></html>"#,
        )
        .expect("html");
        fs::write(
            build.join("app.js"),
            r#"const bar = document.getElementById('bar');
const animated = document.getElementById('animated');
let queued = false;
const update = () => {
  if (window.scrollY > 60) bar.classList.add('scrolled');
  else bar.classList.remove('scrolled');
  queued = false;
  if (window.scrollY > 60 && !animated.hasAttribute('data-step')) {
    requestAnimationFrame(() => animated.setAttribute('data-step', 'next-frame'));
  }
};
document.addEventListener('scroll', () => {
  bar.dataset.positions = (bar.dataset.positions || '') + scrollY + ',';
  if (!queued) {
    queued = true;
    requestAnimationFrame(update);
  }
}, { passive: true });
update();
new IntersectionObserver(() => {}).observe(document.getElementById('far'));
// A quiet no-op timer past the settle window: the viewport scroll-through then runs
// after settle, as it does after any page's boot timers.
setTimeout(() => {}, 600);
"#,
        )
        .expect("module");
        let job = BrowserlessExecutionJob {
            artifact_root: build.clone(),
            html,
            module: Some("app.js".into()),
            project_root: None,
            base_url: "https://dui.local/".into(),
            width: 800,
            height: 600,
            state: serde_json::json!({"environment": {"resources": {}}}),
            bootstrap_js: None,
            measurement_feedback: Some(measurements),
            probe_global: None,
            document_scripts: true,
            shell_classic_scripts: false,
            timeout: Duration::from_secs(10),
            memory_cap_bytes: 512 * 1024 * 1024,
            output_size_cap_bytes: 64 * 1024 * 1024,
            cancellation: None,
        };
        let mut renderer = BrowserlessRenderer::new();
        let output = renderer.execute_browserless(&job).expect("execution");
        assert_eq!(output.output["settled"], true, "{}", output.output);
        assert_eq!(
            output.output["viewportScrollThrough"]["scrolled"],
            serde_json::json!(true),
            "{}",
            output.output["viewportScrollThrough"]
        );
        // HTML "update the rendering": scroll steps fire `scroll`, then the same update
        // runs the animation frame callbacks requested so far. The listener's frame is
        // part of each scroll, so the restored top position leaves no `scrolled` class
        // and no time-dependent value behind.
        let bar = tree_node_with_id(&output.output["tree"], "bar").expect("bar in tree");
        assert!(
            bar.get("timeDependent").is_none(),
            "scroll-frame callback was stamped as time-dependent: {bar}"
        );
        assert_eq!(bar["attributes"]["data-positions"], "300,600,900,0,");
        assert_eq!(bar["attributes"]["class"], serde_json::json!(""), "{bar}");
        // A frame requested from that frame callback is the next frame of an animation:
        // it is a later state and stays time-dependent.
        let animated =
            tree_node_with_id(&output.output["tree"], "animated").expect("animated in tree");
        assert_eq!(
            animated.get("timeDependent"),
            Some(&serde_json::json!(true)),
            "{animated}"
        );
    }

    fn run_sweep_fixture(script: &str, state: serde_json::Value) -> serde_json::Value {
        let directory = tempfile::tempdir().expect("fixture");
        let build = directory.path().join("build");
        fs::create_dir_all(&build).expect("build");
        let measurements = directory.path().join("measurements.json");
        fs::write(
            &measurements,
            serde_json::to_vec_pretty(&serde_json::json!({
                "round": 1,
                "boxes": {
                    "/html[1]/body[1]/div[1]": {"x": 0, "y": 0, "width": 800, "height": 40},
                    "/html[1]/body[1]/div[2]": {"x": 0, "y": 40, "width": 800, "height": 40},
                    "/html[1]/body[1]/div[3]": {"x": 0, "y": 1400, "width": 800, "height": 100}
                },
                "lookups": []
            }))
            .expect("measurements json"),
        )
        .expect("measurements");
        let html = build.join("index.html");
        fs::write(
            &html,
            r#"<!doctype html><html><head></head><body><div id="bar">bar</div><div id="clock">clock</div><div id="far">far</div></body></html>"#,
        )
        .expect("html");
        fs::write(build.join("app.js"), script).expect("module");
        let job = BrowserlessExecutionJob {
            artifact_root: build.clone(),
            html,
            module: Some("app.js".into()),
            project_root: None,
            base_url: "https://dui.local/".into(),
            width: 800,
            height: 600,
            state,
            bootstrap_js: None,
            measurement_feedback: Some(measurements),
            probe_global: None,
            document_scripts: true,
            shell_classic_scripts: false,
            timeout: Duration::from_secs(10),
            memory_cap_bytes: 512 * 1024 * 1024,
            output_size_cap_bytes: 64 * 1024 * 1024,
            cancellation: None,
        };
        let mut renderer = BrowserlessRenderer::new();
        renderer
            .execute_browserless(&job)
            .expect("execution")
            .output
    }

    #[test]
    fn work_caused_by_the_viewport_sweep_is_not_a_time_state() {
        let script = r#"const bar = document.getElementById('bar');
document.addEventListener('scroll', () => {
  setTimeout(() => { bar.dataset.at = String(scrollY); }, 100);
  setTimeout(() => setTimeout(() => { bar.dataset.chained = 'yes'; }, 50), 100);
}, { passive: true });
new IntersectionObserver(() => {}).observe(document.getElementById('far'));
setTimeout(() => { document.getElementById('clock').dataset.tick = 'app'; }, 2000);
"#;
        let output = run_sweep_fixture(
            script,
            serde_json::json!({"environment": {"resources": {}}}),
        );
        assert_eq!(output["settled"], true, "{output}");
        assert_eq!(output["viewportScrollThrough"]["scrolled"], true);
        let times = &output["timeStates"];
        let offered: Vec<_> = times["offered"]
            .as_array()
            .expect("times")
            .iter()
            .map(|state| state["timeMs"].clone())
            .collect();
        assert_eq!(
            offered,
            [serde_json::json!(500), serde_json::json!(2000)],
            "{times}"
        );
        assert_eq!(times["capped"], false);
        assert_eq!(times["beyondHorizon"], false);
        // The sweep's listeners still ran and changed the combined document.
        let bar = tree_node_with_id(&output["tree"], "bar").expect("bar in tree");
        assert_eq!(bar["attributes"]["data-at"], "0", "{bar}");
        assert_eq!(bar["attributes"]["data-chained"], "yes", "{bar}");
        assert_eq!(
            bar.get("timeDependent"),
            Some(&serde_json::json!(true)),
            "{bar}"
        );
        let selected = run_sweep_fixture(
            script,
            serde_json::json!({"environment": {"resources": {}}, "executionTime": {"selection": "time", "timeMs": 2100}}),
        );
        assert_eq!(
            selected["timeStates"]["selectionError"], "not-an-offered-due-time",
            "{}",
            selected["timeStates"]
        );
    }

    #[test]
    fn unchanged_viewport_does_not_start_a_timed_screen() {
        let result = run_timer_fixture(&order_recorder(
            r#"
mark('boot');
window.addEventListener('scroll', () => setTimeout(() => mark('spurious'), 1200));
window.scrollTo(0, 0);
window.scrollTo({left: -2});
window.scrollTo({});
"#,
        ));
        assert_eq!(order_attribute(&result), "boot;");
        assert_eq!(
            result["timeStates"]["offered"]
                .as_array()
                .expect("states")
                .len(),
            1
        );
    }

    #[test]
    fn unsupported_viewport_scroll_does_not_report_instant_motion() {
        let result = run_timer_fixture(&order_recorder(
            r#"
window.addEventListener('scroll', () => mark(scrollX + ',' + scrollY));
window.scrollTo({left: 2, top: 3, behavior: 'instant'});
window.scrollTo({left: 2, behavior: 'smooth'});
window.scrollTo({top: 40, behavior: 'smooth'});
window.scrollTo(0, Infinity);
window.scrollTo({left: NaN});
mark('final:' + pageXOffset + ',' + pageYOffset);
"#,
        ));
        assert_eq!(order_attribute(&result), "2,3;final:2,3;");
        assert_eq!(result["measurementReads"]["unresolvedScrolls"], 3);
    }

    #[test]
    fn viewport_scroll_preserves_omitted_axes_and_reentrant_listener_context() {
        let result = run_timer_fixture(&order_recorder(
            r#"
window.addEventListener('scroll', e => {
  if (e.target !== document) throw Error('target');
  mark(scrollX + ',' + scrollY);
  if (scrollY === 15) {
    scrollTo({top: 18});
    requestAnimationFrame(() => mark('frame'));
  }
});
setTimeout(() => {
  scrollTo(4, 6);
  scrollTo({top: 15});
  scrollTo({top: 18});
  scrollTo({left: 0});
}, 800);
"#,
        ));
        assert_eq!(order_attribute(&result), "4,6;4,15;4,18;0,18;frame;");
        let times = result["timeStates"]["offered"].as_array().expect("states");
        assert_eq!(times.len(), 2, "{times:?}");
        assert_eq!(times[1]["timeMs"], 800);
    }

    fn run_timer_fixture(script: &str) -> serde_json::Value {
        run_resource_fixture(script, serde_json::json!({"resources": {}}), &[])
    }

    fn run_resource_fixture(
        script: &str,
        environment: serde_json::Value,
        files: &[(&str, &[u8])],
    ) -> serde_json::Value {
        run_selected_fixture(
            script,
            serde_json::json!({"environment": environment}),
            files,
        )
    }

    fn run_selected_fixture(
        script: &str,
        state: serde_json::Value,
        files: &[(&str, &[u8])],
    ) -> serde_json::Value {
        let directory = tempfile::tempdir().expect("fixture");
        let build = directory.path().join("build");
        fs::create_dir_all(&build).expect("build");
        for (name, bytes) in files {
            let file = build.join(name);
            if let Some(parent) = file.parent() {
                fs::create_dir_all(parent).expect("resource directory");
            }
            fs::write(file, bytes).expect("resource");
        }
        let html = build.join("index.html");
        fs::write(
            &html,
            format!(
                r#"<!doctype html><html><head><script type="module">{script}</script></head><body></body></html>"#
            ),
        )
        .expect("html");
        let job = BrowserlessExecutionJob {
            artifact_root: build.clone(),
            html,
            module: None,
            project_root: None,
            base_url: "https://dui.local/".into(),
            width: 800,
            height: 600,
            state,
            bootstrap_js: None,
            measurement_feedback: None,
            probe_global: None,
            document_scripts: true,
            shell_classic_scripts: false,
            timeout: Duration::from_secs(10),
            memory_cap_bytes: 512 * 1024 * 1024,
            output_size_cap_bytes: 64 * 1024 * 1024,
            cancellation: None,
        };
        let mut renderer = BrowserlessRenderer::new();
        renderer
            .execute_browserless(&job)
            .expect("execution")
            .output
    }

    #[test]
    fn xhr_preserves_response_types_bytes_and_resource_boundaries() {
        let result = run_resource_fixture(
            r#"
function request(path, kind) {
  return new Promise(resolve => {
    const x = new XMLHttpRequest();
    x.open("GET", path);
    x.responseType = kind;
    x.onload = () => resolve(x);
    x.onerror = () => resolve(null);
    x.send();
  });
}
const [local, buffer, declared, remote, denied, json, bad, empty, plain] = await Promise.all([
  request('/raw.png','blob'), request('/raw.png','arraybuffer'),
  request('/label','blob'), request('https://assets.example/raw','arraybuffer'),
  request('https://assets.example/denied','blob'), request('/valid','json'),
  request('/malformed','json'), request('/empty','json'), request('/label',''),
]);
let guard = '';
try { void local.responseText; } catch (e) { guard = e.name; }
const bytes = b => new Uint8Array(b).join(',');
const checks = [
  local.response instanceof Blob, local.response?.type === 'image/png',
  local.response instanceof Blob && bytes(await local.response.arrayBuffer()) === '0,255,254,117',
  buffer.response instanceof ArrayBuffer && bytes(buffer.response) === '0,255,254,117',
  declared.response instanceof Blob && await declared.response.text() === '안녕',
  declared.response?.type === 'text/plain',
  remote.response instanceof ArrayBuffer && bytes(remote.response) === '255,0,128',
  denied === null, json.response?.count === 7, bad.response === null, empty.response === null,
  plain.response === '안녕' && plain.responseText === plain.response,
  guard === 'InvalidStateError',
];
document.body.textContent = checks.every(Boolean) ? 'verified responses' : checks.join(',');
request('/unknown','blob');
"#,
            serde_json::json!({
                "resources":{
                    "/label":{"body":"안녕","contentType":"text/plain"},
                    "/valid":{"body":{"count":7}},
                    "/malformed":{"body":"{"},
                    "/empty":{"body":""}
                },
                "remoteResources":{
                    "https://assets.example/raw":{"status":"fetched","bodyBase64":"/wCA","contentType":"application/octet-stream","accessControlAllowOrigin":"*"},
                    "https://assets.example/denied":{"status":"fetched","body":"hidden","contentType":"text/plain"}
                }
            }),
            &[("raw.png", &[0, 255, 254, 117])],
        );
        assert!(
            result["html"]
                .as_str()
                .is_some_and(|h| h.contains("<body>verified responses</body>")),
            "{} {}",
            result["html"],
            result["errors"]
        );
        assert_eq!(
            result["network"]["answered"]
                .as_array()
                .expect("answered")
                .len(),
            8
        );
        assert_eq!(
            result["network"]["failed"][0]["url"],
            "https://assets.example/denied"
        );
        assert_eq!(
            result["network"]["pending"][0]["url"],
            "https://dui.local/unknown"
        );
    }

    #[test]
    fn link_relations_answer_the_reference_engine_supported_tokens() {
        let result = run_timer_fixture(
            r#"
const link = document.createElement('link').relList;
const anchor = document.createElement('a').relList;
const area = document.createElement('area').relList;
const supported = ['alternate', 'apple-touch-icon', 'apple-touch-icon-precomposed', 'canonical',
  'compression-dictionary', 'dns-prefetch', 'icon', 'manifest', 'modulepreload', 'next', 'preconnect',
  'prefetch', 'preload', 'prerender', 'stylesheet', 'STYLESHEET', 'Prefetch'];
const unsupported = ['author', 'bookmark', 'expect', 'help', 'license', 'nofollow', 'noopener', 'prev',
  'search', 'shortcut', 'mask-icon', 'serviceworker', ''];
let thrown = '';
try { document.createElement('div').classList.supports('x'); } catch (error) { thrown = error.name; }
const checks = [
  supported.every(token => link.supports(token)),
  unsupported.every(token => !link.supports(token)),
  ['noopener', 'noreferrer', 'opener', 'NoOpener'].every(token => anchor.supports(token) && area.supports(token)),
  !anchor.supports('prefetch') && !area.supports('stylesheet'),
  thrown === 'TypeError',
];
document.body.textContent = checks.every(Boolean) ? 'reference tokens' : checks.join(',');
"#,
        );
        assert!(
            result["html"]
                .as_str()
                .is_some_and(|h| h.contains("<body>reference tokens</body>")),
            "{} {}",
            result["html"],
            result["errors"]
        );
    }

    #[test]
    fn prefetch_links_load_build_files_and_keep_other_targets_pending() {
        let result = run_resource_fixture(
            r#"
const events = [];
function link(rel, href) {
  const element = document.createElement('link');
  element.rel = rel;
  element.href = href;
  element.onload = () => events.push('load ' + href);
  element.onerror = () => events.push('error ' + href);
  document.head.appendChild(element);
}
link('prefetch', '/page.html');
link('prefetch', '/docs');
link('prefetch', '/missing.html');
link('prefetch', 'https://cdn.example/next.html');
link('next prefetch', '/second.html');
setTimeout(() => { document.body.dataset.events = events.join('|') || 'none'; }, 50);
"#,
            serde_json::json!({"resources": {}}),
            &[
                ("page.html", b"<p>page</p>"),
                ("second.html", b"<p>second</p>"),
                ("docs/index.html", b"<p>docs</p>"),
            ],
        );
        assert!(
            result["html"]
                .as_str()
                .is_some_and(|h| h.contains("data-events=\"load /page.html|load /second.html\"")),
            "{} {}",
            result["html"],
            result["errors"]
        );
        let pending: Vec<&str> = result["network"]["pending"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|entry| entry["type"] == "prefetch")
            .filter_map(|entry| entry["url"].as_str())
            .collect();
        assert_eq!(
            pending,
            vec![
                "https://dui.local/docs",
                "https://dui.local/missing.html",
                "https://cdn.example/next.html"
            ],
            "{}",
            result["network"]
        );
        let answered: Vec<&str> = result["network"]["answered"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|entry| entry["type"] == "prefetch" && entry["source"] == "local-file")
            .filter_map(|entry| entry["url"].as_str())
            .collect();
        assert_eq!(
            answered,
            vec![
                "https://dui.local/page.html",
                "https://dui.local/second.html"
            ],
            "{}",
            result["network"]
        );
    }

    #[test]
    fn icon_links_are_not_page_resources() {
        let result = run_resource_fixture(
            r#"
const events = [];
function icon(rel, href) {
  const link = document.createElement('link');
  link.rel = rel;
  link.href = href;
  link.onload = () => events.push('load ' + href);
  link.onerror = () => events.push('error ' + href);
  link.addEventListener('load', () => events.push('listener load ' + href));
  link.addEventListener('error', () => events.push('listener error ' + href));
  document.head.appendChild(link);
  return link;
}
icon('icon', '/favicon.svg');
icon('icon', '/missing.ico');
icon('shortcut icon', 'https://assets.example/favicon.png');
const later = icon('help', '/missing-later.ico');
const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
const image = document.createElementNS('http://www.w3.org/2000/svg', 'image');
image.setAttribute('href', '/missing-image.svg');
svg.appendChild(image);
document.body.appendChild(svg);
setTimeout(() => {
  later.rel = 'icon';
  later.href = '/favicon.svg';
  setTimeout(() => { document.body.dataset.events = events.join('|') || 'none'; }, 50);
}, 10);
"#,
            serde_json::json!({"resources": {}}),
            &[(
                "favicon.svg",
                b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>",
            )],
        );
        assert!(
            result["html"]
                .as_str()
                .is_some_and(|h| h.contains("data-events=\"none\"")),
            "{} {}",
            result["html"],
            result["errors"]
        );
        let entries: Vec<&serde_json::Value> = ["answered", "failed", "pending"]
            .iter()
            .flat_map(|status| result["network"][*status].as_array().into_iter().flatten())
            .collect();
        assert!(
            entries.iter().all(|entry| entry["type"] != "icon"
                && !entry["url"]
                    .as_str()
                    .is_some_and(|url| url.contains(".ico") || url.contains("favicon"))),
            "{}",
            result["network"]
        );
        // SVG external references are still document requests.
        assert!(
            entries.iter().any(|entry| entry["type"] == "svg-image"
                && entry["url"] == "https://dui.local/missing-image.svg"),
            "{}",
            result["network"]
        );
    }

    #[test]
    fn dialog_close_preserves_results_and_queues_events_only_for_open_dialogs() {
        let result = run_timer_fixture(
            r#"
const d = document.body.appendChild(document.createElement("dialog"));
const other = document.createElement("dialog");
const order = [];
d.onbeforetoggle = e => {
  order.push([e.type, e.oldState, e.newState, e.source === null, e.cancelable, d.open, d.returnValue].join('/'));
  e.preventDefault();
};
d.ontoggle = e => order.push(e.type + '/' + e.oldState + '/' + e.newState);
d.onclose = e => order.push(e.type + '/' + e.bubbles + '/' + d.returnValue);
d.close("ignored");
d.open = true;
d.close(42);
d.close("ignored again");
order.push([d.hasAttribute("open"), d.returnValue, other.returnValue === ""].join('/'));
Promise.resolve().then(() => order.push("microtask"));
setTimeout(() => { document.body.textContent = order.join("|"); }, 5);
"#,
        );
        let html = result["html"].as_str().expect("html");
        assert!(
            html.contains("<body>beforetoggle/open/closed/true/false/true/|false/42/true|microtask|toggle/open/closed|close/false/42</body>"),
            "{html} {}", result["errors"]
        );
    }

    #[test]
    fn dialog_close_rechecks_open_state_and_coalesces_only_pending_toggles() {
        let result = run_timer_fixture(
            r#"
const d = document.createElement('dialog');
const log = [];
d.returnValue = 'initial';
d.addEventListener('beforetoggle', () => d.removeAttribute('open'), {once:true});
d.addEventListener('toggle', () => log.push('toggle'));
d.addEventListener('close', () => log.push('close'));
d.open = true;
d.close('discard');
log.push(d.returnValue);
d.open = true;
d.close('kept');
d.open = true;
d.close();
log.push(d.returnValue);
setTimeout(() => { document.body.textContent = log.join('|'); }, 5);
"#,
        );
        let html = result["html"].as_str().expect("html");
        assert!(
            html.contains("<body>initial|kept|close|toggle|close</body>"),
            "{html} {}",
            result["errors"]
        );
    }

    #[test]
    fn range_geometry_is_empty_only_for_proven_detached_content() {
        let result = run_timer_fixture(
            r#"
const container = document.createElement('div');
container.textContent = 'abc';
const range = document.createRange();
range.selectNodeContents(container.firstChild);
const read = () => {
  const rects = range.getClientRects();
  return [range.getBoundingClientRect().width,rects.length,rects.item(0)?.width ?? 'empty'];
};
const rows = [read()];
document.body.append(container);
rows.push(read());
range.collapse(true);
rows.push(read());
container.remove();
range.selectNodeContents(container.firstChild);
rows.push(read());
document.body.dataset.track = rows.map(row => row.join(',')).join('|');
"#,
        );
        let html = result["html"].as_str().expect("html");
        assert!(
            html.contains("0,0,empty|NaN,1,NaN|NaN,1,NaN|0,0,empty"),
            "{html}"
        );
        let reads = &result["measurementReads"];
        assert_eq!(reads["count"], 8);
        assert_eq!(reads["lookupCount"], 0);
        assert_eq!(reads["nonFiniteAnswers"]["count"], 4);
        assert_eq!(reads["reads"][0]["api"], "Range.getClientRects");
        assert_eq!(reads["reads"][1]["answer"]["width"], 0);
        assert_eq!(reads["reads"][2]["status"], "unknown");
    }

    #[test]
    fn detached_html_metrics_use_the_live_receiver_without_requesting_layout() {
        let result = run_timer_fixture(
            r#"
const e = document.createElement('div');
e.style.cssText = 'width:120px;height:48px;padding:4px;overflow:scroll';
const read = () => [e.getBoundingClientRect().width,e.getClientRects().length,
  e.clientWidth,e.clientHeight,e.clientLeft,e.clientTop,e.offsetWidth,e.offsetHeight,
  e.offsetLeft,e.offsetTop,e.scrollWidth,e.scrollHeight];
const a = read();
document.body.append(e);
const live = e.offsetWidth;
e.remove();
const b = read();
document.createDocumentFragment().append(e);
const c = read();
document.body.append(e);
document.body.dataset.track = [a,b,c].map(row => row.every(x => x === 0)).concat(live).join(',');
"#,
        );
        let html = result["html"].as_str().expect("html");
        assert!(html.contains("true,true,true,NaN"), "{html}");
        assert_eq!(result["measurementReads"]["count"], 37);
        assert_eq!(result["measurementReads"]["nonFiniteAnswers"]["count"], 1);
    }

    #[test]
    fn detached_box_proof_excludes_shadow_trees_svg_and_foreign_documents() {
        let result = run_timer_fixture(
            r#"
const host = document.createElement('div');
const shadow = host.attachShadow({mode:'open'}).appendChild(document.createElement('span'));
const svg = document.createElementNS('http://www.w3.org/2000/svg','svg');
const foreign = document.implementation.createHTMLDocument('').createElement('div');
const connected = document.body.appendChild(document.createElement('span'));
Object.defineProperty(connected, 'isConnected', {value:false});
document.body.dataset.track = [shadow,svg,foreign,connected].map(e => e.getBoundingClientRect().width).join(',');
"#,
        );
        let html = result["html"].as_str().expect("html");
        assert!(html.contains("NaN,NaN,NaN,NaN"), "{html}");
        assert_eq!(result["measurementReads"]["nonFiniteAnswers"]["count"], 4);
    }

    #[test]
    fn finite_script_effects_follow_virtual_time_and_do_not_install_keyframes() {
        let result = run_timer_fixture(
            r#"
const target = document.body.appendChild(document.createElement('span'));
target.style.width = '12px';
const a = target.animate([{width:'6px'},{width:'8px'}],{id:'fade',delay:10,duration:20,iterations:2});
const entries = [a.id, a.playState, document.getAnimations().length, document.body.getAnimations().length,
  document.body.getAnimations({subtree:true})[0] === a, a.finished === a.finished];
a.finished.then(done => entries.push(done === a, a.playState, a.currentTime, target.getAnimations().length));
a.onfinish = () => {document.body.dataset.track = entries.join(',') + ',' + target.style.width;};
setTimeout(() => entries.push(a.currentTime),25);
"#,
        );
        let html = result["html"].as_str().expect("html");
        assert!(
            html.contains("fade,running,1,0,true,true,25,true,finished,50,0,12px"),
            "{html}"
        );
        assert_eq!(result["scriptAnimationCount"], 1);
        assert_eq!(result["settle"]["pendingTimers"], 0);
    }

    #[test]
    fn forward_fill_keeps_the_finished_effect_until_cancellation() {
        let result = run_timer_fixture(
            r#"
const a = document.body.animate({opacity:[0,1]}, {delay:100,duration:0,fill:'both'});
a.onfinish = () => {
  const before = [a.playState, a.currentTime, a.playbackRate, document.getAnimations().length];
  a.cancel();
  document.body.dataset.track = [...before, a.playState, document.getAnimations().length].join(',');
};
"#,
        );
        let html = result["html"].as_str().expect("html");
        assert!(html.contains("finished,100,1,1,idle,0"), "{html}");
        assert_eq!(result["settle"]["pendingTimers"], 0);
    }

    #[test]
    fn script_effect_cancel_finish_and_unsupported_timing_are_distinct() {
        let result = run_timer_fixture(
            r#"
const a = document.body.animate([], 50);
a.finished.catch(e => document.body.dataset.error = e.name);
a.addEventListener('cancel', () => document.body.dataset.cancel = a.playState);
a.onfinish = () => document.body.dataset.bad = 'finished';
a.cancel(); a.cancel();
const b = document.body.animate([], 500);
b.finish(); b.finish();
b.finished.then(() => document.body.dataset.done = String(b.currentTime));
const rejected = [];
for (const timing of [-1,{duration:10001},{pseudoElement:'::before'}]) {
  try {document.body.animate([],timing);} catch(e) {rejected.push(e.name);}
}
document.body.dataset.unsupported = rejected.join(',');
"#,
        );
        let html = result["html"].as_str().expect("html");
        for marker in [
            "data-error=\"AbortError\"",
            "data-cancel=\"idle\"",
            "data-done=\"500\"",
            "TypeError,NotSupportedError,NotSupportedError",
        ] {
            assert!(html.contains(marker), "{html}");
        }
        assert!(!html.contains("data-bad="));
        assert_eq!(result["scriptAnimationCount"], 2);
        assert_eq!(result["settle"]["pendingTimers"], 0);
    }

    #[test]
    fn effects_reach_the_output_with_their_start_and_target() {
        let result = run_timer_fixture(
            r#"
document.body.innerHTML = '<i></i><b></b>';
const [i, b] = document.body.children;
i.animate({ opacity: [0, 1] }, { duration: 100, iterations: Infinity, easing: 'ease-in' });
i.animate({ opacity: [1, 0] }, 50).cancel();
setTimeout(() => {
  const finished = b.animate([{ left: '1px' }], { duration: 400, fill: 'forwards' });
  setTimeout(() => finished.finish(), 100);
}, 300);
let end = 'none';
try { i.getAnimations()[0].finish(); } catch (error) { end = error.name; }
document.body.dataset.end = end;
"#,
        );
        let html = result["html"].as_str().expect("html");
        assert!(html.contains("data-end=\"InvalidStateError\""), "{html}");
        let effects = result["scriptEffects"].as_array().expect("effects");
        let [endless, finished] = &effects[..] else {
            panic!("the cancelled effect is gone: {effects:?}");
        };
        assert_eq!(endless["timing"]["iterations"], "infinite");
        assert_eq!(endless["startMs"], 0);
        // The end of the effect, 400 ms after its start, comes at 400 ms.
        assert_eq!(finished["startMs"], 0);
        let tree = result["tree"].to_string();
        let names = [endless, finished].map(|effect| effect["name"].as_str().expect("a name"));
        for name in names {
            assert!(
                tree.contains(&format!("\"scriptEffects\":[\"{name}\"]")),
                "{tree}"
            );
        }
        assert_eq!(result["settle"]["pendingTimers"], 0);
    }

    #[test]
    fn svg_font_size_presentation_yields_to_css_and_tracks_mutations() {
        let result = run_timer_fixture(
            r#"
document.body.innerHTML = '<style>svg{font-size:12px}.label{font:17px sans-serif}</style><svg><text font-size="11"><tspan>sample</tspan></text></svg>';
const text = document.querySelector('text');
const child = text.firstElementChild;
const size = getComputedStyle(child);
const values = [getComputedStyle(text).fontSize, size.getPropertyValue('font-size')];
text.setAttribute('font-size', '13.5px');
values.push(size.fontSize);
text.classList.add('label');
values.push(size.fontSize);
child.setAttribute('font-size', '14');
values.push(size.fontSize);
child.style.fontSize = '19px';
values.push(size.fontSize);
child.style.removeProperty('font-size');
document.styleSheets[0].insertRule('tspan { font-size: 20px !important }', 0);
values.push(size.fontSize);
document.styleSheets[0].deleteRule(0);
values.push(size.fontSize);
child.removeAttribute('font-size');
text.classList.remove('label');
values.push(size.fontSize);
text.removeAttribute('font-size');
values.push(size.fontSize);
document.body.dataset.sizes = values.join(',');
"#,
        );
        let html = result["html"].as_str().expect("html");
        assert!(
            html.contains("data-sizes=\"11px,11px,13.5px,17px,14px,19px,20px,14px,13.5px,12px\""),
            "{html}"
        );
    }

    #[test]
    fn svg_font_size_resolves_relative_attributes_without_mutating_the_document() {
        let result = run_timer_fixture(
            r#"
document.body.innerHTML = '<svg style="font-size:12px"><text font-size="1.5em">a<tspan font-size="50%">c</tspan></text><text font-size="0">b</text><text font-size="2rem">d</text><text font-size="bogus">e</text></svg><div font-size="11">c</div>';
const before = document.body.innerHTML;
const values = [...document.querySelectorAll('text,tspan,div')].map(e => getComputedStyle(e).fontSize);
document.body.dataset.unchanged = String(before === document.body.innerHTML);
document.body.dataset.sizes = values.join(',');
"#,
        );
        let html = result["html"].as_str().expect("html");
        assert!(html.contains("data-unchanged=\"true\""), "{html}");
        assert!(
            html.contains("data-sizes=\"18px,9px,0px,32px,12px,16px\""),
            "{html}"
        );
    }

    fn order_recorder(script: &str) -> String {
        format!(
            "function mark(name){{document.body.setAttribute('data-order',(document.body.getAttribute('data-order')||'')+name+';');}}\n{script}"
        )
    }

    fn order_attribute(output: &serde_json::Value) -> String {
        let html = output["html"].as_str().expect("html");
        let marker = "data-order=\"";
        let start = html
            .find(marker)
            .map(|index| index + marker.len())
            .expect("data-order attribute");
        let rest = &html[start..];
        let end = rest.find('"').expect("data-order closing quote");
        rest[..end].to_string()
    }

    #[test]
    fn message_channel_after_timeout_matches_browser_order() {
        let output = run_timer_fixture(&order_recorder(
            r#"setTimeout(() => mark('timeout'), 0);
const channel = new MessageChannel();
channel.port1.onmessage = () => mark('channel');
channel.port2.postMessage(null);
Promise.resolve().then(() => mark('promise'));"#,
        ));
        assert_eq!(
            order_attribute(&output),
            "promise;timeout;channel;",
            "{output}"
        );
    }

    #[test]
    fn message_channel_before_timeout_matches_browser_order() {
        let output = run_timer_fixture(&order_recorder(
            r#"const channel = new MessageChannel();
channel.port1.onmessage = () => mark('channel');
channel.port2.postMessage(null);
setTimeout(() => mark('timeout'), 0);
Promise.resolve().then(() => mark('promise'));"#,
        ));
        assert_eq!(
            order_attribute(&output),
            "promise;channel;timeout;",
            "{output}"
        );
    }

    #[test]
    fn window_post_message_is_virtual_and_ordered_against_timers() {
        let output = run_timer_fixture(&order_recorder(
            r#"setTimeout(() => mark('timeout'), 0);
window.addEventListener('message', () => mark('window-message'));
window.postMessage(null, '*');
Promise.resolve().then(() => mark('promise'));"#,
        ));
        assert_eq!(
            order_attribute(&output),
            "promise;timeout;window-message;",
            "{output}"
        );
    }

    #[test]
    fn message_channel_delivery_is_fifo_across_ports() {
        let output = run_timer_fixture(&order_recorder(
            r#"const first = new MessageChannel();
const second = new MessageChannel();
first.port1.onmessage = () => {
  mark('first');
  if (!document.body.hasAttribute('data-reposted')) {
    document.body.setAttribute('data-reposted', 'yes');
    first.port2.postMessage(null);
  }
};
second.port1.onmessage = () => mark('second');
first.port2.postMessage(null);
second.port2.postMessage(null);
Promise.resolve().then(() => mark('promise'));"#,
        ));
        assert_eq!(
            order_attribute(&output),
            "promise;first;second;first;",
            "{output}"
        );
    }

    #[test]
    fn message_channel_close_drops_an_already_enqueued_delivery() {
        let output = run_timer_fixture(&order_recorder(
            r#"const channel = new MessageChannel();
channel.port1.onmessage = () => mark('message');
channel.port2.postMessage(null);
channel.port1.close();
setTimeout(() => mark('timeout'), 0);"#,
        ));
        assert_eq!(order_attribute(&output), "timeout;", "{output}");
    }

    #[test]
    fn idle_callbacks_run_after_ready_tasks_with_a_deterministic_deadline() {
        let output = run_timer_fixture(&order_recorder(
            r#"setTimeout(() => mark('timeout'), 0);
requestIdleCallback((deadline) => {
  const bounded = deadline.timeRemaining() > 0 && deadline.timeRemaining() <= 50;
  mark(`idle-first:${deadline.didTimeout}:${bounded}`);
});
requestIdleCallback((deadline) => {
  const bounded = deadline.timeRemaining() > 0 && deadline.timeRemaining() <= 50;
  mark(`idle-second:${deadline.didTimeout}:${bounded}`);
});
Promise.resolve().then(() => mark('promise'));"#,
        ));
        assert_eq!(
            order_attribute(&output),
            "promise;timeout;idle-first:false:true;idle-second:false:true;",
            "{output}"
        );
    }

    #[test]
    fn idle_callback_timeout_caps_the_deadline_without_forcing_timeout() {
        let output = run_timer_fixture(&order_recorder(
            r#"requestIdleCallback((deadline) => mark(`idle:${deadline.didTimeout}:${deadline.timeRemaining()}`), { timeout: 20 });"#,
        ));
        assert_eq!(order_attribute(&output), "idle:false:20;", "{output}");
    }

    #[test]
    fn idle_callback_timeout_fires_when_virtual_work_keeps_the_loop_busy() {
        let output = run_timer_fixture(&order_recorder(
            r#"let step = 0;
function busy() {
  mark(`busy${step}`);
  step += 1;
  if (step < 8) setTimeout(busy, 10);
}
setTimeout(busy, 0);
requestIdleCallback((deadline) => mark(`idle:${deadline.didTimeout}:${deadline.timeRemaining()}`), { timeout: 55 });"#,
        ));
        assert_eq!(
            order_attribute(&output),
            "busy0;busy1;busy2;busy3;busy4;busy5;idle:true:0;busy6;busy7;",
            "{output}"
        );
    }

    #[test]
    fn scheduler_yield_inside_an_idle_callback_is_a_background_continuation() {
        let output = run_timer_fixture(&order_recorder(
            r#"setTimeout(() => mark('outer-timeout'), 0);
requestIdleCallback(async () => {
  mark('idle');
  setTimeout(() => mark('inner-timeout'), 0);
  await scheduler.yield();
  mark('idle-continuation');
});"#,
        ));
        assert_eq!(
            order_attribute(&output),
            "outer-timeout;idle;inner-timeout;idle-continuation;",
            "{output}"
        );
    }

    #[test]
    fn scheduler_tasks_order_by_priority_against_timers_and_microtasks() {
        let output = run_timer_fixture(&order_recorder(
            r#"scheduler.postTask(() => mark('background'), { priority: 'background' }).then(() => mark('background-then'));
setTimeout(() => mark('timeout'), 0);
scheduler.postTask(() => mark('visible'), { priority: 'user-visible' }).then(() => mark('visible-then'));
scheduler.postTask(() => mark('blocking'), { priority: 'user-blocking' }).then(() => mark('blocking-then'));
Promise.resolve().then(() => mark('promise'));"#,
        ));
        assert_eq!(
            order_attribute(&output),
            "promise;blocking;blocking-then;timeout;visible;visible-then;background;background-then;",
            "{output}"
        );
    }

    #[test]
    fn scheduler_tasks_with_equal_priority_run_in_posting_order() {
        let output = run_timer_fixture(&order_recorder(
            r#"setTimeout(() => mark('timeout'), 0);
scheduler.postTask(() => mark('default-first'));
scheduler.postTask(() => mark('default-second'));
Promise.resolve().then(() => mark('promise'));"#,
        ));
        assert_eq!(
            order_attribute(&output),
            "promise;timeout;default-first;default-second;",
            "{output}"
        );
    }

    #[test]
    fn scheduler_yield_inherits_priority_as_a_continuation() {
        let output = run_timer_fixture(&order_recorder(
            r#"scheduler.postTask(async () => {
  mark('task');
  await scheduler.yield();
  mark('continuation');
}, { priority: 'background' });
scheduler.postTask(() => mark('background'), { priority: 'background' });
setTimeout(() => mark('timeout'), 0);"#,
        ));
        assert_eq!(
            order_attribute(&output),
            "timeout;task;continuation;background;",
            "{output}"
        );
    }

    #[test]
    fn scheduler_yield_state_crosses_promise_continuations() {
        let output = run_timer_fixture(&order_recorder(
            r#"setTimeout(() => mark('outer-timeout'), 0);
scheduler.postTask(() => {
  mark('task');
  Promise.resolve().then(async () => {
    mark('promise-continuation');
    setTimeout(() => mark('inner-timeout'), 0);
    await scheduler.yield();
    mark('yield-continuation');
  });
}, { priority: 'background' });"#,
        ));
        assert_eq!(
            order_attribute(&output),
            "outer-timeout;task;promise-continuation;inner-timeout;yield-continuation;",
            "{output}"
        );
    }

    #[test]
    fn scheduler_yield_state_does_not_enter_continuations_registered_outside_the_task() {
        let output = run_timer_fixture(&order_recorder(
            r#"let resolveOutside;
new Promise((resolve) => { resolveOutside = resolve; }).then(async () => {
  mark('promise-continuation');
  setTimeout(() => mark('inner-timeout'), 0);
  await scheduler.yield();
  mark('yield-continuation');
});
setTimeout(() => mark('outer-timeout'), 0);
scheduler.postTask(() => {
  mark('task');
  resolveOutside();
}, { priority: 'background' });"#,
        ));
        assert_eq!(
            order_attribute(&output),
            "outer-timeout;task;promise-continuation;yield-continuation;inner-timeout;",
            "{output}"
        );
    }

    #[test]
    fn scheduler_delays_are_timer_tasks_before_priority_tasks() {
        let output = run_timer_fixture(&order_recorder(
            r#"scheduler.postTask(() => mark('background-0'), { priority: 'background' });
scheduler.postTask(() => mark('visible-10'), { priority: 'user-visible', delay: 10 });
scheduler.postTask(() => mark('blocking-10'), { priority: 'user-blocking', delay: 10 });
scheduler.postTask(() => mark('visible-0'), { priority: 'user-visible' });
setTimeout(() => mark('timeout-10'), 10);"#,
        ));
        assert_eq!(
            order_attribute(&output),
            "visible-0;background-0;blocking-10;timeout-10;visible-10;",
            "{output}"
        );
    }

    #[test]
    fn task_controller_repriortizes_pending_scheduler_tasks() {
        let output = run_timer_fixture(&order_recorder(
            r#"const controller = new TaskController({ priority: 'background' });
scheduler.postTask(() => mark('dynamic'), { signal: controller.signal });
setTimeout(() => mark('timeout'), 0);
controller.signal.addEventListener('prioritychange', (event) => mark(`prioritychange:${event.previousPriority}`));
controller.setPriority('user-blocking');"#,
        ));
        assert_eq!(
            order_attribute(&output),
            "prioritychange:background;dynamic;timeout;",
            "{output}"
        );
    }

    #[test]
    fn task_controller_abort_rejects_and_removes_pending_scheduler_tasks() {
        let output = run_timer_fixture(&order_recorder(
            r#"const controller = new TaskController();
scheduler.postTask(() => mark('aborted-task'), { signal: controller.signal }).then(
  () => mark('resolved'),
  (reason) => mark(`rejected:${reason && reason.name}`),
);
scheduler.postTask(() => mark('survivor'));
controller.abort();"#,
        ));
        assert_eq!(
            order_attribute(&output),
            "rejected:AbortError;survivor;",
            "{output}"
        );
    }

    #[test]
    fn feature_detected_missing_browser_apis_are_reported_without_library_matching() {
        let output = run_timer_fixture(
            r#"if (typeof BroadcastChannel === 'undefined') {
  document.body.setAttribute('data-broadcast-channel', 'missing');
}
if (typeof window.MessageChannel === 'undefined') {
  document.body.setAttribute('data-message-channel', 'missing');
}"#,
        );
        let missing = output["missingBrowserApis"]
            .as_array()
            .expect("missingBrowserApis");
        assert!(
            missing.iter().any(|name| name == "BroadcastChannel"),
            "{missing:?}"
        );
        assert!(
            !missing.iter().any(|name| name == "MessageChannel"),
            "{missing:?}"
        );
    }

    #[test]
    fn missing_browser_api_diagnostics_preserve_window_feature_detection() {
        let output = run_timer_fixture(&order_recorder(
            r#"const owner = document.defaultView;
if (owner instanceof Window && owner instanceof EventTarget) mark('window');
if (!Object.hasOwn(owner, 'BroadcastChannel')) mark('absent');
if (!('LaunchParams' in owner)) mark('guarded');
if ('BroadcastChannel' in owner) new owner.BroadcastChannel('unexpected');
else mark('fallback');
if (owner.BroadcastChannel === undefined) mark('undefined');
try { BroadcastChannel; } catch (error) { mark(error.name); }
const element = document.createElement('div');
element.id = 'BroadcastChannel';
document.body.append(element);
if ('BroadcastChannel' in owner && owner.BroadcastChannel === element) mark('named');
element.remove();
owner.BroadcastChannel = class {};
if ('BroadcastChannel' in owner && new BroadcastChannel() instanceof owner.BroadcastChannel) mark('installed');"#,
        ));
        assert_eq!(
            order_attribute(&output),
            "window;absent;guarded;fallback;undefined;ReferenceError;named;installed;",
            "{output}"
        );
        let missing = output["missingBrowserApis"]
            .as_array()
            .expect("missingBrowserApis");
        assert!(
            missing.iter().any(|name| name == "LaunchParams"),
            "{missing:?}"
        );
        assert_eq!(
            missing
                .iter()
                .filter(|name| *name == "BroadcastChannel")
                .count(),
            1,
            "{missing:?}"
        );
    }

    #[test]
    fn editing_command_probes_report_absence_without_touching_the_clipboard() {
        let output = run_timer_fixture(&order_recorder(
            r#"const query = Document.prototype.queryCommandSupported;
for (const name of ['cut', 'copy', 'paste', 'undo', 'unknown']) {
  if (document.queryCommandSupported(name) === false) mark(name);
}
for (const test of [
  () => query.call({}, 'copy'),
  () => document.queryCommandSupported(),
  () => document.queryCommandSupported(Symbol()),
]) {
  try { test(); } catch (error) { if (error instanceof TypeError) mark('type'); }
}
document.queryCommandSupported({toString() { mark('converted'); return 'copy'; }});
if (!('execCommand' in document) && typeof navigator.clipboard.writeText === 'function') mark('async');"#,
        ));
        assert_eq!(
            order_attribute(&output),
            "cut;copy;paste;undo;unknown;type;type;type;converted;async;",
            "{output}"
        );
        assert_eq!(
            output["clipboard"],
            serde_json::json!({"reads": [], "writes": []})
        );
        assert!(
            output["missingBrowserApis"]
                .as_array()
                .expect("API evidence")
                .iter()
                .any(|name| name == "Document.execCommand")
        );
    }

    #[test]
    fn a_timer_that_reschedules_its_own_callback_stops_at_the_recurring_bound() {
        let output = run_timer_fixture(
            "function poll() { setTimeout(poll, 1000); }\nsetTimeout(poll, 1000);",
        );
        assert_eq!(output["settled"], true, "{output}");
        let drain = &output["timerDrain"];
        assert_eq!(drain["recurringFired"], serde_json::json!(512), "{drain}");
        assert_eq!(drain["remaining"], serde_json::json!(1), "{drain}");
    }

    #[test]
    fn finite_one_shot_work_past_the_recurring_bound_finishes_before_settle() {
        let output = run_timer_fixture(
            "let steps = 0;\nfunction step() {\n  steps += 1;\n  if (steps < 3000) { setTimeout(() => step(), 0); return; }\n  const done = document.createElement('div');\n  done.id = 'done';\n  document.body.appendChild(done);\n}\nsetTimeout(() => step(), 100);",
        );
        assert_eq!(output["settled"], true, "{output}");
        assert_eq!(
            output["settle"]["pendingTimers"],
            serde_json::json!(0),
            "{}",
            output["settle"]
        );
        let html = output["html"].as_str().expect("html");
        assert!(html.contains(r#"id="done""#), "{}", output["timerDrain"]);
    }

    #[test]
    fn unfinished_timer_deadlines_are_not_selectable() {
        let script = r#"
setTimeout(() => { document.body.dataset.first = 'complete'; }, 600);
setTimeout(() => {
  document.body.dataset.partial = 'yes';
  setInterval(() => {}, 0);
}, 700);
setTimeout(() => { document.body.dataset.future = 'yes'; }, 800);
"#;
        for ms in [600, 700, 800] {
            let out = run_selected_fixture(
                script,
                serde_json::json!({"executionTime": {"selection":"time","timeMs":ms}}),
                &[],
            );
            assert_eq!(out["settle"]["pendingTimers"], 2);
            let times = &out["timeStates"];
            assert_eq!(
                times["offered"].as_array().expect("times").len(),
                2,
                "{times}"
            );
            assert_eq!(times["offered"][1]["timeMs"], 600);
            assert_eq!(times["beyondHorizon"], false);
            assert_eq!(times["capped"], false);
            assert_eq!(times["unfinishedFromMs"], 700);
            if ms == 600 {
                assert_eq!(times["selection"]["timeMs"], 600);
                let html = out["html"].as_str().expect("html");
                assert!(html.contains("data-first"));
                assert!(!html.contains("data-partial"));
            } else {
                assert!(times["selection"].is_null());
                assert_eq!(times["selectionError"], "not-an-offered-due-time");
            }
        }
    }

    #[test]
    fn recurring_work_pending_only_past_the_horizon_is_not_unfinished() {
        let output = run_timer_fixture(
            r#"
let ticks = 0;
setInterval(() => { document.body.dataset.ticks = String(++ticks); }, 2000);
"#,
        );
        let times = &output["timeStates"];
        assert_eq!(output["settle"]["pendingTimers"], 1);
        assert_eq!(times["beyondHorizon"], true, "{times}");
        assert!(times["unfinishedFromMs"].is_null(), "{times}");
        let offered = times["offered"].as_array().expect("times");
        assert_eq!(offered.len(), 6, "{times}");
        assert!(
            offered
                .iter()
                .all(|state| state["afterSettleMs"].as_u64() <= Some(10000))
        );
    }

    #[test]
    fn distant_callback_chain_preserves_pending_order_across_drains() {
        let output = run_timer_fixture(
            r#"
const channel = new MessageChannel();
let ticks = 0;
function schedule() {
  setTimeout(() => channel.port2.postMessage('advance'), 30000);
}
channel.port1.onmessage = () => {
  document.body.dataset.ticks = String(++ticks);
  Promise.resolve().then(schedule);
};
schedule();
setTimeout(() => { document.body.dataset.overtook = 'yes'; }, 30000 * 514);
"#,
        );
        assert_eq!(output["completedWithoutFatalError"], true, "{output}");
        let html = output["html"].as_str().expect("html");
        assert!(html.contains(r#"data-ticks="512""#), "{html}");
        assert!(!html.contains("data-overtook"), "{html}");
        assert_eq!(output["timerDrain"]["remaining"], 2);
        assert_eq!(output["timeStates"]["beyondHorizon"], true);
        assert_eq!(
            output["timeStates"]["offered"]
                .as_array()
                .expect("states")
                .len(),
            1
        );
    }

    #[test]
    fn window_timer_delays_convert_once_before_ordering_and_requeue() {
        let output = run_timer_fixture(
            r#"
const log = [];
let conversions = 0;
const timer = setInterval((label) => {
  log.push(label);
  if (log.filter(s => s === label).length === 2) clearTimeout(String(timer));
}, {valueOf() { conversions++; return 1000.8; }}, 'tick');
setTimeout(() => log.push('timeout'), '1000.2');
setTimeout(() => log.push('overflow'), 2147483648);
setTimeout(() => log.push('infinite'), Infinity);
setTimeout(() => log.push('wrapped'), 4294967297);
setTimeout(() => log.push('zero'), -1);
setTimeout(() => {
  document.body.dataset.result = conversions + ':' + log.join(',');
}, 2001);
"#,
        );
        let html = output["html"].as_str().expect("html");
        assert!(
            html.contains("1:overflow,infinite,zero,wrapped,tick,timeout,tick"),
            "{html}"
        );
        assert_eq!(output["timerDrain"]["remaining"], 0);
        assert_eq!(output["timeStates"]["beyondHorizon"], false);
    }

    #[test]
    fn late_one_shot_continuations_and_independent_timers_still_run() {
        let output = run_timer_fixture(
            r#"
setTimeout(() => {
  document.body.dataset.late = 'yes';
  setTimeout(() => { document.body.dataset.continued = 'yes'; }, 0);
  for (let i = 0; i < 640; i++) {
    setTimeout(() => { document.body.dataset.last = String(i); }, 30000);
  }
}, 11000);
"#,
        );
        let html = output["html"].as_str().expect("html");
        assert!(html.contains(r#"data-late="yes""#), "{html}");
        assert!(html.contains(r#"data-continued="yes""#), "{html}");
        assert!(html.contains(r#"data-last="639""#), "{html}");
        assert_eq!(output["timerDrain"]["remaining"], 0);
        assert_eq!(output["timeStates"]["beyondHorizon"], true);
    }

    #[test]
    fn an_endless_one_shot_chain_stops_at_the_backstop() {
        let output =
            run_timer_fixture("function poll() { setTimeout(() => poll(), 1000); }\npoll();");
        assert_eq!(output["settled"], true, "{output}");
        let drain = &output["timerDrain"];
        assert_eq!(drain["fired"], serde_json::json!(8192), "{drain}");
        assert_eq!(drain["recurringFired"], serde_json::json!(0), "{drain}");
        assert_eq!(drain["remaining"], serde_json::json!(1), "{drain}");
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
