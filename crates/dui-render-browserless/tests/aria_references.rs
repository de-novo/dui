//! Observe the actual bundled Window binding through built application scripts.
//! Keep expectations independent of the generated worker member table.
mod support;

use serde_json::json;
use support::observe;

#[test]
fn all_sixteen_accessors_keep_public_and_internal_attributes_independent() {
    let result = observe(
        r#"
const bindings = [
  ["ariaActiveDescendantElement", "aria-activedescendant"],
  ["ariaControlsElements", "aria-controls"],
  ["ariaDescribedByElements", "aria-describedby"],
  ["ariaDetailsElements", "aria-details"],
  ["ariaErrorMessageElements", "aria-errormessage"],
  ["ariaFlowToElements", "aria-flowto"],
  ["ariaLabelledByElements", "aria-labelledby"],
  ["ariaOwnsElements", "aria-owns"]
];
customElements.define("ref-owner", class extends HTMLElement {});
const host = document.createElement("ref-owner");
const internal = host.attachInternals();
const a = document.createElement("span"), b = document.createElement("span");
a.id = "first"; b.id = "second";
document.createDocumentFragment().append(a, b, host);
const rows = bindings.map(([prop, key], index) => {
  const single = index === 0;
  const read = obj => single ? obj[prop]?.id ?? null : obj[prop]?.map(el => el.id) ?? null;
  host.setAttribute(key, single ? "second" : "second first");
  const row = [read(host), read(internal)];
  internal[prop] = single ? a : [a, b, a];
  row.push(read(host), read(internal));
  host[prop] = single ? b : [b];
  row.push(host.getAttribute(key), read(host), Object.hasOwn(host, prop));
  host.removeAttribute(key);
  row.push(read(host), read(internal), Object.hasOwn(internal, prop));
  host.setAttribute(key, "second");
  internal[prop] = undefined;
  row.push(read(internal), host.getAttribute(key));
  host[prop] = null;
  row.push(host.hasAttribute(key));
  return row;
});
return [rows, ["ariaErrorMessageElement","ariaLabelledByElement","ariaLabeledByElements",
  "ariaActiveDescendantElements","ariaLabelledBy","ariaControls"].filter(p => p in host || p in internal)];"#,
    );
    let mut expected = vec![json!([
        "second", null, "second", "first", "", "second", false, null, "first", false, null,
        "second", false
    ])];
    let pair = json!(["second", "first"]);
    let explicit = json!(["first", "second", "first"]);
    expected.extend(vec![
        json!([
            pair,
            null,
            pair,
            explicit,
            "",
            ["second"],
            false,
            null,
            explicit,
            false,
            null,
            "second",
            false
        ]);
        7
    ]);
    assert_eq!(result, json!([expected, []]));
}

#[test]
fn exact_ids_use_live_ordinary_tree_order_and_only_ascii_whitespace() {
    let result = observe(
        r#"
const group = document.createElement("section"), owner = document.createElement("button");
group.id = "root";
group.append(owner);
const ids = ["first", "second", "first", " padded ", "", "a\u000bb", "c\u00a0d",
  "\ud800", "\ufffd", "x".repeat(5000), "a[b]", "svg"];
const nodes = ids.map((id, i) => {
  const el = i === 11 ? document.createElementNS("http://www.w3.org/2000/svg","svg")
                      : document.createElement("span");
  el.id = id;
  group.append(el);
  return el;
});
const list = () => owner.ariaLabelledByElements?.map(el => nodes.indexOf(el)) ?? null;
const single = id => {
  owner.setAttribute("aria-activedescendant", id);
  return nodes.indexOf(owner.ariaActiveDescendantElement);
};
const initial = list();
owner.setAttribute("aria-labelledby", " \tsecond\nfirst\ffirst\rmissing  svg a[b] root");
const before = list();
const snapshot = owner.ariaLabelledByElements;
group.insertBefore(nodes[2], nodes[0]);
const moved = [list(), single("first")];
nodes[2].id = "changed";
document.body.append(group);
const renamed = list();
group.remove();
owner.setAttribute("aria-labelledby", [ids[5],ids[6],ids[7],ids[9]].join(" "));
const exact = list();
owner.setAttribute("aria-labelledby", "\t\n\f\r  ");
return [initial, before, moved, renamed, snapshot[1] === nodes[0], snapshot[5] === group,
  exact, single(" padded "), single("padded"), single(""), list()];"#,
    );
    let original = json!([1, 0, 0, 11, 10, -1]);
    assert_eq!(
        result,
        json!([
            null,
            original,
            [[1, 2, 2, 11, 10, -1], 2],
            original,
            true,
            true,
            [5, 6, 7, 9],
            3,
            -1,
            -1,
            []
        ])
    );
}

#[test]
fn a_frozen_array_is_reused_only_for_the_last_observed_ordered_identities() {
    let result = observe(
        r#"
const owner = document.createElement("button"), a = document.createElement("i"),
  b = document.createElement("b"), other = document.createElement("button");
a.id = "a"; b.id = "b";
const group = document.createDocumentFragment();
group.append(owner, a, b, other);
const key = "aria-controls", prop = "ariaControlsElements";
owner.setAttribute(key, "missing");
const empty = owner[prop];
owner[prop] = [];
const sameEmpty = owner[prop] === empty;
const input = [a,b,a];
owner[prop] = input;
const first = owner[prop];
input.reverse(); input.pop(); input[0] = b;
const isolated = first !== input && owner[prop] === first;
other[prop] = first;
owner.ariaDetailsElements = first;
owner.setAttribute(key, "a   b missing a");
const sameSourceChange = owner[prop] === first;
owner[prop] = [a,b,a];
a.id = "renamed";
b.remove(); group.append(b);
const sameUnobservedMove = owner[prop] === first;
owner[prop] = [b,a,a];
const second = owner[prop];
b.remove();
const subset = owner[prop];
group.append(b);
const back = owner[prop];
owner[prop] = undefined;
const missing = owner[prop];
owner[prop] = [b,a,a];
const afterNull = owner[prop];
return [Object.isFrozen(empty), empty.length, sameEmpty, isolated,
  first !== other[prop], first !== owner.ariaDetailsElements, sameSourceChange,
  sameUnobservedMove, Object.isFrozen(first), Reflect.set(first, 0, b),
  first.map(x => x.localName), first !== second, subset.map(x => x.localName),
  back !== second, missing, afterNull !== back, afterNull === owner[prop]];"#,
    );
    assert_eq!(
        result,
        json!([
            true,
            0,
            true,
            true,
            true,
            true,
            true,
            true,
            true,
            false,
            ["i", "b", "i"],
            true,
            ["i", "i"],
            true,
            null,
            true,
            true
        ])
    );
}

#[test]
fn every_attribute_change_path_clears_only_its_null_namespace_slot() {
    let result = observe(
        r#"
const owner = document.createElement("div"), ref = document.createElement("p");
document.createDocumentFragment().append(owner, ref);
const key = "aria-controls", prop = "ariaControlsElements";
const fresh = () => document.createAttribute(key);
const change = [
  () => owner.setAttribute(key, ""),
  () => owner.setAttributeNS(null, key, ""),
  attr => { attr.value = ""; },
  attr => { attr.nodeValue = ""; },
  attr => { attr.textContent = ""; },
  () => owner.setAttributeNode(fresh()),
  () => owner.setAttributeNodeNS(fresh()),
  () => owner.attributes.setNamedItem(fresh()),
  () => owner.attributes.setNamedItemNS(fresh()),
  () => owner.removeAttribute(key),
  () => owner.removeAttributeNS(null, key),
  attr => owner.removeAttributeNode(attr),
  () => owner.attributes.removeNamedItem(key),
  () => owner.attributes.removeNamedItemNS(null, key),
  () => owner.toggleAttribute(key, false)
];
const rows = change.map(mutate => {
  owner[prop] = [ref];
  owner.ariaActiveDescendantElement = ref;
  owner.setAttributeNS("urn:elsewhere", "x:" + key, "other");
  owner.removeAttributeNS("urn:elsewhere", key);
  owner.toggleAttribute(key, true);
  const kept = owner[prop][0] === ref;
  mutate(owner.getAttributeNode(key));
  return [kept, owner[prop]?.length ?? null, owner.ariaActiveDescendantElement === ref];
});
owner[prop] = [ref];
const clone = owner.cloneNode();
owner.setAttribute("aria-activedescendant", "");
return [rows, clone[prop].length, clone.ariaActiveDescendantElement,
  owner.ariaActiveDescendantElement, owner[prop][0] === ref];"#,
    );
    let mut rows = vec![json!([true, 0, true]); 9];
    rows.extend(vec![json!([true, null, true]); 6]);
    assert_eq!(result, json!([rows, 0, null, null, true]));
}

#[test]
fn explicit_references_follow_strict_shadow_including_ancestors_and_adoption() {
    let result = observe(
        r#"
customElements.define("tree-owner", class extends HTMLElement {});
const owner = document.createElement("tree-owner"), internal = owner.attachInternals();
const node = id => Object.assign(document.createElement("div"), {id});
const group = node("root"), light = node("outer"), peer = node("peer");
const shadow = light.attachShadow({mode:"open"}), inner = node("inner");
const closed = inner.attachShadow({mode:"closed"}), deep = node("deep");
const lateral = node("lateral"), own = node("own");
peer.attachShadow({mode:"closed"}).append(lateral);
owner.attachShadow({mode:"open"}).append(own);
const foreign = frames[0].document.createElement("span");
foreign.id = "foreign";
frames[0].document.body.append(foreign);
owner.id = "owner";
group.append(light, peer, owner);
shadow.append(inner);
closed.append(deep);
for (const receiver of [owner, internal]) {
  receiver.ariaFlowToElements = [foreign, group, light, inner, deep, lateral, own, owner];
  receiver.ariaActiveDescendantElement = foreign;
}
const read = () => [owner, internal].map(r => [
  r.ariaFlowToElements.map(el => el.id), r.ariaActiveDescendantElement?.id ?? null
]);
const rows = [read()];
closed.append(owner);
rows.push(read());
owner.setAttribute("aria-owns", "deep outer inner owner");
const ids = owner.ariaOwnsElements.map(el => el.id);
document.body.append(group);
group.append(foreign);
rows.push(read());
frames[0].document.body.append(group);
rows.push(read());
owner.remove();
rows.push(read());
group.append(owner);
rows.push(read());
return [rows, ids];"#,
    );
    let light = json!([["outer", "owner"], null]);
    let deep = json!([["outer", "inner", "deep", "owner"], null]);
    let adopted = json!([
        ["foreign", "root", "outer", "inner", "deep", "owner"],
        "foreign"
    ]);
    let alone = json!([[], null]);
    let back = json!([["foreign", "root", "outer", "owner"], "foreign"]);
    assert_eq!(
        result,
        json!([
            [
                [light, light],
                [deep, deep],
                [adopted, adopted],
                [adopted, adopted],
                [alone, alone],
                [back, back]
            ],
            ["deep", "owner"]
        ])
    );
}

#[test]
fn disconnected_roots_have_different_id_and_explicit_target_conditions() {
    let result = observe(
        r#"
const group = document.createElement("div"), child = document.createElement("span");
group.id = "root"; child.id = "child";
group.append(child);
for (const receiver of [group, child]) receiver.setAttribute("aria-details", "root child");
const ids = () => [group,child].map(r => r.ariaDetailsElements.map(e => e.id));
const byId = ids();
for (const receiver of [group, child]) receiver.ariaDetailsElements = [group, child];
const detached = ids();
document.createDocumentFragment().append(group);
const fragment = ids();
group.remove();
return [byId, detached, fragment, ids()];"#,
    );
    let both = json!([["root", "child"], ["root", "child"]]);
    let detached = json!([[], ["child"]]);
    assert_eq!(result, json!([both, detached, both, detached]));
}

#[test]
fn a_reaction_sees_the_commit_and_a_nested_attribute_write_wins() {
    let result = observe(
        r#"
const events = [];
const name = "aria-describedby", prop = "ariaDescribedByElements";
const read = el => el[prop]?.map(node => node.id) ?? null;
let reenter = false;
customElements.define("reaction-owner", class extends HTMLElement {
  static observedAttributes = [name];
  attributeChangedCallback(key, old, value, ns) {
    events.push([key, old, value, ns, read(this)]);
    if (reenter) {
      reenter = false;
      this.setAttribute(name, "a");
      events.push("nested returned");
    }
  }
});
const owner = document.createElement("reaction-owner"), internal = owner.attachInternals();
const a = document.createElement("i"), b = document.createElement("b");
a.id = "a"; b.id = "b";
document.createDocumentFragment().append(owner,a,b);
const observer = new MutationObserver(() => {});
observer.observe(owner, {attributes:true, attributeOldValue:true});
internal[prop] = [b];
owner[prop] = [a];
events.push("added");
reenter = true;
owner[prop] = [b,b];
events.push("replaced", read(owner), read(internal));
try { owner[prop] = [a, null]; } catch(e) { events.push(e.name); }
owner[prop] = null;
owner[prop] = null;
events.push("cleared", read(internal));
internal[prop] = null;
return [events, observer.takeRecords().map(r => [r.attributeName,r.attributeNamespace,r.oldValue])];"#,
    );
    let name = "aria-describedby";
    assert_eq!(
        result,
        json!([
            [
                [name, null, "", null, ["a"]],
                "added",
                [name, "", "", null, ["b", "b"]],
                [name, "", "a", null, ["a"]],
                "nested returned",
                "replaced",
                ["a"],
                ["b"],
                "TypeError",
                [name, "a", null, null, null],
                "cleared",
                ["b"]
            ],
            [
                [name, null, null],
                [name, null, ""],
                [name, null, ""],
                [name, null, "a"]
            ]
        ])
    );
}

#[test]
fn conversion_reads_once_in_idl_order_and_abrupt_completions_are_atomic() {
    let result = observe(
        r#"
const el = document.createElement("div"), a = document.createElement("a"),
  b = document.createElement("b");
a.id = "a"; b.id = "b";
document.createDocumentFragment().append(el, a, b);
const prop = "ariaLabelledByElements", key = "aria-labelledby", thrown = {};
const rows = [];
for (const mode of ["ok","bad","throw","reenter","reenterThrow"]) {
  el[prop] = [b];
  const previous = el[prop], steps = [];
  let index = 0;
  const iter = {
    get next() {
      steps.push("get next");
      return function() {
        steps.push(this === iter ? "next" : "wrong receiver");
        const i = index++;
        return {
          get done() { steps.push("done"); return i === 2; },
          get value() {
            steps.push("value");
            if (i === 2) throw new Error("read after done");
            if (i === 0) return a;
            if (mode.startsWith("reenter")) el.setAttribute(key, "a");
            if (mode === "throw" || mode === "reenterThrow") throw thrown;
            return mode === "bad" ? null : b;
          }
        };
      };
    },
    get return() { steps.push("return"); }
  };
  const input = {get [Symbol.iterator]() {
    steps.push("get iterator");
    return function() {steps.push(this === input ? "open" : "wrong this"); return iter;};
  }};
  let error = null;
  try { el[prop] = input; } catch(e) { error = e === thrown ? "sentinel" : e.name; }
  rows.push([steps, error, el[prop] === previous, el.getAttribute(key), el[prop].map(x => x.id)]);
}
return rows;"#,
    );
    let mut steps = vec![
        "get iterator",
        "open",
        "get next",
        "next",
        "done",
        "value",
        "next",
        "done",
        "value",
    ];
    let failed = json!(steps);
    steps.extend(["next", "done"]);
    assert_eq!(
        result,
        json!([
            [steps, null, false, "", ["a", "b"]],
            [failed, "TypeError", true, "", ["b"]],
            [failed, "sentinel", true, "", ["b"]],
            [steps, null, false, "", ["a", "b"]],
            [failed, "sentinel", false, "a", ["a"]]
        ])
    );
}

#[test]
fn iterable_and_interface_brands_reject_invalid_values_without_writes() {
    let result = observe(
        r#"
customElements.define("brand-owner", class extends HTMLElement {});
const el = document.createElement("brand-owner"), a = document.createElement("i");
const group = document.createElement("div");
group.append(el, a);
const list = "ariaOwnsElements", one = "ariaActiveDescendantElement";
const proxy = Proxy.revocable(a, {});
proxy.revoke();
const bad = [{}, Object.create(Element.prototype), Object.create(a), new Proxy(a, {}),
  proxy.proxy, document.createTextNode(""), "abc", 1, false, Symbol(), []];
const nonLists = [a, 5, "abc", {0:a,length:1}, { [Symbol.iterator]: 1 },
  { [Symbol.iterator]() {return 3;} }, { [Symbol.iterator]() {return {next: 2};} },
  { [Symbol.iterator]() {return {next: () => null};} }, [a, null], [, a], [undefined]];
const observer = new MutationObserver(() => {});
observer.observe(el, {attributes:true});
return [el, el.attachInternals()].map(target => {
  target[one] = a;
  target[list] = new Set([a]);
  const saved = target[list];
  observer.takeRecords();
  const write = (key, value) => {
    try { target[key] = value; return false; }
    catch (error) { return Object.getPrototypeOf(error) === TypeError.prototype; }
  };
  const errors = [bad.every(v => write(one, v)), bad.every(v => write(list, [a,v])),
    nonLists.every(v => write(list, v))];
  const preserved = [target[one] === a, saved === target[list], observer.takeRecords().length];
  target[list] = group.querySelectorAll("i");
  const same = target[list] === saved;
  a[Symbol.iterator] = function*() {yield el;};
  target[list] = a;
  delete a[Symbol.iterator];
  const valid = target[list][0] === el;
  const setter = Object.getOwnPropertyDescriptor(target === el ? Element.prototype
    : ElementInternals.prototype, list).set;
  setter.call(target);
  return [errors, preserved, same, valid, target[list]];
});"#,
    );
    let row = json!([[true, true, true], [true, true, 0], true, true, null]);
    assert_eq!(result, json!([row, row]));
}

#[test]
fn nested_window_accessors_share_handles_but_use_their_own_realm() {
    let result = observe(
        r#"
const frame = frames[0].document.createElement("iframe");
frames[0].document.body.append(frame);
const pages = [window, frames[0], frame.contentWindow];
const key = "ariaErrorMessageElements";
const results = [];
for (const [index, page] of pages.entries()) {
  const other = pages[(index + 1) % pages.length];
  other.customElements.define("frame-owner", class extends other.HTMLElement {});
  const host = other.document.createElement("frame-owner"), internal = host.attachInternals();
  const form = page.document.createElement("form"), select = page.document.createElement("select");
  other.document.createDocumentFragment().append(host,form,select);
  for (const [prototype, target, wrong] of [
    [page.Element.prototype, host, internal],
    [page.ElementInternals.prototype, internal, host]
  ]) {
    const d = Object.getOwnPropertyDescriptor(prototype, key);
    const Type = page.TypeError;
    let touched = false;
    const iterator = {get [Symbol.iterator]() {touched = true; throw 1;}};
    let errors = 0;
    page.TypeError = class Fake extends Error {};
    try {
      for (const bad of [wrong, Object.create(prototype), null, new Proxy(target, {})]) {
        for (const fn of [d.get, d.set]) {
          try { Reflect.apply(fn, bad, [iterator]); }
          catch(e) { if (Object.getPrototypeOf(e) === Type.prototype) ++errors; }
        }
      }
      try { d.set.call(target, [form, {}]); }
      catch(e) { if (e.constructor === Type) ++errors; }
    } finally { page.TypeError = Type; }
    d.set.call(target, [form,select]);
    const borrowed = d.get.call(target);
    results.push([d.enumerable,d.configurable,d.get.name,d.set.name,d.get.length,d.set.length,
      Object.getPrototypeOf(d.get) === page.Function.prototype,
      Object.getPrototypeOf(d.set) === page.Function.prototype, errors, touched,
      Object.getPrototypeOf(borrowed) === page.Array.prototype, borrowed === target[key],
      borrowed[0] === form, borrowed[1] === select, Object.isFrozen(borrowed)]);
  }
}
return results;"#,
    );
    let row = json!([
        true,
        true,
        "get ariaErrorMessageElements",
        "set ariaErrorMessageElements",
        0,
        1,
        true,
        true,
        9,
        false,
        true,
        true,
        true,
        true,
        true
    ]);
    assert_eq!(result, json!(vec![row; 6]));
}

#[test]
fn inherited_array_indices_and_replaced_dom_methods_are_not_observable() {
    let result = observe(
        r#"
const group = document.createElement("div"), owner = document.createElement("button");
const a = document.createElement("a"), b = document.createElement("b");
a.id = "a"; b.id = "b";
group.append(a,b,owner);
const key = "ariaDetailsElements";
owner[key] = [a];
const first = owner[key];
const original = window.Array;
let count = 0;
const unexpected = () => {count++; throw "unexpected hook";};
owner.getAttributeNS = owner.setAttributeNS = owner.removeAttributeNS = unexpected;
owner.getRootNode = a.getRootNode = b.getRootNode = unexpected;
group.querySelector = group.querySelectorAll = unexpected;
const next = [a,b];
window.Array = unexpected;
Object.defineProperty(original.prototype, 1, {configurable:true, get:unexpected, set:unexpected});
let result;
try {
  owner[key] = next;
  const frozen = owner[key];
  owner.setAttribute("aria-details", "a b");
  result = [first.length, frozen.length, frozen === owner[key], frozen[1] === b, count];
  owner[key] = null;
} finally {
  delete original.prototype[1];
  window.Array = original;
}
return result;"#,
    );
    assert_eq!(result, json!([1, 2, true, true, 0]));
}

#[test]
fn custom_element_reactions_precede_return_and_the_observer_checkpoint() {
    let result = observe(
        r#"
const events = [];
customElements.define("ordered-owner", class extends HTMLElement {
  static observedAttributes = ["aria-activedescendant"];
  attributeChangedCallback() { events.push(this.ariaActiveDescendantElement === ref ? "ce" : "stale"); }
});
const owner = document.createElement("ordered-owner"), ref = document.createElement("i");
document.createDocumentFragment().append(owner, ref);
const observer = new MutationObserver(records => events.push(["mo", records.length]));
observer.observe(owner, {attributes:true});
// Start a fresh task so setup mutations cannot already have reserved a notification.
setTimeout(() => {
  Promise.resolve().then(() => events.push("before promise"));
  events.push("before");
  owner.ariaActiveDescendantElement = ref;
  events.push("after");
  Promise.resolve().then(() => events.push("after promise"));
  setTimeout(() => { document.getElementById("answer").textContent = JSON.stringify(events); }, 0);
}, 0);
return "pending";"#,
    );
    assert_eq!(
        result,
        json!([
            "before",
            "ce",
            "after",
            "before promise",
            ["mo", 1],
            "after promise"
        ])
    );
}
