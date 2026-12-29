//! The options of GTK controls that decide what they draw: the columns and the gestures of a
//! window of shortcuts, a combo box with an entry, and the handle between two panes.
use super::*;

fn shown(kind: &str, given: V) -> V {
    tree(root("gtk", "app", widget(kind, given)), quiet())
}
fn group(title: &str) -> V {
    let keys: Vec<_> = ["a", "b", "c"]
        .iter()
        .map(|name| {
            widget(
                "GtkShortcutsShortcut",
                json!({"title":format!("Key {name}"),"accelerator":format!("<Control>{name}")}),
            )
        })
        .collect();
    widget("GtkShortcutsGroup", json!({"title":title,"children":keys}))
}
fn title_of(node: &V) -> &str {
    let ids = got(node, "control.slots.title");
    let title = children(node).iter().find(|one| holds(ids, one));
    said(title.expect("a title"))
}
fn columns_of(section: &V) -> Vec<Vec<&str>> {
    children(section)
        .iter()
        .map(|column| children(column).iter().map(title_of).collect())
        .collect()
}

// What GTK 4.24 drew in the reference host: a group counts one line for its title.
#[test]
fn the_groups_of_a_section_fill_columns_of_at_most_so_many_lines() {
    let groups = ["1", "2", "3", "4", "5", "6"].map(group);
    let [section, usual] = made([
        shown(
            "GtkShortcutsSection",
            json!({"max-height":12,"children":groups}),
        ),
        shown("GtkShortcutsSection", json!({"children":groups[..4]})),
    ]);
    assert_eq!(columns_of(&section), [["1", "2", "3"], ["4", "5", "6"]]);
    assert_eq!(reasons(&section), Vec::<&str>::new());
    assert_eq!(columns_of(&usual), [vec!["1", "2", "3"], vec!["4"]]);
}

#[test]
fn groups_that_need_more_than_a_page_stay_open() {
    let groups = ["1", "2", "3"].map(group);
    let [section, unread] = made([
        shown(
            "GtkShortcutsSection",
            json!({"max-height":6,"children":groups}),
        ),
        shown("GtkShortcutsSection", json!({"children":"groups()"})),
    ]);
    assert_eq!(columns_of(&section), [["1"], ["2"]]);
    assert_says(reasons(&section)[0], "children");
    assert_says(reasons(&unread)[0], "children");
}

#[test]
fn a_gesture_shows_its_text_and_an_unknown_one_stays_open() {
    let row = |given| shown("GtkShortcutsShortcut", with(json!({"title":"Zoom"}), given));
    let [pinch, turn, own, key, back] = made([
        row(json!({"shortcut-type":"GTK_SHORTCUT_GESTURE_PINCH"})),
        row(json!({"shortcut-type":"GTK_SHORTCUT_GESTURE_ROTATE_CLOCKWISE"})),
        row(json!({"shortcut-type":"GTK_SHORTCUT_GESTURE","subtitle":"Own"})),
        row(json!({"shortcut-type":"GTK_SHORTCUT_ACCELERATOR","accelerator":"a"})),
        row(json!({"shortcut-type":"GTK_SHORTCUT_GESTURE_ROTATE_COUNTERCLOCKWISE"})),
    ]);
    let subtitle = |node: &V| {
        let ids = got(node, "control.slots.subtitle");
        let found = children(node).iter().find(|one| holds(ids, one));
        said(found.expect("a subtitle")).to_owned()
    };
    assert_eq!(subtitle(&pinch), "Two finger pinch");
    assert_eq!(got(&turn, "control.variant"), "rotate-clockwise");
    assert_eq!(subtitle(&own), "Own");
    assert_eq!(at(&key, "control.numbers"), None);
    assert_says(reasons(&back)[0], "shortcut-type");
}

#[test]
fn the_keys_with_more_than_a_letter_are_named() {
    let label = |keys: &str| shown("GtkShortcutLabel", json!({"accelerator":keys}));
    let [several, single] = made([label("<Control><Shift>a"), label("a")]);
    assert_eq!(
        at(&several, "control.numbers"),
        Some(&json!({"word":0,"word-2":1}))
    );
    assert_eq!(at(&single, "control.numbers"), None);
}

#[test]
fn a_cell_runs_its_lines_together_only_when_the_app_asks_for_one_paragraph() {
    let cell = |single: bool| {
        shown(
            "GtkCellRendererText",
            json!({"text":"One\r\nTwo\nThree","single-paragraph-mode":single}),
        )
    };
    let [joined, kept] = made([cell(true), cell(false)]);
    assert_eq!(said(&children(&joined)[0]), "One\u{21b5}Two\u{21b5}Three");
    assert_eq!(said(&children(&kept)[0]), "One\r\nTwo\nThree");
}

#[test]
fn a_combo_box_is_an_entry_only_with_an_entry_and_in_a_cell_only_while_it_is_edited() {
    let [plain, with_entry, cell, edited, without] = made([
        shown("GtkComboBoxText", json!({})),
        shown("GtkComboBoxText", json!({"has-entry":true})),
        shown("GtkCellRendererCombo", json!({"text":"Tea"})),
        shown("GtkCellRendererCombo", json!({"text":"Tea","editing":true})),
        shown(
            "GtkCellRendererCombo",
            json!({"text":"Tea","editing":true,"has-entry":false}),
        ),
    ]);
    let numbers = |node: &V| at(node, "control.numbers").cloned();
    assert_eq!(numbers(&plain), Some(json!({"cell":1})));
    assert_eq!(numbers(&with_entry), Some(json!({"entry":1})));
    assert_eq!(numbers(&cell), None);
    assert_eq!(numbers(&edited), Some(json!({"editor":1,"entry":1})));
    assert_eq!(numbers(&without), Some(json!({"editor":1,"cell":1})));
    assert_eq!(at(&edited, "control.state"), Some(&json!(["focused"])));
}

#[test]
fn the_handle_between_two_panes_follows_the_orientation() {
    let label = |text: &str| widget("GtkLabel", json!({"label":text}));
    let panes = |given| {
        let own = json!({"start-child":label("A"),"end-child":label("B")});
        shown("GtkPaned", with(own, given))
    };
    let [beside, below] = made([
        panes(json!({})),
        panes(json!({"orientation":"vertical","wide-handle":true})),
    ]);
    let handle = |node: &V| {
        let control = got(node, "children.1.control");
        [
            at(control, "variant").cloned(),
            at(control, "numbers").cloned(),
        ]
    };
    assert_eq!(handle(&beside), [Some(json!("vertical")), None]);
    assert_eq!(handle(&below), [None, Some(json!({"wide":1}))]);
}
