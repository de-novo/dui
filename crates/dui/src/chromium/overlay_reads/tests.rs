use super::{dialog_name, forced_dialog, is_image_preview, triggers};
use serde_json::{Value, json};

fn button(label: &str) -> Value {
    json!({
        "declared":false,"disabled":false,"inForm":false,"inNavigation":false,"submits":false,
        "inHeader":false,"role":"","popup":"","ariaLabel":"","title":"","text":label,
        "display":"block","visibility":"visible","opacity":"1",
        "rect":{"x":1.5,"y":2.4,"width":100,"height":20},
    })
}

fn with(label: &str, changes: &[(&str, Value)]) -> Value {
    let mut control = button(label);
    for (key, value) in changes {
        control[*key] = value.clone();
    }
    control
}

fn labels(controls: &[Value]) -> Vec<String> {
    let found = triggers(&json!(controls)).expect("a list");
    found.into_iter().map(|trigger| trigger.label).collect()
}

#[test]
fn a_safe_visible_control_is_a_trigger() {
    let found = triggers(&json!([with(
        "  Create\n item ",
        &[("inHeader", json!(true))]
    )]))
    .expect("a list");
    assert_eq!(found[0].label, "Create item");
    assert_eq!(found[0].rect, [2, 2, 100, 20]);
    assert_eq!(found[0].scope(), "header");
    assert_eq!(triggers(&Value::Null), None);
}

#[test]
fn controls_that_open_no_overlay_are_left_alone() {
    for key in ["disabled", "inForm", "inNavigation", "submits"] {
        assert!(
            labels(&[with("Create", &[(key, json!(true))])]).is_empty(),
            "{key}"
        );
    }
    for (key, value) in [
        ("role", "Tab"),
        ("role", "menuitem"),
        ("popup", "menu"),
        ("popup", "ListBox"),
        ("display", "none"),
        ("visibility", "hidden"),
        ("opacity", "0"),
    ] {
        assert!(
            labels(&[with("Create", &[(key, json!(value))])]).is_empty(),
            "{key} {value}"
        );
    }
    for side in ["width", "height"] {
        let mut small = button("Create");
        small["rect"][side] = json!(15.9);
        assert!(labels(&[small]).is_empty(), "{side}");
    }
}

#[test]
fn labels_that_change_data_or_leave_the_screen_are_unsafe() {
    for label in [
        "Delete",
        "Log out",
        "Go back",
        "SAVE all",
        "항목 삭제",
        "关闭",
        "閉じる",
    ] {
        assert!(labels(&[button(label)]).is_empty(), "{label}");
        let declared = with(label, &[("declared", json!(true))]);
        assert!(labels(&[declared]).is_empty(), "declared {label}");
    }
    assert_eq!(labels(&[button("Backup"), button("Saved views")]).len(), 2);
}

#[test]
fn only_a_declared_trigger_may_have_no_name() {
    for label in ["", "  ", "12"] {
        assert!(labels(&[button(label)]).is_empty(), "{label:?}");
    }
    let declared = |label| {
        with(
            label,
            &[("declared", json!(true)), ("popup", json!("menu"))],
        )
    };
    assert_eq!(labels(&[declared(" "), declared("12")]), ["Dialog", "12"]);
}

#[test]
fn the_first_written_name_wins_even_when_it_is_blank() {
    let named = |aria: &str, title: &str| {
        labels(&[with(
            "Text",
            &[("ariaLabel", json!(aria)), ("title", json!(title))],
        )])
    };
    assert_eq!(named("Label", "Title"), ["Label"]);
    assert_eq!(named("", "Title"), ["Title"]);
    assert!(named(" ", "Title").is_empty());
}

#[test]
fn declared_triggers_come_first_and_twelve_are_enough() {
    let mut controls = vec![button("Create"); 12];
    controls.push(with("Filter", &[("declared", json!(true))]));
    let found = triggers(&json!(controls)).expect("a list");
    assert_eq!(found.len(), 12);
    assert_eq!((found[0].index, found[1].index), (12, 0));
    assert_eq!((found[0].place, found[1].place), (0, 1));
}

#[test]
fn a_dialog_is_named_by_its_label_then_its_references_then_its_heading() {
    let name = |aria: &str, by: Value, heading: &str| {
        dialog_name(
            &json!({"ariaLabel":aria,"labelledBy":by,"heading":heading}),
            "Open",
        )
    };
    let pair = |title: &str, slug: &str| (title.to_owned(), slug.to_owned());
    assert_eq!(
        name(" New  item ", json!(["x"]), "y"),
        pair("New  item", "new-item")
    );
    assert_eq!(
        name(" ", json!([" One", "", "Two "]), "y"),
        pair("One Two", "one-two")
    );
    assert_eq!(name("", json!([]), " A \n B "), pair("A B", "a-b"));
    assert_eq!(name("", Value::Null, ""), pair("Open", "open"));
    assert_eq!(name("새 항목", Value::Null, ""), pair("새 항목", ""));
    let (title, slug) = name(&"ab ".repeat(40), Value::Null, "");
    assert_eq!((title.len(), slug.len()), (80, 40));
}

#[test]
fn a_picture_with_viewer_buttons_is_only_a_preview() {
    let preview = |changes: &[(&str, Value)]| {
        let mut reading = json!({"hasImage":true,"hasInput":false,"rest":" \n","controls":[
            {"isButton":true,"name":" Close "},{"isButton":true,"name":"Previous image"},
            {"isButton":true,"name":"×"},{"isButton":false,"isDecoration":true},
        ]});
        for (key, value) in changes {
            reading[*key] = value.clone();
        }
        is_image_preview(&reading)
    };
    assert!(preview(&[]));
    assert!(!preview(&[("hasImage", json!(false))]));
    assert!(!preview(&[("hasInput", json!(true))]));
    assert!(!preview(&[("rest", json!("Caption"))]));
    for control in [
        json!({"isButton":true,"name":"Share"}),
        json!({"isButton":true,"name":"Close all"}),
        json!({"isButton":true,"name":""}),
        json!({"isButton":false,"isDecoration":false}),
    ] {
        assert!(!preview(&[("controls", json!([control]))]), "{control}");
    }
}

#[test]
fn a_forced_dialog_always_has_a_slug() {
    assert_eq!(forced_dialog(&mut Value::Null), Value::Null);
    let mut reading = json!({"name":{"ariaLabel":"설정"},"renderTree":[1]});
    assert_eq!(
        forced_dialog(&mut reading),
        json!({"title":"설정","slug":"dialog","renderTree":[1]})
    );
}
