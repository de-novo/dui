//! The rows of a SwiftUI list that is edited, and the button that edits it.
use super::*;

fn shown(widget: V) -> V {
    tree(root("ios", "a.swift", widget), bare())
}
fn on(name: &str, given: V) -> V {
    json!({"name":name,"arguments":given})
}
fn delete() -> V {
    on("onDelete", json!({"perform":"closure"}))
}
fn relocate() -> V {
    on("onMove", json!({"perform":"closure"}))
}
fn modified(kind: &str, given: V, modifiers: V) -> V {
    with(widget(kind, given), json!({"modifiers":modifiers}))
}
fn text_of(words: &str, modifiers: V) -> V {
    modified("SwiftUICore.Text", json!({"_":words}), modifiers)
}
fn ada() -> V {
    text_of("Ada", json!([]))
}
fn each(rows: V, modifiers: V) -> V {
    modified("SwiftUICore.ForEach", json!({"content":rows}), modifiers)
}
fn list(content: &V, given: V) -> V {
    shown(widget(
        "SwiftUI.List",
        with(json!({"content":content}), given),
    ))
}

/// For each row the numbers and the controls in each of its slots.
fn rows(list: &V) -> V {
    nodes(list)
        .into_iter()
        .filter(|node| is_kind(node, "list-row"))
        .map(|row| {
            let mut slots = json!({});
            let given = at(row, "control.slots").and_then(V::as_object);
            for (name, ids) in given.into_iter().flatten() {
                let controls: Vec<_> = nodes(row)
                    .into_iter()
                    .filter(|node| holds(ids, node))
                    .flat_map(nodes)
                    .filter(|node| maybe(node, "control").is_some())
                    .flat_map(|node| {
                        let kind = std::iter::once(got(node, "control.kind"));
                        kind.chain(items(node, "control.state"))
                    })
                    .map(|name| name.as_str().expect("a name"))
                    .collect();
                if !controls.is_empty() {
                    slots[name] = json!(controls.join(" "));
                }
            }
            json!([at(row, "control.numbers").unwrap_or(&json!({})), slots])
        })
        .collect()
}
fn deletes() -> V {
    json!({"editing":1,"delete":1})
}
fn handle() -> V {
    json!({"trailing":"row-handle"})
}

#[test]
fn a_loop_whose_rows_can_be_deleted_or_moved_shows_how_while_the_list_is_edited() {
    let both = json!([each(json!([ada()]), json!([delete(), relocate()]))]);
    let moved = json!([
        each(json!([ada()]), json!([relocate()])),
        text_of("Bob", json!([]))
    ]);
    let [plain, active, transient, inactive, mixed] = made([
        list(&both, json!({})),
        list(&both, json!({"editMode":"active"})),
        list(&both, json!({"editMode":"transient"})),
        list(&both, json!({"editMode":"inactive"})),
        list(&moved, json!({"editMode":"active"})),
    ]);
    assert_eq!(rows(&plain), json!([[{}, {}]]));
    for edited in [active, transient] {
        assert_eq!(rows(&edited), json!([[deletes(), handle()]]));
    }
    assert_eq!(rows(&inactive), json!([[{}, {}]]));
    assert_eq!(rows(&mixed), json!([[{}, handle()], [{}, {}]]));
}

#[test]
fn a_row_can_say_that_it_is_not_deleted_or_not_moved() {
    let off = |name| text_of("Ada", json!([on(name, json!({"_":true}))]));
    let content = json!([each(
        json!([off("deleteDisabled"), off("moveDisabled")]),
        json!([delete(), relocate()])
    )]);
    let [edited] = made([list(&content, json!({"editMode":"active"}))]);
    assert_eq!(rows(&edited), json!([[{}, handle()], [deletes(), {}]]));
}

#[test]
fn rows_are_marked_where_several_can_be_chosen_and_not_where_one_can() {
    let tagged = |words, tag: &str| text_of(words, json!([on("tag", json!({"_":tag}))]));
    let content = json!([tagged("Ada", "a"), tagged("Bob", "b")]);
    let [several, one] = made([
        list(&content, json!({"editMode":"active","selection":["b"]})),
        list(&content, json!({"editMode":"active","selection":"b"})),
    ]);
    assert_eq!(
        rows(&several),
        json!([
            [{"choosing":1}, {"leading-accessory":"row-check"}],
            [{"choosing":1}, {"leading-accessory":"row-check selected"}]
        ])
    );
    assert_eq!(rows(&one), json!([[{}, {}], [{}, {}]]));
}

#[test]
fn a_row_that_is_a_control_already_keeps_its_own_parts() {
    let link = widget("SwiftUI.NavigationLink", json!({"_":"Ada","badge":"3"}));
    let content = json!([each(json!([link]), json!([delete(), relocate()]))]);
    let [edited] = made([list(&content, json!({"editMode":"active","selection":[]}))]);
    let rows = rows(&edited);
    assert_eq!(got(&rows, "0.0.delete"), 1);
    assert_eq!(got(&rows, "0.1.leading-accessory"), "row-check");
    assert_eq!(got(&rows, "0.1.trailing"), "row-handle");
}

#[test]
fn an_edit_button_names_the_mode_in_a_page_and_shows_a_checkmark_in_a_bar() {
    let mode = |name: &str| {
        let given = json!({"_":"\\.editMode","value":name});
        json!({"modifiers":[on("environment", given)]})
    };
    let button = || widget("SwiftUI.EditButton", json!({}));
    let bar = |more| {
        let given = json!({"root":text_of("Page", json!([])),"tools":[button()]});
        shown(with(widget("SwiftUI.NavigationStack", given), more))
    };
    let [plain, inactive, active, idle, edited] = made([
        shown(button()),
        shown(with(button(), mode("inactive"))),
        shown(with(button(), mode("active"))),
        bar(json!({})),
        bar(mode("active")),
    ]);
    let labels = [&plain, &inactive, &active].map(|node| said(&children(node)[0]));
    assert_eq!(labels, ["Edit", "Edit", "Done"]);
    let item = |stack| {
        nodes(stack)
            .into_iter()
            .find(|node| node["tag"] == "UIKit.UIBarButtonItem")
            .expect("a button in the bar")
    };
    assert_eq!(said(&children(item(&idle))[0]), "Edit");
    let done = item(&edited);
    assert_eq!(got(done, "control.variant"), "prominent");
    assert_eq!(got(done, "children.0.symbol.name"), "checkmark");
}
