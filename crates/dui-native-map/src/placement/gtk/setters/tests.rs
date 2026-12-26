use super::*;
use serde_json::{Value, json};

fn read(input: Value) -> Value {
    let fact = serde_json::from_value(input).expect("valid GTK facts");
    plan(&fact).expect("GTK plan").to_json()
}

#[test]
fn a_method_needs_its_own_registration_and_receiver() {
    let result = read(json!([
        {"path":"Label.set_wrap","value":1,"owner":"Gtk.Label"},
        {"path":"Label.set_wrap","value":true,"owner":"GtkEntry"},
        {"path":"Widget.set_margin_start","value":4,"owner":"GtkLabel"},
        {"path":"Widget.set_margin_end","value":4,"owner":"GtkBoxLayout"},
        {"path":"Editable.set_alignment","value":0.5,"owner":"Entry"},
        {"path":"Orientable.set_orientation","value":1,"owner":"Gtk.Grid"},
        {"path":"Label.set_margin_start","value":4},
        {"path":"Label.set_justify","value":"Gtk.Align.CENTER"},
        {"path":"Widget.set_margin_top","value":0},
        null
    ]));
    assert_eq!(result[0][0], json!({"path":"Label.wrap","value":true}));
    assert!(result[1][0]["problem"].is_string());
    assert_eq!(
        result[2][0],
        json!({"path":"Widget.margin-start","value":4,"unit":"dp"})
    );
    assert!(result[3][0]["problem"].is_string());
    assert_eq!(result[4][0]["path"], "Editable.xalign");
    assert_eq!(result[5][0]["value"], "vertical");
    assert_eq!(result[6], json!([null]));
    assert!(result[7][0]["problem"].is_string());
    assert_eq!(result[8][0]["unit"], "dp");
    assert_eq!(result[9], json!([null]));
}

#[test]
fn equal_method_names_keep_distinct_enum_types_and_units() {
    let result = read(json!([
        {"path":"Label.set_wrap_mode","value":0},
        {"path":"Inscription.set_wrap_mode","value":"PANGO_WRAP_WORD_CHAR"},
        {"path":"TextView.set_wrap_mode","value":0},
        {"path":"Box.set_baseline_child","value":-1},
        {"path":"Box.set_spacing","value":7},
        {"path":"Widget.set_opacity","value":0.25},
        {"path":"Text.set_invisible_char","value":8226}
    ]));
    for (i, expected) in ["word", "word-char", "none"].into_iter().enumerate() {
        assert_eq!(result[i][0]["value"], expected);
    }
    assert_eq!(
        result[3][0],
        json!({"path":"Box.baseline-child","value":-1})
    );
    assert_eq!(
        result[4][0],
        json!({"path":"Box.spacing","value":7,"unit":"dp"})
    );
    assert_eq!(result[5][0], json!({"path":"Widget.opacity","value":0.25}));
    assert_eq!(result[6][0]["value"], "•");
}

#[test]
fn omissions_and_bad_values_never_turn_into_defaults() {
    for item in [
        json!({"path":"Label.set_wrap"}),
        json!({"path":"Label.set_wrap","value":2}),
        json!({"path":"Widget.set_halign","value":"PANGO_ALIGN_CENTER"}),
        json!({"path":"Widget.set_margin_start","value":4,"unit":"em"}),
        json!({"path":"Grid.set_column_spacing","value":0.5}),
        json!({"path":"GridLayoutChild.set_column_span","value":0}),
        json!({"path":"Paned.set_position","value":-2.5}),
        json!({"path":"Widget.set_opacity","value":1.2}),
        json!({"path":"Label.set_attributes"}),
        json!({"path":"Label.set_attributes","value":[],"unit":"dp"}),
        json!({"path":"FontChooser.set_font","value":{"family":"Sans"}}),
        json!({"path":"FontDialogButton.set_font_desc","value":"Sans"}),
        json!({"path":"FontChooser.set_font_desc","value":{"left-margin":{"value":5}}}),
        json!({"path":"CellRenderer.set_alignment","value":{"xalign":0.3,"yalign":1}}),
        json!({"path":"Entry.set_invisible_char","value":55296}),
        json!({"path":"CellRenderer.set_alignment","value":{"xalign":0.5}}),
        json!({"path":"Widget.set_size_request","value":{"width":-2,"height":4}}),
        json!({"path":"CellRenderer.set_padding","value":{"xpad":1,"ypad":2,"zpad":3}}),
        json!({"path":"Widget.set_size_request","value":{"width":{"value":3,"problem":"missing"},"height":2}}),
    ] {
        let change = read(json!([item]));
        assert!(change[0][0]["problem"].is_string(), "{item}");
        assert!(change[0][0].get("value").is_none());
    }
}

#[test]
fn setters_and_properties_share_one_slot_per_state_part_and_priority() {
    let result = read(json!([
        {"path":"Widget.visible","value":false,"state":"hover"},
        {"path":"Widget.set_visible","value":true,"state":"hover"},
        {"path":"Widget.set_visible","value":false,"state":"disabled"},
        {"path":"Widget.set_visible","value":false,"state":"hover","on":"arrow"},
        {"path":"Widget.set_visible","value":false,"state":"hover","styled":true},
        {"path":"Box.set_spacing","value":4},
        {"path":"Box.spacing","value":9},
        {"path":"Label.wrap","value":true},
        {"path":"Label.wrap","value":false}
    ]));
    assert_eq!(result[0], json!([]));
    assert_eq!(result[1][0]["value"], true);
    for i in 2..5 {
        assert_eq!(result[i][0]["value"], false);
    }
    assert_eq!(result[5], json!([]));
    for i in 6..9 {
        assert_eq!(result[i], json!([null]));
    }
}

#[test]
fn pair_members_have_independent_winners_and_resets_are_unitless() {
    let result = read(json!([
        {"path":"Widget.set_size_request","value":{"width":20,"height":-1}},
        {"path":"Widget.width-request","value":10,"unit":"dp"},
        {"path":"CellRenderer.set_padding","owner":"GtkCellRendererText",
            "value":{"xpad":{"value":4,"unit":"dp"},"ypad":0}},
        {"path":"CellRenderer.set_alignment","value":{"xalign":0.5,"yalign":1}}
    ]));
    assert_eq!(
        result[0],
        json!([{"path":"Widget.height-request","value":-1}])
    );
    assert_eq!(result[1], json!([null]));
    assert_eq!(
        result[2][0],
        json!({"path":"CellRenderer.xpad","value":4,"unit":"dp"})
    );
    assert_eq!(
        result[2][1],
        json!({"path":"CellRenderer.ypad","value":0,"unit":"dp"})
    );
    assert_eq!(
        result[3][0],
        json!({"path":"CellRenderer.xalign","value":0.5})
    );
    assert_eq!(
        result[3][1],
        json!({"path":"CellRenderer.yalign","value":1})
    );
}

#[test]
fn nullable_arguments_and_unset_positions_replace_the_previous_setting() {
    let result = read(json!([
        {"path":"Paned.position","value":45,"unit":"dp"},
        {"path":"Paned.set_position","value":-2},
        {"path":"Label.attributes","value":[{"type":"family","value":"Serif"}]},
        {"path":"Label.set_attributes","value":null},
        {"path":"Label.set_tabs","value":null},
        {"path":"FontChooser.set_font","value":"Serif Bold"},
        {"path":"FontChooser.set_font_desc","value":{"weight":300}},
        {"path":"FontChooser.set_font","owner":"GtkEntry","value":"Sans"}
    ]));
    for i in [0, 1, 2, 5] {
        assert_eq!(result[i], json!([]));
    }
    assert_eq!(result[3], json!([{"path":"Label.attributes","value":[]}]));
    assert_eq!(result[4], json!([{"path":"Label.tabs","value":null}]));
    assert_eq!(result[6], json!([{"path":"FontChooser.font-desc"}]));
    assert!(result[7][0]["problem"].is_string());
}

#[test]
fn every_registered_gtk_method_checks_missing_arguments_and_receiver_evidence() {
    let file: Value = serde_json::from_str(include_str!(
        "../../../../../../rules/input/native-inputs/desktop.v1.json"
    ))
    .expect("desktop input table");
    let gtk = file["platforms"]
        .as_array()
        .expect("platforms")
        .iter()
        .find(|group| group["platform"] == "GTK")
        .expect("GTK");
    for kind in ["aliases", "bundles"] {
        let methods = gtk[kind]
            .as_array()
            .expect("input groups")
            .iter()
            .flat_map(|group| group["inputs"].as_array().expect("paths"))
            .filter_map(Value::as_str)
            .filter(|path| path.contains(".set_"));
        for path in methods {
            let result = read(json!([
                {"path":path},
                {"path":path,"owner":"NotGtk.Label","value":1}
            ]));
            assert!(result[0][0]["problem"].is_string(), "{path} omitted");
            assert!(
                result[1][0]["problem"]
                    .as_str()
                    .is_some_and(|msg| msg.contains("receiver")),
                "{path} receiver"
            );
            if kind == "aliases" {
                assert!(result[0][0]["path"].is_string(), "{path} has no property");
            }
        }
    }
}
