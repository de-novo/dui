//! The states of a screen whose requests wait, fail or are answered with empty lists.

use crate::expanded::{expanded_text_by_id, report_json};
use crate::fixture::{run_expand, write_fixture};
use serde_json::{Value, json};
use std::{fs, path::Path};

/// A screen with a design for every way its one request can go.
const LIST: &str = r#"
const main = document.body.appendChild(document.createElement('main'));
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const result = main.appendChild(document.createElement('p'));
result.id = 'result';
result.textContent = 'Loading';
fetch('/api/items', { headers: { accept: 'application/json' } })
  .then((response) => {
    if (!response.ok) throw new Error(response.status + ' ' + response.headers.get('x-reason'));
    return response.json();
  })
  .then((items) => { result.textContent = items.length ? items.join() : 'Nothing here'; })
  .catch((error) => { result.textContent = 'Error: ' + error.message; });
"#;

/// The text the screen shows in `state`, the summary of its execution and the expanded model.
fn show(root: &Path, state: &str) -> (String, Value, Value) {
    let out = root.join(format!("{state}.json"));
    let (response, stderr) = run_expand(root, &out, &["--execute", "--state", state]);
    let execution = response["execution"].clone();
    assert_eq!(execution["status"], "executed", "{stderr} {response}");
    let expanded = fs::read_to_string(&out).expect("expanded");
    let text = expanded_text_by_id(&expanded, "src/routes/login.tsx#LoginCard", "result")
        .expect("the text of the screen");
    (text, execution, report_json(&out))
}

fn answer_items(root: &Path, answer: Value) {
    let path = root.join("inputs.json");
    let mut inputs = report_json(&path);
    inputs["states"]["default"]["execution"]["resources"] = json!({"/api/items": answer});
    fs::write(path, inputs.to_string()).expect("inputs");
}

#[test]
fn a_screen_without_an_answer_offers_its_loading_and_its_error() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_fixture(root, LIST);
    let (text, execution, _) = show(root, "default");
    assert_eq!(text, "Loading");
    let offered = json!(["default@loading", "default@error"]);
    assert_eq!(execution["evidence"]["requestStates"], offered);
    let (text, execution, _) = show(root, "default@error");
    assert_eq!(text, "Error: Failed to fetch");
    assert_eq!(execution["evidence"]["requestStates"], offered);
}

#[test]
fn a_written_answer_has_every_state_and_is_named_as_mocked() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_fixture(root, LIST);
    answer_items(root, json!({"body": ["one", "two"]}));
    let (text, execution, model) = show(root, "default");
    assert_eq!(text, "one,two");
    assert_eq!(
        execution["evidence"]["requestStates"],
        json!(["default@loading", "default@error", "default@empty"])
    );
    assert_eq!(
        model["mockValues"],
        json!([{
            "expression": "execution.resources./api/items",
            "value": {"body": ["one", "two"]},
            "provenance": "mock: written in the selected state",
        }])
    );
    for (state, expected) in [
        ("default@loading", "Loading"),
        ("default@error", "Error: Failed to fetch"),
        ("default@empty", "Nothing here"),
    ] {
        assert_eq!(show(root, state).0, expected, "{state}");
    }
}

#[test]
fn a_written_error_shows_the_error_design() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_fixture(root, LIST);
    answer_items(
        root,
        json!({"status": 500, "headers": {"X-Reason": "broken"}, "body": {"message": "no"}}),
    );
    assert_eq!(show(root, "default").0, "Error: 500 broken");
}
