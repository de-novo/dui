//! Run real built scripts against the bundled Window and its host monitors.
//! The expected orders follow DOM §4.3 and the HTML microtask checkpoint.
#[path = "observer_order/realms.rs"]
mod realms;
#[path = "observer_order/slots.rs"]
mod slots;
mod support;
use serde_json::{Value, json};

fn after_checkpoint(script: &str) -> Value {
    // Let the harness write its initial value before observing the document.
    support::observe(&format!(
        r#"
const output = document.getElementById("answer");
(async () => {{ await 0; {script} }})().then(value => {{
  output.textContent = JSON.stringify(value);
}});
return null;"#
    ))
}

#[test]
fn only_an_interested_observer_can_move_delivery_before_a_reaction() {
    let actual = after_checkpoint(
        r#"
const el = document.createElement("i");
const text = document.createTextNode("");
const shadow = document.createElement("div").attachShadow({mode:"open"});
document.body.append(text);
const other = frames[0].document.body;
const observer = new MutationObserver(rows => log.push(rows.map(r => r.oldValue)));
observer.observe(el, {attributeFilter:["x"], attributeOldValue:true});
const answers = [];
let log;
for (const prime of [
    () => document.createElement("p").setAttribute("x", "0"),
    () => document.body.append(document.createElement("br")),
    () => text.appendData("y"),
    () => shadow.append("text"),
    () => el.setAttribute("y", "1"),
    () => el.setAttributeNS("urn:test", "p:x", "1"),
    () => other.setAttribute("id", "frame"),
]) {
  log = [];
  prime();
  queueMicrotask(() => log.push("q"));
  Promise.reject(0).catch(() => log.push("catch"));
  const p = Promise.resolve();
  p.then(() => log.push("before"));
  el.setAttribute("x", "1");
  el.setAttribute("x", "1");
  p.then(() => log.push("after"));
  await p;
  answers.push([log, observer.takeRecords().length]);
  el.removeAttribute("x");
  observer.takeRecords();
  await p;
}
return answers;"#,
    );
    assert_eq!(
        actual,
        json!(vec![
            json!([
                ["q", "catch", "before", [null, "1"], "after"],
                0
            ]);
            7
        ])
    );
}

#[test]
fn an_earlier_promise_can_take_records_and_empty_batches_are_silent() {
    let actual = after_checkpoint(
        r#"
const el = document.createElement("div");
const log = [];
const observer = new MutationObserver(rows => log.push("notify:" + rows.length));
observer.observe(el, {attributes:true});
document.body.append("changing the host's monitored tree");
Promise.resolve().then(() => log.push("took:" + observer.takeRecords().length));
el.id = "only";
queueMicrotask(() => log.push("after"));
await 0;
el.id = "drop";
observer.disconnect();
await 0;
observer.observe(el, {attributes:true});
queueMicrotask(() => log.push("before"));
el.id = "next";
await 0;
return log;"#,
    );
    assert_eq!(actual, json!(["took:1", "after", "before", "notify:1"]));
}

#[test]
fn take_and_disconnect_preserve_prior_reservations_but_no_spurious_next_job() {
    let actual = after_checkpoint(
        r#"
const log = [];
const el = document.createElement("div");
const prime = document.createTextNode("-");
const watched = new MutationObserver(() => log.push("app"));
const other = new MutationObserver(() => log.push("unexpected"));
watched.observe(el, {attributes:true});
for (const drain of ["takeRecords", "disconnect"]) {
  other.observe(prime, {characterData:true});
  prime.data = drain;
  other[drain]();
  Promise.resolve().then(() => log.push(drain));
  el.id = drain;
  await 0;
  queueMicrotask(() => log.push("clean"));
  el.id = "";
  await 0;
}
return log;"#,
    );
    assert_eq!(
        actual,
        json!([
            "app",
            "takeRecords",
            "clean",
            "app",
            "app",
            "disconnect",
            "clean",
            "app"
        ])
    );
}

#[test]
fn order_is_by_creation_and_each_batch_is_taken_just_before_its_callback() {
    let actual = after_checkpoint(
        r#"
const el = document.createElement("i");
const log = [];
const first = new MutationObserver(function(rows, receiver) {
  log.push(["first", this === first && receiver === this, rows.map(row => row.attributeName)]);
  if (rows[0].attributeName === "a") {
    queueMicrotask(() => log.push("within"));
    el.setAttribute("again","1");
  }
});
const second = new MutationObserver(rows => log.push(["second", rows.map(row => row.attributeName)]));
second.observe(el, {attributeFilter:["b","again"]});
first.observe(el, {attributeFilter:["a","again"]});
el.setAttribute("b","0");
el.setAttribute("a","0");
queueMicrotask(() => log.push("after"));
await 0;
await 0;
return log;"#,
    );
    assert_eq!(
        actual,
        json!([
            ["first", true, ["a"]],
            ["second", ["b", "again"]],
            "after",
            "within",
            ["first", true, ["again"]]
        ])
    );
}

#[test]
fn nested_removal_keeps_the_right_sources_until_their_cleanup() {
    let actual = after_checkpoint(
        r#"
const outer = document.createElement("div");
const inner = outer.appendChild(document.createElement("p"));
const section = inner.appendChild(document.createElement("b"));
const child = section.appendChild(document.createElement("i"));
const log = [];
const observer = new MutationObserver(rows => log.push(rows.map(r => r.attributeName)));
observer.observe(outer, {subtree:true,attributeFilter:["a"]});
observer.observe(inner, {subtree:true,attributeFilter:["b"]});
inner.replaceChildren();
child.remove();
log.push(observer.takeRecords().length);
observer.observe(inner, {subtree:true,childList:true});
Promise.resolve().then(() => log.push("before"));
child.setAttribute("a", "1");
child.setAttribute("b", "1");
observer.observe(child, {attributeFilter:["c"]});
await 0;
child.setAttribute("a", "2");
child.setAttribute("b", "2");
child.setAttribute("c", "2");
await 0;
return log;"#,
    );
    assert_eq!(actual, json!([0, ["a"], "before", ["c"]]));
}

#[test]
fn reactions_see_the_reservation_and_a_replaced_child_keeps_its_transient() {
    let actual = after_checkpoint(
        r#"
const log = [];
class Observed extends HTMLElement {
  static observedAttributes = ["data-a"];
  attributeChangedCallback() {
    log.push("changed");
    queueMicrotask(() => log.push("reaction job"));
    this.setAttribute("data-b","nested");
  }
  disconnectedCallback() {
    log.push("removed");
    this.setAttribute("data-c","removed");
  }
}
customElements.define("observed-item", Observed);
const root = document.body.appendChild(document.createElement("div"));
const el = root.appendChild(document.createElement("observed-item"));
const observer = new MutationObserver(rows => log.push(rows.map(r => r.attributeName)));
observer.observe(root, {attributes:true,subtree:true});
document.body.title = "host only";
queueMicrotask(() => log.push("before"));
el.setAttribute("data-a","first");
root.replaceChild(document.createElement("span"), el);
queueMicrotask(() => log.push("after"));
await 0;
el.id = "outside";
log.push(observer.takeRecords().length);
return log;"#,
    );
    assert_eq!(
        actual,
        json!([
            "changed",
            "removed",
            "before",
            ["data-a", "data-b", "data-c"],
            "reaction job",
            "after",
            0
        ])
    );
}

#[test]
fn cleanup_alone_reserves_one_job_and_disconnect_clears_transients() {
    let actual = after_checkpoint(
        r#"
const root = document.createElement("div");
const text = root.appendChild(document.createTextNode("a"));
const log = [];
const a = new MutationObserver(() => log.push("unexpected"));
const b = new MutationObserver(() => log.push("delivered"));
a.observe(root, {subtree:true,characterData:true});
b.observe(root, {attributes:true});
text.remove();
Promise.resolve().then(() => log.push("after"));
root.id = "observed";
await 0;
text.data = "b";
log.push(a.takeRecords().length);
root.append(text);
root.replaceChildren();
a.disconnect();
text.data = "c";
log.push(a.takeRecords().length);
await 0;
return log;"#,
    );
    assert_eq!(actual, json!(["delivered", "after", 0, 0]));
}

#[test]
fn old_values_are_merged_only_across_matching_registrations() {
    let actual = after_checkpoint(
        r#"
const root = document.createElement("div");
const el = root.appendChild(document.createElement("i"));
const key = "data-" + "a".repeat(5000);
el.setAttribute(key, "one");
el.setAttributeNS("urn:test", "p:x", "original");
const observer = new MutationObserver(() => {});
observer.observe(root, {subtree:true,attributeOldValue:true,attributeFilter:["x",key]});
observer.observe(el, {attributes:true});
el.setAttribute(key,"two");
el.setAttributeNS("urn:test", "p:x", "next");
el.setAttribute("other","plain");
const rows = observer.takeRecords();
const checks = [];
for (const invalid of [{},{attributes:false,attributeFilter:[],childList:true},
  {attributes:false,attributeOldValue:true},{characterData:false,characterDataOldValue:true}]) {
  try { observer.observe(root,invalid); } catch(e) { checks.push(e instanceof TypeError); }
}
el.setAttribute(key,"three");
return [checks, rows.map(r => [r instanceof MutationRecord, r.target === el,
  r.attributeName === key, r.attributeNamespace, r.oldValue]), observer.takeRecords()[0].oldValue];"#,
    );
    assert_eq!(
        actual,
        json!([
            [true, true, true, true],
            [
                [true, true, true, null, "one"],
                [true, true, false, "urn:test", null],
                [true, true, false, null, null]
            ],
            "two"
        ])
    );
}

#[test]
fn slot_signals_share_a_job_and_nested_signals_use_the_next_snapshot() {
    let actual = after_checkpoint(
        r#"
const host = document.createElement("div");
const shadow = host.attachShadow({mode:"open"});
const slot = shadow.appendChild(document.createElement("slot"));
const log = [];
const observer = new MutationObserver(() => {
  log.push("observer");
  queueMicrotask(() => log.push("nested"));
  host.append("c");
});
observer.observe(host, {attributes:true});
shadow.addEventListener("slotchange", e => log.push([e.target === slot,e.bubbles,e.isTrusted]));
host.append("a");
host.append("b");
queueMicrotask(() => log.push("after"));
host.id = "one";
await 0;
await 0;
return log;"#,
    );
    assert_eq!(
        actual,
        json!([
            "observer",
            [true, true, true],
            "after",
            "nested",
            [true, true, true]
        ])
    );
}

#[test]
fn realms_share_an_agent_while_callbacks_and_errors_use_their_own_window() {
    let actual = after_checkpoint(
        r#"
const frame = frames[0];
const target = frame.document.createElement("p");
const log = window.order = [];
const sentinel = frame.Function("rows", "observer", `
  parent.order.push([this === observer, rows instanceof Array, rows[0].target === parent.target]);
  throw new parent.Error("caught");
`);
window.target = target;
frame.addEventListener("error", e => { log.push("frame"); e.preventDefault(); });
window.addEventListener("error", e => { log.push("parent"); e.preventDefault(); });
const one = new MutationObserver(sentinel);
const two = new frame.MutationObserver(() => log.push("next"));
two.observe(frame.document.body, {attributes:true});
one.observe(target, {attributes:true});
frame.document.body.id = "a";
queueMicrotask(() => log.push("after"));
document.adoptNode(target);
target.id = "b";
await 0;
return log;"#,
    );
    assert_eq!(
        actual,
        json!([[true, true, true], "frame", "next", "after"])
    );
    let identity = after_checkpoint(
        r#"
const child = frames[0], Observer = child.MutationObserver, Type = child.TypeError;
const observer = new Observer(() => {}), top = new MutationObserver(() => {});
const body = child.document.body;
const check = [
  child.Promise !== Promise, child.Promise.resolve() instanceof child.Promise,
  !(child.Promise.resolve() instanceof Promise), Observer !== MutationObserver,
  observer instanceof Observer, !(observer instanceof MutationObserver),
  !(top instanceof Observer), observer.takeRecords() instanceof child.Array,
];
const invalid = [
  () => Observer(() => {}), () => new Observer(1),
  () => Observer.prototype.disconnect.call({}), () => observer.observe({}, {attributes:true}),
];
function exception(call) {
  try { call(); } catch (e) { return e; }
}

check.push(observer.constructor === Observer, child.MutationObserver === Observer);
for (const call of invalid) {
  const error = exception(call);
  check.push(error?.name === "TypeError" && error.constructor === exception(call)?.constructor);
}
child.TypeError = function Dummy() {};
try { observer.observe(body, {}); } catch (e) { check.push(e.constructor === Type); }
const token = new TypeError("page");
try { observer.observe(body, {get attributes() { throw token; }}); }
catch (e) { check.push(e === token); }
Observer.prototype.observe.call(top, body, {attributes:true});
body.id = "first";
check.push(top.takeRecords()[0].target === body);
MutationObserver.prototype.observe.call(observer, body, {attributes:true});
body.id = "second";
check.push(observer.takeRecords()[0].target === body);
return check;"#,
    );
    assert_eq!(identity, json!(vec![true; 18]));
}

#[test]
fn attaching_a_shadow_root_does_not_invoke_page_overrides_for_host_monitors() {
    let actual = after_checkpoint(
        r#"
const log = [];
const proto = MutationObserver.prototype;
const methods = ["observe", "disconnect", "takeRecords"];
const saved = methods.map(key => proto[key]);
try {
  for (const [index, key] of methods.entries()) {
    proto[key] = function(...args) {
      log.push(key);
      return Reflect.apply(saved[index], this, args);
    };
  }
  const host = document.body.appendChild(document.createElement("div"));
  const root = host.attachShadow({mode:"open"});
  const observer = new MutationObserver(rows => log.push(rows[0].type));
  observer.observe(root, {childList:true});
  host.id = "host-only";
  queueMicrotask(() => log.push("before"));
  root.append("text");
  await 0;
  observer.disconnect();
} finally {
  for (const [index, key] of methods.entries()) proto[key] = saved[index];
}
return log;"#,
    );
    assert_eq!(
        actual,
        json!(["observe", "before", "childList", "disconnect"])
    );
}
