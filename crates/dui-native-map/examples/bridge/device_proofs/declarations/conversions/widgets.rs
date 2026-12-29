use super::*;
fn first<'a>(list: &'a V, name: &str) -> &'a V {
    items(list)
        .iter()
        .find(|v| v["property"] == name)
        .expect("declaration")
}
fn short(row: &V) -> V {
    let mut out = json!({});
    for item in items(&row["style"]) {
        let v = &item["value"];
        let key = item["property"].as_str().expect("property");
        out[key] = if let Some(unit) = v["unit"].as_str() {
            json!(format!("{}{unit}", v["value"]))
        } else {
            v["value"].clone()
        };
    }
    out
}
#[test]
fn widget_settings_and_placement() {
    let replies = replay(&[
        // a scrollbar keeps its margins on top of its padding, along the edge it stands on
        (
            Widget,
            "Flutter",
            true,
            r##"[["widgets.RawScrollbar.scrollbarOrientation","right",null,{"direction":"ltr"}],["widgets.RawScrollbar.crossAxisMargin",3,"dp",{"direction":"ltr"}],["widgets.RawScrollbar.mainAxisMargin",4,"dp",{"direction":"ltr"}],["widgets.RawScrollbar.padding",{"top":10,"right":1,"bottom":20},null,{"direction":"ltr"}]]"##,
        ),
        (
            Widget,
            "Flutter",
            true,
            r##"[["widgets.RawScrollbar.scrollbarOrientation","right",null,{"direction":"rtl"}],["widgets.RawScrollbar.crossAxisMargin",3,"dp",{"direction":"rtl"}],["widgets.RawScrollbar.mainAxisMargin",4,"dp",{"direction":"rtl"}],["widgets.RawScrollbar.padding",{"top":10,"right":1,"bottom":20},null,{"direction":"rtl"}]]"##,
        ),
        (
            Widget,
            "Flutter",
            true,
            r##"[["widgets.RawScrollbar.scrollbarOrientation","right",null,{}],["widgets.RawScrollbar.crossAxisMargin",3,"dp",{}],["widgets.RawScrollbar.mainAxisMargin",4,"dp",{}],["widgets.RawScrollbar.padding",{"top":10,"right":1,"bottom":20},null,{}]]"##,
        ),
        (
            Widget,
            "Flutter",
            true,
            r##"[["widgets.RawScrollbar.crossAxisMargin",3,"dp",{"direction":"ltr"}],["widgets.RawScrollbar.mainAxisMargin",4,"dp",{"direction":"ltr"}],["widgets.RawScrollbar.padding",{"top":10,"right":1,"bottom":20},null,{"direction":"ltr"}]]"##,
        ),
        (
            Widget,
            "Flutter",
            true,
            r##"[["widgets.RawScrollbar.scrollbarOrientation","bottom",null,{}],["widgets.RawScrollbar.mainAxisMargin",4,"dp",{}]]"##,
        ),
        // quarter turns count clockwise from none to three
        (
            Widget,
            "Flutter",
            true,
            r##"[["widgets.RotatedBox.quarterTurns",0,null,{}]]"##,
        ),
        (
            Widget,
            "Flutter",
            true,
            r##"[["widgets.RotatedBox.quarterTurns",3,null,{}]]"##,
        ),
        (
            Widget,
            "Flutter",
            true,
            r##"[["widgets.RotatedBox.quarterTurns",5,null,{}]]"##,
        ),
        (
            Widget,
            "Flutter",
            true,
            r##"[["widgets.RotatedBox.quarterTurns",-1,null,{}]]"##,
        ),
        (
            Widget,
            "Flutter",
            true,
            r##"[["widgets.RotatedBox.quarterTurns",0.5,null,{}]]"##,
        ),
        // a stock lens looks above itself by the distance its widget adds
        (
            Widget,
            "Flutter",
            true,
            r##"[["widgets.RawMagnifier.focalPointOffset",{"dx":0,"dy":0},null,{}]]"##,
        ),
        (
            Widget,
            "Flutter",
            true,
            r##"[["material.Magnifier.additionalFocalPointOffset",{"dx":0,"dy":0},null,{}]]"##,
        ),
        (
            Widget,
            "Flutter",
            true,
            r##"[["cupertino.CupertinoMagnifier.additionalFocalPointOffset",{"dx":0,"dy":0},null,{}]]"##,
        ),
        // GTK ignores its low-level font settings while it sets the rendering up itself
        (
            Widget,
            "GTK",
            true,
            r##"[["Settings.gtk-xft-hintstyle","hintfull",null,{}],["Settings.gtk-xft-hinting",1,null,{}],["Settings.gtk-hint-font-metrics",true,null,{}]]"##,
        ),
        (
            Widget,
            "GTK",
            true,
            r##"[["Settings.gtk-xft-hintstyle","hintfull",null,{}],["Settings.gtk-xft-hinting",1,null,{}],["Settings.gtk-hint-font-metrics",true,null,{}],["Settings.gtk-font-rendering","automatic",null,{}]]"##,
        ),
        (
            Widget,
            "GTK",
            true,
            r##"[["Settings.gtk-xft-hintstyle","hintfull",null,{}],["Settings.gtk-xft-hinting",0,null,{}]]"##,
        ),
        // a GTK column has no baseline of its own unless it names a child
        (
            Widget,
            "GTK",
            true,
            r##"[["Box.baseline-child",-1,null,{}]]"##,
        ),
        (
            Widget,
            "GTK",
            true,
            r##"[["Box.baseline-child",-1,null,{}],["Orientable.orientation","vertical",null,{}]]"##,
        ),
        (
            Widget,
            "GTK",
            true,
            r##"[["Box.baseline-child",2,null,{}],["Orientable.orientation","vertical",null,{}]]"##,
        ),
        // GTK text settings that give the same picture give the same style
        (
            Widget,
            "GTK",
            true,
            r##"[["Settings.gtk-xft-hintstyle","hintmedium",null,{}]]"##,
        ),
        (
            Widget,
            "GTK",
            true,
            r##"[["Settings.gtk-xft-hintstyle","hintfull",null,{}]]"##,
        ),
        (
            Widget,
            "GTK",
            true,
            r##"[["TextTag.background-full-height",true,null,{}]]"##,
        ),
        (
            Widget,
            "GTK",
            true,
            r##"[["TextTag.background-full-height",false,null,{}]]"##,
        ),
        // the corner of the content puts the scrollbars on the opposite sides
        (
            Widget,
            "GTK",
            true,
            r##"[["ScrolledWindow.window-placement","top-left",null,{}]]"##,
        ),
        (
            Widget,
            "GTK",
            true,
            r##"[["ScrolledWindow.window-placement","bottom-left",null,{}]]"##,
        ),
        (
            Widget,
            "GTK",
            true,
            r##"[["ScrolledWindow.window-placement","top-right",null,{}]]"##,
        ),
        (
            Widget,
            "GTK",
            true,
            r##"[["ScrolledWindow.window-placement","bottom-right",null,{}]]"##,
        ),
        // rounding and text placement of the desktop toolkits and React Native
        (
            Widget,
            "WinUI",
            true,
            r##"[["UIElement.UseLayoutRounding",false,null,{}]]"##,
        ),
        (
            Widget,
            "Qt",
            true,
            r##"[["Item.layer.enabled",true,null,{}],["Item.layer.samples",4,null,{}]]"##,
        ),
        (
            Widget,
            "ReactNative",
            true,
            r##"[["TextStyle.textAlignVertical","bottom",null,{}]]"##,
        ),
    ]);
    // a scrollbar keeps its margins on top of its padding, along the edge it stands on
    let r = &replies[0..5];
    assert_eq!(
        short(&r[0]),
        json!({"scrollbarPlacement":"right","scrollbarInsetTop":"14dp","scrollbarInsetBottom":"24dp","scrollbarInsetEnd":"4dp"})
    );
    assert_eq!(
        short(&r[1]),
        json!({"scrollbarPlacement":"right","scrollbarInsetTop":"14dp","scrollbarInsetBottom":"24dp","scrollbarInsetStart":"4dp"})
    );
    assert!(
        r[2]["unresolvedStyle"][0]["reason"]
            .as_str()
            .expect("reason")
            .contains("orientation")
    );
    assert!(
        r[3]["unresolvedStyle"][0]["reason"]
            .as_str()
            .expect("reason")
            .contains("orientation")
    );
    assert_eq!(
        short(&r[4]),
        json!({"scrollbarPlacement":"bottom","scrollbarInsetBottom":"0dp","scrollbarInsetStart":"4dp","scrollbarInsetEnd":"4dp"})
    );
    // quarter turns count clockwise from none to three
    let r = &replies[5..10];
    assert_eq!(
        json!([
            short(&r[0])["layoutQuarterTurns"],
            short(&r[1])["layoutQuarterTurns"],
            short(&r[2])["layoutQuarterTurns"],
            short(&r[3])["layoutQuarterTurns"]
        ]),
        json!([0, 3, 1, 3])
    );
    assert!(short(&r[4]).get("layoutQuarterTurns").is_none());
    // a stock lens looks above itself by the distance its widget adds
    let r = &replies[10..13];
    assert_eq!(short(&r[0])["lensFocusOffsetY"], "0dp");
    assert_eq!(short(&r[1])["lensFocusOffsetY"], "40.95dp");
    assert_eq!(short(&r[2])["lensFocusOffsetY"], "49.75dp");
    // GTK ignores its low-level font settings while it sets the rendering up itself
    let r = &replies[13..16];
    assert_eq!(
        short(&r[0]),
        json!({"glyphHinting":"full","glyphPlacement":"pixel","glyphAdvanceRounding":"whole","fontMetricsRounding":"whole"})
    );
    assert_eq!(
        last(&r[1]["style"], "glyphHinting")["value"]["value"],
        "slight"
    );
    assert_eq!(
        last(&r[2]["style"], "glyphHinting")["value"]["value"],
        "none"
    );
    // a GTK column has no baseline of its own unless it names a child
    let r = &replies[16..19];
    assert_eq!(
        json!([
            first(&r[0]["style"], "baselineChild")["value"]["value"],
            first(&r[1]["style"], "baselineChild")["value"]["value"],
            first(&r[2]["style"], "baselineChild")["value"]["value"]
        ]),
        json!(["auto", "none", 2])
    );
    // GTK text settings that give the same picture give the same style
    let r = &replies[19..23];
    assert_eq!(
        json!([short(&r[0])["glyphHinting"], short(&r[1])["glyphHinting"]]),
        json!(["full", "full"])
    );
    assert_eq!(
        json!([
            short(&r[2])["textBackgroundHeight"],
            short(&r[3])["textBackgroundHeight"]
        ]),
        json!(["line", "line"])
    );
    // the corner of the content puts the scrollbars on the opposite sides
    let r = &replies[23..27];
    assert_eq!(
        json!([
            short(&r[0])["scrollbarPlacement"],
            short(&r[1])["scrollbarPlacement"],
            short(&r[2])["scrollbarPlacement"],
            short(&r[3])["scrollbarPlacement"]
        ]),
        json!(["right bottom", "right top", "left bottom", "left top"])
    );
    // rounding and text placement of the desktop toolkits and React Native
    let r = &replies[27..30];
    assert_eq!(short(&r[0]), json!({"pixelSnapping":"none"}));
    assert_eq!(
        short(&r[1]),
        json!({"opacityCompositing":"bounded-group","edgeRendering":"auto"})
    );
    assert_eq!(short(&r[2]), json!({"alignContent":"end"}));
}
