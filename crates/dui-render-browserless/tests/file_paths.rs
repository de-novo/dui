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

#[test]
fn window_transfers_native_streams_and_preserves_their_identity() {
    let observed = observe(
        r#"
const r = new ReadableStream();
const w = new WritableStream();
const t = new TransformStream();
const copy = structuredClone([r, w, t, r, w, t], {transfer:[r, w, t]});
return [
  [r.locked, w.locked, t.readable.locked, t.writable.locked],
  [copy[0] instanceof ReadableStream, copy[1] instanceof WritableStream,
    copy[2] instanceof TransformStream],
  [copy[0].locked, copy[1].locked, copy[2].readable.locked, copy[2].writable.locked],
  [r, w, t].map((source, i) => copy[i] !== source && copy[i] === copy[i + 3])
];"#,
    );
    assert_eq!(
        observed,
        json!([
            [true, true, true, true],
            [true, true, true],
            [false, false, false, false],
            [true, true, true]
        ])
    );
}

#[test]
fn mixed_transfers_keep_file_stream_and_buffer_aliases_across_windows() {
    let observed = messages(
        r#"
const frame = frames[0];
const file = new File(["abc"], "part");
const stream = new ReadableStream();
const view = new Uint8Array([23, 42]);
const buffer = view.buffer;
const graph = {file, stream, view, buffer, aliases:[file, stream, buffer]};
const summarize = (d, realm) => [
  d.file instanceof realm.File, d.file.name, d.file.webkitRelativePath,
  d.stream instanceof realm.ReadableStream, d.stream.locked,
  d.view.buffer === d.buffer, d.view[1],
  d.aliases[0] === d.file, d.aliases[1] === d.stream, d.aliases[2] === d.buffer
];
const copy = structuredClone(graph, {transfer:[stream, buffer]});
const first = summarize(copy, window);
frame.onmessage = ({data}) => record([
  first, summarize(data, frame),
  stream.locked, buffer.byteLength, copy.stream.locked, copy.buffer.byteLength,
  data.file !== copy.file, data.stream !== copy.stream
]);
frame.postMessage(copy, "*", [copy.buffer, copy.stream]);"#,
        None,
    );
    let copy = json!([true, "part", "", true, false, true, 42, true, true, true]);
    assert_eq!(observed, json!([copy, copy, true, 0, true, 0, true, true]));
}

#[test]
fn invalid_transfers_leave_other_streams_and_buffers_usable() {
    let observed = observe(
        r#"
const locked = new ReadableStream();
const reader = locked.getReader();
const file = new File([], "part");
const invalid = [
  stream => stream,
  () => file,
  () => Object.create(ReadableStream.prototype),
  () => locked
];
return invalid.map(makeInvalid => {
  const stream = new ReadableStream();
  const bytes = new Uint8Array([37]);
  const buffer = bytes.buffer;
  try {
    structuredClone({file, stream, buffer}, {transfer:[buffer, stream, makeInvalid(stream)]});
    return "accepted";
  } catch (error) {
    return [error.name, stream.locked, buffer.byteLength, bytes[0]];
  }
});"#,
    );
    assert_eq!(
        observed,
        Value::Array(vec![json!(["DataCloneError", false, 1, 37]); 4])
    );
}

#[test]
fn transferred_streams_share_one_receiver_through_keys_cycles_and_causes() {
    let observed = observe(
        r#"
const stream = new ReadableStream();
const file = new File(["hello"], "z");
const m = new Map([[stream, file], [file, stream]]);
const s = new Set([file, stream, m]);
const source = {s,m,file,stream,err:new Error("details",{cause:stream})};
source.cycle=source;
const copy=structuredClone(source, {transfer:[stream]});
const top=new ReadableStream();
const target=structuredClone(top, {transfer:[top]});
return [copy.cycle===copy,copy.s.has(copy.stream),copy.s.has(copy.file),
  copy.m.get(copy.stream)===copy.file,copy.m.get(copy.file)===copy.stream,
  copy.err.cause===copy.stream,copy.file.webkitRelativePath,copy.stream.locked,
  top.locked,target===top,target instanceof ReadableStream,target.locked];"#,
    );
    assert_eq!(
        observed,
        json!([
            true, true, true, true, true, true, "", false, true, false, true, false
        ])
    );
}

#[test]
fn a_getter_can_lock_a_stream_before_commit_but_cannot_detach_other_handles() {
    let observed = observe(
        r#"
const cases = [0,1,2].map(which=>{
  const bytes=new Uint8Array([11]);
  const t=new TransformStream();
  const s=new ReadableStream();
  const file=new File(["x"],"z");
  let count=0;
  const graph={file,t,s,get last(){
    ++count;
    if(which===0)t.readable.getReader();
    if(which===1)t.writable.getWriter();
    return 0;
  }};
  const list=[s, bytes.buffer, t];
  if(which===2)list.push(t.readable);
  try{structuredClone(graph,{transfer:list});return "accepted";}
  catch(error){return [error.name,count,bytes[0],s.locked];}
});
return cases;"#,
    );
    assert_eq!(
        observed,
        Value::Array(vec![json!(["DataCloneError", 1, 11, false]); 3])
    );
}

#[test]
fn native_module_slots_survive_a_graph_with_file_keys_and_replaced_prototypes() {
    let observed = observe(
        r#"
const child = frames[0];
const Module = child.WebAssembly.Module;
const bytes = Uint8Array.of(0,97,115,109,1,0,0,0);
const original = new WebAssembly.Module(bytes);
const file = new File(["A"], "index.wasm");
let touched = 0;
Object.defineProperty(original,"extra",{enumerable:true,get(){++touched;throw "read";}});
Object.setPrototypeOf(original,null);
child.WebAssembly.Module = function PageModule() {};
const result = child.structuredClone(new Map([
 [original,new Set([original,file])],
 [file, {file, m:original, empty:new WebAssembly.Module(bytes)}],
]));
const [m,f] = result.keys();
const record = result.get(f);
const fake = Object.create(WebAssembly.Module.prototype);
fake.value = "kept";
const plain = structuredClone(fake);
return [m !== original, m instanceof Module, record.m === m,
  result.get(m).has(f), record.file === f, f instanceof child.File,
  f.name, f.webkitRelativePath, Module.exports(m).length,
  record.empty instanceof Module, Object.hasOwn(m, "extra"), touched,
  plain.value, plain instanceof WebAssembly.Module];"#,
    );
    assert_eq!(
        observed,
        json!([
            true,
            true,
            true,
            true,
            true,
            true,
            "index.wasm",
            "",
            0,
            true,
            false,
            0,
            "kept",
            false
        ])
    );
}

#[test]
fn memory_and_views_keep_one_shared_store_when_the_host_exposes_it() {
    let observed = observe(
        r#"
const child = frames[0];
const mem = new WebAssembly.Memory({initial:1,maximum:1,shared:true});
const source = new Uint8Array(mem.buffer,6,8);
const d = new DataView(mem.buffer,4,12);
const f = new File([], "offset");
const [memory,view,buffer,again,data,same,file] =
  child.structuredClone([mem,source,mem.buffer,source,d,mem,f]);
view[0]=57;
return [memory !== mem, buffer !== mem.buffer, buffer === memory.buffer, view === again,
    view.buffer === data.buffer, data.buffer === buffer, memory === same,
    view instanceof child.Uint8Array, data instanceof child.DataView,
    memory instanceof child.WebAssembly.Memory, buffer instanceof child.SharedArrayBuffer,
    data.getUint8(2), source[0], view.byteOffset, data.byteLength, file.name];"#,
    );
    assert_eq!(
        observed,
        json!([
            true, true, true, true, true, true, true, true, true, true, true, 57, 57, 6, 12,
            "offset"
        ])
    );
}

#[test]
fn nonshared_memory_is_rejected_before_detaching_transfers_or_reading_properties() {
    let observed = observe(
        r#"
const ordinary = new WebAssembly.Memory({initial:1});
const b = new ArrayBuffer(5);
let touched=false;
Object.defineProperty(ordinary,'extra',{enumerable:true,get(){touched=true;}});
try { structuredClone([b,new File(["A"],"B"),ordinary],{transfer:[b]});return "unexpected success"; }
catch(e) { return [e.name,e instanceof DOMException,b.byteLength,touched]; }"#,
    );
    assert_eq!(observed, json!(["DataCloneError", true, 5, false]));
}

#[test]
fn a_frame_rebuilds_file_lists_from_internal_entries_and_rejects_user_proxies() {
    let observed = observe(
        r#"
const i=document.createElement("input");
i.type="file";
const source=i.files;
let read=0;
function fail(){ read++; throw new Error("trap"); }
for (const key of ["length","item","extra",Symbol.iterator])
  Object.defineProperty(source,key,{enumerable:true,get:fail});
const child=frames[0], List=child.FileList;
delete child.FileList;
const copy=child.structuredClone({source, m:new Map([[source,new Set([source])]])});
const buf=new ArrayBuffer(3), proxy=new Proxy(source,{get:fail,ownKeys:fail,getPrototypeOf:fail});
const errors=[];
for (const fn of [()=>structuredClone(proxy),()=>structuredClone(source,{transfer:[buf,source]})]) {
  try { fn(); errors.push("accepted"); } catch (e) { errors.push(e.name); }
}
return [copy.source instanceof List, copy.source instanceof FileList, copy.source.length,
  copy.source.item(0),Array.from(copy.source).length,copy.m.get(copy.source).has(copy.source),
  errors,buf.byteLength,read];"#,
    );
    assert_eq!(
        observed,
        json!([
            true,
            false,
            0,
            null,
            0,
            true,
            ["DataCloneError", "DataCloneError"],
            3,
            0
        ])
    );
}

#[test]
fn file_lists_round_trip_through_a_worker_with_one_identity_per_graph() {
    let observed = messages(
        r#"
const i=document.createElement("input");
i.type="file";
const w=new Worker("worker.js");
w.onmessage=({data})=>record([data.proof,data.a instanceof FileList,
  data.a!==i.files,data.a===data.b,data.a.length,data.a.item(0)]);
w.postMessage({a:i.files,b:i.files});"#,
        Some(
            r#"
onmessage=({data})=>{
  const result=structuredClone(data);
  postMessage({...result,proof:[data.a instanceof FileList,result.a!==data.a,
    result.a===result.b,result.a.length,result.a.item(0)]});
};"#,
        ),
    );
    assert_eq!(
        observed,
        json!([[true, true, true, 0, null], true, true, true, 0, null])
    );
}

#[test]
fn rejected_handles_never_consume_other_buffers_or_visit_expando_getters() {
    let observed = observe(
        r#"
const W = WebAssembly, child = frames[0];
const tag = new W.Tag({parameters:[]});
const empty = new W.Module(Uint8Array.of(0,97,115,109,1,0,0,0));
const blocked = [new child.WebAssembly.Global({value:"i32"}), new W.Instance(empty),
 new W.Table({element:"externref",initial:0}), tag, new W.Exception(tag,[]),
 new Response(), new Request(location.href), new Headers()];
if (W.Suspending) blocked.push(new W.Suspending(()=>{}));
const results = [];
for (const value of blocked) {
  let n=0;
  const proto=Object.getPrototypeOf(value);
  const record=Object.create(proto);
  for(const target of [value,record]) Object.defineProperty(target,"extra",{
    enumerable:true, get(){ ++n; return "extra"; }
  });
  const b=new ArrayBuffer(5);
  let error="";
  try { structuredClone([b,new File([],"A"),value],{transfer:[b]}); }
  catch(e){error=e.name;}
  const copy=structuredClone(record);
  results.push([error,b.byteLength,n,copy.extra,Object.getPrototypeOf(copy)===Object.prototype]);
}
return results;"#,
    );
    let rows = observed.as_array().expect("one result per live handle");
    assert!(matches!(rows.len(), 8 | 9));
    for row in rows {
        assert_eq!(*row, json!(["DataCloneError", 5, 1, "extra", true]));
    }
}

#[test]
fn native_key_copies_keep_one_opaque_handle_without_reading_properties() {
    let observed = messages(
        r#"
(async()=>{
  const key=await crypto.subtle.importKey("raw",Uint8Array.of(1,2,3,4),
    {name:"HMAC",hash:"SHA-256"},false,["sign"]);
  const file=new File([],"opaque");
  let reads=0;
  Object.defineProperty(key,"extra",{enumerable:true,get(){++reads;throw "read";}});
  const copy=frames[0].structuredClone([key,key,new Map([[key,file]]),file]);
  const plain=Object.create(Object.getPrototypeOf(key));
  plain.field=2;
  const fake=structuredClone(plain);
  record([copy[0]===copy[1],copy[0]!==key,copy[0].type,copy[0].extractable,
    copy[0].usages,copy[2].get(copy[0])===copy[3],copy[3].webkitRelativePath,
    reads,fake.field]);
})();"#,
        None,
    );
    assert_eq!(
        observed,
        json!([true, true, "secret", false, ["sign"], true, "", 0, 2])
    );
}

#[test]
fn iterators_with_own_getters_are_rejected_without_advancing_or_detaching() {
    let observed = observe(
        r#"
const it=[1,2].values();
const outcomes=[];
for(const original of [it, "ab"[Symbol.iterator](), "abc".matchAll(/./g),
  new Intl.Segmenter("en").segment("ab")[Symbol.iterator](),new Intl.Locale("ko")]){
  const copy=Object.create(Object.getPrototypeOf(original));
  for (const value of [original,copy]){
    let reads=0;
    const buf=new ArrayBuffer(5);
    Object.defineProperty(value,"field",{enumerable:true,get(){reads++;return 9}});
    Object.freeze(value);
    let result;
    try{result=structuredClone([buf,value],{transfer:[buf]})[1].field}
    catch(e){result=e.name}
    outcomes.push([reads,buf.byteLength,result,Object.getOwnPropertyNames(value)]);
  }
}
return [outcomes,it.next().value];"#,
    );
    let mut expected = Vec::new();
    for _ in 0..5 {
        expected.push(json!([0, 5, "DataCloneError", ["field"]]));
        expected.push(json!([1, 0, 9, ["field"]]));
    }
    assert_eq!(observed, json!([expected, 1]));
}

#[test]
fn a_cleared_prototype_does_not_make_a_host_handle_serializable() {
    let observed = observe(
        r#"
const values=[new WebAssembly.Global({value:"i32"}),
 new WebAssembly.Table({element:"externref",initial:0}),new Headers(),new Response(),
 new Intl.Locale("ko"),[1,2].values(), "abc".matchAll(/./g)];
const samples=[];
for (const value of values) {
  Object.setPrototypeOf(value,null);
  let calls=0;
  Object.defineProperty(value,"0",{value:321,enumerable:true});
  Object.defineProperty(value,"marker",{enumerable:true,get(){calls++;return "read"}});
  Object.preventExtensions(value);
  const b=new ArrayBuffer(5);
  let result;
  try{structuredClone([b,value],{transfer:[b]});result="accepted";}
  catch(e){result=e.name}
  samples.push([calls,b.byteLength,result]);
}
return samples;"#,
    );
    assert_eq!(observed, json!(vec![json!([0, 5, "DataCloneError"]); 7]));
}

#[test]
fn null_prototype_records_keep_file_aliases_and_observable_getter_order() {
    let observed = observe(
        r#"
const data=Object.create(null), item=new File(["alpha"],"field");
let observations=[];
data.raw=item;
Object.defineProperty(data,"extra",{enumerable:true,get(){
  observations.push(Object.keys(this));return this.raw;
}});
data.alias=data;
Object.freeze(data);
const [copy, file]=structuredClone([data,item]);
return [file===copy.raw, file===copy.extra, copy.alias===copy,file.name,file.webkitRelativePath,observations];"#,
    );
    assert_eq!(
        observed,
        json!([true, true, true, "field", "", [["raw", "extra", "alias"]]])
    );
}

#[test]
fn an_opaque_object_with_a_graph_edge_rejects_before_reading_any_expando() {
    let observed = observe(
        r#"
const child=frames[0];
const it=[1,2].values();
const outcomes=[];
const values=[it,child.Array.of(1,2).keys(),new Uint16Array(2).entries(),
 "ab"[Symbol.iterator](),"abc".matchAll(/./g),new Intl.Locale("en"),
 new WebAssembly.Global({value:"i32"}),new WebAssembly.Table({element:"externref",initial:0}),
 new Response(),new Headers()];
const next=it.next;
for(const [i,value] of values.entries()){
  Object.setPrototypeOf(value,i%2?null:Object.prototype);
  const b=new ArrayBuffer(4);
  let reads=0;
  value.edge={get field(){reads++;return 1;}};
  Object.defineProperty(value,"field",{enumerable:true,get(){reads++;return 1;}});
  Object.freeze(value);
  let error="";
  try{structuredClone([b,value],{transfer:[b]});}
  catch(e){error=e.name;}
  outcomes.push([error,b.byteLength,reads]);
}
return [outcomes,next.call(it).value,Array.prototype.values===Array.prototype[Symbol.iterator],
 Uint8Array.prototype.values===Int8Array.prototype[Symbol.iterator]];"#,
    );
    assert_eq!(
        observed,
        json!([vec![json!(["DataCloneError", 4, 0]); 10], 1, true, true])
    );
}

#[test]
fn getter_only_records_share_the_main_identity_table() {
    let observed = observe(
        r#"
let reads=0;
const item=new File(["data"],"child");
const buffer=new ArrayBuffer(4);
const child={get n(){return ++reads;}};
const a=Object.create(null);
const b=Object.create(Object.getPrototypeOf([1].values()));
for(const record of [a,b]) {
 Object.defineProperties(record,{
   x:{enumerable:true,get(){return child;}},
   f:{enumerable:true,get(){return item;}},
   b:{enumerable:true,get(){return buffer;}}
 });
 Object.freeze(record);
}
const copy=structuredClone([a,b,child,item,buffer],{transfer:[buffer]});
return [copy[0].x===copy[2],copy[1].x===copy[2],reads,copy[2].n,
 copy[0].f===copy[3],copy[1].f===copy[3],copy[3].name,copy[3].webkitRelativePath,
 copy[0].b===copy[4],copy[1].b===copy[4],copy[4].byteLength,buffer.byteLength];"#,
    );
    assert_eq!(
        observed,
        json!([true, true, 1, 1, true, true, "child", "", true, true, 4, 0])
    );
}

#[test]
fn derived_fetch_objects_reject_without_consulting_page_getters() {
    let observed = observe(
        r#"
const request=new Request("https://example.test/file");
const response=new Response();
class MoreHeaders extends Headers {}
const values=[new MoreHeaders(), request,request.clone(),response.clone(),
    Response.error(),Response.json({x:1}),Response.redirect("https://example.test/?next"),
    new Response().headers,new Request("https://example.test/other").headers];
return [Headers.prototype.constructor===Headers, Request.prototype.constructor===Request,
 Response.prototype.constructor===Response, values.map(value=>{
  Object.setPrototypeOf(value,null);
  const b=new ArrayBuffer(4);
  let n=0;
  Object.defineProperty(value,"extra",{enumerable:true,get(){n++;return "read";}});
  value.link={};
  try { structuredClone([b,value],{transfer:[b]});return "accepted"; }
  catch(e){return [e.name,b.byteLength,n];}
 })];"#,
    );
    assert_eq!(
        observed,
        json!([true, true, true, vec![json!(["DataCloneError", 4, 0]); 9]])
    );
}
