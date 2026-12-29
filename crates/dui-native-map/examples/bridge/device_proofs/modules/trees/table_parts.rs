//! The rows, sections and accessories of tables and lists on Apple platforms.
use super::*;

fn on(platform: &str, widget: V) -> V {
    tree(root(platform, "a.swift", widget), bare())
}
fn shown(widget: V) -> V {
    on("ios", widget)
}
fn cell(text: &str, more: V) -> V {
    widget("UIKit.UITableViewCell", with(json!({"text":text}), more))
}
fn text_of(words: &str) -> V {
    widget("SwiftUICore.Text", json!({"_":words}))
}
fn list(content: V) -> V {
    widget("SwiftUI.List", json!({"content":content}))
}
fn modified(widget: V, name: &str, given: V) -> V {
    with(
        widget,
        json!({"modifiers":[{"name":name,"arguments":given}]}),
    )
}
/// The numbers of each child.
fn numbers(node: &V) -> Vec<Option<&V>> {
    children(node)
        .iter()
        .map(|one| at(one, "control.numbers"))
        .collect()
}

#[test]
fn the_rows_of_a_table_that_is_edited_are_edited_each_in_its_own_way() {
    let rows = [
        cell("Ada", json!({})),
        cell("Bob", json!({"editingStyle":"none"})),
        cell("Cid", json!({"isEditing":false})),
    ];
    let [table] = made([shown(widget(
        "UIKit.UITableView",
        json!({"isEditing":true,"subviews":rows}),
    ))]);
    assert_eq!(
        numbers(&table),
        [
            Some(&json!({"line":1,"editing":1,"delete":1})),
            Some(&json!({"line":1,"editing":1})),
            Some(&json!({"line":1}))
        ]
    );
}

#[test]
fn a_table_controller_that_is_edited_edits_its_table() {
    let table = |more| {
        let header = widget("UIKit.UITableViewHeaderFooterView", json!({}));
        let views = json!({"subviews":[cell("Ada", json!({})),header]});
        widget("UIKit.UITableView", with(views, more))
    };
    let controller = |view, more| {
        let given = json!({"isEditing":true,"view":view});
        root(
            "ios",
            "a.swift",
            widget("UIKit.UITableViewController", with(given, more)),
        )
    };
    let edited = controller(table(json!({})), json!({}));
    let rows = run(vec![
        call_as(
            "edited",
            "content-host.controlTree",
            json!([edited, bare()]),
        ),
        tree(
            controller(table(json!({"isEditing":false})), json!({})),
            bare(),
        ),
        tree(
            controller(undefined(), json!({"subviews":[cell("Ada", json!({}))]})),
            bare(),
        ),
        text(reference("edited")),
    ]);
    let row_in = |reply| {
        nodes(value(reply))
            .into_iter()
            .find(|node| is_kind(node, "list-row"))
            .expect("a row")
    };
    assert_eq!(got(row_in(&rows[0]), "control.numbers.editing"), 1);
    assert_eq!(at(row_in(&rows[1]), "control.numbers.editing"), None);
    assert_eq!(got(row_in(&rows[2]), "control.numbers.delete"), 1);
    assert!(!rows[3].as_str().expect("a tree").contains("isEditing"));
}

#[test]
fn what_a_row_says_about_its_look_is_stronger_than_what_its_table_says() {
    let row = json!({"type":"Row","control":{"kind":"list-row","variant":"form"},"content":[]});
    let [table] = made([shown(widget(
        "UIKit.UITableView",
        json!({"style":"grouped","subviews":[row]}),
    ))]);
    assert_eq!(got(&table, "children.0.control.variant"), "form");
}

#[test]
fn an_accessory_shows_by_whether_its_row_is_edited() {
    let accessory = |name: &str, given| widget(&format!("UIKit.UICellAccessory.{name}"), given);
    let row = |editing: bool| {
        let accessories = [
            accessory("checkmark", json!({"displayed":"whenEditing"})),
            accessory("disclosureIndicator", json!({"displayed":"whenNotEditing"})),
            accessory("multiselect", json!({})),
        ];
        shown(widget(
            "UIKit.UICollectionViewListCell",
            json!({"isEditing":editing,"accessories":accessories}),
        ))
    };
    let hidden = |row: &V| {
        // A later child of the same name decides.
        let mut by_name = std::collections::BTreeMap::new();
        for one in children(row) {
            let tag = got(one, "tag").as_str().expect("a tag");
            let name = tag.rsplit('.').next().expect("a name").to_owned();
            let display = items(one, "style")
                .iter()
                .rfind(|style| style["property"] == "display");
            by_name.insert(
                name,
                display.is_some_and(|style| got(style, "value.value") == "none"),
            );
        }
        by_name.retain(|_, hidden| *hidden);
        by_name.into_keys().collect::<Vec<_>>()
    };
    let [idle, edited] = made([row(false), row(true)]);
    assert_eq!(hidden(&idle), ["checkmark", "multiselect"]);
    assert_eq!(hidden(&edited), ["disclosureIndicator"]);
}

#[test]
fn a_list_of_swiftui_has_the_letters_its_sections_give_for_the_index() {
    let section = |title: &str, letter: V| {
        let section = widget("SwiftUI.Section", json!({"_":title,"content":["Row"]}));
        modified(section, "sectionIndexLabel", json!({"_":letter}))
    };
    let [both, none] = made([
        shown(list(json!([
            section("Ada", json!("A")),
            section("Bo", V::Null)
        ]))),
        shown(list(json!([section("Bo", V::Null)]))),
    ]);
    let index = got(&both, "control.slots.index");
    let letter = children(&both).iter().find(|one| holds(index, one));
    assert_eq!(said(letter.expect("a letter")), "A");
    assert_eq!(index.as_array().expect("an index").len(), 1);
    assert_eq!(at(&none, "control.slots"), None);
}

#[test]
fn rows_of_a_list_on_ios_that_stand_in_no_section_are_a_section_without_a_title() {
    let section = widget("SwiftUI.Section", json!({"_":"Fruit","content":["Fig"]}));
    let content = json!(["Tea", "Milk", section, "Rice"]);
    let [ios, macos] = made([
        shown(modified(list(content), "listStyle", json!({"_":"sidebar"}))),
        on("macos", list(json!(["Tea"]))),
    ]);
    assert_eq!(got(&ios, "control.variant"), "inset-grouped");
    assert_eq!(at(&ios, "control.numbers"), Some(&json!({"sections":1})));
    let kinds: Vec<_> = children(&ios)
        .iter()
        .map(|one| got(one, "control.kind"))
        .collect();
    assert_eq!(kinds, ["list-section"; 3]);
    let slots: Vec<Vec<_>> = children(&ios)
        .iter()
        .map(|one| {
            let slots = at(one, "control.slots").map(|slots| slots.as_object().expect("slots"));
            slots.into_iter().flat_map(|slots| slots.keys()).collect()
        })
        .collect();
    assert_eq!(slots, [vec![], vec!["title"], vec![]]);
    assert_eq!(children(got(&ios, "children.0")).len(), 2);
    assert_eq!(got(&macos, "children.0.control.kind"), "list-row");
}

#[test]
fn an_inspector_stands_beside_the_view_while_it_is_presented() {
    let page = |presented: bool| {
        let given = json!({"isPresented":presented,"content":"Details"});
        shown(modified(list(json!(["Row"])), "inspector", given))
    };
    let [beside, alone] = made([page(true), page(false)]);
    assert_eq!(got(&beside, "control.kind"), "split-view");
    let slots = got(&beside, "control.slots").as_object().expect("slots");
    assert_eq!(slots.keys().collect::<Vec<_>>(), ["trailing-pane"]);
    assert_eq!(got(&alone, "control.kind"), "list");
}

// NSHostingView of macOS 26.5: 8 points between a view and its bar, none between two texts, and
// beside one text a distance that follows its font (4.7 at 13 points, 10.3 at 30).
#[test]
fn a_bar_in_the_safe_area_takes_room_from_the_view_with_the_space_of_the_platform() {
    let words = text_of("Ada");
    let image = widget("SwiftUICore.Image", json!({"systemName":"star"}));
    let held = |view: &V, content: &V, more| {
        let given = with(json!({"edge":"bottom","content":content}), more);
        shown(modified(view.clone(), "safeAreaInset", given))
    };
    let [images, texts, beside, given, unknown] = made([
        held(&image, &image, json!({})),
        held(&words, &words, json!({})),
        held(&words, &image, json!({"edge":"leading"})),
        held(&words, &image, json!({"spacing":3})),
        held(&words, &image, json!({})),
    ]);
    let gap = |node: &V| {
        let gap = styled(got(node, "children.0"), "gap").expect("a gap");
        got(gap, "value").clone()
    };
    assert_eq!(gap(&images), 8);
    assert_eq!(gap(&texts), 0);
    assert_eq!(gap(&beside), 8);
    assert_eq!(gap(&given), 3);
    assert_eq!(at(&given, "unresolvedStyle"), None);
    assert_says(reasons(&unknown)[0], "safeAreaInset without spacing");
}

#[test]
fn a_row_that_holds_others_is_followed_by_them_while_it_is_open() {
    let group = |given| widget("SwiftUI.DisclosureGroup", given);
    let inner =
        group(json!({"label":text_of("Pear"),"isExpanded":true,"content":[text_of("Seed")]}));
    let content = json!([
        group(json!({"_":"Fruit","isExpanded":true,"content":[text_of("Apple"),inner]})),
        group(json!({"_":"Nuts","content":[text_of("Hidden")]})),
    ]);
    let [list] = made([shown(list(content))]);
    let rows: Vec<_> = children(got(&list, "children.0"))
        .iter()
        .map(|row| (at(row, "control.numbers"), at(row, "control.state")))
        .collect();
    let open = json!(["expanded"]);
    assert_eq!(
        rows,
        [
            (Some(&json!({"children":1})), Some(&open)),
            (Some(&json!({"depth":1})), None),
            (Some(&json!({"depth":1,"children":1})), Some(&open)),
            (Some(&json!({"depth":2})), None),
            (Some(&json!({"children":1})), None),
        ]
    );
}

#[test]
fn the_data_of_a_list_tells_which_of_its_rows_hold_others() {
    let content = json!([text_of("Fruit"), text_of("Milk")]);
    let data = json!([{"id":1,"inner":[{"id":3}]},{"id":2}]);
    let list_of = |data: V| {
        widget(
            "SwiftUI.List",
            json!({"children":"\\Entry.inner","rowContent":content,"_":data}),
        )
    };
    let group = widget(
        "SwiftUI.OutlineGroup",
        json!({"_":data,"children":"inner","content":content}),
    );
    let short = root("ios", "a.swift", list_of(json!([data[1]])));
    let rows = run(vec![
        shown(list_of(data.clone())),
        call_as("short", "content-host.controlTree", json!([short, bare()])),
        text(reference("short")),
        shown(list(json!([group]))),
    ]);
    let holds = Some(&json!({"children":1})).cloned();
    let numbers = |reply| -> Vec<Option<V>> {
        numbers(got(value(reply), "children.0"))
            .into_iter()
            .map(|one| one.cloned())
            .collect()
    };
    assert_eq!(numbers(&rows[0]), [holds.clone(), None]);
    // Without the data of each row it stays open which ones do.
    assert_eq!(numbers(&rows[1]), [None, None]);
    assert_says(rows[2].as_str().expect("a tree"), "children");
    assert_eq!(numbers(&rows[3]), [holds, None]);
}
