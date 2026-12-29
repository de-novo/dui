//! What code of the application or the platform made: rows, texts and runs.
use super::*;

fn shown(platform: &str, kind: &str, arguments: V) -> V {
    tree(root(platform, "app", widget(kind, arguments)), quiet())
}
fn text_of(words: &str) -> V {
    widget("SwiftUICore.Text", json!({"_":words}))
}
fn tick(value: i32) -> V {
    widget("SwiftUI.SliderTick", json!({"_":value}))
}

#[test]
fn a_loop_stands_for_the_rows_its_closure_made_and_stays_open_without_them() {
    let each = |more| with(json!({"_":[1,2],"id":"\\.self"}), more);
    let rows = widget(
        "SwiftUICore.ForEach",
        each(json!({"content":[text_of("One"),text_of("Two")]})),
    );
    let [list, unread, data] = made([
        shown("ios", "SwiftUI.List", json!({"content":rows})),
        shown("ios", "SwiftUICore.ForEach", each(json!({}))),
        shown("ios", "SwiftUI.List", json!({"_":[1,2]})),
    ]);
    let kinds: Vec<_> = children(got(&list, "children.0"))
        .iter()
        .map(|row| got(row, "control.kind"))
        .collect();
    assert_eq!(kinds, ["list-row", "list-row"]);
    assert_eq!(open(&list), Vec::<&str>::new());
    assert_says(open(&unread)[0], "argument _ of");
    assert_says(open(&data)[0], "argument _ of");
}

#[test]
fn ticks_count_only_at_even_distances_from_end_to_end() {
    let slider = |values: &[i32]| {
        let ticks: Vec<_> = values.iter().map(|value| tick(*value)).collect();
        shown(
            "ios",
            "SwiftUI.Slider",
            json!({"value":2,"in":[0,10],"ticks":ticks}),
        )
    };
    let [even, uneven, late, single] = made([
        slider(&[0, 5, 10]),
        slider(&[0, 2, 10]),
        slider(&[5, 10]),
        slider(&[0]),
    ]);
    assert_eq!(at(&even, "control.numbers.tickMarks"), Some(&json!(3)));
    for node in [uneven, late, single] {
        assert_says(open(&node)[0], "ticks");
    }
}

#[test]
fn on_macos_a_slider_marks_its_steps_and_the_marks_it_is_given_decide() {
    let slider = |given| {
        shown(
            "macos",
            "SwiftUI.Slider",
            with(json!({"value":5,"in":[0,10]}), given),
        )
    };
    let [steps, given, plain, uneven] = made([
        slider(json!({"step":5})),
        slider(json!({"step":5,"ticks":[tick(0),tick(10)]})),
        slider(json!({})),
        slider(json!({"step":3})),
    ]);
    assert_eq!(at(&steps, "control.variant"), Some(&json!("ticks")));
    assert_eq!(at(&steps, "control.numbers.tickMarks"), Some(&json!(3)));
    assert_eq!(at(&given, "control.numbers.tickMarks"), Some(&json!(2)));
    assert_eq!(at(&plain, "control.variant"), None);
    assert_says(open(&uneven)[0], "step");
}

#[test]
fn a_format_shows_the_text_it_wrote_and_without_it_the_value_stays_open() {
    let price = |given| {
        shown(
            "ios",
            "SwiftUICore.Text",
            json!({"_":12.5,"format":widget("Currency", given)}),
        )
    };
    let [written, unwritten] = made([price(json!({"output":"$12.50"})), price(json!({}))]);
    assert_eq!(words(&written), ["$12.50"]);
    assert_eq!(words(&unwritten), Vec::<&str>::new());
    assert_says(open(&unwritten)[0], "format");
}

#[test]
fn the_pieces_of_a_text_join_and_a_number_that_nobody_wrote_as_text_stays_open() {
    let say = |values| {
        shown(
            "ios",
            "SwiftUICore.LocalizedStringKey.StringInterpolation",
            json!({"pieces":values}),
        )
    };
    let icon = widget("SwiftUICore.Image", json!({"systemName":"star"}));
    let seven = widget("Format", json!({"output":"7"}));
    let [said, number] = made([
        say(json!(["Order ", seven, icon, "!"])),
        say(json!(["Order ", 7])),
    ]);
    assert_eq!(words(&said), ["Order 7", "!"]);
    assert_eq!(children(&said).len(), 3);
    assert_says(open(&number)[0], "pieces");
}

#[test]
fn a_prompt_takes_the_place_of_the_title_of_a_field() {
    let field = |more| {
        shown(
            "ios",
            "SwiftUI.TextField",
            with(json!({"_":"Price","text":""}), more),
        )
    };
    let [plain, prompt] = made([field(json!({})), field(json!({"prompt":text_of("0")}))]);
    assert!(words(&plain).contains(&"Price"));
    assert!(!words(&prompt).contains(&"Price"));
}

#[test]
fn the_runs_of_a_text_stand_in_one_line_and_an_unread_document_stays_open() {
    let string = |given| {
        shown(
            "ios",
            "UIKit.UILabel",
            json!({"attributedText":widget("Foundation.NSAttributedString", given)}),
        )
    };
    let today = widget("Foundation.NSAttributedString", json!({"string":"today"}));
    let [runs, document] = made([
        string(json!({"runs":["Rain ",today]})),
        string(json!({"url":"about.rtf"})),
    ]);
    let style: Vec<_> = got(&runs, "children.0.children.1.style")
        .as_array()
        .expect("style")
        .iter()
        .map(|row| (got(row, "property"), at(row, "value.value")))
        .collect();
    assert_eq!(style, [(&json!("display"), Some(&json!("inline")))]);
    assert_says(open(&document)[0], "url");
}

#[test]
fn a_widget_that_is_no_control_shows_its_content_and_names_the_places_it_cannot_fill() {
    let [title] = made([shown(
        "compose",
        "DatePickerDefaults.DatePickerTitle",
        json!({"displayMode":"DisplayMode.Input"}),
    )]);
    assert_eq!(words(&title), ["Select date"]);
}

#[test]
fn a_field_has_the_keyboard_when_the_focused_value_is_its_own() {
    let field = |value: &str| {
        let focused = json!({"name":"focused","arguments":{"_":value,"equals":"email"}});
        let field = with(
            widget("SwiftUI.TextField", json!({"text":""})),
            json!({"modifiers":[focused]}),
        );
        tree(root("ios", "app", field), quiet())
    };
    let [email, name] = made([field("email"), field("name")]);
    got(&name, "control");
    assert!(has_state(&email, "focused"));
    assert!(!has_state(&name, "focused"));
}

#[test]
fn a_view_over_the_keyboard_shows_only_while_the_field_has_the_keyboard() {
    let field = |first: bool| {
        let done = widget("UIKit.UILabel", json!({"text":"Done"}));
        shown(
            "ios",
            "UIKit.UITextField",
            json!({"inputAccessoryView":done,"isFirstResponder":first}),
        )
    };
    let [with_keyboard, without] = made([field(true), field(false)]);
    assert!(words(&with_keyboard).contains(&"Done"));
    assert!(!words(&without).contains(&"Done"));
}

#[test]
fn a_menu_shows_the_entries_that_its_provider_gave_later_and_names_the_ones_it_did_not_give() {
    let menu = |given| {
        shown(
            "ios",
            "UIKit.UIMenu",
            json!({"title":"","children":[widget("UIKit.UIDeferredMenuElement", given)]}),
        )
    };
    let recent = widget("UIKit.UIAction", json!({"title":"Recent"}));
    let [later, never] = made([menu(json!({"uncachedProvider":[recent]})), menu(json!({}))]);
    assert_eq!(words(&later), ["Recent"]);
    assert_ne!(items(&never, "children").len(), 0);
}

#[test]
fn a_chosen_row_of_a_table_is_marked_by_its_number() {
    let row = |name: &str| {
        let cell = widget("AppKit.NSTextField", json!({"stringValue":name}));
        widget("AppKit.NSTableRowView", json!({"subviews":[cell]}))
    };
    let column = widget("AppKit.NSTableColumn", json!({"title":"Name","width":100}));
    let [table] = made([shown(
        "macos",
        "AppKit.NSTableView",
        json!({"tableColumns":[column],"rowViews":[row("One"),row("Two")],"selectedRow":1}),
    )]);
    let states: Vec<_> = nodes(&table)
        .into_iter()
        .filter(|node| is_kind(node, "table-row"))
        .map(|node| items(node, "control.state"))
        .collect();
    assert_eq!(states, [&[] as &[V], &[json!("selected")]]);
}

#[test]
fn a_layout_is_only_the_reason_of_the_places_and_stays_open_without_the_placed_views() {
    let grid = |more| {
        let layout = widget("UIKit.UICollectionViewFlowLayout", json!({}));
        shown(
            "ios",
            "UIKit.UICollectionView",
            with(json!({"collectionViewLayout":layout}), more),
        )
    };
    let label = widget("UIKit.UILabel", json!({"text":"One"}));
    let [bare, placed] = made([grid(json!({})), grid(json!({"subviews":[label]}))]);
    assert_says(open(&bare)[0], "collectionViewLayout");
    assert!(
        !open(&placed)
            .iter()
            .any(|reason| reason.contains("collectionViewLayout"))
    );
}
