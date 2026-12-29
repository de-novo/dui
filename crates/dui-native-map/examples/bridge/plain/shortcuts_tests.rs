//! The labels of keyboard shortcuts, with a speaker that records what it is asked.
use super::*;
use serde_json::{Value as Json, json};

/// A label with a speaker for this platform, and the words that it was asked for.
fn asked(key: &Json, platform: &str) -> (Json, Json) {
    let say = Operation::recorded(Ok(Value::Text("spoken".into())));
    let speaker = scope(&[Value::Operation(say.clone())], |args| {
        value(object([
            ("say", args[0]),
            ("targetPlatform", text(platform)),
        ]))
    });
    let label = label("shortcutText", &[Value::of(key), speaker]).expect("a label");
    let Operation::Recorded { calls, .. } = &*say else {
        panic!("a recorded operation")
    };
    (label.json(), json!(*calls.borrow()))
}
fn single(arguments: Json) -> Json {
    json!({"type":"widgets.SingleActivator","arguments":arguments})
}

#[test]
fn a_shortcut_asks_for_its_key_first_and_needs_a_speaker() {
    let key = single(json!({"trigger":"LogicalKeyboardKey.home","meta":true}));
    let labels = json!([
        ["material.keyboardKeyHome"],
        ["material.keyboardKeyMetaWindows"]
    ]);
    let made = asked(&key, "windows");
    assert_eq!(made, (json!("spoken+spoken"), labels));
    let key = Value::of(&key);
    for (args, source) in [
        (vec![key.clone()], "undefined' as it is undefined"),
        (vec![key, Value::Null], "object null' as it is null"),
    ] {
        let failed = label("shortcutText", &args).err();
        let expected = format!("TypeError: Cannot destructure property 'say' of '{source}.");
        assert_eq!(failed, Some(expected));
    }
}

#[test]
fn a_key_name_starts_with_a_whole_capital_letter() {
    // This small letter takes two UTF-16 units.
    let key = single(json!({"trigger":"LogicalKeyboardKey.\u{10428}a"}));
    let labels = json!([["material.keyboardKey\u{10400}a"]]);
    assert_eq!(asked(&key, "windows"), (json!("spoken"), labels));
}

#[test]
fn an_unknown_modifier_has_no_label() {
    for name in ["Fn", "constructor", "__proto__"] {
        let named = Value::Text(format!("<{name}>a").as_str().into());
        let label = label("acceleratorKeys", &[named]).expect("an answer");
        assert!(matches!(label, Value::Missing), "{name}");
    }
}

#[test]
fn an_activator_fills_its_slot_and_stays_open_without_a_label() {
    let act = |kind: &str| {
        let environment = Value::of(&json!({"targetPlatform":"macos"}));
        let speaker = word("speakerAt", &[environment]).expect("a speaker");
        let rule = Value::of(&json!({"activator":"label"}));
        let context = scope(&[rule, speaker], |args| {
            value(object([("rule", args[0]), ("speaker", args[1])]))
        });
        let key =
            json!({"type":kind,"arguments":{"trigger":"LogicalKeyboardKey.keyS","meta":true}});
        content("activator", &Value::of(&key), &context).map(|made| made.json())
    };
    let found = json!({"slots":{"label":["⌘ S"]},"numbers":{},"children":[]});
    assert_eq!(act("widgets.SingleActivator"), Ok(json!({"found":found})));
    let open = json!({"found":{"slots":{},"numbers":{},"children":[]},"answer":false});
    assert_eq!(act("LogicalKeySet"), Ok(open));
}
