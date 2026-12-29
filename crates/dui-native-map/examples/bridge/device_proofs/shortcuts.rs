//! Check the same menu labels against live locale dictionaries and named keys.
use super::*;
#[test]
fn ordered_modifiers_localized_names_and_character_shift() {
    let single = |key: &str, held: V, env: V| {
        let mut args = held;
        args["trigger"] = json!(format!("LogicalKeyboardKey.{key}"));
        json!(["shortcut",[{"type":"widgets.SingleActivator","arguments":args},env]])
    };
    let held = json!({"shift":true,"control":true,"alt":true,"meta":true});
    let mut batch = vec![
        single("keyS", held.clone(), json!({})),
        single("keyS", held.clone(), json!({"targetPlatform":"windows"})),
        single("keyS", held, json!({"targetPlatform":"macos"})),
        single("delete", json!({"control":true}), json!({"locale":"de"})),
    ];
    batch.extend(
        ["arrowLeft", "enter", "digit7", "comma", "f5"]
            .map(|key| single(key, json!({}), json!({}))),
    );
    batch.extend([
 json!(["shortcut",[{"type":"widgets.CharacterActivator","arguments":{"character":"?","shift":true,"control":true}},{}]]),
 single("launchMail",json!({}),json!({})),
 single("",json!({}),json!({})),
 json!(["shortcut",[{"type":"LogicalKeySet"},{}]]),
 ]);
    assert_eq!(
        run(batch),
        json!([
            "Alt+Ctrl+Meta+Shift+S",
            "Alt+Ctrl+Win+Shift+S",
            "⌃ ⌥ ⇧ ⌘ S",
            "Strg+Entf",
            "←",
            "↵",
            "7",
            ",",
            "F5",
            "Ctrl+?",
            {"$undefined":true},
            {"$undefined":true},
            {"$undefined":true}
        ])
        .as_array()
        .expect("expected labels")
        .clone()
    );
}
#[test]
fn gdk_and_apple_key_names() {
    let rows = run(vec![
        json!(["acceleratorKeys", ["<Control><Shift>a"]]),
        json!(["acceleratorKeys", ["F5"]]),
        json!(["acceleratorKeys", ["<Fn>a"]]),
        json!(["acceleratorKeys", ["<Control>"]]),
        json!(["acceleratorKeys", [""]]),
        json!(["acceleratorKeys", [null]]),
        json!([
            "acceleratorOf",
            ["GDK_KEY_s", ["GDK_CONTROL_MASK", "GDK_ALT_MASK"]]
        ]),
        json!(["keySigns", ["S", ["command", "control"]]]),
        json!(["keySigns", ["x", ["shift", "shift"]]]),
    ]);
    assert_eq!(
        json!(rows),
        json!([
            ["Ctrl", "Shift", "A"],
            ["F5"],
            {"$undefined":true},
            {"$undefined":true},
            {"$undefined":true},
            {"$undefined":true},
            "<CONTROL><ALT>s",
            ["S", "⌃⇧⌘"],
            ["X", "⇧"]
        ])
    );
}
fn action(name: &str, value: V, rule: V, given: V) -> V {
    json!(["contentAction", [name, value, rule, given]])
}
#[test]
fn chooser_defaults_group_order_and_measured_limits() {
    let apps = json!([{"name":"Alpha","isDefault":true,"isRecommended":true},{"name":"Beta","isRecommended":true},{"name":"Gamma"}]);
    let shown = |given: V| {
        action(
            "installed",
            apps.clone(),
            json!({"installed":"list"}),
            given,
        )
    };
    let buttons = |given| {
        action(
            "appButtons",
            json!(true),
            json!({"appButtons":"apps"}),
            given,
        )
    };
    let rows = run(vec![
        shown(json!({})),
        action(
            "installed",
            apps.clone(),
            json!({"installed":"focused"}),
            json!({}),
        ),
        shown(json!({"show-default":true,"show-other":true})),
        shown(json!({"show-all":true})),
        shown(json!({"show-fallback":true})),
        shown(json!({"show-all":true,"show-default":true})),
        action("installed", json!([]), json!({}), json!({})),
        action("installed", json!([{"name":"Gamma"}]), json!({}), json!({})),
        buttons(json!({"apps":[]})),
        buttons(json!({})),
    ]);
    let labels = |i: usize| {
        rows[i]["found"]["children"]
            .as_array()
            .expect("children")
            .iter()
            .map(|row| {
                let ctrl = &row["control"];
                let mut label = if ctrl["variant"] == "heading" {
                    String::from("# ")
                } else {
                    String::new()
                };
                label.push_str(row["slots"]["label"][0].as_str().expect("label"));
                if let Some(states) = ctrl["state"].as_array() {
                    for state in states {
                        label.push(' ');
                        label.push_str(state.as_str().expect("state"))
                    }
                }
                label
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(labels(0), ["# Recommended Apps", "Alpha selected", "Beta"]);
    assert_eq!(labels(1)[1], "Alpha selected focused");
    assert_eq!(
        labels(2),
        [
            "# Default App",
            "Alpha selected",
            "# Recommended Apps",
            "Alpha",
            "Beta",
            "# Other Apps",
            "Alpha",
            "Beta",
            "Gamma"
        ]
    );
    assert_eq!(
        labels(3),
        ["Alpha selected", "Alpha", "Beta", "Beta", "Gamma"]
    );
    for row in &rows[4..8] {
        assert_eq!(row["answer"], false)
    }
    let select = |i: usize| &rows[i]["found"]["slots"]["actions"][1]["control"];
    assert_eq!(
        select(8),
        &json!({"kind":"button","variant":"suggested","state":["disabled"]})
    );
    assert_eq!(select(9), &json!({"kind":"button","variant":"suggested"}))
}
#[test]
fn partial_sections_and_unknown_gestures_remain_open() {
    let group =
        |name: &str| json!({"type":"group","arguments":{"name":name,"children":[{"type":"row"}]}});
    let groups = json!([group("a"), group("b"), group("c")]);
    let rows = run(vec![
        action(
            "shownSection",
            groups.clone(),
            json!({"shownSection":"name"}),
            json!({"name":"b"}),
        ),
        action(
            "keyColumns",
            groups,
            json!({"keyColumns":"max","else":2}),
            json!({}),
        ),
        action(
            "gesture",
            json!("GTK_SHORTCUT_GESTURE_PINCH"),
            json!({"gesture":{}}),
            json!({}),
        ),
        action(
            "keys",
            json!("<Control><Shift>a"),
            json!({"keys":"labels"}),
            json!({}),
        ),
    ]);
    for row in &rows[..3] {
        assert_eq!(row["answer"], false)
    }
    assert_eq!(rows[0]["found"]["children"], json!([group("b")]));
    assert_eq!(
        rows[1]["found"]["children"]
            .as_array()
            .expect("columns")
            .len(),
        2
    );
    assert_eq!(rows[2]["found"]["variant"], "pinch");
    assert_eq!(rows[3]["found"]["numbers"], json!({"word":0,"word-2":1}));
}
