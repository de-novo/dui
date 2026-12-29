//! Compose bars that move with the page, and what their state and arguments change.
use super::*;

const TOP: &str = "TopAppBar";
const LARGE: &str = "LargeTopAppBar";
const BOTTOM: &str = "BottomAppBar";
const TOP_STATE: &str = "rememberTopAppBarState";

fn from() -> V {
    let location = json!({"file": "Main.kt", "line": 1, "column": 1, "start": 0, "end": 1});
    json!({"syntax": "inline", "text": "bar", "location": location})
}

fn density() -> V {
    json!({"density": 2})
}

/// What a bar shows with its state: the variant, the numbers, the style and what is open.
struct Case {
    given: V,
    behavior: V,
    environment: V,
    facts: V,
}

fn case() -> Case {
    Case {
        given: json!({}),
        behavior: json!({}),
        environment: density(),
        facts: json!([]),
    }
}

fn given(given: V) -> Case {
    Case { given, ..case() }
}

/// The surroundings do not say the density of the screen.
fn unknown() -> Case {
    Case {
        environment: json!({}),
        ..case()
    }
}

fn bar(kind: &str, state: Option<V>, case: Case) -> V {
    let mut arguments = case.given;
    if let Some(state) = state {
        let given = with(json!({"state": state}), case.behavior);
        arguments["scrollBehavior"] = view("enterAlwaysScrollBehavior", given);
    }
    let around = json!({"environment": case.environment, "facts": case.facts});
    let node = compose(with(view(kind, arguments), around));
    let style = styles(&node, |value| match value["unit"].as_str() {
        Some(unit) => format!("{}{unit}", value["value"]).into(),
        None => or(&value["operations"], &value["value"]).clone(),
    });
    assert!(node["control"].is_object(), "no control");
    json!({
        "variant": node["control"]["variant"], "numbers": node["control"]["numbers"],
        "style": style, "open": or(&reasons(&node), &json!([]))
    })
}

fn top(state: V) -> Option<V> {
    Some(view(TOP_STATE, state))
}

fn shows(variant: V, numbers: V, style: V) -> V {
    json!({"variant": variant, "numbers": numbers, "style": style, "open": []})
}

fn under() -> V {
    json!({"scrolled": 1})
}

fn no_density(kind: &str) -> V {
    json!([format!(
        "The bar {kind} counts in pixels of the screen, and the surroundings do not include its density"
    )])
}

#[test]
fn a_top_bar_gets_the_scrolled_color_when_the_page_lies_under_it() {
    let title = || given(json!({"title": label("Page")}));
    let scrolled = json!({"contentOffset": -100});
    same!(
        bar(TOP, top(scrolled.clone()), title()),
        shows(V::Null, under(), json!({}))
    );
    // A hundredth of 64 dp is 1.28 pixels here.
    let little = bar(TOP, top(json!({"contentOffset": -1})), case());
    same!(little["numbers"], null);
    same!(bar(TOP, top(scrolled), unknown())["open"], no_density(TOP));
}

#[test]
fn a_top_bar_that_moves_with_the_page_gets_lower() {
    let state = json!({"initialHeightOffset": -28, "contentOffset": -28});
    let style = json!({
        "height": "50px", "minHeight": "0px", "overflowX": "hidden", "overflowY": "hidden"
    });
    same!(
        bar("CenterAlignedTopAppBar", top(state), case()),
        shows(json!("centered"), under(), style)
    );
    let height = |offset: i32, case: Case| {
        bar(TOP, top(json!({"heightOffset": offset})), case)["style"]["height"].take()
    };
    assert_eq!(
        height(-20, given(json!({"expandedHeight": dp(40)}))),
        "30px"
    );
    assert_eq!(height(-400, case()), "0px");
}

#[test]
fn a_bar_with_two_rows_that_has_lost_the_second_one_is_the_bar_with_one_row() {
    let one = shows(V::Null, under(), json!({}));
    let title = given(json!({"title": label("Page")}));
    same!(bar(LARGE, top(json!({"heightOffset": -176})), title), one);
    let limited = json!({"heightOffset": -300, "heightOffsetLimit": -300});
    same!(bar(LARGE, top(limited), unknown()), one);
    let collapsed = view("TopAppBarState", json!({"collapsedFraction": 1}));
    same!(bar("MediumTopAppBar", Some(collapsed), case()), one);
    let whole = bar(LARGE, top(json!({"contentOffset": 0})), case());
    assert_eq!(whole["variant"], "large");
    let between = json!({"heightOffset": -88});
    same!(
        bar(LARGE, top(between.clone()), case())["open"],
        ["The bar LargeTopAppBar is between its two heights, where it does not stay"]
    );
    same!(
        bar(LARGE, top(between), unknown())["open"],
        no_density(LARGE)
    );
}

#[test]
fn a_bar_at_the_bottom_keeps_its_size_and_takes_less_room() {
    let state = |offset: i32| {
        let given = json!({"heightOffset": offset, "contentOffset": -900});
        Some(view("rememberBottomAppBarState", given))
    };
    same!(
        bar(BOTTOM, state(-100), case()),
        shows(V::Null, V::Null, json!({"marginBottom": "-50px"}))
    );
    let flexible = bar("FlexibleBottomAppBar", state(-900), case());
    assert_eq!(flexible["style"]["marginBottom"], "-64px");
    same!(bar(BOTTOM, state(0), unknown())["style"], {});
    let open = bar(BOTTOM, state(-100), unknown());
    assert_eq!(list(&open["open"]).len(), 1);
}

#[test]
fn a_floating_toolbar_slides_to_its_side_together_with_the_offset_of_the_app() {
    let slid = |side: &str, environment: V, facts: V| {
        let state = view(
            "rememberFloatingToolbarState",
            json!({"initialOffset": -40}),
        );
        let direction = format!("FloatingToolbarExitDirection.{side}");
        let case = Case {
            given: json!({"expanded": true}),
            behavior: json!({"exitDirection": direction}),
            environment,
            facts,
        };
        bar("HorizontalFloatingToolbar", Some(state), case)
    };
    let moved = |x: i32, y: i32, unit: &str| {
        let at = |value: i32| json!({"value": value, "unit": unit});
        json!({"translate": {"x": at(x), "y": at(y)}})
    };
    let toward = |direction: &str| json!({"density": 2, "layoutDirection": direction});
    let none = json!([]);
    for (side, environment, x, y) in [
        ("Bottom", density(), 0, 20),
        ("Start", toward("ltr"), -20, 0),
        ("Start", toward("rtl"), 20, 0),
    ] {
        let made = slid(side, environment, none.clone());
        same!(made["style"]["transform"], [moved(x, y, "px")]);
    }
    let offset = json!([{
        "platform": "Compose", "path": "androidx.compose.foundation.layout.OffsetKt.offset",
        "value": {"y": dp(-16)}, "from": from()
    }]);
    same!(
        slid("Bottom", density(), offset)["style"]["transform"],
        [moved(0, 20, "px"), moved(0, -16, "dp")]
    );
    let open = slid("End", density(), none);
    says(&open["open"][0], &["needs the layout direction"]);
}

#[test]
fn a_behavior_without_a_known_position_changes_nothing_silently() {
    same!(
        bar(TOP, Some(json!("appState.bar")), case())["open"],
        ["The state of the scroll behavior of TopAppBar is not known"]
    );
    same!(
        bar(TOP, top(json!({"speed": 3})), case())["open"],
        ["The argument speed of rememberTopAppBarState is not converted"]
    );
    same!(bar(TOP, None, case())["open"], []);
}

#[test]
fn a_bar_takes_the_height_and_the_place_of_the_title_that_the_app_gives() {
    let sized = |height: i32| {
        given(json!({
            "expandedHeight": dp(height), "titleHorizontalAlignment": "Alignment.CenterHorizontally"
        }))
    };
    let height = |value: &str| json!({"height": value, "minHeight": "0px"});
    same!(
        bar(TOP, None, sized(48)),
        shows(json!("centered"), V::Null, height("48px"))
    );
    same!(
        bar("LargeFlexibleTopAppBar", None, sized(200)),
        shows(
            json!("large-flexible"),
            json!({"centered": 1}),
            height("200px")
        )
    );
    // The second row is what the first one leaves, so another first row needs both heights.
    let collapsed = || given(json!({"collapsedHeight": dp(56)}));
    same!(
        bar(LARGE, top(json!({"collapsedFraction": 1})), collapsed()),
        shows(V::Null, under(), height("56px"))
    );
    same!(
        bar(LARGE, None, collapsed())["open"],
        ["The argument collapsedHeight of LargeTopAppBar is not a known part of the control"]
    );
    let end = given(json!({"titleHorizontalAlignment": "Alignment.End"}));
    same!(
        bar(TOP, None, end)["open"],
        ["The argument titleHorizontalAlignment of TopAppBar is not a known part of the control"]
    );
}

#[test]
fn a_bottom_bar_moves_by_the_share_of_its_way_and_no_further_than_its_limit() {
    let moved = |state: V, case: Case| {
        let state = view("BottomAppBarState", state);
        bar(BOTTOM, Some(state), case)["style"]["marginBottom"].take()
    };
    assert_eq!(moved(json!({"collapsedFraction": 0.5}), unknown()), "-40px");
    let limited = json!({"heightOffset": -120, "heightOffsetLimit": -100});
    assert_eq!(moved(limited, case()), "-50px");
}

#[test]
fn a_bar_with_a_search_bar_goes_up_out_of_its_room() {
    let bar_of = |kind: &str, behavior: V, environment: V| {
        let field = view("SearchBarDefaults.InputField", json!({"query": "tea"}));
        let behavior = view(
            "SearchBarDefaults.enterAlwaysSearchBarScrollBehavior",
            behavior,
        );
        let given = json!({"inputField": field, "scrollBehavior": behavior});
        compose(with(view(kind, given), json!({"environment": environment})))
    };
    let scrolled = |state: V| json!({"scrollState": view("rememberSearchBarScrollState", state), "canScroll": true});
    let bar = |kind: &str, state: V| bar_of(kind, scrolled(state), density());
    let shown = |node: &V| {
        [node, &node["children"][0]].map(|node| {
            json!([
                node["control"]["kind"],
                node["control"]["numbers"]["scrolled"]
            ])
        })
    };
    let search = "AppBarWithSearch";
    let old = "TopSearchBar";
    let under = bar(search, json!({"initialContentOffset": -100}));
    same!(shown(&under), [["navigation-bar", 1], ["search-field", 1]]);
    same!([&under["style"], &under["unresolvedStyle"]], [null, null]);
    // The old bar has no scrolled colors.
    same!(
        shown(&bar(old, json!({"contentOffset": -100}))),
        [["navigation-bar", null], ["search-field", null]]
    );
    let moved = bar(
        search,
        json!({"scrollOffset": -31.4, "contentOffset": -31.4}),
    );
    same!(last(&moved, "marginTop")["value"]["value"], -15.5);
    let clip = &last(&moved, "clipShape")["value"]["clips"][0]["shape"];
    same!(clip["inset"]["top"]["value"], 15.5);
    let limited = json!({"scrollOffset": -400, "scrollOffsetLimit": -128});
    same!(last(&bar(old, limited), "marginTop")["value"]["value"], -64);
    let own = json!({"initialOffset": -20, "initialContentOffset": -20, "canScroll": true});
    let itself = bar_of(old, own, density());
    same!(last(&itself, "marginTop")["value"]["value"], -10);
    same!(itself["unresolvedStyle"], null);
    let open = bar_of(search, scrolled(json!({"contentOffset": -9})), json!({}));
    says(&reasons(&open)[0], &["do not include its density"]);
}

#[test]
fn the_search_bar_in_a_bar_is_as_wide_as_the_app_makes_its_field() {
    let node = |kind: &str| {
        let fact = json!({
            "platform": "Compose", "path": "androidx.compose.foundation.layout.SizeKt.width",
            "value": 500, "unit": "dp", "from": from()
        });
        let field = view("SearchBarDefaults.InputField", json!({}));
        let field = with(field, json!({"facts": [fact]}));
        compose(view(kind, json!({"inputField": field})))
    };
    same!(last(&node("SearchBar"), "width")["value"]["value"], 500);
    let bar = node("AppBarWithSearch");
    same!(last(&bar["children"][0], "width")["value"]["value"], 500);
}
