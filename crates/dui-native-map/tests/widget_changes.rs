use dui_native_map::{
    FactValue as F,
    content::widgets::{panes, placement, style_word},
};
use serde_json::{Value, json};

fn fact(v: Value) -> F {
    serde_json::from_value(v).expect("widget fact")
}

#[test]
fn only_bare_style_classes_become_words() {
    for (modifier, class, word) in [
        ("listStyle", "SwiftUI.PlainListStyle", "plain"),
        ("listStyle", "SwiftUI.DefaultListStyle", "automatic"),
        (
            "menuButtonStyle",
            "SwiftUI.BorderlessButtonMenuButtonStyle",
            "borderlessButton",
        ),
    ] {
        assert_eq!(
            style_word(modifier, &fact(json!({"type":class}))).text(),
            Some(word)
        )
    }
    for v in [
        json!({"type":"SwiftUI.PageTabViewStyle","arguments":{"indexDisplayMode":"never"}}),
        json!({"type":"App.Card"}),
        json!("plain"),
        Value::Null,
    ] {
        let v = fact(v);
        assert_eq!(style_word("tabViewStyle", &v), v)
    }
    let list = fact(json!({"type":"SwiftUI.PlainListStyle"}));
    assert_eq!(style_word("tint", &list), list)
}

#[test]
fn sidebar_search_moves_to_its_list_and_leaves_the_title_for_the_bar() {
    let rule = fact(
        json!({"placement":"sidebar","into":"sidebar","inset":[9,10],"makes":{"controlSize":"large"}}),
    );
    let list = json!({"type":"SwiftUI.List","arguments":{}});
    let view = fact(json!({"type":"SwiftUI.NavigationSplitView","arguments":{"sidebar":list}}));
    let message = |placement: &str| {
        fact(
            json!({"on":"navigation-bar","name":"searchable","arguments":{"search":{"type":"AppKit.NSSearchField","arguments":{"stringValue":"","toolbarRole":"search","placement":placement}}}}),
        )
    };
    let mut direct = view.clone();
    let mut waiting = vec![message(".sidebar")];
    panes::search(&mut direct, &mut waiting, &rule);
    assert!(waiting.is_empty());
    let children = &direct.to_json()["arguments"]["sidebar"]["children"];
    assert_eq!(
        children[0]["children"][0]["arguments"],
        json!({"stringValue":"","controlSize":"large"})
    );
    assert_eq!(children[1]["children"][0], list);
    let mut titled = message("sidebar");
    let mut args = titled.at("arguments").clone();
    args.put("title", fact(json!("Inbox")));
    titled.put("arguments", args);
    let mut rest = vec![titled];
    panes::search(&mut view.clone(), &mut rest, &rule);
    assert_eq!(rest[0].at("arguments").to_json(), json!({"title":"Inbox"}));
    let mut automatic = vec![message("automatic")];
    let mut unchanged = view.clone();
    panes::search(&mut unchanged, &mut automatic, &rule);
    assert_eq!(unchanged, view);
    assert_eq!(automatic, vec![message("automatic")]);
}

#[test]
fn only_bars_that_use_insets_get_padding() {
    let rule = fact(json!({"inset":[9,10],"insetBy":"applies"}));
    let bars =
        [false, true].map(|applies| fact(json!({"type":"Bar","arguments":{"applies":applies}})));
    let view = placement::between(&F::Null, &bars, &[], &rule);
    let children = view.at("children").items();
    assert_eq!(children[0].at("declares").items().len(), 1);
    assert_eq!(children[1].at("declares").items().len(), 5);
}

#[test]
fn a_tabs_default_visibility_is_specific_to_its_placement() {
    let catalog = dui_native_map::content::compile(&[]).expect("base rules");
    let tab = fact(
        json!({"type":"SwiftUI.Tab","modifiers":[{"name":"defaultVisibility","arguments":{"_":".hidden","for":".sidebar"}}]}),
    );
    let given = catalog.tree("macos").settled(&tab);
    assert_eq!(
        given.at("arguments").to_json(),
        json!({"defaultVisibility":".hidden","defaultVisibilityPlacement":".sidebar"})
    );
    assert!(!given.has("unread"));
}
