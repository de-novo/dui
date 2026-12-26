use super::*;
use serde_json::{Value, json};

fn read(kind: Kind, input: Value) -> Value {
    let fact = serde_json::from_value(input).expect("valid input");
    Action::Gtk(kind).read(&fact).to_json()
}

#[test]
fn family_and_path_determine_the_enum_even_for_aliases() {
    let inputs = [
        ("BoxLayout.baseline-position", 0),
        ("Orientable.orientation", 0),
        ("Label.wrap-mode", 0),
        ("TextView.wrap-mode", 0),
        ("Inscription.wrap-mode", 2),
        ("TextTag.wrap-mode", 2),
        ("CellRendererText.alignment", 1),
        ("Label.justify", 1),
        ("Widget.valign", 4),
        ("ScrolledWindow.window-placement", 3),
        ("Settings.gtk-font-rendering", 0),
    ];
    let entries = inputs.map(|(path, value)| json!({"path":path,"value":value}));
    assert_eq!(
        read(Kind::Values, json!(entries)),
        json!([
            "top",
            "horizontal",
            "word",
            "none",
            "word-char",
            "word",
            "center",
            "right",
            "baseline-fill",
            "bottom-right",
            "automatic"
        ])
    );
}

#[test]
fn zero_is_not_missing_and_unknown_values_are_not_coerced() {
    let entries = [
        json!(0),
        json!(null),
        json!(-1),
        json!(1.5),
        json!(3),
        json!(false),
        json!("GTK_POS_TOP"),
        json!("GTK_BASELINE_POSITION_BOTTOM"),
        json!({"api":"Gtk.BaselinePosition.CENTER"}),
        json!({"value":0, "unit":"dp"}),
    ]
    .map(|value| json!({"path":"Box.baseline-position","value":value}));
    assert_eq!(
        read(Kind::Values, json!(entries)),
        json!([
            "top", null, null, null, null, null, null, "bottom", "center", null
        ])
    );
}

#[test]
fn verify_every_show_mask_and_reject_contradictory_or_unknown_flags() {
    let entries = [
        json!(0),
        json!(1),
        json!(2),
        json!(3),
        json!(4),
        json!(5),
        json!(6),
        json!(7),
        json!(8),
        json!(9),
        json!(-1),
        json!(0.5),
        json!("PANGO_SHOW_LINE_BREAKS | PANGO_SHOW_SPACES"),
        json!("none|spaces"),
        json!("spaces|spaces"),
        json!("spaces|controls"),
        json!([]),
    ]
    .map(|value| json!({"path":"TextTag.show-spaces","value":value}));
    assert_eq!(
        read(Kind::Values, json!(entries)),
        json!([
            "none",
            ["spaces"],
            ["line-breaks"],
            ["spaces", "line-breaks"],
            ["ignorables"],
            ["spaces", "ignorables"],
            ["line-breaks", "ignorables"],
            ["spaces", "line-breaks", "ignorables"],
            null,
            null,
            null,
            null,
            ["spaces", "line-breaks"],
            null,
            null,
            null,
            null
        ])
    );
}

#[test]
fn dialog_levels_are_exclusive_but_chooser_levels_are_flags() {
    let chooser = json!({"parts":{"faces":1,"size":2,"variations":4,"features":8}});
    let dialog = json!({"names":["family","face","font","features"],"levels":{"family":0,"face":1,"font":3,"features":15},"parts":{"faces":1,"size":2,"features":8}});
    // A serde_json map can sort keys or preserve insertion order. The
    // adapter test checks order with the actual registered parts.
    let hidden = |rule: &Value, value: Value| {
        let mut answer = read(Kind::FontParts, json!({"rule":rule,"value":value}));
        if let Some(parts) = answer.as_array_mut() {
            parts.sort_by(|a, b| a.as_str().cmp(&b.as_str()));
        }
        answer
    };
    assert_eq!(
        hidden(&chooser, json!(0)),
        json!(["faces", "features", "size", "variations"])
    );
    assert_eq!(hidden(&chooser, json!(5)), json!(["features", "size"]));
    assert_eq!(
        hidden(&chooser, json!(["GTK_FONT_CHOOSER_LEVEL_FEATURES", "size"])),
        json!(["faces", "variations"])
    );
    assert_eq!(hidden(&dialog, json!(2)), json!(["features"]));
    assert_eq!(hidden(&dialog, json!(3)), json!([]));
    for value in [
        json!(4),
        json!(-1),
        json!(1.2),
        json!("face|font"),
        json!(["face"]),
    ] {
        assert!(hidden(&dialog, value)["error"].is_string());
    }
    for value in [
        json!(16),
        json!(17),
        json!("style|unknown"),
        json!("features|"),
        json!([]),
    ] {
        assert!(hidden(&chooser, value)["error"].is_string());
    }
}

#[test]
fn match_one_node_and_rank_by_classes_then_type_then_provider_order() {
    let names = json!([
        "button.a.b",
        ".b",
        "button",
        "*.a",
        "label.b",
        ".a, button.b",
        ".a + button",
        ".a:hover",
        "button > .b",
        ".a.b",
        "*",
        ":not(.x,.a,.y)"
    ]);
    for classes in [json!(["a", "b"]), json!(["b", "a", "a"])] {
        let result = read(
            Kind::Selectors,
            json!({"selectors":names,"name":"button","classes":classes}),
        );
        let indices: Vec<_> = result
            .as_array()
            .expect("matched")
            .iter()
            .map(|r| r["index"].as_u64().expect("index"))
            .collect();
        assert_eq!(indices, [10, 2, 1, 3, 5, 9, 0]);
    }
    let bad = read(
        Kind::Selectors,
        json!({"selectors":names,"classes":["a",null]}),
    );
    assert!(bad["error"].is_string());
}
