//! Palettes in a menu of AppKit, and the windows that Android widgets open.
use super::*;

fn item(given: V) -> V {
    widget("AppKit.NSMenuItem", given)
}
fn palette(kind: &str, given: V) -> V {
    item(json!({"title":"Color","submenu":widget(kind, given)}))
}
/// The original gives no converter at all.
fn menu(items: V) -> V {
    let menu = widget("AppKit.NSMenu", json!({"items":items}));
    call(
        "content-host.controlTree",
        json!([root("macos", "a.swift", menu)]),
    )
}

#[test]
fn a_swatch_of_each_color_stands_in_the_place_of_the_item() {
    let [menu] = made([menu(json!([
        item(json!({"title":"Cut"})),
        palette(
            "AppKit.NSMenu.palette",
            json!({"colors":["#FF0000","#0000ff"]})
        )
    ]))]);
    assert_eq!(at(&menu, "control.numbers"), None);
    let palette = got(&menu, "children.1");
    assert_eq!(got(palette, "control.kind"), "menu-palette");
    let colors: V = children(palette)
        .iter()
        .map(|one| {
            json!([
                got(one, "control.kind"),
                got(one, "style.0.property"),
                got(one, "style.0.value.value")
            ])
        })
        .collect();
    assert_eq!(
        colors,
        json!([
            ["menu-swatch", "accentColor", "#ff0000"],
            ["menu-swatch", "accentColor", "#0000ff"]
        ])
    );
}

#[test]
fn a_menu_in_the_style_of_a_palette_is_a_row_of_its_items() {
    let image = widget("AppKit.NSImage", json!({"systemSymbolName":"star"}));
    let entries = [
        item(json!({"image":image,"state":"on"})),
        item(json!({"image":image})),
    ];
    let [menu] = made([menu(json!([palette(
        "AppKit.NSMenu",
        json!({"presentationStyle":"palette","items":entries})
    )]))]);
    assert_eq!(at(&menu, "control.numbers"), None);
    let palette = got(&menu, "children.0");
    assert_eq!(got(palette, "control.kind"), "menu-palette");
    let found: Vec<_> = children(palette)
        .iter()
        .map(|one| (got(one, "control.kind"), at(one, "control.state")))
        .collect();
    let swatch = json!("menu-swatch");
    assert_eq!(
        found,
        [(&swatch, Some(&json!(["checked"]))), (&swatch, None)]
    );
}

#[test]
fn a_menu_with_a_submenu_keeps_a_column_for_the_arrows() {
    let entries = [item(json!({"title":"Red"}))];
    let [menu] = made([menu(json!([palette(
        "AppKit.NSMenu",
        json!({"items":entries})
    )]))]);
    assert_eq!(
        at(&menu, "control.numbers"),
        Some(&json!({"submenu-column":1}))
    );
}

fn android(kind: &str, given: V) -> V {
    tree(root("android", "app", widget(kind, given)), quiet())
}
fn overlay(node: &V) -> Option<&V> {
    children(node).iter().find(|one| one["tag"] == "overlay")
}
/// The window that the widget shows.
fn window_of(node: &V) -> Option<&V> {
    overlay(node).map(|overlay| &children(overlay)[0])
}
fn text_of<'a>(node: &'a V, slot: &str) -> &'a str {
    let id = got(node, &format!("control.slots.{slot}.0"));
    let found = children(node).iter().find(|one| got(one, "id") == id);
    said(found.expect("the part in the slot"))
}
/// The value of each property, or the kind of a value that has none.
fn style_of(node: &V) -> V {
    let mut found = json!({});
    for row in items(node, "style") {
        let value = at(row, "value.value").filter(|value| !value.is_null());
        found[got(row, "property").as_str().expect("a property")] =
            value.unwrap_or_else(|| got(row, "value.kind")).clone();
    }
    found
}

#[test]
fn a_closed_preference_row_says_nothing_of_its_dialog() {
    let [row] = made([android(
        "android.preference.EditTextPreference",
        json!({"title":"Name","dialogTitle":"Your name","dialogMessage":"Text"}),
    )]);
    assert_eq!(open(&row), Vec::<&str>::new());
    assert_eq!(window_of(&row), None);
}

#[test]
fn a_dialog_has_the_title_of_its_row_and_the_words_of_the_platform_where_none_are_given() {
    let [row] = made([android(
        "android.preference.EditTextPreference",
        json!({"title":"Name","isDialogShowing":true}),
    )]);
    let dialog = window_of(&row).expect("a dialog");
    assert_eq!(got(dialog, "control.kind"), "alert-dialog");
    assert_eq!(got(dialog, "control.variant"), "field");
    assert_eq!(text_of(dialog, "title"), "Name");
    let actions = got(dialog, "control.slots.actions");
    assert_eq!(actions.as_array().expect("actions").len(), 2);
    assert!(
        children(dialog)
            .iter()
            .any(|one| is_kind(one, "text-field"))
    );
}

#[test]
fn a_spinner_shows_its_list_over_itself_or_in_a_dialog_with_its_prompt() {
    let given = json!({"entries":["Mon","Tue"],"selection":1,"prompt":"Day","isPopupShowing":true});
    let [spinner, asked] = made([
        android("android.widget.Spinner", given.clone()),
        android(
            "android.widget.Spinner",
            with(given, json!({"spinnerMode":"dialog"})),
        ),
    ]);
    assert_eq!(open(&spinner), Vec::<&str>::new());
    assert_eq!(style_of(&spinner)["position"], "relative");
    let list = window_of(&spinner).expect("a list");
    assert_eq!(got(list, "control.kind"), "menu");
    assert_eq!(got(list, "control.variant"), "spinner");
    assert_eq!(
        style_of(overlay(&spinner).expect("an overlay")),
        json!({"position":"absolute","top":0,"left":0,"minWidth":"lengthExpression"})
    );
    let dialog = window_of(&asked).expect("a dialog");
    assert_eq!(got(dialog, "control.kind"), "alert-dialog");
    assert_eq!(text_of(dialog, "title"), "Day");
}

#[test]
fn a_list_of_choices_marks_the_value_of_the_row() {
    let [row] = made([android(
        "android.preference.ListPreference",
        json!({"title":"Size","entries":["Small","Large"],"entryValues":["s","l"],"defaultValue":"l","isDialogShowing":true}),
    )]);
    let states: V = children(window_of(&row).expect("a dialog"))
        .iter()
        .filter(|one| is_kind(one, "list-row"))
        .map(|one| json!(items(one, "control.state")))
        .collect();
    assert_eq!(states, json!([[], ["checked"]]));
}
