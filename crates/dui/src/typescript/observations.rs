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
    } else if site["then"].is_array() {
        json!({"kind":"if","yes":site["then"],"no":site["otherwise"]})
    } else {
        json!({"kind":"conditional","yes":site["yes"],"no":site["no"]})
    };
    row["textWhenTrue"] = yes;
    row["textWhenFalse"] = no;
}

pub(super) fn expand(mut row: Value, output: &mut Vec<Value>) {
    let site = row
        .as_object_mut()
        .expect("observation")
        .remove("site")
        .unwrap_or_default();
    if row["kind"] == "branchObservation" {
        branch(&mut row, &site);
        output.push(row);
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
}
