//! Live reader checks. Rust supplies the inputs and compares the replies.
//! Node only holds the objects, callbacks and values that JSON cannot carry.
use crate::calendar_proofs::run;
use serde_json::{Value as V, json};
fn call(export: &str, args: V) -> V {
    json!(["$call", [null, { "$export": export }, args]])
}
fn hold(name: &str, value: V) -> V {
    json!(["$let", [name, value]])
}
fn same(a: V, b: V) -> V {
    json!(["$same", [a, b]])
}
fn returns(log: &str, value: V) -> V {
    json!({"$log":log,"returns":value})
}
fn calls(log: &str) -> V {
    json!(["$calls", [log]])
}
fn value(reply: &V) -> &V {
    reply
        .get("value")
        .unwrap_or_else(|| panic!("a value, not {reply}"))
}
fn message(reply: &V) -> &str {
    reply["error"]["message"]
        .as_str()
        .unwrap_or_else(|| panic!("an error, not {reply}"))
}
fn nothing() -> V {
    json!({"$undefined":true})
}

#[test]
fn argument_names_reject_lists_and_unknown_fields() {
    let only = |record: V| call("inputs.hasOnly", json!([record, ["value", "unit"]]));
    let rows = run(vec![
        only(json!({"value":1})),
        only(json!({})),
        only(json!({"value":1,"other":nothing()})),
        only(json!([])),
        only(json!(null)),
        call("inputs.definingInput", json!([nothing()])),
        call("inputs.hasArguments", json!(["nope/none", {}])),
        call("inputs.sdkTheme", json!(["iOS", "none"])),
    ]);
    let want = [true, true, false, false, false];
    for (row, want) in rows.iter().zip(want) {
        assert_eq!(value(row), &json!(want));
    }
    assert_eq!(value(&rows[5]), &nothing());
    assert_eq!(value(&rows[6]), &V::Null);
    assert_eq!(message(&rows[7]), "Unknown theme iOS/none");
}

#[test]
fn a_callback_result_covers_each_item_or_names_what_is_missing() {
    let read = |value: V| json!([{"path":"first","value":0},{"path":"size(_:)","value":value}]);
    let context = |rule: V, value: V, axis: V| json!([{"rule":rule,"read":read(value),"near":returns("near",axis),"like":returns("like",json!("fact"))}]);
    let each = json!({"each":"cell","gives":{"vertical":"height"}});
    let callback = "observations.callbackRules.callback";
    let rows = run(vec![
        call(callback, context(each.clone(), json!("source"), V::Null)),
        call(
            callback,
            context(each.clone(), json!({"result":4}), V::Null),
        ),
        call(
            callback,
            context(each.clone(), json!({"result":[1]}), V::Null),
        ),
        call(callback, context(each.clone(), V::Null, V::Null)),
        calls("like"),
        call(
            callback,
            context(each, json!({"result":[4,null]}), json!("vertical")),
        ),
        calls("like"),
    ]);
    assert_eq!(
        message(&rows[0]),
        "size(_:) is code of the app, and the facts do not include what it returns"
    );
    assert_eq!(
        message(&rows[1]),
        "size(_:) gives one length for each item, and the facts do not include them all"
    );
    assert_eq!(
        message(&rows[2]),
        "It depends on the scroll axis, and the facts do not include scrollDirection"
    );
    assert_eq!(value(&rows[3]), &json!({}));
    assert_eq!(rows[4], json!([]));
    assert_eq!(value(&rows[5]), &json!({"gives":["fact","fact"]}));
    assert_eq!(
        rows[6],
        json!([["height",4,{"unit":"dp","on":"cell-1"}],["height",null,{"unit":"dp","on":"cell-2"}]])
    );
}

#[test]
fn an_unchanged_result_list_and_a_retained_source_keep_their_identity() {
    let rows = run(vec![
        hold("items", json!([{"index":0,"input":"nope/none"}])),
        json!(["$call", ["layers", {"$export":"drawing.withLayers"}, [{"$ref":"items"}]]]),
        same(json!({"$ref":"items"}), json!({"$ref":"layers"})),
        hold("source", json!({"kept":{"$log":"unused","returns":1}})),
        json!(["$call", ["result", {"$export":"observations.returned"}, [{"result":{"$ref":"source"}}]]]),
        same(json!({"$ref":"source"}), json!({"$ref":"result"})),
        call("observations.returned", json!(["written()"])),
        call("observations.measurement", json!([{"$number":"-0"}])),
        call("observations.measurement", json!([2.5])),
    ]);
    assert_eq!((&rows[2], &rows[5]), (&json!(true), &json!(true)));
    assert_eq!(value(&rows[6]), &nothing());
    assert_eq!(value(&rows[7]), &json!("-0"));
    assert_eq!(value(&rows[8]), &json!(2.5));
}

#[test]
fn a_view_asks_for_each_sibling_once_and_keeps_a_missing_one() {
    let view = |log: &str, sibling: V| {
        call(
            "android-host.convertView",
            json!(["showDividers","middle",nothing(),{"siblings":returns(log,sibling)}]),
        )
    };
    let rows = run(vec![
        view("known", json!({"value":"vertical"})),
        calls("known"),
        view("absent", nothing()),
        calls("absent"),
    ]);
    for log in [&rows[1], &rows[3]] {
        let asked = log.as_array().expect("calls");
        let paths: std::collections::BTreeSet<_> =
            asked.iter().map(|call| call[0].to_string()).collect();
        assert_eq!(paths.len(), asked.len());
        assert!(asked.iter().all(|call| call[1] == json!({"own":true})));
    }
}
