//! Resolve state predicates from compiler observations before linking instances.
use serde_json::{Value, json};

fn predicate(observation: &Value, fields: &[Value]) -> Result<Value, String> {
    if observation.is_null() {
        return Err("present is not a function literal".into());
    }
    if !observation["parameter"].is_string() {
        return Err("presence predicate does not expose a state parameter".into());
    }
    let body = &observation["body"];
    if body.is_null() {
        return Err("presence predicate body is not a single expression".into());
    }
    let key = |name: &str| body[name].as_str().filter(|s| !s.is_empty());
    let predicate = if let Some(key) = key("key") {
        Some(json!({"key":key,"operator":"truthy"}))
    } else if body["unary"] == "ExclamationToken" {
        key("operand").map(|key| json!({"key":key,"operator":"falsy"}))
    } else if matches!(
        body["binary"].as_str(),
        Some("EqualsEqualsEqualsToken" | "ExclamationEqualsEqualsToken")
    ) {
        let operator = if body["binary"] == "EqualsEqualsEqualsToken" {
            "eq"
        } else {
            "neq"
        };
        [("left", "rightLiteral"), ("right", "leftLiteral")]
            .into_iter()
            .find_map(|(side, literal)| {
                let key = key(side)?;
                let value = body.get(literal)?;
                Some(json!({"key":key,"operator":operator,"value":value}))
            })
    } else {
        None
    };
    let predicate = predicate.ok_or(
        "presence predicate is not a state key, its negation, or a strict literal equality",
    )?;
    if !fields.is_empty() && !fields.iter().any(|field| field["name"] == predicate["key"]) {
        let name = predicate["key"].as_str().unwrap_or_default();
        return Err(format!(
            "presence predicate reads {name}, which is absent from the inferred state shape"
        ));
    }
    Ok(predicate)
}

// Reproduce own enumerable properties of the host's plain objects. A later
// valid assignment replaces the value without moving the original key.
fn assignments(pairs: &Value, bindings: bool) -> Value {
    let mut entries = Vec::new();
    let mut positions = std::collections::BTreeMap::new();
    for pair in pairs.as_array().into_iter().flatten() {
        let Some(key) = pair[0]
            .as_str()
            .filter(|s| !s.is_empty() && *s != "__proto__")
        else {
            continue;
        };
        let value = if bindings {
            let Some(offset) = pair[1].as_u64() else {
                continue;
            };
            json!({"binding":offset})
        } else {
            let Some(name) = pair[1].as_str().filter(|s| !s.is_empty()) else {
                continue;
            };
            Value::from(name)
        };
        let pos = *positions.entry(key).or_insert(entries.len());
        let entry = json!([key, value]);
        if pos == entries.len() {
            entries.push(entry);
        } else {
            entries[pos] = entry;
        }
    }
    entries.sort_by_key(|pair| {
        let key = pair[0].as_str().unwrap_or_default();
        key.parse::<u32>()
            .ok()
            .filter(|n| n.to_string() == key)
            .unwrap_or(u32::MAX)
    });
    Value::Array(entries)
}

pub(super) fn instance(mut row: Value, rules: &[Value]) -> Option<Value> {
    let site = row.as_object_mut()?.remove("site")?;
    let target = &site["target"];
    let path = target["path"].as_str()?;
    let file = target["file"].as_str()?;
    if file.starts_with("..")
        || !rules.iter().any(|rule| {
            rule["symbol"] == target["symbol"]
                && rule["paths"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .any(|part| path.contains(part))
        })
    {
        return None;
    }
    row["kind"] = "primitiveInstance".into();
    row["primitive"] = format!("{file}#{}:{}:primitive", target["start"], target["end"]).into();
    row["options"] = assignments(&site["options"], true);
    Some(row)
}

pub(super) fn assemble(mut row: Value) -> Value {
    if let Some(shape) = row["site"].get_mut("shape") {
        super::observations::order_fields(shape);
    }
    let mut site = row
        .as_object_mut()
        .expect("primitive observation")
        .remove("site")
        .unwrap_or_default();
    site["controls"] = assignments(&site["controls"], false);
    let mut limitations = Vec::new();
    let mut slots = Vec::new();
    if site["object"] != true {
        limitations.push(json!({"reason":"definePrimitive argument is not an object literal"}));
    }
    if !row["primitive"].is_string() {
        limitations.push(json!({"reason":"primitive name is not a string literal"}));
    }
    if site["shape"].is_null() {
        limitations.push(json!({"reason":"state is not a function literal"}));
    } else {
        if site["shape"]["kind"] != "object" {
            limitations.push(json!({"reason":"state return type is not an object shape"}));
        }
        if site["controls"].as_array().is_none_or(Vec::is_empty) {
            limitations.push(
                json!({"reason":"state return does not map state keys directly from options"}),
            );
        }
    }
    let fields = site["shape"]["fields"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    if let Some(entries) = site["entries"].as_array() {
        for entry in entries {
            if entry.get("start").is_none() {
                limitations
                    .push(json!({"reason":"a slots entry is not a direct property assignment"}));
                continue;
            }
            if entry["name"].as_str().is_none_or(str::is_empty)
                || entry["call"] != true
                || entry["object"] != true
            {
                let mut gap = json!({"reason":"slot is not a direct slot({ ... }) call","line":entry["line"]});
                if let Some(name) = entry.get("name") {
                    gap["slot"] = name.clone();
                }
                limitations.push(gap);
                continue;
            }
            let mut slot = json!({"name":entry["name"],"start":entry["start"],"end":entry["end"],"line":entry["line"]});
            if let Some(observation) = entry.get("present") {
                slot["present"] = match predicate(observation, fields) {
                    Ok(predicate) => json!({"status":"resolved","predicate":predicate}),
                    Err(reason) => {
                        let mut gap = json!({"slot":entry["name"],"reason":reason});
                        if !observation.is_null() {
                            gap["line"] = entry["line"].clone();
                        }
                        limitations.push(gap);
                        json!({"status":"unresolved","reason":reason})
                    }
                };
            }
            slots.push(slot);
        }
    } else {
        limitations.push(json!({"reason":"slots does not return one object literal"}));
    }
    row["kind"] = "primitive".into();
    row["label"] = row["primitive"]
        .as_str()
        .unwrap_or("definePrimitive")
        .into();
    row["state"] = json!({"shape":site.get("shape").cloned().unwrap_or_else(||json!({"kind":"unknown"})),"controls":site["controls"]});
    row["slots"] = Value::Array(slots);
    row["limitations"] = Value::Array(limitations);
    row
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn null_is_a_literal_but_missing_checker_evidence_is_not() {
        let mut observation = json!({"parameter":"s","body":{"binary":"EqualsEqualsEqualsToken","right":"active","leftLiteral":null}});
        assert_eq!(
            predicate(&observation, &[]).expect("flipped"),
            json!({"operator":"eq","value":null,"key":"active"})
        );
        observation["body"]
            .as_object_mut()
            .expect("body")
            .remove("leftLiteral");
        assert!(predicate(&observation, &[]).is_err());
    }
    #[test]
    fn reject_absent_state_and_keep_slot_locations() {
        let row = assemble(
            json!({"primitive":"Menu","site":{"object":true,"controls":[["open","open"]],"shape":{"kind":"object","fields":[{"name":"open"}]},"entries":[
                {"name":"Item","call":true,"object":true,"line":8,"start":10,"end":20,"present":{"parameter":"s","body":{"unary":"ExclamationToken","operand":"missing"}}},
                {"name":"Body","call":true,"object":true,"line":9,"start":22,"end":30,"present":{"parameter":"s","body":{"key":"open"}}}
            ]}}),
        );
        assert_eq!(row["limitations"][0]["line"], 8);
        assert_eq!(row["slots"][0]["present"]["status"], "unresolved");
        assert_eq!(
            row["slots"][1]["present"]["predicate"]["operator"],
            "truthy"
        );
    }

    #[test]
    fn options_preserve_assignment_order_and_reject_unresolved_names() {
        let pairs = json!([
            ["z", 0],
            ["a", 1],
            ["z", 2],
            ["a", null],
            ["10", 3],
            ["2", 4],
            ["01", 5],
            ["__proto__", 6]
        ]);
        assert_eq!(
            assignments(&pairs, true),
            json!([["2",{"binding":4}],["10",{"binding":3}],["z",{"binding":2}],["a",{"binding":1}],["01",{"binding":5}]])
        );
        assert_eq!(
            assignments(
                &json!([["state", "open"], ["state", ""], [null, "value"]]),
                false
            ),
            json!([["state", "open"]])
        );
    }

    #[test]
    fn require_a_matching_declaration_and_local_definition() {
        let rules = [json!({"symbol":"define","paths":["/node_modules/@types/pkg/"]})];
        let mut row = json!({"site":{"target":{"file":"ui.ts","start":1,"end":4,"symbol":"define","path":"/node_modules/@types/pkg/index.d.ts"}}});
        assert_eq!(
            instance(row.clone(), &rules).expect("linked")["primitive"],
            "ui.ts#1:4:primitive"
        );
        row["site"]["target"]["file"] = "../ui.ts".into();
        assert!(instance(row.clone(), &rules).is_none());
        row["site"]["target"]["file"] = "ui.ts".into();
        row["site"]["target"]["path"] = "/node_modules/@types/pkg-other/index.d.ts".into();
        assert!(instance(row, &rules).is_none());
    }
}
