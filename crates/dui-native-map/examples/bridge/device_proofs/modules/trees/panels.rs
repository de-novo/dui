//! Lists of panels, paste buttons, spelling suggestions and tabs that a person can hide.
use super::*;

fn panel_of(kind: &str, title: &str, more: V) -> V {
    let own = json!({"headerBuilder":{"result":title},"body":"Body"});
    widget(&format!("material.{kind}"), with(own, more))
}
fn panel(title: &str) -> V {
    panel_of("ExpansionPanel", title, json!({}))
}
fn opened(title: &str) -> V {
    panel_of("ExpansionPanel", title, json!({"isExpanded":true}))
}
fn panels(kind: &str, children: V, more: V) -> V {
    let list = widget(
        &format!("material.{kind}"),
        with(json!({"children":children}), more),
    );
    tree(root("flutter", "main.dart", list), quiet())
}
/// The panels of each card, an open one with a plus.
fn cards(list: &V) -> Vec<Vec<String>> {
    let title = |panel: &V| {
        got(panel, "control.slots");
        let id = maybe(panel, "control.slots.header.0").expect("a header");
        let header = children(panel).iter().find(|one| got(one, "id") == id);
        let sign = if has_state(panel, "expanded") {
            "+"
        } else {
            ""
        };
        format!("{}{sign}", said(header.expect("the header")))
    };
    children(list)
        .iter()
        .map(|card| children(card).iter().map(title).collect())
        .collect()
}

#[test]
fn closed_panels_beside_each_other_are_one_card_and_an_open_one_is_a_card_of_its_own() {
    let list = |children| panels("ExpansionPanelList", children, json!({}));
    let [closed, middle, both] = made([
        list(json!([panel("A"), panel("B"), panel("C")])),
        list(json!([
            panel("A"),
            panel("B"),
            opened("C"),
            panel("D"),
            panel("E")
        ])),
        list(json!([opened("A"), opened("B")])),
    ]);
    assert_eq!(cards(&closed), [["A", "B", "C"]]);
    assert_eq!(cards(&middle), [vec!["A", "B"], vec!["C+"], vec!["D", "E"]]);
    assert_eq!(cards(&both), [["A+"], ["B+"]]);
}

#[test]
fn a_list_with_one_open_panel_at_most_names_it_by_its_value() {
    let radio = |title, value: i32| panel_of("ExpansionPanelRadio", title, json!({"value":value}));
    let list = |more| {
        panels(
            "ExpansionPanelList.radio",
            json!([radio("A", 1), radio("B", 2)]),
            more,
        )
    };
    let [second, none] = made([list(json!({"initialOpenPanelValue":2})), list(json!({}))]);
    assert_eq!(cards(&second), [["A"], ["B+"]]);
    assert_eq!(cards(&none), [["A", "B"]]);
}

#[test]
fn the_header_of_a_panel_stays_open_while_the_result_of_its_code_is_not_known() {
    let unread = panel_of("ExpansionPanel", "A", json!({"headerBuilder":"App.header"}));
    let [list] = made([panels("ExpansionPanelList", json!([unread]), json!({}))]);
    assert_says(
        reasons(got(&list, "children.0.children.0"))[0],
        "headerBuilder",
    );
}

#[test]
fn the_elevation_of_the_list_is_that_of_each_card() {
    let location = json!({"file":"main.dart","line":1,"column":1,"start":0,"end":1});
    let fact = json!({"platform":"Flutter","path":"material.ExpansionPanelList.elevation","value":6,"unit":"dp","from":{"syntax":"inline","text":"list","location":location}});
    let list = json!({"platform":"flutter","type":"material.ExpansionPanelList","arguments":{"children":[panel("A"),opened("B")]},"facts":[fact],"location":location});
    let [list] = made([tree(list, export("offline-styles.convertElement"))]);
    let elevation = |node: &V| -> V {
        items(node, "style")
            .iter()
            .filter(|row| row["property"] == "elevation")
            .map(|row| got(row, "value.value").clone())
            .collect()
    };
    let mut found = vec![elevation(&list)];
    found.extend(children(&list).iter().map(elevation));
    assert_eq!(found, [json!([]), json!([6]), json!([6])]);
}

/// A widget with its modifiers, as the original always writes them.
fn modified(kind: &str, given: V, modifiers: &[(&str, V)]) -> V {
    let modifiers: Vec<_> = modifiers
        .iter()
        .map(|(name, given)| json!({"name":name,"arguments":given}))
        .collect();
    with(widget(kind, given), json!({"modifiers":modifiers}))
}
fn paste(settings: V) -> V {
    let configuration = modified("UIKit.UIPasteControl.Configuration", settings, &[]);
    let control = modified(
        "UIKit.UIPasteControl",
        json!({"configuration":configuration}),
        &[],
    );
    tree(root("ios", "app", control), quiet())
}
fn style_of(node: &V) -> V {
    let mut found = json!({});
    for row in got(node, "style").as_array().expect("style") {
        found[got(row, "property").as_str().expect("a property")] =
            at(row, "value.value").cloned().unwrap_or_else(undefined);
    }
    found
}

#[test]
fn a_paste_control_has_medium_corners_and_square_ones_when_they_are_dynamic_or_fixed() {
    let cases = [
        (json!({}), None),
        (json!({"cornerStyle":"medium"}), None),
        (json!({"cornerStyle":"dynamic"}), Some(json!({"square":1}))),
        (
            json!({"cornerStyle":"fixed","cornerRadius":10}),
            Some(json!({"radius":10,"square":1})),
        ),
        (
            json!({"cornerStyle":"capsule","displayMode":"labelOnly"}),
            Some(json!({"capsule":1,"label-only":1})),
        ),
    ];
    let made = made(cases.clone().map(|(given, _)| paste(given)));
    for (node, (given, numbers)) in made.iter().zip(cases) {
        assert_eq!(at(node, "control.numbers"), numbers.as_ref(), "{given}");
    }
}

#[test]
fn the_icon_of_a_paste_control_stands_at_the_side_that_the_application_says() {
    let made = made(
        ["leading", "trailing", "top", "bottom"].map(|side| paste(json!({"imagePlacement":side}))),
    );
    let sides = made
        .each_ref()
        .map(|node| at(node, "control.variant").map(|v| v.as_str().expect("a variant")));
    assert_eq!(sides, [None, Some("trailing"), Some("top"), Some("bottom")]);
}

#[test]
fn a_paste_control_takes_both_of_its_colors() {
    let [node] = made([paste(
        json!({"baseBackgroundColor":"#008080","baseForegroundColor":"#ffdd00"}),
    )]);
    assert_eq!(
        style_of(&node),
        json!({"background":"#008080","color":"#ffdd00"})
    );
}

#[test]
fn swiftui_says_the_display_the_shape_and_the_color_of_its_paste_button_by_modifiers() {
    let button = modified(
        "SwiftUI.PasteButton",
        json!({}),
        &[
            ("labelStyle", json!({"_":"iconOnly"})),
            ("buttonBorderShape", json!({"_":"capsule"})),
            ("tint", json!({"_":"#008080"})),
        ],
    );
    let [button] = made([tree(root("ios", "app", button), quiet())]);
    assert_eq!(
        at(&button, "control.numbers"),
        Some(&json!({"capsule":1,"icon-only":1}))
    );
    assert_eq!(style_of(&button)["accentColor"], "#008080");
    assert_eq!(items(&button, "unresolvedStyle").len(), 0);
}

#[test]
fn a_toolbar_shows_three_suggestions_at_most_and_says_when_there_are_none() {
    let toolbar = |kind: &str, suggestions: V| {
        let kind = format!("{kind}SpellCheckSuggestionsToolbar.editableText");
        let toolbar = widget(&kind, json!({"suggestions":suggestions}));
        let toolbar = with(toolbar, json!({"environment":undefined()}));
        tree(root("flutter", "main.dart", toolbar), quiet())
    };
    let [many, none, material, unasked] = made([
        toolbar(
            "cupertino.Cupertino",
            json!(["plan", "plane", "planet", "plant"]),
        ),
        toolbar("cupertino.Cupertino", json!([])),
        toolbar("material.", json!(["plan"])),
        toolbar("cupertino.Cupertino", json!("App.check")),
    ]);
    let texts = |node: &V| -> Vec<String> {
        let children = items(node, "children").iter();
        children.map(|one| said(one).to_owned()).collect()
    };
    assert_eq!(texts(&many), ["plan", "plane", "planet"]);
    assert_eq!(texts(&none), ["No Replacements Found"]);
    assert_eq!(texts(&material), ["plan", "DELETE"]);
    for node in [&many, &none, &material] {
        assert_eq!(reasons(node).len(), 0);
    }
    // The spell checker of the device was not asked.
    texts(&unasked);
    assert_eq!(reasons(&unasked).len(), 1);
}

fn tab(title: &str) -> V {
    let page = widget("SwiftUICore.Text", json!({"_":format!("page {title}")}));
    widget(
        "SwiftUI.Tab",
        json!({"_":title,"customizationID":title,"content":page}),
    )
}
fn tabs(customization: V, more: V) -> V {
    let section = widget(
        "SwiftUI.TabSection",
        json!({"_":"More","content":[tab("Notes"),tab("Trash")]}),
    );
    let given = json!({"content":[tab("Mail"),section],"tabViewStyle":"sidebarAdaptable","tabViewCustomization":customization});
    let view = widget("SwiftUI.TabView", with(given, more));
    tree(root("macos", "Tabs.swift", view), bare())
}
fn visibility(of: V) -> V {
    widget(
        "SwiftUI.TabViewCustomization",
        json!({"sidebarVisibility":of}),
    )
}
fn rows(view: &V) -> Vec<&str> {
    let mut words = words(view);
    words.retain(|word| !word.starts_with("page"));
    words
}

#[test]
fn a_hidden_tab_has_no_row_also_in_a_section() {
    let [all, some] = made([
        tabs(visibility(json!({})), json!({})),
        tabs(visibility(json!({"Notes":".hidden"})), json!({})),
    ]);
    assert_eq!(rows(&all), ["Mail", "More", "Notes", "Trash"]);
    assert_eq!(rows(&some), ["Mail", "More", "Trash"]);
}

#[test]
fn a_tab_that_the_application_leaves_out_has_a_row_once_a_person_shows_it() {
    let left_out = json!({"modifiers":[{"name":"defaultVisibility","arguments":{"_":".hidden","for":".sidebar"}}]});
    let more = json!({"content":[tab("Mail"),with(tab("Notes"), left_out)]});
    let [usual, shown] = made([
        tabs(undefined(), more.clone()),
        tabs(visibility(json!({"Notes":".visible"})), more),
    ]);
    assert_eq!(rows(&usual), ["Mail"]);
    assert_eq!(rows(&shown), ["Mail", "Notes"]);
}

#[test]
fn the_bar_of_tabs_keeps_every_tab() {
    let pages = json!({"content":[tab("Mail"),tab("Notes")],"tabViewStyle":undefined()});
    let [bar] = made([tabs(visibility(json!({"Notes":".hidden"})), pages)]);
    assert_eq!(rows(&bar), ["Mail", "Notes"]);
}

#[test]
fn a_change_that_is_not_known_is_reported_and_every_tab_stays() {
    let change = widget(
        "SwiftUI.TabViewCustomization",
        json!({"sectionOrder":["More"]}),
    );
    let [view] = made([tabs(change, json!({}))]);
    assert_eq!(rows(&view), ["Mail", "More", "Notes", "Trash"]);
    assert_says(reasons(&view)[0], "tabViewCustomization");
}
