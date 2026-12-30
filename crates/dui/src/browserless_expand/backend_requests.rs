//! Owns what an execution tells about the requests that only a backend can answer: which generated
//! states the screen has, and which answers it drew that no backend gave.

use crate::source_inputs::request_state_names;
use dui_core::page_requests::has_list_answer;
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// The evidence that names the generated states a screen has beside the one it shows.
pub(super) const REQUEST_STATES: &str = "requestStates";
/// The evidence that lists the mocked answers a screen was drawn with.
pub(super) const MOCKED_ANSWERS: &str = "mockedAnswers";

/// The requests of scripts among those with one outcome.
fn script_requests<'a>(output: &'a Value, outcome: &str) -> impl Iterator<Item = &'a Value> {
    output["network"][outcome]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|entry| matches!(entry["type"].as_str(), Some("fetch" | "XMLHttpRequest")))
}

/// Whether a script asked for something that only a backend can answer. A state decides what such a
/// request gets, so another state can decide differently.
fn asks_a_backend(output: &Value) -> bool {
    script_requests(output, "pending").next().is_some()
        || script_requests(output, "answered").any(|entry| entry["source"] == "declared")
        || script_requests(output, "failed")
            .any(|entry| matches!(entry["source"].as_str(), Some("declared" | "state")))
}

/// How many waiting requests a reason names.
const NAMED_REQUESTS: usize = 3;

/// The requests of scripts that nothing answered, as the page wrote them.
pub(super) fn waiting_requests(output: &Value) -> Vec<String> {
    let page = output["settledUrl"].as_str().unwrap_or_default();
    let own = url::Url::parse(page).map(|page| page.origin());
    let mut names = Vec::new();
    for request in script_requests(output, "pending") {
        let method = request["method"].as_str().unwrap_or("GET");
        let address = request["url"].as_str().unwrap_or_default();
        let path = url::Url::parse(address)
            .ok()
            .filter(|address| own.as_ref() == Ok(&address.origin()))
            .map(|address| address.path().to_owned());
        let name = format!("{method} {}", path.as_deref().unwrap_or(address));
        if !names.contains(&name) {
            names.push(name);
        }
    }
    let more = names.len().saturating_sub(NAMED_REQUESTS);
    if more > 0 {
        names.truncate(NAMED_REQUESTS);
        names.push(format!("{more} more"));
    }
    names
}

/// The keys an address can have among the resources of a state.
fn resource_keys(address: &str) -> Vec<String> {
    let mut keys = vec![address.to_owned()];
    if let Ok(url) = url::Url::parse(address) {
        if let Some(query) = url.query() {
            keys.push(format!("{}?{query}", url.path()));
        }
        keys.push(url.path().to_owned());
    }
    keys
}

/// The entries of a state that answered a script: the key, the entry and the record of the request.
fn used_resources<'a>(
    worker_state: &'a Value,
    output: &'a Value,
) -> impl Iterator<Item = (String, &'a Value, &'a Value)> {
    let resources = &worker_state["environment"]["resources"];
    script_requests(output, "answered")
        .filter(|record| record["source"] == "declared")
        .filter_map(move |record| {
            resource_keys(record["url"].as_str()?)
                .into_iter()
                .find_map(|key| Some((key.clone(), resources.get(&key)?, record)))
        })
}

/// The states beside `state` that show what the screen does while its requests wait, when they fail
/// and when what `written_state` answers lists nothing. None when the screen asked no backend.
pub(super) fn offered_states(
    state: Option<&str>,
    written_state: &Value,
    output: &Value,
) -> Option<Value> {
    let lists = used_resources(written_state, output).any(|(_, entry, _)| has_list_answer(entry));
    asks_a_backend(output).then(|| json!(request_state_names(state.unwrap_or("default"), lists)))
}

/// The address of a screen whose parameters nothing gave a value, as a mocked value.
pub(super) fn made_up_address(address: &str) -> Value {
    let provenance = format!("mock: dui made up the value in {address}");
    json!({"expression": "execution.url", "value": address, "provenance": provenance})
}

/// Each answer that the screen was drawn with and that no backend gave, with where it is from.
pub(super) fn mocked_answers(worker_state: &Value, output: &Value) -> Vec<Value> {
    // Variant runs retain the ledger identity and status used by the trace.
    // A declared body, resource key or provenance string can contain private
    // input even when the rendered page never displays it.
    if worker_state[super::action_replay::BINDING]
        .get("selectors")
        .is_some()
        || worker_state[super::action_replay::BINDING]
            .get("schedule")
            .is_some()
    {
        return output["network"]["answered"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
            .filter(|(_, entry)| {
                matches!(entry["type"].as_str(), Some("fetch" | "XMLHttpRequest"))
                    && entry["source"] == "declared"
            })
            .map(|(index, entry)| {
                json!({
                    "expression":format!("network.answered.{index}"),
                    "provenance":"mock: declared exploration input",
                    "value":{"httpStatus":entry["status"].as_u64(),"redacted":true}
                })
            })
            .collect();
    }
    let mut answers = BTreeMap::new();
    for (key, entry, record) in used_resources(worker_state, output) {
        let provenance = match record["provenance"].as_str() {
            None | Some("mock") => "mock: written in the selected state".to_owned(),
            Some(text) if text.starts_with("mock:") => text.to_owned(),
            Some(text) => format!("mock: {text}"),
        };
        answers.insert(format!("execution.resources.{key}"), (entry, provenance));
    }
    answers
        .into_iter()
        .map(|(expression, (value, provenance))| {
            json!({"expression": expression, "value": value, "provenance": provenance})
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{mocked_answers, offered_states};
    use serde_json::{Value, json};

    fn output(outcome: &str, entry: Value) -> Value {
        json!({"network":{outcome:[entry]}})
    }

    #[test]
    fn a_screen_whose_requests_a_state_decides_about_has_generated_states() {
        let offered = |outcome: &str, kind: &str, source: &str| {
            let output = output(outcome, json!({"type":kind,"source":source}));
            offered_states(None, &Value::Null, &output)
        };
        let states = Some(json!(["default@loading", "default@error"]));
        assert_eq!(offered("pending", "fetch", ""), states);
        assert_eq!(offered("answered", "XMLHttpRequest", "declared"), states);
        assert_eq!(offered("failed", "fetch", "state"), states);
        assert_eq!(offered("answered", "fetch", "local-file"), None);
        assert_eq!(offered("failed", "fetch", "remote-resource"), None);
        assert_eq!(offered("pending", "img", ""), None);
        assert_eq!(offered_states(None, &Value::Null, &json!({})), None);
    }

    #[test]
    fn a_written_answer_with_a_list_has_an_empty_state() {
        let answered = json!({"type":"fetch","source":"declared","url":"https://dui.local/items"});
        let offered = |body: Value| {
            let state = json!({"environment":{"resources":{"/items":{"body":body}}}});
            offered_states(
                Some("a@error"),
                &state,
                &output("answered", answered.clone()),
            )
        };
        assert_eq!(
            offered(json!([1])),
            Some(json!(["a@loading", "a@error", "a@empty"]))
        );
        assert_eq!(
            offered(json!({"name":"n"})),
            Some(json!(["a@loading", "a@error"]))
        );
    }

    #[test]
    fn an_answer_of_a_state_is_named_with_its_origin() {
        let state = json!({"environment":{"resources":{
            "/items?page=1":{"body":[1]},"/me":{"body":{}},"/unused":{"body":0}
        }}});
        let answered = |url: &str, provenance: &str| json!({"type":"fetch","source":"declared","url":url,"provenance":provenance});
        let output = json!({"network":{"answered":[
            answered("https://dui.local/me","from the schema"),
            answered("https://dui.local/items?page=1","mock"),
            answered("https://dui.local/items?page=1","mock"),
            {"type":"fetch","source":"local-file","url":"https://dui.local/unused"},
        ]}});
        assert_eq!(
            mocked_answers(&state, &output),
            [
                json!({"expression":"execution.resources./items?page=1","value":{"body":[1]},
                    "provenance":"mock: written in the selected state"}),
                json!({"expression":"execution.resources./me","value":{"body":{}},
                    "provenance":"mock: from the schema"}),
            ]
        );
    }
}

#[cfg(test)]
mod replay_privacy {
    use super::mocked_answers;
    use serde_json::json;

    #[test]
    fn replay_declares_the_ledger_position_and_status_without_the_response() {
        let state = json!({"_duiReplay":{"selectors":[{"path":"/private"}]},
            "environment":{"resources":{"/private":{"body":["secret fixture"],"provenance":"private annotation"}}}});
        let output = json!({"network":{"answered":[{"type":"image","source":"declared"},
            {"type":"fetch","url":"https://dui.local/private","status":403,"source":"declared",
            "provenance":"private annotation"}]}});
        assert_eq!(
            mocked_answers(&state, &output),
            vec![json!({
                "expression":"network.answered.1","provenance":"mock: declared exploration input",
                "value":{"httpStatus":403,"redacted":true}
            })]
        );
    }
}
