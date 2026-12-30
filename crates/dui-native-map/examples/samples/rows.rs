use super::*;

fn companions(e: &V) -> Vec<V> {
    let mut out = vec![];
    for context in list(&e["context"])
        .iter()
        .filter(|c| c["when"] == "missing")
    {
        for input in one_or_many(&context["input"]) {
            out.push(fact(input, values_for(lookup(input)).remove(0)));
        }
    }
    if let Some(first) = e.get("first") {
        out.push(fact(first, json!({"value":"Inter"})))
    }
    if let Some(surface) = e.get("surface") {
        out.push(fact(&surface[0], json!({"value":[255,255,255,255]})));
        out.push(fact(&e["height"], dp(2)));
    }
    let writes = list(&e["writes"]);
    if let Some(circle) = writes.iter().find(|w| w["kind"] == "circle") {
        for field in ["width", "height"] {
            out.push(fact(&circle[field], dp(40)))
        }
    }
    if writes.iter().any(|w| w["kind"] == "maskedRadius") {
        out.push(fact(&writes[0]["radius"], dp(12)))
    }
    out
}

#[cfg(test)]
pub(crate) fn first(input: &V) -> (V, V, V, Vec<V>) {
    let form = forms(lookup(input)).remove(0);
    let e = &form["entry"];
    let own = fact(input, values_for(e).remove(0));
    (
        own,
        form["parent"].clone(),
        form["others"].clone(),
        companions(e),
    )
}

struct Row {
    facts: Vec<V>,
    record: V,
}

fn rows() -> Vec<Row> {
    let mut rows = vec![];
    for form in list(&REGISTRY["entries"]).iter().flat_map(forms) {
        let e = &form["entry"];
        let mut others = list(&form["others"]).to_vec();
        let mirrored = list(&e["writes"]).iter().any(|w| {
            (w.get("mirrored").is_some() && w.get("equal").is_none())
                || w.get("mirroredValues").is_some()
        });
        for value in values_for(e) {
            let mut own = fact(&e["input"], json!({}));
            let mut record = json!({"input":e["input"],"value":value["value"]});
            if let Some(on) = e.get("on") {
                record["on"] = on.clone()
            }
            let mut direction = json!({});
            if mirrored {
                direction["direction"] = json!("ltr")
            }
            if let Some(d) = value.get("direction") {
                direction["direction"] = d.clone()
            }
            own = merge(own, &direction);
            for key in ["parent", "owner", "container", "size", "unit", "value"] {
                if let Some(v) = value.get(key).or_else(|| form.get(key)) {
                    own[key] = v.clone();
                    record[key] = v.clone();
                }
            }
            let mut base = merge(json!({"from":own["from"]}), &direction);
            if let Some(owner) = own.get("owner") {
                base["owner"] = owner.clone()
            }
            // Extra inputs accumulate within each conditional form.
            others.extend(list(&value["with"]).iter().map(|o| merge(base.clone(), o)));
            if !others.is_empty() {
                record["with"] = others
                    .iter()
                    .map(|o| {
                        json!([
                            format!("{}/{}", text(&o["platform"]), text(&o["path"])),
                            o["value"]
                        ])
                    })
                    .collect();
            }
            let mut facts = others.clone();
            facts.extend(companions(e).iter().map(|c| merge(direction.clone(), c)));
            facts.push(own);
            rows.push(Row { facts, record });
        }
    }
    rows
}

static ROWS: LazyLock<Vec<Row>> = LazyLock::new(rows);
pub(crate) fn elements() -> Vec<Vec<V>> {
    ROWS.iter().map(|row| row.facts.clone()).collect()
}

pub(crate) fn records(results: &[V]) -> V {
    assert_eq!(ROWS.len(), results.len(), "one conversion per sample");
    ROWS.iter()
        .zip(results)
        .map(|(row, result)| {
            let mut record = row.record.clone();
            let on = &record["on"];
            let selection = on == "selectedText";
            let target = if selection || on.is_null() {
                result
            } else {
                list(&result["parts"])
                    .iter()
                    .find(|p| p["on"] == *on && p.get("state").is_none())
                    .unwrap_or_else(|| panic!("missing part for {}", record["input"]))
            };
            record["style"] = target["style"]
                .as_array()
                .expect("converted declarations")
                .iter()
                .filter(|s| !selection || s["when"]["highlight"] == "selection")
                .map(|s| json!([s["property"], s["value"]]))
                .collect();
            record["unresolved"] = json!(
                target["unresolvedStyle"]
                    .as_array()
                    .expect("unresolved declarations")
                    .len()
            );
            record
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_input_matches_the_recording_in_order_before_conversion() {
        let recorded: Vec<V> = serde_json::from_str(include_str!(
            "../../../../fixtures/native-styles/samples.json"
        ))
        .expect("sample recording");
        assert_eq!(ROWS.len(), recorded.len());
        for (index, (row, mut expected)) in ROWS.iter().zip(recorded).enumerate() {
            let fields = expected.as_object_mut().expect("recorded row");
            fields.remove("style");
            fields.remove("unresolved");
            assert_eq!(row.record, expected, "sample {index}");
        }
    }

    #[test]
    fn first_android_fact_keeps_the_input_and_value() {
        let (own, parent, others, companions) = first(&json!("Android/R.attr.alpha"));
        assert_eq!(own["platform"], "Android");
        assert_eq!(own["path"], "R.attr.alpha");
        assert_eq!(own["value"], 0.5);
        assert!(parent.is_null() && list(&others).is_empty() && companions.is_empty());
    }

    #[test]
    #[should_panic(expected = "No sample for kind unknown")]
    fn unknown_write_is_an_error() {
        scalar(&json!({"kind":"unknown"}));
    }

    #[test]
    #[should_panic(expected = "one conversion per sample")]
    fn missing_converter_output_is_an_error() {
        records(&[]);
    }
}
