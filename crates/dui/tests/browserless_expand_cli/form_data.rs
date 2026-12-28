//! Observe synchronous formdata dispatch through the executed component.

use crate::expanded::{expanded_text_by_id, report_json};
use crate::fixture::{run_expand_with_size, write_fixture};
use serde_json::json;
use std::fs;

#[test]
fn form_data_copies_the_edited_entries_after_bubbling_without_submitting() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_fixture(
        root,
        r#"
const main = document.createElement("main");
main.setAttribute("data-dui-component", "src/routes/login.tsx#LoginCard");
main.innerHTML = '<form><input name="tag" value="red"><input name="draft" value="yes">' +
  '<input name="tag" value="blue"><button name="action" value="save">Save</button></form>';
document.body.append(main);
const form = main.querySelector("form");
const trace = [];
const entries = data => Array.from(data, pair => pair.join("=")).join("&");
let live;
form.addEventListener("formdata", event => {
  live = event.formData;
  trace.push(entries(live));
  live.delete("draft");
  live.append("tag", "green");
});
main.addEventListener("formdata", event => {
  trace.push(entries(event.formData));
  event.formData.set("action", "publish");
});
const result = new FormData(form, form.querySelector("button"));
trace.push(entries(result));
live.set("tag", "late");
result.delete("action");
for (const [id, value] of [
  ["dispatch", trace.join(" > ")],
  ["event-list", entries(live)],
  ["result-list", entries(result)]
]) {
  const line = document.createElement("p");
  line.id = id;
  line.textContent = value;
  main.append(line);
}
// Insertion queues an observer delivery. A later IDL write wins even if the
// original content attribute remains on the newly inserted form.
const box = document.createElement('div');
box.innerHTML = `<form onformdata="event.formData.append('x','initial')"></form>
  <form onformdata="event.formData.append('x','initial')"></form>`;
main.append(box);
const [changed, cleared] = box.querySelectorAll("form");
changed.onformdata = event => event.formData.append("x","replacement");
cleared.onformdata = null;
Promise.resolve().then(() => {
  const line = document.createElement("p");
  line.id = "after-insertion";
  const read = form => new FormData(form).get("x") ?? "cleared";
  line.textContent = [read(changed), read(cleared)].join("/");
  main.append(line);
});
"#,
    );

    for (width, height) in [(390, 844), (1440, 920)] {
        let out = root.join(format!("expanded-{width}.json"));
        let report_path = root.join(format!("report-{width}.json"));
        let (response, stderr) = run_expand_with_size(
            root,
            &out,
            width,
            height,
            &[
                "--execute",
                "--execution-report",
                report_path.to_str().expect("report path"),
            ],
        );
        assert_eq!(response["status"], "ok", "{stderr}");
        assert_eq!(response["execution"]["status"], "executed", "{response}");

        let expanded = fs::read_to_string(out).expect("expanded model");
        for (id, expected) in [
            (
                "dispatch",
                concat!(
                    "tag=red&draft=yes&tag=blue&action=save > ",
                    "tag=red&tag=blue&action=save&tag=green > ",
                    "tag=red&tag=blue&action=publish&tag=green"
                ),
            ),
            ("event-list", "tag=late&action=publish"),
            ("after-insertion", "replacement/cleared"),
            ("result-list", "tag=red&tag=blue&tag=green"),
        ] {
            let observed = expanded_text_by_id(&expanded, "src/routes/login.tsx#LoginCard", id);
            assert_eq!(observed.as_deref(), Some(expected), "{width}×{height} {id}");
        }

        let report = report_json(&report_path);
        assert_eq!(report["input"]["width"], width);
        assert_eq!(report["input"]["height"], height);
        assert_eq!(report["settled"], true);
        assert_eq!(report["errors"], json!([]));
        for kind in ["answered", "pending", "failed"] {
            assert_eq!(
                report["network"][kind],
                json!([]),
                "{width}×{height} {kind}"
            );
        }
    }
}
