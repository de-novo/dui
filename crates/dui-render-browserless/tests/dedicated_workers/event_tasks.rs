//! Worker callbacks enter from the host task queue. Calls to dispatchEvent
//! from an application have a JS caller and follow the synchronous path.
use super::{assert_page, assert_page_at};
use serde_json::json;

#[test]
fn global_idl_uses_the_owning_interface_and_preserves_replaceable_attributes() {
    assert_page(
        r#"
const job=new Worker("workers/bindings.js", {name:"named"});
job.onmessage=e=>record(e.data);
job.postMessage(1);"#,
        &[(
            "bindings.js",
            r#"
const proto = WorkerGlobalScope.prototype;
const dedicated = DedicatedWorkerGlobalScope.prototype;
const result = [Object.getPrototypeOf(self)===dedicated, Object.getPrototypeOf(dedicated)===proto,
   Object.getPrototypeOf(proto)===EventTarget.prototype, name, Object.hasOwn(self,"name"),
   Object.hasOwn(self,"onmessage"), Object.hasOwn(self,"postMessage"),
   Object.hasOwn(self,"self"),Object.hasOwn(proto,"location"),Object.hasOwn(proto,"importScripts"),
   Object.hasOwn(proto,"isSecureContext"), Object.hasOwn(proto,"setTimeout")];
for(const run of [()=>Object.getOwnPropertyDescriptor(proto,"self").get.call({}),
                  ()=>proto.importScripts.call({}), ()=>postMessage.call({}, 0),
                  ()=>WorkerLocation.prototype.toString.call({})]) {
   try{run();result.push(false)}catch(e){result.push(e instanceof TypeError)}
}
name="mine"; origin="replacement";
result.push(name,origin,location.origin);
onmessage=()=>postMessage(result);"#,
        )],
        json!([[
            true,
            true,
            true,
            "named",
            true,
            true,
            true,
            false,
            true,
            true,
            true,
            true,
            true,
            true,
            true,
            true,
            "mine",
            "replacement",
            "https://dui.invalid"
        ]]),
    );
}

#[test]
fn worker_abort_signals_share_the_virtual_clock_and_listener_checkpoint() {
    assert_page(
        r#"const job = new Worker("workers/abort.js");job.onmessage = e => record(e.data);job.postMessage("start");"#,
        &[(
            "abort.js",
            r#"
const controller = new AbortController();
const signal=controller.signal;
const start=performance.now();
const timeout=AbortSignal.timeout(3);
const combined=AbortSignal.any([signal,timeout]);
const delivered=[];
addEventListener("message",e=>{
  delivered.push(e.data);
  queueMicrotask(()=>controller.abort("early"));
});
addEventListener("message",()=>delivered.push("stale"),{signal});
timeout.onabort=()=>postMessage([delivered,combined.aborted,combined.reason,timeout.reason.name,performance.now()-start]);"#,
        )],
        json!([[["start"], true, "early", "TimeoutError", 3]]),
    );
}

#[test]
fn pending_evaluation_resumes_before_the_second_listener_and_before_the_next_message() {
    assert_page(
        r#"
const w = new Worker("workers/pending.js",{type:"module"});
w.onmessage = e => record(e.data);
w.postMessage(1);w.postMessage(2);"#,
        &[(
            "pending.js",
            r#"
const order=[];
await new Promise(done=>{
  onmessage = e=>{ order.push("first"+e.data); done(); };
  addEventListener("message",e=>{order.push("second"+e.data);if(e.data===2)postMessage(order)});
});
order.push("resumed");
onmessage=e=>order.push("replaced"+e.data);"#,
        )],
        json!([["first1", "resumed", "second1", "replaced2", "second2"]]),
    );
}

#[test]
fn worker_error_report_is_local_when_the_global_handler_cancels_it() {
    let output = assert_page(
        r#"
const w = new Worker("workers/report.js");
w.onmessage=e=>record(e.data);w.onerror=()=>record("escaped");"#,
        &[(
            "report.js",
            r#"
onerror=(message,file,line,column,reason)=>{
  postMessage([file.endsWith("/report.js"),reason.name]);
  return true;
};
reportError(new Error("detail"));postMessage("continued");"#,
        )],
        json!([[true, "Error"], "continued"]),
    );
    assert_eq!(output["errors"], json!([]));
}

#[test]
fn trusted_dispatch_ends_after_the_last_listener_checkpoint() {
    assert_page(
        r#"
const w = new Worker("workers/one.js");
const phases=[];
w.onmessage = function first(e) {
  function again() {
    try{ w.dispatchEvent(e); phases.push(e.isTrusted) }
    catch(error){phases.push([error.name,e.eventPhase,e.currentTarget===w])}
  }
  again(); Promise.resolve().then(again);
  setTimeout(()=>{ w.onmessage=null; again();record(phases) },1);
};"#,
        &[("one.js", "postMessage(1)")],
        json!([[
            ["InvalidStateError", 2, true],
            ["InvalidStateError", 2, true],
            false
        ]]),
    );
}

#[test]
fn only_platform_messages_checkpoint_between_listeners() {
    let output = assert_page(
        r#"
const w = new Worker("workers/echo.js");
w.addEventListener("message", e => {
  record([e.isTrusted, e.eventPhase, e.currentTarget === w, e.composedPath()[0] === w, e.data]);
  queueMicrotask(() => record(["between", e.eventPhase, e.currentTarget === w]));
});
w.onmessage = e => record(["second", e.isTrusted, e === window.event]);
w.dispatchEvent(new MessageEvent("message", {data: "synthetic"}));
record("returned");
w.postMessage("from-page");"#,
        &[(
            "echo.js",
            r#"
const steps = [];
addEventListener("message", e => {
  steps.push([e.isTrusted, e.eventPhase, e.currentTarget === self, e.data]);
  Promise.resolve().then(() => steps.push(["between", e.eventPhase, e.currentTarget === self]));
});
onmessage = e => {steps.push("second"); postMessage(steps)};"#,
        )],
        json!([
            [false, 2, true, true, "synthetic"],
            ["second", false, true],
            "returned",
            ["between", 0, false],
            [
                true,
                2,
                true,
                true,
                [[true, 2, true, "from-page"], ["between", 2, true], "second"]
            ],
            ["between", 2, true],
            ["second", true, true]
        ]),
    );
    let job = &output["network"]["workers"][0];
    assert_eq!(job["received"], 1);
    assert_eq!(job["sent"], 1);
}

#[test]
fn checkpoints_respect_abort_removal_replacement_and_listener_snapshots() {
    assert_page(
        r#"
const w = new Worker("workers/sequence.js");
const group = new AbortController();
const gone = () => record("removed");
const first = e => {
  record(e.data + "-first");
  Promise.resolve().then(() => {
    w.removeEventListener("message",gone);
    group.abort();
    w.onmessage = v => record(v.data + "-replacement");
    w.addEventListener("message", v => record(v.data + "-new"), {once:true});
  });
};
w.addEventListener("message",first,{once:true});
w.onmessage = () => record("original");
w.addEventListener("message",gone);
w.addEventListener("message",() => record("aborted"),{signal:group.signal});
w.addEventListener("message",e => record(e.data + "-capture"),true);"#,
        &[(
            "sequence.js",
            r#"postMessage("a"); postMessage("b"); postMessage("c");"#,
        )],
        json!([
            "a-capture",
            "a-first",
            "a-replacement",
            "b-capture",
            "b-replacement",
            "b-new",
            "c-capture",
            "c-replacement"
        ]),
    );
}

#[test]
fn message_delivery_uses_intrinsics_and_preserves_undefined() {
    assert_page(
        r#"
const w = new Worker("workers/intrinsic.js");
w.addEventListener = w.dispatchEvent = () => record("not platform");
self.MessageEvent = class {};
w.onmessage = e => record([e.isTrusted, e.target===w, e.data===undefined]);
w.postMessage(undefined);"#,
        &[(
            "intrinsic.js",
            r#"
self.dispatchEvent = () => postMessage("wrong");
self.MessageEvent = class {};
onmessage = e => postMessage(e.isTrusted && e.data);"#,
        )],
        json!([[true, true, true]]),
    );
}

#[test]
fn a_module_can_wait_for_the_first_message_during_evaluation() {
    let output = assert_page(
        r#"
const w = new Worker("workers/await.js", {type:"module"});
w.onmessage = ({data}) => record(data);
w.postMessage(7);"#,
        &[(
            "await.js",
            r#"
const first = await new Promise(resolve => {onmessage = e => resolve(e.data)});
postMessage(first + 1);"#,
        )],
        json!([8]),
    );
    let job = &output["network"]["workers"][0];
    assert_eq!(job["status"], "ready");
    assert_eq!(job["received"], 1);
    assert_eq!(output["network"]["pending"], json!([]));
}

#[test]
fn failed_module_link_does_not_activate_a_message_port() {
    let output = assert_page(
        r#"
const w = new Worker("workers/entry.js", {type:"module"});
w.onerror = e => {record([e.type,e.target===w,e.isTrusted]);e.preventDefault()};
w.postMessage("early");"#,
        &[
            (
                "entry.js",
                r#"import {missing} from "./part.js"; onmessage = () => postMessage(missing);"#,
            ),
            ("part.js", "export const present=1"),
        ],
        json!([["error", true, true]]),
    );
    let job = &output["network"]["workers"][0];
    assert_eq!(job["status"], "failed");
    assert_eq!(job["received"], 0);
    assert_eq!(job["sent"], 0);
    assert_eq!(output["network"]["pending"], json!([]));
}

#[test]
fn the_owner_receives_error_metadata_and_no_worker_object() {
    let output = assert_page(
        r#"
const w = new Worker("workers/throw.js");
window.onerror = function(message,url,line,column,error) {
  record(["window", arguments.length, typeof message, url.endsWith("/throw.js"), error===null]);
  return true;
};
w.onmessage = e => record(e.data);
w.onerror = e => {record(["outer",e.isTrusted,e.error===null]);return true};
w.postMessage(1);"#,
        &[(
            "throw.js",
            r#"
addEventListener("error", e => postMessage(["inside", e.isTrusted, Object.getPrototypeOf(e.error) === null]));
onmessage = () => {throw Object.create(null)};"#,
        )],
        json!([
            ["inside", true, true],
            ["outer", true, true],
            ["window", 5, "string", true, true]
        ]),
    );
    assert_eq!(output["errors"], json!([]));
}

#[test]
fn only_an_error_event_has_the_five_argument_global_handler() {
    assert_page(
        r#"
const w = new Worker("workers/synthetic.js");
w.onmessage = e => record(e.data);
w.onerror = () => record("wrong owner");"#,
        &[(
            "synthetic.js",
            r#"
onerror=function(){postMessage(arguments.length);return arguments.length === 5};
postMessage(dispatchEvent(new Event("error",{cancelable:true})));
postMessage(dispatchEvent(new ErrorEvent("error",{cancelable:true})));"#,
        )],
        json!([1, false, 5, false]),
    );
}

#[test]
fn a_worker_matches_the_document_trust_decision() {
    for (base, secure) in [
        ("http://127.0.0.1:42078/", true),
        ("http://dev.localhost:8000/", true),
        ("http://dui.invalid/", false),
        ("https://dui.invalid/", true),
    ] {
        assert_page_at(
            base,
            r#"const w = new Worker("workers/security.js"); w.onmessage=e=>record([isSecureContext,e.data])"#,
            &[("security.js", "postMessage(isSecureContext)")],
            json!([[secure, secure]]),
        );
    }
}

#[test]
fn application_replacements_cannot_change_worker_exception_brands() {
    let output = assert_page(
        r#"
const w=new Worker("workers/live.js");
w.onmessage=e=>record(e.data);
const T=TypeError, D=DOMException; window.TypeError=Error; window.DOMException=Error;
try {new Worker("https://[")} catch(e) {record(e instanceof D)}
try {new URLSearchParams().get()} catch(e) {record(e instanceof T)}"#,
        &[
            (
                "live.js",
                r#"
const T=TypeError, D=DOMException, params=new URLSearchParams(), linked=new URL(location.href);
const original=linked.searchParams;
self.TypeError=class extends Error{};self.DOMException=class extends Error{};
for(const f of [()=>postMessage(),()=>structuredClone(),()=>params.append("x"),
  ()=>params.get.call(null,"x"),()=>params.set("x",Symbol()),()=>original.has.call({},"x")]){
  try{f()}catch(e){postMessage(e.constructor===T)}
}
try{importScripts("https://[")}catch(e){postMessage(e.constructor===D)}
try{importScripts("syntax.js")}catch(e){postMessage(e.constructor===SyntaxError)}
const d=new D("detail","InvalidStateError");
postMessage([new Blob().constructor.name,new File([],"x").constructor.name,d.constructor.name,String(d),d instanceof Error]);"#,
            ),
            ("syntax.js", "function {"),
        ],
        json!([
            true,
            true,
            true,
            true,
            true,
            true,
            true,
            true,
            true,
            true,
            [
                "Blob",
                "File",
                "DOMException",
                "InvalidStateError: detail",
                true
            ]
        ]),
    );
    assert_eq!(output["errors"], json!([]));
}

#[test]
fn frame_removal_cancels_work_even_if_close_was_replaced() {
    let output = assert_page(
        r#"
const f=document.createElement("iframe");document.body.append(f);
const w=new f.contentWindow.Worker("workers/removed.js");
w.onmessage=()=>record("late"); f.contentWindow.close=()=>{}; f.remove();
w.postMessage(1);record("done");"#,
        &[("removed.js", "postMessage('late')")],
        json!(["done"]),
    );
    assert_eq!(output["network"]["workers"][0]["status"], "terminated");
    assert_eq!(output["network"]["pending"], json!([]));
}

#[test]
fn rescheduling_the_same_timer_obeys_the_shared_recurring_limit() {
    let output = assert_page(
        r#"
const w=new Worker("workers/loop.js");
w.onmessage=()=>record("escaped");record("start");"#,
        &[(
            "loop.js",
            r#"
let n=0;function tick(value) {
  if (value !== n++) throw new Error("stale arguments");
  if(n<1600)setTimeout(tick,0,n);else postMessage(n);
}
setTimeout(tick,0,n);"#,
        )],
        json!(["start"]),
    );
    assert_eq!(output["settled"], false);
    assert_eq!(output["timerDrain"]["remaining"], 1);
    assert_eq!(output["errors"], json!([]));
}
