//! Operations called by their name, and the labels of keyboard shortcuts.
use super::*;

#[test]
fn a_shortcut_reads_its_speaker_once_and_needs_one() {
    let text = "actions.shortcuts.shortcutText";
    let key = json!({"type":"widgets.SingleActivator",
        "arguments":{"trigger":"LogicalKeyboardKey.home","meta":true}});
    let speaker = json!({"say":{"$log":"say","returns":"spoken"},
        "targetPlatform":{"$getter":{"$log":"platform","returns":"windows"}}});
    let rows = run(vec![
        call(text, json!([key, speaker])),
        json!(["$calls", ["platform"]]),
        json!(["$calls", ["say"]]),
        call(text, json!([key])),
        call(text, json!([key, null])),
    ]);
    assert_eq!(value(&rows[0]), &json!("spoken+spoken"));
    assert_eq!(rows[1], json!([[]]));
    let labels = json!([
        ["material.keyboardKeyHome"],
        ["material.keyboardKeyMetaWindows"]
    ]);
    assert_eq!(rows[2], labels);
    for (row, source) in rows[3..].iter().zip([
        "undefined' as it is undefined",
        "object null' as it is null",
    ]) {
        let expected = format!("Cannot destructure property 'say' of '{source}.");
        assert_eq!(message(row), expected);
    }
}

#[test]
fn an_unknown_operation_is_an_error() {
    let names = [
        "typo.table",
        "catalog.typo",
        "collections.typo",
        "device.typo",
        "flutter.typo",
        "programs.typo",
        "registry.typo",
        "themes.typo",
        "tree.typo",
        "widgets.typo",
    ];
    let rows = run(names
        .map(|name| call(&format!("actions.{name}"), json!([])))
        .to_vec());
    for (row, name) in rows.iter().zip(names) {
        assert!(
            message(row).ends_with("is not an operation"),
            "{name}: {row}"
        );
    }
}

#[test]
fn a_key_name_starts_with_a_whole_capital_letter() {
    // This small letter takes two UTF-16 units.
    let key = json!({"type":"widgets.SingleActivator",
        "arguments":{"trigger":"LogicalKeyboardKey.\u{10428}a"}});
    let rows = run(vec![
        call(
            "actions.shortcuts.shortcutText",
            json!([key, {"say":{"$log":"say","returns":"spoken"}}]),
        ),
        json!(["$calls", ["say"]]),
    ]);
    assert_eq!(value(&rows[0]), &json!("spoken"));
    assert_eq!(rows[1], json!([["material.keyboardKey\u{10400}a"]]));
}
