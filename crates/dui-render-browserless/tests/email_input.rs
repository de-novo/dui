//! Exercise the live HTML control, its owning form and its Window in the bundled worker.
mod support;
use serde_json::json;
use support::observe;

#[test]
fn distinguish_empty_controls_from_empty_addresses_after_sanitization() {
    let observed = observe(
        r#"
const x = document.createElement("input");
x.type = "email";
x.multiple = true;
const validity = x.validity;
const rows = ["", " \t\f\r\n ", "a@b", ",", ",a@b", "a@b,", "a@b, \t\r\n",
  "a@b,,", "a@b, \f ,c@d", " a\r\n@b\t, \fc@d ", "a\t@b,c@d",
  "a@b,bad", "a@b,a@b", ".a..b.@c,user@localhost"].map(value => {
  x.value = value;
  return [x.value, validity.typeMismatch, validity.valid, x.checkValidity()];
});
x.multiple = false;
for (const value of [" a\r\n@b ", "a@b , c@d", "a@b,", "bad"]) {
  x.value = value;
  rows.push([x.value, validity.typeMismatch, validity.valid, x.checkValidity()]);
}
return [rows, x.validity === validity];"#,
    );
    let valid = |value: &str| json!([value, false, true, true]);
    let invalid = |value: &str| json!([value, true, false, false]);
    assert_eq!(
        observed,
        json!([
            [
                valid(""),
                valid(""),
                valid("a@b"),
                invalid(","),
                invalid(",a@b"),
                invalid("a@b,"),
                invalid("a@b,"),
                invalid("a@b,,"),
                invalid("a@b,,c@d"),
                valid("a@b,c@d"),
                invalid("a\t@b,c@d"),
                invalid("a@b,bad"),
                valid("a@b,a@b"),
                valid(".a..b.@c,user@localhost"),
                valid("a@b"),
                invalid("a@b , c@d"),
                invalid("a@b,"),
                invalid("bad"),
            ],
            true
        ])
    );
}

#[test]
fn the_end_of_a_long_list_and_unpaired_utf16_units_survive_the_host_boundary() {
    let observed = observe(
        r#"
const x = document.createElement("input");
x.type = "email";
x.multiple = true;
const prefix = "a@b,".repeat(2048);
return ["c@d", "", " \r\n", "c@d, e@f", "\u00a0", "\ud800"].map(tail => {
  x.value = prefix + tail;
  return [x.value.length, x.value.charCodeAt(x.value.length - 1), x.validity.typeMismatch];
});"#,
    );
    assert_eq!(
        observed,
        json!([
            [8195, 100, false],
            [8192, 44, true],
            [8192, 44, true],
            [8199, 102, false],
            [8193, 160, true],
            [8193, 55296, true],
        ])
    );
}

#[test]
fn required_pattern_and_custom_errors_stay_independent_on_the_same_validity_state() {
    let observed = observe(
        r#"
const x = document.createElement("input");
const v = x.validity;
x.type = "email";
x.required = x.multiple = true;
x.pattern = ".+@b";
const read = () => [x.validity === v, v.typeMismatch, v.valueMissing, v.patternMismatch,
  v.customError, v.valid, x.validationMessage !== ""];
const rows = [read()];
x.value = "a@b,";
rows.push(read());
x.setCustomValidity("blocked");
rows.push(read(), x.validationMessage);
x.value = "a@b,c@d";
rows.push(read());
x.value = "a@b,c@b";
rows.push(read());
x.setCustomValidity("");
rows.push(read());
x.value = null;
rows.push(read());
return rows;"#,
    );
    let missing = json!([true, false, true, false, false, false, true]);
    assert_eq!(
        observed,
        json!([
            missing,
            [true, true, false, false, false, false, true],
            [true, true, false, false, true, false, true],
            "blocked",
            [true, false, false, true, true, false, true],
            [true, false, false, false, true, false, true],
            [true, false, false, false, false, true, false],
            missing,
        ])
    );
}

#[test]
fn parsing_mode_changes_cloning_and_reset_preserve_source_and_current_values() {
    let observed = observe(
        r#"
const form = document.createElement("form");
form.innerHTML = '<input type=email value=" a@b , c@d " multiple><input type=email multiple value="a@b,">';
const [x, y] = form.elements;
const v = x.validity;
const read = input => [input.value, input.validity.typeMismatch];
const rows = [read(x), read(y)];
x.removeAttribute("multiple");
rows.push(read(x));
x.value = " a@b , c@d ";
x.setAttribute("multiple", "false");
rows.push(read(x));
x.multiple = false;
x.value = " a@b ,  c@d , ";
x.multiple = true;
rows.push(read(x));
const copy = x.cloneNode(true);
rows.push(read(copy), copy.validity !== v, copy.defaultValue);
x.type = "text";
rows.push(read(x));
x.value = " x@y, ";
x.type = "email";
rows.push(read(x));
x.defaultValue = " g\r\n@h , i@j ";
rows.push(read(x));
form.reset();
rows.push(read(x), x.validity === v, read(copy), x.defaultValue);
x.defaultValue = "a@b,";
rows.push(read(x));
return rows;"#,
    );
    assert_eq!(
        observed,
        json!([
            ["a@b,c@d", false],
            ["a@b,", true],
            ["a@b,c@d", true],
            ["a@b,c@d", false],
            ["a@b,c@d,", true],
            ["a@b,c@d,", true],
            true,
            " a@b , c@d ",
            ["a@b,c@d,", false],
            ["x@y,", true],
            ["x@y,", true],
            ["g@h,i@j", false],
            true,
            ["a@b,c@d,", true],
            " g\r\n@h , i@j ",
            ["a@b,", true],
        ])
    );
}

#[test]
fn native_validation_events_and_submission_follow_eligibility() {
    let observed = observe(
        r#"
const form = document.createElement("form");
form.innerHTML = '<input name="to" type="email" multiple>';
const x = form.elements[0];
const events = [];
for (const name of ["beforeinput", "input", "change", "invalid"]) {
  x.addEventListener(name, e => {
    events.push([e.type, e.isTrusted, e.bubbles, e.cancelable, e.composed, x.value]);
    e.preventDefault();
  });
}
form.addEventListener("submit", e => {
  e.preventDefault();
  events.push(["submit", new FormData(form).get("to")]);
});
x.value = " a@b , ";
const rows = [events.length, x.checkValidity()];
document.body.append(form);
const state = () => [x.validity.typeMismatch, x.validity.valid, x.willValidate,
  x.checkValidity(), form.checkValidity(), new FormData(form).get("to")];
x.disabled = true;
rows.push(state());
x.disabled = false;
x.readOnly = true;
rows.push(state());
x.readOnly = false;
rows.push(state(), form.reportValidity());
form.requestSubmit();
x.value = " a@b, c@d ";
form.requestSubmit();
return [rows, events];"#,
    );
    let invalid = json!(["invalid", true, false, true, false, "a@b,"]);
    assert_eq!(
        observed,
        json!([
            [
                0,
                false,
                [true, false, false, true, true, null],
                [true, false, false, true, true, "a@b,"],
                [true, false, true, false, false, "a@b,"],
                false,
            ],
            [
                invalid,
                invalid,
                invalid,
                invalid,
                invalid,
                ["submit", "a@b,c@d"]
            ]
        ])
    );
}

#[test]
fn all_windows_use_live_controls_without_calling_shadow_properties_or_converting_twice() {
    let observed = observe(
        r#"
const nested = frames[0].document.createElement("iframe");
frames[0].document.body.append(nested);
const pages = [window, frames[0], nested.contentWindow];
return pages.map((page, index) => {
  const other = pages[(index+1)%pages.length];
  const x = page.document.createElement("input");
  const v = x.validity;
  const {get, set} = Object.getOwnPropertyDescriptor(other.HTMLInputElement.prototype, "value");
  const mismatch = Object.getOwnPropertyDescriptor(other.ValidityState.prototype, "typeMismatch").get;
  x.type = "email";
  const marker = {};
  let calls = 0;
  for (const name of ["type", "value", "multiple", "validity", "hasAttributeNS"]) {
    Object.defineProperty(x, name, {get() { throw marker; }});
  }
  set.call(x, {toString() { calls++; x.setAttribute("multiple", ""); return "a\r\n@b , "; }});
  const errors = [];
  for (const action of [
    () => set.call(x, {toString() { calls++; throw marker; }}),
    () => set.call({}, {toString() { calls++; return "bad"; }}),
    () => set.call(x, Symbol()),
    () => mismatch.call({}),
    () => x.stepUp(),
    () => { x.valueAsNumber = NaN; },
  ]) {
    try { action(); errors.push("none"); }
    catch (e) {
      const prototype = e.name === "TypeError" ? other.TypeError.prototype : page.DOMException.prototype;
      errors.push(e === marker ? "marker" : [e.name, Object.getPrototypeOf(e) === prototype]);
    }
  }
  return [get.call(x), calls, v instanceof page.ValidityState, mismatch.call(v),
    v.valid, x.checkValidity(), errors];
});"#,
    );
    let row = json!([
        "a@b,",
        2,
        true,
        true,
        false,
        false,
        [
            "marker",
            ["TypeError", true],
            ["TypeError", true],
            ["TypeError", true],
            ["InvalidStateError", true],
            ["InvalidStateError", true]
        ]
    ]);
    assert_eq!(observed, json!([row, row, row]));
}

#[test]
fn only_an_applicable_boolean_attribute_changes_email_mode() {
    let observed = observe(
        r#"
const x = document.createElement("input");
const validity = x.validity;
const read = () => [x.value, validity.typeMismatch, validity.valid];
x.type = "email";
x.value = " a@b , c@d ";
x.setAttributeNS("urn:example", "p:multiple", "");
const rows = [read()];
const observer = new MutationObserver(() => {});
observer.observe(x, {attributes:true});
x.multiple = true;
rows.push(read(), observer.takeRecords().map(r => r.attributeName));
x.type = "url";
x.value = "https://example.invalid/a,";
rows.push(read());
x.value = "not a URL";
rows.push(read());
x.type = "text";
x.value = " a@b , c@d ";
x.multiple = false;
x.multiple = true;
rows.push(read());
x.type = "email";
rows.push(read());
return rows;"#,
    );
    assert_eq!(
        observed,
        json!([
            ["a@b , c@d", true, false],
            ["a@b,c@d", false, true],
            ["multiple"],
            ["https://example.invalid/a,", false, true],
            ["not a URL", true, false],
            [" a@b , c@d ", false, true],
            ["a@b,c@d", false, true],
        ])
    );
}

#[test]
fn sanitizing_a_list_does_not_count_as_a_script_write() {
    let observed = observe(
        r#"
const rows = [];
for (const p of [
  "type=email value='a@b , c@d' multiple",
  "type=email multiple value='a@b , c@d'",
  "multiple value='a@b , c@d' type=email",
  "value='a@b , c@d' type=email multiple",
  "value='a@b , c@d' multiple type=email",
  "multiple type=email value='a@b , c@d'",
]) {
  const form = document.createElement("form");
  form.innerHTML = "<input " + p + ">";
  const input = form.elements[0];
  const copy = input.cloneNode(true);
  const edited = copy.cloneNode(true);
  edited.value = edited.value;
  const before = input.value;
  for (const item of [input, copy, edited]) item.defaultValue = "bad";
  rows.push([before, input.value, input.validity.typeMismatch, copy.value, edited.value]);
}
return rows;
"#,
    );
    assert_eq!(
        observed,
        json!(vec![json!(["a@b,c@d", "bad", true, "bad", "a@b,c@d"]); 6])
    );
}

#[test]
fn changing_modes_neither_reads_public_defaults_nor_writes_other_attributes() {
    let observed = observe(
        r#"
const x = document.createElement("input");
x.type = "email";
x.defaultValue = " a@b , c@d ";
const record = new MutationObserver(() => {});
record.observe(x, { attributes: true });
const validity = x.validity;
const events = [];
for (const type of ["input","change"]) x.addEventListener(type, () => events.push(type));
Object.defineProperty(x, "defaultValue", {get(){ throw Error("default getter"); }});
x.multiple = true;
const first = [x.value, validity.typeMismatch];
x.multiple = false;
return [first, x.value, validity.typeMismatch, x.getAttribute("value"),
  record.takeRecords().map(r => r.attributeName), events, x.validity === validity];
"#,
    );
    assert_eq!(
        observed,
        json!([
            ["a@b,c@d", false],
            "a@b,c@d",
            true,
            " a@b , c@d ",
            ["multiple", "multiple"],
            [],
            true
        ])
    );
}

#[test]
fn invalid_email_blocks_submit_and_the_handler_can_fix_the_next_attempt() {
    let observed = observe(
        r#"
const form = document.createElement("form");
form.innerHTML = "<input type=email required><button>Sign in</button>";
document.body.append(form);
const input = form.querySelector("input");
const events = [];
input.addEventListener("invalid", event => {
  events.push([event.type, event.bubbles, event.cancelable]);
  input.value = "user@example.test";
});
form.addEventListener("submit", event => {
  event.preventDefault();
  events.push(event.type);
});
form.requestSubmit();
form.requestSubmit();
return events;
"#,
    );
    assert_eq!(observed, json!([["invalid", false, true], "submit"]));
}

#[test]
fn patterns_use_the_worker_intrinsics_and_each_address() {
    let observed = observe(
        r#"
const input = document.createElement("input");
const read = (pattern, value) => {
  input.pattern = pattern;
  input.value = value;
  return input.validity.patternMismatch;
};
const rows = [read("[0-9]{6}", "12345"), read("[0-9]{6}", "123456"),
  read("[", "x"), read("a)|(?:b", "x")];
input.type = "email";
input.multiple = true;
rows.push(read(".+@b", "a@b,c@d"), read(".+@b", "a@b,c@b"));
const exec = RegExp.prototype.exec;
try {
  RegExp.prototype.exec = () => null;
  rows.push(input.validity.patternMismatch);
} finally { RegExp.prototype.exec = exec; }
return rows;
"#,
    );
    assert_eq!(
        observed,
        json!([true, false, false, false, true, false, false])
    );
}
