//! Verify own attribute reflection through the bundled Window host.
mod support;
use serde_json::json;
use support::observe;

#[test]
fn a_present_attribute_is_true_except_for_the_exact_ascii_keyword() {
    let observed = observe(
        r#"
const el = document.createElement("button");
el.disabled = true;
const read = (value) => {
  for (const name of ["hidden", "inert"]) {
    if (value === null) el.removeAttribute(name);
    else el.setAttribute(name, value);
  }
  return [el.hidden, el.inert, el.getAttribute("hidden") === value,
    el.getAttribute("inert") === value, Object.hasOwn(el, "inert")];
};
return [null, "", "false", "UNTIL-FOUND", "uNtIl-FoUnD", "until-found ",
  "\tuntil-found", "untıl-found", "until-found\0", "until-found" + "x".repeat(4096)].map(read);"#,
    );
    let present = json!([true, true, true, true, false]);
    let keyword = json!(["until-found", true, true, true, false]);
    assert_eq!(
        observed,
        json!([
            [false, false, true, true, false],
            present,
            present,
            keyword,
            keyword,
            present,
            present,
            present,
            present,
            present
        ])
    );
}

#[test]
fn apply_the_hidden_union_and_boolean_inert_conversion_separately() {
    let observed = observe(
        r#"
const el = document.createElement("span");
return [true, false, 0, -0, NaN, 1, -1, Number.MIN_VALUE, Infinity, -Infinity,
  0n, 1n, null, undefined, "", "0", "false", " ", "until-found", "UnTiL-FoUnD",
  " until-found", "untıl-found", "until-found" + " ".repeat(9000), new Boolean(false)].map(v => {
  el.setAttribute("hidden", "initial");
  el.setAttribute("inert", "initial");
  el.hidden = v;
  el.inert = v;
  return [el.hidden, el.getAttribute("hidden"), typeof el.inert === "boolean" ? el.inert : null,
    el.getAttribute("inert")];
});"#,
    );
    let set = json!([true, "", true, ""]);
    let clear = json!([false, null, false, null]);
    let keyword = json!(["until-found", "until-found", true, ""]);
    // 0n becomes the non-empty DOMString "0" in the union, but a false boolean.
    let zero_bigint = json!([true, "", false, null]);
    assert_eq!(
        observed,
        json!([
            set,
            clear,
            clear,
            clear,
            clear,
            set,
            set,
            set,
            set,
            set,
            zero_bigint,
            set,
            clear,
            clear,
            clear,
            set,
            set,
            set,
            keyword,
            keyword,
            set,
            set,
            set,
            set
        ])
    );
}

#[test]
fn conversion_runs_once_and_a_throw_preserves_the_previous_attribute() {
    let observed = observe(
        r#"
const el = document.createElement("div");
const marker = {};
const steps = [];
const out = [];
for (const input of [
  { toString() { steps.push("empty"); return ""; } },
  { [Symbol.toPrimitive](hint) { steps.push(hint); return "UnTil-FouNd"; } },
  { [Symbol.toPrimitive]() { steps.push("number"); return 0; } },
  { get toString() { steps.push("getter"); throw marker; } },
  { [Symbol.toPrimitive]() { steps.push("throw"); throw marker; } },
  Symbol("name")
]) {
  el.setAttribute("hidden", "UnTiL-FoUnD");
  const observer = new MutationObserver(() => {});
  observer.observe(el, {attributes:true, attributeFilter:["hidden"], attributeOldValue:true});
  let error = "";
  try { el.hidden = input; } catch (e) { error = e === marker ? "marker" : e.name; }
  el.inert = input;
  out.push([error, el.hidden, el.getAttribute("hidden"), el.inert === true,
    el.getAttribute("inert"), observer.takeRecords().map(r => r.oldValue)]);
  observer.disconnect();
}
return [steps, out];"#,
    );
    let marker = json!(["marker", "until-found", "UnTiL-FoUnD", true, "", []]);
    assert_eq!(
        observed,
        json!([
            ["empty", "string", "number", "getter", "throw"],
            [
                ["", false, null, true, "", ["UnTiL-FoUnD"]],
                ["", "until-found", "until-found", true, "", ["UnTiL-FoUnD"]],
                ["", true, "", true, "", ["UnTiL-FoUnD"]],
                marker,
                marker,
                ["TypeError", "until-found", "UnTiL-FoUnD", true, "", []]
            ]
        ])
    );
}

#[test]
fn custom_element_reactions_and_mutation_records_include_same_value_writes() {
    let observed = observe(
        r#"
const callbacks = [];
customElements.define("demo-reflection", class extends HTMLElement {
  static get observedAttributes() { return ["hidden", "inert"]; }
  attributeChangedCallback(name, old, value) { callbacks.push([name, old, value]); }
});
const el = document.createElement("demo-reflection");
const observer = new MutationObserver(() => {});
observer.observe(el, {attributes:true, attributeOldValue:true});
const steps = [];
for (const key of ["hidden", "inert"]) {
  for (const v of ["UnTiL-FoUnD", "until-found", "false", true, false, false]) {
    el[key] = v;
    steps.push(callbacks.length);
  }
}
return [callbacks, observer.takeRecords().map(r => [r.attributeName, r.oldValue]), steps];"#,
    );
    let callbacks = json!([
        ["hidden", null, "until-found"],
        ["hidden", "until-found", "until-found"],
        ["hidden", "until-found", ""],
        ["hidden", "", ""],
        ["hidden", "", null],
        ["inert", null, ""],
        ["inert", "", ""],
        ["inert", "", ""],
        ["inert", "", ""],
        ["inert", "", null]
    ]);
    let records: Vec<_> = callbacks
        .as_array()
        .expect("reactions")
        .iter()
        .map(|row| json!([row[0], row[1]]))
        .collect();
    assert_eq!(
        observed,
        json!([callbacks, records, [1, 2, 3, 4, 5, 5, 6, 7, 8, 9, 10, 10]])
    );
}

#[test]
fn accessors_validate_the_receiver_before_conversion_in_each_window() {
    let observed = observe(
        r#"
const fresh = document.createElement("iframe");
frames[0].document.body.append(fresh);
const pages = [window, frames[0], fresh.contentWindow];
const originalTypes = pages.map(page => page.TypeError);
const output = [];
for (const [i, page] of pages.entries()) {
  const prototype = page.HTMLElement.prototype;
  const doc = pages[(i+1)%3].document;
  const el = doc.createElement("div");
  const target = Object.getOwnPropertyDescriptor(prototype,"hidden");
  const inert = Object.getOwnPropertyDescriptor(prototype,"inert");
  if (!target?.get || !target.set || !inert?.get || !inert.set) return "missing";
  page.TypeError = class Dummy extends Error {};
  const Type = originalTypes[i];
  target.set.call(el,"UnTiL-FoUnD");
  inert.set.call(el,true);
  const observed = [target.get.call(el), inert.get.call(el), el.getAttribute("inert"),
    !Object.hasOwn(el,"inert"), target.get.name, inert.set.name,
    target.enumerable, inert.configurable, target.get.length, inert.set.length,
    Object.getPrototypeOf(inert.set) === page.Function.prototype];
  let conversions = 0;
  const input = {toString() { conversions++; return "converted"; }};
  let rejected = 0;
  for (const invalid of [{},null,undefined,0,doc,doc.createElementNS("http://www.w3.org/2000/svg","svg"),
      Object.create(prototype),new Proxy(el,{})]) {
    for (const fn of [target.get,target.set,inert.get,inert.set]) {
      try { Reflect.apply(fn,invalid,[input]); }
      catch (e) { if (e.constructor === Type && Object.getPrototypeOf(e) === Type.prototype) rejected++; }
    }
  }
  let symbol = false;
  try { target.set.call(el,Symbol()); } catch (e) { symbol = e.constructor === Type; }
  page.TypeError = Type;
  output.push([observed, conversions, rejected, symbol, el.hidden]);
}
return output;"#,
    );
    let expected = json!([
        [
            "until-found",
            true,
            "",
            true,
            "get hidden",
            "set inert",
            true,
            true,
            0,
            1,
            true
        ],
        0,
        32,
        true,
        "until-found"
    ]);
    assert_eq!(observed, json!([expected, expected, expected]));
}

#[test]
fn form_and_select_wrappers_retain_their_identity_across_windows() {
    let observed = observe(
        r#"
const checks = [];
for (const page of [window, frames[0]]) {
  const {get, set} = Object.getOwnPropertyDescriptor(page.HTMLElement.prototype, "hidden");
  const inert = Object.getOwnPropertyDescriptor(page.HTMLElement.prototype, "inert");
  for (const doc of [window.document, frames[0].document]) {
    for (const tag of ["select", "form"]) {
      const element = doc.createElement(tag);
      const first = [get.call(element), inert.get.call(element)];
      set.call(element, "UNTIL-FOUND");
      inert.set.call(element, true);
      const revoke = Proxy.revocable(element, {});
      revoke.revoke();
      let converted = 0, rejected = 0;
      const input = {toString() { ++converted; return "value"; }};
      for (const invalid of [new Proxy(element, {}), revoke.proxy, Object.create(element)]) {
        for (const fn of [get, set, inert.get, inert.set]) {
          try { Reflect.apply(fn, invalid, [input]); }
          catch (error) { if (error.constructor === page.TypeError) ++rejected; }
        }
      }
      checks.push([first, element.hidden, element.inert, element.getAttribute("hidden"),
        element.getAttribute("inert"), rejected, converted]);
    }
  }
}
return checks;"#,
    );
    assert_eq!(
        observed,
        json!(vec![
            json!([
                [false, false],
                "until-found",
                true,
                "until-found",
                "",
                12,
                0
            ]);
            8
        ])
    );
}

#[test]
fn a_nested_write_can_run_while_the_page_replaces_public_bindings() {
    let observed = observe(
        r#"
const el = document.createElement("div");
const calls = [];
const key = "until-found";
const saved = [window.String, Element.prototype.getAttributeNS,
  Element.prototype.setAttributeNS, Element.prototype.removeAttributeNS];
try {
  window.String = () => { throw new Error("unexpected String"); };
  for (const name of ["getAttributeNS", "setAttributeNS", "removeAttributeNS"]) {
    Element.prototype[name] = () => { throw new Error("unexpected page method"); };
  }
  el.hidden = { toString() {
    el.hidden = true;
    calls.push(el.hidden);
    el.hidden = false;
    calls.push(el.hidden);
    el.inert = { toString() { throw new Error("inert coercion"); } };
    return key;
  }};
  return [calls, el.hidden, el.inert === true];
} finally {
  [window.String, Element.prototype.getAttributeNS, Element.prototype.setAttributeNS,
    Element.prototype.removeAttributeNS] = saved;
}"#,
    );
    assert_eq!(observed, json!([[true, false], "until-found", true]));
}

#[test]
fn only_the_element_own_null_namespace_attribute_is_reflected() {
    let observed = observe(
        r#"
const ancestor = document.createElement("section");
const child = document.createElement("button");
ancestor.append(child);
document.body.append(ancestor);
ancestor.inert = true;
child.setAttributeNS("urn:other", "n:inert", "yes");
child.setAttributeNS("urn:other", "n:hidden", "until-found");
const before = [ancestor.inert, child.inert, child.hidden];
child.inert = true;
child.hidden = "until-found";
const inside = [child.inert, child.hidden, child.getAttribute("inert"), child.getAttribute("hidden")];
child.inert = false;
child.hidden = false;
return [before, inside, child.inert, child.hidden, child.getAttributeNS("urn:other","inert"),
  child.getAttributeNS("urn:other","hidden"), ancestor.inert];"#,
    );
    assert_eq!(
        observed,
        json!([
            [true, false, false],
            [true, "until-found", "", "until-found"],
            false,
            false,
            "yes",
            "until-found",
            true
        ])
    );
}

/// Chrome 159.0.8154.112 on Linux gives these texts. It has none of the shorthands of drafts that
/// would hold two of the properties, such as `min-size`.
#[test]
fn an_own_style_keeps_the_properties_that_no_browser_joins() {
    let observed = observe(
        r#"
return [["minWidth", "minHeight"], ["maxWidth", "maxHeight"],
  ["borderTopLeftRadius", "borderTopRightRadius"],
  ["marginTop", "marginRight", "marginBottom", "marginLeft"]].map(names => {
  const el = document.createElement("div");
  for (const name of names) el.style[name] = "4px";
  return [el.getAttribute("style"), el.style.cssText === el.getAttribute("style")];
});"#,
    );
    assert_eq!(
        observed,
        json!([
            ["min-width: 4px; min-height: 4px;", true],
            ["max-width: 4px; max-height: 4px;", true],
            [
                "border-top-left-radius: 4px; border-top-right-radius: 4px;",
                true
            ],
            ["margin: 4px;", true]
        ])
    );
}
