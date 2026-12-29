//! Direct calls captured before migrating the table readers at 508c6f0a7.
//! Compare serialized output too. The encounter order of slots and numbers
//! feeds later readers, and invalid rows can still leave earlier slots.
use super::*;

const CASES: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/table_content.jsonl"
));
fn found() -> V {
    json!({"$json":r#"{"slots":{},"numbers":{},"states":[]}"#})
}

#[test]
fn table_content_matches_every_captured_call() {
    let lines: Vec<_> = CASES.trim().lines().collect();
    assert_eq!(lines.len(), 34);
    let mut steps = vec![];
    // The place of each case's replies and whether it reads a whole widget.
    let mut cases = vec![];
    for (i, line) in lines.iter().enumerate() {
        let case: V = serde_json::from_str(line).expect("a case");
        let op = case[0].as_str().expect("an operation");
        let (node, was, name) = (format!("case{i}"), format!("found{i}"), &case[1]["name"]);
        cases.push((steps.len(), op == "parts", case.clone()));
        steps.push(hold(&node, json!({"$json":line})));
        steps.push(text(reference(&format!("{node}.2"))));
        if op == "parts" {
            let given = reference(&format!("{node}.1"));
            steps.push(call_as(&was, "actions.tables.parts", json!([given])));
            steps.push(text(reference(&was)));
            continue;
        }
        let name = name.as_str().expect("an argument");
        let (rules, thrown) = (format!("rules{i}"), format!("result{i}"));
        let rule = [&case[1]["platform"], &case[1]["type"]];
        steps.push(call_as(&rules, "content.contentRules", json!(rule)));
        steps.push(hold(&was, found()));
        let context = json!({
            "platform":case[1]["platform"],
            "name":name,
            "rule":reference(&format!("{rules}.exact.{name}")),
            "given":reference(&format!("{node}.1.arguments")),
        });
        let given = reference(&format!("{node}.1.arguments.{name}"));
        let args = json!([reference(&was), given, context]);
        steps.push(call_as(
            &thrown,
            &format!("content-host.ACTIONS.{op}"),
            args,
        ));
        steps.push(text(reference(&was)));
        // Only a missing fact may stop a reader.
        if case[2].get("missing").is_some() {
            steps.push(same(
                reference(&format!("{thrown}.constructor")),
                export("missing-fact.Missing"),
            ));
        }
    }
    let rows = run(steps);
    for (i, (at, parts, case)) in cases.iter().enumerate() {
        let label = format!("table content {} {} {}", i + 1, case[1]["type"], case[0]);
        let expected = rows[at + 1].as_str().expect("the captured text");
        if *parts {
            value(&rows[at + 2]);
            assert_eq!(rows[at + 3], expected, "{label}");
            continue;
        }
        let reply = &rows[at + 4];
        // The reader adds this member last.
        let last = match reply.get("value") {
            Some(done) => format!("\"ok\":{}", done != &json!(false)),
            None => {
                assert_eq!(rows.get(at + 6), Some(&json!(true)), "{label}: {reply}");
                format!("\"missing\":{}", json!(message(reply)))
            }
        };
        let state = rows[at + 5].as_str().expect("the found text");
        let state = state.strip_suffix('}').expect("an object");
        assert_eq!(format!("{state},{last}}}"), expected, "{label}");
    }
}

#[test]
fn section_lookup_uses_style_explicit_kind_class_content_and_then_binding() {
    let title = json!({"kind":"title"});
    let subviews = json!([
        {"type":"SwiftUI.Picker","arguments":{"pickerStyle":"navigationLink"},"control":title},
        {"type":"UIKit.UITableViewCell","control":title},
        {"type":"UIKit.UISearchSuggestion"},
        {"type":"UIKit.UITableViewCell"},
        {"type":"App.Custom"},
    ]);
    let table = with(
        json!({"platform":"ios"}),
        widget("UIKit.UITableView", json!({"subviews":subviews})),
    );
    let [table] = made([call("actions.tables.parts", json!([table]))]);
    let line = json!({"variant":"plain","numbers":{"line":1}});
    let gives: Vec<_> = got(&table, "arguments.subviews")
        .as_array()
        .expect("views")
        .iter()
        .map(|one| at(one, "gives"))
        .collect();
    assert_eq!(gives, [Some(&line), None, Some(&line), Some(&line), None]);
}

#[test]
fn a_supplied_null_stops_cell_lookup_while_an_absent_result_allows_the_next_argument() {
    let cases = [
        (json!({}), true),
        (json!({"first":undefined()}), true),
        (json!({"first":null}), false),
    ];
    let mut steps = vec![];
    for (i, (given, _)) in cases.iter().enumerate() {
        let name = format!("found{i}");
        let cell = widget("Cell", with(given.clone(), json!({"second":"B"})));
        let context = json!({"platform":"flutter","rule":{"rows":["first","second"]},"given":{}});
        steps.push(hold(&name, found()));
        steps.push(call(
            "content-host.ACTIONS.rows",
            json!([reference(&name), [cell], context]),
        ));
        steps.push(show(reference(&name)));
    }
    let rows = run(steps);
    for ((given, valid), rows) in cases.iter().zip(rows.chunks(3)) {
        assert_eq!(value(&rows[1]) != &json!(false), *valid, "{given}");
        let slots = got(&rows[2], "slots").as_object().expect("slots");
        assert_eq!(slots.contains_key("content"), *valid, "{given}");
        if *valid {
            assert_eq!(got(&rows[2], "slots.content.0.content"), &json!(["B"]));
        }
    }
}
