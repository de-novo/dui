//! Test the recorded look, including the difference between a matching
//! control number and a number that its look actually draws.
use super::*;
#[test]
fn visible_slider_values_and_item_conditions() {
    let slider =
        |name: &str, args: V| json!({"platform":"flutter","widget":{"type":name,"arguments":args}});
    let simple = slider("material.Slider", json!({"value":0.4}));
    let second = json!({"value":0.4,"secondaryTrackValue":0.7});
    let mut cases = [
        (simple.clone(), "arguments/value"),
        (
            slider("material.Slider", second.clone()),
            "arguments/secondaryTrackValue",
        ),
        (
            slider("cupertino.CupertinoSlider", second),
            "arguments/secondaryTrackValue",
        ),
        (
            slider("material.Slider", json!({"value":0.4,"made":"up"})),
            "arguments/value",
        ),
        (simple, "arguments/other"),
    ];
    let output = run(cases
        .iter()
        .map(|(entry, _)| json!(["convertWidget", [entry["platform"], entry["widget"]]]))
        .collect());
    let mut checks = vec![];
    for ((entry, place), result) in cases.iter_mut().zip(output) {
        entry["gives"] = result;
        checks.push(json!(["proofOf", [entry, place]]));
    }
    checks.push(json!([
        "provenInput",
        ["Flutter\tmaterial.DatePickerDialog.initialDate"]
    ]));
    checks.push(json!(["itemPlaces",[{"root":{"repeat":"slot:content","when":[{"if":["item:has:line-start","!next:has:hidden"],"style":{}},{"if":["item:selected","has:own"],"style":{}}]}}]]));
    let rows = run(checks);
    assert_eq!(rows[0]["where"], "control slider: number value");
    assert_eq!(rows[1]["where"], "control slider: number secondary");
    for (row, needle) in [(&rows[2], "number secondary"), (&rows[3], "made")] {
        assert!(row["reason"].as_str().expect("reason").contains(needle))
    }
    assert_eq!(rows[4]["reason"], "the widget has no arguments/other");
    assert!(rows[5]["where"].as_str().is_some_and(|s| !s.is_empty()));
    assert_eq!(
        rows[6],
        json!(["number line-start", "number hidden", "state selected"])
    );
}
#[test]
fn keyboard_shortcuts_and_modal_drawer() {
    let drawer = |state: &str| json!(["emptyControl",[{"platform":"compose","type":"ModalNavigationDrawer","location":{"file":"a","line":1,"column":1},"arguments":{"content":"Inbox","drawerContent":"Mail","drawerState":{"type":"DrawerState","arguments":{"currentValue":state}}}}]]);
    let calls = vec![drawer("Open"), drawer("Closed")];
    let mut labels = Vec::new();
    for key in json!(["<Control><Shift>a", "F5", "<Fn>a", "<Control>", "", null])
        .as_array()
        .expect("shortcuts")
    {
        labels.push(json!(["acceleratorKeys", [key]]))
    }
    let (rows, labels) = (run(calls), run(labels));
    let mut style = json!({});
    for item in rows[0]["children"][1]["style"].as_array().expect("overlay") {
        style[item["property"].as_str().expect("name")] = item["value"]["value"].clone();
    }
    assert_eq!(style["position"], "fixed");
    for side in ["top", "right", "bottom", "left"] {
        assert_eq!(style[side], 0)
    }
    assert_eq!(rows[1]["children"].as_array().expect("content").len(), 1);
    assert_eq!(labels[0], json!(["Ctrl", "Shift", "A"]));
    assert_eq!(labels[1], json!(["F5"]));
    for row in &labels[2..] {
        assert_eq!(row, &json!({"$undefined":true}))
    }
}
#[test]
fn tooltip_keeps_compact_chip_action_and_selection() {
    let chip = |extra: V| {
        let mut args = json!({"label":"One","tooltip":"Add a row","isTooltipVisible":true,"visualDensity":"VisualDensity.compact","selected":true});
        args.as_object_mut()
            .expect("args")
            .extend(extra.as_object().expect("actions").clone());
        json!(["convertWidget",["flutter",{"type":"material.InputChip","arguments":args}]])
    };
    let mut calls = vec![chip(json!({"isEnabled":true}))];
    for action in ["onPressed", "onSelected", "onDeleted"] {
        calls.extend([
            chip(json!({(action):true})),
            chip(json!({(action):true,"isEnabled":false})),
        ])
    }
    for (i, row) in run(calls).iter().enumerate() {
        assert_eq!(row["tag"], "tooltip target");
        let c = &row["content"][0]["control"];
        for key in ["density-horizontal", "density-vertical"] {
            assert_eq!(c["numbers"][key], -2)
        }
        let state = c["state"].as_array().expect("chip state");
        assert!(state.contains(&json!("selected")));
        assert_eq!(state.contains(&json!("disabled")), i % 2 == 0);
        if i == 0 {
            assert_eq!(c["numbers"]["no-action"], 1)
        } else if i % 2 == 1 {
            assert!(c["numbers"].get("no-action").is_none())
        }
    }
}
