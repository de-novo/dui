//! Link only compiler-resolved bindings. Preserve encounter order until
//! primitive instances have been consumed and duplicate facts replaced.
use super::*;
use std::collections::BTreeMap;

fn list(value: &Value) -> &[Value] {
    value.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}
fn key(row: &Value) -> String {
    format!(
        "{}#{}:{}:{}",
        text(&row["file"]),
        row["start"],
        row["end"],
        text(&row["kind"])
    )
}
fn limitation(row: &mut Value, reason: &str, option: Option<&str>) {
    let mut item = json!({"reason":reason});
    if let Some(option) = option {
        item["option"] = option.into();
    }
    if row["limitations"].is_null() {
        row["limitations"] = json!([]);
    }
    if let Some(items) = row["limitations"].as_array_mut()
        && !items
            .iter()
            .any(|old| old["reason"] == reason && old["option"].as_str() == option)
    {
        items.push(item);
    }
}
fn predicate(slot: &Value) -> Option<&str> {
    let present = &slot["present"];
    if present["status"] != "resolved" {
        return None;
    }
    present["predicate"]["key"]
        .as_str()
        .filter(|s| !s.is_empty())
}

fn link(rows: &mut [Value], instance: &Value) {
    let Some(index) = rows
        .iter()
        .position(|row| row["kind"] == "primitive" && instance["primitive"] == key(row))
    else {
        return;
    };
    for pair in list(&instance["options"]) {
        let option = text(&pair[0]);
        let Some(state) = list(&rows[index]["state"]["controls"])
            .iter()
            .rev()
            .find(|entry| entry[1] == option)
            .map(|entry| text(&entry[0]).to_owned())
        else {
            continue;
        };
        let mut candidates = rows.iter().enumerate().filter(|(_, row)| {
            row["kind"] == "slot"
                && row["file"] == instance["file"]
                && row.get("binding") == pair[1].get("binding")
        });
        let Some((target, _)) = candidates.next() else {
            limitation(
                &mut rows[index],
                "controlled option is not a compiler-resolved state slot",
                Some(option),
            );
            continue;
        };
        if candidates.next().is_some() {
            limitation(
                &mut rows[index],
                "controlled option binding is ambiguous",
                Some(option),
            );
            continue;
        }
        let primitive = &rows[index];
        let presence:Vec<_>=list(&primitive["slots"]).iter().filter(|slot|predicate(slot)==Some(state.as_str())).map(|slot|json!({"slot":slot["name"],"line":slot["line"],"predicate":slot["present"]["predicate"]})).collect();
        if presence.is_empty() {
            continue;
        }
        if !rows[target]["primitive"].is_null() {
            limitation(
                &mut rows[index],
                "controlled state slot is shared by more than one primitive",
                Some(option),
            );
            continue;
        }
        let mut reference = json!({"fact":key(primitive),"state":state,"presence":presence});
        if let Some(name) = primitive.get("primitive") {
            reference["name"] = name.clone();
        }
        let shape = &primitive["state"]["shape"];
        if shape["kind"] == "object"
            && let Some(field) = list(&shape["fields"]).iter().find(|f| f["name"] == state)
        {
            reference["stateShape"] = field["shape"].clone();
        }
        rows[target]["primitive"] = reference;
    }
}

fn finish(rows: Vec<Value>) -> Vec<Value> {
    let (instances, mut rows): (Vec<_>, Vec<_>) = rows
        .into_iter()
        .partition(|row| row["kind"] == "primitiveInstance");
    for instance in instances {
        link(&mut rows, &instance);
    }
    let linked: std::collections::BTreeSet<_> = rows
        .iter()
        .filter(|r| r["kind"] == "slot")
        .filter_map(|r| {
            let p = &r["primitive"];
            Some((
                p["fact"].as_str()?.to_owned(),
                p["state"].as_str()?.to_owned(),
            ))
        })
        .collect();
    for row in rows.iter_mut().filter(|row| row["kind"] == "primitive") {
        let id = key(row);
        let mut keys: Vec<_> = list(&row["slots"])
            .iter()
            .filter_map(predicate)
            .map(str::to_owned)
            .collect();
        keys.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
        keys.dedup();
        for state in keys {
            if !linked.contains(&(id.clone(), state.clone())) {
                limitation(
                    row,
                    &format!(
                        "no compiler-resolved usePrimitive instance links controlled state key {state} to a React state slot"
                    ),
                    None,
                );
            }
        }
        let controls = list(&row["state"]["controls"])
            .iter()
            .map(|p| (text(&p[0]).to_owned(), p[1].clone()))
            .collect();
        row["state"]["controls"] = Value::Object(controls);
    }
    let mut positions = BTreeMap::new();
    let mut result = Vec::new();
    for row in rows {
        let label = if row["kind"] == "searchParam" {
            row.get("label").map(Value::to_string)
        } else {
            None
        };
        let index = *positions.entry((key(&row), label)).or_insert(result.len());
        if index == result.len() {
            result.push(row);
        } else {
            result[index] = row;
        }
    }
    result.sort_by(|a, b| {
        text(&a["file"])
            .encode_utf16()
            .cmp(text(&b["file"]).encode_utf16())
            .then_with(|| a["start"].as_u64().cmp(&b["start"].as_u64()))
            .then_with(|| b["end"].as_u64().cmp(&a["end"].as_u64()))
            .then_with(|| text(&a["kind"]).cmp(text(&b["kind"])))
    });
    result
}

pub(super) fn assemble(result: &mut Value, report: Value) -> Result<(), (u8, Value)> {
    for field in ["compilerProvenance", "compilerDiscovery"] {
        result[field] = report[field].clone();
    }
    if result.get("inputTypes").is_some() {
        return Ok(());
    }
    for field in ["versions", "versionNotes"] {
        if let Some(value) = report.get(field) {
            result[field] = value.clone();
        }
    }
    let Value::Array(rows) = result["facts"].take() else {
        return Err(failure(3, "missing facts"));
    };
    let mut expanded = Vec::with_capacity(rows.len());
    for row in rows {
        if matches!(
            row["kind"].as_str(),
            Some(
                "slotObservation"
                    | "responseObservation"
                    | "queryObservation"
                    | "paramObservation"
                    | "branchObservation"
                    | "fieldsObservation"
                    | "callObservation"
            )
        ) {
            super::observations::expand(row, &mut expanded);
        } else if row["kind"] == "instanceObservation" {
            if let Some(instance) =
                super::primitives::instance(row, list(&report["primitiveRules"]))
            {
                expanded.push(instance);
            }
        } else if row["kind"] == "renderObservation" {
            let mut row = row;
            let site = row
                .as_object_mut()
                .expect("render observation")
                .remove("site")
                .unwrap_or_default();
            if !text(&site["path"]).contains("/node_modules/") {
                row["kind"] = "renders".into();
                row["label"] = site["symbol"].clone();
                row["target"] = site["file"].clone();
                expanded.push(row);
            }
        } else if row["kind"] == "primitiveObservation" {
            expanded.push(super::primitives::assemble(row));
        } else {
            super::controls::expand(row, list(&report["controlRules"]), &mut expanded);
        }
    }
    result["facts"] = Value::Array(finish(expanded));
    let Some(graph) = result["moduleGraph"].as_object_mut() else {
        return Err(failure(3, "missing module graph"));
    };
    for deps in graph.values_mut().filter_map(Value::as_array_mut) {
        deps.sort_by(|a, b| text(a).encode_utf16().cmp(text(b).encode_utf16()));
        deps.dedup();
    }
    let mut sources: Vec<_> = graph.keys().cloned().collect();
    sources.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    result["sourceFiles"] = json!(sources);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn links_before_dedup_and_preserves_ambiguous_evidence() {
        let primitive = json!({"file":"a","kind":"primitive","start":1,"end":7,"primitive":"Menu",
            "slots":[{"name":"Body","line":4,"present":{"status":"resolved","predicate":{"key":"visible"}}}],
            "state":{"controls":[["visible","open"]],"shape":{"kind":"object","fields":[{"name":"visible","shape":{"kind":"boolean"}}]}}});
        let instance = json!({"file":"b","kind":"primitiveInstance","primitive":"a#1:7:primitive","options":[["open",{"binding":2}]]});
        let slot = json!({"file":"b","kind":"slot","start":4,"end":6,"binding":2});
        let linked = finish(vec![slot.clone(), primitive.clone(), instance.clone()]);
        assert_eq!(linked[0]["state"]["controls"]["visible"], "open");
        assert_eq!(linked[1]["primitive"]["stateShape"]["kind"], "boolean");
        assert_eq!(linked[1]["primitive"]["presence"][0]["line"], 4);
        let ambiguous = finish(vec![
            slot.clone(),
            slot,
            primitive,
            instance.clone(),
            instance,
        ]);
        assert_eq!(ambiguous.len(), 2);
        assert_eq!(
            ambiguous[0]["limitations"][0]["reason"],
            "controlled option binding is ambiguous"
        );
        assert_eq!(list(&ambiguous[0]["limitations"]).len(), 2);
    }
    #[test]
    fn search_labels_survive_and_last_value_wins_in_first_position() {
        let row = |name: &str, n: u32| json!({"file":"a","start":2,"end":3,"kind":"searchParam","label":name,"n":n});
        assert_eq!(
            finish(vec![row("z", 1), row("a", 2), row("z", 3)]),
            [row("z", 3), row("a", 2)]
        );
    }
}
