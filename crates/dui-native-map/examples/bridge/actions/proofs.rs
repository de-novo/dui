//! Live actions through their installed exports. Node holds the objects, so
//! these steps also compare identity, callbacks and `undefined`.
use crate::calendar_proofs::run;
use serde_json::{Value as V, json};

fn call(export: &str, args: V) -> V {
    json!(["$call", [null, { "$export": export }, args]])
}
fn call_as(name: &str, export: &str, args: V) -> V {
    json!(["$call", [name, { "$export": export }, args]])
}
fn hold(name: &str, value: V) -> V {
    json!(["$let", [name, value]])
}
fn held(path: &str) -> V {
    json!({ "$ref": path })
}
fn same(a: &str, b: &str) -> V {
    json!(["$same", [held(a), held(b)]])
}
fn show(path: &str) -> V {
    json!(["$show", [held(path)]])
}
fn undefined() -> V {
    json!({"$undefined":true})
}

#[test]
fn tables_keep_the_identity_of_a_rule_and_follow_packages() {
    let rows = run(vec![
        call_as("a", "content.changeRules", json!(["flutter"])),
        call_as("b", "content.changeRules", json!(["flutter"])),
        same("a", "b"),
        call("content.changeRules", json!(["nowhere"])),
        call("content.bindingFor", json!(["flutter", "material.Nothing"])),
        call(
            "content.nameIn",
            json!(["flutter", "Switch", {"material.Switch":1}]),
        ),
        call("content.nameIn", json!(["flutter", "Switch", {}])),
        call("content.nameIn", json!(["nowhere", "Switch", undefined()])),
        call(
            "content.contentRules",
            json!(["nowhere", "Switch", "switch"]),
        ),
    ]);
    assert_eq!(rows[2], true);
    assert_eq!(rows[3]["value"], json!({}));
    assert_eq!(rows[4]["value"], undefined());
    assert_eq!(rows[5]["value"], "material.Switch");
    assert_eq!(rows[6]["value"], "Switch");
    assert_eq!(rows[7]["value"], "Switch");
    assert_eq!(rows[8]["value"], json!({"exact":undefined(),"any":{}}));
}

#[test]
fn a_repeated_fact_is_replaced_once_by_its_index() {
    let rows = run(vec![
        hold(
            "node",
            json!({"platform":"flutter","type":"material.Switch","facts":[]}),
        ),
        call_as(
            "styled",
            "actions.flutter.styles",
            json!([held("node"), "switch"]),
        ),
        json!(["$same", [held("node"), held("styled")]]),
        hold("slots", json!({"content":["A"]})),
        call_as(
            "bands",
            "actions.flutter.wheels",
            json!([{"kind":"wheel"}, held("slots")]),
        ),
        same("bands.slots", "slots"),
        call_as(
            "node2",
            "actions.flutter.adapted",
            json!([undefined(), held("node"), {}]),
        ),
        same("node2", "node"),
    ]);
    assert_eq!(
        (&rows[2], &rows[5], &rows[7]),
        (&json!(true), &json!(true), &json!(true))
    );
}

#[test]
fn separators_share_the_control_and_leave_short_lists_alone() {
    let rows = run(vec![
        hold("items", json!(["a", "b", ["c"]])),
        hold("control", json!({"kind":"divider"})),
        call_as(
            "out",
            "actions.widgets.between",
            json!([held("control"), held("items")]),
        ),
        same("out.1.control", "control"),
        same("out.4", "items.2"),
        call_as(
            "plain",
            "actions.widgets.between",
            json!([undefined(), held("items")]),
        ),
        same("plain", "items"),
        call("actions.widgets.declarations", json!([[], {}])),
        call("actions.widgets.states", json!([undefined(), "ios", {}])),
    ]);
    let line = json!({"control":{"kind":"divider"}});
    assert_eq!(rows[2]["value"], json!(["a", line, "b", line, ["c"]]));
    for index in [3, 4, 6] {
        assert_eq!(rows[index], true)
    }
    assert_eq!(
        (&rows[7]["value"], &rows[8]["value"]),
        (&json!([]), &json!([]))
    );
}

#[test]
fn a_gap_raises_the_exception_of_the_converter_after_the_earlier_writes() {
    let layout = json!({"type":"UICollectionViewCompositionalLayout","arguments":{}});
    let rows = run(vec![
        hold("found", json!({"children":[],"style":[],"numbers":{}})),
        call(
            "content-host.ACTIONS.laidOut",
            json!([held("found"), "layout", {"given":{},"rule":{}}]),
        ),
        call(
            "content-host.ACTIONS.laidOut",
            json!([held("found"), layout, {"given":{},"rule":{}}]),
        ),
        call(
            "content-host.ACTIONS.grid",
            json!([held("found"), [{"type":"A"}], {"rule":{"apart":[1,2]},"given":{"numberOfColumns":0}}]),
        ),
        call("theme-colors.seedColors", json!(["flutter", "unknown"])),
        show("found"),
    ]);
    assert_eq!(rows[1]["value"], false);
    assert_eq!(rows[3]["value"], false);
    assert_eq!(rows[4]["error"]["name"], "TypeError");
    let message = rows[4]["error"]["message"].as_str().expect("message");
    assert!(message.starts_with("Cannot read properties of undefined (reading '"));
    assert_eq!(rows[5]["children"], json!([]));
}

#[test]
fn a_class_that_no_table_lists_passes_through_unchanged() {
    let mut steps = Vec::new();
    for platform in ["flutter", "macos", "ios", "nowhere"] {
        steps.push(hold(
            "view",
            json!({"platform":platform,"type":"App.Unlisted","arguments":{}}),
        ));
        steps.push(call_as(
            "parts",
            "actions.tables.parts",
            json!([held("view")]),
        ));
        steps.push(same("parts", "view"));
    }
    for step in run(steps).iter().skip(2).step_by(3) {
        assert_eq!(step, true)
    }
}

#[test]
fn repeated_unreadable_inputs_leave_the_module_usable() {
    let mut steps = vec![hold("start", json!(1))];
    for _ in 0..4000 {
        steps.push(call("theme-colors.seedColors", json!(["nowhere", null])));
    }
    steps.push(call(
        "actions.widgets.dialog",
        json!([{"actions":[null]}, {}, "macos"]),
    ));
    steps.push(call("theme-colors.colorPairs", json!([[]])));
    let rows = run(steps);
    let message = |row: &V| row["error"]["message"].clone();
    assert_eq!(
        message(&rows[1]),
        "Cannot read properties of undefined (reading 'follows')"
    );
    assert_eq!(message(&rows[4000]), message(&rows[1]));
    assert_eq!(
        message(&rows[4001]),
        "Cannot read properties of null (reading 'type')"
    );
    assert_eq!(rows[4002]["value"], json!({}));
}
