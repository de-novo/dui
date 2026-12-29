//! Exercise Compose choices and defaults through the installed SDK converter.
use super::*;
fn request(facts: V, around: V) -> V {
    json!(["convertCase",[{"platform":"Compose","facts":facts,"around":around}]])
}
pub(super) fn dp(value: i32) -> V {
    json!({"value":value,"unit":"dp"})
}
pub(super) fn style<'a>(result: &'a V, on: &str, key: &str) -> Option<&'a V> {
    let part = result
        .as_array()
        .expect("parts")
        .iter()
        .find(|r| r["on"].as_str().unwrap_or_default() == on)?;
    part["style"]
        .as_array()
        .expect("style")
        .iter()
        .rfind(|r| r[0] == key)
        .map(|r| &r[1])
}
fn model<'a>(row: &'a V, key: &str) -> &'a V {
    style(row, "", key).expect("property")
}
pub(super) fn reason(row: &V) -> &str {
    row.as_array()
        .expect("parts")
        .iter()
        .find_map(|r| r["open"][0].as_str())
        .expect("missing reason")
}
#[test]
fn grid_room_and_directional_rail_insets() {
    let cells = |api: &str, args: V, width| {
        request(
            json!([["androidx.compose.foundation.lazy.grid.LazyGridDslKt.LazyVerticalGrid",{"columns":{"value":{"api":format!("androidx.compose.foundation.lazy.grid.GridCells.{api}"),"args":args}},"contentPadding.start":dp(20),"horizontalArrangement.space":dp(10)}]]),
            json!([["androidx.compose.ui.unit.Constraints.maxWidth", width]]),
        )
    };
    let adaptive = |width| cells("Adaptive", json!({"minSize":dp(100)}), width);
    let rail = |dir: &str| {
        request(
            json!([["androidx.compose.foundation.layout.WindowInsetsPaddingKt.windowInsetsPadding",{"api":"androidx.compose.material3.NavigationRailDefaults.windowInsets"},{"direction":dir}]]),
            json!([["androidx.compose.foundation.layout.WindowInsets.Companion.systemBars",{"top":dp(24),"bottom":dp(48)}],["androidx.compose.foundation.layout.WindowInsets.Companion.displayCutout",{"left":dp(30),"right":dp(12),"top":dp(32)}],["androidx.compose.ui.platform.CompositionLocalsKt.LocalLayoutDirection",dir]]),
        )
    };
    let rows = run(vec![
        adaptive(340),
        adaptive(339),
        adaptive(60),
        cells("FixedSize", json!({"size":dp(100)}), 80),
        rail("ltr"),
        rail("rtl"),
    ]);
    for (row, n) in rows.iter().zip([3, 2, 1]) {
        assert_eq!(
            model(row, "gridTemplateColumns")["tracks"]
                .as_array()
                .expect("tracks")
                .len(),
            n
        )
    }
    assert_eq!(
        model(&rows[3], "gridTemplateColumns")["tracks"],
        json!([dp(60)])
    );
    for (i, key, v) in [
        (4, "paddingStart", 30),
        (5, "paddingStart", 12),
        (4, "paddingTop", 32),
        (4, "paddingBottom", 48),
    ] {
        assert_eq!(model(&rows[i], key)["value"], v)
    }
    assert!(style(&rows[4], "", "paddingEnd").is_none())
}
#[test]
fn popup_clipping_blur_and_bias() {
    let layout = "androidx.compose.ui.layout.LayoutCoordinates.size";
    let api = "androidx.compose.ui.window.PopupPositionProvider.calculatePosition";
    let place = json!([api,{"result":{"x":300,"y":-20}}]);
    let blur = |enabled: bool| {
        request(
            json!([["androidx.compose.ui.window.DialogProperties.backgroundBlurRadius",20,{"unit":"dp"}]]),
            json!([[
                "android.view.WindowManager.isCrossWindowBlurEnabled",
                enabled
            ]]),
        )
    };
    let bias = |kind: &str, dir: &str| {
        request(
            json!([[format!("androidx.compose.ui.{kind}.align"),{"horizontalBias":{"value":-1},"verticalBias":{"value":0}},{"direction":dir}]]),
            json!([[layout,{"width":300,"height":200},{"on":"space"}],[layout,{"width":100,"height":40},{"on":"content"}]]),
        )
    };
    let rows = run(vec![
        request(
            json!([place]),
            json!([["androidx.compose.ui.platform.WindowInfo.containerSize",{"width":400,"height":800}],[layout,{"width":160,"height":120},{"on":"popup"}]]),
        ),
        request(
            json!([
                place,
                [
                    "androidx.compose.ui.window.PopupProperties.clippingEnabled",
                    false
                ]
            ]),
            json!([]),
        ),
        request(json!([place]), json!([])),
        request(json!([[api,{"class":"Mine"}]]), json!([])),
        blur(true),
        blur(false),
        bias("BiasAlignment", "ltr"),
        bias("BiasAlignment", "rtl"),
        bias("BiasAbsoluteAlignment", "rtl"),
    ]);
    for (row, (x, y)) in rows.iter().zip([(240, 0), (300, -20)]) {
        let pos = &model(row, "transform")["operations"][0]["translate"];
        assert_eq!(pos["x"]["value"], x);
        assert_eq!(pos["y"]["value"], y)
    }
    assert!(reason(&rows[2]).contains("containerSize"));
    assert!(reason(&rows[3]).contains("is code of the app"));
    assert_eq!(
        style(&rows[4], "window", "backdropBlur").expect("blur")["value"],
        11.547
    );
    assert_eq!(rows[5], json!([]));
    for (row, x) in rows[6..].iter().zip([0, 200, 0]) {
        assert_eq!(
            style(row, "content", "transform").expect("transform")["operations"][0]["translate"]["x"]
                ["value"],
            x
        )
    }
}
const M3: &str = "androidx.compose.material3.";
fn material(path: &str, value: V, around: V) -> V {
    request(json!([[format!("{M3}{path}"), value]]), around)
}
#[test]
fn chip_padding_search_width_and_touch_target() {
    let chip = |args: V| {
        request(
            json!([["androidx.compose.material3.InputChipDefaults.contentPadding",args,{"direction":"ltr"}]]),
            json!([]),
        )
    };
    let adaptive = "SearchBarWidth.Companion.adaptive";
    let search = |args: V, width| {
        material(
            adaptive,
            args,
            json!([["androidx.compose.foundation.layout.BoxWithConstraintsScope.maxWidth",width,{"unit":"dp"}]]),
        )
    };
    let least = json!([
        "androidx.compose.material3.InteractiveComponentSizeKt.minimumInteractiveComponentSize",
        true
    ]);
    let mut batch = vec![
        chip(json!({})),
        chip(json!({"hasLeadingIcon":true})),
        chip(json!({"hasAvatar":true,"hasLeadingIcon":true,"hasTrailingIcon":true})),
    ];
    batch.extend([200, 312, 500, 624, 900].map(|w| search(json!({}), w)));
    batch.extend([search(json!({"maxWidth":dp(400)}),900),material(adaptive,json!({}),json!([])),request(json!([least]),json!([])),request(json!([least]),json!([["androidx.compose.material3.InteractiveComponentSizeKt.LocalMinimumInteractiveComponentSize",40,{"unit":"dp"}]])),request(json!([least,["androidx.compose.material3.InteractiveComponentSizeKt.LocalMinimumInteractiveComponentEnforcement",false]]),json!([]))]);
    let rows = run(batch);
    for (row, (start, end)) in rows.iter().zip([(4, 4), (8, 4), (4, 8)]) {
        assert_eq!(model(row, "paddingStart")["value"], start);
        assert_eq!(model(row, "paddingEnd")["value"], end)
    }
    for (row, width) in rows[3..].iter().zip([200, 312, 312, 312, 450, 400]) {
        assert_eq!(model(row, "width")["value"], width)
    }
    assert!(reason(&rows[9]).contains("maxWidth"));
    assert_eq!(model(&rows[10], "minInteractiveSize")["value"], 48);
    assert_eq!(model(&rows[11], "minInteractiveSize")["value"], 40);
    assert!(style(&rows[12], "", "minInteractiveSize").is_none())
}
#[test]
fn field_indicator_and_focused_state_layer() {
    let focus = "androidx.compose.foundation.interaction.FocusInteraction.Focus";
    let indicator = "TextFieldDefaults.indicatorLine";
    let line = |args: V, on: bool| {
        material(
            indicator,
            args,
            json!([
                [
                    "androidx.compose.material3.ColorScheme.primary",
                    [103, 80, 164, 255]
                ],
                [
                    "androidx.compose.material3.ColorScheme.onSurfaceVariant",
                    [73, 69, 79, 255]
                ],
                [
                    "androidx.compose.material3.ColorScheme.onSurface",
                    [29, 27, 32, 255]
                ],
                [
                    "androidx.compose.material3.ColorScheme.error",
                    [179, 38, 30, 255]
                ],
                [focus, on]
            ]),
        )
    };
    let layer = |on: bool| {
        material(
            "RippleDefaults.ThemeConfiguration",
            json!(true),
            json!([
                [focus, on],
                [
                    "androidx.compose.material3.ContentColorKt.LocalContentColor",
                    [255, 255, 255, 255]
                ]
            ]),
        )
    };
    let rows = run(vec![
        line(json!({}), false),
        line(json!({}), true),
        line(json!({"isError":true,"focused":dp(3)}), true),
        line(json!({"enabled":false}), true),
        material(indicator, json!({}), json!([[focus, true]])),
        layer(true),
        layer(false),
    ]);
    for (row, (size, color)) in rows.iter().zip([
        (1, "49454fff"),
        (2, "6750a4ff"),
        (3, "b3261eff"),
        (1, "1d1b2061"),
    ]) {
        assert_eq!(
            model(row, "boxShadow")["value"],
            format!("inset 0px -{size}px 0px 0px #{color}")
        )
    }
    assert!(reason(&rows[4]).contains("primary color"));
    assert_eq!(
        style(&rows[5], "stateLayer", "background").expect("layer")["value"],
        "#ffffff1a"
    );
    assert!(style(&rows[6], "stateLayer", "background").is_none())
}
