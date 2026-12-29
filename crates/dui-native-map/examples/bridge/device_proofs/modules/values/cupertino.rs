//! The colors of Cupertino themes, also next to and inside Material ones.
use super::themes::{app, data, shown, widget};
use super::*;

fn cupertino(kind: &str, given: V) -> V {
    json!({"type":format!("cupertino.{kind}"),"arguments":given})
}
fn theme_data(given: V) -> V {
    cupertino("CupertinoThemeData", given)
}
fn slider() -> V {
    cupertino("CupertinoSlider", json!({"value":0.5}))
}
fn inside(theme: V, child: V) -> V {
    cupertino(
        "CupertinoApp",
        json!({"theme":theme_data(theme),"home":child}),
    )
}
fn green() -> V {
    json!({"primaryColor":"#2e7d32"})
}
/// Whether some open reason names this argument.
fn names(open: &[String], argument: &str) -> bool {
    open.iter().any(|reason| reason.contains(argument))
}

#[test]
fn a_cupertino_widget_has_the_colors_of_the_theme_around_it() {
    let dynamic = cupertino(
        "CupertinoDynamicColor.withBrightness",
        json!({"color":"#112233","darkColor":"#445566"}),
    );
    let nested = |data: V| {
        let theme = cupertino("CupertinoTheme", json!({"data":data,"child":slider()}));
        inside(green(), theme)
    };
    let found = shown(vec![
        cupertino("CupertinoApp", json!({"home":slider()})),
        inside(green(), slider()),
        inside(
            json!({"primaryColor":"CupertinoColors.activeGreen"}),
            slider(),
        ),
        inside(
            json!({"brightness":"Brightness.dark","primaryColor":dynamic}),
            slider(),
        ),
        nested(theme_data(json!({}))),
        nested(cupertino(
            "CupertinoThemeData.copyWith",
            json!({"barBackgroundColor":"#ffffff"}),
        )),
    ]);
    let first = |at: usize| found[at].first();
    assert!(absent(first(0), "colors"));
    assert!(absent(first(0), "scheme"));
    assert_eq!(
        first(1)["colors"],
        json!({"tint":{"light":"#2e7d32","dark":"#2e7d32"}})
    );
    assert!(absent(first(1), "scheme"));
    assert!(found[1].open.is_empty(), "{:?}", found[1].open);
    // A named color of iOS is another one in each scheme.
    assert_eq!(
        first(2)["colors"]["tint"],
        json!({"light":"#34c759","dark":"#30d158"})
    );
    assert_eq!(first(3)["scheme"], "dark");
    assert_eq!(first(3)["colors"]["tint"], json!({"dark":"#445566"}));
    // The nearest theme counts, and one without a color goes back to the usual one.
    assert!(absent(first(4), "colors"));
    assert_eq!(first(5)["colors"]["tint"]["light"], "#2e7d32");
}

#[test]
fn what_a_theme_says_that_cannot_be_read_stays_open() {
    let text = cupertino("CupertinoTextThemeData", json!({}));
    let theme = json!({"primaryColor":"someColor()","textTheme":text});
    let found = shown(vec![inside(theme, slider())]);
    assert!(absent(found[0].first(), "colors"));
    let open = &found[0].open;
    assert!(
        names(open, "primaryColor") && names(open, "textTheme"),
        "{open:?}"
    );
}

#[test]
fn a_cupertino_widget_in_a_material_app_takes_the_colors_of_that_app() {
    let theme = |more: V| {
        let scheme = widget("ColorScheme.dark", json!({"primary":"#80ff80"}));
        data(merged(json!({ "colorScheme": scheme }), more))
    };
    let own = theme_data(json!({"primaryColor":"#aa0000"}));
    let second = widget("Theme", json!({"data":data(json!({})),"child":slider()}));
    let unread = data(json!({"colorScheme":widget("ColorScheme.of", json!({}))}));
    let found = shown(vec![
        // api.flutter.dev MaterialBasedCupertinoThemeData: what the override
        // leaves out comes from the ThemeData.
        app(json!({}), slider()),
        app(json!({"theme":theme(json!({}))}), slider()),
        app(
            json!({"theme":theme(json!({"cupertinoOverrideTheme":own}))}),
            slider(),
        ),
        // A second Theme keeps the Cupertino theme that is around it.
        app(json!({"theme":theme(json!({}))}), second),
        // A scheme that cannot be read is no reason to take the usual one.
        app(json!({ "theme": unread }), slider()),
    ]);
    let tint = |at: usize| &found[at].first()["colors"]["tint"];
    assert_eq!(tint(0), &json!({"light":"#6750a4"}));
    assert_eq!(tint(1), &json!({"dark":"#80ff80"}));
    assert_eq!(tint(2), &json!({"dark":"#aa0000"}));
    assert!(found[2].open.is_empty(), "{:?}", found[2].open);
    assert_eq!(tint(3), &json!({"dark":"#80ff80"}));
    assert!(absent(found[4].first(), "colors"));
}

#[test]
fn a_material_widget_in_a_cupertino_app_takes_its_colors_from_the_primary_color() {
    let button = || widget("FilledButton", json!({"child":"Go"}));
    let scheme = widget("ColorScheme.light", json!({"primary":"#c00000"}));
    let themed = widget(
        "Theme",
        json!({"data":data(json!({"colorScheme":scheme})),"child":button()}),
    );
    let found = shown(vec![inside(green(), button()), inside(green(), themed)]);
    let first = found[0].first();
    assert_eq!(first["scheme"], "light");
    assert_eq!(first["colors"]["primary"], json!({"light":"#2e7d32"}));
    assert_eq!(first["colors"]["onPrimary"], json!({"light":"#ffffff"}));
    assert_eq!(
        found[1].first()["colors"]["primary"],
        json!({"light":"#c00000"})
    );
}

#[test]
fn a_cupertino_switch_is_green_unless_it_or_its_theme_asks_for_the_primary_color() {
    let at = |given: V, theme: V| {
        let flip = cupertino("CupertinoSwitch", merged(json!({"value":true}), given));
        inside(merged(green(), theme), flip)
    };
    let all = json!({"applyThemeToAll":true});
    let found = shown(vec![
        at(json!({}), json!({})),
        at(json!({"applyTheme":true}), json!({})),
        at(json!({}), all.clone()),
        at(json!({"applyTheme":false}), all),
    ]);
    assert!(absent(found[0].first(), "variant"));
    assert_eq!(found[1].first()["variant"], "themed");
    assert_eq!(found[2].first()["variant"], "themed");
    assert!(absent(found[3].first(), "variant"));
}

#[test]
fn an_adaptive_widget_is_the_cupertino_one_where_the_theme_names_an_apple_platform() {
    let on =
        |platform: &str, home: V| app(json!({"theme":data(json!({"platform":platform}))}), home);
    let radio = widget(
        "Radio.adaptive",
        json!({"value":1,"groupValue":1,"useCupertinoCheckmarkStyle":true}),
    );
    let flip = widget(
        "Switch.adaptive",
        json!({"value":true,"applyCupertinoTheme":true}),
    );
    let tile = widget(
        "SwitchListTile.adaptive",
        json!({"title":"Wi-Fi","value":true,"applyCupertinoTheme":true}),
    );
    let found = shown(vec![
        on("TargetPlatform.iOS", radio.clone()),
        on("TargetPlatform.android", radio.clone()),
        app(json!({}), radio),
        on("TargetPlatform.macOS", flip),
        on("TargetPlatform.iOS", tile),
    ]);
    assert_eq!(found[0].first()["look"], "cupertino");
    assert_eq!(found[0].first()["variant"], "checkmark");
    assert_eq!(found[1].first()["look"], "flutter");
    assert!(absent(found[1].first(), "variant"));
    // Without a platform nobody knows which of the two it is.
    assert!(names(&found[2].open, "useCupertinoCheckmarkStyle"));
    assert_eq!(found[3].first()["variant"], "themed");
    assert_eq!(
        found[3].first()["colors"]["tint"],
        json!({"light":"#6750a4"})
    );
    for at in [0, 1, 3] {
        assert!(found[at].open.is_empty(), "{:?}", found[at].open);
    }
    let [row, switch] = &found[4].controls[..] else {
        panic!("a row and a switch, not {:?}", found[4].controls);
    };
    assert_eq!(
        (&row["look"], &row["kind"]),
        (&json!("flutter"), &json!("list-row"))
    );
    assert!(absent(row, "variant"));
    assert_eq!(
        (&switch["look"], &switch["kind"], &switch["variant"]),
        (&json!("cupertino"), &json!("switch"), &json!("themed"))
    );
}
