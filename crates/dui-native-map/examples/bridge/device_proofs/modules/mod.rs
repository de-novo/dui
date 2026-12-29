//! Regression tests of the native-map modules through their installed exports.
//! Rust builds every input and checks every reply. Node only holds the live
//! objects, so a test can also compare identity, callbacks and `undefined`.
#![allow(dead_code)]
use crate::calendar_proofs::run;
use serde_json::{Value as V, json};
mod dates;
mod parts;
mod places;
mod styles;
mod trees;
mod values;

/// Call an export such as `controls.controlTree`. The reply is
/// `{"value": ..}` or `{"error": {"name", "message"}}`.
///
/// `dates.<op>` and `actions.<op>` name an operation of Rust, which has one
/// entry for all of them.
fn call(export: &str, args: V) -> V {
    let (export, args) = entry(export, args);
    json!(["$call", [null, { "$export": export }, args]])
}
fn entry(export: &str, args: V) -> (&str, V) {
    let (entry, op) = match export.split_once('.') {
        Some(("dates", op)) => ("calendar-interop.dates", op),
        Some(("actions", op)) => ("content-host.content", op),
        _ => return (export, args),
    };
    let mut all = vec![json!(op)];
    all.extend(args.as_array().expect("arguments").iter().cloned());
    (entry, json!(all))
}
/// The same call. Its live result stays available to `reference(name)`.
fn call_as(name: &str, export: &str, args: V) -> V {
    let (export, args) = entry(export, args);
    json!(["$call", [name, { "$export": export }, args]])
}
/// Hold a live value for later steps.
fn hold(name: &str, value: V) -> V {
    json!(["$let", [name, value]])
}
/// A held value or one of its members, such as `found.slots.content.0`.
fn reference(path: &str) -> V {
    json!({ "$ref": path })
}
fn export(path: &str) -> V {
    json!({ "$export": path })
}
/// A callback that logs its arguments and always returns `value`.
fn returns(log: &str, value: V) -> V {
    json!({ "$log": log, "returns": value })
}
/// A callback that logs its arguments and looks the first one up.
fn looks_up(log: &str, table: V) -> V {
    json!({ "$log": log, "table": table })
}
/// A callback that a correct reader never calls.
fn unused() -> V {
    json!({ "$log": "unused", "throws": "unexpected observation" })
}
/// Whether two live values are the same object.
fn same(a: V, b: V) -> V {
    json!(["$same", [a, b]])
}
/// The current state of a live value, after earlier steps changed it.
fn show(value: V) -> V {
    json!(["$show", [value]])
}
/// The serialized text of a value, when the order of its keys matters.
fn text(value: V) -> V {
    json!(["$text", [value]])
}
/// The arguments of every logged call.
fn calls(log: &str) -> V {
    json!(["$calls", [log]])
}
fn undefined() -> V {
    json!({"$undefined":true})
}
/// `NaN`, `Infinity`, `-Infinity` or `-0`, as an input and in a reply.
fn number(name: &str) -> V {
    json!({ "$number": name })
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
/// Every element of a converted tree, parents first.
fn nodes(root: &V) -> Vec<&V> {
    let mut found = vec![root];
    for child in root["children"].as_array().into_iter().flatten() {
        found.extend(nodes(child));
    }
    found
}
/// The arguments of `controlTree`. `convert` is a live callback.
fn tree(root: V, convert: V) -> V {
    let mut root = root;
    if root.get("location").is_none() {
        root["location"] = json!({"file":"app","line":1,"column":1,"start":0,"end":1});
    }
    call("controls.controlTree", json!([root, convert]))
}

#[test]
fn live_steps_keep_identity_callbacks_and_values_outside_json() {
    let rows = run(vec![
        hold(
            "held",
            json!({"a":{"b":1},"n":number("NaN"),"u":undefined(),"z":number("-0")}),
        ),
        same(reference("held.a"), reference("held.a")),
        same(reference("held.a"), json!({"b":1})),
        call_as(
            "tint",
            "app-tint.tintAt",
            json!(["ios",{"arguments":{"accentColor":null}},{"said":"tint","colors":{"label":{}}}]),
        ),
        call(
            "appearance.appleSizeRules.buttonWidth",
            json!([{"rule":{},"read":[{"value":null}],"like":unused()}]),
        ),
        calls("unused"),
        text(json!({"b":1,"a":undefined()})),
    ]);
    assert_eq!(
        rows[0],
        json!({"a":{"b":1},"n":number("NaN"),"u":undefined(),"z":number("-0")})
    );
    assert_eq!((&rows[1], &rows[2]), (&json!(true), &json!(false)));
    assert_eq!(value(&rows[3])["said"], "tint");
    assert_eq!(message(&rows[4]), "The size null of a button is not known");
    assert_eq!(rows[5], json!([]));
    assert_eq!(rows[6], json!("{\"b\":1}"));
}
