//! Assemble observations after the live checker has released its node handles.
use serde_json::{Value, json};

fn rendered(value: &Value) -> Value {
    let text = value
        .as_str()
        .unwrap_or_default()
        .trim_matches(|c: char| c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}'));
    if text.is_empty() {
        Value::Null
    } else {
        text.into()
    }
}

fn predicate(test: &Value) -> Value {
    if let Some(binding) = test.get("identifier") {
        return json!({"operator":"truthy","binding":binding});
    }
    if test["operator"] == "EqualsEqualsEqualsToken"
        && matches!(
            test["right"].as_str(),
            Some("StringLiteral" | "NumericLiteral" | "TrueKeyword" | "FalseKeyword")
        )
        && test["shape"]["kind"] == "literal"
    {
        return json!({"operator":"equals","binding":test["left"],"value":test["shape"]["value"]});
    }
    Value::Null
}

fn branch(row: &mut Value, site: &Value) {
    row["kind"] = "branch".into();
    row["predicate"] = predicate(&site["test"]);
    let mut yes = rendered(&site["yesText"]);
    let mut no = rendered(&site["noText"]);
    row["arms"] = if site["operator"].is_string() {
        let and = site["operator"] == "AmpersandAmpersandToken";
        if and {
            yes = rendered(&site["rightText"]);
        } else {
            no = rendered(&site["rightText"]);
        }
        json!({"kind":"logical","right":site["right"],"and":and})
    } else if site["thenStatement"].is_array() {
        json!({"kind":"if","yes":site["thenStatement"],"no":site["elseStatement"]})
    } else {
        json!({"kind":"conditional","yes":site["yes"],"no":site["no"]})
    };
    row["textWhenTrue"] = yes;
    row["textWhenFalse"] = no;
}

// Match JavaScript string comparison, including supplementary characters.
pub(super) fn order_fields(shape: &mut Value) {
    match shape["kind"].as_str() {
        Some("array") => order_fields(&mut shape["item"]),
        Some("union") => {
            for child in shape["members"].as_array_mut().into_iter().flatten() {
                order_fields(child);
            }
        }
        Some("object") => {
            if let Some(fields) = shape["fields"].as_array_mut() {
                fields.sort_by(|a, b| {
                    a["name"]
                        .as_str()
                        .unwrap_or_default()
                        .encode_utf16()
                        .cmp(b["name"].as_str().unwrap_or_default().encode_utf16())
                });
                for field in fields {
                    order_fields(&mut field["shape"]);
                }
            }
        }
        _ => {}
    }
}

fn web(row: &mut Value, site: &mut Value) -> bool {
    match row["kind"].as_str() {
        Some("paramObservation") => {
            let presence = site["method"] == "has";
            if site["key"] == ""
                || (site["comparison"] == true && site["shape"]["kind"] != "literal")
            {
                return false;
            }
            row["kind"] = "searchParam".into();
            row["label"] = site["key"].take();
            row["optional"] = true.into();
            row["presence"] = presence.into();
            row["binding"] = if site["comparison"] == true {
                Value::Null
            } else {
                site["binding"].clone()
            };
            row["type"] = site["type"].as_str().unwrap_or("unknown").into();
            row["shape"] = if presence {
                json!({"kind":"boolean"})
            } else {
                site["shape"].take()
            };
        }
        Some("responseObservation") => {
            row["kind"] = "httpResponse".into();
            row["label"] = site["path"].clone();
            row["path"] = site["path"].take();
            order_fields(&mut site["shape"]);
            row["shape"] = site["shape"].take();
        }
        Some("queryObservation") => {
            row["kind"] = "query".into();
            row["label"] = site["symbol"].take();
            row["shape"] = site
                .get_mut("shape")
                .map(Value::take)
                .unwrap_or_else(|| json!({"kind":"unknown"}));
        }
        Some("slotObservation") => {
            row["kind"] = "slot".into();
            row["statementStart"] = site["start"].take();
            let owner = matches!(
                site["owner"].as_str(),
                Some(
                    "FunctionDeclaration"
                        | "FunctionExpression"
                        | "ArrowFunction"
                        | "MethodDeclaration"
                )
            );
            row["ownerBlock"] = if owner && site["identifier"] == true {
                site["block"].clone()
            } else {
                Value::Null
            };
            row["binding"] = site["binding"].clone();
            row["setter"] = site["setter"].clone();
            row["label"] = site["name"].take();
            row["type"] = site["type"].as_str().unwrap_or("unknown").into();
            row["shape"] = site["shape"].take();
            row["init"] = if site["count"] == 1 {
                site["first"].clone()
            } else {
                Value::Null
            };
            row["after"] = if site["variable"] == true && site["block"].is_number() {
                site["end"].take()
            } else {
                Value::Null
            };
        }
        _ => return false,
    }
    true
}

pub(super) fn expand(mut row: Value, output: &mut Vec<Value>) {
    let mut site = row
        .as_object_mut()
        .expect("observation")
        .remove("site")
        .unwrap_or_default();
    if row["kind"] == "branchObservation" {
        branch(&mut row, &site);
        output.push(row);
        return;
    }
    if row["kind"] != "fieldsObservation" && row["kind"] != "callObservation" {
        if web(&mut row, &mut site) {
            output.push(row);
        }
        return;
    }
    let kind = &site["rule"]["kind"];
    if row["kind"] == "callObservation" {
        row["label"] = if kind == "route" && site["literal"].is_string() {
            site["literal"].clone()
        } else {
            site["symbol"].clone()
        };
        row["kind"] = kind.clone();
        output.push(row);
        return;
    }
    let mut fields = Vec::new();
    for field in site["fields"].as_array().into_iter().flatten() {
        let ty = field["type"].as_str().unwrap_or("unknown");
        if kind == "search" {
            let mut param = row.clone();
            param["kind"] = "searchParam".into();
            param["label"] = field["name"].clone();
            param["optional"] = field["optional"].clone();
            param["presence"] = false.into();
            param["binding"] = Value::Null;
            param["type"] = ty.into();
            param["shape"] = field["shape"].clone();
            output.push(param);
        } else {
            fields.push(json!({"name":field["name"],"type":ty,"shape":field["shape"]}));
        }
    }
    if kind != "search" {
        row["kind"] = kind.clone();
        row["fields"] = Value::Array(fields);
        row["label"] = site.get("variable").unwrap_or(&site["symbol"]).clone();
        row["package"] = site["rule"]["package"].clone();
        row["type"] = site["type"].as_str().unwrap_or("unknown").into();
        row["shape"] = site["shape"].clone();
        output.push(row);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn logical_arms_and_unresolved_bindings_keep_their_evidence() {
        let mut row = json!({});
        branch(
            &mut row,
            &json!({"operator":"BarBarToken","test":{"identifier":null},"right":[3,9],"rightText":"  Empty  "}),
        );
        assert_eq!(row["textWhenFalse"], "Empty");
        assert!(row["textWhenTrue"].is_null());
        assert_eq!(
            row["predicate"],
            json!({"operator":"truthy","binding":null})
        );
        assert_eq!(row["arms"]["and"], false);
    }
    #[test]
    fn statement_and_conditional_arms_keep_their_spans() {
        for (site, arms) in [
            (
                json!({"thenStatement":[1,2],"elseStatement":[3,4]}),
                json!({"kind":"if","yes":[1,2],"no":[3,4]}),
            ),
            (
                json!({"thenStatement":[1,2]}),
                json!({"kind":"if","yes":[1,2],"no":null}),
            ),
            (
                json!({"yes":[5,6],"no":[7,8]}),
                json!({"kind":"conditional","yes":[5,6],"no":[7,8]}),
            ),
        ] {
            let mut row = json!({});
            branch(&mut row, &site);
            assert_eq!(row["arms"], arms);
        }
    }
    #[test]
    fn search_rows_keep_optional_flags_and_store_fields_do_not() {
        let mut output = Vec::new();
        for kind in ["search", "store"] {
            expand(
                json!({"kind":"fieldsObservation","site":{"rule":{"kind":kind},"variable":"local","fields":[{"name":"open","optional":true,"shape":{"kind":"boolean"}}]}}),
                &mut output,
            );
        }
        assert_eq!(output[0]["optional"], true);
        assert_eq!(output[1]["label"], "local");
        assert!(output[1]["fields"][0].get("optional").is_none());
    }

    #[test]
    fn parameter_comparisons_require_a_literal_and_do_not_bind_the_boolean() {
        let mut output = Vec::new();
        for (key, method, comparison, shape) in [
            ("", "get", false, json!({"kind":"string"})),
            ("q", "get", true, json!({"kind":"number"})),
            ("q", "get", true, json!({"kind":"literal","value":0})),
            ("show", "has", false, Value::Null),
        ] {
            expand(
                json!({"kind":"paramObservation","site":{"method":method,"key":key,
                "comparison":comparison,"binding":42,"shape":shape}}),
                &mut output,
            );
        }
        assert_eq!(output.len(), 2);
        assert!(output[0]["binding"].is_null());
        assert_eq!(output[0]["shape"]["value"], 0);
        assert_eq!(output[1]["shape"]["kind"], "boolean");
        assert_eq!(output[1]["binding"], 42);
    }

    #[test]
    fn response_fields_sort_recursively_by_utf16_without_reordering_union_members() {
        let mut output = Vec::new();
        expand(
            json!({"kind":"responseObservation","site":{"path":"/data","shape":{
                "kind":"union","members":[{"kind":"array","item":{"kind":"object","fields":[
                    {"name":"\u{e000}","shape":{"kind":"string"}},
                    {"name":"🌱","shape":{"kind":"number"}}
                ]}},{"kind":"literal","value":null}]
            }}}),
            &mut output,
        );
        assert_eq!(output[0]["label"], "/data");
        assert_eq!(
            output[0]["shape"]["members"][0]["item"]["fields"][0]["name"],
            "🌱"
        );
    }

    #[test]
    fn slot_initialization_and_insertion_require_separate_evidence() {
        let mut output = Vec::new();
        for (count, block) in [(1, Value::Null), (2, json!(0))] {
            expand(
                json!({"kind":"slotObservation","site":{"owner":"ArrowFunction",
                "identifier":true,"block":block,"variable":true,"start":5,"end":20,
                "first":[12,14],"count":count,"name":"page","shape":{"kind":"number"}}}),
                &mut output,
            );
        }
        assert_eq!(output[0]["init"], json!([12, 14]));
        assert!(output[0]["after"].is_null());
        assert!(output[1]["init"].is_null());
        assert_eq!(output[1]["ownerBlock"], 0);
        assert_eq!(output[1]["after"], 20);
    }
}
