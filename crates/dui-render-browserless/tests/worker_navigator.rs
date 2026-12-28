//! Check the values and JS receivers seen by real scripts in the bundled runtime.
use dui_ports::{BrowserlessExecutionJob, Renderer};
use dui_render_browserless::BrowserlessRenderer;
use serde_json::{Value, json};
use std::fs;

const HTTPS: &str = "https://dui.invalid/";

#[track_caller]
fn observe(origin: &str, environment: Value, page: &str, worker: &str) -> Value {
    let root = tempfile::tempdir().expect("built page");
    let html = root.path().join("index.html");
    fs::write(
        &html,
        r#"<!doctype html><iframe></iframe><pre></pre><script src="page.js"></script>"#,
    )
    .expect("document");
    let collector = r#"
const result = {};
function start(view, type) {
  const job = new view.Worker("./worker.js", {type});
  job.onmessage = ({data}) => {
    result[type] = data;
    document.querySelector("pre").textContent = JSON.stringify(result);
  };
  return job;
}
"#;
    fs::write(root.path().join("page.js"), [collector, page].concat()).expect("page script");
    fs::write(root.path().join("worker.js"), worker).expect("worker script");
    let output = BrowserlessRenderer::new()
        .execute_browserless(&BrowserlessExecutionJob {
            artifact_root: root.path().to_owned(),
            html,
            base_url: origin.into(),
            document_scripts: true,
            state: json!({"environment": environment}),
            ..BrowserlessExecutionJob::default()
        })
        .expect("execute built page")
        .output;
    assert_eq!(output["completedWithoutFatalError"], true, "{output}");
    assert_eq!(output["errors"], json!([]), "{output}");
    assert_eq!(output["network"]["pending"], json!([]));
    let workers = output["network"]["workers"].as_array().expect("workers");
    assert_eq!(workers.len(), 2);
    for job in workers {
        assert_eq!(job["status"], "ready", "{job}");
        assert_eq!(job["errors"], 0, "{job}");
        assert_eq!(job["sent"], 1, "{job}");
    }
    let text = output["html"]
        .as_str()
        .and_then(|s| s.split_once("<pre>"))
        .and_then(|(_, body)| body.split_once("</pre>"))
        .expect("page log")
        .0;
    let result: Value = serde_json::from_str(text).expect("worker replies");
    assert_eq!(result["classic"], result["module"], "{result}");
    result
}

#[test]
fn navigator_is_a_branded_worker_object_with_web_idl_getters() {
    let result = observe(
        HTTPS,
        json!({}),
        r#"
result.page = [typeof WorkerNavigator, navigator instanceof Navigator];
start(window, "classic");
start(window, "module");"#,
        r#"
const nav = navigator;
const proto = WorkerNavigator.prototype;
const scope = WorkerGlobalScope.prototype;
const desc = Object.getOwnPropertyDescriptor;
const field = desc(self, "WorkerNavigator");
const tag = desc(proto, Symbol.toStringTag);
const Type = TypeError;
function rejects(f) {
  try { f(); return false; } catch (e) { return e.constructor === Type; }
}
function readonly(owner, receiver, key) {
  const {get, set, configurable, enumerable} = desc(owner, key);
  return configurable && enumerable && set === undefined && !Object.hasOwn(receiver, key) &&
    get instanceof Function && get.name === "get " + key && get.length === 0 &&
    get.call(receiver) === receiver[key] && rejects(() => get.call(owner)) &&
    rejects(() => get.call(Object.create(receiver))) && !Reflect.set(receiver, key, null);
}
const keys = ["appCodeName","appName","appVersion","platform","product","userAgent",
              "language","languages","onLine","hardwareConcurrency"];
const read = desc(scope, "navigator").get;
const lang = desc(proto, "language").get;
self.TypeError = class OtherError {};
postMessage({
  interface: [field.writable, field.configurable, field.enumerable, WorkerNavigator.name,
    WorkerNavigator.length, WorkerNavigator instanceof Function, desc(WorkerNavigator, "prototype").writable],
  brand: nav === self.navigator && nav === navigator && nav instanceof WorkerNavigator &&
    nav.constructor === WorkerNavigator && Object.getPrototypeOf(nav) === proto &&
    Object.getPrototypeOf(proto) === Object.prototype && Object.prototype.toString.call(nav) === "[object WorkerNavigator]",
  tag: [tag.value, tag.writable, tag.enumerable, tag.configurable],
  constructor: rejects(() => WorkerNavigator()) && rejects(() => new WorkerNavigator()),
  global: ["navigator","crossOriginIsolated","isSecureContext"].every(key => {
    const get = desc(scope, key).get;
    return readonly(scope, self, key) && get() === self[key] &&
      get.call(null) === self[key] && rejects(() => get.call(nav));
  }) && read() === nav,
  members: keys.every(key => readonly(proto, nav, key)) &&
    rejects(() => lang()) && rejects(() => lang.call(null)) && rejects(() => lang.call(self)),
  absent: !("Navigator" in self) && !("Window" in self) && !("document" in self) &&
    ["cookieEnabled","plugins","clipboard","vendor","productSub","sendBeacon","connection"]
      .every(key => !(key in nav)),
  languages: [nav.language, nav.languages, nav.languages === nav.languages,
    Object.isFrozen(nav.languages), nav.languages instanceof Array, Reflect.set(nav.languages, 0, "changed")],
  settings: [nav.onLine, nav.hardwareConcurrency]
});"#,
    );
    assert_eq!(result["page"], json!(["undefined", true]));
    assert_eq!(
        result["classic"],
        json!({
            "interface": [true, true, false, "WorkerNavigator", 0, true, false],
            "brand": true,
            "tag": ["WorkerNavigator", false, false, true],
            "constructor": true,
            "global": true,
            "members": true,
            "absent": true,
            "languages": ["en-US", ["en-US"], true, true, true, false],
            "settings": [true, 8],
        })
    );
}

#[test]
fn selected_inputs_reach_initial_and_late_frames_before_any_page_overrides() {
    let result = observe(
        HTTPS,
        json!({"language":"ko-KR", "navigatorOnLine":false}),
        r#"
function read(view) {
  const n = view.navigator;
  return [n.language, n.languages, n.onLine, n.hardwareConcurrency,
    new view.Intl.NumberFormat().resolvedOptions().locale, n.languages instanceof view.Array,
    Object.isFrozen(n.languages), n.languages === n.languages, Object.keys(n),
    ["language","languages","onLine","hardwareConcurrency"].every(key =>
      !Object.hasOwn(n, key) && Object.hasOwn(view.Navigator.prototype, key))];
}
const frame = frames[0];
result.page = read(window);
result.initial = read(frame);
const languages = Object.getOwnPropertyDescriptor(Navigator.prototype, "languages").get;
result.separate = navigator !== frame.navigator && navigator.languages !== frame.navigator.languages &&
  languages.call(frame.navigator) === frame.navigator.languages &&
  Object.getOwnPropertyDescriptor(window, "navigator").get.call(frame) === frame.navigator;
result.identity = ["appCodeName","appName","appVersion","platform","product","userAgent"].map(k => navigator[k]);
const fail = {get(){ throw new Error("the application changed this getter"); }};
Object.defineProperty(Navigator.prototype, "language", fail);
Object.defineProperty(navigator, "onLine", fail);
Object.defineProperty(window, "navigator", fail);
Object.defineProperty(window, "crossOriginIsolated", {value:true});
start(window, "classic");
const late = document.createElement("iframe");
document.body.append(late);
result.late = read(late.contentWindow);
Object.defineProperty(late.contentWindow.navigator, "hardwareConcurrency", {value:32});
start(late.contentWindow, "module");"#,
        r#"
const n = navigator;
postMessage({values:[n.language, n.languages, n.onLine, n.hardwareConcurrency,
  new Intl.NumberFormat().resolvedOptions().locale, crossOriginIsolated],
  identity:[n.appCodeName,n.appName,n.appVersion,n.platform,n.product,n.userAgent]});"#,
    );
    for key in ["page", "initial", "late"] {
        assert_eq!(
            result[key],
            json!([
                "ko-KR",
                ["ko-KR"],
                false,
                8,
                "ko-KR",
                true,
                true,
                true,
                [],
                true
            ]),
            "{key}"
        );
    }
    assert_eq!(result["separate"], true);
    assert_eq!(
        result["classic"]["values"],
        json!(["ko-KR", ["ko-KR"], false, 8, "ko-KR", false])
    );
    assert_eq!(result["classic"]["identity"], result["identity"]);
    let version = "5.0 (dui) AppleWebKit/537.36 (KHTML, like Gecko)";
    assert_eq!(
        result["identity"],
        json!([
            "Mozilla",
            "Netscape",
            version,
            "",
            "Gecko",
            format!("Mozilla/{version}")
        ])
    );
}

#[test]
fn trusted_and_untrusted_jobs_have_no_cross_origin_isolation_capability() {
    for (origin, secure) in [(HTTPS, true), ("http://dui.invalid/", false)] {
        let result = observe(
            origin,
            json!({"navigatorOnLine":true, "crossOriginIsolated":true, "hardwareConcurrency":64}),
            r#"
function read(view) {
  return [view.isSecureContext, view.crossOriginIsolated, "SharedArrayBuffer" in view,
    view.navigator.onLine, view.navigator.hardwareConcurrency,
    ["isSecureContext","crossOriginIsolated"].every(key => {
      const d = Object.getOwnPropertyDescriptor(view, key);
      return d.enumerable && d.configurable && d.set === undefined && d.get.call(view) === view[key];
    })];
}
result.page = read(window);
result.frame = read(frames[0]);
start(window, "classic");
start(frames[0], "module");"#,
            r#"
postMessage([isSecureContext, crossOriginIsolated, "SharedArrayBuffer" in self,
             navigator.onLine, navigator.hardwareConcurrency]);"#,
        );
        assert_eq!(result["page"], json!([secure, false, false, true, 8, true]));
        assert_eq!(result["frame"], result["page"]);
        assert_eq!(result["classic"], json!([secure, false, false, true, 8]));
    }
}

#[test]
fn posting_a_navigator_fails_before_any_getters_run_but_its_language_list_can_travel() {
    let result = observe(
        HTTPS,
        json!({"language":"zh-Hant-TW"}),
        r#"
const classic = start(window, "classic");
start(window, "module");
try { classic.postMessage(navigator); } catch (e) { result.page = e.name; }"#,
        r#"
Object.defineProperty(navigator, "extra", {enumerable:true, get(){ throw new Error("read"); }});
const errors = [];
for (const send of [structuredClone, postMessage]) {
  try { send({nested:navigator}); } catch (e) { errors.push([e.name, e instanceof DOMException]); }
}
const copy = structuredClone(navigator.languages);
postMessage([errors, copy, copy instanceof Array, Object.isFrozen(copy), copy !== navigator.languages]);"#,
    );
    assert_eq!(result["page"], "DataCloneError");
    assert_eq!(
        result["classic"],
        json!([
            [["DataCloneError", true], ["DataCloneError", true]],
            ["zh-Hant-TW"],
            true,
            false,
            true
        ])
    );
}

#[test]
fn navigator_preserves_declared_types_and_singleton_languages() {
    for (environment, language, online) in [
        (json!({}), "en-US", true),
        (json!({"language":"","navigatorOnLine":null}), "en-US", true),
        (
            json!({"language":42,"navigatorOnLine":"false"}),
            "en-US",
            true,
        ),
        (
            json!({"language":["ko"],"navigatorOnLine":0}),
            "en-US",
            true,
        ),
        (json!({"language":" ","navigatorOnLine":false}), " ", false),
        (
            json!({"language":"fr","languages":["de"],"navigatorOnLine":true}),
            "fr",
            true,
        ),
    ] {
        let result = observe(
            HTTPS,
            environment,
            r#"
function read(view) {
  const n = view.navigator;
  return [n.language, n.languages, n.onLine, n.hardwareConcurrency];
}
result.page = read(window);
result.frame = read(frames[0]);
start(window, "classic");
start(frames[0], "module");"#,
            r#"
const n = navigator;
postMessage([n.language, n.languages, n.onLine, n.hardwareConcurrency]);"#,
        );
        let expected = json!([language, [language], online, 8]);
        for key in ["page", "frame", "classic", "module"] {
            assert_eq!(result[key], expected, "{key}");
        }
    }
}
