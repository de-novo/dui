//! Small built pages usable unchanged in a browser and in a Renderer job.
use std::{fs, path::Path};

pub(super) fn build(root: &Path, page: &str, worker: &str) {
    fs::write(
        root.join("index.html"),
        r#"<!doctype html><meta charset="utf-8"><main></main><script src="app.js"></script>"#,
    )
    .expect("page");
    let prelude = r#"
"use strict";
const log = [];
const output = document.querySelector("main").appendChild(document.createElement("pre"));
output.id = "out";
function record(value) {
  log.push(value);
  output.textContent = JSON.stringify(log);
}
function attempt(run) {
  try { run(); return "ok"; }
  catch (error) { return error.name; }
}
"#;
    fs::write(root.join("app.js"), [prelude, page].concat()).expect("page script");
    if !worker.is_empty() {
        fs::write(root.join("worker.js"), worker).expect("worker script");
    }
}

pub(super) const PAUSED: &str = r#"
const a = new MessageChannel(), b = new MessageChannel();
const receive = a.port2;
receive.addEventListener("message", e => {
  record(e.data);
  queueMicrotask(() => record("tick" + e.data));
});
a.port1.postMessage(1);
a.port1.postMessage(2);
b.port2.onmessage = e => {
  record(e.data);
  receive.start();
  receive.start();
  a.port1.postMessage(3);
  a.port1.close();
};
b.port1.postMessage("enable");
record("sync");
"#;

pub(super) const MOVES: &str = r#"
const {port1: sender, port2: initial} = new MessageChannel();
initial.onmessage = () => record("stale");
sender.postMessage(1);
const clone = structuredClone(initial, {transfer:[initial]});
initial.close();
sender.postMessage(2);
const first = new MessageChannel(), second = new MessageChannel();
first.port2.onmessage = ({data, ports}) => {
  sender.postMessage(3);
  second.port1.postMessage(data, ports);
};
second.port2.onmessage = ({data, ports}) => {
  record([data === ports[0], data !== clone, data.onmessage === null]);
  data.addEventListener("message", e => record(e.data));
  sender.postMessage(4);
  setTimeout(() => { record("start"); data.start(); }, 10);
};
first.port1.postMessage(clone, {transfer:[clone]});
initial.start();
clone.close();
"#;

pub(super) const ALIASES: &str = r#"
const {port1: emit, port2: sink} = new MessageChannel();
const {port1: a, port2: b} = new MessageChannel();
const view = new Uint8Array([7, 8, 9]);
const value = {a, copy:a, map:new Map([[a, new Set([b])]]), view, error:new Error("e",{cause:b})};
value.self = value;
sink.onmessage = e => {
  const {data, ports} = e;
  record([ports.length, ports[0] === data.error.cause, data.a === ports[1], data.a === data.copy,
    data.self === data, data.map.get(data.a).has(ports[0]), data.view instanceof Uint8Array,
    data.view[1], ports === e.ports, ports instanceof Array, Object.isFrozen(ports),
    attempt(() => ports.push(a)), e.isTrusted, e.target === sink, e.source, e.origin, e.lastEventId]);
  ports[0].onmessage = ({data}) => record(data);
  ports[1].postMessage("second");
};
a.postMessage("first");
emit.postMessage(value, [b, view.buffer, a]);
record([view.byteLength, attempt(() => structuredClone(a,{transfer:[a]}))]);
"#;

pub(super) const INVALID: &str = r#"
const {port1: source, port2: dest} = new MessageChannel();
const channel = new MessageChannel(), port = channel.port1, buffer = new ArrayBuffer(11);
const msg = { get read() {record("read"); return 1;} };
function* list() {yield port; yield port; record("finished");}
record([
  attempt(() => source.postMessage(msg, list())),
  attempt(() => source.postMessage(msg, [buffer, source])),
  attempt(() => source.postMessage(msg, [port, {}])),
  attempt(() => source.postMessage(msg, {transfer:[null]})),
  attempt(() => source.postMessage({port})),
  attempt(() => structuredClone(channel)),
  attempt(() => source.postMessage({bad:Symbol()}, [port,buffer])),
  attempt(() => source.postMessage({get bad(){throw Error("stop")}}, [buffer,port])),
  buffer.byteLength
]);
const fresh = new ArrayBuffer(11);
const moved = structuredClone({port,buffer:fresh},{transfer:[fresh,port]});
const candidate = new MessageChannel().port1;
record([moved.buffer.byteLength,fresh.byteLength,
  attempt(() => source.postMessage(msg, [port,candidate])),
  structuredClone(candidate,{transfer:[candidate]}) instanceof MessagePort]);
dest.onmessage = e => record(e.data);
source.postMessage("still live");
channel.port2.onmessage = e => record(e.data);
moved.port.postMessage("survived");
"#;

pub(super) const REENTRANT: &str = r#"
const {port1,port2} = new MessageChannel();
const other = new MessageChannel().port1;
const buffer = new ArrayBuffer(8);
let saved;
const obj = {get x() {
  saved = structuredClone(port1, {transfer:[port1]});
  return port1;
}};
record([attempt(() => structuredClone(obj, {transfer:[port1,other,buffer]})),
  buffer.byteLength, structuredClone(other,{transfer:[other]}) instanceof MessagePort]);
port2.onmessage = e => record(e.data);
saved.postMessage("inner transfer");
const c = new MessageChannel(), carrier = new MessageChannel();
carrier.port2.onmessage = e => e.ports[0].postMessage("ping");
c.port2.onmessage = e => { if (e.data === "ping") record(e.data); };
c.port1.postMessage({get x(){carrier.port1.postMessage("carry",[c.port1]); return 1;}});
"#;

pub(super) const CLOSE: &str = r#"
const a = new MessageChannel(), b = new MessageChannel(), c = new MessageChannel();
a.port2.onmessage = () => record("closed receiver");
a.port1.postMessage("queued");
a.port2.close();
a.port2.close();
b.port2.onmessage = e => record(e.data);
b.port1.postMessage("written");
b.port1.close();
b.port1.postMessage("late");
const lost = new MessageChannel().port1, bytes = new ArrayBuffer(9);
b.port1.postMessage(null, {transfer:[lost,bytes]});
record([attempt(() => structuredClone(null,{transfer:[a.port2]})),
  attempt(() => structuredClone(null,{transfer:[a.port1]})),
  attempt(() => structuredClone(null,{transfer:[lost]})),bytes.byteLength,
  attempt(() => c.port1.postMessage("doomed",[c.port2])),
  attempt(() => structuredClone(null,{transfer:[c.port2]}))]);
setTimeout(() => record("done"),20);
"#;

pub(super) const INTERFACES: &str = r#"
const {port1,port2} = new MessageChannel();
const getter = (proto,name) => Object.getOwnPropertyDescriptor(proto,name).get;
record([port2 instanceof EventTarget, port2 instanceof MessagePort, port1 !== port2,
  Object.prototype.toString.call(port2),MessagePort.prototype.postMessage.length,
  MessageChannel.length, Object.hasOwn(port2,"onmessage"),port2.onmessageerror,
  attempt(() => new MessagePort()),attempt(() => port1.postMessage()),
  attempt(() => getter(MessageChannel.prototype,"port1").call({})),
  attempt(() => MessagePort.prototype.start.call(new EventTarget())),
  attempt(() => getter(MessagePort.prototype,"onmessage").call({}))]);
const old = MessageEvent;
port2.start = port2.dispatchEvent = port2.addEventListener = () => record("override");
window.MessageEvent = class {};
port2.onmessage = function(e) {
  record([this === port2, e instanceof old, e.currentTarget === port2, e.eventPhase,
    e.isTrusted, e.bubbles, e.cancelable, e.data === undefined, Object.isFrozen(e.ports)]);
};
port1.postMessage(undefined);
"#;

pub(super) const FRAMES: &str = r#"
function make(parent) { return parent.document.body.appendChild(parent.document.createElement("iframe")); }
const frame = make(window), child = frame.contentWindow, nested = make(child).contentWindow;
const p = new child.MessageChannel();
const moved = nested.structuredClone(p.port1, {transfer:[p.port1]});
const borrowed = Object.getOwnPropertyDescriptor(MessagePort.prototype, "onmessage");
const callback = () => record("removed");
borrowed.set.call(p.port2, callback);
const installed = p.port2.onmessage === callback;
p.port2.onmessage = null;
record([moved instanceof nested.MessagePort, !(moved instanceof child.MessagePort),
        p.port2 instanceof child.MessagePort, child.MessagePort !== MessagePort,
        installed, borrowed.get.call(p.port2) === null]);
nested.onmessage = e => {
  const [port] = e.ports;
  record([e.data.p === port, port instanceof nested.MessagePort, e instanceof nested.MessageEvent,
    e.ports instanceof nested.Array, Object.isFrozen(e.ports), e.source === window]);
  port.onmessage = m => record([m.data, m instanceof nested.MessageEvent]);
  moved.postMessage("fresh");
};
nested.postMessage({p:p.port2}, "*", [p.port2]);
const detached = make(window), Channel = detached.contentWindow.MessageChannel;
const old = new Channel();
old.port2.onmessage = () => record("stale");
old.port1.postMessage({get x() {detached.remove();return 1}});
const late = new Channel();
late.port2.onmessage = () => record("revived");
late.port1.postMessage(2);
"#;

pub(super) const EXCHANGE: &str = r#"
const w = new Worker("worker.js", {type:"module"});
const {port1,port2} = new MessageChannel(), bytes = new Uint8Array([42]);
port1.postMessage("queued");
w.onmessage = e => {
  const [back, fresh] = e.ports;
  record([e.data.result, e.data.back === back, e.ports instanceof Array,
    Object.isFrozen(e.ports), back instanceof MessagePort, back !== port2]);
  back.onmessage = v => {
    record(v.data);
    if (v.data === "after") fresh.postMessage("local");
  };
  fresh.onmessage = v => record(v.data);
  port1.postMessage("after");
};
w.postMessage({p:port2,bytes}, {transfer:new Set([bytes.buffer,port2])});
record(bytes.byteLength);
"#;

pub(super) const ECHO: &str = r#"
const e = await new Promise(resolve => {onmessage = resolve});
const back = e.ports[0];
const result = [e.data.p === back, back instanceof MessagePort, e.ports instanceof Array,
  Object.isFrozen(e.ports), back.onmessage === null, e.data.bytes[0], e.isTrusted];
const local = new MessageChannel();
local.port1.onmessage = event => local.port1.postMessage("reply:" + event.data);
postMessage({result,back}, [back,local.port2]);
"#;

pub(super) const DISPOSAL: &str = r#"
const frame = document.body.appendChild(document.createElement("iframe"));
const w = new frame.contentWindow.Worker(new URL("worker.js",location.href), {type:kind});
const {port1,port2} = new MessageChannel();
const replies = [];
port1.addEventListener("message", e => replies.push("port-" + e.data));
w.onmessage = e => {
  replies.push("worker-" + e.data);
  if (e.data !== "ready") return;
  if (action === "terminate") w.terminate();
  if (action === "remove") frame.remove();
  port1.start();
  port1.postMessage("challenge");
  w.postMessage("challenge");
  setTimeout(() => record(replies.sort()),150);
};
w.postMessage("setup", [port2]);
"#;

pub(super) const WRITER: &str = r#"
self.onmessage = e => {
  if (e.data === "challenge") {postMessage("fresh"); return;}
  const [port] = e.ports;
  port.onmessage = () => port.postMessage("fresh");
  port.postMessage("written");
  postMessage("ready");
  postMessage("later");
};
"#;

pub(super) const ACTIVATION: &str = r#"
const {port1,port2} = new MessageChannel();
const original = Array;
port2.onmessageerror = () => record("error");
port2.addEventListener("message", e => {
  record([e.data, e.ports instanceof original, Object.isFrozen(e.ports)]);
});
port1.postMessage(1);
setTimeout(() => {
  record("start");
  port2.onmessage = null;
  port2.onmessage = null;
  window.Array = class {};
  port1.postMessage(2);
}, 10);
"#;

pub(super) const CARRIED: &str = r#"
const worker = new Worker("worker.js"), outer = new MessageChannel();
outer.port1.addEventListener("message", e => {
  const [inner] = e.ports;
  record([inner === e.data.port, inner === e.data.map.get(inner),
    inner instanceof MessagePort, inner.onmessage === null]);
  inner.onmessage = message => record(message.data);
});
worker.onmessage = e => {
  record(e.data);
  worker.terminate();
  outer.port1.start();
};
worker.postMessage("setup",[outer.port2]);
"#;

pub(super) const NESTED_WRITER: &str = r#"
onmessage = e => {
  const {port1,port2:port} = new MessageChannel();
  port1.postMessage("inner");
  e.ports[0].postMessage({port,map:new Map([[port,port]])},[port]);
  postMessage("ready");
  postMessage("stale");
};
"#;

pub(super) const ERROR_PAGE: &str = r#"
const w = new Worker("worker.js"), c = new MessageChannel();
w.onmessage = e => record(e.data);
w.onerror = e => { record("escaped"); e.preventDefault(); };
w.postMessage("setup",[c.port2]);
c.port1.postMessage("listener");
"#;

pub(super) const ERROR_WORKER: &str = r#"
self.onerror = (message, file, line, column, error) => {
  postMessage(["caught",error instanceof Error,error.message]);
  return true;
};
onmessage = e => {
  const port = e.ports[0];
  port.addEventListener("message", () => queueMicrotask(() => postMessage("checkpoint")));
  port.onmessage = event => {throw new Error(event.data);};
};
"#;

pub(super) const CLOSE_PAGE: &str = r#"
const w = new Worker("worker.js"), c = new MessageChannel(), seen = [];
c.port1.onmessage = e => seen.push("port-" + e.data);
w.onmessage = e => {
  seen.push("worker-" + e.data);
  if (e.data === "done") setTimeout(() => record(seen.sort()),150);
};
w.postMessage("setup",[c.port2]);
"#;

pub(super) const CLOSING_WORKER: &str = r#"
onmessage = e => {
  const p = e.ports[0];
  p.postMessage("before");
  setTimeout(() => p.postMessage("late"), 0);
  close();
  p.postMessage("current");
  queueMicrotask(() => {p.postMessage("microtask"); postMessage("done");});
};
"#;
