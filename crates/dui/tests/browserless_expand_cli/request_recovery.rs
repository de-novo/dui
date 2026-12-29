//! Request variants and recovery on one built screen.
use crate::expanded::{expanded_text_by_id, report_json};
use crate::fixture::write_fixture;
use crate::route_fixture::run_expand_screen_at;
use serde_json::{Value, json};
use std::fs;

const CARD: &str = "src/routes/login.tsx#LoginCard";
const CLIENT: &str = r#"
const main = document.body.appendChild(document.createElement('main'));
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const user = main.appendChild(document.createElement('p'));
user.id = 'user';
user.textContent = localStorage.getItem('account') ?? 'Guest';
const result = main.appendChild(document.createElement('p'));
result.id = 'items';
result.textContent = 'Loading';
async function load() {
  let response = await fetch('/api/items');
  if (response.status === 503 && response.headers.get('X-Retry') === 'once') {
    result.textContent = 'Retrying';
    response = await fetch('/api/items?retry=1');
  }
  const body = await response.json();
  result.textContent = response.ok ? body.join(', ') || 'Empty' : response.status + ' ' + body.message;
}
load().catch(error => { result.textContent = error.message; });
"#;

#[test]
fn one_screen_selects_request_states_and_recovers_from_a_written_failure() {
    let dir = tempfile::tempdir().expect("fixture");
    let root = dir.path();
    write_fixture(root, CLIENT);
    let source = root.join("model/source-model.json");
    let mut model = report_json(&source);
    model["screens"] = json!([{
        "id":"route:/demo", "route":"/demo", "name":"Demo", "component":CARD,
        "origin":"syntax", "location":model["components"][0]["location"]
    }]);
    fs::write(&source, model.to_string()).expect("screen");
    let path = root.join("inputs.json");
    let mut inputs = report_json(&path);
    let states = &mut inputs["states"];
    let rows = json!({"body":["Pear","Fig"]});
    let failure = json!({"status":503,"body":{"message":"Busy"}});
    states["default"]["execution"]["resources"] = json!({"/api/items":rows});
    for name in ["unavailable", "recover", "member", "written-empty"] {
        states[name] = states["default"].clone();
    }
    states["unavailable"]["execution"]["resources"]["/api/items"] = failure.clone();
    let mut retry = failure.clone();
    retry["headers"] = json!({"X-Retry":"once"});
    let recovered = json!({"body":["Plum"]});
    states["recover"]["execution"]["resources"] = json!({
        "/api/items":retry, "/api/items?retry=1":recovered
    });
    states["written-empty"]["execution"]["resources"]["/api/items"]["body"] = json!([]);
    states["member"]["execution"]["storage"] = json!({"account":"fixture-user"});
    fs::write(&path, inputs.to_string()).expect("states");

    for viewport in [(390, 844), (1440, 920)] {
        for (run, (state, expected)) in [
            ("default", "Pear, Fig"),
            ("default@loading", "Loading"),
            ("written-empty", "Empty"),
            ("default@empty", "Empty"),
            ("default@error", "Failed to fetch"),
            ("unavailable", "503 Busy"),
            ("recover", "Plum"),
            ("member", "Pear, Fig"),
            ("default", "Pear, Fig"),
        ]
        .into_iter()
        .enumerate()
        {
            let stem = format!("{}-{run}-{state}", viewport.0);
            let out = root.join(format!("{stem}.json"));
            let report = root.join(format!("{stem}-report.json"));
            let (response, stderr) = run_expand_screen_at(
                &source,
                "route:/demo",
                &out,
                viewport,
                &[
                    "--inputs",
                    path.to_str().expect("path"),
                    "--execute",
                    "--state",
                    state,
                    "--execution-report",
                    report.to_str().expect("report"),
                ],
            );
            assert_eq!(response["status"], "ok", "{state} {stderr} {response}");
            let execution = &response["execution"];
            assert_eq!(execution["status"], "executed", "{state} {execution}");
            let expanded = fs::read_to_string(&out).expect("model");
            let model = report_json(&out);
            let text = |id| expanded_text_by_id(&expanded, CARD, id).expect("executed text");
            let record = report_json(&report);
            assert_eq!(model["screens"][0]["id"], "route:/demo");
            assert_eq!(model["screens"][0]["component"], CARD);
            assert!(model["screens"][0]["shownState"].is_null());
            assert_eq!(text("items"), expected, "{state}");
            let user = if state == "member" {
                "fixture-user"
            } else {
                "Guest"
            };
            assert_eq!(text("user"), user, "{state}");
            if state == "default" {
                assert_eq!(
                    execution["evidence"]["requestStates"],
                    json!(["default@loading", "default@error", "default@empty"])
                );
            }
            let network = &record["network"];
            let outcome = match state {
                "default@loading" => "pending",
                "default@error" => "failed",
                _ => "answered",
            };
            let requests = network[outcome].as_array().expect("requests");
            assert_eq!(
                requests.len(),
                if state == "recover" { 2 } else { 1 },
                "{network}"
            );
            assert_eq!(requests[0]["url"], "https://dui.local/api/items");
            assert_eq!(requests[0]["type"], "fetch");
            if state == "recover" {
                assert_eq!(requests[1]["url"], "https://dui.local/api/items?retry=1");
            }
            let named = |url: &str, value: &Value| {
                json!({
                    "expression":format!("execution.resources.{url}"),
                    "value":value, "provenance":"mock: written in the selected state"
                })
            };
            let items = |value: &Value| named("/api/items", value);
            let mocks = match state {
                "default@loading" | "default@error" => Value::Null,
                "written-empty" => json!([items(&json!({"body":[]}))]),
                "default@empty" => {
                    let provenance = "mock: empty lists generated by dui from the selected state";
                    assert_eq!(requests[0]["provenance"], provenance);
                    json!([{
                        "expression":"execution.resources./api/items",
                        "value":{"body":[],"provenance":provenance},
                        "provenance":provenance
                    }])
                }
                "unavailable" => json!([items(&failure)]),
                "recover" => json!([items(&retry), named("/api/items?retry=1", &recovered)]),
                _ => json!([items(&rows)]),
            };
            assert_eq!(model["mockValues"], mocks, "{state}");
            assert!(!model["mockValues"].to_string().contains("fixture-user"));
            eprintln!(
                "{}×{} {state} → {user}, {expected}, {} {outcome}",
                viewport.0,
                viewport.1,
                requests.len()
            );
        }
    }
}
