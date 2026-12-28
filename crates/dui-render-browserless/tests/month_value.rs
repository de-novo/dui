//! Numeric month conversion through the bundled Window worker.
mod support;

use dui_ports::{BrowserlessExecutionJob, Renderer};
use dui_render_browserless::BrowserlessRenderer;
use serde_json::json;
use std::fs;
use support::observe;

#[test]
fn the_live_month_reaches_the_form_and_settled_tree_at_both_sizes() {
    let dir = tempfile::tempdir().expect("built example");
    let html = dir.path().join("index.html");
    fs::write(
        &html,
        r#"<!doctype html><form><input type="month" name="period" value="2001-03"></form>
<script src="app.js"></script>"#,
    )
    .expect("document");
    fs::write(
        dir.path().join("app.js"),
        r#"
const form = document.querySelector("form");
const input = form.elements.period;
input.valueAsNumber = -1;
form.addEventListener("submit", event => {
  event.preventDefault();
  form.dataset.period = new FormData(form).get("period");
  form.dataset.utc = input.valueAsDate.toISOString();
});
form.requestSubmit();
"#,
    )
    .expect("built script");
    for (width, height) in [(390, 844), (1440, 920)] {
        let result = BrowserlessRenderer::new()
            .execute_browserless(&BrowserlessExecutionJob {
                artifact_root: dir.path().to_owned(),
                html: html.clone(),
                width,
                height,
                document_scripts: true,
                state: json!({"environment": {}}),
                ..BrowserlessExecutionJob::default()
            })
            .expect("execute document")
            .output;
        assert_eq!(result["completedWithoutFatalError"], true, "{result}");
        assert_eq!(result["errors"], json!([]));
        let form = &result["tree"]["children"][1]["children"][0];
        assert_eq!(form["attributes"]["data-period"], "1969-12");
        assert_eq!(form["attributes"]["data-utc"], "1969-12-01T00:00:00.000Z");
        let input = &form["children"][0];
        assert_eq!(input["attributes"]["value"], "2001-03");
        assert_eq!(
            input["control"]["value"],
            json!({"value":"1969-12", "source":"property"})
        );
    }
}

#[test]
fn month_numbers_cross_both_year_boundaries_in_each_window() {
    let rows = observe(
        r#"
const nested = frames[0].document.createElement("iframe");
frames[0].document.body.append(nested);
return [window, frames[0], nested.contentWindow].map(w => {
  const i = w.document.createElement("input");
  i.type = "month";
  return [-25,-24,-23,-13,-12,-11,-1,0,1,11,12,13].map(n => {
    i.valueAsNumber = n;
    const date = i.valueAsDate;
    return [i.value, i.valueAsNumber, date instanceof w.Date,
      date.toISOString() === i.value + "-01T00:00:00.000Z"];
  });
});"#,
    );
    let expected = json!([
        ["1967-12", -25, true, true],
        ["1968-01", -24, true, true],
        ["1968-02", -23, true, true],
        ["1968-12", -13, true, true],
        ["1969-01", -12, true, true],
        ["1969-02", -11, true, true],
        ["1969-12", -1, true, true],
        ["1970-01", 0, true, true],
        ["1970-02", 1, true, true],
        ["1970-12", 11, true, true],
        ["1971-01", 12, true, true],
        ["1971-02", 13, true, true]
    ]);
    assert_eq!(rows, json!([expected, expected, expected]));
}

#[test]
fn null_fractional_and_out_of_range_writes_have_consistent_readbacks() {
    let rows = observe(
        r#"
const i = document.createElement("input");
i.type = "month";
return [null, -0, -0.49, -0.5, -12.5, 11.5, "-13", -23628, -22441, 96360, 3285488,
  -23629, 3285489, Number.MAX_VALUE, undefined, NaN].map(n => {
  i.value = "2000-01";
  i.valueAsNumber = n;
  return [i.value, String(i.valueAsNumber), i.valueAsDate?.toISOString() ?? null];
});"#,
    );
    let epoch = json!(["1970-01", "0", "1970-01-01T00:00:00.000Z"]);
    let empty = json!(["", "NaN", null]);
    assert_eq!(
        rows,
        json!([
            epoch,
            epoch,
            epoch,
            ["1969-12", "-1", "1969-12-01T00:00:00.000Z"],
            ["1968-12", "-13", "1968-12-01T00:00:00.000Z"],
            ["1971-01", "12", "1971-01-01T00:00:00.000Z"],
            ["1968-12", "-13", "1968-12-01T00:00:00.000Z"],
            ["0001-01", "-23628", "0001-01-01T00:00:00.000Z"],
            ["0099-12", "-22441", "0099-12-01T00:00:00.000Z"],
            ["10000-01", "96360", "+010000-01-01T00:00:00.000Z"],
            ["275760-09", "3285488", "+275760-09-01T00:00:00.000Z"],
            empty,
            empty,
            empty,
            empty,
            empty
        ])
    );
}

#[test]
fn only_successful_writes_dirty_the_value_until_reset() {
    let rows = observe(
        r#"
return [window, frames[0]].map(w => {
  const form = w.document.createElement("form");
  const events = [];
  for (const e of ["input", "change"]) form.addEventListener(e, () => events.push(e));
  const rows = [-1, NaN, -23629, Infinity, -Infinity, Symbol("month"), 0n].map(n => {
    const i = w.document.createElement("input");
    i.name = "m";
    i.type = "month";
    i.defaultValue = "1969-12";
    form.replaceChildren(i);
    let failed = false;
    try { i.valueAsNumber = n; } catch (e) { failed = e instanceof w.TypeError; }
    const clone = i.cloneNode(true);
    clone.defaultValue = "1999-11";
    i.defaultValue = "2020-05";
    const current = new w.FormData(form).get("m");
    form.reset();
    return [failed, current, clone.value, i.value];
  });
  return [rows, events];
});"#,
    );
    let same = json!([false, "1969-12", "1969-12", "2020-05"]);
    let cleared = json!([false, "", "", "2020-05"]);
    let rejected = json!([true, "2020-05", "1999-11", "2020-05"]);
    let expected = json!([
        [
            same, cleared, cleared, rejected, rejected, rejected, rejected
        ],
        []
    ]);
    assert_eq!(rows, json!([expected, expected]));
}

#[test]
fn infinite_writes_use_the_original_error_from_the_input_window() {
    let rows = observe(
        r#"
return [window, frames[0]].map(w => {
  const i = w.document.createElement("input");
  i.type = "month";
  i.defaultValue = "2001-03";
  const original = Object.getOwnPropertyDescriptor(w, "TypeError");
  let reads = 0;
  Object.defineProperty(w, "TypeError", {
    configurable: true, get() { ++reads; return Error; }
  });
  try {
    i.valueAsNumber = Infinity;
  } catch (e) {
    return [e instanceof original.value, reads, i.value];
  } finally {
    Object.defineProperty(w, "TypeError", original);
  }
});"#,
    );
    assert_eq!(rows, json!([[true, 0, "2001-03"], [true, 0, "2001-03"]]));
}

#[test]
fn the_setter_observes_type_changes_during_conversion_without_reading_page_getters() {
    let rows = observe(
        r#"
const i = document.createElement("input");
const descriptor = key => Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, key);
const write = descriptor("valueAsNumber").set;
const read = () => [descriptor("value").get.call(i), descriptor("valueAsNumber").get.call(i)];
const calls = [];
for (const key of ["type", "value", "valueAsNumber", "valueAsDate", "defaultValue", "getAttribute"]) {
  Object.defineProperty(i, key, { get() { calls.push(key); throw Error(key); } });
}
const rows = [];
for (const type of ["month", "number", "month"]) {
  write.call(i, { [Symbol.toPrimitive](hint) {
    calls.push(hint);
    i.setAttribute("type", type);
    return -13;
  }});
  rows.push(read());
}
const marker = {};
try { write.call(i, { valueOf() { throw marker; } }); } catch (e) { rows.push(e === marker); }
try { write.call({}, { valueOf() { calls.push("invalid"); } }); } catch (e) {
  rows.push(e instanceof TypeError);
}
return [rows, read(), calls];"#,
    );
    let month = json!(["1968-12", -13]);
    assert_eq!(
        rows,
        json!([
            [month, ["-13", -13], month, true, true],
            month,
            ["number", "number", "number"]
        ])
    );
}

#[test]
fn stepping_and_validation_use_the_same_month_without_changing_other_types() {
    let rows = observe(
        r#"
const i = document.createElement("input");
i.type = "month";
const validity = i.validity;
i.value = "1970-01";
i.stepDown();
const rows = [[i.value, i.valueAsNumber]];
i.stepDown(12);
rows.push([i.value, i.valueAsNumber]);
i.stepUp();
rows.push([i.value, i.valueAsNumber]);
i.min = "1969-01";
i.max = "1970-01";
i.step = "2";
for (const n of [-13, -12, -1, 0, 1]) {
  i.valueAsNumber = n;
  rows.push([i.value, validity.rangeUnderflow, validity.rangeOverflow, validity.stepMismatch]);
}
i.type = "date";
i.valueAsNumber = -1;
rows.push([i.value, i.valueAsNumber]);
i.type = "text";
try { i.valueAsNumber = -1; } catch (e) { rows.push([e.name, i.value]); }
return rows;"#,
    );
    assert_eq!(
        rows,
        json!([
            ["1969-12", -1],
            ["1968-12", -13],
            ["1969-01", -12],
            ["1968-12", true, false, true],
            ["1969-01", false, false, false],
            ["1969-12", false, false, true],
            ["1970-01", false, false, false],
            ["1970-02", false, true, true],
            ["1969-12-31", -86400000],
            ["InvalidStateError", "1969-12-31"]
        ])
    );
}
