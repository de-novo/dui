//! Style inputs of Flutter controls reach the parts that show them.
use super::*;

fn icon() -> V {
    json!({"type":"widgets.Icon","arguments":{"icon":"Icons.add"}})
}
fn large_red() -> V {
    json!({"color":{"value":RED},"fontSize":dp(20)})
}

#[test]
fn a_color_for_the_whole_slider_reaches_its_parts_and_one_for_a_part_is_stronger() {
    let slider = |inputs| built("Slider", json!({"value":0.5,"onChanged":true}), inputs);
    let rows = run(vec![
        slider(json!([["Slider.activeColor", RED]])),
        slider(json!([
            ["Slider.thumbColor", BLUE],
            ["Slider.activeColor", RED]
        ])),
        slider(json!([
            ["Slider.activeColor", RED],
            ["SliderThemeData.thumbColor", BLUE]
        ])),
        built(
            "Slider",
            json!({"value":0.5,"onChanged":null}),
            json!([
                ["Slider.activeColor", RED],
                ["SliderThemeData.disabledThumbColor", BLUE]
            ]),
        ),
    ]);
    assert_eq!(
        last(value(&rows[0])),
        json!({"active-track":"#ff0000ff","tick":"#ff0000ff","thumb":"#ff0000ff",
            "value-label":"#ff0000ff","state-layer":"#ff00001f"})
    );
    assert_eq!(last(value(&rows[1]))["thumb"], "#0000ffff");
    assert_eq!(last(value(&rows[2]))["thumb"], "#ff0000ff");
    assert_eq!(last(value(&rows[3])), json!({"thumb":"#0000ffff"}));
}

#[test]
fn a_list_row_hands_the_colors_of_its_switch_to_the_switch() {
    let rows = run(vec![built(
        "SwitchListTile",
        json!({"value":true,"onChanged":true,"title":"A"}),
        json!([
            ["SwitchListTile.activeTrackColor", RED],
            ["ListTileThemeData.textColor", BLUE]
        ]),
    )]);
    let row = value(&rows[0]);
    assert_eq!(last(row)["title"], "#0000ffff");
    assert_eq!(member(&last(row), "track"), undefined());
    let inner = list(&row["children"])
        .iter()
        .find(|child| child["control"]["kind"] == "switch")
        .expect("the switch of the row");
    assert_eq!(said(inner), ["track background #ff0000ff"]);
}

#[test]
fn a_chosen_list_tile_takes_the_color_for_that_alone_and_one_that_is_off_takes_none() {
    let colors = |states: V, inputs| {
        let mut given = json!({"leading":icon(),"title":"A"});
        for (name, state) in states.as_object().expect("states") {
            given[name] = state.clone();
        }
        built("ListTile", given, inputs)
    };
    let given = json!([
        ["ListTile.selectedColor", RED],
        ["ListTile.iconColor", BLUE],
        ["ListTile.textColor", BLUE]
    ]);
    let rows = run(vec![
        colors(json!({}), given.clone()),
        colors(json!({"selected":true}), given.clone()),
        colors(json!({"enabled":false}), given.clone()),
        // The theme comes after both inputs of the tile.
        colors(
            json!({"selected":true}),
            json!([given[0], ["ListTileThemeData.selectedColor", BLUE]]),
        ),
    ]);
    assert_eq!(
        last(value(&rows[0])),
        json!({"title":"#0000ffff","supporting-text":"#0000ffff","leading":"#0000ffff",
            "trailing":"#0000ffff","arrow":"#0000ffff"})
    );
    assert_eq!(
        last(value(&rows[1])),
        json!({"title":"#ff0000ff","supporting-text":"#ff0000ff","leading":"#ff0000ff",
            "trailing":"#ff0000ff"})
    );
    assert_eq!(last(value(&rows[2])), json!({}));
    assert_eq!(last(value(&rows[3]))["title"], "#ff0000ff");
}

#[test]
fn a_chosen_list_tile_keeps_the_size_of_its_title_style_and_not_the_color() {
    let title = |given| {
        let inputs = json!([["ListTile.titleTextStyle", large_red()]]);
        built("ListTile", given, inputs)
    };
    let rows = run(vec![
        title(json!({"title":"A"})),
        title(json!({"title":"A","selected":true})),
    ]);
    assert_eq!(
        said(value(&rows[0])),
        ["title fontWeight 400 letterSpacing 0 lineHeight normal color #ff0000ff fontSize 20"]
    );
    assert_eq!(
        said(value(&rows[1])),
        ["title fontWeight 400 letterSpacing 0 lineHeight normal fontSize 20"]
    );
}

#[test]
fn a_text_style_that_replaces_the_one_of_the_look_keeps_nothing_of_it() {
    let bold = json!({"fontWeight":{"value":700}});
    let chip = |path: &str| built("Chip", json!({"label":"A"}), json!([[path, bold]]));
    let decoration = json!({"type":"material.InputDecoration","arguments":{"prefixText":"$"}});
    let rows = run(vec![
        built(
            "ListTile",
            json!({"title":"A"}),
            json!([["ListTile.titleTextStyle", bold]]),
        ),
        // One of a chip itself changes that of its theme, which takes the place
        // of the one of the look.
        chip("Chip.labelStyle"),
        chip("ChipThemeData.labelStyle"),
        built(
            "TextField",
            json!({"decoration":decoration}),
            json!([["InputDecoration.prefixStyle", bold]]),
        ),
    ]);
    assert_eq!(
        said(value(&rows[0])),
        ["title fontSize 14 letterSpacing 0 lineHeight normal fontWeight 700"]
    );
    assert_eq!(said(value(&rows[1])), ["label fontWeight 700"]);
    assert_eq!(
        said(value(&rows[2])),
        ["label fontSize 14 letterSpacing 0 lineHeight normal fontWeight 700"]
    );
    assert_eq!(
        said(value(&rows[3])),
        ["prefix fontSize 14 letterSpacing 0.25 lineHeight 1.43 fontWeight 700"]
    );
}

#[test]
fn the_text_style_of_a_button_reaches_its_label_whose_color_the_button_decides() {
    let rows = run(vec![built(
        "TextButton",
        json!({"child":"A","onPressed":true}),
        json!([["ButtonStyle.textStyle", large_red()]]),
    )]);
    let button = value(&rows[0]);
    assert_eq!(
        said(button),
        ["label fontWeight 400 letterSpacing 0 lineHeight normal fontSize 20"]
    );
    assert_eq!(member(button, "style"), undefined());
}

#[test]
fn the_outline_of_a_switch_is_that_of_its_track_one_dp_inside_of_its_edge() {
    let rows = run(vec![built(
        "Switch",
        json!({"value":false,"onChanged":true}),
        json!([
            ["Switch.trackOutlineColor", RED],
            ["Switch.trackOutlineWidth", dp(4)]
        ]),
    )]);
    assert_eq!(
        said(value(&rows[0])),
        [
            "track outlineColor #ff0000ff outlineStyle solid",
            "track outlineWidth 4 outlineOffset -3"
        ]
    );
}

#[test]
fn a_color_of_icons_does_not_reach_a_text_in_the_same_place() {
    let row = |leading: V| {
        built(
            "ListTile",
            json!({"leading":leading,"title":"A"}),
            json!([["ListTile.iconColor", RED]]),
        )
    };
    let rows = run(vec![row(json!("B")), row(icon())]);
    let names = |row: &V| -> Vec<String> {
        let parts = optional(&value(row)["control"], "parts");
        last_in_order(&parts)
            .into_iter()
            .map(|(name, _)| name)
            .collect()
    };
    assert_eq!(names(&rows[0]), ["arrow"]);
    assert_eq!(names(&rows[1]), ["leading", "arrow"]);
}

#[test]
fn an_item_gets_the_style_of_its_own_state_from_the_control_around_it() {
    let bar = |pressed: V, inputs| {
        built(
            "ToggleButtons",
            json!({"isSelected":[true,false],"onPressed":pressed,"children":["A","B"]}),
            inputs,
        )
    };
    let rows = run(vec![
        bar(
            json!(true),
            json!([
                ["ToggleButtonsThemeData.selectedColor", RED],
                ["ToggleButtons.color", BLUE]
            ]),
        ),
        bar(
            V::Null,
            json!([
                ["ToggleButtons.selectedColor", RED],
                ["ToggleButtons.disabledColor", BLUE]
            ]),
        ),
    ]);
    let items =
        |row: &V| -> Vec<Vec<String>> { list(&value(row)["children"]).iter().map(said).collect() };
    assert_eq!(said(value(&rows[0])), [""; 0]);
    assert_eq!(
        items(&rows[0]),
        [["item color #ff0000ff"], ["item color #0000ffff"]]
    );
    assert_eq!(
        items(&rows[1]),
        [["item color #0000ffff"], ["item color #0000ffff"]]
    );
}

#[test]
fn a_value_for_the_items_of_a_control_that_cannot_be_read_is_reported_once() {
    let item = |label| json!({"type":"material.NavigationDestination","arguments":{"label":label}});
    let rows = run(vec![built(
        "NavigationBar",
        json!({"selectedIndex":0,"destinations":[item("A"), item("B")]}),
        json!([["NavigationBar.indicatorShape", {"type":"Odd"}]]),
    )]);
    assert_eq!(
        each(&value(&rows[0])["unresolvedStyle"], "reason"),
        json!(["Unresolved native style value or unit"])
    );
}

#[test]
fn a_name_without_a_part_in_the_model_is_reported() {
    let rows = run(vec![built(
        "PopupMenuButton",
        json!({}),
        json!([
            ["PopupMenuButton.color", RED],
            ["PopupMenuButton.iconColor", BLUE]
        ]),
    )]);
    let button = value(&rows[0]);
    assert_eq!(said(button), ["icon color #0000ffff"]);
    assert_eq!(
        each(&button["unresolvedStyle"], "reason"),
        json!(["The background of menu of material.PopupMenuButton has no place in the model"])
    );
}
