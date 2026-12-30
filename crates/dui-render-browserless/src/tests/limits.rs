//! Heap, RSS and locale limits of a worker process.

use super::tree_node_with_id;
use crate::{
    BrowserlessRenderer,
    client::posix_locale,
    process::{old_space_mebibytes, rss_safety_cap_bytes},
};
use dui_ports::{BrowserlessExecutionJob, Renderer as _};
use std::{fs, time::Duration};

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
    let job = document_job(build, html);
    let mut renderer = BrowserlessRenderer::new();
    let output = renderer.execute_browserless(&job).expect("execution");
    assert_eq!(output.output["settled"], true, "{}", output.output);
    let probe = tree_node_with_id(&output.output["tree"], "gc-probe").expect("probe");
    assert_eq!(probe["attributes"]["data-gc"], "undefined", "{probe}");
    check_memory_evidence(&output.output);
    let memory = output.output["memory"]
        .as_object()
        .expect("memory evidence");
    assert_eq!(memory["capBytes"], 512 * 1024 * 1024, "{memory:?}");
    assert_eq!(
        memory["measured"], "v8-heap-used-plus-external",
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
            .all(|entry| entry["measuredBytes"].as_u64().unwrap_or(u64::MAX) <= 512 * 1024 * 1024),
        "{checkpoints:?}"
    );
}

/// Reconstruct the first maximum independently from the raw V8 samples.
pub(super) fn check_memory_evidence(output: &serde_json::Value) {
    let memory = &output["memory"];
    let checkpoints = memory["checkpoints"].as_array().expect("memory samples");
    let mut peak = checkpoints.first().expect("at least one sample");
    for sample in checkpoints {
        let heap = sample["heapBytes"].as_u64().expect("heap");
        let external = sample["externalBytes"].as_u64().expect("external");
        assert_eq!(sample["measuredBytes"], heap + external);
        assert_eq!(sample["capBytes"], memory["capBytes"]);
        if heap + external > peak["measuredBytes"].as_u64().expect("maximum") {
            peak = sample;
        }
    }
    assert_eq!(&memory["peak"], peak);
}

#[test]
fn document_failure_preserves_the_sample_that_exceeded_the_cap() {
    let directory = tempfile::tempdir().expect("fixture");
    let html = directory.path().join("index.html");
    fs::write(&html, "<!doctype html><main>test</main>").expect("html");
    let mut job = document_job(directory.path().to_owned(), html);
    job.memory_cap_bytes = 1024 * 1024;
    let output = BrowserlessRenderer::new()
        .execute_browserless(&job)
        .expect("structured failure")
        .output;
    check_memory_evidence(&output);
    let failure = &output["failure"];
    assert_eq!(failure["code"], "memory-cap-exceeded");
    let error = &failure["error"];
    assert_eq!(error["name"], "MemoryCapExceeded");
    for field in ["capBytes", "measuredBytes", "checkpoint"] {
        assert_eq!(error[field], output["memory"]["peak"][field]);
    }
    assert!(error["measuredBytes"].as_u64().expect("bytes") > job.memory_cap_bytes);
}

/// The report of a module script under a cap of `mebibytes`, with an optional worker script.
#[track_caller]
fn run_module(script: &str, mebibytes: u64, worker: &str) -> serde_json::Value {
    let directory = tempfile::tempdir().expect("fixture");
    let html = directory.path().join("index.html");
    let page = format!(
        "<!doctype html><p id=\"out\"></p><script type=\"module\">
const show = (value) => document.getElementById('out').setAttribute('data-out', JSON.stringify(value));
{script}
</script>"
    );
    fs::write(&html, page).expect("html");
    fs::write(directory.path().join("worker.js"), worker).expect("worker");
    let mut job = document_job(directory.path().to_owned(), html);
    job.timeout = Duration::from_secs(30);
    job.memory_cap_bytes = mebibytes * 1024 * 1024;
    let output = BrowserlessRenderer::new()
        .execute_browserless(&job)
        .expect("execution")
        .output;
    check_memory_evidence(&output);
    output
}

#[track_caller]
fn shown(output: &serde_json::Value) -> serde_json::Value {
    assert_eq!(output["errors"], serde_json::json!([]), "{output}");
    let node = tree_node_with_id(&output["tree"], "out").unwrap_or_else(|| panic!("{output}"));
    let text = node["attributes"]["data-out"].as_str();
    serde_json::from_str(text.unwrap_or_else(|| panic!("nothing shown: {output}"))).expect("JSON")
}

/// Whether garbage was collected before the sample, for each checkpoint in order.
fn collected(output: &serde_json::Value) -> Vec<(&str, bool)> {
    let samples = output["memory"]["checkpoints"].as_array().expect("samples");
    samples
        .iter()
        .map(|sample| {
            let name = sample["checkpoint"].as_str().expect("name");
            (name, sample["collected"].as_bool().expect("mark"))
        })
        .collect()
}

fn collected_at(output: &serde_json::Value, name: &str) -> bool {
    let all = collected(output);
    let found = all.iter().find(|(checkpoint, _)| *checkpoint == name);
    found.unwrap_or_else(|| panic!("no {name}: {all:?}")).1
}

#[test]
fn kept_bytes_decide_on_both_sides_of_the_cap() {
    let kept = |mebibytes: u32| {
        format!(
            "globalThis.keep = new Uint8Array({mebibytes} << 20).fill(1);
(() => new Uint8Array(100 << 20).fill(1))();
show('done');"
        )
    };
    for _ in 0..2 {
        let under = run_module(&kept(80), 128, "");
        for entry in under["memory"]["checkpoints"].as_array().expect("checkpoints") {
            eprintln!("EDGE under {} {} {} {} {}", entry["checkpoint"], entry["measuredBytes"], entry["heapBytes"], entry["externalBytes"], entry["collected"]);
        }
        assert_eq!(shown(&under), "done");

        let over = run_module(&kept(94), 128, "");
        for entry in over["memory"]["checkpoints"].as_array().expect("checkpoints") {
            eprintln!("EDGE over {} {} {} {} {}", entry["checkpoint"], entry["measuredBytes"], entry["heapBytes"], entry["externalBytes"], entry["collected"]);
        }
        eprintln!("FAILURE {}", over["failure"]["code"]);
        assert_eq!(over["failure"]["code"], "memory-cap-exceeded", "{over}");
        assert_eq!(over["failure"]["error"]["checkpoint"], "module-evaluated");
        assert!(collected_at(&over, "module-evaluated"));
    }
}

#[test]
fn a_page_that_allocates_quickly_between_checkpoints_fails_only_for_what_it_keeps() {
    let churn = |keep: &str| {
        format!(
            "globalThis.keep = [];
let step = 0;
(function next() {{
  for (let i = 0; i < 10; i++) new Uint8Array(4 << 20).fill(1);
  {keep}
  show(++step);
  if (step < 24) setTimeout(next, 5);
}})();"
        )
    };
    let freed = run_module(&churn(""), 128, "");
    assert_eq!(shown(&freed), 24);
    let kept = run_module(
        &churn("keep.push(new Uint8Array(8 << 20).fill(1));"),
        128,
        "",
    );
    assert_eq!(kept["failure"]["code"], "memory-cap-exceeded", "{kept}");
    assert_eq!(kept["failure"]["error"]["checkpoint"], "settled");
}

/// The worker does not wait for these promises, so the page also works in the last turn. V8 often
/// frees these buffers before a sample, so whether the checkpoint has to collect is open.
#[test]
fn garbage_of_the_last_turn_does_not_fail_a_page() {
    let output = run_module(
        "const empty = new Uint8Array([0, 97, 115, 109, 1, 0, 0, 0]);
(async () => {
  for (let i = 0; i < 60; i++) {
    await WebAssembly.compile(empty);
    (() => { new Uint8Array(100 << 20)[0] = 1; })();
  }
})();
show('done');",
        128,
        "",
    );
    assert_eq!(shown(&output), "done");
}

#[test]
fn a_page_collects_at_fixed_checkpoints_from_its_first_observer_of_garbage() {
    let plain = run_module(
        "show([typeof WeakRef, typeof FinalizationRegistry]);",
        512,
        "",
    );
    assert_eq!(shown(&plain), serde_json::json!(["function", "function"]));
    let marks = collected(&plain);
    assert!(marks.iter().all(|(_, collected)| !collected), "{marks:?}");

    for _ in 0..3 {
        let weak = run_module(
            "const refs = [];
(() => { for (let i = 0; i < 20; i++) refs.push(new WeakRef({ i })); })();
setTimeout(() => show(refs.filter((ref) => ref.deref()).length), 10);",
            512,
            "",
        );
        assert_eq!(shown(&weak), 0);
        assert!(!collected_at(&weak, "module-linked"));
        assert!(collected_at(&weak, "module-evaluated"));
        assert!(collected_at(&weak, "output"));

        let registry = run_module(
            "const order = [];
const registry = new FinalizationRegistry((value) => order.push(value));
(() => { for (let i = 0; i < 3; i++) registry.register({}, i); })();
setTimeout(() => { order.push('timer'); show(order); }, 10);",
            512,
            "",
        );
        assert_eq!(shown(&registry), serde_json::json!([2, 1, 0, "timer"]));
    }
}

/// Neither the threads of V8 nor a collection that it starts between checkpoints decide when a
/// registry calls back, and in which order.
#[test]
fn a_page_that_fills_its_heap_sees_its_garbage_go_only_at_checkpoints() {
    let steps = (1..30).map(|step| step.to_string()).collect::<Vec<_>>();
    for _ in 0..3 {
        let output = run_module(
            "const all = [];
const registry = new FinalizationRegistry((value) => all.push('f' + value));
let step = 0;
(function next() {
  registry.register({}, step);
  const junk = [];
  for (let i = 0; i < 20000; i++) junk.push({ i, s: 'x' + i });
  all.push(step);
  show(all.join());
  if (++step < 30) setTimeout(next, 10);
})();",
            384,
            "",
        );
        assert_eq!(shown(&output), format!("0,f0,{}", steps.join(",")));
    }
}

#[test]
fn a_registry_keeps_what_a_page_can_ask_of_it() {
    let output = run_module(
        "const log = [];
const attempt = (name, run) => {
  try { log.push([name, run()]); } catch (error) { log.push([name, error instanceof TypeError, error.message]); }
};
const target = {}, token = {};
const one = new FinalizationRegistry((value) => {
  log.push(['one', value]);
  if (value === 'c') log.push(['left', one.unregister(token)]);
});
const two = new FinalizationRegistry((value) => log.push(['two', value]));
attempt('same', () => one.register(target, target));
attempt('target', () => one.register(1, 2));
attempt('token', () => one.register(target, 2, 3));
attempt('unregister', () => one.unregister(1));
(() => {
  one.register({}, 'a', token);
  two.register({}, 'x');
  one.register({}, 'b');
  one.register({}, 'c');
  one.register({}, 'd', token);
  two.register({}, 'y', token);
  const own = {};
  one.register(own, 'removed', own);
  log.push([one.unregister(own), one.unregister(own)]);
  new FinalizationRegistry((value) => log.push(['dropped', value])).register({}, 'z');
})();
log.push([one.register.name, one.register.length, one.unregister.length]);
setTimeout(() => show(log), 10);",
        512,
        "",
    );
    assert_eq!(
        shown(&output),
        serde_json::json!([
            [
                "same",
                true,
                "FinalizationRegistry.prototype.register: target and holdings must not be same"
            ],
            [
                "target",
                true,
                "FinalizationRegistry.prototype.register: invalid target"
            ],
            ["token", true, "Invalid unregisterToken ('3')"],
            ["unregister", true, "Invalid unregisterToken ('1')"],
            [true, false],
            ["register", 2, 1],
            ["one", "d"],
            ["one", "c"],
            ["left", true],
            ["one", "b"],
            ["two", "y"],
            ["two", "x"],
        ])
    );
}

#[test]
fn registries_of_frames_and_workers_call_back_in_the_same_order() {
    let watch = |realm: &str| {
        format!(
            "const order = [];
const registry = new {realm}FinalizationRegistry((value) => order.push(value));
(() => {{ for (let i = 0; i < 3; i++) registry.register({{}}, i); }})();"
        )
    };
    let frame = format!(
        "const frame = document.createElement('iframe');
document.body.append(frame);
{}
setTimeout(() => show(order), 10);",
        watch("frame.contentWindow.")
    );
    assert_eq!(
        shown(&run_module(&frame, 512, "")),
        serde_json::json!([2, 1, 0])
    );
    // The worker runs after the module of the page. No task of the page follows the checkpoint
    // that then collects, but the report still lists the errors.
    let worker =
        "const registry = new FinalizationRegistry((value) => { throw new Error(value); });
(() => { for (let i = 0; i < 3; i++) registry.register({}, `worker ${i}`); })();";
    let output = run_module("new Worker('worker.js');", 512, worker);
    let errors = output["errors"].as_array().expect("errors");
    let messages: Vec<_> = errors.iter().map(|error| &error["message"]).collect();
    assert_eq!(messages, ["worker 2", "worker 1", "worker 0"], "{output}");
}

#[test]
fn a_callback_of_a_registry_that_throws_is_an_error_of_the_page_and_stops_no_other_one() {
    let output = run_module(
        "const log = [];
addEventListener('error', (event) => log.push(event.message));
const registry = new FinalizationRegistry((value) => {
  log.push(value);
  if (value) throw new Error('from ' + value);
});
(() => { for (let i = 0; i < 3; i++) registry.register({}, i); })();
setTimeout(() => {
  document.getElementById('out').setAttribute('data-log', log.join());
}, 10);",
        512,
        "",
    );
    let node = tree_node_with_id(&output["tree"], "out").expect("out");
    assert_eq!(
        node["attributes"]["data-log"],
        "2,Uncaught Error: from 2,1,Uncaught Error: from 1,0"
    );
    let errors = output["errors"].as_array().expect("errors");
    let messages: Vec<_> = errors.iter().map(|error| &error["message"]).collect();
    assert_eq!(messages, ["from 2", "from 1"]);
}

/// Node's `Request` follows its source signal through a `WeakRef`. That a dropped one loses the
/// abort is a fault of its own (#2760). Until then the moment at least stays fixed.
#[test]
fn the_signal_of_a_request_fixes_the_later_checkpoints() {
    let page = |start: &str| {
        format!(
            "const source = new AbortController();
const order = [];
(() => {{ {start} }})();
setTimeout(() => {{ source.abort(); setTimeout(() => show(order), 10); }}, 10);"
        )
    };
    for start in [
        "fetch(new Request('/none', { signal: source.signal })).catch((e) => order.push(e.name));",
        "new Request('/none', { signal: source.signal }).signal.onabort = () => order.push('abort');",
    ] {
        for _ in 0..2 {
            let output = run_module(&page(start), 512, "");
            assert_eq!(shown(&output), serde_json::json!([]), "{start}");
            assert!(collected_at(&output, "module-evaluated"), "{start}");
        }
    }
    let direct = "fetch('/none', { signal: source.signal }).catch((e) => order.push(e.name));";
    let output = run_module(&page(direct), 512, "");
    assert_eq!(shown(&output), serde_json::json!(["AbortError"]));
    assert!(!collected_at(&output, "output"));
}

#[test]
fn observers_of_garbage_look_like_the_ones_of_the_engine() {
    let output = run_module(
        "const results = [];
for (const [Type, argument, name] of [
  [WeakRef, {}, 'WeakRef'],
  [FinalizationRegistry, () => {}, 'FinalizationRegistry'],
]) {
  class Sub extends Type { extra() { return 7; } }
  class Other {}
  const made = new Type(argument);
  const sub = new Sub(argument);
  const reflected = Reflect.construct(Type, [argument], Other);
  const described = Object.getOwnPropertyDescriptor(globalThis, name);
  const linked = Object.getOwnPropertyDescriptor(Type.prototype, 'constructor');
  const errors = [() => Type(argument), () => new Type(1)].map((run) => {
    try { run(); } catch (error) { return [error instanceof TypeError, error.message]; }
  });
  results.push([
    made instanceof Type, made.constructor === Type, Type.prototype.constructor === Type,
    Type.name === name, Type.length, Object.prototype.toString.call(made) === `[object ${name}]`,
    sub instanceof Sub && sub instanceof Type, sub.extra(), sub.constructor === Sub,
    Object.getPrototypeOf(reflected) === Other.prototype,
    described.writable && described.configurable && !described.enumerable,
    linked.writable && linked.configurable && !linked.enumerable,
    errors,
  ]);
}
const target = {};
results.push(new WeakRef(target).deref() === target);
show(results);",
        512,
        "",
    );
    let expected = |name: &str, invalid: &str| {
        serde_json::json!([
            true,
            true,
            true,
            true,
            1,
            true,
            true,
            7,
            true,
            true,
            true,
            true,
            [
                [true, format!("Constructor {name} requires 'new'")],
                [true, invalid]
            ],
        ])
    };
    assert_eq!(
        shown(&output),
        serde_json::json!([
            expected("WeakRef", "WeakRef: invalid target"),
            expected(
                "FinalizationRegistry",
                "FinalizationRegistry: cleanup must be callable"
            ),
            true
        ])
    );
}

#[test]
fn an_observer_of_garbage_in_a_frame_or_a_worker_counts() {
    let frame = |construct: &str| {
        format!(
            "const frame = document.createElement('iframe');
document.body.append(frame);
const inner = frame.contentWindow;
{construct}
show(inner.WeakRef !== WeakRef);"
        )
    };
    let idle = run_module(&frame(""), 512, "");
    assert_eq!(shown(&idle), true);
    assert!(!collected_at(&idle, "output"));
    for construct in [
        "new inner.WeakRef({});",
        "new inner.FinalizationRegistry(() => {});",
    ] {
        let used = run_module(&frame(construct), 512, "");
        assert_eq!(shown(&used), true);
        assert!(collected_at(&used, "output"), "{construct}");
    }

    let page = "new Worker('worker.js').onmessage = ({ data }) => show(data);";
    let idle = run_module(page, 512, "postMessage(typeof WeakRef);");
    assert_eq!(shown(&idle), "function");
    assert!(!collected_at(&idle, "output"));
    for construct in ["new WeakRef({})", "new FinalizationRegistry(() => {})"] {
        let script = format!("const made = {construct}; postMessage(made.constructor.name);");
        let used = run_module(page, 512, &script);
        assert!(construct.contains(shown(&used).as_str().expect("name")));
        assert!(collected_at(&used, "output"), "{construct}");
    }
}

fn document_job(build: std::path::PathBuf, html: std::path::PathBuf) -> BrowserlessExecutionJob {
    BrowserlessExecutionJob {
        served: false,
        served_address: None,
        artifact_root: build,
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
        wall_backstop: None,
        memory_cap_bytes: 512 * 1024 * 1024,
        output_size_cap_bytes: 64 * 1024 * 1024,
        opened_with: None,
        cancellation: None,
    }
}

/// Why a page with `script` ends, which never ends by itself.
fn end_of(script: &str, timeout: Duration, wall_backstop: Duration) -> String {
    let directory = tempfile::tempdir().expect("fixture");
    let artifact_root = directory.path().to_owned();
    let html = artifact_root.join("index.html");
    fs::write(&html, format!("<!doctype html><script>{script}</script>")).expect("html");
    let job = BrowserlessExecutionJob {
        artifact_root,
        html,
        document_scripts: true,
        state: serde_json::json!({"environment": {}}),
        timeout,
        wall_backstop: Some(wall_backstop),
        ..BrowserlessExecutionJob::default()
    };
    let error = BrowserlessRenderer::new()
        .execute_browserless(&job)
        .expect_err("the page never ends by itself");
    error.to_string()
}

/// The backstop is so far away that also a busy machine gives the page its budget before it.
#[test]
fn an_endless_script_ends_at_its_processor_budget() {
    let reason = end_of(
        "for (;;);",
        Duration::from_millis(500),
        Duration::from_secs(120),
    );
    assert!(reason.contains("timeout-exceeded: cpu time"), "{reason}");
    assert!(reason.contains("the 500 ms work budget"), "{reason}");
}

/// The budget is so large that also a slow machine starts the page with less of it.
#[test]
fn a_script_that_waits_without_end_ends_at_the_wall_clock_backstop() {
    let reason = end_of(
        "Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 600000);",
        Duration::from_secs(60),
        Duration::from_secs(3),
    );
    let expected = "timeout-exceeded: wall-clock backstop 3000 ms";
    assert!(reason.contains(expected), "{reason}");
}
