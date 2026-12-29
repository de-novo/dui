//! Direct Android and Compose readers against their recorded results. Text
//! compares the order of nested members, and missing stays apart from inert.
use super::*;
use std::collections::BTreeSet;

#[test]
fn android_and_compose_values_retain_the_order_and_result_of_each_write() {
    let lines: Vec<_> = include_str!("../../../../../tests/android_values.jsonl")
        .trim()
        .lines()
        .collect();
    let mut steps = Steps::default();
    let mut kinds = BTreeSet::new();
    let mut cases = vec![];
    for line in &lines {
        let kind = {
            let case: V = serde_json::from_str(line).expect("a case");
            said(&case[0]).to_owned()
        };
        steps.add(hold("case", raw(line)));
        let read = if kind == "gap" {
            steps.add(call_as(
                "read",
                "@readers.androidValue",
                json!(["gap", {"value":reference("case.1.value"),"size":reference("case.1.size")}]),
            ))
        } else {
            let siblings = json!({"siblings":returns("siblings",reference("case.1.extra"))});
            steps.add(spread("options", "case.1.options", siblings));
            steps.add(call_as(
                "read",
                "@readers.convertAndroid",
                json!([
                    kind,
                    reference("case.1.value"),
                    reference("case.1.unit"),
                    reference("options")
                ]),
            ))
        };
        let skipped = steps.add(nothing("read"));
        let written = steps.add(text(reference("read")));
        let expected = steps.add(text(reference("case.2")));
        cases.push((kind.clone(), read, skipped, written, expected));
        kinds.insert(kind);
    }
    let names = steps.add(call("rust.call", json!([{"android":"names"}])));
    let rows = steps.run();
    for (index, (kind, read, skipped, written, expected)) in cases.iter().enumerate() {
        let case = format!("{kind} case {}", index + 1);
        assert!(
            rows[*read].get("error").is_none(),
            "{case}: {}",
            rows[*read]
        );
        let actual = if rows[*skipped] == json!(true) {
            r#"{"tag":"skip"}"#.to_owned()
        } else if rows[*read]["value"] == undefined() {
            r#"{"tag":"unknown"}"#.to_owned()
        } else {
            format!(r#"{{"tag":"value","output":{}}}"#, said(&rows[*written]))
        };
        assert_eq!(actual, said(&rows[*expected]), "{case}");
    }
    let mut known: BTreeSet<_> = list(value(&rows[names]))
        .iter()
        .map(|name| said(name).to_owned())
        .collect();
    known.insert("gap".to_owned());
    assert_eq!(kinds, known);
}

#[test]
fn an_absent_drawable_is_unresolved_and_an_explicit_null_clears_it() {
    let convert = |kind: &str, value: V, options: V| {
        call_as(
            "read",
            "@readers.convertAndroid",
            json!([kind, value, undefined(), options]),
        )
    };
    let options = json!({"aspect":"color"});
    let rows = run(vec![
        convert("androidDrawable", undefined(), options.clone()),
        convert("androidDrawable", V::Null, options),
        convert("composeShareBasis", undefined(), json!({})),
        nothing("read"),
        convert("composeInk", undefined(), json!({})),
        convert("composeInk", V::Null, json!({})),
        nothing("read"),
    ]);
    assert_eq!(value(&rows[0]), &undefined());
    assert_eq!(
        value(&rows[1]),
        &json!({"kind":"color","value":"#00000000"})
    );
    assert_eq!(rows[3], json!(true));
    assert_eq!(value(&rows[4]), &undefined());
    assert_eq!(rows[6], json!(true));
}
