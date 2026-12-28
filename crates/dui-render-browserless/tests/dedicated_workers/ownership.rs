//! Worker startup and event delivery on the bundled execution path.
use super::assert_page;
use serde_json::json;

#[test]
fn failure_to_load_or_compile_never_enables_the_worker_port() {
    for (src, kind) in [
        ("missing.js", "classic"),
        ("invalid.js", "classic"),
        ("invalid.js", "module"),
        ("bad-import.js", "module"),
    ] {
        let app = format!(
            r#"
const w = new Worker("workers/{src}", {{ type: "{kind}" }});
w.onerror = e => {{
  e.preventDefault();
  record([e.constructor.name, e.isTrusted, e.cancelable, e.defaultPrevented]);
  w.postMessage(2);
}};
w.postMessage(1);"#
        );
        let result = assert_page(
            &app,
            &[
                ("invalid.js", "const = 2;"),
                ("bad-import.js", "import './absent.js';"),
            ],
            json!([["Event", true, false, false]]),
        );
        let worker = &result["network"]["workers"][0];
        assert_eq!(worker["status"], "failed");
        assert_eq!(worker["received"], 0);
        assert_eq!(worker["sent"], 0);
        assert_eq!(worker["errors"], 1);
        assert_eq!(result["network"]["pending"], json!([]));
    }
}

#[test]
fn thrown_values_are_not_loader_errors_and_cannot_replace_the_reported_exception() {
    for kind in ["classic", "module"] {
        let app = format!(
            r#"
const w = new Worker("workers/start.js", {{ type: "{kind}" }});
w.onerror = e => {{
  record([e.constructor.name, e.message.includes("application value"), e.error === null]);
  e.preventDefault();
}};
w.onmessage = e => record(e.data);
w.postMessage("after");"#
        );
        let output = assert_page(
            &app,
            &[(
                "start.js",
                r#"
let reads = 0;
onmessage = e => postMessage([e.data, reads]);
const reason = new Proxy({toString(){return "application value"}}, {
  getPrototypeOf(){reads++; throw new Error("unexpected prototype read")}
});
throw reason;"#,
            )],
            json!([["ErrorEvent", true, true], ["after", 0]]),
        );
        assert_eq!(output["network"]["workers"][0]["status"], "ready");
        assert_eq!(output["network"]["pending"], json!([]));
        assert_eq!(output["errors"], json!([]));
    }
}

#[test]
fn listener_wrapping_preserves_web_idl_conversions_and_worker_function_identity() {
    let output = assert_page(
        r#"
const w = new Worker("workers/start.js");
w.onmessage = e => record(e.data);"#,
        &[(
            "start.js",
            r#"
const entries = [];
const listener = {handleEvent() {entries.push("removed")}};
for (const key of ["addEventListener", "removeEventListener"]) {
  const fn = self[key];
  entries.push([fn.name, fn.length, fn instanceof Function, "prototype" in fn]);
  for(const args of [[], ["ok"], ["ok", false], ["ok", 42], ["ok", "listener"]]) {
    try {fn(...args); entries.push(false)} catch (e) {entries.push(e instanceof TypeError)}
  }
  const options = {
    get capture(){entries.push("capture")},
    get once(){entries.push("once")},
    get passive(){entries.push("passive")},
    get signal(){entries.push("signal")}
  };
  fn("change", null, options);
  if (key === "removeEventListener") fn("missing", listener, options);
}
addEventListener("change", listener);
removeEventListener("change", listener);
dispatchEvent(new Event("change"));
postMessage(entries);"#,
        )],
        json!([[
            ["addEventListener", 2, true, false],
            true,
            true,
            true,
            true,
            true,
            "capture",
            "once",
            "passive",
            "signal",
            ["removeEventListener", 2, true, false],
            true,
            true,
            true,
            true,
            true,
            "capture",
            "capture"
        ]]),
    );
    assert_eq!(output["errors"], json!([]));
}

#[test]
fn throwing_a_syntax_error_after_startup_preserves_the_installed_handler() {
    let result = assert_page(
        r#"
const w = new Worker("workers/valid.js");
w.onerror = e => {
  record([e instanceof ErrorEvent, e.cancelable, e.lineno, e.colno]);
  e.preventDefault();
};
w.onmessage = e => record(e.data);
w.postMessage("before");"#,
        &[(
            "valid.js",
            "onmessage = e => postMessage(e.data);\nthrow new SyntaxError('explicit');",
        )],
        json!([[true, true, 2, 7], "before"]),
    );
    let worker = &result["network"]["workers"][0];
    assert_eq!(worker["status"], "ready");
    assert_eq!(worker["received"], 1);
    assert_eq!(worker["sent"], 1);
}

#[test]
fn page_listener_diagnostics_never_replace_the_original_value_or_end_the_dispatch() {
    let result = assert_page(
        r#"
const w = new Worker("workers/start.js");
const bare = Object.create(null);
const accessor = Object.defineProperty(new Error(), "message", { get(){ throw 4; } });
addEventListener("error", e => {
  e.preventDefault();
  record([e.error === bare, e.error === accessor]);
});
w.addEventListener("message", () => { throw bare; });
w.addEventListener("message", () => { throw accessor; });
w.addEventListener("message", e => record(e.data));"#,
        &[("start.js", "postMessage('delivered');")],
        json!([[true, false], [false, true], "delivered"]),
    );
    assert_eq!(result["network"]["workers"][0]["sent"], 1);
    assert_eq!(result["errors"], json!([]));
}

#[test]
fn the_window_observes_the_imported_script_and_can_cancel_between_listeners() {
    for (kind, source) in [
        ("classic", "importScripts('part.js?name=one');"),
        ("module", "import './part.js?name=one';"),
    ] {
        let app = format!(
            r#"
const w = new Worker("workers/start.js", {{ type: "{kind}" }});
const other = () => record("removed");
const original = e => [e.filename, e.lineno, e.colno, e.error === null, e.message];
w.onerror = e => record(original(e));
addEventListener("error", e => {{
  record(original(e));
  queueMicrotask(() => {{
    e.preventDefault();
    record([e.currentTarget === window, e.eventPhase, e.defaultPrevented]);
    removeEventListener("error", other);
  }});
}});
addEventListener("error", other);"#
        );
        let fields = json!([
            "https://dui.invalid/workers/part.js?name=one",
            2,
            9,
            true,
            "Uncaught Error: from dependency"
        ]);
        let output = assert_page(
            &app,
            &[
                ("start.js", source),
                ("part.js", "\n  throw new Error('from dependency');"),
            ],
            json!([fields, fields, [true, 2, true]]),
        );
        assert_eq!(output["errors"], json!([]));
    }
}

#[test]
fn a_missing_import_points_to_the_call_not_to_the_unsupplied_script() {
    let output = assert_page(
        r#"
const w = new Worker("workers/start.js?from=entry");
w.onerror = e => {
  record([e.filename, e.lineno, e.colno, e.message.includes("NetworkError")]);
  e.preventDefault();
};"#,
        &[("start.js", "\nimportScripts('./missing.js');")],
        json!([[
            "https://dui.invalid/workers/start.js?from=entry",
            2,
            1,
            true
        ]]),
    );
    assert_eq!(output["network"]["workers"][0]["errors"], 1);
    assert_eq!(output["network"]["failed"][0]["type"], "worker-import");
}

#[test]
fn a_closed_module_does_not_retain_a_pending_startup_request() {
    let output = assert_page(
        r#"
const w = new Worker("workers/start.js", { type: "module" });
w.onmessage = e => record(e.data);"#,
        &[(
            "start.js",
            "postMessage('before'); close(); await new Promise(() => {});",
        )],
        json!(["before"]),
    );
    assert_eq!(output["network"]["workers"][0]["status"], "closed");
    assert_eq!(output["network"]["pending"], json!([]));
}

#[test]
fn ancestor_removal_or_replacement_terminates_every_descendant_worker() {
    for action in ["outer.remove()", "outer.src = 'about:blank#different'"] {
        for active in [false, true] {
            let app = format!(
                r#"
const outer = document.createElement("iframe");
document.body.append(outer);
const child = outer.contentWindow.document.createElement("iframe");
outer.contentWindow.document.body.append(child);
const w = new child.contentWindow.Worker(location.origin + "/workers/late.js");
outer.contentWindow.close = child.contentWindow.close = () => {{}};
function remove() {{ {action}; record("disposed"); }}
w.onmessage = e => {{ record(e.data); if(e.data === "ready") remove(); }};
if (!{active}) remove();"#
            );
            let output = assert_page(
                &app,
                &[(
                    "late.js",
                    "postMessage('ready'); setTimeout(() => postMessage('late'), 1);",
                )],
                if active {
                    json!(["ready", "disposed"])
                } else {
                    json!(["disposed"])
                },
            );
            let worker = &output["network"]["workers"][0];
            assert_eq!(worker["status"], "terminated");
            assert_eq!(worker["sent"], u32::from(active));
            assert_eq!(output["network"]["pending"], json!([]));
            if !active {
                assert!(
                    !output["network"]["answered"]
                        .as_array()
                        .expect("responses")
                        .iter()
                        .any(|f| f["type"] == "Worker")
                );
            }
        }
    }
}

#[test]
fn an_option_conversion_can_remove_the_document_before_worker_admission() {
    let output = assert_page(
        r#"
const f = document.createElement("iframe"); document.body.append(f);
f.contentWindow.close = () => {};
const w = new f.contentWindow.Worker(location.origin + "/workers/late.js", {
  get name() { f.remove(); return "removed"; }
});
w.onmessage = () => record("late");
record("removed");"#,
        &[("late.js", "postMessage('late');")],
        json!(["removed"]),
    );
    assert_eq!(output["network"]["workers"][0]["status"], "terminated");
    assert_eq!(output["network"]["pending"], json!([]));
}

#[test]
fn a_borrowed_method_accepts_real_frame_workers_and_rejects_proxies() {
    let output = assert_page(
        r#"
const f = document.createElement("iframe"); document.body.append(f);
const w = new f.contentWindow.Worker(location.origin + "/workers/echo.js");
const stopped = new f.contentWindow.Worker(location.origin + "/workers/echo.js");
Worker.prototype.terminate.call(stopped);
w.onmessage = e => record(e.data);
try { Worker.prototype.terminate.call(new Proxy(w, {})); } catch (e) { record(e instanceof TypeError); }
Worker.prototype.postMessage.call(w, "across");"#,
        &[("echo.js", "onmessage = e => postMessage(e.data);")],
        json!([true, "across"]),
    );
    assert_eq!(output["network"]["workers"][1]["status"], "terminated");
}

#[test]
fn string_timers_use_local_module_loading_and_timer_conversions_use_worker_intrinsics() {
    let output = assert_page(
        r#"
const w = new Worker("workers/start.js");
w.onmessage = e => record(e.data);"#,
        &[
            (
                "start.js",
                r#"
const T = TypeError;
self.TypeError = self.Int32Array = self.Uint32Array = function changed(){};
for (const f of [() => setTimeout(() => {}, Symbol()), () => clearTimeout(Symbol()),
                 () => clearInterval(1n), () => cancelAnimationFrame(Symbol())]) {
  try { f(); postMessage(false); } catch(e) { postMessage(e instanceof T); }
}
let used = 0;
setTimeout("import('./dep.js').then(m=>postMessage(m.v),e=>postMessage(e.message))",
  {valueOf(){ if(++used !== 1) throw 1; return 1; }});
"#,
            ),
            ("dep.js", "export const v = 123;"),
        ],
        json!([true, true, true, true, 123]),
    );
    assert_eq!(output["network"]["workers"][0]["errors"], 0);
    assert_eq!(output["errors"], json!([]));
}
