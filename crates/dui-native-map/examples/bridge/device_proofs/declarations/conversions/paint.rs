use super::*;
fn kinds(list: &V) -> V {
    items(list).iter().map(|x| x["kind"].clone()).collect()
}
fn layers(list: &V) -> V {
    items(list)
        .iter()
        .map(|x| json!([x["repeat"]["x"], x["clip"]]))
        .collect()
}
fn keys(value: &V) -> V {
    json!(
        value
            .as_object()
            .expect("operation")
            .keys()
            .collect::<Vec<_>>()
    )
}
fn operations(list: &V) -> V {
    items(list).iter().map(|x| keys(x)[0].clone()).collect()
}
#[test]
fn paint_and_transforms() {
    let replies = replay(&[
        // shadow lists keep their paint order and blur unit
        (
            Resolved,
            "GPUI",
            false,
            r##"[["Style.box_shadow",[{"x":0,"y":1,"blur":2,"spread":0,"color":[255,0,0,255]},{"x":0,"y":3,"blur":4,"spread":1,"color":[0,0,0,255]}]]]"##,
        ),
        (
            Resolved,
            "Flutter",
            false,
            r##"[["painting.ShapeDecoration.shadows",[{"x":0,"y":1,"blur":2,"spread":0,"color":[255,0,0,255]}]]]"##,
        ),
        (
            Resolved,
            "ReactNative",
            true,
            r##"[["ViewStyle.boxShadow",[{"x":0,"y":1,"blur":2,"spread":0,"color":[255,0,0,255]}]]]"##,
        ),
        // font axes and features of several inputs form one value
        (
            Resolved,
            "Flutter",
            false,
            r##"[["widgets.Icon.fill",1],["widgets.Icon.grade",200]]"##,
        ),
        (
            Resolved,
            "GTK",
            false,
            r##"[["Gtk.font-stretch","condensed"]]"##,
        ),
        (
            Resolved,
            "ReactNative",
            true,
            r##"[["TextStyle.fontVariant",["tabular-nums"]]]"##,
        ),
        (Open, "GTK", false, r##"[["Gtk.font-stretch","narrow"]]"##),
        // separate decoration switches draw one set of lines
        (
            Resolved,
            "GTK",
            false,
            r##"[["TextTag.underline","single"],["TextTag.strikethrough",true]]"##,
        ),
        (
            Resolved,
            "GPUI",
            false,
            r##"[["TextStyle.underline",{"thickness":{"value":1,"unit":"px"},"color":[255,0,0,255],"wavy":true}]]"##,
        ),
        // filters keep their order, and only matrices that are filter functions convert
        (
            Resolved,
            "Flutter",
            false,
            r##"[["widgets.ColorFiltered.colorFilter",{"matrix":[-1,0,0,0,255,0,-1,0,0,255,0,0,-1,0,255,0,0,0,1,0]}]]"##,
        ),
        (
            Resolved,
            "Flutter",
            false,
            r##"[["widgets.ColorFiltered.colorFilter",{"matrix":[0.2126,0.7152,0.0722,0,0,0.2126,0.7152,0.0722,0,0,0.2126,0.7152,0.0722,0,0,0,0,0,1,0]}]]"##,
        ),
        (
            Resolved,
            "Flutter",
            false,
            r##"[["widgets.ColorFiltered.colorFilter",{"matrix":[2,0,0,0,0,0,2,0,0,0,0,0,2,0,0,0,0,0,1,0]}]]"##,
        ),
        (
            Open,
            "Flutter",
            false,
            r##"[["widgets.ColorFiltered.colorFilter",{"matrix":[0,1,0,0,0,1,0,0,0,0,0,0,1,0,0,0,0,0,1,0]}]]"##,
        ),
        (
            Resolved,
            "Flutter",
            false,
            r##"[["widgets.ColorFiltered.colorFilter",{"sigmaX":3,"sigmaY":3}]]"##,
        ),
        (
            Open,
            "Flutter",
            false,
            r##"[["widgets.ImageFiltered.imageFilter",{"sigmaX":3,"sigmaY":3,"tileMode":"mirror"}]]"##,
        ),
        (
            Open,
            "Flutter",
            false,
            r##"[["widgets.ImageFiltered.imageFilter",{"sigmaX":3,"sigmaY":1}]]"##,
        ),
        (
            Resolved,
            "ReactNative",
            true,
            r##"[["ViewStyle.filter",[{"brightness":0.5},{"hueRotate":{"value":90,"unit":"deg"}}]]]"##,
        ),
        // a GTK icon casts its shadow before its filter applies
        (
            Raw,
            "GTK",
            false,
            r##"[["Gtk.-gtk-icon-filter",[{"opacity":0.5}]],["Gtk.-gtk-icon-shadow",[{"x":{"value":0,"unit":"px"},"y":{"value":1,"unit":"px"},"blur":{"value":2,"unit":"px"},"color":[255,0,0,255]}]]]"##,
        ),
        (
            Raw,
            "GTK",
            false,
            r##"[["Gtk.-gtk-icon-shadow",[{"x":{"value":0,"unit":"px"},"y":{"value":1,"unit":"px"},"blur":{"value":2,"unit":"px"},"color":[255,0,0,255]},{"x":{"value":0,"unit":"px"},"y":{"value":1,"unit":"px"},"blur":{"value":2,"unit":"px"},"color":[255,0,0,255]}]]]"##,
        ),
        // the GTK border image longhands form one value
        (
            Resolved,
            "GTK",
            false,
            r##"[["Gtk.border-image-source",{"angle":90,"stops":[{"color":[255,0,0,255]},{"color":[255,255,255,255]}]}],["Gtk.border-image-slice",{"top":30,"right":30,"bottom":30,"left":30,"fill":true}]]"##,
        ),
        (
            Resolved,
            "GTK",
            false,
            r##"[["Gtk.border-image-source","none"]]"##,
        ),
        (
            Open,
            "GTK",
            false,
            r##"[["Gtk.border-image-source",{"angle":90,"stops":[{"color":[255,0,0,255]},{"color":[255,255,255,255]}]}],["Gtk.border-image-slice",{"top":-1,"right":-1,"bottom":-1,"left":-1}]]"##,
        ),
        // GTK background lists fill one list of layers
        (
            Resolved,
            "GTK",
            false,
            r##"[["Gtk.background-image",[{"color":[255,0,0,255]},{"color":[255,255,255,255]}]],["Gtk.background-repeat",["no-repeat"]],["Gtk.background-clip",["padding-box","content-box"]]]"##,
        ),
        // Pango units become pixels
        (Resolved, "GTK", false, r##"[["TextTag.size",9216]]"##),
        // Qt anchors with margins place an item, and transforms apply the first one innermost
        (
            Resolved,
            "Qt",
            true,
            r##"[["Item.anchors.leftMargin",2,"dp"],["Item.anchors.fill","parent"],["Item.anchors.margins",8,"dp"]]"##,
        ),
        (
            Resolved,
            "Qt",
            false,
            r##"[["Item.transform",[{"type":"Rotation","angle":90},{"type":"Translate","x":10,"y":0}]]]"##,
        ),
        // WinUI transforms keep the pivot that the reference states
        (
            Resolved,
            "WinUI",
            false,
            r##"[["UIElement.RenderTransform",{"type":"RotateTransform","Angle":90}]]"##,
        ),
        (
            Resolved,
            "WinUI",
            false,
            r##"[["UIElement.Translation",{"x":1,"y":2,"z":0}],["UIElement.Rotation",45],["UIElement.CenterPoint",{"x":5,"y":5,"z":0}]]"##,
        ),
        (
            Open,
            "WinUI",
            false,
            r##"[["UIElement.Rotation",45],["UIElement.Scale",{"x":2,"y":1,"z":1}]]"##,
        ),
        (
            Resolved,
            "WinUI",
            false,
            r##"[["UIElement.Shadow","ThemeShadow"],["UIElement.Translation",{"x":0,"y":0,"z":32}]]"##,
        ),
        (
            Resolved,
            "WinUI",
            false,
            r##"[["UIElement.OpacityProperty",0.5]]"##,
        ),
    ]);
    // shadow lists keep their paint order and blur unit
    let r = &replies[0..3];
    assert_eq!(
        r[0]["boxShadow"],
        json!({"kind":"keyword","value":"0px 3px 8px 1px #000000ff, 0px 1px 4px 0px #ff0000ff"})
    );
    assert_eq!(
        r[1]["boxShadow"],
        json!({"kind":"keyword","value":"0px 1px 3.3094px 0px #ff0000ff"})
    );
    assert_eq!(
        r[2]["boxShadow"],
        json!({"kind":"keyword","value":"0px 1px 2px 0px #ff0000ff"})
    );
    // font axes and features of several inputs form one value
    let r = &replies[3..7];
    assert_eq!(
        r[0]["fontVariationAxes"]["axes"],
        json!([{"tag":"FILL","value":1,"origin":"explicit"},{"tag":"GRAD","value":200,"origin":"explicit"}])
    );
    assert_eq!(r[1]["fontVariationAxes"]["axes"][0]["value"], 75);
    assert_eq!(
        r[2]["fontFeatures"]["settings"],
        json!([{"tag":"tnum","value":1}])
    );
    // separate decoration switches draw one set of lines
    let r = &replies[7..9];
    assert_eq!(
        r[0]["textDecorationLine"],
        json!({"kind":"keyword","value":"underline line-through"})
    );
    assert_eq!(
        r[1],
        data(
            r##"{"textDecorationLine":{"kind":"keyword","value":"underline"},"textDecorationStyle":{"kind":"keyword","value":"wavy"},"textDecorationColor":{"kind":"color","value":"#ff0000ff"},"textDecorationThickness":{"kind":"length","value":1,"unit":"px"}}"##
        )
    );
    // filters keep their order, and only matrices that are filter functions convert
    let r = &replies[9..17];
    assert_eq!(
        r[0]["filter"]["operations"],
        json!([{"kind":"invert","amount":1}])
    );
    assert_eq!(
        r[1]["filter"]["operations"],
        json!([{"kind":"saturate","amount":0}])
    );
    assert_eq!(
        r[2]["filter"]["operations"],
        json!([{"kind":"brightness","amount":2}])
    );
    assert!(r[3].get("filter").is_none());
    assert_eq!(
        r[4]["filter"]["operations"],
        json!([{"kind":"blur","radius":{"value":3,"unit":"dp"}}])
    );
    assert_eq!(
        r[7],
        json!({"filter":{"kind":"filters","operations":[{"kind":"brightness","amount":0.5},{"kind":"hueRotate","degrees":90}]}})
    );
    // a GTK icon casts its shadow before its filter applies
    let r = &replies[17..19];
    assert_eq!(r[0]["parts"][0]["on"], "icon");
    assert_eq!(
        kinds(&styles(&r[0]["parts"][0])["filter"]["operations"]),
        json!(["dropShadow", "opacity"])
    );
    assert_eq!(r[1]["parts"][0]["style"], json!([]));
    // the GTK border image longhands form one value
    let r = &replies[19..22];
    assert_eq!(r[0]["borderImage"]["source"]["kind"], "linearGradient");
    assert_eq!(
        json!([
            r[0]["borderImage"]["slice"],
            r[0]["borderImage"]["fill"],
            r[0]["borderImage"]["width"],
            r[0]["borderImage"]["outset"],
            r[0]["borderImage"]["repeat"]
        ]),
        data(
            r##"[{"top":30,"right":30,"bottom":30,"left":30},true,{"top":1,"right":1,"bottom":1,"left":1},{"top":0,"right":0,"bottom":0,"left":0},{"x":"stretch","y":"stretch"}]"##
        )
    );
    assert_eq!(
        r[1]["borderImage"],
        json!({"kind":"keyword","value":"none"})
    );
    // GTK background lists fill one list of layers
    let r = &replies[22..23];
    assert_eq!(
        layers(&r[0]["fillLayers"]["layers"]),
        json!([["noRepeat", "paddingBox"], ["noRepeat", "contentBox"]])
    );
    assert_eq!(
        r[0]["backgroundClip"],
        json!({"kind":"keyword","value":"content-box"})
    );
    // Pango units become pixels
    let r = &replies[23..24];
    assert_eq!(
        r[0]["fontSize"],
        json!({"kind":"length","value":12,"unit":"px"})
    );
    // Qt anchors with margins place an item, and transforms apply the first one innermost
    let r = &replies[24..26];
    assert_eq!(
        json!([r[0]["top"], r[0]["right"], r[0]["bottom"], r[0]["left"]]),
        data(
            r##"[{"kind":"length","value":8,"unit":"dp"},{"kind":"length","value":8,"unit":"dp"},{"kind":"length","value":8,"unit":"dp"},{"kind":"length","value":2,"unit":"dp"}]"##
        )
    );
    assert_eq!(
        r[0]["position"],
        json!({"kind":"keyword","value":"absolute"})
    );
    assert_eq!(
        r[1]["transform"]["operations"][0],
        json!({"rotate":{"degrees":90}})
    );
    assert_eq!(
        keys(&r[1]["transform"]["operations"][1]),
        json!(["translate"])
    );
    // WinUI transforms keep the pivot that the reference states
    let r = &replies[26..31];
    assert_eq!(
        r[0]["transformOriginX"],
        json!({"kind":"length","value":0,"unit":"px"})
    );
    assert_eq!(
        r[0]["transform"]["operations"],
        json!([{"rotate":{"degrees":90}}])
    );
    assert_eq!(
        operations(&r[1]["transform"]["operations"]),
        json!(["translate", "rotate", "translate", "translate"])
    );
    assert_eq!(
        r[3]["elevation"],
        json!({"kind":"length","value":32,"unit":"dp"})
    );
    assert_eq!(r[4], json!({"opacity":{"kind":"number","value":0.5}}));
}
