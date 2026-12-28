//! Observe structured serialization through local scripts in the bounded renderer.
use dui_ports::{BrowserlessExecutionJob, Renderer};
use dui_render_browserless::BrowserlessRenderer;
use serde_json::{Value, json};
use std::fs;

#[track_caller]
fn exchange(page: &str, worker: &str, expected: Value) {
    let root = tempfile::tempdir().expect("application directory");
    let html = root.path().join("index.html");
    fs::write(
        &html,
        r#"<!doctype html><pre id="out"></pre><script src="app.js"></script>"#,
    )
    .expect("built document");
    let setup = r#"
const trace = [];
function record(value) {
  trace.push(value);
  document.querySelector("pre").textContent = JSON.stringify(trace);
}
const w = new Worker("graph.js");
w.onmessage = event => record(event.data);
"#;
    fs::write(root.path().join("app.js"), [setup, page].concat()).expect("page script");
    fs::write(root.path().join("graph.js"), worker).expect("worker script");
    for (width, height) in [(390, 844), (1440, 920)] {
        let output = BrowserlessRenderer::new()
            .execute_browserless(&BrowserlessExecutionJob {
                artifact_root: root.path().to_owned(),
                html: html.clone(),
                base_url: "https://dui.invalid/".into(),
                width,
                height,
                document_scripts: true,
                state: json!({"environment": {}}),
                ..BrowserlessExecutionJob::default()
            })
            .expect("run built page")
            .output;
        assert_eq!(output["completedWithoutFatalError"], true, "{output}");
        assert_eq!(output["errors"], json!([]), "{output}");
        let text = output["html"]
            .as_str()
            .and_then(|html| html.split_once(r#"<pre id="out">"#))
            .and_then(|(_, tail)| tail.split_once("</pre>"))
            .expect("page log")
            .0;
        let actual: Value = serde_json::from_str(text)
            .unwrap_or_else(|error| panic!("invalid log {text:?} at {width}x{height}: {error}"));
        assert_eq!(actual, expected, "{width}x{height}");
        assert_eq!(output["network"]["workers"][0]["sent"], 1);
        assert_eq!(output["network"]["pending"], json!([]));
    }
}

#[test]
fn hidden_weak_slots_reject_before_a_transfer_in_every_direction() {
    let check = r#"
function verify(send) {
  const result = [];
  for (const x of [new WeakRef({}), new FinalizationRegistry(() => {})]) {
    Object.setPrototypeOf(x, null);
    let read = false;
    Object.defineProperty(x, "value", {enumerable: true, get(){ read = true; return 7; }});
    const buffer = new ArrayBuffer(4);
    const map = new Map();
    map.set(map, new Error("outer", { cause: x }));
    try { send(map, [buffer]); } catch(e) {
      result.push([e.name, e instanceof DOMException, buffer.byteLength, read]);
    }
  }
  return result;
}
"#;
    let failed = json!([
        ["DataCloneError", true, 4, false],
        ["DataCloneError", true, 4, false]
    ]);
    exchange(
        &format!(
            r#"{check}
record(verify((item, list) => w.postMessage(item, list)));
w.postMessage(Object.assign(Object.create(null), {{value: 7}}));"#
        ),
        &format!(
            r#"{check}
onmessage = e => {{
  postMessage([e.data.value,
    verify((item, list) => postMessage(item, list)),
    verify((item, list) => structuredClone(item, {{transfer: list}}))]);
}};"#
        ),
        json!([failed, [7, failed, failed]]),
    );
}

#[test]
fn the_first_view_snapshots_its_entire_backing_store_before_later_getters() {
    exchange(
        r#"
const source = new Uint8Array([1, 2, 3]);
const view = new DataView(source.buffer, 1, 2);
const time = new Date(123);
let reads = 0;
w.postMessage({
  view, time,
  get tail() { ++reads; source[0] = 9; source[1] = 8; time.setTime(456); return "end"; },
  source, buffer: source.buffer, again: view, againTime: time,
});
record([reads, source[0], +time]);"#,
        r#"
onmessage = ({data: d}) => {
  const buf = new Uint8Array([4]);
  const copy = structuredClone({buf, get tail() { buf[0] = 7; return "local"; }});
  postMessage([d.source[0], d.view.getUint8(0), d.tail, +d.time, d.time === d.againTime,
    d.source.buffer === d.buffer, d.view.buffer === d.buffer, d.view === d.again,
    d.view.byteOffset, d.view.byteLength, copy.buf[0], copy.tail, buf[0]]);
};"#,
        json!([
            [1, 9, 456],
            [
                1, 2, "end", 123, true, true, true, true, 1, 2, 4, "local", 7
            ]
        ]),
    );
}

#[test]
fn error_causes_share_the_same_graph_in_both_directions_and_in_worker_clones() {
    exchange(
        r#"
let reads = 0;
const obj = {get x() { return ++reads; }};
const err = new TypeError("problem", {cause: obj});
obj.back = err;
const blob = new Blob(["abc"]);
const other = new RangeError("range", {cause: blob});
const cycle = new Error();
cycle.cause = cycle;
w.onmessage = ({data: d}) => record([d.proof, d.obj.x, d.obj === d.err.cause,
  d.obj.back === d.err, d.err instanceof TypeError, d.err.message, d.other instanceof RangeError,
  d.other.cause === d.blob, d.blob instanceof Blob, d.blob.size, d.cycle.cause === d.cycle,
  d.map.get(d.err).has(d.obj), Object.keys(d.err)]);
w.postMessage({obj, err, other, blob, cycle, map: new Map([[err, new Set([obj])]])});
record(reads);"#,
        r#"
onmessage = ({data}) => {
  const copy = structuredClone(data);
  const {obj, err, other, blob, cycle, map} = copy;
  const proof = [obj.x, err.cause.x, obj === err.cause, err instanceof TypeError,
    obj.back === err, cycle.cause === cycle, other.cause === blob, blob instanceof Blob,
    map.get(err).has(obj), err !== data.err, obj !== data.obj];
  postMessage({err, other, cycle, map, obj, blob, proof});
};"#,
        json!([
            1,
            [
                [1, 1, true, true, true, true, true, true, true, true, true],
                1,
                true,
                true,
                true,
                "problem",
                true,
                true,
                true,
                3,
                true,
                true,
                []
            ]
        ]),
    );
}

#[test]
fn genuine_errors_use_own_data_fields_without_reentering_accessors() {
    exchange(
        r#"
const events = [];
const shared = {get read() { events.push("cause"); return 12; }};
const err = new Error("old", {cause: shared});
Object.defineProperties(err, {
  name: {get() { events.push("name"); return "SyntaxError"; }},
  message: {value: {toString() { events.push("message"); return "new"; }}},
  extra: {enumerable: true, get() { throw "unexpected extra"; }},
});
const ignored = new RangeError();
for (const key of ["cause", "message", "stack"]) {
  Object.defineProperty(ignored, key, {get() { throw key; }});
}
const fake = Object.create(TypeError.prototype);
fake.cause = shared;
const explicit = new Error(undefined, {cause: undefined});
const plain = new URIError("plain");
w.postMessage({err, shared, ignored, fake, explicit, plain,
  get end() { events.push("end"); return true; }});
record(events);"#,
        r#"
onmessage = ({data: {err, shared, ignored, fake, explicit, plain}}) => {
  const desc = Object.getOwnPropertyDescriptor(err, "cause");
  postMessage([err instanceof SyntaxError, Error.isError(err), err.message,
    err.cause === shared, err.cause.read, desc.enumerable, desc.configurable, desc.writable,
    ignored instanceof RangeError, Object.hasOwn(ignored, "cause"), Object.hasOwn(ignored, "message"),
    fake instanceof Error, fake.cause === shared, Object.hasOwn(explicit, "cause"),
    explicit.cause === undefined, plain instanceof URIError, plain.stack.includes("plain")]);
};"#,
        json!([
            ["name", "message", "cause", "end"],
            [
                true, true, "new", true, 12, false, true, true, true, false, false, false, true,
                true, true, true, true
            ]
        ]),
    );
}

#[test]
fn transfer_moves_the_final_bytes_once_and_preserves_each_view() {
    exchange(
        r#"
const buffer = new ArrayBuffer(8, {maxByteLength: 16});
const unused = new ArrayBuffer(1);
const fixed = new Uint8Array(buffer, 2, 6);
const tracking = new Uint8Array(buffer, 2);
const view = new DataView(buffer, 2, 4);
const half = new Float16Array(buffer, 4, 1);
fixed[0] = 1;
half[0] = 1.5;
for (const key of ["buffer", "byteOffset", "length", "constructor"]) {
  Object.defineProperty(tracking, key, {get() { throw key; }});
}
w.onmessage = ({data: d}) => record([d.proof, d.tracking.buffer === d.buffer,
  d.view.buffer === d.buffer, d.fixed[0], d.tracking[0], d.half instanceof Float16Array,
  d.half[0], d.err.cause === d.view, d.map.get(d.view) === d.tracking]);
w.postMessage({tracking, view, err: new Error("view", {cause: view}),
  get tail() { fixed[0] = 9; return buffer.byteLength; },
  fixed, buffer, half, map: new Map([[view, tracking]])},
  {transfer: [unused, buffer]});
record([buffer.byteLength, unused.byteLength, fixed.byteLength]);"#,
        r#"
onmessage = ({data: d}) => {
  const c = structuredClone(d, {transfer: [d.buffer]});
  c.buffer.resize(12);
  c.proof = [d.buffer.byteLength, c.view.buffer === c.buffer, c.tracking.buffer === c.buffer,
    c.fixed.length, c.tracking.length, c.view.byteOffset, c.view.byteLength, c.view.getUint8(0),
    c.half instanceof Float16Array, c.err.cause === c.view, c.tail];
  postMessage(c, [c.buffer]);
};"#,
        json!([
            [0, 0, 0],
            [
                [0, true, true, 6, 10, 2, 4, 9, true, true, 8],
                true,
                true,
                9,
                9,
                true,
                1.5,
                true,
                true
            ]
        ]),
    );
}

#[test]
fn failed_graphs_do_not_detach_other_buffers_or_swallow_user_exceptions() {
    exchange(
        r#"
const a = new ArrayBuffer(4), b = new ArrayBuffer(6);
const detached = new ArrayBuffer(1);
const deadView = new Uint8Array(detached);
detached.transfer();
const moving = new ArrayBuffer(8, {maxByteLength: 12});
const fixed = new DataView(moving, 3, 3);
const copied = new ArrayBuffer(2, {maxByteLength: 6});
const stop = {};
const invalid = {get value() { record("visit"); return new Error("bad", {cause: document}); },
  get later() { throw "late"; }};
const list = { *[Symbol.iterator]() { yield a; yield a; record("list end"); } };
const throws = {get name() { throw stop; }};
const error = new Error();
Object.defineProperty(error, "name", Object.getOwnPropertyDescriptor(throws, "name"));
for (const run of [
  () => w.postMessage(invalid, list),
  () => w.postMessage(invalid, [a, b]),
  () => w.postMessage({get x() { record("before detached"); return 1; }}, [a, detached]),
  () => w.postMessage({deadView, get late() { throw stop; }}, [a, detached]),
  () => w.postMessage({fixed, get shrink() { moving.resize(2); return true; }}, [a, moving]),
  () => w.postMessage({copied, get grow() { copied.resize(6); return new Uint8Array(copied, 4); }}, [a, b]),
  () => w.postMessage({get x() { throw stop; }}, [a, b]),
  () => w.postMessage(error, [a, b]),
  () => w.postMessage({a}, {get transfer() { throw stop; }}),
  () => w.postMessage({get x() { b.transfer(); return 1; }}, [a, b]),
]) {
  try { run(); record("unexpected success"); }
  catch (e) { record([e === stop ? "original" : e.name, a.byteLength, b.byteLength]); }
}
record(moving.byteLength);
w.postMessage(a, [a]);"#,
        "onmessage = ({data}) => postMessage(data.byteLength);",
        json!([
            "list end",
            ["DataCloneError", 4, 6],
            "visit",
            ["DataCloneError", 4, 6],
            "before detached",
            ["DataCloneError", 4, 6],
            ["DataCloneError", 4, 6],
            ["DataCloneError", 4, 6],
            ["DataCloneError", 4, 6],
            ["original", 4, 6],
            ["original", 4, 6],
            ["original", 4, 6],
            ["DataCloneError", 4, 0],
            2,
            4
        ]),
    );
}

#[test]
fn unsupported_handles_are_not_silently_converted_to_empty_records() {
    exchange(
        "",
        r#"
const results = [];
const bad = new WebAssembly.Memory({initial:1, maximum:1, shared:true}).buffer;
class Encoder extends TextEncoder {}
for (const value of [location, new Encoder(), new TextDecoder(), new WeakRef({}),
  new Intl.Collator(), new URL(location.href), new URLSearchParams(), new Uint8Array(bad),
  new DataView(bad), new Proxy({}, {ownKeys() { throw "trap"; }})]) {
  Object.defineProperty(value, "extra", {enumerable: true, get() { throw "unexpected read"; }});
  try { structuredClone(new Error("bad", {cause: value})); results.push("cloned"); }
  catch (e) { results.push(e instanceof DOMException && e.name === "DataCloneError"); }
}
const lookalike = Object.create(WorkerLocation.prototype);
const fake = Object.create(TextEncoder.prototype);
postMessage([results, structuredClone(lookalike).constructor === Object,
  structuredClone(fake).constructor === Object]);"#,
        json!([[vec![true; 10], true, true]]),
    );
}

#[test]
fn both_senders_use_their_original_intrinsics_even_during_overload_conversion() {
    let exercise = r#"
function sendWithReplacements(send, clone, previous) {
  const T = TypeError, D = DOMException, O = Object, M = Map, B = Blob;
  const checks = [];
  const bad = new Error();
  bad.message = Symbol();
  const token = new B(["x"]);
  const data = {checks, token, err: new T("typed", {cause: token}), map: new M([[token, 1]])};
  const buffer = new ArrayBuffer(4);
  const revoked = Proxy.revocable({}, {});
  revoked.revoke();
  const keys = ["TypeError", "DOMException", "String", "Reflect", "Map", "Set",
    "ArrayBuffer", "Error", "Blob", "File"];
  const original = keys.map(key => [key, O.getOwnPropertyDescriptor(globalThis, key)]);
  for (const key of keys) {
    O.defineProperty(globalThis, key, {configurable: true, get() { throw key; }});
  }
  try {
    for (const fail of [
      () => send(0, 42),
      () => send(0, revoked.proxy),
      () => send(bad),
      () => send(() => {}),
      () => send(0, [buffer, buffer]),
      () => send(new WeakRef({})),
    ]) {
      try { fail(); checks.push("sent"); }
      catch (e) { checks.push(e instanceof T ? "type" : e instanceof D ? e.name : "wrong"); }
    }
    if (clone) {
      const copy = clone(data);
      checks.push(copy.err instanceof T, copy.err.cause === copy.token, copy.token instanceof B,
        copy.map instanceof M, copy.map.get(copy.token));
    }
    send({previous, data});
  } finally {
    for (const [key, descriptor] of original) O.defineProperty(globalThis, key, descriptor);
  }
}
"#;
    let page = r#"
w.onmessage = ({data: {previous, data}}) => record([previous.checks, data.checks,
  previous.err instanceof TypeError, data.err instanceof TypeError, data.err.cause === data.token,
  data.map.get(data.token)]);
sendWithReplacements(w.postMessage.bind(w));"#;
    let worker = r#"
onmessage = ({data}) => sendWithReplacements(postMessage, structuredClone, data.data);"#;
    exchange(
        &[exercise, page].concat(),
        &[exercise, worker].concat(),
        json!([[
            [
                "type",
                "type",
                "type",
                "DataCloneError",
                "DataCloneError",
                "DataCloneError"
            ],
            [
                "type",
                "type",
                "type",
                "DataCloneError",
                "DataCloneError",
                "DataCloneError",
                true,
                true,
                true,
                true,
                1
            ],
            true,
            true,
            true,
            1
        ]]),
    );
}

#[test]
fn earlier_getters_can_change_later_properties_but_not_a_collection_snapshot() {
    exchange(
        r#"
const log = [];
const obj = {get x() { log.push("x"); set.clear(); return 3; }};
const set = new Set([obj, "last"]);
const key = {get k() { log.push("key"); map.clear(); return "first"; }};
const map = new Map([[key, new Error("cause", {cause: set})], ["other", obj]]);
const sparse = Array(4);
sparse[1] = obj;
const message = {
  map,
  get first() { log.push("first"); delete this.later; this.added = 7; return 4; },
  get later() { throw "deleted"; },
  get after() { log.push("after"); return obj; },
  sparse, key, set,
  ["__proto__"]: obj,
};
w.postMessage(message);
record(log);"#,
        r#"
onmessage = ({data: d}) => {
  const set = d.map.get(d.key).cause;
  postMessage([d.key.k, set === d.set, set.size, set.has(d.after), set.has("last"),
    d.map.get("other") === d.after, Object.hasOwn(d, "later"), Object.hasOwn(d, "added"),
    d.sparse.length, Object.keys(d.sparse), d.sparse[1] === d.after,
    Object.getPrototypeOf(d) === Object.prototype, d.__proto__ === d.after]);
};"#,
        json!([
            ["key", "x", "first", "after"],
            [
                "first",
                true,
                2,
                true,
                true,
                true,
                false,
                false,
                4,
                ["1"],
                true,
                true,
                true
            ]
        ]),
    );
}
