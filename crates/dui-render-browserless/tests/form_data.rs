//! Exercise FormData construction through the bundled Window worker.
mod support;

use dui_ports::{BrowserlessExecutionJob, Renderer};
use dui_render_browserless::BrowserlessRenderer;
use serde_json::json;
use std::fs;
use support::observe;

#[test]
fn copy_the_edited_list_after_synchronous_dispatch_preserving_files() {
    let observed = observe(
        r#"
const form = document.createElement("form");
form.innerHTML = '<input name=a value=one><input disabled name=drop value=disabled>' +
  '<input name=a value=two><input name=b value=B><input name=drop value=enabled>' +
  '<input type=file name=empty><button name=send value=yes>go</button>';
const file = new File(["contents"], "test.txt", {type:"text/plain"});
const calls = [];
let live, empty;
form.addEventListener("formdata", e => {
  live = e.formData;
  empty = live.get("empty");
  calls.push([live.getAll("a"), live.getAll("drop"), live.get("send"), empty.name, empty.size]);
  live.set("b", "edited");
  live.delete("drop");
  live.append("a", "three");
  live.append("f", file);
  form.firstChild.value = "late";
});
form.addEventListener("formdata", e => {
  calls.push([e.formData === live, live.get("b"), live.has("drop"), live.get("f") === file]);
  e.formData.append("line\nbreak", "value\rhere");
});
const result = new FormData(form, form.lastChild);
const before = [result !== live, result.get("empty") === empty, result.get("f") === file,
  Array.from(result.keys()), result.getAll("a"), result.get("b"), result.get("line\nbreak")];
live.set("a", "live");
live.delete("f");
live.append("only-live", "1");
result.set("b", "result");
result.delete("empty");
result.append("only-result", "2");
return [calls, before, result.getAll("a"), result.has("f"), result.has("only-live"),
  live.get("b"), live.has("empty"), live.has("only-result")];"#,
    );
    assert_eq!(
        observed,
        json!([
            [
                [["one", "two"], ["enabled"], "yes", "", 0],
                [true, "edited", false, true]
            ],
            [
                true,
                true,
                true,
                ["a", "a", "b", "empty", "send", "a", "f", "line\nbreak"],
                ["one", "two", "three"],
                "edited",
                "value\rhere"
            ],
            ["one", "two", "three"],
            true,
            false,
            "edited",
            true,
            false
        ])
    );
}

#[test]
fn an_empty_file_field_stands_in_its_form_as_one_empty_file() {
    let observed = observe(
        r#"
const form = document.createElement("form");
form.innerHTML = '<input name=title value=Notes><input type=file name=picture><input name=picture value=old>';
const data = new FormData(form);
const file = data.get("picture");
return [[...data.keys()], [...data].map(([name, value]) => name + ":" + typeof value),
  file instanceof File, file.name, file.size, file.type, file.lastModified === Date.now(),
  data.get("picture") === file, data.getAll("picture").indexOf(file), data.getAll("picture")[1],
  Object.fromEntries(data).title, data.getAll("none").length];"#,
    );
    assert_eq!(
        observed,
        json!([
            ["title", "picture", "picture"],
            ["title:string", "picture:object", "picture:string"],
            true,
            "",
            0,
            "application/octet-stream",
            true,
            true,
            0,
            "old",
            "Notes",
            0
        ])
    );
}

#[test]
fn a_blob_becomes_a_file_in_a_form_and_a_file_stays_itself() {
    let observed = observe(
        r#"
const data = new FormData();
const blob = new Blob(["abc"], {type: "text/plain"});
const file = new File(["d"], "own.txt", {lastModified: 5});
data.append("part", blob);
data.append("part", blob, "named.txt");
data.append("part", file);
data.set("other", file, "new.txt");
const all = data.getAll("part");
const refused = run => { try { run(); return "accepted"; } catch (error) { return error.constructor === TypeError; } };
return [all.map(one => [one instanceof File, one.name, one.size, one.type]), all[2] === file,
  data.get("part") === all[0], data.get("other").name, data.get("other") === file,
  refused(() => data.append("text", "value", "name.txt"))];"#,
    );
    assert_eq!(
        observed,
        json!([
            [
                [true, "blob", 3, "text/plain"],
                [true, "named.txt", 3, "text/plain"],
                [true, "own.txt", 1, ""]
            ],
            true,
            true,
            "new.txt",
            false,
            true
        ])
    );
}

#[test]
fn fire_a_trusted_bubbling_event_and_respect_shadow_boundaries() {
    let observed = observe(
        r#"
const form = document.createElement("form");
document.body.append(form);
const calls = [];
let original;
function listen(e) {
  original ??= e;
  e.preventDefault();
  calls.push([this === e.currentTarget, e.target === form, original === e, e.eventPhase]);
}
window.addEventListener("formdata", listen, true);
document.addEventListener("formdata", listen, true);
form.addEventListener("formdata", listen);
document.onformdata = listen;
window.onformdata = listen;
new FormData(form);
const event = [original instanceof Event, original instanceof FormDataEvent, original.type,
  original.isTrusted, original.bubbles, original.cancelable, original.composed,
  original.defaultPrevented, original.target === form, original.currentTarget, original.eventPhase];
const host = document.createElement("div");
document.body.append(host);
const shadow = host.attachShadow({mode:"open"});
shadow.append(form);
form.removeEventListener("formdata", listen);
shadow.addEventListener("formdata", e => calls.push(["shadow", e.target === form]));
new FormData(form);
return [event, calls];"#,
    );
    assert_eq!(
        observed,
        json!([
            [
                true, true, "formdata", true, true, false, false, false, true, null, 0
            ],
            [
                [true, true, true, 1],
                [true, true, true, 1],
                [true, true, true, 2],
                [true, true, true, 3],
                [true, true, true, 3],
                ["shadow", true]
            ]
        ])
    );
}

#[test]
fn guard_each_form_across_windows_after_validating_its_submitter() {
    let observed = observe(
        r#"
const a = document.createElement("form"), b = document.createElement("form");
a.innerHTML = "<input name=q><button name=go value=A></button>";
b.innerHTML = "<button name=go value=B></button>";
const other = frames[0], trace = [];
function attempt(page, form, submitter) {
  try { return new page.FormData(form, submitter).get("go"); }
  catch (e) { return [e.name, e.constructor === (e.name === "TypeError" ? page.TypeError : page.DOMException)]; }
}
a.addEventListener("formdata", () => {
  trace.push(attempt(window, a, a.firstChild), attempt(other, a, b.firstChild),
    attempt(window, a), attempt(other, a, a.lastChild), attempt(other, b, b.firstChild));
}, {once:true});
b.onformdata = e => {
  trace.push(attempt(window, a), attempt(window, b), e.formData.get("go"));
  e.formData.set("go", "nested");
};
return [attempt(window, a, a.lastChild), trace, attempt(other, a, a.lastChild)];"#,
    );
    let busy = json!(["InvalidStateError", true]);
    assert_eq!(
        observed,
        json!([
            "A",
            [
                busy,
                busy,
                "B",
                ["TypeError", true],
                ["NotFoundError", true],
                busy,
                busy,
                "nested"
            ],
            "A"
        ])
    );
}

#[test]
fn validate_native_arguments_and_select_only_the_real_submitter() {
    let observed = observe(
        r#"
const form = document.createElement("form");
form.id = "owner";
form.innerHTML = '<input type=image name=pic><button name=b value=auto></button>' +
  '<button type=submit disabled name=skip value=yes></button><button commandfor=x></button>' +
  '<button command=show type=submit name=cmd value=explicit></button><input name=text>';
const outside = document.createElement("input");
outside.type = "submit"; outside.name = "external"; outside.value = "first";
outside.setAttribute("form","owner");
document.body.append(outside, form);
const [image, button, disabled, command, explicit, text] = form.children;
const fake = Object.create(HTMLFormElement.prototype);
const wrong = document.createElement("button");
const revoked = Proxy.revocable(form, {}); revoked.revoke();
let fired = 0;
form.onformdata = () => ++fired;
const read = args => {
  try { return [...new FormData(...args)]; }
  catch (e) { return e.name; }
};
const blank = [[], [undefined], [undefined, null], [undefined, text], [undefined, {}]].map(read);
const errors = [[null], [fake], [new Proxy(form,{})], [revoked.proxy], [form, new Proxy(button,{})],
  [form, {}], [form, text], [form, wrong], [form, command]].map(read);
Object.defineProperties(button, {type:{value:"button"}, form:{value:null}});
Object.defineProperties(text, {type:{value:"submit"}, form:{value:form}});
const valid = [null, button, disabled, explicit, image, outside, text].map(x => read([form, x]));
return [blank, errors, valid, fired];"#,
    );
    assert_eq!(
        observed,
        json!([
            [[], [], [], [], "TypeError"],
            [
                "TypeError",
                "TypeError",
                "TypeError",
                "TypeError",
                "TypeError",
                "TypeError",
                "TypeError",
                "NotFoundError",
                "TypeError"
            ],
            [
                [["text", ""]],
                [["b", "auto"], ["text", ""]],
                [["text", ""]],
                [["cmd", "explicit"], ["text", ""]],
                [["pic.x", "0"], ["pic.y", "0"], ["text", ""]],
                [["external", "first"], ["text", ""]],
                "TypeError"
            ],
            6
        ])
    );
}

#[test]
fn synthetic_event_converts_in_web_idl_order_and_retains_the_given_object() {
    let observed = observe(
        r#"
const log = [], marker = {};
const data = new frames[0].FormData();
const type = {[Symbol.toPrimitive](hint) { log.push(hint); return "build"; }};
const init = Object.create({
  get formData() {log.push("formData"); return data;},
  get composed() {log.push("composed"); return [];},
  get cancelable() {log.push("cancelable"); return "";},
  get bubbles() {log.push("bubbles"); return 1;}
});
class Custom extends FormDataEvent {}
const e = new Custom(type, init);
e.formData.append("item", "shared");
const called = [e.type, e.bubbles, e.cancelable, e.composed, e.isTrusted, e instanceof Custom,
  e instanceof FormDataEvent, e instanceof Event, e.formData === data, data.get("item")];
const badType = {toString(){throw marker;}};
const badInit = {get bubbles(){throw marker;}};
const invalid = [
  () => FormDataEvent(type,init), () => new FormDataEvent(), () => new FormDataEvent(badType),
  () => new FormDataEvent(badType, null), () => new FormDataEvent(Symbol(), badInit),
  () => new FormDataEvent("x", badInit),
  ...[null, undefined, 1, {}, {formData:null}, {formData:undefined}, {formData:{}},
      {formData:Object.create(data)}, {formData:new Proxy(data,{})}].map(dict =>
    () => new FormDataEvent("x", dict))
].map(run => {try {run(); return "accepted";} catch (x) {return x === marker ? "marker" : x.constructor.name;}});
const plain = new FormDataEvent("x", {formData:data});
return [log, called, invalid, [plain.bubbles, plain.cancelable, plain.composed, plain.isTrusted]];"#,
    );
    assert_eq!(
        observed,
        json!([
            ["string", "bubbles", "cancelable", "composed", "formData"],
            [
                "build", true, false, true, false, true, true, true, true, "shared"
            ],
            [
                "TypeError",
                "TypeError",
                "TypeError",
                "marker",
                "TypeError",
                "marker",
                "TypeError",
                "TypeError",
                "TypeError",
                "TypeError",
                "TypeError",
                "TypeError",
                "TypeError",
                "TypeError",
                "TypeError"
            ],
            [false, false, false, false]
        ])
    );
}

#[test]
fn foreign_getters_require_a_genuine_event_and_throw_in_their_own_window() {
    let observed = observe(
        r#"
const nested = document.createElement("iframe");
frames[0].document.body.append(nested);
const pages = [window, frames[0], nested.contentWindow];
return pages.map((page, i) => {
  const other = pages[(i + 1) % pages.length];
  const E = page.FormDataEvent, F = page.FormData, Type = page.TypeError;
  const global = Object.getOwnPropertyDescriptor(page, "FormDataEvent");
  const d = Object.getOwnPropertyDescriptor(E.prototype, "formData");
  const h = Object.getOwnPropertyDescriptor(page.HTMLElement.prototype, "onformdata");
  const form = other.document.createElement("form");
  const data = new F();
  const synthetic = new other.FormDataEvent("", {formData:data});
  const errors = [];
  page.TypeError = function Dummy() {};
  try {
    for (const run of [() => F(), () => E(), () => new E(Symbol(), {formData:data}),
        () => new E("", {formData:{}}), () => new F({}), () => h.set.call({}, () => {}),
        ...[{},null,undefined,Object.create(synthetic),new Proxy(synthetic,{}),new other.Event("")]
          .map(receiver => () => d.get.call(receiver))]) {
      try { run(); errors.push(false); } catch (e) { errors.push(e.constructor === Type); }
    }
  } finally { page.TypeError = Type; }
  let event;
  h.set.call(form, function(e) {event = e; e.formData.append("key","value");});
  const result = new F(form);
  return [
    [F.name, F.length, F.prototype.constructor === F, E.name, E.length, E.prototype.constructor === E,
      Object.getPrototypeOf(E) === page.Event, Object.getPrototypeOf(E.prototype) === page.Event.prototype,
      Object.prototype.toString.call(synthetic), global.enumerable, global.writable, global.configurable],
    [d.get.name, d.get.length, d.set === undefined, d.enumerable, d.configurable,
      d.get instanceof page.Function, d.get.call(synthetic) === data,
      h.get.name, h.set.name, h.get.call(form) === form.onformdata],
    [F instanceof page.Function, F.prototype.get instanceof page.Function, data instanceof page.Object,
      event.formData instanceof other.Object, result instanceof page.Object],
    [errors.length, errors.every(Boolean), event instanceof other.FormDataEvent,
      event.formData instanceof other.FormData, d.get.call(event) === event.formData,
      result instanceof F, result instanceof other.FormData, other.FormData.prototype.get.call(result,"key")]
  ];
});"#,
    );
    let expected = json!([
        [
            "FormData",
            0,
            true,
            "FormDataEvent",
            2,
            true,
            true,
            true,
            "[object FormDataEvent]",
            false,
            true,
            true
        ],
        [
            "get formData",
            0,
            true,
            true,
            true,
            true,
            true,
            "get onformdata",
            "set onformdata",
            true
        ],
        [true, true, true, true, true],
        [12, true, true, true, true, true, false, "value"]
    ]);
    assert_eq!(observed, json!([expected, expected, expected]));
}

#[test]
fn preserve_subclasses_without_calling_public_collection_or_dispatch_methods() {
    let observed = observe(
        r#"
const f = document.createElement("form");
f.innerHTML = '<input name=x value=from-control><button name=action value=save></button>';
const fail = () => {throw new Error("unexpected application hook");};
let live, reads = 0;
class Custom extends FormData {append() {fail();}}
const target = new Proxy(Custom, {
  get(t, k, r) {if (k === "prototype") ++reads; return Reflect.get(t, k, r);}
});
const F = FormData, E = FormDataEvent;
const original = [F.prototype.entries, F.prototype[Symbol.iterator], F.prototype.append];
f.addEventListener("formdata", e => {
  live = e;
  original[2].call(e.formData, "k", "v");
  Object.defineProperty(e, "formData", {get:fail});
});
f.dispatchEvent = fail;
Object.defineProperty(f,"elements",{get:fail});
Object.defineProperty(f.firstChild,"value",{get:fail});
try {
  F.prototype.entries = F.prototype[Symbol.iterator] = F.prototype.append = fail;
  window.FormDataEvent = window.FormData = fail;
  const got = Reflect.construct(F, [f, f.lastChild], target);
  const payload = Object.getOwnPropertyDescriptor(E.prototype, "formData").get.call(live);
  return [reads, got instanceof Custom, got instanceof F, live instanceof E, payload instanceof F,
    payload instanceof Custom, got.get("x"), got.get("action"), got.get("k")];
} finally {
  window.FormDataEvent = E;
  window.FormData = F;
  [F.prototype.entries, F.prototype[Symbol.iterator], F.prototype.append] = original;
}"#,
    );
    assert_eq!(
        observed,
        json!([
            1,
            true,
            true,
            true,
            true,
            false,
            "from-control",
            "save",
            "v"
        ])
    );
}

#[test]
fn prototype_lookup_can_construct_and_move_the_submitter_before_validation() {
    let observed = observe(
        r#"
const a = document.createElement("form"), b = document.createElement("form");
a.innerHTML = "<input name=x value=before><button name=go value=submit></button>";
const submit = a.lastChild, trace = [];
a.onformdata = e => trace.push(e.formData.get("go"));
const target = new Proxy(class extends FormData {}, {
  get(t, k, r) {
    if (k === "prototype") {
      trace.push(new FormData(a).get("x"));
      b.append(submit);
    }
    return Reflect.get(t, k, r);
  }
});
try {Reflect.construct(FormData, [a, submit], target);}
catch (e) {trace.push([e.name, e instanceof DOMException]);}
a.append(submit);
return [trace, new FormData(a, submit).get("go")];"#,
    );
    assert_eq!(
        observed,
        json!([
            [null, "before", ["NotFoundError", true], "submit"],
            "submit"
        ])
    );
}

#[test]
fn handler_replacement_retains_order_and_removal_frees_the_slot() {
    let observed = observe(
        r#"
const form = document.createElement("form");
const calls = [];
const listen = name => e => { calls.push(name); e.formData.append("order", name); };
const read = () => new FormData(form).getAll("order");
form.addEventListener("formdata", listen("a"));
form.onformdata = listen("old");
form.addEventListener("formdata", listen("b"));
form.onformdata = listen("replaced");
const one = read();
form.onformdata = 12;
const cleared = form.onformdata;
form.onformdata = listen("last");
const two = read();
form.onformdata = null;
form.setAttribute("onformdata", "event.formData.append('order', this === event.target ? 'inline' : 'wrong')");
form.addEventListener("formdata", listen("c"));
const three = read();
form.removeAttribute("onformdata");
return [cleared, one, two, three, read(), calls];"#,
    );
    assert_eq!(
        observed,
        json!([
            null,
            ["a", "replaced", "b"],
            ["a", "b", "last"],
            ["a", "b", "inline", "c"],
            ["a", "b", "c"],
            [
                "a", "replaced", "b", "a", "b", "last", "a", "b", "c", "a", "b", "c"
            ]
        ])
    );
}

#[test]
fn attribute_scans_leave_the_current_formdata_slot_alone() {
    let observed = observe(
        r#"
const box=document.createElement("div");
box.innerHTML = `<form onformdata="event.formData.append('x','inline')"></form>`;
const form=box.firstChild;
const read=()=>new FormData(form).getAll("x");
const initial=read();
form.onformdata = event => event.formData.append("x","replacement");
const data = new FormData();
form.dispatchEvent(new FormDataEvent("formdata", {formData:data}));
form.removeAttribute("onformdata");
const cleared = read();
form.onformdata = event => event.formData.append("x","retained");
form.removeAttribute("onformdata");
return [initial,data.getAll("x"),cleared,read()];
"#,
    );
    assert_eq!(
        observed,
        json!([["inline"], ["replacement"], [], ["retained"]])
    );
}

#[test]
fn inline_handlers_wait_for_a_browsing_context_and_keep_their_initial_order() {
    let observed = observe(
        r#"
const template = document.createElement("template");
template.innerHTML = `<form onformdata="event.formData.append('x','inline')"></form>`;
const read = form => new FormData(form).getAll("x");
const fragment = template.content.cloneNode(true);
const form = fragment.firstElementChild;
form.addEventListener("formdata", e => e.formData.append("x","listener"));
const before = [read(form), form.onformdata === null];
document.body.append(fragment);
const after = [read(form), typeof form.onformdata];
const other = document.implementation.createHTMLDocument("other");
other.body.innerHTML = template.innerHTML;
const adopted = other.forms[0];
adopted.addEventListener("formdata", e => e.formData.append("x","after"));
document.body.append(document.adoptNode(adopted));
const replaced = template.content.firstElementChild;
replaced.onformdata = e => e.formData.append("x","replacement");
const detached = read(replaced);
document.body.append(replaced);
return [before, after, read(adopted), detached, read(replaced)];
"#,
    );
    assert_eq!(
        observed,
        json!([
            [["listener"], true],
            [["inline", "listener"], "function"],
            ["inline", "after"],
            ["replacement"],
            ["replacement"]
        ])
    );
}

#[test]
fn handler_deactivation_during_dispatch_and_cancelability() {
    let observed = observe(
        r#"
const form = document.createElement("form"), calls = [];
form.addEventListener("formdata", () => {
  calls.push("start");
  form.onformdata = null;
  form.onformdata = () => {calls.push("new"); return false;};
}, {once:true});
form.onformdata = () => calls.push("removed");
form.addEventListener("formdata", () => calls.push("middle"));
new FormData(form);
new FormData(form);
const flags = [];
form.addEventListener("formdata", e => flags.push([e.cancelable, e.defaultPrevented, e.returnValue]));
const result = new FormData(form);
const synthetic = new FormDataEvent("formdata", {formData:result, cancelable:true});
const ok = form.dispatchEvent(synthetic);
form.onformdata = e => {calls.push("stop"); e.stopImmediatePropagation();};
new FormData(form);
return [calls, flags, ok];"#,
    );
    assert_eq!(
        observed,
        json!([
            [
                "start", "middle", "middle", "new", "middle", "new", "middle", "new", "middle",
                "stop"
            ],
            [[false, false, true], [true, true, false]],
            false
        ])
    );
}

#[test]
fn bind_detached_and_framed_content_handlers_before_the_next_listener() {
    let observed = observe(
        r#"
const fresh = document.createElement("iframe");
document.body.append(fresh);
return [window, frames[0], fresh.contentWindow].map(page => {
  const box = page.document.createElement("div");
  box.innerHTML = `<form onformdata="event.formData.append('log', this === event.target ? 'inline' : 'wrong')"></form>`;
  const form = box.firstChild;
  form.addEventListener("formdata", e => e.formData.append("log", "listener"));
  const read = () => new FormData(form).getAll("log");
  const before = read();
  const fromPage = form.onformdata instanceof page.Function;
  form.removeAttribute("onformdata");
  const cleared = read();
  form.setAttribute("onformdata", "event.formData.append('log','again')");
  return [before, fromPage, cleared, read()];
});"#,
    );
    let expected = json!([
        ["inline", "listener"],
        true,
        ["listener"],
        ["listener", "again"]
    ]);
    assert_eq!(observed, json!([expected, expected, expected]));
}

#[test]
fn listener_errors_and_form_resets_do_not_abort_or_repeat_construction() {
    let observed = observe(
        r#"
const form = document.createElement("form");
form.innerHTML = '<input name=q value=initial>';
form.firstChild.value = "dirty";
const log = [], marker = new Error("listener");
window.addEventListener("error", e => {log.push(e.error === marker); e.preventDefault();}, {once:true});
form.onreset = () => {log.push("reset");};
form.addEventListener("formdata", e => {
  log.push(e.formData.get("q"));
  form.reset();
  e.formData.append("kept","yes");
  throw marker;
}, {once:true});
form.addEventListener("formdata", e => log.push(e.formData.get("q")));
const one = new FormData(form), two = new FormData(form);
return [log, [...one], [...two]];"#,
    );
    assert_eq!(
        observed,
        json!([
            ["dirty", "reset", true, "dirty", "initial"],
            [["q", "dirty"], ["kept", "yes"]],
            [["q", "initial"]]
        ])
    );
}

#[test]
fn listener_edits_reach_the_multipart_encoder_but_no_network_destination() {
    let root = tempfile::tempdir().expect("build");
    let html = root.path().join("index.html");
    fs::write(
        &html,
        r#"<!doctype html><form onformdata="event.formData.append('inline','parsed')">
<input name=q value=one></form><pre id="out"></pre><script src="app.js"></script>"#,
    )
    .expect("page");
    fs::write(
        root.path().join("app.js"),
        r#"
const form = document.forms[0];
let request;
form.addEventListener("formdata", e => {
  e.formData.set("q", "edited");
  e.formData.append("f", new File(["body"], "note.txt", {type:"text/plain"}));
  request = new Request("https://no-network.invalid/post", {method:"POST", body:e.formData});
  fetch(request);
});
const result = new FormData(form);
const response = new Response(result);
Promise.all([request.text(),response.text()]).then(([sent, read]) => {
  const checks = [sent === read, read.includes('name="q"\r\n\r\nedited\r\n'),
    read.includes('name="inline"\r\n\r\nparsed\r\n'),
    read.includes('filename="note.txt"\r\nContent-Type: text/plain\r\n\r\nbody\r\n')];
  document.getElementById("out").textContent = JSON.stringify(checks);
});"#,
    )
    .expect("script");
    let result = BrowserlessRenderer::new()
        .execute_browserless(&BrowserlessExecutionJob {
            artifact_root: root.path().to_owned(),
            html,
            width: 1440,
            height: 920,
            document_scripts: true,
            state: json!({"environment": {}}),
            ..BrowserlessExecutionJob::default()
        })
        .expect("worker")
        .output;
    assert_eq!(result["completedWithoutFatalError"], true, "{result}");
    assert_eq!(result["errors"], json!([]), "{result}");
    let html = result["html"].as_str().expect("document");
    assert!(
        html.contains(r#"<pre id="out">[true,true,true,true]</pre>"#),
        "{html}"
    );
    let network = &result["network"];
    let pending = network["pending"].as_array().expect("pending requests");
    assert_eq!(pending.len(), 1, "{network}");
    assert_eq!(pending[0]["url"], "https://no-network.invalid/post");
    assert_eq!(pending[0]["method"], "POST");
    assert_eq!(pending[0]["hasBody"], true);
    assert_eq!(network["failed"], json!([]));
    assert!(
        network["answered"]
            .as_array()
            .expect("local files")
            .iter()
            .all(|item| item["source"] == "local-file" && item["type"] == "script")
    );
}

#[test]
fn form_action_reads_the_pending_submitter_and_live_text_entries() {
    let observed = observe(
        r#"
const form = document.createElement("form");
form.innerHTML = '<input type=email name=to value=" a@b "><button name=action value=send>Send</button><button name=action value=save>Save</button>';
document.body.append(form);
let pending;
form.addEventListener("submit", event => {
  event.preventDefault();
  pending = new FormData(event.currentTarget, event.submitter);
});
form.requestSubmit(form.querySelector("button"));
const it = pending.entries();
const first = it.next().value;
pending.append("to", "c@d");
return [first, [...it], pending.getAll("to"), pending.get("action"), Array.isArray(first)];
"#,
    );
    assert_eq!(
        observed,
        json!([
            ["to", "a@b"],
            [["action", "send"], ["to", "c@d"]],
            ["a@b", "c@d"],
            "send",
            true
        ])
    );
}

#[test]
fn form_data_coerces_text_and_rejects_a_filename_without_a_blob() {
    let observed = observe(
        r#"
const data = new FormData();
data.append("a", { toString() { return "value"; } });
try { data.set("a", "text", "name"); } catch (error) { return [error.name, data.get("a")]; }
return null;
"#,
    );
    assert_eq!(observed, json!(["TypeError", "value"]));
}

#[test]
fn custom_fields_append_to_the_live_list_before_the_constructor_returns() {
    let observed = observe(
        r#"
const form = document.createElement("form");
form.innerHTML = '<input name="title" value="test">';
document.body.append(form);
let live;
const events = [];
form.addEventListener("formdata", event => {
  live = event.formData;
  events.push(event instanceof FormDataEvent, event.bubbles, event.cancelable, event.isTrusted);
  live.append("category", "calendar");
  try { new FormData(form); } catch (error) { events.push(error.name); }
});
document.addEventListener("formdata", event => events.push(event.formData === live));
const result = new FormData(form);
live.set("category", "later");
return [events, result !== live, [...result]];
"#,
    );
    assert_eq!(
        observed,
        json!([
            [true, true, false, true, "InvalidStateError", true],
            true,
            [["title", "test"], ["category", "calendar"]]
        ])
    );
}

#[test]
fn removing_an_existing_formdata_attribute_releases_only_the_handler_slot() {
    let observed = observe(
        r#"
const f=document.createElement("form");document.body.append(f);
const read=()=>new FormData(f).getAll("x");
f.setAttribute("onformdata","event.formData.append('x','inline')");
f.onformdata=e=>e.formData.append("x","replacement");
f.addEventListener("formdata",e=>e.formData.append("x","listener"));
const first=read();f.removeAttribute("onformdata");const second=read();
f.onformdata=e=>e.formData.append("x","retained");f.removeAttribute("onformdata");
return [first,second,read()];
"#,
    );
    assert_eq!(
        observed,
        json!([
            ["replacement", "listener"],
            ["listener"],
            ["listener", "retained"]
        ])
    );
}

#[test]
fn reassigning_the_same_formdata_source_replaces_the_property_in_order() {
    let observed = observe(
        r#"
const form = document.createElement("form");
document.body.append(form);
const read = () => new FormData(form).getAll("x");
const source = "event.formData.append('x', this === event.target ? 'inline' : 'wrong')";
form.setAttribute("onformdata", source);
form.addEventListener("formdata", e => e.formData.append("x", "listener"));
const original = form.onformdata;
const first = read();
form.onformdata = e => e.formData.append("x", "property");
const replaced = read();
form.setAttribute("onformdata", source);
const reset = read();
const fresh = form.onformdata !== original;
form.onformdata = null;
const cleared = read();
form.removeAttribute("onformdata");
form.onformdata = e => e.formData.append("x", "retained");
form.removeAttribute("onformdata");
return [first, replaced, reset, fresh, cleared, read()];
"#,
    );
    assert_eq!(
        observed,
        json!([
            ["inline", "listener"],
            ["property", "listener"],
            ["inline", "listener"],
            true,
            ["listener"],
            ["listener", "retained"]
        ])
    );
}

#[test]
fn a_broken_formdata_handler_reports_once_and_a_replacement_skips_compilation() {
    let observed = observe(
        r#"
const form = document.createElement("form");
document.body.append(form);
let errors = 0, calls = 0;
window.addEventListener("error", event => { errors++; event.preventDefault(); });
form.setAttribute("onformdata", "if (");
const first = form.onformdata === null;
const second = form.onformdata === null;
form.addEventListener("formdata", () => calls++);
new FormData(form);
form.setAttribute("onformdata", "event.formData.append('v','recovered')");
const values = new FormData(form).getAll("v");
form.setAttribute("onformdata", "if (");
form.onformdata = () => calls++;
new FormData(form);
return [first, second, values, errors, calls];
"#,
    );
    assert_eq!(observed, json!([true, true, ["recovered"], 1, 4]));
}
