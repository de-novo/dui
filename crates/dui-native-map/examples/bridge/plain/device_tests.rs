//! The tables, the route rules and the parts of a start screen on plain values.
use super::*;
use serde_json::{Value as Json, json};

fn run(name: &str, args: &[Value]) -> Value {
    content_operation(name, args).unwrap_or_else(|failed| panic!("{name}: {failed}"))
}
fn table(name: &str, args: Json) -> Json {
    let args: Vec<_> = args
        .as_array()
        .expect("arguments")
        .iter()
        .map(marked)
        .collect();
    run(name, &args).json()
}
fn names(platform: &str) -> Value {
    let platform = Value::Text(platform.into());
    Value::Operation(std::rc::Rc::new(Operation::ClassName { platform }))
}
fn flutter(part_name: &str) -> Value {
    part(
        &run("catalog.changes", &[Value::Text("flutter".into())]),
        part_name,
    )
}

#[test]
fn a_table_is_one_value_and_follows_packages() {
    assert!(same(&flutter("routeBars"), &flutter("routeBars")));
    assert_eq!(table("catalog.changes", json!(["nowhere"])), json!({}));
    let unknown = json!(["flutter", "material.Nothing"]);
    assert_eq!(table("catalog.binding", unknown), Json::Null);
    let packed = json!(["flutter", "Switch", {"material.Switch":1}]);
    assert_eq!(table("catalog.name", packed), "material.Switch");
    let other = json!(["flutter", "Switch", {}]);
    assert_eq!(table("catalog.name", other), "Switch");
    let nowhere = json!(["nowhere", "Switch", {"$undefined":true}]);
    assert_eq!(table("catalog.name", nowhere), "Switch");
    let rules = json!(["nowhere", "Switch", "switch"]);
    assert_eq!(table("catalog.rules", rules), json!({"any":{}}));
    let failed = content_operation("catalog.typo", &[]).err();
    assert_eq!(
        failed.as_deref(),
        Some("TypeError: typo is not an operation")
    );
}

#[test]
fn a_dialog_speaks_once_and_a_supplied_leading_widget_suppresses_that_request() {
    let kind = "cupertino.CupertinoNavigationBar";
    let title = Value::of(&json!({"type":"Title"}));
    let said = Operation::recorded(Ok(Value::Text("Cancel".into())));
    let bar = |arguments: Option<Json>| {
        let node = json!({"type":kind,"environment":{"route":
            {"isDialog":true,"canPop":true,"isPage":true,"isTitled":true}},"speaker":{}});
        let node = scope(
            &[
                Value::of(&node),
                title.clone(),
                Value::Operation(said.clone()),
            ],
            |args| {
                let route = args[0].field("environment").field("route");
                set(route, text("title"), args[1]);
                set(args[0].field("speaker"), text("say"), args[2]);
                if arguments.is_some() {
                    set(args[0], text("arguments"), object([("leading", args[1])]))
                }
                value(args[0])
            },
        );
        run(
            "device.bar",
            &[flutter("routeBars"), node, names("flutter")],
        )
    };
    let implied = bar(None);
    assert!(same(&part(&implied, "arguments.middle"), &title));
    let cancel = part(&implied, "arguments.leading.arguments.child");
    assert_eq!(cancel.json(), "Cancel");
    let own = bar(Some(json!({})));
    assert!(same(&part(&own, "arguments.leading"), &title));
    let Operation::Recorded { calls, .. } = &*said else {
        panic!("a recorded operation")
    };
    let word = flutter("routeBars.bars").fields();
    let word = word
        .iter()
        .find(|(name, _)| **name == *kind)
        .expect("the bar");
    let word = part(&word.1, "cancel.word").json();
    assert!(word.is_string());
    assert_eq!(json!(*calls.borrow()), json!([[word]]));
}

#[test]
fn a_dialog_that_cannot_speak_is_an_error() {
    let node = json!({"type":"cupertino.CupertinoNavigationBar","environment":{"route":
        {"isDialog":true,"canPop":true,"isPage":true,"isTitled":true}}});
    for (speaker, message) in [
        (None, "Cannot read properties of undefined (reading 'say')"),
        (Some(json!({})), "speaker.say is not a function"),
    ] {
        let mut node = node.clone();
        if let Some(speaker) = speaker {
            node["speaker"] = speaker
        }
        let args = [flutter("routeBars"), Value::of(&node), names("flutter")];
        let failed = content_operation("device.bar", &args).err();
        assert_eq!(failed, Some(format!("TypeError: {message}")));
    }
}
