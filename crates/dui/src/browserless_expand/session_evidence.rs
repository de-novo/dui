//! Owns confirming a session fixture and recording it in the execution output.

use serde_json::Value;

pub(super) fn confirmed_fixture(output: &Value, requested: &str, evidence: &Value) -> bool {
    let (Ok(base), Some(settled), Some(reads)) = (
        url::Url::parse(requested),
        output["settledUrl"]
            .as_str()
            .and_then(|url| url::Url::parse(url).ok()),
        output["storageReads"].as_array(),
    ) else {
        return false;
    };
    output["settled"] == true
        && base == settled
        && evidence["mockValues"]
            .as_array()
            .is_some_and(|values| !values.is_empty())
        && [
            ("storage", "localStorage"),
            ("sessionStorage", "sessionStorage"),
        ]
        .iter()
        .all(|(field, area)| {
            evidence["keys"][*field].as_array().is_some_and(|keys| {
                keys.iter().all(|key| {
                    reads
                        .iter()
                        .any(|r| r["area"] == *area && &r["key"] == key && r["present"] == true)
                })
            })
        })
}

pub(super) fn attach_session_evidence(output: &mut Value, evidence: &Value) {
    output["authenticatedSession"] = evidence.clone();
    if let Some(metrics) = output.get_mut("metrics").and_then(Value::as_object_mut) {
        metrics.insert("authenticatedSession".into(), evidence.clone());
    }
}
