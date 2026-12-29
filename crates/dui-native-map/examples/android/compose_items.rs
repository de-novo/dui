//! Compose carousels, content colors, drawers, the items of lazy lists, and recorded drawings.
use super::*;

fn letters() -> V {
    "ABCDEFGH".chars().map(|c| V::from(c.to_string())).collect()
}

/// `size` is what the layout of the carousel measured.
fn sized(kind: &str, size: V, state: V, given: V, more: V) -> V {
    let state = with(json!({"itemCount": {"result": 8}}), state);
    let state = with(view("rememberCarouselState", state), more);
    let arguments = json!({"state": state, "content": {"result": letters()}});
    let widget = view(kind, with(arguments, given));
    compose(with(widget, json!({"laidOut": size})))
}

fn carousel(state: V, given: V, more: V) -> V {
    sized(BROWSE, json!({"width": 412}), state, given, more)
}

const BROWSE: &str = "HorizontalMultiBrowseCarousel";

fn browse() -> V {
    json!({"preferredItemWidth": dp(120), "itemSpacing": dp(8)})
}

fn joined(node: &V) -> String {
    words(node).iter().map(word).collect()
}

/// The words and the width of each item.
fn items_shown(node: &V) -> V {
    let rows = list(&node["children"]).iter();
    rows.map(|item| json!([joined(item), style_of(item)["width"]]))
        .collect()
}

#[test]
fn a_carousel_shows_the_items_that_fit_and_the_smaller_ones_first_at_its_end() {
    for (first, expected) in [
        (0, json!([["A", 120], ["B", 120], ["C", 92], ["D", 56]])),
        (2, json!([["C", 120], ["D", 120], ["E", 92], ["F", 56]])),
        (6, json!([["E", 56], ["F", 120], ["G", 120], ["H", 92]])),
        (7, json!([["E", 56], ["F", 92], ["G", 120], ["H", 120]])),
    ] {
        let state = json!({"initialItem": first});
        same!(items_shown(&carousel(state, browse(), json!({}))), expected);
    }
}

#[test]
fn an_item_is_as_long_as_a_large_one_inside_its_cut_and_stands_in_the_middle_of_it() {
    let node = carousel(json!({}), browse(), json!({}));
    let small = &node["children"][3];
    let style = style_of(small);
    assert_eq!(style["overflowX"], "hidden");
    assert_eq!(style["justifyContent"], "center");
    same!(style_of(&small["children"][0])["width"], 120);
}

#[test]
fn where_the_state_stands_now_counts_more_than_where_it_began() {
    let first = |state: V, more: V| items_shown(&carousel(state, browse(), more))[0][0].take();
    let now = json!({"initialItem": 1, "currentItem": 3});
    assert_eq!(first(now, json!({})), "D");
    let scrolled = json!({"calls": [{"name": "scrollToItem", "arguments": {"item": 2}}]});
    assert_eq!(first(json!({"initialItem": 1}), scrolled), "C");
    let between = json!({"currentItemOffsetFraction": 0.25});
    let node = carousel(between, browse(), json!({}));
    says(&reasons(&node)[0], &["between two items"]);
}

#[test]
fn the_items_on_show_share_the_padding_at_an_end() {
    let padded = |first: i32| {
        let padding = view("PaddingValues", json!({"horizontal": dp(16)}));
        let given = with(browse(), json!({"contentPadding": padding}));
        carousel(json!({"initialItem": first}), given, json!({}))
    };
    let start = padded(0);
    same!(style_of(&start)["paddingStart"], 16);
    same!(
        items_shown(&start),
        [["A", 116], ["B", 116], ["C", 88], ["D", 52]]
    );
    let second = padded(1);
    same!(style_of(&second)["paddingStart"], 0);
    same!(items_shown(&second)[0], ["B", 120]);
    let end = padded(7);
    same!(style_of(&end)["paddingEnd"], 16);
    same!(list(&items_shown(&end)).last(), ["H", 116]);
}

#[test]
fn without_its_width_the_carousel_shows_its_items_and_says_what_is_missing() {
    let given = json!({"itemWidth": dp(150)});
    let kind = "HorizontalUncontainedCarousel";
    let open = sized(kind, json!({}), json!({}), given, json!({}));
    says(
        &reasons(&open)[0],
        &["share its width, and the facts do not include it"],
    );
    assert_eq!(joined(&open), "ABCDEFGH");
    let spaced = json!({"itemSpacing": dp(8)});
    let node = carousel(json!({}), spaced, json!({}));
    says(&reasons(&node)[0], &["no known preferredItemWidth"]);
}

const TEXT_STYLE: &str = "androidx.compose.ui.text.TextStyle.color";
const CONTENT: &str = "androidx.compose.material3.ContentColorKt.LocalContentColor";

/// A call that provides a color to its content.
fn provides(kind: &str, content: V, path: &str, color: [u8; 4]) -> V {
    let location = json!({"file": "Main.kt", "line": 1, "column": 1, "start": 0, "end": 1});
    let from = json!({"syntax": "inline", "text": path, "location": location});
    let fact = json!({"platform": "Compose", "path": path, "value": color, "from": from});
    with(
        view(kind, json!({"content": content})),
        json!({"facts": [fact]}),
    )
}

fn styled_red(content: V) -> V {
    provides("ProvideTextStyle", content, TEXT_STYLE, [255, 0, 0, 255])
}

fn content_blue(content: V) -> V {
    provides(
        "CompositionLocalProvider",
        content,
        CONTENT,
        [0, 0, 255, 255],
    )
}

/// The color that each icon and text of a tree has, by its class.
fn colors(root: V) -> V {
    fn visit(node: &V, around: &V, found: &mut Map<String, V>) {
        let own = &last(node, "color")["value"]["value"];
        let color = or(own, around);
        if let Some(tag @ ("Icon" | "Text")) = node["tag"].as_str() {
            found.insert(tag.to_owned(), color.clone());
        }
        for child in list(&node["children"]) {
            visit(child, color, found);
        }
    }
    let mut found = Map::new();
    visit(&compose(root), &NULL, &mut found);
    assert!(found.contains_key("Text"));
    found.into()
}

fn icon_and_text() -> V {
    json!([
        view("Icon", json!({"imageVector": "Icons.Filled.Home"})),
        label("One")
    ])
}

#[test]
fn the_color_of_a_provided_text_style_is_for_the_texts_and_not_for_the_icons() {
    let both = icon_and_text();
    let bare = json!([both[0], "One"]);
    let button = json!([view("Button", json!({"content": both}))]);
    for content in [both, bare, button] {
        let found = colors(styled_red(content));
        assert!(found.get("Icon").is_some());
        same!(found, {"Icon": null, "Text": "#ff0000ff"});
    }
}

#[test]
fn a_provided_content_color_is_for_both_and_a_text_style_inside_or_around_it_wins_for_the_texts() {
    let blue = "#0000ffff";
    same!(colors(content_blue(icon_and_text())), {"Icon": blue, "Text": blue});
    let both = json!({"Icon": blue, "Text": "#ff0000ff"});
    same!(
        colors(content_blue(json!([styled_red(icon_and_text())]))),
        both
    );
    same!(
        colors(styled_red(json!([content_blue(icon_and_text())]))),
        both
    );
}

#[test]
fn a_text_keeps_its_own_color_and_a_theme_starts_with_a_text_style_of_its_own() {
    let blue = provides("Text", json!([]), TEXT_STYLE, [0, 0, 255, 255]);
    let own = with(label("One"), json!({"facts": blue["facts"]}));
    same!(colors(styled_red(json!([own]))), {"Text": "#0000ffff"});
    let theme = view("MaterialTheme", json!({"content": [label("One")]}));
    same!(colors(styled_red(json!([theme]))), {"Text": null});
}

const MODAL: &str = "ModalNavigationDrawer";
const DISMISSIBLE: &str = "DismissibleNavigationDrawer";

fn drawer(kind: &str, state: V, given: V, environment: V) -> V {
    let content = view("ModalDrawerSheet", json!({"content": [label("Mail")]}));
    let arguments = json!({
        "drawerContent": content, "content": label("Inbox"),
        "drawerState": view("DrawerState", state)
    });
    let widget = view(kind, with(arguments, given));
    compose(with(widget, json!({"environment": environment})))
}

fn tags(node: &V) -> V {
    each(&node["children"], "/tag")
}

#[test]
fn a_modal_drawer_on_its_way_stands_its_offset_away_with_a_part_of_its_scrim() {
    let density = json!({"density": 2});
    let state = json!({"currentOffset": -180.4});
    let node = drawer(MODAL, state, json!({}), density.clone());
    let [scrim, over] = [1, 2].map(|i| &node["children"][i]);
    same!(style_of(&over["children"][0])["marginStart"], -90);
    // 32% of black, and three quarters of it.
    assert_eq!(style_of(scrim)["background"], "#0000003d");
    let color = json!({"scrimColor": "#ff000080"});
    let own = drawer(MODAL, json!({"currentOffset": -360}), color, density);
    assert_eq!(style_of(&own["children"][1])["background"], "#ff000040");
}

#[test]
fn a_drawer_whose_offset_is_that_of_a_rest_is_at_rest() {
    let at = |state: V, environment: V| drawer(MODAL, state, json!({}), environment);
    let density = json!({"density": 2});
    for (offset, value) in [(0, "DrawerValue.Open"), (-720, "DrawerValue.Closed")] {
        let rest = at(json!({"currentValue": value}), density.clone());
        same!(at(json!({"currentOffset": offset}), density.clone()), rest);
    }
    let past = at(json!({"currentOffset": 20}), density);
    says(&reasons(&past)[0], &["past its open place"]);
    let unknown = at(json!({"currentOffset": -20}), json!({}));
    says(&reasons(&unknown)[0], &["do not include its density"]);
}

#[test]
fn the_page_beside_a_drawer_that_can_be_dismissed_keeps_its_width() {
    let at = |state: V| drawer(DISMISSIBLE, state, json!({}), json!({"density": 2}));
    let node = at(json!({"currentOffset": -180}));
    same!(tags(&node), ["drawer place", "drawer page"]);
    same!(style_of(&node["children"][0])["marginStart"], -90);
    same!(style_of(&node["children"][1]), {"width": 100, "shrink": 0});
    let closed = at(json!({"currentValue": "DrawerValue.Closed"}));
    same!(tags(&closed), ["drawer page"]);
}

const LAZY: &str = "androidx.compose.foundation.lazy.";
const LIST: &str = "LazyDslKt.items";
const GRID: &str = "grid.LazyGridDslKt.items";
const COLUMN: &str = "LazyDslKt.LazyColumn";
const VERTICAL: &str = "grid.LazyGridDslKt.LazyVerticalGrid";

fn items(result: V, more: V, kind: &str) -> V {
    let given = json!({"itemContent": {"result": result}});
    view(&format!("{LAZY}{kind}"), with(given, more))
}

fn lazy(kind: &str, content: V) -> V {
    compose(json!({"type": format!("{LAZY}{kind}"), "children": content}))
}

/// What a lazy list or grid holds: a text by its words, a group as its layout and its content.
fn held(kind: &str, content: V) -> (V, V) {
    fn read(node: &V) -> V {
        if node["kind"] == "text" {
            return node["parts"][0]["value"].clone();
        }
        let children = list(&node["children"]);
        if node["tag"] == "Text" {
            return read(&children[0]);
        }
        let direction = first(node, "direction")["value"]["value"].clone();
        std::iter::once(direction)
            .chain(children.iter().map(read))
            .collect()
    }
    let root = lazy(kind, content);
    let children = list(&root["children"]);
    let nodes = std::iter::once(&root).chain(children);
    let open = nodes
        .flat_map(|node| list(&reasons(node)).to_vec())
        .collect();
    (children.iter().map(read).collect(), open)
}

#[track_caller]
fn holds(kind: &str, content: V, expected: V) {
    let (shown, open) = held(kind, content);
    same!(shown, expected);
    same!(open, []);
}

#[test]
fn the_views_that_the_code_of_the_items_returned_stand_in_the_list_in_their_order() {
    let views = json!([label("One"), [label("Two")]]);
    let content = json!([
        label("Head"),
        items(views, json!({"count": 2}), LIST),
        label("Foot")
    ]);
    holds(COLUMN, content, json!(["Head", "One", "Two", "Foot"]));
    let given = json!({"content": label("One"), "key": "a", "contentType": null});
    let item = view(&format!("{LAZY}LazyListScope.item"), given);
    holds(COLUMN, json!([item]), json!(["One"]));
}

#[test]
fn an_item_without_a_view_keeps_its_place_which_has_the_space_of_an_item_or_a_cell_of_a_grid() {
    for (kind, own, place) in [(COLUMN, LIST, "column"), (VERTICAL, GRID, "overlay")] {
        let content = json!([items(json!([null, label("Two")]), json!({}), own)]);
        holds(kind, content, json!([[place], "Two"]));
    }
}

#[test]
fn the_views_of_one_item_follow_each_other_in_a_list_and_lie_over_each_other_in_the_grids() {
    let staggered = "staggeredgrid.LazyStaggeredGridDslKt.LazyVerticalStaggeredGrid";
    for (kind, own, place) in [
        (COLUMN, LIST, "column"),
        ("LazyDslKt.LazyRow", LIST, "row"),
        (VERTICAL, GRID, "overlay"),
        (
            staggered,
            "staggeredgrid.LazyStaggeredGridDslKt.items",
            "overlay",
        ),
    ] {
        let two = json!([[label("One"), label("Two")]]);
        let (shown, _) = held(kind, json!([items(two, json!({}), own)]));
        same!(shown, [[place, "One", "Two"]]);
    }
}

#[test]
fn without_what_the_code_returned_the_items_stay_open() {
    let kind = format!("{LAZY}LazyDslKt.itemsIndexed");
    let given = json!({"items": ["a", "b"], "itemContent": "code"});
    let (shown, open) = held(COLUMN, json!([view(&kind, given)]));
    assert_eq!(list(&shown).len(), 1);
    same!(
        open,
        [format!(
            "What the code of {kind} returns for its items is not known"
        )]
    );
}

#[test]
fn an_item_goes_over_the_lanes_that_its_span_names() {
    let api = format!("{LAZY}grid.LazyGridSpanKt.GridItemSpan");
    let two = json!({"api": api, "args": {"currentLineSpan": {"value": 2}}});
    let span = json!({"span": {"result": [null, two]}});
    let views = json!([label("One"), label("Two")]);
    let root = lazy(VERTICAL, json!([items(views, span, GRID)]));
    let spans: Vec<Vec<_>> = list(&root["children"])
        .iter()
        .map(|node| {
            let own = list(&node["style"]).iter();
            own.filter(|d| word(&d["property"]).starts_with("grid"))
                .map(|d| json!([d["property"], d["value"]["value"]]))
                .collect()
        })
        .collect();
    same!(spans, [[], [["gridColumnSpan", 2]]]);
}

// The pictures a Compose application makes of its own drawing: the recorded commands are those the
// converter makes now, and the Compose host drew each case the same way with the application's own
// calls and with the commands.
#[test]
fn the_recorded_bitmaps_are_converted_as_they_are_now() {
    let recorded = read("fixtures/native-drawing/compose-bitmaps.json");
    let module = "scripts/platforms/compose-drawing.mjs";
    let rows = batch(vec![
        json!([format!("{module}#CASES"), []]),
        json!([format!("{module}#converted"), []]),
        json!(["keys", [{"$reply": [0]}]]),
    ]);
    let names = |v: &V| -> Vec<String> { v.as_object().expect("cases").keys().cloned().collect() };
    let cases = &recorded["cases"];
    assert_eq!(names(cases), names(&rows[0]));
    // Both name the cases in the same order.
    let order: Vec<_> = list(&rows[2])
        .iter()
        .map(|name| format!("{name}:"))
        .collect();
    let order: Vec<_> = order.iter().map(String::as_str).collect();
    let recorded_text = text("fixtures/native-drawing/compose-bitmaps.json");
    says(&recorded_text.replace(": ", ":").into(), &order);
    for name in names(cases) {
        check(&cases[&name]["facts"], &rows[0][&name], &name);
        check(&cases[&name]["commands"], &rows[1][&name], &name);
        // The host drew the bitmap the same with its own calls and with the converted commands.
        same!(cases[&name]["differentPixels"], 0);
    }
}

fn every<'a>(node: &'a V, found: &mut Vec<&'a V>) {
    found.push(node);
    for child in list(&node["children"]) {
        every(child, found);
    }
}

/// The trees of measured Compose styles, by the name of the case.
fn style_trees(names: &[&str]) -> Vec<V> {
    let measured = read("rules/controls/measured/compose-styles.v1.json");
    let factory = "adapters/render-gpui/scripts/style-cases.mjs#factTree";
    let mut calls = vec![json!([factory, ["Compose"]])];
    for name in names {
        let case = &measured["cases"][format!("style.{name}")];
        assert!(!case.is_null(), "{name}");
        calls.push(json!(["invoke", [{"$reply": [0]}, case]]));
    }
    batch(calls).split_off(1)
}

/// The last value of a property on the first element that declares it.
fn value_of(tree: &V, property: &str) -> V {
    let mut nodes = vec![];
    every(tree, &mut nodes);
    let mut values = nodes.iter().map(|node| &last(node, property)["value"]);
    values.find(|v| known(v)).unwrap_or(&NULL).clone()
}

#[test]
fn every_fact_of_the_style_cases_is_converted() {
    let measured = read("rules/controls/measured/compose-styles.v1.json");
    let cases = measured["cases"].as_object().expect("cases");
    let names: Vec<_> = cases
        .keys()
        .map(|name| name.strip_prefix("style.").expect("a style case"))
        .collect();
    let mut open = vec![];
    for (name, tree) in names.iter().zip(style_trees(&names)) {
        assert!(tree.is_object(), "{name}");
        let mut nodes = vec![];
        every(&tree, &mut nodes);
        let rows = nodes.iter().flat_map(|node| list(&node["unresolvedStyle"]));
        open.extend(rows.map(|d| format!("{name}: {}", d["text"])));
    }
    assert!(open.is_empty(), "{open:?}");
}

#[test]
fn the_mode_of_a_line_height_is_composes_own() {
    for (name, mode) in [
        ("fixed", "fixed"),
        ("minimum", "minimum"),
        ("tight", "tight"),
        ("per_line", "per-line"),
    ] {
        let trees = style_trees(&[&format!("line_height_{name}_low")]);
        assert_eq!(value_of(&trees[0], "lineHeightMode")["value"], mode);
    }
}

#[test]
fn a_bullet_has_a_size_and_a_gap_of_its_own() {
    for tree in style_trees(&["bullets_default", "bullets_large"]) {
        for property in ["listMarkerSize", "listMarkerGap"] {
            assert!(known(&value_of(&tree, property)), "{property}");
        }
    }
}

#[test]
fn a_background_that_is_merged_is_one_outline() {
    let trees = style_trees(&["text_background_merged", "text_background_plain"]);
    for (tree, join) in trees.iter().zip(["merged", "separate"]) {
        assert_eq!(value_of(tree, "textBackgroundJoin")["value"], join);
    }
}

#[test]
fn the_two_synthesis_permissions_are_independent_for_the_same_regular_face() {
    for (variant, weight, style) in [
        ("none", "none", "none"),
        ("weight", "auto", "none"),
        ("style", "none", "auto"),
        ("all", "auto", "auto"),
    ] {
        let tree = style_trees(&[&format!("font_synthesis_{variant}")]).remove(0);
        same!(
            [
                "fontSynthesisWeight",
                "fontSynthesisStyle",
                "fontWeight",
                "fontStyle"
            ]
            .map(|property| value_of(&tree, property)["value"].take()),
            [weight, style, 900, "italic"]
        );
    }
}
