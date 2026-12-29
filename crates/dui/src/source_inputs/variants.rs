//! Only explicit synthetic values may vary. The worker receives its single
//! selected environment and redacted graph evidence refers to array positions.
use super::written_answers::check_resource;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

type Store = BTreeMap<String, Option<String>>;
const INVALID: &str = "invalid execution.variants sample";

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub(crate) enum Variant {
    Waiting {
        path: String,
    },
    Failure {
        path: String,
    },
    Response {
        path: String,
        response: Value,
    },
    Session {
        #[serde(default)]
        storage: Store,
        #[serde(default, rename = "sessionStorage")]
        session_storage: Store,
        #[serde(default)]
        cookies: Store,
    },
}

pub(super) fn exact_path(path: &str) -> bool {
    !(path.len() > 1024
        || !path.starts_with('/')
        || path.starts_with("//")
        || path.contains(['#', '?', '\\'])
        || path.chars().any(char::is_whitespace)
        || path.split('/').any(|s| matches!(s, "." | ".."))
        || path.chars().any(char::is_control))
}

pub(crate) fn parse(raw: Option<&Value>) -> Result<Vec<Variant>, &'static str> {
    let Some(raw) = raw else {
        return Ok(Vec::new());
    };
    if !raw
        .as_array()
        .is_some_and(|v| (1..=dui_app::explorer::MAX_SAMPLES).contains(&v.len()))
        || serde_json::to_vec(raw).map_err(|_| INVALID)?.len() > 256 * 1024
    {
        return Err("execution.variants requires 1..16 samples within 256 KiB");
    }
    let samples = Vec::<Variant>::deserialize(raw).map_err(|_| INVALID)?;
    for sample in &samples {
        if let Some(path) = sample.path() {
            if !exact_path(path) {
                return Err("variants require an exact same-origin path");
            }
            if let Variant::Response { response, .. } = sample {
                if !response.is_object() || response.get("request").is_some() {
                    return Err(INVALID);
                }
                check_resource("execution.variants.response", response).map_err(|_| INVALID)?;
            }
        } else {
            let mut keys = 0;
            for (_, values) in sample.stores() {
                for (key, value) in values {
                    if key.is_empty()
                        || key.len() > 128
                        || key.chars().any(char::is_control)
                        || value.as_ref().is_some_and(|v| v.len() > 4096)
                    {
                        return Err(INVALID);
                    }
                    keys += 1;
                }
            }
            if !(1..=32).contains(&keys) {
                return Err(INVALID);
            }
        }
    }
    Ok(samples)
}

impl Variant {
    fn path(&self) -> Option<&str> {
        match self {
            Self::Response { path, .. } | Self::Waiting { path } | Self::Failure { path } => {
                Some(path)
            }
            Self::Session { .. } => None,
        }
    }

    fn stores(&self) -> Vec<(&'static str, &Store)> {
        if let Self::Session {
            storage,
            session_storage,
            cookies,
        } = self
        {
            vec![
                ("storage", storage),
                ("sessionStorage", session_storage),
                ("cookies", cookies),
            ]
        } else {
            Vec::new()
        }
    }

    /// Private selectors exclude response bodies and every supplied value.
    pub(crate) fn selector(&self) -> Value {
        if let Some(path) = self.path() {
            return json!({"path":path});
        }
        let mut reads = Vec::new();
        for (area, values) in self.stores() {
            if area == "cookies" {
                if !values.is_empty() {
                    reads.push(json!({"area":"cookie","key":null}));
                }
            } else {
                let area = if area == "storage" {
                    "localStorage"
                } else {
                    area
                };
                reads.extend(values.keys().map(|key| json!({"area":area,"key":key})));
            }
        }
        json!({"reads":reads})
    }

    pub(crate) fn description(&self) -> Value {
        match self {
            Self::Waiting { .. } => json!({"kind":"waiting","scope":"requests"}),
            Self::Failure { .. } => json!({"kind":"failure","scope":"requests"}),
            Self::Response { .. } => json!({"kind":"response","scope":"resource"}),
            Self::Session { .. } => {
                let areas = self
                    .stores()
                    .into_iter()
                    .filter(|(_, store)| !store.is_empty())
                    .map(|(key, _)| key)
                    .collect::<Vec<_>>();
                json!({"kind":"session","areas":areas,"removesKeys":self.stores().iter().any(|(_,s)|s.values().any(Option::is_none))})
            }
        }
    }

    /// Overlay the selected copy only. Clear both layers for a missing key.
    pub(crate) fn apply(&self, state: &mut Value) -> Result<(), &'static str> {
        if !state["execution"].is_object() {
            return Err(INVALID);
        }
        match self {
            Self::Waiting { .. } => state["execution"]["requests"] = json!("waiting"),
            Self::Failure { .. } => state["execution"]["requests"] = json!("failed"),
            Self::Response { path, response } => {
                for layer in ["environment", "execution"] {
                    if let Some(values) = state[layer].as_object_mut() {
                        values.remove("requests");
                        if let Some(resources) =
                            values.get_mut("resources").and_then(Value::as_object_mut)
                        {
                            resources.remove(path);
                        }
                    }
                }
                let execution = &mut state["execution"];
                if !execution["resources"].is_null() && !execution["resources"].is_object() {
                    return Err(INVALID);
                }
                let mut selected = response.clone();
                selected["provenance"] = json!("declared exploration sample");
                execution["resources"][path] = selected;
            }
            Self::Session { .. } => {
                for (area, values) in self.stores() {
                    for (key, value) in values {
                        for layer in ["environment", "execution"] {
                            if let Some(store) = state
                                .get_mut(layer)
                                .and_then(|l| l.get_mut(area))
                                .and_then(Value::as_object_mut)
                            {
                                store.remove(key);
                            }
                        }
                        if let Some(value) = value {
                            let store = &mut state["execution"][area];
                            if !store.is_null() && !store.is_object() {
                                return Err(INVALID);
                            }
                            store[key] = json!(value);
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

pub(crate) fn matches(selectors: &Value, output: &Value) -> Result<Vec<usize>, &'static str> {
    let network = &output["network"];
    let base = output["input"]["baseUrl"]
        .as_str()
        .and_then(|v| url::Url::parse(v).ok());
    let requests = ["answered", "pending", "failed"]
        .into_iter()
        .flat_map(|kind| network[kind].as_array().into_iter().flatten())
        .filter_map(|entry| {
            if !matches!(entry["type"].as_str(), Some("fetch" | "XMLHttpRequest")) {
                return None;
            }
            let base = base.as_ref()?;
            let url = base.join(entry["url"].as_str()?).ok()?;
            (url.origin() == base.origin()
                && url.username().is_empty()
                && url.password().is_none()
                && url.query().is_none())
            .then(|| url.path().to_owned())
        })
        .collect::<Vec<_>>();
    let matched = selectors
        .as_array()
        .ok_or(INVALID)?
        .iter()
        .enumerate()
        .filter_map(|(i, probe)| {
            let eligible = if let Some(p) = probe["path"].as_str() {
                requests.iter().any(|r| r == p)
            } else {
                probe["reads"].as_array().is_some_and(|reads| {
                    !reads.is_empty()
                        && reads.iter().all(|read| {
                            output["storageReads"].as_array().is_some_and(|seen| {
                                seen.iter().any(|fact| {
                                    fact["area"] == read["area"]
                                        && fact["key"] == read["key"]
                                        && fact["count"].as_u64().is_some_and(|n| n > 0)
                                })
                            })
                        })
                })
            };
            eligible.then_some(i)
        })
        .collect();
    Ok(matched)
}

#[cfg(test)]
mod tests {
    use super::{Variant, matches, parse};
    use serde_json::json;

    #[test]
    fn reject_conflicting_and_unbounded_samples_before_execution() {
        for sample in [
            json!({"kind":"waiting","path":"https://other.invalid/"}),
            json!({"kind":"failure","path":"//other.invalid/private"}),
            json!({"kind":"waiting","path":"/items?private=true"}),
            json!({"kind":"response","path":"/items","response":{"status":204,"body":[]}}),
            json!({"kind":"response","path":"/items","response":{"status":700}}),
            json!({"kind":"session","storage":{"a":false}}),
            json!({"kind":"session","storage":{"a":"a"},"environment":{"requests":"failed"}}),
            json!({"kind":"session","cookies":{}}),
            json!({"kind":"session","storage":{"x":"x".repeat(4097)}}),
        ] {
            assert!(parse(Some(&json!([sample]))).is_err());
        }
        let many = vec![json!({"kind":"failure","path":"/items"}); 17];
        assert!(parse(Some(&json!(many))).is_err());
    }
    #[test]
    fn use_observed_requests_and_storage_reads_without_matching_another_origin() {
        let raw = json!([
            {"kind":"waiting","path":"/items"},
            {"kind":"session","storage":{"scope":"private-value"},"sessionStorage":{"account":null}},
            {"kind":"session","cookies":{"key":"private-value"}},
            {"kind":"response","path":"/alt","response":{"status":403,"body":[]}}
        ]);
        let variants = parse(Some(&raw)).expect("bounded inputs");
        let probes = json!(variants.iter().map(Variant::selector).collect::<Vec<_>>());
        assert!(!probes.to_string().contains("private-value"));
        let mut output = json!({"input":{"baseUrl":"http://localhost:4000/"},
            "network":{"pending":[{"type":"fetch","url":"/items"}],"failed":[{"type":"fetch","url":"http://localhost:4111/alt"}],"answered":[{"type":"image","url":"/alt"}]},
            "storageReads":[{"area":"localStorage","key":"scope","count":2},{"area":"sessionStorage","key":"account","count":1,"present":false},{"area":"cookie","key":null,"count":1}]});
        assert_eq!(matches(&probes, &output).expect("observed"), vec![0, 1, 2]);
        output["storageReads"][1]["key"] = json!("different");
        assert_eq!(matches(&probes, &output).expect("other key"), vec![0, 2]);
    }
}
