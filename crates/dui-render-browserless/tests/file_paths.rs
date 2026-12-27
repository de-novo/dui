//! File and Directory Entries API §4, through the bundled page and Worker hosts.
mod support;

use dui_ports::{BrowserlessExecutionJob, Renderer};
use dui_render_browserless::BrowserlessRenderer;
use serde_json::{Value, json};
use std::fs;
use support::observe;

#[test]
fn a_constructed_file_has_a_readonly_path_independent_of_its_name() {
    let observed = observe(
        r#"
"use strict";
const key = "webkitRelativePath";
const descriptor = Object.getOwnPropertyDescriptor(File.prototype, key);
if (!descriptor) return "missing";
const file = new File(["x"], "folder/item.txt", {
  get webkitRelativePath() { throw Error("not a FilePropertyBag member"); }
});
let strictError = false;
try { file.webkitRelativePath = "shadow"; }
catch (e) { strictError = e.constructor === TypeError; }
return {
  name: file.name, paths: [file.webkitRelativePath, new File([], "").webkitRelativePath],
  flags: [descriptor.enumerable, descriptor.configurable, descriptor.set === undefined],
  getter: [descriptor.get.name, descriptor.get.length, Object.getPrototypeOf(descriptor.get) === Function.prototype],
  writes: [Reflect.set(file, key, "value"), strictError, Object.hasOwn(file, key)],
  unrelated: [key in Blob.prototype, key in file.slice(), key in File]
};"#,
    );
    assert_eq!(
        observed,
        json!({
            "name": "folder/item.txt", "paths": ["", ""],
            "flags": [true, true, true], "getter": ["get webkitRelativePath", 0, true],
            "writes": [false, true, false], "unrelated": [false, false, false]
        })
    );
}

#[test]
fn cross_realm_getters_require_file_identity_and_throw_their_own_intrinsic() {
    let observed = observe(
        r#"
const child = frames[0].document.createElement("iframe");
frames[0].document.body.append(child);
const pages = [window, frames[0], child.contentWindow];
const key = "webkitRelativePath";
const prototypes = pages.map(page => page.File.prototype);
const getters = prototypes.map(proto => Object.getOwnPropertyDescriptor(proto, key)?.get);
if (getters.includes(undefined)) return "missing";
const files = pages.map(page => new (class extends page.File {})([], "entry"));
let reads = 0;
const trap = () => { reads++; throw Error("unexpected user hook"); };
for (const file of files) {
  for (const name of [key, "name", "lastModified", "path", "constructor", Symbol.toStringTag])
    Object.defineProperty(file, name, {get: trap});
  Object.setPrototypeOf(file, null);
}
return pages.map((page, i) => {
  const get = getters[i];
  const next = (i + 1) % pages.length;
  const other = pages[next];
  const revoked = Proxy.revocable(files[0], {});
  revoked.revoke();
  const blob = new other.Blob();
  Object.setPrototypeOf(blob, page.File.prototype);
  const invalid = [null, undefined, 1, {}, page.File.prototype, Object.create(prototypes[next]),
    Object.create(files[0]), blob, new other.Blob(), revoked.proxy,
    new Proxy(files[0], {get: trap, getPrototypeOf: trap}),
    {get name() { return trap(); }, [Symbol.toStringTag]: "File"}];
  const Type = page.TypeError;
  page.TypeError = class Replacement extends Error {};
  page.File = class Replacement {};
  const rejected = invalid.every(value => {
    try { get.call(value); return false; }
    catch (error) { return Object.getPrototypeOf(error) === Type.prototype; }
  });
  return [get !== getters[next], Object.getPrototypeOf(get) === page.Function.prototype,
    files.map(file => get.call(file)), rejected, reads];
});"#,
    );
    assert_eq!(
        observed,
        Value::Array(vec![json!([true, true, ["", "", ""], true, 0]); 3])
    );
}

#[test]
fn form_entries_and_copies_keep_file_metadata_without_reading_expandos() {
    let observed = observe(
        r#"
const form = document.createElement("form");
form.innerHTML = '<input type=file name="empty">';
const data = new FormData(form);
const file = new frames[0].File(["abc"], "item", {type:"TEXT/PLAIN", lastModified:42});
const trap = () => { throw Error("unexpected metadata read"); };
for (const name of ["webkitRelativePath", "name", "type", "lastModified", "size"])
  Object.defineProperty(file, name, {get: trap, enumerable:true});
data.append("entry", file);
data.append("entry", file, "renamed");
data.set("blob", new Blob(["b"]), "from-blob");
const [original, renamed] = data.getAll("entry");
const get = Object.getOwnPropertyDescriptor(File.prototype, "webkitRelativePath").get;
const summarize = f => [f.name, f.size, f.type, f.webkitRelativePath];
const copies = [window, frames[0]].map(page => {
  const pair = page.structuredClone([original, original]);
  return [pair[0] !== original, pair[0] === pair[1], pair[0] instanceof page.File,
    summarize(pair[0]), pair[0].lastModified];
});
return [original === file, get.call(original), summarize(data.get("empty")),
  summarize(renamed), summarize(data.get("blob")), copies];"#,
    );
    let copy = json!([true, true, true, ["item", 3, "text/plain", ""], 42]);
    assert_eq!(
        observed,
        json!([
            true,
            "",
            ["", 0, "application/octet-stream", ""],
            ["renamed", 3, "text/plain", ""],
            ["from-blob", 1, "", ""],
            [copy, copy]
        ])
    );
}

#[test]
fn structured_copies_use_the_receivers_file_even_when_globals_are_replaced() {
    let observed = observe(
        r#"
const frame = frames[0];
const FrameFile = frame.File;
const file = new (class extends File {})(["abc"], "part");
const blob = new Blob();
Object.setPrototypeOf(blob, File.prototype);
frame.File = class Replacement {};
const copy = structuredClone.call(frame, {file, blob});
const back = frame.structuredClone.call(window, copy.file);
const rejected = [];
for (const run of [
  () => structuredClone(new Proxy(file, {})),
  () => structuredClone(file, {transfer:[file]})
]) {
  try { run(); } catch (e) { rejected.push([e instanceof DOMException, e.name]); }
}
return [Object.getPrototypeOf(copy.file) === FrameFile.prototype, copy.file.webkitRelativePath,
  copy.blob instanceof frame.Blob, "webkitRelativePath" in copy.blob,
  Object.getPrototypeOf(back) === File.prototype, back.webkitRelativePath, rejected];"#,
    );
    let rejected = json!([true, "DataCloneError"]);
    assert_eq!(
        observed,
        json!([true, "", true, false, true, "", [rejected, rejected]])
    );
}

#[test]
fn posted_files_reach_the_frame_and_message_port_without_invoking_page_hooks() {
    let observed = messages(
        r#"
const frame = frames[0];
const {port1, port2} = new MessageChannel();
const file = new File(["xyz"], "entry");
const trap = () => { throw Error("unexpected page hook"); };
Object.defineProperty(file, "webkitRelativePath", {get:trap, enumerable:true});
window.structuredClone = frame.structuredClone = trap;
const received = (target, realm) => new Promise(resolve => {
  target.onmessage = ({data}) => resolve([data instanceof realm.File, data !== file,
    data.name, data.size, data.webkitRelativePath]);
});
Promise.all([received(frame, frame), received(port1, window)]).then(record);
frame.postMessage(file, "*");
port2.postMessage(file);"#,
        None,
    );
    let copy = json!([true, true, "entry", 3, ""]);
    assert_eq!(observed, json!([copy, copy]));
}

#[test]
fn a_worker_and_its_owning_frame_receive_distinct_files_with_empty_paths() {
    let observed = messages(
        r#"
const page = frames[0];
const worker = new page.Worker("worker.js");
const file = new File(["abc"], "folder/item", {lastModified:17});
Object.defineProperty(file, "webkitRelativePath", {enumerable:true, get() { throw Error("shadow"); }});
worker.onmessage = ({data: [proof, copy, local]}) => {
  record({proof, copy: [copy instanceof page.File, copy !== file, copy.name, copy.size,
    copy.lastModified, copy.webkitRelativePath], local: [local instanceof page.File, local.webkitRelativePath]});
};
worker.postMessage(file);"#,
        Some(
            r#"
onmessage = ({data}) => {
  const local = new File([], "own");
  const d = Object.getOwnPropertyDescriptor(File.prototype, "webkitRelativePath");
  const form = new FormData();
  form.set("file", data);
  const copy = structuredClone(form.get("file"));
  const Type = TypeError;
  self.TypeError = class Replacement extends Error {};
  let rejected = false;
  try { d.get.call(new Blob()); } catch (error) { rejected = error.constructor === Type; }
  postMessage([{
    incoming: [data instanceof File, data.webkitRelativePath],
    cloned: [copy instanceof File, copy !== data, copy.webkitRelativePath],
    constructed: local.webkitRelativePath,
    descriptor: [d.set === undefined, d.enumerable, d.configurable,
      Object.getPrototypeOf(d.get) === Function.prototype], rejected
  }, copy, local]);
};"#,
        ),
    );
    assert_eq!(
        observed,
        json!({
            "proof": {
                "incoming": [true, ""], "cloned": [true, true, ""], "constructed": "",
                "descriptor": [true, true, true, true], "rejected": true
            },
            "copy": [true, true, "folder/item", 3, 17, ""], "local": [true, ""]
        })
    );
}

#[track_caller]
fn messages(app: &str, worker: Option<&str>) -> Value {
    let root = tempfile::tempdir().expect("built application");
    let html = root.path().join("index.html");
    fs::write(
        &html,
        r#"<!doctype html><iframe></iframe><pre></pre><script src="app.js"></script>"#,
    )
    .expect("document");
    let record =
        "const record = data => document.querySelector('pre').textContent = JSON.stringify(data);";
    fs::write(root.path().join("app.js"), [record, app].concat()).expect("page script");
    if let Some(script) = worker {
        fs::write(root.path().join("worker.js"), script).expect("worker script");
    }
    let result = BrowserlessRenderer::new()
        .execute_browserless(&BrowserlessExecutionJob {
            artifact_root: root.path().to_owned(),
            html,
            base_url: "https://dui.invalid/".into(),
            width: 1440,
            height: 920,
            document_scripts: true,
            state: json!({"environment": {}}),
            ..BrowserlessExecutionJob::default()
        })
        .expect("execute built page")
        .output;
    assert_eq!(result["completedWithoutFatalError"], true, "{result}");
    assert_eq!(result["errors"], json!([]));
    assert_eq!(result["network"]["pending"], json!([]));
    if worker.is_some() {
        let job = &result["network"]["workers"][0];
        assert_eq!(job["received"], 1);
        assert_eq!(job["sent"], 1);
        assert_eq!(job["errors"], 0);
    }
    let text = result["html"]
        .as_str()
        .and_then(|html| html.split_once("<pre>"))
        .and_then(|(_, rest)| rest.split_once("</pre>"))
        .expect("page evidence")
        .0;
    serde_json::from_str(text).expect("received messages")
}
