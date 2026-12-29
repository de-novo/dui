//! Compose rows, button groups and flow layouts that do not fit all their items.
use super::*;

const ITEM: &str = "AppBarScope.clickableItem";
const INDICATOR: &str = "AppBarOverflowIndicator";
const ROW: &str = "AppBarRow";

/// The words and the symbols in a tree, a nested list for each box with several.
fn shown(node: &V) -> V {
    if node["kind"] == "text" {
        let parts = list(&node["parts"]).iter();
        return parts.map(|p| word(&p["value"])).collect::<String>().into();
    }
    if known(&node["symbol"]) {
        return or(&node["symbol"]["name"], &node["symbol"]).clone();
    }
    let slots = node["slots"].as_object().into_iter().flat_map(Map::values);
    let slots = slots.flat_map(|slot| slot.as_array().map_or(std::slice::from_ref(slot), |s| s));
    let mut parts: Vec<_> = slots.chain(list(&node["children"])).map(shown).collect();
    if parts.len() == 1 {
        parts.remove(0)
    } else {
        parts.into()
    }
}

fn kids(node: &V) -> V {
    list(&node["children"]).iter().map(shown).collect()
}

fn tags(node: &V) -> V {
    each(&node["children"], "/tag")
}

fn icon(name: &str) -> V {
    view(
        "Icon",
        json!({"imageVector": format!("Icons.Filled.{name}")}),
    )
}

fn items() -> V {
    let item = |label: &str, more: V| {
        view(
            ITEM,
            with(json!({"icon": icon("Edit"), "label": label}), more),
        )
    };
    json!([
        item("One", json!({})),
        item("Two", json!({})),
        item("Three", json!({"enabled": false}))
    ])
}

/// A row or a column of the items with more arguments.
fn row(kind: &str, more: V) -> V {
    compose(view(kind, with(json!({"content": items()}), more)))
}

/// The arguments of a menu whose state says that it is open.
fn open() -> V {
    json!({"menuState": view("AppBarMenuState", json!({"isShowing": true}))})
}

#[test]
fn a_row_in_a_bar_with_more_items_than_its_most_shows_the_indicator_in_the_place_of_the_last_one() {
    for kind in [ROW, "AppBarColumn"] {
        same!(
            tags(&row(kind, json!({"maxItemCount": 2}))),
            [ITEM, INDICATOR]
        );
        same!(
            tags(&row(kind, json!({"maxItemCount": 3}))),
            [ITEM, ITEM, ITEM]
        );
        same!(tags(&row(kind, json!({}))), [ITEM, ITEM, ITEM]);
    }
    same!(tags(&row(ROW, json!({"maxItemCount": 1}))), [INDICATOR]);
}

#[test]
fn the_number_of_items_that_fit_counts_when_it_is_less_than_the_most() {
    for (most, fit) in [(3, 1), (2, 3)] {
        let given = json!({"maxItemCount": most, "visibleItemCount": fit});
        same!(tags(&row(ROW, given)), [ITEM, INDICATOR]);
    }
    same!(
        reasons(&row(ROW, json!({"maxItemCount": "most"}))),
        ["How many items AppBarRow shows is not a number"]
    );
}

#[test]
fn the_indicator_is_the_one_of_the_app() {
    let own = json!({"maxItemCount": 1, "overflowIndicator": {"result": label("More")}});
    same!(kids(&row(ROW, own)), ["More"]);
}

#[test]
fn the_open_menu_of_a_row_has_an_entry_for_each_item_that_does_not_fit() {
    let indicator = view(INDICATOR, open());
    let node = row(
        ROW,
        json!({"maxItemCount": 2, "overflowIndicator": indicator}),
    );
    let held = &node["children"][1];
    let [indicator, layer] = [0, 1].map(|i| &held["children"][i]);
    assert_eq!(indicator["tag"], INDICATOR);
    let menu = &layer["children"][0];
    assert_eq!(menu["control"]["kind"], "menu");
    same!(kids(menu), ["Two", "Three"]);
    same!(
        each(&menu["children"], "/control/state"),
        [null, ["disabled"]]
    );
    assert!(known(first(held, "anchorName")));
    let mut style = list(&layer["style"]).iter();
    assert!(
        style.any(|d| d["property"] == "placementArea"
            && d["value"]["value"] == "block-end span-inline-end")
    );
    let closed = view("AppBarMenuState", json!({"isShowing": false}));
    let closed = row(ROW, json!({"maxItemCount": 2, "menuState": closed}));
    same!(tags(&closed), [ITEM, INDICATOR]);
}

#[test]
fn an_open_menu_needs_to_know_which_items_do_not_fit() {
    same!(
        reasons(&row(ROW, open())),
        ["The menu of AppBarRow is open, and the facts do not include how many items fit"]
    );
}

#[test]
fn an_item_of_the_app_has_its_own_entry() {
    let menu = |more: V| {
        let given = with(json!({"appbarContent": label("3 of 9")}), more);
        let custom = view("AppBarScope.customItem", given);
        let content = json!({"content": [custom, items()[0]], "maxItemCount": 1});
        let node = compose(view(ROW, with(content, open())));
        node["children"][0]["children"][1]["children"][0].clone()
    };
    same!(
        kids(&menu(json!({"menuContent": label("Pages")}))),
        ["Pages", "One"]
    );
    same!(
        reasons(&menu(json!({}))["children"][0]),
        ["What AppBarScope.customItem shows in the menu is not known"]
    );
}

#[test]
fn the_menu_of_a_button_group_has_the_icon_of_a_button_before_its_label() {
    let button = |label: &str| {
        // The app names the icon last.
        let given = [
            ("label", json!(label)),
            ("checked", json!(true)),
            ("icon", icon("Check")),
        ];
        view("ButtonGroupScope.toggleableItem", ordered(&given))
    };
    let group = |more: V| {
        let content = json!({"content": [button("Day"), button("Week")]});
        view("ButtonGroup", with(content, more))
    };
    assert_eq!(list(&compose(group(json!({})))["children"]).len(), 2);
    let state = view("ButtonGroupMenuState", json!({"initialIsShowing": true}));
    let location = json!({"file": "Main.kt", "line": 1, "column": 1, "start": 0, "end": 1});
    let root = with(
        json!({"platform": "compose", "location": location}),
        group(json!({"visibleItemCount": 1, "menuState": state})),
    );
    let entry = json!([
        "children", 1, "children", 0, "children", 0, "control", "slots"
    ]);
    let path: Vec<_> = [json!(0), json!("children"), json!(1)]
        .into_iter()
        .chain(list(&entry).iter().cloned())
        .collect();
    let rows = batch(vec![
        json!(["convertedTree", [root]]),
        json!(["keys", [{"$reply": path}]]),
    ]);
    let held = &rows[0]["children"][1]["children"];
    assert_eq!(held[0]["tag"], "ButtonGroupDefaults.OverflowIndicator");
    // The host reads the order of the slots, which a JSON map here does not keep.
    same!(rows[1], ["icon", "label"]);
}

const FLOW: &str = "androidx.compose.foundation.layout.FlowLayoutKt.FlowRow";

fn abc() -> V {
    json!([label("a"), label("b"), label("c")])
}

fn flow_of(kind: &str, overflow: &str, given: V, more: V) -> V {
    let overflow = view(&format!("{kind}Overflow.{overflow}"), given);
    let content = json!({"content": abc(), "overflow": overflow});
    compose(view(kind, with(content, more)))
}

#[test]
fn a_flow_layout_shows_the_indicator_after_the_last_item_that_fits() {
    let expand = |kind: &str, given: V, more: V| flow_of(kind, "expandIndicator", given, more);
    let one = label("+1");
    for kind in [
        "FlowRow",
        "FlowColumn",
        "ContextualFlowRow",
        "ContextualFlowColumn",
    ] {
        let two = json!({"content": one, "shownItemCount": 2});
        same!(
            kids(&expand(kind, two, json!({"maxLines": 1}))),
            ["a", "b", "+1"]
        );
        let all = json!({"content": one, "shownItemCount": 3});
        same!(kids(&expand(kind, all, json!({}))), ["a", "b", "c"]);
    }
    let more = json!({"content": {"result": label("+7")}, "shownItemCount": 3});
    same!(
        kids(&expand("ContextualFlowRow", more, json!({"itemCount": 10}))),
        ["a", "b", "c", "+7"]
    );
    same!(
        reasons(&expand("FlowRow", json!({"content": one}), json!({}))),
        ["How many items of FlowRow fit is not known"]
    );
}

#[test]
fn a_flow_layout_that_shows_all_its_items_offers_to_show_less() {
    let flow = |more: V| {
        let both = json!({"expandIndicator": label("more"), "collapseIndicator": label("less")});
        flow_of(
            "FlowRow",
            "expandOrCollapseIndicator",
            with(both, more),
            json!({}),
        )
    };
    same!(kids(&flow(json!({"shownItemCount": 1}))), ["a", "more"]);
    let whole = json!({
        "shownItemCount": 3, "minRowsToShowCollapse": 1, "minHeightToShowCollapse": dp(0)
    });
    same!(kids(&flow(whole)), ["a", "b", "c", "less"]);
    same!(
        reasons(&flow(
            json!({"shownItemCount": 3, "minRowsToShowCollapse": 2})
        )),
        ["Whether FlowRow reaches its minRowsToShowCollapse is not known"]
    );
}

#[test]
fn the_overflow_of_a_flow_layout_can_be_a_fact_of_its_style() {
    let given = json!({"content": label("+1"), "shownItemCount": 2});
    let value = json!({
        "maxItemsInEachRow": v(2), "maxLines": v(1),
        "overflow": v(view("FlowRowOverflow.expandIndicator", given))
    });
    let location = json!({"file": "Main.kt", "line": 1, "column": 1, "start": 0, "end": 1});
    let fact = json!({
        "platform": "Compose", "path": FLOW, "value": value, "parent": "column",
        "from": {"syntax": "inline", "text": "row", "location": location}
    });
    let row = view("FlowRow", json!({"content": abc()}));
    let node = compose(with(row, json!({"facts": [fact]})));
    same!(kids(&node), ["a", "b", "+1"]);
    assert!(list(&reasons(&node)).is_empty());
    assert!(known(first(&node, "maxItemsPerLine")));
}
