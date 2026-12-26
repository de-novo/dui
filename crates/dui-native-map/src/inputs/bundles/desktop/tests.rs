use super::*;
use crate::inputs::INPUTS;
use serde_json::{Value, json};

fn expand(platform: &str, path: &str, value: Value) -> Vec<F> {
    let fact = serde_json::from_value(json!({
        "platform":platform, "path":path, "value":value,
        "from":{"text":path}, "on":"body", "state":"hover"
    }))
    .expect("fact");
    INPUTS.as_ref().expect("registered inputs").expand(&[fact])
}

#[test]
fn description_preserves_occurrence_and_does_not_invent_absent_fields() {
    let source = "FontChooser.font";
    let members = expand("GTK", source, json!("Noto Sans, Semi-Bold Italic 10.5"));
    assert_eq!(members.len(), 4);
    for fact in &members {
        assert_eq!(fact.string("on"), Some("body/preview"));
        assert_eq!(fact.string("state"), Some("hover"));
        assert_eq!(fact.at("from").string("text"), Some(source));
    }
    assert_eq!(members[0].string("value"), Some("Noto Sans"));
    assert_eq!(members[1].at("value").number(), Some(600.));
    assert_eq!(members[2].string("value"), Some("italic"));
    assert_eq!(members[3].string("path"), Some("TextTag.size-points"));
    assert_eq!(members[3].at("value").number(), Some(10.5));
    let only = expand("GTK", "Settings.gtk-font-name", json!("Bold,"));
    assert_eq!(only.len(), 1);
    assert_eq!(only[0].string("value"), Some("Bold"));
    assert_eq!(only[0].at("styled"), &F::Bool(true));
}

#[test]
fn masks_do_not_supply_defaults_or_ignore_missing_fields() {
    let path = "TextTag.font-desc";
    let members = expand(
        "GTK",
        path,
        json!({"set_fields":8,"family":"unused","weight":"Pango.Weight.ULTRAHEAVY"}),
    );
    assert_eq!(members.len(), 1);
    assert_eq!(members[0].string("path"), Some("TextTag.weight"));
    assert_eq!(members[0].at("value").number(), Some(1000.));
    for bad in [
        json!({"set_fields":9, "family":"Sans"}),
        json!({"set_fields":65, "family":"Sans"}),
        json!({"weight":"Other.BOLD"}),
        json!({"weight":99}),
        json!({"family":"Sans","unknown":true}),
    ] {
        let facts = expand("GTK", path, bad);
        assert_eq!(facts.len(), 1);
        assert!(facts[0].has("problem"));
        assert_eq!(facts[0].string("path"), Some(path));
        assert!(!facts[0].has("value"));
    }
}

#[test]
fn attributes_keep_absolute_units_and_reject_partial_or_conflicting_runs() {
    let path = "Label.attributes";
    let attrs = expand(
        "GTK",
        path,
        json!([
            {"type":"PANGO_ATTR_ABSOLUTE_SIZE","value":15360,"start_index":0,"end_index":4294967295u32},
            {"type":9,"value":{"red":0,"green":32768,"blue":65535}}
        ]),
    );
    assert_eq!(attrs[0].string("path"), Some("Gtk.font-size"));
    assert_eq!(attrs[0].string("unit"), Some("px"));
    assert_eq!(attrs[0].at("value").number(), Some(15.));
    assert_eq!(attrs[1].at("value").to_json(), json!([0, 128, 255, 255]));
    for bad in [
        json!([{"type":"weight","value":700,"end_index":3}]),
        json!([{"type":8,"value":{"weight":700}},{"type":4,"value":400}]),
        json!([{"type":"weight","value":700},{"type":"shape","value":{}}]),
    ] {
        let failed = expand("GTK", path, bad);
        assert_eq!(failed.len(), 1);
        assert!(failed[0].has("problem"));
    }
    assert!(expand("GTK", path, json!([])).is_empty());
}

#[test]
fn desktop_values_only_apply_to_the_matching_alias_and_type() {
    let input = "UIElement.CompositeModeProperty";
    let xaml = expand(
        "WinUI",
        input,
        json!("Microsoft.UI.Xaml.Media.ElementCompositeMode.MinBlend"),
    );
    assert_eq!(xaml[0].string("path"), Some(input));
    assert_eq!(xaml[0].string("value"), Some("MinBlend"));
    let wrong = expand("WinUI", input, json!("Other.MinBlend"));
    assert_eq!(wrong[0].string("value"), Some("Other.MinBlend"));
    let point = expand(
        "WinUI",
        "UIElement.RenderTransformOrigin",
        json!({"X":0.5,"Y":1}),
    );
    assert_eq!(point[0].at("value").at("x").at("value").number(), Some(0.5));
    let qt = expand("Qt", "Item.transformOrigin", json!("Item.TopLeft"));
    assert_eq!(qt[0].string("value"), Some("TopLeft"));
    let other = expand("Qt", "Item.rotation", json!("Item.TopLeft"));
    assert_eq!(other[0].string("value"), Some("Item.TopLeft"));
}

#[test]
fn suppressing_a_hyphen_does_not_disable_breaks_or_discard_other_attributes() {
    for value in [json!(false), json!(0)] {
        let facts = expand(
            "GTK",
            "Label.attributes",
            json!([
                {"type":28, "value":value}, {"type":"weight","value":700}
            ]),
        );
        assert_eq!(facts.len(), 2);
        assert_eq!(facts[0].string("path"), Some("TextTag.insert-hyphens"));
        assert!(facts[0].has("problem"));
        assert!(!facts[0].has("value"));
        assert_eq!(facts[0].at("from").string("text"), Some("Label.attributes"));
        assert_eq!(facts[1].at("value").number(), Some(700.));
        assert!(!facts[1].has("problem"));
    }
    let reset = expand(
        "GTK",
        "Label.attributes",
        json!([{"type":"PANGO_ATTR_INSERT_HYPHENS", "value":1}]),
    );
    assert_eq!(reset[0].at("value"), &F::Bool(true));
    assert!(!reset[0].has("problem"));
}
