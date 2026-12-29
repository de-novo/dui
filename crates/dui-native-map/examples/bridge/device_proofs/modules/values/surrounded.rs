//! Facts that other Android facts replace, with their sources and owners.
use super::*;

fn android(name: &str, value: V, extra: V) -> V {
    merged(
        json!({"platform":"Android","path":format!("R.attr.{name}"),"value":value}),
        extra,
    )
}
fn surround(name: &str, args: V) -> V {
    call_as(name, "surroundings.withSurroundings", args)
}

#[test]
fn a_replacement_uses_the_original_owner_and_source_and_drops_only_shadows() {
    let extra = json!({"from":reference("from"),"owner":"Card"});
    let rows = run(vec![
        hold("from", json!({"file":"card.xml"})),
        hold("other", android("alpha", json!(0.5), json!({}))),
        surround(
            "result",
            json!([[
                android("elevation", json!(8), json!({})),
                android("outlineProvider", json!("none"), extra),
                reference("other"),
                android("translationZ", json!(3), json!({})),
            ]]),
        ),
        same(reference("result.0.from"), reference("from")),
        same(reference("result.1"), reference("other")),
    ]);
    let result = list(value(&rows[2]));
    assert_eq!(result.len(), 2);
    assert_eq!(rows[3], json!(true));
    assert_eq!(result[0]["owner"], "Card");
    assert_eq!(result[0]["path"], "R.attr.elevation");
    assert_eq!(result[0]["value"], 0);
    assert_eq!(rows[4], json!(true));
}

#[test]
fn the_neutral_is_requested_only_for_a_dark_scrim_and_a_failure_keeps_the_paint() {
    let contrast = android(
        "enforceStatusBarContrast",
        json!(true),
        json!({"from":reference("from")}),
    );
    let neutral = json!([{"platform":"Android",
        "path":"android.R.color.system_neutral2_900","value":[28,30,35,255]}]);
    let rows = run(vec![
        hold("from", json!({"file":"theme.xml"})),
        hold("contrast", contrast),
        hold(
            "light",
            android("windowLightStatusBar", json!(true), json!({})),
        ),
        hold(
            "color",
            android("statusBarColor", json!([0, 0, 0, 0]), json!({})),
        ),
        surround("first", json!([refs(&["contrast", "color"])])),
        same(reference("first.0.from"), reference("from")),
        show(reference("color")),
        surround("second", json!([refs(&["contrast", "light", "color"])])),
        same(reference("second.0.from"), reference("from")),
        surround("third", json!([refs(&["contrast", "color"]), neutral])),
    ]);
    let first = list(value(&rows[4]));
    assert!(said(&first[0]["problem"]).ends_with("android.R.color.system_neutral2_900"));
    assert_eq!(rows[5], json!(true));
    assert_eq!(first[1], rows[6]);
    let second = list(value(&rows[7]));
    assert_eq!(second.len(), 1);
    assert_eq!(rows[8], json!(true));
    assert_eq!(second[0]["on"], "statusBar");
    assert_eq!(second[0]["value"], json!([255, 255, 255, 230]));
    assert_eq!(value(&rows[9])[0]["value"], json!([28, 30, 35, 128]));
}

#[test]
fn the_last_font_of_a_file_retains_its_slot_and_the_first_source() {
    let facts = json!([
        android(
            "font",
            json!("@font/old"),
            json!({"on":"a","from":reference("from")})
        ),
        android("font", json!("@font/other"), json!({"on":"b"})),
        android("ttcIndex", json!(3), json!({"on":"a"})),
        android("font", json!("@font/new"), json!({"on":"a"})),
    ]);
    let known = json!([{"platform":"Android","path":"font.familyName",
        "on":"@font/new#3","value":"Chosen"}]);
    let rows = run(vec![
        hold("from", json!({"file":"font.xml"})),
        hold("facts", facts),
        surround("failed", json!([reference("facts")])),
        same(reference("failed.0.from"), reference("from")),
        surround("chosen", json!([reference("facts"), known])),
        same(reference("chosen.0.from"), reference("from")),
    ]);
    assert!(said(&value(&rows[2])[0]["problem"]).ends_with("font.familyName@@font/new#3"));
    assert_eq!(rows[3], json!(true));
    let choice = &value(&rows[4])[0];
    assert_eq!(choice["value"], "Chosen");
    assert_eq!(rows[5], json!(true));
    assert!(absent(choice, "on"));
}
