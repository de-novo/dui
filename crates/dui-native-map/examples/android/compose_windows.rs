//! Compose dialogs, sheets, drawers, menus, rails and search views over the page.
use super::*;

const SHEET: &str = "ModalBottomSheet";
const EXPANDED: &str = "SheetValue.Expanded";
const HIDDEN: &str = "SheetValue.Hidden";
const SCRIM: &str = "#00000052";

fn boxed(content: V) -> V {
    view("Box", json!({"content": content}))
}

/// A tree, with its styles as numbers, words and shares.
fn style(node: &V) -> V {
    styles(node, |value| match value["unit"].as_str() {
        Some("percent") => format!("{}%", value["value"]).into(),
        _ => plain(value),
    })
}

/// The nodes of a tree with this tag.
fn all<'a>(node: &'a V, tag: &str) -> Vec<&'a V> {
    let own = (node["tag"] == tag).then_some(node);
    let children = list(&node["children"]).iter();
    own.into_iter()
        .chain(children.flat_map(|child| all(child, tag)))
        .collect()
}

fn tags(node: &V) -> V {
    each(&node["children"], "/tag")
}

fn open_reasons(nodes: &[&V]) -> Vec<V> {
    let rows = nodes.iter();
    rows.flat_map(|node| list(&reasons(node)).to_vec())
        .collect()
}

#[test]
fn a_dialog_in_a_page_stands_in_the_middle_of_the_screen_which_it_dims() {
    for kind in [
        "AlertDialog",
        "BasicAlertDialog",
        "DatePickerDialog",
        "TimePickerDialog",
        "androidx.compose.ui.window.Dialog",
    ] {
        let node = compose(boxed(json!([view(kind, json!({}))])));
        let window = &node["children"][0];
        let own = style(window);
        same!(
            [
                "position",
                "topLayer",
                "alignItems",
                "justifyContent",
                "background"
            ]
            .map(|key| &own[key]),
            ["fixed", "painted", "center", "center", "#00000099"]
        );
        same!(tags(window), [kind]);
    }
}

#[test]
fn a_component_that_is_a_dialog_itself_has_no_page_behind_it() {
    let node = compose(view("AlertDialog", json!({"title": label("Delete?")})));
    same!(
        [&node["tag"], &node["control"]["kind"]],
        ["AlertDialog", "alert-dialog"]
    );
}

#[test]
fn the_buttons_of_a_dialog_stand_in_one_order_whichever_the_app_names_first() {
    let (ok, cancel) = (label("OK"), label("Cancel"));
    let location = json!({"file": "Main.kt", "line": 1, "column": 1, "start": 0, "end": 1});
    // A map of JSON sorts its keys here, so the text of the call holds their order.
    for (first, second) in [
        (("confirmButton", &ok), ("dismissButton", &cancel)),
        (("dismissButton", &cancel), ("confirmButton", &ok)),
    ] {
        let entries = json!([[first.0, first.1], [second.0, second.1]]);
        let rows = batch(vec![
            json!(["entries", [entries]]),
            json!(["convertedTree", [{
                "platform": "compose", "location": location, "type": "AlertDialog",
                "arguments": {"$reply": [0]}
            }]]),
        ]);
        same!(words(&rows[1]), ["Cancel", "OK"]);
    }
}

fn sheet(state: Option<V>, given: V) -> V {
    let mut arguments = json!({"content": [label("Share")]});
    if let Some(state) = state {
        arguments["sheetState"] = view("rememberModalBottomSheetState", state);
    }
    boxed(json!([label("Page"), view(SHEET, with(arguments, given))]))
}

/// The most height that each place of a sheet has.
fn heights(node: &V) -> V {
    let places = all(node, "sheet place");
    places
        .iter()
        .map(|p| style(p)["maxHeight"].take())
        .collect()
}

#[test]
fn a_modal_sheet_comes_up_to_half_of_the_screen_or_whole_when_the_state_says_so() {
    let shown = |state: V| compose(sheet(Some(state), json!({})));
    same!(heights(&compose(sheet(None, json!({})))), ["50%"]);
    let partial =
        json!({"currentValue": "SheetValue.PartiallyExpanded", "skipPartiallyExpanded": true});
    same!(heights(&shown(partial)), ["50%"]);
    for state in [
        json!({"currentValue": EXPANDED}),
        json!({"skipPartiallyExpanded": true}),
        json!({"enabledValues": [HIDDEN, EXPANDED]}),
    ] {
        let node = shown(state);
        same!(heights(&node), []);
        same!(words(&node), ["Page", "Share"]);
    }
    for state in [json!({"currentValue": HIDDEN}), json!({"isVisible": false})] {
        same!(words(&shown(state)), ["Page"]);
    }
    same!(heights(&shown(json!({"isVisible": true}))), ["50%"]);
}

#[test]
fn the_calls_of_a_state_object_say_where_it_stands() {
    let called = |name: &str| {
        let state = view("rememberModalBottomSheetState", json!({}));
        let state = with(state, json!({"calls": [{"name": name}]}));
        let given = json!({"content": [label("Share")], "sheetState": state});
        compose(boxed(json!([view(SHEET, given)])))
    };
    same!(heights(&called("expand")), []);
    same!(heights(&called("partialExpand")), ["50%"]);
    assert!(words(&called("hide")).is_empty());
}

#[test]
fn the_scrim_has_the_color_of_the_app_of_its_theme_or_black() {
    let scrim = |given: V, scheme: Option<V>| {
        let content = sheet(None, given);
        let node = compose(match scheme {
            Some(scheme) => {
                let scheme = view("lightColorScheme", scheme);
                view(
                    "MaterialTheme",
                    json!({"colorScheme": scheme, "content": content}),
                )
            }
            None => content,
        });
        let window = all(&node, "overlay")[0];
        json!([style(window)["background"], open_reasons(&[window])])
    };
    same!(scrim(json!({}), None), [SCRIM, []]);
    same!(
        scrim(json!({"scrimColor": "#11223344"}), None),
        ["#11223344", []]
    );
    same!(
        scrim(json!({}), Some(json!({"scrim": "#102030"}))),
        ["#10203052", []]
    );
    same!(
        scrim(json!({"scrimColor": "brand"}), None),
        [
            null,
            ["The color scrimColor of ModalBottomSheet is not known"]
        ]
    );
}

fn scaffold(state: Option<V>, given: V) -> V {
    let mut arguments = json!({"content": label("Map"), "sheetContent": [label("Places")]});
    if let Some(state) = state {
        let sheet = view("rememberStandardBottomSheetState", state);
        let state = json!({"bottomSheetState": sheet});
        arguments["scaffoldState"] = view("rememberBottomSheetScaffoldState", state);
    }
    compose(view("BottomSheetScaffold", with(arguments, given)))
}

#[test]
fn the_sheet_of_a_scaffold_looks_out_by_its_peek_height_until_it_is_open() {
    same!(heights(&scaffold(None, json!({}))), [56]);
    let partial = json!({"initialValue": "SheetValue.PartiallyExpanded"});
    let peek = json!({"sheetPeekHeight": dp(120)});
    same!(heights(&scaffold(Some(partial), peek)), [120]);
    let at = |value: &str| scaffold(Some(json!({"currentValue": value})), json!({}));
    same!(heights(&at(EXPANDED)), []);
    same!(words(&at(HIDDEN)), ["Map"]);
    same!(
        reasons(&scaffold(None, json!({"sheetPeekHeight": "peek"}))),
        ["The height sheetPeekHeight of BottomSheetScaffold is not a length in dp"]
    );
}

#[test]
fn the_sheet_of_a_scaffold_has_the_look_that_the_scaffold_names() {
    let node = scaffold(None, json!({"sheetDragHandle": null}));
    assert_eq!(all(&node, "BottomSheet")[0]["control"]["variant"], "plain");
}

#[test]
fn an_open_drawer_lies_over_a_dimmed_page() {
    let drawer = |more: V| {
        let state = json!({"initialValue": "DrawerValue.Closed"});
        let state = with(view("rememberDrawerState", state), more);
        let sheet = view("ModalDrawerSheet", json!({"content": [label("Mail")]}));
        let given =
            json!({"drawerContent": sheet, "content": label("Inbox"), "drawerState": state});
        compose(view("ModalNavigationDrawer", given))
    };
    let open = drawer(json!({"calls": [{"name": "open"}]}));
    same!(tags(&open), ["Text", "scrim", "overlay"]);
    assert_eq!(style(&open["children"][1])["background"], SCRIM);
    same!(tags(&drawer(json!({}))), ["Text"]);
}

fn menu(given: V, kind: &str) -> V {
    let item = view("DropdownMenuItem", json!({"text": label("One")}));
    view(kind, with(json!({"content": [item]}), given))
}

const MENU: &str = "DropdownMenu";
const ANCHOR: &str = "--menu-anchor";

#[test]
fn a_menu_shows_only_while_it_is_open_next_to_the_view_around_it() {
    let with_menu = |given: V| compose(boxed(json!([label("Open"), menu(given, MENU)])));
    same!(words(&with_menu(json!({"expanded": false}))), ["Open"]);
    let node = with_menu(json!({"expanded": true}));
    let own = style(&node);
    same!([&own["anchorName"], &own["anchorScope"]], [ANCHOR, ANCHOR]);
    let placed = style(&node["children"][1]);
    same!(
        [
            "placementAnchor",
            "placementArea",
            "placementMarginTop",
            "placementMarginLeft"
        ]
        .map(|key| &placed[key]),
        [ANCHOR, "block-end span-inline-end", 48, 8]
    );
    let node = compose(boxed(json!([menu(json!({}), MENU)])));
    let unknown = &node["children"][0];
    assert!(words(unknown).is_empty());
    same!(
        reasons(unknown),
        ["Whether DropdownMenu is open is not known"]
    );
}

#[test]
fn the_menu_of_a_field_opens_with_the_box_around_it_as_wide_as_that() {
    let field = |expanded: bool| {
        let content = json!([label("Tea"), menu(json!({}), "ExposedDropdownMenu")]);
        let given = json!({"expanded": expanded, "content": content});
        compose(view("ExposedDropdownMenuBox", given))
    };
    same!(words(&field(false)), ["Tea"]);
    assert_eq!(
        style(&field(true)["children"][1])["placementArea"],
        "block-end center"
    );
}

#[test]
fn a_menu_in_a_part_of_a_control_stands_next_to_the_only_other_view_there() {
    let bar = |others: &[&str]| {
        let mut actions: Vec<_> = others.iter().map(|other| label(other)).collect();
        actions.push(menu(json!({"expanded": true}), MENU));
        let given = json!({"title": label("Page"), "actions": actions});
        compose(view("TopAppBar", given))
    };
    let one = bar(&["More"]);
    let opener = all(&one, "opener")[0];
    assert_eq!(style(opener)["anchorName"], ANCHOR);
    same!(words(opener), ["More"]);
    let two = bar(&["Search", "More"]);
    same!(
        reasons(all(&two, MENU)[0]),
        ["The place of DropdownMenu depends on the views beside it in TopAppBar"]
    );
}

const RAIL: &str = "rememberWideNavigationRailState";

#[test]
fn a_modal_rail_is_a_rail_of_the_page_until_it_is_expanded_over_it() {
    let variants = |expanded: bool, more: V| {
        let mut given = json!({"header": label("Menu"), "content": [label("Home")]});
        if expanded {
            let calls = json!({"calls": [{"name": "expand"}]});
            given["state"] = with(view(RAIL, json!({})), calls);
        }
        let rail = view("ModalWideNavigationRail", with(given, more));
        let node = compose(boxed(json!([rail])));
        ["WideNavigationRail", "ModalWideNavigationRail"].map(|kind| {
            let rails = all(&node, kind);
            let rails = rails.iter();
            rails
                .map(|one| json!([one["control"]["variant"], words(one)]))
                .collect::<V>()
        })
    };
    let hidden = json!({"hideOnCollapse": true});
    let over = json!([["wide-modal", ["Home", "Menu"]]]);
    same!(
        variants(false, json!({})),
        [[["wide", ["Home", "Menu"]]], []]
    );
    same!(variants(false, hidden.clone()), [[], []]);
    same!(variants(true, json!({})), [[["wide", ["Menu"]]], over]);
    same!(variants(true, hidden), [[], over]);
}

#[test]
fn a_call_that_toggles_a_rail_starts_from_the_value_that_it_has() {
    for (names, expanded) in [
        (&["toggle"][..], true),
        (&["toggle", "toggle"], false),
        (&["expand", "toggle"], false),
        (&["expand"], true),
        (&["expand", "collapse"], false),
    ] {
        let calls: V = names.iter().map(|name| json!({"name": name})).collect();
        let state = with(view(RAIL, json!({})), json!({"calls": calls}));
        let rail = view("WideNavigationRail", json!({"state": state}));
        let node = compose(boxed(json!([rail])));
        let control = &node["children"][0]["control"];
        assert!(known(control));
        let state = if expanded {
            json!(["expanded"])
        } else {
            V::Null
        };
        same!(control["state"], state);
    }
}

const FULL: &str = "ExpandedFullScreenSearchBar";
const DOCKED: &str = "ExpandedDockedSearchBar";
const SEARCH: &str = "rememberSearchBarState";
const SEARCH_ANCHOR: &str = "--search-bar";

fn search(kind: &str, state: Option<V>) -> V {
    let mut given = json!({"content": label("Tea shops")});
    if let Some(state) = state {
        given["state"] = view(SEARCH, state);
    }
    view(kind, given)
}

fn expanded() -> Option<V> {
    Some(json!({"initialValue": "SearchBarValue.Expanded"}))
}

fn closed_bar() -> V {
    view("SearchBar", json!({"state": view(SEARCH, json!({}))}))
}

#[test]
fn an_expanded_search_bar_shows_only_while_its_state_is_expanded() {
    let node = |state: Option<V>| compose(boxed(json!([search(FULL, state)])));
    let both = json!({
        "initialValue": "SearchBarValue.Expanded", "currentValue": "SearchBarValue.Collapsed"
    });
    for (state, count) in [
        (Some(json!({})), 0),
        (Some(json!({"progress": 0.02})), 0),
        (expanded(), 1),
        (Some(both), 0),
    ] {
        assert_eq!(all(&node(state), FULL).len(), count);
    }
    let open = node(Some(json!({"currentValue": "SearchBarValue.Expanded"})));
    assert!(open_reasons(&all(&open, FULL)).is_empty());
    says(
        &reasons(&node(None)["children"][0])[0],
        &["is open is not known"],
    );
    let halfway = node(Some(json!({"progress": 0.5})));
    says(&open_reasons(&all(&halfway, FULL))[0], &["on its way"]);
}

#[test]
fn a_docked_search_view_stands_over_its_bar_from_the_top_of_it_down() {
    let node = compose(boxed(json!([closed_bar(), search(DOCKED, expanded())])));
    let both = with(style(&node["children"][0]), style(&node["children"][1]));
    same!(
        ["anchorName", "placementAnchor", "placementArea", "width"].map(|key| &both[key]),
        [
            SEARCH_ANCHOR,
            SEARCH_ANCHOR,
            "span-block-end center",
            "100%"
        ]
    );
    let alone = search(DOCKED, Some(json!({"currentValue": "Expanded"})));
    let alone = compose(boxed(json!([alone])));
    says(&open_reasons(&all(&alone, DOCKED))[0], &["views beside it"]);
    // The one with a gap dims the page.
    let gap = search("ExpandedDockedSearchBarWithGap", expanded());
    let dimmed = compose(boxed(json!([closed_bar(), gap])));
    let scrim = &dimmed["children"][1]["children"][0];
    assert_eq!(style(scrim)["background"], SCRIM);
}

#[test]
fn a_docked_search_view_stands_over_the_search_bar_inside_a_bar_of_the_page() {
    let field = view("SearchBarDefaults.InputField", json!({}));
    let given = json!({"state": view(SEARCH, json!({})), "inputField": field});
    let top = view("AppBarWithSearch", given);
    let node = compose(boxed(json!([top, search(DOCKED, expanded())])));
    let opener = &node["children"][0]["children"][0];
    let own = style(opener);
    let field = &opener["children"][0];
    same!(
        [&own["anchorName"], &own["width"], &style(field)["width"]],
        [SEARCH_ANCHOR, 360, "100%"]
    );
    assert_eq!(field["control"]["kind"], "search-field");
    let docked = &node["children"][1]["children"][0];
    assert!(open_reasons(&[docked]).is_empty());
}
