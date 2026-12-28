//! Range state in a built document, observed through the bundled Window worker.
mod support;

use dui_ports::{BrowserlessExecutionJob, Renderer};
use dui_render_browserless::BrowserlessRenderer;
use serde_json::{Value, json};
use std::fs;
use support::observe;

#[test]
fn parser_order_and_detached_markup_twins_use_the_final_constraints() {
    let root = tempfile::tempdir().expect("built document");
    let html = root.path().join("index.html");
    fs::write(
        &html,
        r#"<!doctype html><form>
<input type=range name=a min=0 max=7 step=2>
<input value=3 step=2 type=range name=b max=10 min=0>
<input type=range name=c value=3 min=0 max=10 step=2>
<input type=range name=d max=10 step=2 value=3>
</form><script src="app.js"></script>"#,
    )
    .expect("HTML");
    fs::write(
        root.path().join("app.js"),
        r#"
const f = document.querySelector("form");
f.elements.c.value = "7";
f.elements.d.valueAsNumber = 4;
f.dataset.entries = Array.from(new FormData(f).values()).join(",");
"#,
    )
    .expect("script");
    for (width, height) in [(390, 844), (1440, 920)] {
        let result = BrowserlessRenderer::new()
            .execute_browserless(&BrowserlessExecutionJob {
                artifact_root: root.path().to_owned(),
                html: html.clone(),
                width,
                height,
                document_scripts: true,
                state: json!({"environment": {}}),
                ..BrowserlessExecutionJob::default()
            })
            .expect("execute built script")
            .output;
        assert_eq!(result["completedWithoutFatalError"], true, "{result}");
        assert_eq!(result["errors"], json!([]));
        let form = &result["tree"]["children"][1]["children"][0];
        assert_eq!(form["attributes"]["data-entries"], "4,4,8,5", "{form}");
        let controls: Vec<&Value> = form["children"]
            .as_array()
            .expect("form children")
            .iter()
            .filter(|node| node["tag"] == "input")
            .map(|node| &node["control"]["value"])
            .collect();
        assert_eq!(
            json!(controls),
            json!([
                {"source":"markup","value":"4"},
                {"source":"markup","value":"4"},
                {"source":"property","value":"8"},
                {"source":"property","value":"5"}
            ])
        );
    }
}

#[test]
fn fractional_ties_invalid_tokens_and_step_bases_use_the_same_live_state() {
    let observed = observe(
        r#"
const input = document.createElement("input");
const validity = input.validity;
input.type = "range";
const read = () => [input.value, input.valueAsNumber, validity.stepMismatch,
  validity.valid, input.validity === validity];
const rows = [read()];
input.min = "0";
input.max = "10";
input.step = "2";
input.value = "3";
rows.push(read());
input.min = "-1";
input.max = "1";
input.step = "1e-1";
for (const v of ["-.15", "0.15", "0.14999999999999997", ".3", "1.1", "-2"]) {
  input.value = v;
  rows.push(read());
}
input.min = ".1";
input.max = ".4";
for (const v of ["", null, " 0.1", "+.1", "1.", "1e+", "3\0", "1e99999",
                 "4" + "0".repeat(4096) + "x"]) {
  input.value = v;
  rows.push(read());
}
input.step = "AnY";
input.valueAsNumber = NaN;
rows.push(read());
input.value = "2.39e-1";
rows.push(read());
input.step = "0";
rows.push(read());
return rows;"#,
    );
    let mut expected = vec![50., 4., -0.1, 0.2, 0.1, 0.3, 1., -1.];
    expected.extend(std::iter::repeat_n(0.3, 9));
    expected.extend([0.25, 0.239, 0.1]);
    let rows = observed.as_array().expect("range observations");
    assert_eq!(rows.len(), expected.len());
    for (row, number) in rows.iter().zip(expected) {
        assert_eq!(row[0], number.to_string());
        assert_eq!(row[1].as_f64(), Some(number));
        assert_eq!(json!([row[2], row[3], row[4]]), json!([false, true, true]));
    }
}

#[test]
fn clone_and_reset_preserve_the_difference_between_default_and_dirty_values() {
    let observed = observe(
        r#"
const form = document.createElement("form");
form.innerHTML = '<input type=range min=0 max=10 step=2 value=3 name=field>';
document.body.append(form);
const input = form.firstElementChild;
const clean = input.cloneNode();
clean.defaultValue = "1";
input.value = input.value;
input.defaultValue = "7";
const copy = input.cloneNode(true);
copy.setAttribute("value", "5");
form.append(clean, copy);
const read = () => [Array.from(new FormData(form).getAll("field")),
  [...form.elements].map(e => e.defaultValue)];
const events = [];
for (const type of ["input", "change", "reset"]) {
  form.addEventListener(type, () => events.push([type, input.value]));
}
const rows = [read()];
copy.step = "3";
copy.min = "1";
input.max = "3";
clean.valueAsNumber = 9;
clean.defaultValue = "3";
rows.push(read());
form.addEventListener("reset", e => e.preventDefault(), {once:true});
form.reset();
rows.push(read());
form.reset();
rows.push(read());
input.removeAttribute("value");
copy.defaultValue = "9";
rows.push(read());
return [rows, events];"#,
    );
    let edited = json!([["2", "10", "4"], ["7", "3", "5"]]);
    assert_eq!(
        observed,
        json!([
            [
                [["4", "2", "4"], ["7", "1", "5"]],
                edited,
                edited,
                [["2", "4", "4"], ["7", "3", "5"]],
                [["2", "4", "10"], ["", "3", "9"]]
            ],
            [["reset", "2"], ["reset", "2"]]
        ])
    );
}

#[test]
fn type_changes_keep_other_value_modes_and_validity_flags_live() {
    let observed = observe(
        r#"
const form = document.createElement("form");
const input = document.createElement("input");
form.append(input);
input.name = "amount";
input.min = "0";
input.max = "10";
input.step = "2";
input.value = "3";
const state = input.validity;
const invalid = [];
form.addEventListener("invalid", e => invalid.push(e.target === input), true);
const read = () => [input.value, state.stepMismatch, state.customError, input.validity === state,
  form.checkValidity(), new FormData(form).get("amount")];
input.type = "range";
const rows = [read()];
input.setCustomValidity("stop");
rows.push(read());
input.disabled = true;
rows.push(read());
input.disabled = false;
input.setCustomValidity("");
input.type = "number";
input.value = "3";
rows.push(read());
input.type = "range";
rows.push(read());
input.type = "text";
input.value = "text";
rows.push(read());
input.type = "range";
rows.push(read());
input.type = "checkbox";
input.value = "7";
input.type = "range";
input.defaultValue = "3";
rows.push(read());
return [rows, invalid];"#,
    );
    let aligned = json!(["4", false, false, true, true, "4"]);
    assert_eq!(
        observed,
        json!([
            [
                aligned,
                ["4", false, true, true, false, "4"],
                ["4", false, true, true, true, null],
                ["3", true, false, true, false, "3"],
                aligned,
                ["text", false, false, true, true, "text"],
                ["6", false, false, true, true, "6"],
                aligned
            ],
            [true, true]
        ])
    );
}

#[test]
fn numerical_assignment_and_stepping_use_live_attributes_after_conversion() {
    let observed = observe(
        r#"
const input = document.createElement("input");
Object.assign(input, {type:"range", min:"-.3", max:".32", step:".1"});
const calls = [];
const events = [];
input.oninput = input.onchange = e => events.push(e.type);
const read = () => [input.value, input.valueAsNumber, input.validity.valid];
input.valueAsNumber = -.15;
const rows = [read()];
input.stepUp(2);
rows.push(read());
input.stepDown({valueOf(){calls.push("count"); input.step = ".2"; return 2;}});
rows.push(read());
input.value = { toString(){calls.push("string"); input.min = "0"; return ".1";} };
rows.push(read());
input.valueAsNumber = { valueOf(){calls.push("number"); input.max = "1"; return .3;} };
rows.push(read());
input.stepUp(2147483647);
rows.push(read());
input.stepDown(4294967297);
rows.push(read());
const marker = {};
try { input.valueAsNumber = {valueOf(){throw marker}}; } catch (e) { calls.push(e === marker); }
rows.push(read());
return [rows, calls, events];"#,
    );
    assert_eq!(
        observed,
        json!([
            [
                ["-0.1", -0.1, true],
                ["0.1", 0.1, true],
                ["-0.3", -0.3, true],
                ["0.2", 0.2, true],
                ["0.4", 0.4, true],
                ["1", 1, true],
                ["0.8", 0.8, true],
                ["0.8", 0.8, true]
            ],
            ["count", "string", "number", true],
            []
        ])
    );
}

#[test]
fn reactions_see_the_selected_value_and_only_authored_attributes_mutate() {
    let observed = observe(
        r#"
const changes = [];
customElements.define("demo-range", class extends HTMLInputElement {
  static get observedAttributes() { return ["type", "step", "value", "max"]; }
  attributeChangedCallback(name, old, value) {
    changes.push([name, old, value, this.value, this.validity.stepMismatch]);
  }
}, {extends:"input"});
const input = document.createElement("input", {is:"demo-range"});
input.min = "0";
const records = new MutationObserver(() => {});
records.observe(input, {attributes:true, attributeOldValue:true});
input.max = "10";
input.step = "2";
input.defaultValue = "3";
input.type = "range";
input.value = "7";
input.setAttribute("max", "7");
input.step = "2";
return [changes, records.takeRecords().map(r => [r.attributeName,r.oldValue]), input.value];"#,
    );
    assert_eq!(
        observed,
        json!([
            [
                ["max", null, "10", "", false],
                ["step", null, "2", "", false],
                ["value", null, "3", "3", false],
                ["type", null, "range", "4", false],
                ["max", "10", "7", "6", false],
                ["step", "2", "2", "6", false]
            ],
            [
                ["max", null],
                ["step", null],
                ["value", null],
                ["type", null],
                ["max", "10"],
                ["step", "2"]
            ],
            "6"
        ])
    );
}

#[test]
fn frame_errors_use_the_local_intrinsics_and_leave_the_control_unchanged() {
    let observed = observe(
        r#"
const fresh = frames[0].document.createElement("iframe");
frames[0].document.body.append(fresh);
return [window, frames[0], fresh.contentWindow].map(page => {
  const input = page.document.createElement("input");
  Object.assign(input, {type:"range", min:"0", max:"10", step:"2", value:"3"});
  const before = input.value;
  const Type = page.TypeError, Exception = page.DOMException;
  input.step = "AnY";
  const names = [];
  for (const run of [() => input.stepUp(), () => input.stepDown(0),
      () => { input.valueAsNumber = Infinity; }, () => { input.valueAsNumber = -Infinity; }]) {
    try { run(); } catch (e) {
      names.push([e.name, e.constructor === (e.name === "TypeError" ? Type : Exception)]);
    }
  }
  let converted = false;
  try { page.HTMLInputElement.prototype.stepUp.call({}, { valueOf(){ converted = true; } }); }
  catch (e) { names.push([e.name, e.constructor === Type]); }
  return [before, input.value, converted, names];
});"#,
    );
    let expected = json!([
        "4",
        "4",
        false,
        [
            ["InvalidStateError", true],
            ["InvalidStateError", true],
            ["TypeError", true],
            ["TypeError", true],
            ["TypeError", true]
        ]
    ]);
    assert_eq!(observed, json!([expected, expected, expected]));
}

#[test]
fn infinite_number_is_rejected_before_type_applicability_in_the_inputs_realm() {
    let observed = observe(
        r#"
return [window, frames[0]].map(page => {
  const input = page.document.createElement("input");
  const failures = [];
  for (const type of ["range", "number", "text", "checkbox"]) {
    input.type = type;
    input.value = "42";
    for (const value of [Infinity, -Infinity]) {
      try { input.valueAsNumber = value; }
      catch (error) { failures.push(error.constructor === page.TypeError && input.value === "42"); }
    }
  }
  input.type = "text";
  try { input.valueAsNumber = NaN; }
  catch (error) { failures.push(error.name === "InvalidStateError" && error instanceof page.DOMException); }
  return failures;
});"#,
    );
    assert_eq!(observed, json!(vec![vec![true; 9]; 2]));
}

#[test]
fn entering_range_preserves_successful_native_writes_until_form_reset() {
    let observed = observe(
        r#"
const form = document.createElement("form");
form.innerHTML = '<input name=n type=number min=0 max=10 value=3>';
const n = form.elements.n;
const run = (edit) => {
  n.type = "number";
  n.step = "1";
  n.defaultValue = "3";
  form.reset();
  edit(n);
  const copy = n.cloneNode();
  n.defaultValue = "8";
  const before = n.value;
  n.type = copy.type = "range";
  const submitted = new FormData(form).get("n");
  form.reset();
  return [before, copy.value, submitted, n.value];
};
return [
  run(i => i.stepUp()),
  run(i => i.stepDown()),
  run(i => i.stepUp(0)),
  run(i => { i.step = "any"; try { i.stepUp(); } catch {} }),
  run(i => { i.valueAsNumber = 6; }),
  run(i => { i.type = "date"; i.valueAsDate = new Date(0); }),
  run(i => { i.type = "time"; i.valueAsDate = null; })
];"#,
    );
    assert_eq!(
        observed,
        json!([
            ["4", "4", "4", "8"],
            ["2", "2", "2", "8"],
            ["3", "3", "3", "8"],
            ["8", "3", "8", "8"],
            ["6", "6", "6", "8"],
            ["1970-01-01", "5", "5", "8"],
            ["", "5", "5", "8"]
        ])
    );
}
