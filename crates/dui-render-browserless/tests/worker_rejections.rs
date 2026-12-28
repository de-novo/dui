//! Exercise promise notifications through the bundled renderer and built scripts.
use dui_ports::{BrowserlessExecutionJob, Renderer};
use dui_render_browserless::BrowserlessRenderer;
use serde_json::{Value, json};
use std::fs;

#[track_caller]
fn observe(page: &str, worker: &str, expected: Value) -> Value {
    let root = tempfile::tempdir().expect("built application");
    let html = root.path().join("index.html");
    fs::write(
        &html,
        r#"<!doctype html><pre>[]</pre><script src="app.js"></script>"#,
    )
    .expect("document");
    let listen = r#"
const seen = [];
function log(value) {
  seen.push(value);
  document.querySelector("pre").textContent = JSON.stringify(seen);
}
let pagePromise, pageReason;
addEventListener("unhandledrejection", e => {
  e.preventDefault();
  log(["Window", e.promise === pagePromise, e.reason === pageReason, e.isTrusted]);
});
addEventListener("rejectionhandled", () => log("Window rejectionhandled"));
addEventListener("error", e => { if (e.error !== null) log("Window exception"); });
function start(name = "app", type = "classic") {
  const job = new Worker("w.js", {name, type});
  job.onmessage = e => log(e.data);
  job.onerror = e => log(["Worker error", e.error === null]);
  return job;
}
"#;
    fs::write(root.path().join("app.js"), [listen, page].concat()).expect("page script");
    fs::write(root.path().join("w.js"), worker).expect("worker script");
    let result = BrowserlessRenderer::new()
        .execute_browserless(&BrowserlessExecutionJob {
            artifact_root: root.path().to_owned(),
            html,
            base_url: "https://dui.invalid/".into(),
            document_scripts: true,
            state: json!({"environment": {}}),
            ..BrowserlessExecutionJob::default()
        })
        .expect("execute built document")
        .output;
    assert_eq!(result["completedWithoutFatalError"], true, "{result}");
    let text = result["html"]
        .as_str()
        .and_then(|html| html.split_once("<pre>"))
        .and_then(|(_, rest)| rest.split_once("</pre>"))
        .expect("page observation")
        .0;
    let seen: Value = serde_json::from_str(text).expect("page event log");
    assert_eq!(seen, expected, "errors: {}", result["errors"]);
    result
}

#[test]
fn trusted_rejection_keeps_worker_objects_and_handler_cancellation() {
    let result = observe(
        "start().postMessage(1);",
        r#"
const P = Promise, EventType = PromiseRejectionEvent, reason = new TypeError("local");
let pending;
onunhandledrejection = function (e) {
  postMessage({
    type: e.type, name: e.constructor.name, trusted: e.isTrusted, cancelable: e.cancelable,
    event: e instanceof EventType && e instanceof Event,
    target: this === self && e.target === self && e.currentTarget === self,
    promise: e.promise === pending && e.promise instanceof P,
    reason: e.reason === reason && e.reason instanceof TypeError
  });
  return false;
};
addEventListener("unhandledrejection", e => postMessage(e.defaultPrevented));
onmessage = () => {
  self.dispatchEvent = () => postMessage("public dispatch");
  self.PromiseRejectionEvent = self.Promise = null;
  pending = (async () => { throw reason; })();
};"#,
        json!([{
            "type": "unhandledrejection",
            "name": "PromiseRejectionEvent",
            "trusted": true,
            "cancelable": true,
            "event": true,
            "target": true,
            "promise": true,
            "reason": true
        }, true]),
    );
    assert_eq!(result["errors"], json!([]));
    assert_eq!(result["uncaughtErrors"], json!([]));
    assert_eq!(result["network"]["workers"][0]["errors"], 0);
}

#[test]
fn async_listeners_in_two_workers_and_a_window_report_to_their_own_global() {
    let result = observe(
        r#"
start("first").postMessage(1);
start("second", "module").postMessage(2);
setTimeout(() => {
  pageReason = new Error("same");
  pagePromise = Promise.reject(pageReason);
}, 10);"#,
        r#"
const reason = new Error("same");
addEventListener("unhandledrejection", event => {
  event.preventDefault();
  postMessage([name, event.reason === reason, event.promise instanceof Promise]);
});
onmessage = async () => { await 0; throw reason; };"#,
        json!([
            ["first", true, true],
            ["second", true, true],
            ["Window", true, true, true]
        ]),
    );
    assert_eq!(result["errors"], json!([]));
    assert_eq!(result["loggedErrors"][0]["type"], "unhandledRejection");
    assert_eq!(result["loggedErrors"][0]["message"], "same");
}

#[test]
fn module_dynamic_import_rejection_has_the_worker_intrinsics() {
    let result = observe(
        r#"start("module", "module").postMessage(1);"#,
        r#"
const Type = TypeError;
self.TypeError = class {};
let missing;
onunhandledrejection = e => {
  e.preventDefault();
  postMessage([e.promise === missing, e.promise instanceof Promise, e.reason instanceof Type]);
};
onmessage = () => { missing = import("./absent.js"); };"#,
        json!([[true, true, true]]),
    );
    assert_eq!(result["errors"], json!([]));
    assert_eq!(result["network"]["failed"][0]["type"], "worker-import");
    assert_eq!(result["network"]["workers"][0]["sent"], 1);
}

#[test]
fn changed_prototypes_and_non_error_reasons_cannot_redirect_a_rejection() {
    let result = observe(
        "start();",
        r#"
const reason = Object.create(null);
const first = Reflect.construct(Promise, [(_, reject) => reject(reason)], class extends null {});
const second = Object.setPrototypeOf(Promise.reject(undefined), null);
onunhandledrejection = e => {
  e.preventDefault();
  postMessage([e.promise === first, e.reason === reason, e.promise === second, e.reason === undefined]);
};"#,
        json!([[true, true, false, false], [false, false, true, true]]),
    );
    assert_eq!(result["errors"], json!([]));
    assert_eq!(result["network"]["workers"][0]["sent"], 2);
}

#[test]
fn only_a_later_handler_of_an_outstanding_rejection_notifies_the_worker() {
    let result = observe(
        "start();",
        r#"
const early = Promise.reject("early");
queueMicrotask(() => early.catch(() => {}));
const late = Promise.reject("late");
const during = Promise.reject("during");
onunhandledrejection = e => {
  e.preventDefault();
  postMessage(e.reason);
  if (e.promise === during) e.promise.catch(() => {});
  else setTimeout(() => late.catch(() => {}), 2);
};
onrejectionhandled = e => postMessage([e.type, e.promise === late, e.reason,
  e instanceof PromiseRejectionEvent, e.isTrusted, e.cancelable]);"#,
        json!([
            "late",
            "during",
            ["rejectionhandled", true, "late", true, true, false]
        ]),
    );
    assert_eq!(result["errors"], json!([]));
}

#[test]
fn close_and_terminate_discard_rejection_tasks_without_falling_through_to_window() {
    let result = observe(
        r#"
start("close");
const stop = start("terminate", "module");
stop.onmessage = e => { log(e.data); stop.terminate(); };
start("live");"#,
        r#"
onunhandledrejection = e => { e.preventDefault(); postMessage("notified " + name); };
if (name === "live") {
  setTimeout(async () => { throw name; }, 5);
} else {
  postMessage(name);
  Promise.reject(name);
  if (name === "close") close();
}"#,
        json!(["close", "terminate", "notified live"]),
    );
    let workers = &result["network"]["workers"];
    assert_eq!(workers[0]["status"], "closed");
    assert_eq!(workers[1]["status"], "terminated");
    assert_eq!(workers[2]["status"], "ready");
    assert_eq!(result["errors"], json!([]));
    assert_eq!(result["timerDrain"]["remaining"], 0);
}

#[test]
fn rejection_listeners_checkpoint_before_dispatch_continues_or_reports_an_error() {
    let result = observe(
        "start();",
        r#"
const rejected = Promise.reject("first");
const log = [];
addEventListener("unhandledrejection", e => {
  log.push(["listener", e.isTrusted, e.promise === rejected]);
  queueMicrotask(() => Promise.resolve().then(() => {
    log.push(["microtask", e.currentTarget === self, e.eventPhase]);
    e.preventDefault();
    rejected.catch(() => {});
  }));
});
addEventListener("unhandledrejection", e => {
  log.push(["later", e.defaultPrevented]);
  postMessage(log);
});
onrejectionhandled = () => postMessage("unexpected handled");"#,
        json!([[
            ["listener", true, true],
            ["microtask", true, 2],
            ["later", true]
        ]]),
    );
    assert_eq!(result["errors"], json!([]));
}

#[test]
fn handling_a_promise_in_a_later_task_notifies_the_original_realm() {
    let result = observe(
        "start();",
        r#"
const p = Promise.reject("cause");
onunhandledrejection = e => {
  e.preventDefault();
  setTimeout(() => p.catch(() => {}), 1);
};
const log = [];
addEventListener("rejectionhandled", e => {
  log.push(["listener", e.isTrusted, e.promise === p, e.reason, e.cancelable]);
  queueMicrotask(() => log.push(["microtask", e.currentTarget === self, e.eventPhase]));
});
addEventListener("rejectionhandled", () => {
  log.push("later");
  postMessage(log);
});"#,
        json!([[
            ["listener", true, true, "cause", false],
            ["microtask", true, 2],
            "later"
        ]]),
    );
    assert_eq!(result["errors"], json!([]));
}

#[test]
fn a_rejection_batch_skips_newly_handled_promises_and_defers_new_rejections() {
    let result = observe(
        "start();",
        r#"
const first = Promise.reject(1);
const second = Promise.reject(2);
const third = Promise.reject(3);
onunhandledrejection = e => {
  e.preventDefault();
  if (e.promise === first) {
    queueMicrotask(() => {
      second.catch(() => {});
      Promise.reject(4);
      e.stopImmediatePropagation();
    });
  }
  postMessage(e.reason);
};
addEventListener("unhandledrejection", e => postMessage("later:" + e.reason));
onrejectionhandled = e => postMessage("unexpected:" + e.reason);"#,
        json!([1, 3, "later:3", 4, "later:4"]),
    );
    assert_eq!(result["errors"], json!([]));
    assert_eq!(result["timerDrain"]["remaining"], 0);
}

#[test]
fn a_rejecting_worker_handler_uses_the_recurring_task_budget() {
    let result = observe(
        "start();",
        r#"
let count = 0;
onunhandledrejection = async e => {
  e.preventDefault();
  if (++count === 1) postMessage("started");
  throw e.reason;
};
Promise.reject("again");"#,
        json!(["started"]),
    );
    assert_eq!(result["errors"], json!([]));
    assert_eq!(result["timerDrain"]["remaining"], 1);
    assert!(
        result["timerDrain"]["recurringFired"]
            .as_u64()
            .is_some_and(|count| count > 0)
    );
}

#[test]
fn uncanceled_worker_rejections_keep_bounded_text_without_coercing_live_objects() {
    let result = observe(
        "start();",
        r#"
Promise.reject(new Error("in worker"));
Promise.reject(Object.defineProperty(new Error(), "message", {
  get() { postMessage("getter"); throw 1; }
}));
Promise.reject({ toString() { postMessage("coercion"); throw 2; } });
Promise.reject("x".repeat(4095) + "😃");
Promise.reject(1n << 1000000n);
for (let i = 0; i < 60; i++) Promise.reject(i);
setTimeout(() => postMessage("still running"), 1);"#,
        json!(["still running"]),
    );
    let errors = result["errors"].as_array().expect("diagnostics");
    assert_eq!(errors.len(), 50);
    assert_eq!(result["errors"], result["uncaughtErrors"]);
    assert_eq!(
        errors[0],
        json!({
            "type": "worker-unhandled-rejection",
            "message": "in worker",
            "src": "https://dui.invalid/w.js"
        })
    );
    assert_eq!(errors[1]["message"], "Unhandled worker rejection");
    assert_eq!(errors[2]["message"], "Unhandled worker rejection");
    assert_eq!(errors[3]["message"], format!("{}�", "x".repeat(4095)));
    assert_eq!(errors[4]["message"], "BigInt");
    assert_eq!(errors[49]["message"], "44");
}

#[test]
fn uncanceled_worker_exception_is_recorded_without_a_live_window_exception() {
    let result = observe(
        "start().postMessage(1);",
        r#"onmessage = () => { throw new Error("outside"); };"#,
        json!([["Worker error", true]]),
    );
    let record = &result["errors"][0];
    assert_eq!(record["type"], "worker-error");
    assert_eq!(record["src"], "https://dui.invalid/w.js");
    assert!(
        record["message"]
            .as_str()
            .is_some_and(|s| s.contains("outside"))
    );
    assert_eq!(result["errors"], result["uncaughtErrors"]);
    assert_eq!(result["network"]["workers"][0]["errors"], 1);
}
