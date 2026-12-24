//! Runs the shared cases.

use super::{
    Answer, Destination, Initiator, Request, RequestMode, SelectedState, StateOutcome, StateSource,
    Unanswered, answer, unanswered,
};
use serde_json::{Value, json};

const OWN_ORIGIN: &str = "https://dui.local";

fn request(case: &Value) -> Request {
    let text = |name: &str| case["request"][name].as_str();
    Request {
        method: text("method").unwrap_or("GET").into(),
        url: text("url").expect("every case has an address").into(),
        headers: Vec::new(),
        body: text("body").map(|body| body.as_bytes().to_vec()),
        destination: match text("destination") {
            None | Some("fetch") => Destination::Fetch,
            Some("image") => Destination::Image,
            Some(other) => panic!("no case uses the destination {other} yet"),
        },
        mode: match text("mode") {
            None | Some("cors") => RequestMode::Cors,
            Some("no-cors") => RequestMode::NoCors,
            Some(other) => panic!("no case uses the mode {other} yet"),
        },
        initiator: Initiator::Parser,
        origin: Some(OWN_ORIGIN.into()),
    }
}

fn failed(source: StateSource) -> Value {
    match source {
        StateSource::Declared => json!({"failed": "declared"}),
        StateSource::State => json!({"failed": "state"}),
    }
}

fn answered(answer: Answer) -> Value {
    let body = answer
        .body
        .map(|body| String::from_utf8(body).expect("the cases are text"));
    let mut out = json!({"status": answer.status, "headers": answer.headers, "body": body});
    if answer.opaque {
        out["opaque"] = json!(true);
    }
    if !answer.status_text.is_empty() {
        out["statusText"] = json!(answer.status_text);
    }
    json!({"answer": out})
}

#[test]
fn a_state_says_what_the_shared_cases_expect() {
    let table: Value = serde_json::from_str(include_str!(
        "../../../../fixtures/page-requests/cases.json"
    ))
    .expect("the cases are JSON");
    for case in table["cases"].as_array().expect("cases") {
        let name = &case["name"];
        let state = SelectedState::from_execution(&case["state"]);
        let request = request(case);
        let outcome = match answer(&state, &request) {
            StateOutcome::Answer(answer) => answered(answer),
            StateOutcome::Failed(source) => failed(source),
            StateOutcome::Waiting => json!("waiting"),
            StateOutcome::NotStated => json!("not-stated"),
        };
        assert_eq!(outcome, case["outcome"], "{name}");
        if let Some(expected) = case.get("unanswered") {
            let end = match unanswered(&state, &request) {
                Unanswered::Failed(source) => failed(source),
                Unanswered::Waiting => json!("waiting"),
            };
            assert_eq!(&end, expected, "{name}");
        }
    }
}

#[test]
fn an_answer_names_where_it_is_from() {
    let provenance = |written: Value| {
        let state = SelectedState::from_execution(&json!({"resources": {"/items": written}}));
        let request = request(&json!({"request": {"url": "https://dui.local/items"}}));
        match answer(&state, &request) {
            StateOutcome::Answer(answer) => answer.provenance,
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(
        provenance(json!({"body": 1})),
        "mock: written in the selected state"
    );
    assert_eq!(
        provenance(json!({"body": 1, "provenance": "mock: from the schema"})),
        "mock: from the schema"
    );
    assert_eq!(
        provenance(json!({"body": 1, "provenance": "from the schema"})),
        "mock: from the schema"
    );
}
