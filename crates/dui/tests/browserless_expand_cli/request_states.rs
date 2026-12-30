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

/// An application that asks its backend first and shows its page only then. `hidden` is what it
/// puts on the page before.
fn late_start(hidden: &str) -> String {
    format!(
        r#"
const start = (text) => {{
  const main = document.createElement('main');
  main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
  const result = main.appendChild(document.createElement('p'));
  result.id = 'result';
  result.textContent = text;
  document.body.appendChild(main);
}};
{hidden}
fetch('/api/me').then(() => start('Welcome'), () => start('Offline'));
"#
    )
}

/// Makes the component of the fixture a screen.
fn add_screen(root: &Path) {
    let path = root.join("model/source-model.json");
    let mut model = report_json(&path);
    model["screens"] = json!([{
        "id": "route:/demo",
        "name": "Demo",
        "route": "/demo",
        "component": "src/routes/login.tsx#LoginCard",
        "origin": "syntax",
        "location": model["components"][0]["location"],
    }]);
    fs::write(path, model.to_string()).expect("model");
}

/// The execution and the model of the screen when no state is asked for.
fn card(root: &Path) -> (Value, Value) {
    let out = root.join("card.json");
    let (response, stderr) = run_expand(root, &out, &["--execute"]);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    (response["execution"].clone(), report_json(&out))
}

#[test]
fn a_card_whose_default_state_draws_nothing_shows_the_first_that_draws() {
    let empty_page = "const main = document.createElement('main');
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
document.body.appendChild(main);";
    // Nothing at all, and an element that nobody can see.
    for hidden in ["", empty_page] {
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_fixture(root, &late_start(hidden));
        add_screen(root);
        let (execution, model) = card(root);
        let shown = &model["screens"][0]["shownState"];
        assert_eq!(shown["name"], "default@error", "{execution}");
        assert_eq!(
            shown["reason"], "it draws nothing while it waits for GET /api/me",
            "{hidden}"
        );
        assert!(model.to_string().contains("Offline"));
        assert_eq!(
            execution["evidence"]["requestStates"],
            json!(["default@loading", "default@error"])
        );

        // A state that is asked for by its name is shown as it is.
        let out = root.join("default.json");
        let (response, _) = run_expand(root, &out, &["--execute", "--state", "default"]);
        let model = report_json(&out);
        assert_eq!(model["screens"][0]["shownState"], Value::Null);
        assert!(!model.to_string().contains("Offline"));
        let reason = &response["execution"]["evidence"]["drawsNothing"];
        assert_eq!(reason, &shown["reason"]);

        // An answer lets the page start by itself.
        answer_items(root, json!({"body": []}));
        let path = root.join("inputs.json");
        let inputs = fs::read_to_string(&path).expect("inputs");
        fs::write(&path, inputs.replace("/api/items", "/api/me")).expect("inputs");
        let (_, model) = card(root);
        assert!(model.to_string().contains("Welcome"));
        assert_eq!(model["screens"][0]["shownState"], Value::Null);
    }
}

/// A page that shows `piece` and draws the rest when its first request has ended.
fn page_beside(piece: &str) -> String {
    late_start(&format!(
        "const shell = document.body.appendChild(document.createElement('main'));
shell.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const piece = shell.appendChild(document.createElement('div'));
piece.style.cssText = 'position: fixed; background: #336699; {piece}';"
    ))
}

/// The card of [`page_beside`].
fn card_beside(piece: &str) -> (Value, Value) {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_fixture(root, &page_beside(piece));
    add_screen(root);
    card(root)
}

#[test]
fn a_button_in_a_corner_does_not_hide_that_the_page_waits() {
    let (execution, model) = card_beside("right: 12px; bottom: 12px; width: 40px; height: 40px");
    let shown = &model["screens"][0]["shownState"];
    assert_eq!(shown["name"], "default@error", "{execution}");
    assert_eq!(
        shown["reason"],
        "it draws only pieces at the edge of the window while it waits for GET /api/me"
    );
    assert!(model.to_string().contains("Offline"));
}

/// The shapes of an icon have the coordinates of its `viewBox`.
#[test]
fn an_icon_in_a_corner_is_no_page() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    let place = "right: 12px; bottom: 12px; width: 40px; height: 40px";
    let page = page_beside(place).replace(
        "piece.style.cssText",
        "piece.innerHTML = '<svg width=\"40\" height=\"40\" viewBox=\"-5000 -5000 10000 10000\"><g><rect x=\"-5000\" y=\"-5000\" width=\"10000\" height=\"10000\"/></g></svg>';
piece.style.cssText",
    );
    write_fixture(root, &page);
    add_screen(root);
    let (execution, model) = card(root);
    let shown = &model["screens"][0]["shownState"];
    assert_eq!(shown["name"], "default@error", "{execution}");
}

#[test]
fn a_loading_sign_and_a_layer_over_the_window_keep_their_picture() {
    for piece in [
        "left: 50%; top: 50%; width: 40px; height: 40px; transform: translate(-50%, -50%)",
        "inset: 0",
    ] {
        let (execution, model) = card_beside(piece);
        assert_eq!(model["screens"][0]["shownState"], Value::Null, "{piece}");
        assert_eq!(
            execution["evidence"]["drawsEdgePieces"],
            Value::Null,
            "{piece}"
        );
        assert!(!model.to_string().contains("Offline"), "{piece}");
    }
}
