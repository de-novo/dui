//! Material style precedence and fallback colors.
use super::*;
fn material(mut rows: V) -> V {
    for row in rows.as_array_mut().expect("facts") {
        row[0] = json!(format!("material.{}", row[0].as_str().expect("path")))
    }
    rows
}
fn button(facts: V, brightness: &str) -> V {
    request(
        material(facts),
        material(json!([
            ["ColorScheme.brightness", brightness],
            ["ColorScheme.secondary", [98, 91, 113, 255]]
        ])),
    )
}
fn plain(facts: V) -> V {
    request(material(facts), json!([]))
}
#[test]
fn button_theme_and_explicit_fills() {
    let text = |mode: &str, brightness: &str| {
        button(json!([["MaterialButton.textTheme", mode]]), brightness)
    };
    let rows = run(vec![
        text("normal", "light"),
        text("normal", "dark"),
        text("accent", "light"),
        text("primary", "light"),
        button(
            json!([
                ["MaterialButton.textTheme", "primary"],
                ["MaterialButton.color", [10, 20, 60, 255]]
            ]),
            "light",
        ),
        button(
            json!([
                ["ButtonThemeData.textTheme", "accent"],
                ["ButtonBar.buttonTextTheme", "primary"]
            ]),
            "light",
        ),
        button(
            json!([
                ["MaterialButton.colorBrightness", "dark"],
                ["MaterialButton.textColor", [1, 2, 3, 255]]
            ]),
            "light",
        ),
        plain(json!([["MaterialButton.textTheme", "normal"]])),
    ]);
    let look = |i: usize| {
        values(
            &rows[i],
            "",
            &["color", "paddingStart", "borderTopLeftRadius"],
        )
    };
    assert_eq!(look(0), json!(["#000000dd", 16, 2]));
    assert_eq!(look(1), json!(["#ffffffff", 16, 2]));
    assert_eq!(look(2), json!(["#625b71ff", 16, 2]));
    for i in [3, 5] {
        assert_eq!(look(i), json!(["#000000ff", 24, 4]));
    }
    assert_eq!(look(4)[0], "#ffffffff");
    assert_eq!(look(6)[0], "#010203ff");
    assert!(reason(&rows[7]).contains("ColorScheme.brightness"));
}
#[test]
fn bar_room_and_menu_shadows() {
    let shadow = |height: i32| plain(json!([["DropdownButton.elevation", height]]));
    let rows = run(vec![
        plain(json!([["ButtonBar.layoutBehavior", "padded"]])),
        plain(json!([["ButtonBar.layoutBehavior", "constrained"]])),
        plain(
            json!([["ButtonBar.layoutBehavior","padded"],["ButtonBar.buttonPadding",{"left":dp(16),"right":dp(16)}]]),
        ),
        shadow(1),
        shadow(0),
        shadow(5),
    ]);
    for (row, expected) in rows.iter().zip([
        json!([8, 4, null]),
        json!([null, 4, 52]),
        json!([16, 8, null]),
    ]) {
        assert_eq!(
            values(row, "", &["paddingTop", "paddingStart", "minHeight"]),
            expected
        );
    }
    assert_eq!(
        values(&rows[3], "menu", &["boxShadow"])[0],
        "0px 2px 1px -1px #00000033, 0px 1px 1px 0px #00000024, 0px 1px 3px 0px #0000001f"
    );
    assert_eq!(values(&rows[4], "menu", &["boxShadow"])[0], "none");
    assert!(reason(&rows[5]).contains("height 5"));
}
#[test]
fn checkmark_contrast_indicator_and_elevation() {
    let check = |s: &str| plain(json!([["ChipThemeData.brightness", s]]));
    let line = |red: i32, adjust: bool| {
        request(
            material(json!([
                ["TabBar.automaticIndicatorColorAdjustment", adjust],
                ["TabBar.indicatorColor", [red, 20, 30, 255]]
            ])),
            material(json!([["Material.color", [10, 20, 30, 255]]])),
        )
    };
    let bar = |extra: V| {
        let mut facts = vec![json!(["SliverAppBar.forceElevated", true])];
        facts.extend_from_slice(extra.as_array().expect("extra"));
        request(
            material(json!(facts)),
            material(json!([[
                "ColorScheme.surfaceContainer",
                [243, 237, 247, 255]
            ]])),
        )
    };
    let rows = run(vec![
        check("light"),
        check("dark"),
        plain(json!([
            ["ChipThemeData.brightness", "dark"],
            ["ChipThemeData.checkmarkColor", [1, 2, 3, 255]]
        ])),
        line(10, true),
        line(10, false),
        line(200, true),
        bar(json!([])),
        bar(json!([["SliverAppBar.elevation",8,{"unit":"dp"}]])),
        bar(
            json!([["SliverAppBar.elevation",8,{"unit":"dp"}],["SliverAppBar.scrolledUnderElevation",6,{"unit":"dp"}]]),
        ),
        plain(json!([
            ["SliverAppBar.forceElevated", true],
            ["SliverAppBar.backgroundColor", [1, 2, 3, 255]]
        ])),
    ]);
    for (row, color) in rows.iter().zip(["#000000de", "#ffffffde", "#010203ff"]) {
        assert_eq!(values(row, "checkmark", &["color"])[0], color)
    }
    for (row, color) in rows[3..]
        .iter()
        .zip(["#ffffffff", "#0a141eff", "#c8141eff"])
    {
        assert_eq!(values(row, "indicator", &["background"])[0], color)
    }
    assert_eq!(
        values(&rows[6], "", &["elevation", "background"]),
        json!([3, "#f3edf7ff"])
    );
    assert_eq!(values(&rows[7], "", &["elevation"])[0], 8);
    assert_eq!(values(&rows[8], "", &["elevation"])[0], 6);
    assert_eq!(values(&rows[9], "", &["background"])[0], "#010203ff");
}
