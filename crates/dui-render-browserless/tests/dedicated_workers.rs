//! Observe application workers through the built page, using the normal bounded Renderer job.
use dui_ports::{BrowserlessExecutionJob, Renderer};
use dui_render_browserless::BrowserlessRenderer;
use serde_json::{Value, json};
use std::fs;

#[path = "dedicated_workers/event_tasks.rs"]
mod event_tasks;
#[path = "dedicated_workers/ownership.rs"]
mod ownership;

#[track_caller]
fn assert_page(app: &str, scripts: &[(&str, &str)], expected: Value) -> Value {
    assert_page_at("https://dui.invalid/", app, scripts, expected)
}

#[track_caller]
fn assert_page_at(base: &str, app: &str, scripts: &[(&str, &str)], expected: Value) -> Value {
    let root = tempfile::tempdir().expect("built application");
    let html = root.path().join("index.html");
    fs::write(
        &html,
        r#"<!doctype html><pre></pre><script src="app.js"></script>"#,
    )
    .expect("document");
    let collector = r#"
const events = [];
function record(value) {
  events.push(value);
  document.querySelector('pre').textContent = JSON.stringify(events);
}
"#;
    fs::write(root.path().join("app.js"), [collector, app].concat()).expect("page script");
    let workers = root.path().join("workers");
    fs::create_dir(&workers).expect("worker directory");
    for (name, source) in scripts {
        fs::write(workers.join(name), source).expect("local worker script");
    }

    let output = BrowserlessRenderer::new()
        .execute_browserless(&BrowserlessExecutionJob {
            artifact_root: root.path().to_owned(),
            html,
            base_url: base.into(),
            document_scripts: true,
            state: json!({"environment": {}}),
            ..BrowserlessExecutionJob::default()
        })
        .expect("execute built page")
        .output;
    assert_eq!(output["completedWithoutFatalError"], true, "{output}");
    let text = output["html"]
        .as_str()
        .and_then(|html| html.split_once("<pre>"))
        .and_then(|(_, rest)| rest.split_once("</pre>"))
        .expect("page event log")
        .0;
    let observed: Value = serde_json::from_str(text)
        .unwrap_or_else(|error| panic!("invalid page event log {text:?}: {error}\n{output}"));
    assert_eq!(observed, expected, "page errors: {}", output["errors"]);
    output
}

#[test]
fn dom_data_is_recreated_in_the_receiving_realm_without_rescanning_getters() {
    let output = assert_page(
        r#"
const w=new Worker("workers/a.js");
const part = new Blob(["abc"], {type:"TEXT/PLAIN"});
const file = new File([part],"f",{type:"text/plain",lastModified:123});
const ex = new DOMException("oops","InvalidStateError");
let calls=0;
const msg = {get part(){++calls;return part},file,ex,items:new Map([[file,new Set([part])]])};
msg.self=msg;
w.onmessage=({data})=>record([data.proof,calls,data.self===data,data.file instanceof File,data.file.name,data.file.size,data.file.lastModified,
  data.items.get(data.file).has(data.part),data.ex instanceof DOMException,data.ex.message,data.ex.name]);
w.postMessage(msg);"#,
        &[(
            "a.js",
            r#"
onmessage=async ({data})=>{
 const copy=structuredClone(data);
 copy.proof=[copy.self===copy,copy.file!==data.file,copy.part instanceof Blob,copy.file instanceof File,copy.file.type,copy.ex instanceof DOMException,
 copy.ex.name,copy.ex.code,copy.items.get(copy.file).has(copy.part),await copy.file.text()];
 postMessage(copy);
};"#,
        )],
        json!([[
            [
                true,
                true,
                true,
                true,
                "text/plain",
                true,
                "InvalidStateError",
                11,
                true,
                "abc"
            ],
            1,
            true,
            true,
            "f",
            3,
            123,
            true,
            true,
            "oops",
            "InvalidStateError"
        ]]),
    );
    assert_eq!(output["errors"], json!([]));
    assert_eq!(output["network"]["workers"][0]["sent"], 1);
}

#[test]
fn reject_invalid_transfers_before_serialization_and_preserve_attached_buffers() {
    let output = assert_page(
        r#"
const w=new Worker("workers/a.js");
const b = new ArrayBuffer(5);
const fail = {get v(){record("getter");return document.body}};
const signal = new AbortController().signal;
for(const item of [document.body, new URL(location.href),new URLSearchParams("a=b"),signal,fail]){
  try {w.postMessage({item},[b])}
  catch(e){record([e instanceof DOMException, e.name,b.byteLength])}
}
for (const list of [[b,b],{transfer:[undefined]}, {transfer:null}, { [Symbol.iterator]: 1 }, 42]){
  try {w.postMessage(fail,list)}
  catch(e){record([e instanceof TypeError,e.name,b.byteLength])}
}
const stop={};
try { w.postMessage(fail, { get [Symbol.iterator](){record("iter");return undefined}, get transfer(){record("list");throw stop} }); }
catch(e){record(e===stop)}
w.onmessage=e=>record(e.data);
w.postMessage(b,new Set([b]));record(b.byteLength);"#,
        &[(
            "a.js",
            r#"
onmessage=e=>postMessage([e.data.byteLength,e.data instanceof ArrayBuffer])"#,
        )],
        json!([
            [true, "DataCloneError", 5],
            [true, "DataCloneError", 5],
            [true, "DataCloneError", 5],
            [true, "DataCloneError", 5],
            "getter",
            [true, "DataCloneError", 5],
            [false, "DataCloneError", 5],
            [true, "TypeError", 5],
            [true, "TypeError", 5],
            [true, "TypeError", 5],
            [true, "TypeError", 5],
            "iter",
            "list",
            true,
            0,
            [5, true]
        ]),
    );
    assert_eq!(output["errors"], json!([]));
    assert_eq!(output["network"]["workers"][0]["sent"], 1);
}

#[test]
fn dynamic_import_rejects_a_missing_artifact_in_the_worker_realm() {
    let output = assert_page(
        r#"
const w=new Worker("workers/a.js",{type:"module"});w.onmessage=e=>record(e.data)"#,
        &[(
            "a.js",
            r#"
for(const spec of ["./not-here.js","missing"])try{await import(spec)}catch(error){postMessage([error.name,error.constructor===TypeError])}"#,
        )],
        json!([["TypeError", true], ["TypeError", true]]),
    );
    assert_eq!(output["errors"], json!([]));
    assert_eq!(output["network"]["workers"][0]["sent"], 2);
}

#[test]
fn option_getters_run_once_before_the_script_url_is_parsed() {
    let output = assert_page(
        r#"
const options = {
  get type() { record("type"); return "classic"; },
  get name() { record("name"); return {toString() { record("string"); return "topic"; }}; },
  get credentials() { record("credentials"); return "omit"; }
};
const job = new Worker({toString() {record("url"); return "workers/a.js";}}, options);
job.onmessage = event => record(event.data);
for (const input of [0, "", true, {credentials:"skip", get name(){record("extra");}},
     {type: "Classic"}, {type: Symbol()}, Object.create({credentials:null})]) {
  try { new Worker("bad", input); }
  catch (e) { record(e.constructor === TypeError); }
}
try { new Worker("https://[", {get name() { record("late"); }}); }
catch (e) { record([e instanceof DOMException, e.name]); }"#,
        &[(
            "a.js",
            r#"postMessage([name, self === globalThis, Object.prototype.toString.call(location), String(location)])"#,
        )],
        json!([
            "url",
            "credentials",
            "name",
            "string",
            "type",
            true,
            true,
            true,
            true,
            true,
            true,
            true,
            "late",
            [true, "SyntaxError"],
            [
                "topic",
                true,
                "[object WorkerLocation]",
                "https://dui.invalid/workers/a.js"
            ]
        ]),
    );
    assert_eq!(
        output["network"]["workers"]
            .as_array()
            .expect("worker")
            .len(),
        1
    );
}

#[test]
fn transfer_detaches_once_and_reconstructs_graphs_in_each_receiving_realm() {
    assert_page(
        r#"
const job = new Worker("workers/transfer.js");
job.onmessage = ({data}) => {
  const {a,b,c,d,z,r,num,t} = data;
  record([a instanceof Map, b instanceof Date, c === d, c.buffer === z, z instanceof ArrayBuffer,
    c instanceof Uint16Array, r instanceof RegExp, a.get(a) === a, num === 12n, t, c[1]]);
};
const a = new Map();
a.set(a,a);
const c = new Uint16Array([4,5]);
job.postMessage({a,b:new Date(),c,d:c,z:c.buffer,r:/g/i,num:12n},{transfer:[c.buffer]});
record(c.byteLength);
for (const value of [() => {},Symbol()]) {
  try { job.postMessage(value); } catch(e) { record([e.name, e instanceof DOMException]); }
}"#,
        &[(
            "transfer.js",
            r#"
onmessage = ({data}) => {
  const {a,b,c,d,z,r,num} = data;
  data.t = [a instanceof Map,b instanceof Date,c === d,c.buffer === z,z instanceof ArrayBuffer,
    c instanceof Uint16Array,r instanceof RegExp,a.get(a) === a,num === 12n];
  postMessage(data,[z]);
}"#,
        )],
        json!([
            0,
            ["DataCloneError", true],
            ["DataCloneError", true],
            [
                true,
                true,
                true,
                true,
                true,
                true,
                true,
                true,
                true,
                [true, true, true, true, true, true, true, true, true],
                5
            ]
        ]),
    );
}

#[test]
fn a_worker_cannot_clear_another_globals_timers() {
    assert_page(
        r#"
const id = setTimeout(() => record("page"), 20);
const job = new Worker("workers/timer.js");
job.onmessage = ({data}) => record(data);
job.postMessage(id);"#,
        &[(
            "timer.js",
            r#"
onmessage = ({data}) => {
  clearTimeout(data);
  postMessage("cleared");
  const id = setTimeout(() => postMessage("unexpected"), 23);
  clearInterval(id);
};"#,
        )],
        json!(["cleared", "page"]),
    );
}

#[test]
fn module_cycles_and_concurrent_dynamic_imports_share_one_evaluation() {
    assert_page(
        r#"
const job = new Worker("workers/a.js", {type:"module"});
job.onmessage = ({data}) => record(data);
job.postMessage("input");"#,
        &[
            (
                "a.js",
                r#"
import {q} from "./b.js";
export function add(n) {return n + 10;}
onmessage = async ({data}) => {
  const [p,s] = await Promise.all([import("./c.js"), import("./c.js")]);
  postMessage([data,q(5),p===s,p.n,import.meta.url]);
};"#,
            ),
            (
                "b.js",
                r#"import {add} from "./a.js"; export function q(n) {return add(n+1);}"#,
            ),
            (
                "c.js",
                r#"export const n = self.count = (self.count ?? 0) + 1;"#,
            ),
        ],
        json!([["input", 16, true, 1, "https://dui.invalid/workers/a.js"]]),
    );
}

#[test]
fn errors_handled_inside_the_worker_do_not_reach_the_parent() {
    assert_page(
        r#"
const job = new Worker("workers/fail.js");
job.onerror = () => record("unexpected");
job.onmessage = ({data}) => record(data);
job.postMessage("throw");
job.postMessage("continue");"#,
        &[(
            "fail.js",
            r#"
onerror = (message, source, line, column, error) => {
  postMessage([typeof message, typeof source, typeof line, typeof column, error instanceof Error]);
  return true;
};
onmessage = ({data}) => {
  if (data === "throw") throw Error("handled");
  postMessage(data);
};"#,
        )],
        json!([["string", "string", "number", "number", true], "continue"]),
    );
}

#[test]
fn unsupplied_stalled_and_silent_jobs_have_no_response_evidence() {
    let output = assert_page(
        r#"
for (const [url, type] of [["https://other.invalid/a.js","classic"], ["workers/slow.js","module"],
    ["workers/silent.js","classic"]]) {
  const job = new Worker(url, {type});
  job.onmessage = () => record("unexpected");
  job.postMessage("ping");
}
record("page");"#,
        &[
            (
                "slow.js",
                "await new Promise(() => {}); postMessage('late');",
            ),
            ("silent.js", "void 0;"),
        ],
        json!(["page"]),
    );
    let network = &output["network"];
    let workers = network["workers"].as_array().expect("workers");
    assert_eq!(workers.len(), 3);
    assert_eq!(workers[0]["status"], "unsupplied");
    assert_eq!(workers[1]["status"], "evaluating");
    assert_eq!(workers[2]["status"], "ready");
    assert!(workers.iter().all(|job| job["sent"] == 0));
    assert_eq!(network["pending"].as_array().expect("pending").len(), 2);
    assert_eq!(network["failed"], json!([]));
    assert_eq!(output["missingBrowserApis"], json!(["Worker"]));
    assert!(
        network["answered"]
            .as_array()
            .expect("local resources")
            .iter()
            .all(|fact| fact["url"]
                .as_str()
                .is_some_and(|url| url.starts_with("https://dui.invalid/")))
    );
}

#[test]
fn close_keeps_synchronous_and_microtask_posts_but_cancels_following_tasks() {
    let output = assert_page(
        r#"
const job = new Worker("workers/finish.js");
job.onmessage = ({data}) => record(data);
job.postMessage("first");
job.postMessage("discard");"#,
        &[(
            "finish.js",
            r#"
onmessage = ({data}) => {
  postMessage(data);
  setTimeout(() => postMessage("late"), 10);
  close();
  postMessage("after");
  Promise.resolve().then(() => postMessage("microtask"));
};"#,
        )],
        json!(["first", "after", "microtask"]),
    );
    let worker = &output["network"]["workers"][0];
    assert_eq!(worker["status"], "closed");
    assert_eq!(worker["received"], 1);
    assert_eq!(worker["sent"], 3);
    assert_eq!(output["network"]["pending"], json!([]));
}

#[test]
fn removing_a_frame_terminates_its_jobs_before_script_fetch() {
    let output = assert_page(
        r#"
const frame = document.createElement("iframe");
document.body.append(frame);
const job = new frame.contentWindow.Worker("workers/late.js");
job.onmessage = () => record("late");
job.postMessage("go");
frame.remove();
setTimeout(() => record("done"), 10);"#,
        &[("late.js", "postMessage('should not load')")],
        json!(["done"]),
    );
    assert_eq!(output["network"]["workers"][0]["status"], "terminated");
    assert_eq!(output["network"]["pending"], json!([]));
    assert_eq!(
        output["network"]["answered"]
            .as_array()
            .expect("script")
            .len(),
        1
    );
}

#[test]
fn import_scripts_converts_and_parses_all_urls_before_running_the_first() {
    let output = assert_page(
        r#"
const job = new Worker("workers/imports.js");
job.onmessage = ({data}) => record(data);"#,
        &[
            (
                "imports.js",
                r#"
for(const value of ["https://[", "./missing.js", Symbol(), {toString(){throw "unit"}}]) {
  try {importScripts("before.js", value)}
  catch(e) {postMessage([e.name, e instanceof DOMException, e instanceof TypeError, e === "unit", self.before]);}
}"#,
            ),
            ("before.js", "self.before = (self.before ?? 0) + 1;"),
        ],
        json!([
            ["SyntaxError", true, false, false, null],
            ["NetworkError", true, false, false, 1],
            ["TypeError", false, true, false, 1],
            [null, false, false, true, 1],
        ]),
    );
    let resources = &output["network"];
    assert_eq!(resources["failed"][0]["reason"], "worker-script-missing");
    let asset = &resources["answered"][2];
    assert_eq!(asset["type"], "worker-import");
    assert!(
        output["artifactReads"]
            .as_array()
            .expect("worker inputs")
            .iter()
            .any(
                |read| read["relative"] == "workers/before.js" && read["sha256"] == asset["sha256"]
            )
    );
    assert_eq!(
        resources["answered"]
            .as_array()
            .expect("initial scripts and one import")
            .len(),
        3
    );
}

#[test]
fn one_frames_worker_cannot_deliver_to_another_or_accept_an_impostor() {
    let output = assert_page(
        r#"
const frame = document.createElement("iframe");
document.body.append(frame);
const page = frame.contentWindow;
const job = new page.Worker("workers/owner.js");
const proto = page.Worker.prototype;
const descriptor = Object.getOwnPropertyDescriptor(proto, "onmessage");
record([page.Worker.length, proto.postMessage.length, !!descriptor?.set,
  Object.hasOwn(job,"onmessage"), job instanceof page.EventTarget, job instanceof Worker]);
for (const method of [proto.postMessage, proto.terminate, descriptor.get, descriptor.set]) {
  try {method.call(new Proxy(job,{}),1);}
  catch (error) {record(error.constructor === page.TypeError);}
}
job.onmessage = () => record("replaced");
job.onmessage = function (event) {
  record([this === job, event instanceof page.MessageEvent, event instanceof MessageEvent, event.data]);
};
job.postMessage("real");"#,
        &[(
            "owner.js",
            "onmessage = ({data}) => postMessage(structuredClone([data, location instanceof WorkerLocation]));",
        )],
        json!([
            [1, 1, true, false, true, false],
            true,
            true,
            true,
            true,
            [true, true, false, ["real", true]]
        ]),
    );
    assert_eq!(output["network"]["workers"][0]["sent"], 1);
}

#[test]
fn worker_timer_errors_and_time_are_bound_to_the_worker_job() {
    let output = assert_page(
        r#"
const job = new Worker("workers/clock.js");
job.onerror = event => {event.preventDefault(); record(event.type)};
job.onmessage = event => record(event.data);
job.postMessage("start");"#,
        &[(
            "clock.js",
            r#"
onmessage = () => {
  const first = performance.now();
  const date = Date.now();
  setTimeout(() => postMessage([performance.now() - first,Date.now()===date]), 23);
  setTimeout("throw Error('timer')",5);
};"#,
        )],
        json!(["error", [23, true]]),
    );
    assert_eq!(output["errors"], json!([]));
    assert_eq!(output["network"]["workers"][0]["errors"], 1);
}

#[test]
fn a_job_limit_never_manufactures_a_worker_result() {
    let output = assert_page(
        r#"
for(let i=0;i<33;i++) {
  const job = new Worker("workers/reply.js");
  if(i !== 32) job.terminate();
  job.onmessage = () => record("unexpected");
}
record("end");"#,
        &[("reply.js", "postMessage('reply');")],
        json!(["end"]),
    );
    let network = &output["network"];
    let workers = network["workers"].as_array().expect("workers");
    assert_eq!(workers.len(), 33);
    assert_eq!(workers[32]["status"], "unsupplied");
    assert!(workers.iter().all(|worker| worker["sent"] == 0));
    assert_eq!(network["pending"].as_array().expect("denied job").len(), 1);
    assert_eq!(network["pending"][0]["workerId"], 33);
    assert_eq!(output["missingBrowserApis"], json!(["Worker"]));
}

#[test]
fn page_collector_records_script_microtask_and_timer_without_a_worker() {
    assert_page(
        r#"
record('script');
setTimeout(() => record(['timer', 0]), 0);
queueMicrotask(() => record('microtask'));"#,
        &[],
        json!(["script", "microtask", ["timer", 0]]),
    );
}

#[test]
fn classic_worker_imports_relative_to_its_own_script_in_an_isolated_global() {
    assert_page(
        r#"
self.marker = 'page';
const worker = new Worker('workers/classic.js');
worker.onmessage = ({data}) => record([data, self.marker]);
worker.postMessage(21);
record('sent');"#,
        &[
            (
                "classic.js",
                r#"
importScripts('./double.js');
const initial = typeof self.marker;
self.marker = 'worker';
self.onmessage = ({data}) => {
  postMessage([double(data), self === globalThis, typeof document, typeof window, initial]);
};"#,
            ),
            ("double.js", "function double(value) { return value * 2; }"),
        ],
        json!([
            "sent",
            [[42, true, "undefined", "undefined", "undefined"], "page"]
        ]),
    );
}

#[test]
fn module_worker_clones_at_each_send_and_preserves_shared_references() {
    assert_page(
        r#"
const worker = new Worker('workers/module.js', {type: 'module'});
const original = ['initial'];
worker.addEventListener('message', ({data}) => {
  record([data.a === data.b, data.b, original]);
});
worker.postMessage({a: original, b: original});
original.push('page');
record('sent');"#,
        &[
            (
                "module.js",
                r#"
import { append } from './append.js';
self.addEventListener('message', ({data}) => {
  append(data.a);
  postMessage(data);
  data.a.push('late');
});"#,
            ),
            (
                "append.js",
                "export function append(a) { a.push('worker'); }",
            ),
        ],
        json!(["sent", [true, ["initial", "worker"], ["initial", "page"]]]),
    );
}

#[test]
fn messages_are_fifo_with_microtasks_between_deliveries_on_both_sides() {
    assert_page(
        r#"
const worker = new Worker('workers/order.js');
worker.onmessage = ({data}) => {
  record(data);
  if (data === 1) queueMicrotask(() => record('between replies'));
};
worker.postMessage(1);
worker.postMessage(false);
queueMicrotask(() => record('page microtask'));"#,
        &[(
            "order.js",
            r#"
self.onmessage = ({data}) => {
  postMessage(data);
  Promise.resolve().then(() => postMessage('after ' + data));
};"#,
        )],
        json!([
            "page microtask",
            1,
            "between replies",
            "after 1",
            false,
            "after false"
        ]),
    );
}

#[test]
fn worker_query_entries_keep_order_and_invalid_rows_throw_the_worker_intrinsic() {
    assert_page(
        r#"
const worker = new Worker('workers/query.js');
worker.onmessage = ({data}) => record(data);
worker.postMessage([['tag', 'first'], ['other', 'middle'], ['tag', 'last']]);
record('sent');"#,
        &[(
            "query.js",
            r#"
self.onmessage = ({data}) => {
  const NativeTypeError = TypeError;
  self.TypeError = function Replacement() {};
  let intrinsic = false;
  try { new URLSearchParams([['missing value']]); }
  catch (error) { intrinsic = Object.getPrototypeOf(error) === NativeTypeError.prototype; }
  finally { self.TypeError = NativeTypeError; }
  const params = new URLSearchParams(data);
  postMessage([intrinsic, [...params], params.getAll('tag')]);
};"#,
        )],
        json!([
            "sent",
            [
                true,
                [["tag", "first"], ["other", "middle"], ["tag", "last"]],
                ["first", "last"]
            ]
        ]),
    );
}

#[test]
fn terminate_discards_queued_work_and_leaves_another_worker_running() {
    assert_page(
        r#"
const first = new Worker('workers/echo.js');
const second = new Worker('workers/echo.js');
first.onerror = second.onerror = event => record(event.type);
second.onmessage = ({data}) => record(['second', data]);
first.onmessage = ({data}) => {
  record(['first', data]);
  if (data === 'ready') {
    first.postMessage('discard');
    first.terminate();
    second.postMessage('continue');
  }
};
first.postMessage('ready');
record('sent');"#,
        &[("echo.js", "self.onmessage = ({data}) => postMessage(data);")],
        json!(["sent", ["first", "ready"], ["second", "continue"]]),
    );
}

#[test]
fn missing_local_script_fires_an_asynchronous_worker_error() {
    // A load failure need only deliver an error event. It may have no exception details.
    assert_page(
        r#"
const worker = new Worker('workers/missing.js');
worker.onmessage = () => record('unexpected reply');
worker.addEventListener('error', event => {
  event.preventDefault();
  record([event.type, event.target === worker]);
});
queueMicrotask(() => record('created'));"#,
        &[],
        json!(["created", ["error", true]]),
    );
}

#[test]
fn uncaught_worker_exception_reaches_the_page_error_handler() {
    // A handshake proves the script ran before the failure. Error text varies by engine.
    assert_page(
        r#"
const worker = new Worker('workers/throw.js');
worker.onmessage = ({data}) => {
  record(data);
  if (data === 'ready') worker.postMessage('fail');
};
worker.onerror = event => {
  event.preventDefault();
  record([event.type, event.target === worker, event instanceof ErrorEvent]);
};
queueMicrotask(() => record('created'));"#,
        &[(
            "throw.js",
            r#"
self.onmessage = () => { throw new Error('worker failed'); };
postMessage('ready');"#,
        )],
        json!(["created", "ready", ["error", true, true]]),
    );
}
