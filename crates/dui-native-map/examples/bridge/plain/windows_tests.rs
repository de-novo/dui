//! What the rules of windows, scroll views and pictures share with their caller, and what they
//! refuse. bridge/device_proofs/windows.rs has the results of real rules.
use super::*;
use serde_json::{Value as Json, json};

fn of(json: Json) -> Value {
    marked(&json)
}
fn found() -> Value {
    of(json!({"slots":{},"numbers":{},"children":[],"style":[]}))
}
fn acted(op: &str, read: Json, context: &Value) -> Result<(Json, Json), String> {
    let made = window(op, &found(), &of(read), context);
    made.map(|(found, answer)| (found.json(), answer.json()))
}

#[test]
fn a_position_reaches_the_first_view_with_its_name_and_no_other() {
    let rule = json!({"says":"scrollPosition","id":"scrolledID","anchor":"scrollAnchor",
        "named":"viewID","inside":["Scroll"],"reveal":{},"anchors":{"top":"start center"}});
    let text = |id: &str| json!({"type":"Text","arguments":{"viewID":id}});
    let nested = json!({"type":"Scroll","children":[text("b")]});
    let view = of(
        json!({"type":"Scroll","arguments":{"scrolledID":"b","scrollAnchor":".top"},
        "children":[text("a"), nested, text("b"), text("b")]}),
    );
    let made = content_operation("windows.scrolled", &[view.clone(), of(rule)]).expect("a view");
    let is_same = |place: &str| same(&part(&made, place), &part(&view, place));
    // Neither a scroll view inside nor what follows the match is searched.
    assert!(is_same("children.1") && is_same("children.3"));
    assert_eq!(
        part(&made, "children.0").json(),
        part(&view, "children.0").json()
    );
    assert!(!is_same("children.2"));
    let declared = part(&made, "children.2.declares").items();
    assert!(!declared.is_empty());
    assert!(part(&made, "arguments").fields().is_empty());
    assert!(matches!(part(&view, "children.2.declares"), Value::Missing));
}

#[test]
fn a_scroll_view_without_its_sizes_is_an_error_with_the_reason() {
    let rule = json!({"scrollers":{"down":"down","frame":"frame","document":"document"}});
    let context = of(json!({"rule":rule,"given":{"down":true}}));
    let failed = acted("scrollers", json!("legacy"), &context).expect_err("no sizes");
    assert!(failed.starts_with("Error: "), "{failed}");
}

#[test]
fn the_selected_tab_is_the_one_with_equal_content() {
    let window =
        |title: &str, side: Json| json!({"type":"W","arguments":{"title":title,"side":side}});
    let tabs = |selected: Json| {
        let windows = json!([window("A", json!(0)), window("B", json!({"x":1,"y":[2]}))]);
        let group = json!({"arguments":{"windows":windows,"selectedWindow":selected}});
        let context = of(json!({"rule":{"windowTabs":"below"}}));
        let (found, _) = acted("windowTabs", group, &context).expect("tabs");
        let content = found["slots"]["below"][0]["content"].clone();
        [0, 1].map(|place| !content[place]["control"]["state"].is_null())
    };
    assert_eq!(tabs(window("B", json!({"y":[2],"x":1}))), [false, true]);
    assert_eq!(tabs(window("B", json!({"x":1,"y":[2,3]}))), [false, false]);
    assert_eq!(tabs(window("A", json!(0))), [true, false]);
    assert_eq!(
        tabs(window("A", json!({"$undefined":true}))),
        [false, false]
    );
}

#[test]
fn a_preview_is_drawn_only_when_its_picture_is_read_completely() {
    let preview = |reads: Json| {
        let read = Value::Operation(Operation::recorded(Ok(of(reads))));
        let context = record([("read", &read)]);
        acted("sharePreview", json!({"type":"Preview"}), &context)
    };
    let image = json!({"image":["photo"]});
    let (found, answer) =
        preview(json!({"slots":image,"rest":{},"unresolved":[]})).expect("a preview");
    let sheet = &found["children"][0]["children"][0];
    assert_eq!(sheet["control"], json!({"kind":"share-sheet"}));
    assert_eq!((&sheet["slots"], answer), (&image, json!(null)));
    for reads in [
        json!({"slots":{},"rest":{},"unresolved":[]}),
        json!({"slots":image,"rest":{"title":"x"},"unresolved":[]}),
        json!({"slots":image,"rest":{},"unresolved":["x"]}),
    ] {
        let (found, answer) = preview(reads).expect("an answer");
        assert_eq!((&found["children"], answer), (&json!([]), json!(false)))
    }
    // An answer that does not say what it left out is a mistake, not a picture.
    for name in ["rest", "unresolved"] {
        let mut reads = json!({"slots":image,"rest":{},"unresolved":[]});
        reads.as_object_mut().expect("a record").remove(name);
        assert!(preview(reads).is_err(), "{name}")
    }
}

#[test]
fn declarations_that_are_no_list_are_an_error() {
    let context = of(json!({"rule":{"card":{}}}));
    let failed = acted("card", json!({"type":"Image","declares":5}), &context);
    let expected = "TypeError: only a list has items to add";
    assert_eq!(failed.expect_err("a number").as_str(), expected);
}
