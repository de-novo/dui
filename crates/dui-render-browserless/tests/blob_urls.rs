//! File API object URLs observed through the production Renderer port.
use dui_ports::{BrowserlessExecutionJob, Renderer};
use dui_render_browserless::BrowserlessRenderer;
use serde_json::{Value, json};
use std::fs;

#[track_caller]
fn run(script: &str) -> Value {
    let root = tempfile::tempdir().expect("artifact root");
    let html = root.path().join("index.html");
    fs::write(root.path().join("input.bin"), [0, 170, 255]).expect("worker input");
    fs::write(
        &html,
        r#"<!doctype html><body><script src="app.js"></script>"#,
    )
    .expect("document");
    let harness = r#"
const events = window.observed = [];
const record = value => {
  events.push(value);
  const item = document.createElement("output");
  item.textContent = JSON.stringify(value);
  document.body.append(item);
};
const result = promise => promise.then(r => r.text(), e => e.name);
const create = (content, type = "") => URL.createObjectURL(new Blob([content], {type}));
"#;
    fs::write(root.path().join("app.js"), [harness, script].concat()).expect("built script");
    let output = BrowserlessRenderer::new()
        .execute_browserless(&BrowserlessExecutionJob {
            artifact_root: root.path().into(),
            html,
            base_url: "https://dui.invalid/".into(),
            document_scripts: true,
            probe_global: Some("observed".into()),
            state: json!({"environment":{"resources":{
                "blob:https://dui.invalid/absent":{"body":"mock must not answer"}
            }}}),
            ..BrowserlessExecutionJob::default()
        })
        .expect("run application")
        .output;
    assert_eq!(output["completedWithoutFatalError"], true, "{output}");
    assert_eq!(output["errors"], json!([]), "{}", output["errors"]);
    assert_eq!(
        output["uncaughtErrors"],
        json!([]),
        "{}",
        output["uncaughtErrors"]
    );
    output
}

#[track_caller]
fn observe(script: &str, expected: Value) -> Value {
    let output = run(script);
    assert_eq!(output["probe"], expected, "{}", output["network"]);
    output
}

#[test]
fn a_blob_joins_texts_buffers_views_and_blobs_and_gives_page_objects() {
    observe(
        r#"
(async () => {
  const bytes = new Uint8Array([33, 97, 98, 34]);
  const inner = new Blob(["\u00e9"], {type: "Text/Plain"});
  const file = new File([bytes.subarray(1, 3), bytes.buffer, inner, 7], "a.txt", {lastModified: 5});
  record([file.size, file.name, file.lastModified, file.type, inner.type, String(file)]);
  record([await file.text(), await file.slice(-3).text(), file.slice(0, 2, "A/B").type,
    file.slice() instanceof File, file.slice() instanceof Blob]);
  const buffer = await file.arrayBuffer();
  record([buffer instanceof ArrayBuffer, buffer.byteLength, file.text() instanceof Promise]);
  record(await Blob.prototype.text.call({}).catch(error => error instanceof TypeError));
  const errors = [() => new Blob("text"), () => new Blob([], {endings: "other"}), () => new File([])].map(run => { try { run(); } catch (error) { return error instanceof TypeError; } });
  record(errors);
})();"#,
        json!([
            [9, "a.txt", 5, "", "text/plain", "[object File]"],
            ["ab!ab\"\u{e9}7", "\u{e9}7", "a/b", false, true],
            [true, 9, true],
            true,
            [true, true, true]
        ]),
    );
}

#[test]
fn a_file_reader_gives_the_bytes_and_tells_of_each_step() {
    observe(
        r#"
const file = new File(["h\u00e9"], "a.txt", {type: "text/plain"});
const read = (method, ...rest) => new Promise(done => {
  const reader = new FileReader(), heard = [];
  for (const name of ["loadstart", "progress", "load", "loadend"]) {
    reader.addEventListener(name, event => heard.push([name, reader.readyState,
      ...(name === "progress" ? [event.loaded, event.total] : [])]));
  }
  reader.onloadend = () => done([reader.result, heard, reader.error]);
  reader[method](file, ...rest);
  if (reader.readyState !== FileReader.LOADING || reader.result !== null) throw Error("too early");
});
(async () => {
  const [url, heard, error] = await read("readAsDataURL");
  record([url, heard, error]);
  record([(await read("readAsText"))[0], (await read("readAsText", "latin1"))[0],
    (await read("readAsBinaryString"))[0].length]);
  const [buffer] = await read("readAsArrayBuffer");
  record([buffer instanceof ArrayBuffer, [...new Uint8Array(buffer)]]);
  const reader = new FileReader();
  reader.onload = () => record("a load after the end");
  reader.onabort = () => record("abort");
  reader.readAsText(file);
  let error2;
  try { reader.readAsText(file); } catch (thrown) { error2 = thrown.name; }
  reader.abort();
  record([error2, reader.readyState, reader.result]);
})();"#,
        json!([
            [
                "data:text/plain;base64,aMOp",
                [
                    ["loadstart", 1],
                    ["progress", 1, 3, 3],
                    ["load", 2],
                    ["loadend", 2]
                ],
                null
            ],
            ["h\u{e9}", "h\u{c3}\u{a9}", 3],
            [true, [104, 195, 169]],
            "abort",
            ["InvalidStateError", 2, null]
        ]),
    );
}

#[test]
fn file_and_blob_use_platform_slots_and_web_idl_conversion() {
    observe(
        r#"
const file = new File(["abc"], "unused.txt", {type:"TEXT/PLAIN"});
for(const key of ["size","type","text","arrayBuffer"]) {
  Object.defineProperty(file,key,{get(){throw new Error("user accessor");}});
}
for (const key of ["createObjectURL","revokeObjectURL"]) {
  const d = Object.getOwnPropertyDescriptor(URL,key);
  record([d.value.name,d.value.length,d.writable,d.configurable,d.enumerable,d.value instanceof Function]);
}
const Native = TypeError;
window.TypeError = function Changed() {};
const failures = [() => URL.createObjectURL(), () => URL.createObjectURL(null),
  () => URL.createObjectURL(Object.create(Blob.prototype)),
  () => URL.createObjectURL(new Proxy(file,{})), () => URL.revokeObjectURL(), () => URL.revokeObjectURL(Symbol())];
record(failures.every(fn => { try { fn(); } catch(e) { return e instanceof Native; } }));
window.TypeError = Native;
const first = URL.createObjectURL.call(null,file);
const second = URL.createObjectURL(file);
record([first !== second, new URL(first).origin, first.startsWith("blob:https://dui.invalid/")]);
let calls = 0;
const out = URL.revokeObjectURL({ toString() { calls++; return first; } });
record([out === undefined, URL.revokeObjectURL(first) === undefined, calls]);
const sentinel = {};
try { URL.revokeObjectURL({toString(){throw sentinel}}); }
catch(error) { record(error === sentinel); }
for (const invalid of ["",null,undefined,"https://[","data:hello","blob:null/x"]) URL.revokeObjectURL(invalid);
Promise.all([result(fetch(first)),result(fetch(second))]).then(record);"#,
        json!([
            ["createObjectURL", 1, true, true, true, true],
            ["revokeObjectURL", 1, true, true, true, true],
            true,
            [true, "https://dui.invalid", true],
            [true, true, 1],
            true,
            ["TypeError", "abc"]
        ]),
    );
}

#[test]
fn parsed_requests_clones_and_started_fetches_retain_the_original_entry() {
    let output = observe(
        r##"
(async()=>{
  const u = create("before", "Text/Plain");
  const address = new URL(u+"#fragment");
  const request = new Request(address);
  URL.revokeObjectURL(address);
  URL.revokeObjectURL(u+"?q");
  const direct = fetch(u);
  const ongoing = fetch(request);
  const fresh = new Request(u);
  URL.revokeObjectURL(u);
  record([request.url === address.href, await result(direct),await result(ongoing),
    await result(fetch(fresh)),await result(fetch(request.clone())),
    await result(fetch(new Request(request))),await result(fetch(u)),
    await result(fetch(new Request(u))),await result(fetch(address))]);
  const response = await fetch(request);
  const copy = response.clone();
  const blob = await copy.blob();
  record([response.type,response.url===u,response.redirected,response.status,response.statusText,
    [...response.headers],blob instanceof Blob,blob.type,await blob.text(),copy.url===u,
    await response.text(),response.bodyUsed]);
  try { response.headers.set("content-type","x"); } catch(e) {record(e instanceof TypeError);}
})();"##,
        json!([
            [
                true,
                "before",
                "before",
                "before",
                "before",
                "before",
                "TypeError",
                "TypeError",
                "TypeError"
            ],
            [
                "basic",
                true,
                false,
                200,
                "OK",
                [["content-length", "6"], ["content-type", "text/plain"]],
                true,
                "text/plain",
                "before",
                true,
                "before",
                true
            ],
            true
        ]),
    );
    let net = &output["network"];
    assert_eq!(net["pending"], json!([]));
    assert_eq!(net["failed"].as_array().expect("failures").len(), 3);
    assert_eq!(net["answered"][1]["source"], "blob");
    assert_eq!(net["answered"][1]["bytes"], 6);
    assert_eq!(net["answered"][1]["status"], 200);
    assert!(net["answered"][1].get("file").is_none());
}

#[test]
fn single_ranges_select_bytes_with_the_original_type_and_full_length() {
    let output = observe(
        r#"
(async()=>{
  const a = new Uint8Array([0,255,1,2,3]);
  const u = create(a,"application/OCTET-STREAM");
  a.fill(9);
  const original = new Request(u,{headers:{range:"bytes=1-3"}});
  const first = await fetch(original);
  const partial = await first.clone().bytes();
  record([first.status,first.statusText,first.headers.get("content-range"),first.headers.get("content-length"),
    first.headers.get("content-type"),partial instanceof Uint8Array,[...partial]]);
  const tail = await fetch(original,{headers:[["rAnGe","bytes=-2"]]});
  const data = await tail.arrayBuffer();
  record([data instanceof ArrayBuffer,[...new Uint8Array(data)],tail.headers.get("content-range")]);
  record(await result(fetch(create("word"),{headers:{range:"bytes=2-99"}})));
  const empty = await fetch(create("", "broken"));
  record([empty.headers.get("content-type"),empty.headers.get("content-length"),await empty.text()]);
  for(const range of ["items=0-1","bytes=5-","bytes=2-0","bytes=1-2,3-4","bytes=-"]) {
    record(await result(fetch(u,{headers:{range}})));
  }
})();"#,
        json!([
            [
                206,
                "Partial Content",
                "bytes 1-3/5",
                "3",
                "application/octet-stream",
                true,
                [255, 1, 2]
            ],
            [true, [2, 3], "bytes 3-4/5"],
            "rd",
            ["", "0", ""],
            "TypeError",
            "TypeError",
            "TypeError",
            "TypeError",
            "TypeError"
        ]),
    );
    assert_eq!(output["network"]["answered"][1]["status"], 206);
    assert_eq!(output["network"]["answered"][1]["bytes"], 3);
}

#[test]
fn request_members_are_converted_once_in_web_idl_order() {
    observe(
        r#"
const url = create("member");
const calls = [];
const value = label => ({ toString() { calls.push("convert " + label); return label; } });
const fields = {
  cache: value("default"), headers: [["Range", value("bytes=1-")]],
  method: value("GET"), priority: value("low")
};
const init = new Proxy(fields, {get(target,name) {
  calls.push(String(name)); return target[name];
}});
const req = new Request(url, init);
record([req.method, req.headers.get("Range"), calls]);
for (const [key,bad] of [["cache","bad"],["method","\u0100"],["priority","LOW"]]) {
  let reads = 0;
  try { new Request(url, {[key]:bad, get signal() {reads++;}}); record("accepted"); }
  catch (e) { record([e instanceof TypeError, reads]); }
}
const marker = new TypeError("application");
try { new Request(url, {get headers() { throw marker; }}); }
catch(e) { record(e === marker); }
"#,
        json!([
            [
                "GET",
                "bytes=1-",
                [
                    "body",
                    "cache",
                    "convert default",
                    "credentials",
                    "duplex",
                    "headers",
                    "convert bytes=1-",
                    "integrity",
                    "keepalive",
                    "method",
                    "convert GET",
                    "mode",
                    "priority",
                    "convert low",
                    "redirect",
                    "referrer",
                    "referrerPolicy",
                    "signal",
                    "window"
                ]
            ],
            [true, 0],
            [true, 0],
            [true, 0],
            true
        ]),
    );
}

#[test]
fn request_conversion_observes_accessors_once_before_acquiring_the_url() {
    let output = observe(
        r#"
(async()=>{
  const url = create("ok");
  const calls=[];
  const input = {toString(){calls.push("url");return url}};
  const init = Object.create({
    get headers(){calls.push("headers");return [["Range","bytes=0-0"]]},
    get method(){calls.push("method");return "gEt"},
    get signal(){calls.push("signal");return undefined}
  });
  record(await result(fetch(input,init)));
  record([...calls]);
  const request=new Request(url);
  for(const method of ["HEAD","POST","put"])record(await result(fetch(request,{method})));
  const before = await result(fetch(url,{get method(){URL.revokeObjectURL(url);return "GET";}}));
  const after = await result(fetch(request,{get headers(){URL.revokeObjectURL(url);return {}}}));
  record([before,after]);
  const sentinel = {};
  try { await fetch(input,{get headers(){throw sentinel;}}); } catch(e) {record(e===sentinel);}
  try { await fetch(request,{method:"GET",body:"bad"}); } catch(e) {record(e instanceof TypeError);}
})();"#,
        json!([
            "o",
            ["url", "headers", "method", "signal"],
            "TypeError",
            "TypeError",
            "TypeError",
            ["TypeError", "ok"],
            true,
            true
        ]),
    );
    assert_eq!(
        output["network"]["failed"]
            .as_array()
            .expect("errors")
            .len(),
        4
    );
    assert_eq!(output["network"]["pending"], json!([]));
}

#[test]
fn abort_preserves_the_reason_before_dispatch_and_while_the_response_is_unread() {
    let output = observe(
        r#"
(async()=>{
  const address = create("cancel");
  const reason = {cancelled:true};
  const early = new AbortController();
  early.abort(reason);
  const reasonOf = p => p.then(()=>false, error=>error===reason);
  record(await reasonOf(fetch(address, {signal:early.signal})));
  const mid = new AbortController();
  const pending = fetch(new Request(address, {signal:mid.signal}));
  mid.abort(reason);
  record(await reasonOf(pending));
  const late = new AbortController();
  const response = await fetch(address, {signal:late.signal});
  late.abort(reason);
  record(await reasonOf(response.text()));
})();"#,
        json!([true, true, true]),
    );
    assert_eq!(output["network"]["pending"], json!([]));
    assert_eq!(output["network"]["failed"], json!([]));
}

#[test]
fn inherited_frames_share_reads_and_revocation_but_not_owner_lifetimes() {
    observe(
        r#"
(async()=>{
  const frame = document.body.appendChild(document.createElement("iframe"));
  const view = frame.contentWindow;
  const page = create("page");
  const own = view.URL.createObjectURL(new Blob(["frame"]));
  const retained = new Request(own);
  record([own.startsWith("blob:https://dui.invalid/"),await result(view.fetch(page)),await result(fetch(own))]);
  view.URL.revokeObjectURL(page);
  record(await result(fetch(page)));
  const ongoing = fetch(own);
  frame.remove();
  record([await result(ongoing), await result(fetch(own)), await result(fetch(retained))]);
  try { view.URL.createObjectURL(new Blob()); } catch(e) {record(e.name);}
})();"#,
        json!([
            [true, "page", "frame"],
            "TypeError",
            ["frame", "TypeError", "frame"],
            "InvalidStateError"
        ]),
    );
}

#[test]
fn distinct_and_opaque_storage_keys_block_lookup_revoke_and_borrowed_requests() {
    observe(
        r#"
(async()=>{
  const child = url => {
    const frame = document.createElement("iframe");
    if(url) frame.src=url;
    else frame.setAttribute("sandbox","allow-scripts");
    return document.body.appendChild(frame).contentWindow;
  };
  const foreign = child("https://other.invalid/");
  const one = child(null);
  const two = child(null);
  const address = create("own");
  const copy = new Request(address);
  const a = one.URL.createObjectURL(new one.Blob(["one"]));
  const b = foreign.URL.createObjectURL(new Blob(["other"]));
  record([a.startsWith("blob:null/"), b.startsWith("blob:https://other.invalid/")]);
  foreign.origin = location.origin;
  foreign.URL.revokeObjectURL(address);
  two.URL.revokeObjectURL(a);
  record([await result(fetch(address)),await result(foreign.fetch(address)),
    await result(foreign.fetch(copy)),await result(fetch(b)),await result(foreign.fetch(b)),
    await result(one.fetch(a)),await result(two.fetch(a)),await result(fetch(a))]);
  try {await foreign.fetch(address);} catch(e){record(e.constructor===foreign.TypeError);}
})();"#,
        json!([
            [true, true],
            [
                "own",
                "TypeError",
                "TypeError",
                "TypeError",
                "other",
                "one",
                "TypeError",
                "TypeError"
            ],
            true
        ]),
    );
}

#[test]
fn fresh_jobs_have_no_registered_names_and_creation_never_advances_app_randomness() {
    let baseline = run("record([Math.random(),crypto.randomUUID(),Math.random()]);");
    let first = run(
        "const u=create('old'); record([Math.random(),crypto.randomUUID(),Math.random()]);record(u);",
    );
    assert_eq!(first["probe"][0], baseline["probe"][0]);
    assert_eq!(
        first["determinism"]["randomReads"],
        baseline["determinism"]["randomReads"]
    );
    let name = &first["probe"][1];
    let next = run(&format!(
        r#"
const old = new Request({name});
const current = create("new");
record(current);
Promise.all([result(fetch(old)),result(fetch(current))]).then(record);"#
    ));
    assert_eq!(next["probe"][0], *name);
    assert_eq!(next["probe"][1], json!(["TypeError", "new"]));
    assert_eq!(
        next["network"]["failed"]
            .as_array()
            .expect("old name")
            .len(),
        1
    );
}

#[test]
fn blob_urls_never_fall_through_to_declared_artifacts_or_unsupported_consumers() {
    let output = observe(
        r#"
(async()=>{
  const url="blob:https://dui.invalid/absent";
  record(await result(fetch(url)));
  record(await result(fetch("blob:nodedata:unavailable")));
  const image = new Image();
  image.src = url;
  document.body.append(image);
  const xhr = new XMLHttpRequest();
  xhr.open("GET",url);
  xhr.onload=()=>record("no mock response");
  xhr.send();
})();"#,
        json!(["TypeError", "TypeError"]),
    );
    let net = &output["network"];
    assert_eq!(net["answered"].as_array().expect("app only").len(), 1);
    assert_eq!(net["failed"].as_array().expect("errors").len(), 2);
    for consumer in ["images", "XMLHttpRequest"] {
        assert!(
            net["pending"]
                .as_array()
                .expect("unavailable")
                .iter()
                .any(|fact| fact["reason"]
                    .as_str()
                    .is_some_and(|r| r.contains(consumer))),
            "{net}"
        );
    }
}

#[test]
fn budgets_cover_repeated_issuance_and_reads_after_revoke() {
    let output = observe(
        r#"
(async()=>{
  const block=new Blob([new Uint8Array(1024*1024)]);
  let request;
  for (let i=0;i<8;i++) {
    const name=URL.createObjectURL(block);
    request=new Request(name);
    URL.revokeObjectURL(name);
  }
  try {create("too much");} catch(e){record(e.name);}
  for(let i=0;i<8;i++)await fetch(request);
  const controller = new AbortController();
  fetch(request,{signal:controller.signal}).catch(e=>record(e.name));
  setTimeout(()=>controller.abort(),1);
  record(await result(fetch(create(""))));
})();"#,
        json!(["QuotaExceededError", ""]),
    );
    assert_eq!(
        output["missingBrowserApis"],
        json!(["URL.createObjectURL budget", "blob response byte limit"])
    );
    assert_eq!(
        output["network"]["pending"][0]["reason"],
        "blob response byte limit"
    );
}

#[path = "blob_urls/requests.rs"]
mod requests;

#[path = "blob_urls/workers.rs"]
mod workers;

#[test]
fn header_guards_survive_request_and_response_clones_and_empty_byob_reads_finish() {
    observe(
        r#"
(async()=>{
  const name = create("range");
  const req = new Request(name,{mode:"no-cors",headers:{range:"bytes=2-"}});
  const copy = req.clone();
  copy.headers.set("Range","bytes=3-");
  const reply=await fetch(copy);
  const response=reply.clone();
  try { Headers.prototype.delete.call(response.headers,"content-type"); }
  catch(error){record(error instanceof TypeError);}
  record([req.headers.get("Range"),copy.headers.get("Range"),response.status,await response.text()]);
  const reader=(await fetch(create(""))).body.getReader({mode:"byob"});
  const result=await reader.read(new Uint8Array(4));
  record([result.done,result.value.byteLength]);
})();"#,
        json!([true, [null, null, 200, "range"], [true, 0]]),
    );
}

#[test]
fn frame_sandbox_and_cleanup_do_not_depend_on_mutable_attributes_or_close() {
    observe(
        r#"
(async()=>{
  const frame=document.createElement("iframe");
  frame.setAttribute("sandbox","allow-scripts");
  document.body.append(frame);
  const local = frame.contentWindow;
  frame.removeAttribute("sandbox");
  const address = local.URL.createObjectURL(new Blob(["opaque"]));
  record([address.startsWith("blob:null/"),await result(fetch(address)),await result(local.fetch(address))]);
  const owner=document.body.appendChild(document.createElement("iframe"));
  owner.contentWindow.close = () => {};
  const own = owner.contentWindow.URL.createObjectURL(new Blob(["owner"]));
  const retained = new Request(own);
  owner.remove();
  record([await result(fetch(own)),await result(fetch(retained))]);
})();"#,
        json!([[true, "TypeError", "opaque"], ["TypeError", "owner"]]),
    );
}

#[cfg(rust_dom)]
#[test]
fn xhr_reads_registered_blob_bytes_without_consulting_other_sources() {
    let output = observe(
        r#"
const url = create("hello", "text/plain");
const sync = new XMLHttpRequest();
sync.open("GET", url + '#fragment', false);
sync.send();
record([sync.status, sync.statusText, sync.responseText, sync.responseURL === url,
  sync.getResponseHeader("Content-Type"), sync.getResponseHeader("Content-Length")]);
const async = new XMLHttpRequest();
async.open("GET", url);
async.responseType = "arraybuffer";
async.setRequestHeader("Range", "bytes=1-3");
async.onload = () => record([async.status, async.statusText,
  async.getResponseHeader("Content-Range"), [...new Uint8Array(async.response)]]);
async.send();
URL.revokeObjectURL(url);
record("sent");
"#,
        json!([
            [200, "OK", "hello", true, "text/plain", "5"],
            "sent",
            [206, "Partial Content", "bytes 1-3/5", [101, 108, 108]]
        ]),
    );
    let net = &output["network"];
    assert_eq!(net["pending"], json!([]));
    assert_eq!(net["failed"], json!([]));
    let answers = net["answered"]
        .as_array()
        .expect("script and two local reads");
    assert_eq!(answers.len(), 3);
    for answer in &answers[1..] {
        assert_eq!(answer["type"], "XMLHttpRequest");
        assert_eq!(answer["source"], "blob");
    }
}

#[cfg(rust_dom)]
#[test]
fn xhr_does_not_reopen_a_revoked_blob_or_reuse_a_previous_read() {
    let output = observe(
        r#"
const url = create("held");
const xhr = new XMLHttpRequest();
xhr.open("GET", url, false);
URL.revokeObjectURL(url);
xhr.send();
record(xhr.responseText);
xhr.open("GET", url, false);
try { xhr.send(); } catch (error) { record(error.name); }
xhr.open("GET", url + '#fragment');
xhr.onload = () => record("unexpected");
xhr.onerror = () => record(["error", xhr.readyState, xhr.status, xhr.responseText]);
xhr.onloadend = () => record(["end", xhr.readyState, xhr.status]);
xhr.send();
record([xhr.readyState, xhr.status, xhr.responseText]);
"#,
        json!([
            "held",
            "NetworkError",
            [1, 0, ""],
            ["error", 4, 0, ""],
            ["end", 4, 0]
        ]),
    );
    let net = &output["network"];
    assert_eq!(
        net["answered"].as_array().expect("script and read").len(),
        2
    );
    assert_eq!(net["pending"], json!([]));
    let failed = net["failed"].as_array().expect("revoked reads");
    assert_eq!(failed.len(), 2);
    assert!(failed.iter().all(|entry| entry["source"] == "blob"
        && entry["type"] == "XMLHttpRequest"
        && entry["reason"] == "revoked blob URL"));
}

#[cfg(rust_dom)]
#[test]
fn xhr_blob_rejects_invalid_methods_and_ranges_and_resets_headers() {
    let output = observe(
        r#"
const url = create("abc");
const xhr = new XMLHttpRequest();
for (const [method, ranges] of [["POST", []], ["GET", ["bytes=4-"]], ["GET", ["bytes=0-0", "bytes=2-2"]]]) {
  xhr.open(method, url, false);
  for (const range of ranges) xhr.setRequestHeader("rAnGe", range);
  try { xhr.send(); } catch (error) { record(error.name); }
}
xhr.open("GET", url, false);
xhr.send();
record([xhr.status, xhr.responseText]);
"#,
        json!(["NetworkError", "NetworkError", "NetworkError", [200, "abc"]]),
    );
    let failed = output["network"]["failed"]
        .as_array()
        .expect("rejected reads");
    assert_eq!(failed.len(), 3);
    assert!(failed.iter().all(|fact| fact["source"] == "blob"));
    assert_eq!(output["network"]["pending"], json!([]));
}

#[cfg(not(rust_dom))]
#[test]
fn default_xhr_still_leaves_registered_blob_reads_unavailable() {
    let output = observe(
        r#"
const url = create("held");
const xhr = new XMLHttpRequest();
xhr.open("GET", url, false);
try { xhr.send(); } catch (error) { record(error.name); }
xhr.open("GET", url);
xhr.onload = () => record("unexpected");
xhr.send();
record([xhr.readyState, xhr.status, xhr.responseText]);
URL.revokeObjectURL(url);
"#,
        json!(["NetworkError", [1, 0, ""]]),
    );
    let net = &output["network"];
    assert_eq!(net["answered"].as_array().expect("script only").len(), 1);
    assert_eq!(net["pending"].as_array().expect("unavailable").len(), 2);
}

#[cfg(rust_dom)]
#[test]
fn revoked_xhr_stops_recording_at_the_blob_read_limit() {
    let output = observe(
        r#"
const url = create("revoked");
URL.revokeObjectURL(url);
const xhr = new XMLHttpRequest();
let count = 0;
for (let i = 0; i < 4100; i++) {
  xhr.open("GET", url, false);
  try { xhr.send(); } catch (error) { if (error.name === "NetworkError") count++; }
}
record(count);
"#,
        json!([4100]),
    );
    let net = &output["network"];
    assert_eq!(net["answered"].as_array().expect("script").len(), 1);
    assert_eq!(net["failed"].as_array().expect("rejections").len(), 4096);
    assert_eq!(net["pending"].as_array().expect("limit").len(), 1);
    assert_eq!(net["pending"][0]["reason"], "blob request count limit");
}

#[cfg(rust_dom)]
#[test]
fn document_blob_imports_and_inserted_scripts_only_read_the_local_registry() {
    let output = observe(
        r#"
(async () => {
  const url = (text, type = "text/javascript") => URL.createObjectURL(new Blob([text], {type}));
  const child = url("export default 19");
  const parent = url("import n from '" + child + "'; export default n+1; export const here=import.meta.url");
  const mod = await import(parent);
  URL.revokeObjectURL(parent);
  record([mod.default, mod.here === parent, await import(parent) === mod]);
  const dead = url("globalThis.bad = true");
  URL.revokeObjectURL(dead);
  for (const src of [dead, url("globalThis.bad = true", "text/plain"), url("import './other.js'")]) {
    try { await import(src); record("unexpected"); } catch { record(!!globalThis.bad); }
  }
  for (const [src, type] of [[dead, ""], [url("globalThis.bad = true", "image/png"), ""],
      [url("globalThis.answer = 31"), "module"], [url("globalThis.answer++"), ""]]) {
    const script = document.createElement("script");
    script.src = src;
    script.type = type;
    script.onload = () => record(["load", globalThis.answer]);
    script.onerror = () => record(["error", !!globalThis.bad]);
    document.body.append(script);
  }
})();
"#,
        json!([
            [20, true, true],
            false,
            false,
            false,
            ["error", false],
            ["error", false],
            ["load", 31],
            ["load", 32]
        ]),
    );
    let net = &output["network"];
    assert_eq!(net["pending"], json!([]));
    let answers = net["answered"].as_array().expect("local answers");
    assert_eq!(answers.len(), 6);
    assert!(
        answers[1..]
            .iter()
            .all(|fact| fact["source"] == "blob" && fact["sha256"].is_string())
    );
    let failed = net["failed"].as_array().expect("rejected names and types");
    assert_eq!(failed.len(), 4);
    assert!(failed.iter().all(|fact| fact["source"] == "blob"));
}

#[test]
fn file_slices_supply_the_same_visible_bytes_to_stream_and_fetch() {
    let output = observe(
        r#"
(async () => {
  const file = new File([new Uint8Array([0,255,2,3,4,5])], "ß.bin", {type:"APPLICATION/OCTET-STREAM"});
  const slice = file.slice(1,-1,"TEXT/PLAIN").slice(1,3,"text/csv");
  const streamed = await new Response(slice.stream()).arrayBuffer();
  const response = await fetch(URL.createObjectURL(slice));
  record([file.name,file.type,file.size,slice.type,slice.size,[...new Uint8Array(streamed)],
          response.headers.get("content-type"),[...new Uint8Array(await response.arrayBuffer())]]);
})();
"#,
        json!([[
            "ß.bin",
            "application/octet-stream",
            6,
            "text/csv",
            2,
            [2, 3],
            "text/csv",
            [2, 3]
        ]]),
    );
    let net = &output["network"];
    assert_eq!(
        net["answered"].as_array().expect("script and fetch").len(),
        2
    );
    assert_eq!(net["answered"][1]["source"], "blob");
    assert_eq!(net["answered"][1]["bytes"], 2);
    assert_eq!(net["pending"], json!([]));
    assert_eq!(net["failed"], json!([]));
}
