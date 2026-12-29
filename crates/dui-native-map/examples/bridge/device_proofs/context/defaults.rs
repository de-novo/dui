//! Placement, density, layers and animated values at the recorded instant.
use super::*;
fn size(w: i32, h: i32) -> V {
    json!({"width":dp(w),"height":dp(h)})
}
#[test]
fn tooltip_avoids_edges_and_requires_a_target() {
    let tooltip = |x, y, width, above: bool| {
        let mut facts = vec![
            json!([
                "widgets.TooltipPositionContext.tooltipSize",
                size(width, 32)
            ]),
            json!(["widgets.TooltipPositionContext.overlaySize", size(400, 800)]),
            json!(["widgets.TooltipPositionContext.verticalOffset", dp(24)]),
        ];
        if x > 0 {
            facts.insert(
                0,
                json!(["widgets.TooltipPositionContext.target",{"dx":x,"dy":y}]),
            )
        }
        if above {
            facts.push(json!(["widgets.TooltipPositionContext.preferBelow", false]))
        }
        request(json!(facts), json!([]))
    };
    let rows = run(vec![
        tooltip(200, 300, 80, false),
        tooltip(200, 300, 80, true),
        tooltip(20, 780, 80, false),
        tooltip(390, 20, 80, true),
        tooltip(200, 300, 396, false),
        tooltip(0, 0, 80, false),
    ]);
    for (row, expected) in rows
        .iter()
        .zip([[160, 324], [160, 244], [10, 724], [310, 44], [2, 324]])
    {
        assert_eq!(values(row, "", &["left", "top"]), json!(expected));
    }
    assert!(reason(&rows[5]).contains("target"));
}
#[test]
fn magnifier_and_directional_accessory_stay_inside_bounds() {
    let glass = |x: i32| {
        request(
            json!([[
                "cupertino.CupertinoTextMagnifier.horizontalScreenEdgePadding",
                dp(16)
            ]]),
            json!([["widgets.MagnifierInfo.globalGesturePosition",{"dx":x,"dy":1}],["widgets.MediaQueryData.size",size(390,844)]]),
        )
    };
    let menu = |start: f64, direction: &str| {
        request(
            json!([["cupertino.CupertinoMenuItem.leadingMidpointAlignment",{"start":start,"y":0},{"direction":direction}]]),
            json!([
                ["rendering.RenderBox.size@leading", size(40, 44)],
                ["rendering.RenderBox.size@leading/content", size(16, 16)]
            ]),
        )
    };
    let rows = run(vec![
        glass(20),
        glass(200),
        glass(380),
        menu(0.5, "ltr"),
        menu(0.5, "rtl"),
        menu(1.0, "ltr"),
    ]);
    for (row, expected) in rows.iter().zip([16, 160, 294]) {
        assert_eq!(values(row, "", &["left"])[0], expected)
    }
    for (row, expected) in rows[3..].iter().zip([22, 2, 24]) {
        assert_eq!(values(row, "leading/content", &["left"])[0], expected)
    }
}
#[test]
fn density_and_blend_layer_defaults() {
    let button = |name: &str, h: i32, v: i32| {
        request(
            json!([[format!("material.{name}.padding"),{"left":dp(6),"right":dp(6),"top":dp(6),"bottom":dp(6)}],[format!("material.{name}.visualDensity"),{"horizontal":h,"vertical":v}]]),
            json!([]),
        )
    };
    let blend = |mode: &str| {
        request(
            json!([["widgets.BackdropFilter.filter",{"sigmaX":dp(4),"sigmaY":dp(4)}],["widgets.BackdropFilter.blendMode",mode]]),
            json!([]),
        )
    };
    let rows = run(vec![
        button("RawMaterialButton", 0, 0),
        button("RawMaterialButton", 1, -2),
        button("MenuStyle", -2, -2),
        request(
            json!([["material.RawMaterialButton.visualDensity",{"horizontal":1}]]),
            json!([]),
        ),
        blend("colorDodge"),
        blend("srcOver"),
        blend("other"),
    ]);
    for (row, expected) in rows
        .iter()
        .zip([[88, 36, 6, 6], [92, 28, 10, 0], [0, 0, 6, 6]])
    {
        assert_eq!(
            values(
                row,
                "",
                &["minWidth", "minHeight", "paddingStart", "paddingTop"]
            ),
            json!(expected)
        );
    }
    assert!(reason(&rows[3]).contains("padding"));
    assert_eq!(values(&rows[4], "filter", &["blendMode"])[0], "color-dodge");
    assert!(style(&rows[4], "", "backdropBlur").is_none());
    assert_eq!(values(&rows[5], "", &["backdropBlur"])[0], 4);
    assert!(reason(&rows[6]).contains("No blend mode"));
}
#[test]
fn tweens_and_installed_font_order() {
    let tween = |name: &str, begin: V, end: V, share: Option<f64>| {
        request(
            json!([[name,{"api":"animation.Tween","args":{"begin":begin,"end":end}}]]),
            share.map_or(json!([]), |s| json!([["animation.Animation.value", s]])),
        )
    };
    let opacity = |share| tween("widgets.Opacity.opacity", json!(0.2), json!(1), Some(share));
    let family = |fonts: V| {
        request(
            json!([["widgets.Text.strutStyle",{"fontFamily":"Lato","fontFamilyFallback":["Roboto","Noto Sans"]}]]),
            json!([["font.families", fonts]]),
        )
    };
    let rows = run(vec![
        opacity(0.),
        opacity(0.5),
        opacity(1.),
        tween("widgets.Opacity.opacity", json!(0), json!(1), None),
        tween(
            "painting.BoxDecoration.color",
            json!([0, 0, 0, 255]),
            json!([200, 100, 0, 255]),
            Some(0.5),
        ),
        family(json!(["Noto Sans", "Roboto"])),
        family(json!(["Lato"])),
        family(json!([])),
    ]);
    for (row, expected) in rows.iter().zip([0.2, 0.6, 1.]) {
        assert_eq!(values(row, "", &["opacity"])[0].as_f64(), Some(expected))
    }
    assert!(reason(&rows[3]).contains("Animation.value"));
    assert_eq!(values(&rows[4], "", &["background"])[0], "#643200ff");
    for (row, name) in rows[5..]
        .iter()
        .zip(["\"Roboto\"", "\"Lato\"", "system-ui"])
    {
        assert_eq!(values(row, "", &["lineStrutFontFamily"])[0], name)
    }
}
