//! The look of a phone beside the one with the values of Mac Catalyst. Both come from
//! crates/dui-native-map/examples/look/uikit.
use super::*;

fn limit_of_mac(name: &str, widget: V) -> V {
    script(
        "../../target/look-tools/look-facts.cjs#limitOfMac",
        json!([name, widget]),
    )
}

#[test]
fn a_catalyst_picture_is_limited_where_a_control_inside_it_has_another() {
    let row = |kind: &str| json!({"kind": "list", "slots": {"content": [{"kind": "list-row", "slots": {"content": [{"kind": kind}, "Go"]}}]}});
    says(
        &limit_of_mac("list.a", row("color-button")),
        &["color-button"],
    );
    assert!(!known(&limit_of_mac("list.b", row("slider"))));
    let button = json!({"kind": "color-button"});
    says(&limit_of_mac("color-button", button), &["color-button"]);
}

#[test]
fn the_look_with_the_values_of_mac_catalyst_has_every_kind_but_those() {
    let mac = steps_of(&[(
        "look",
        "../../target/look-tools/look-facts.cjs#uikitTableOfMac",
        json!([]),
    )]);
    let phone = steps_of(&[
        (
            "files",
            "../../target/look-tools/look-facts.cjs#uikitFiles",
            json!([]),
        ),
        (
            "look",
            "../../target/look-tools/look-facts.cjs#uikitTable",
            json!([{"$ref": "files"}]),
        ),
    ]);
    let shaped = script(
        "../../target/look-tools/look-facts.cjs#shapedByPhone",
        json!([]),
    );
    let [mac, phone] = [mac, phone].map(|look| keys(&look["controls"]));
    same!(
        keep(&phone, |kind| !holds(&mac, kind) && !holds(&shaped, kind)),
        []
    );
}
