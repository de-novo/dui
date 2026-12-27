//! Observe application workers through the built page, using the normal bounded Renderer job.
use dui_ports::{BrowserlessExecutionJob, Renderer};
use dui_render_browserless::BrowserlessRenderer;
use serde_json::{Value, json};
use std::fs;

#[track_caller]
fn assert_page(app: &str, scripts: &[(&str, &str)], expected: Value) {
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
            base_url: "https://dui.invalid/".into(),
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
