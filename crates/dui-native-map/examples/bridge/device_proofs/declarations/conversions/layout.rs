use super::*;
#[test]
fn context_and_direction() {
    let replies = replay(&[
        // a theme object reaches the part and state it styles
        (
            Raw,
            "Flutter",
            false,
            r##"[["cupertino.CupertinoThemeData.textTheme",{"textStyle":{"value":{"fontSize":{"value":17,"unit":"dp"}}}}]]"##,
        ),
        (
            Raw,
            "Flutter",
            false,
            r##"[["cupertino.CupertinoCheckbox.focusColor",[255,0,0,255]]]"##,
        ),
        (
            Raw,
            "GTK",
            false,
            r##"[["CellRendererText.background-rgba",[255,0,0,255]]]"##,
        ),
        (
            Resolved,
            "GPUI",
            false,
            r##"[["Style.text",{"font_weight":{"value":700}}]]"##,
        ),
        // sides follow the text direction, or stay open without it
        (
            Resolved,
            "Flutter",
            false,
            r##"[["widgets.PositionedDirectional.start",8,"dp",{"direction":"rtl"}]]"##,
        ),
        (
            Open,
            "Flutter",
            false,
            r##"[["widgets.PositionedDirectional.start",8,"dp"]]"##,
        ),
        (
            Resolved,
            "GTK",
            false,
            r##"[["Gtk.padding-left",4,"px",{"direction":"ltr"}]]"##,
        ),
        (
            Resolved,
            "GTK",
            false,
            r##"[["Gtk.padding-left",4,"px",{"direction":"rtl"}]]"##,
        ),
        // React Native left is the start side unless swapping is off
        (
            Resolved,
            "ReactNative",
            true,
            r##"[["ViewStyle.left",3,"dp",{"direction":"ltr"}]]"##,
        ),
        (
            Resolved,
            "ReactNative",
            true,
            r##"[["ViewStyle.left",3,"dp",{"direction":"rtl"}]]"##,
        ),
        (
            Resolved,
            "ReactNative",
            true,
            r##"[["ViewStyle.left",3,"dp",{"direction":"rtl","swapSides":false}]]"##,
        ),
        (
            Resolved,
            "ReactNative",
            true,
            r##"[["ViewStyle.marginLeft",3,"dp"]]"##,
        ),
        (
            Raw,
            "ReactNative",
            true,
            r##"[["ViewStyle.marginTop",1,"dp"],["ViewStyle.margin",9,"dp"]]"##,
        ),
        // React Native flex sets three properties as Yoga does
        (Resolved, "ReactNative", true, r##"[["ViewStyle.flex",2]]"##),
        (
            Resolved,
            "ReactNative",
            true,
            r##"[["ViewStyle.flex",-1]]"##,
        ),
        (
            Resolved,
            "ReactNative",
            true,
            r##"[["ViewStyle.flexShrink",1],["ViewStyle.flex",2]]"##,
        ),
        // React Native iOS shadows need an opaque background to be a box shadow
        (
            Resolved,
            "ReactNative",
            true,
            r##"[["ViewStyle.shadowColor",[0,0,0,255]],["ViewStyle.shadowOffset",{"width":{"value":0,"unit":"dp"},"height":{"value":2,"unit":"dp"}}],["ViewStyle.shadowOpacity",0.25],["ViewStyle.shadowRadius",4,"dp"],["ViewStyle.backgroundColor",[255,255,255,255]]]"##,
        ),
        (
            Open,
            "ReactNative",
            true,
            r##"[["ViewStyle.shadowColor",[0,0,0,255]],["ViewStyle.shadowOffset",{"width":{"value":0,"unit":"dp"},"height":{"value":2,"unit":"dp"}}],["ViewStyle.shadowOpacity",0.25],["ViewStyle.shadowRadius",4,"dp"]]"##,
        ),
        // the parent decides what a child alignment or coordinate means
        (
            Resolved,
            "GTK",
            false,
            r##"[["Widget.halign","center",null,{"parent":"vertical"}]]"##,
        ),
        (
            Resolved,
            "GTK",
            false,
            r##"[["Widget.halign","center",null,{"parent":"grid"}]]"##,
        ),
        (Open, "GTK", false, r##"[["Widget.halign","center"]]"##),
        (
            Resolved,
            "Qt",
            false,
            r##"[["Item.x",5,"dp",{"parent":"free"}]]"##,
        ),
        (Open, "Qt", false, r##"[["Item.x",5,"dp"]]"##),
        // another input of the element selects what an input writes
        (
            Resolved,
            "Flutter",
            false,
            r##"[["widgets.ScrollView.scrollDirection","vertical"],["rendering.SliverGridDelegateWithFixedCrossAxisCount.crossAxisCount",2]]"##,
        ),
        (
            Resolved,
            "Flutter",
            false,
            r##"[["widgets.ScrollView.scrollDirection","horizontal"],["rendering.SliverGridDelegateWithFixedCrossAxisCount.crossAxisCount",2]]"##,
        ),
        (
            Resolved,
            "Flutter",
            false,
            r##"[["widgets.Flex.verticalDirection","up"],["widgets.Flex.direction","vertical"]]"##,
        ),
        (
            Resolved,
            "GTK",
            false,
            r##"[["Entry.invisible-char","*"],["Entry.visibility",false]]"##,
        ),
        (
            Resolved,
            "GTK",
            false,
            r##"[["Entry.invisible-char","*"]]"##,
        ),
        // a Material surface tint blends into the surface color, whatever the order
        (
            Resolved,
            "Flutter",
            false,
            r##"[["material.Material.surfaceTintColor",[0,0,255,255]],["material.Material.color",[255,255,255,255]],["material.Material.elevation",3,"dp"]]"##,
        ),
        (
            Resolved,
            "Flutter",
            false,
            r##"[["material.Material.elevation",3,"dp"],["material.Material.color",[255,255,255,255]],["material.Material.surfaceTintColor",[0,0,255,255]]]"##,
        ),
        (
            Open,
            "Flutter",
            false,
            r##"[["material.Material.surfaceTintColor",[0,0,255,255]]]"##,
        ),
        // an elevation names the light that casts its shadow, unless that light is unknown
        (
            Resolved,
            "Flutter",
            false,
            r##"[["material.Material.elevation",3,"dp"]]"##,
        ),
        (
            Resolved,
            "ReactNative",
            true,
            r##"[["ViewStyle.elevation",3,"dp"]]"##,
        ),
        (
            Resolved,
            "WinUI",
            false,
            r##"[["UIElement.Shadow","ThemeShadow"],["UIElement.Translation",{"x":0,"y":0,"z":32}]]"##,
        ),
        // a circle takes the rounded corners of a square box only
        (
            Resolved,
            "Flutter",
            false,
            r##"[["widgets.SizedBox.width",40,"dp"],["widgets.SizedBox.height",40,"dp"],["painting.BoxDecoration.shape","circle"]]"##,
        ),
        (
            Open,
            "Flutter",
            false,
            r##"[["widgets.SizedBox.width",40,"dp"],["widgets.SizedBox.height",20,"dp"],["painting.BoxDecoration.shape","circle"]]"##,
        ),
    ]);
    // a theme object reaches the part and state it styles
    let r = &replies[0..4];
    assert_eq!(r[0]["parts"][0]["on"], "Text");
    assert_eq!(
        styles(&r[0]["parts"][0]),
        json!({"fontSize":{"kind":"length","value":17,"unit":"dp"}})
    );
    assert_eq!(r[1]["parts"][0]["state"], "focused");
    assert_eq!(
        styles(&r[1]["parts"][0])["outlineColor"]["value"],
        "#ff0000ff"
    );
    assert_eq!(r[2]["parts"][0]["on"], "text");
    assert_eq!(
        styles(&r[2]["parts"][0])["background"]["value"],
        "#ff0000ff"
    );
    assert_eq!(r[3], json!({"fontWeight":{"kind":"number","value":700}}));
    // sides follow the text direction, or stay open without it
    let r = &replies[4..8];
    assert_eq!(
        r[0],
        json!({"position":{"kind":"keyword","value":"absolute"},"right":{"kind":"length","value":8,"unit":"dp"}})
    );
    assert_eq!(r[1], json!({}));
    assert_eq!(
        r[2],
        json!({"paddingStart":{"kind":"length","value":4,"unit":"px"}})
    );
    assert_eq!(
        r[3],
        json!({"paddingEnd":{"kind":"length","value":4,"unit":"px"}})
    );
    // React Native left is the start side unless swapping is off
    let r = &replies[8..13];
    assert_eq!(
        r[0],
        json!({"left":{"kind":"length","value":3,"unit":"dp"}})
    );
    assert_eq!(
        r[1],
        json!({"right":{"kind":"length","value":3,"unit":"dp"}})
    );
    assert_eq!(
        r[2],
        json!({"left":{"kind":"length","value":3,"unit":"dp"}})
    );
    assert_eq!(
        r[3],
        json!({"marginStart":{"kind":"length","value":3,"unit":"dp"}})
    );
    assert_eq!(
        styles(&r[4])["marginTop"],
        json!({"kind":"length","value":1,"unit":"dp"})
    );
    // React Native flex sets three properties as Yoga does
    let r = &replies[13..16];
    assert_eq!(
        json!([r[0]["grow"], r[0]["shrink"], r[0]["flexBasis"]]),
        json!([{"kind":"number","value":2},{"kind":"number","value":0},{"kind":"length","value":0,"unit":"dp"}])
    );
    assert_eq!(
        json!([r[1]["grow"], r[1]["shrink"], r[1]["flexBasis"]]),
        json!([{"kind":"number","value":0},{"kind":"number","value":1},{"kind":"keyword","value":"auto"}])
    );
    assert_eq!(r[2]["shrink"], json!({"kind":"number","value":1}));
    // React Native iOS shadows need an opaque background to be a box shadow
    let r = &replies[16..18];
    assert_eq!(
        r[0]["boxShadow"],
        json!({"kind":"keyword","value":"0px 2px 8px 0px #00000040"})
    );
    assert!(r[1].get("boxShadow").is_none());
    // the parent decides what a child alignment or coordinate means
    let r = &replies[18..23];
    assert_eq!(
        r[0],
        json!({"alignSelf":{"kind":"keyword","value":"center"}})
    );
    assert_eq!(
        r[1],
        json!({"justifySelf":{"kind":"keyword","value":"center"}})
    );
    assert_eq!(r[2], json!({}));
    assert_eq!(
        r[3],
        json!({"position":{"kind":"keyword","value":"absolute"},"left":{"kind":"length","value":5,"unit":"dp"}})
    );
    assert_eq!(r[4], json!({}));
    // another input of the element selects what an input writes
    let r = &replies[23..28];
    assert!(r[0].get("gridTemplateColumns").is_some() && r[0].get("gridTemplateRows").is_none());
    assert!(r[1].get("gridTemplateRows").is_some() && r[1].get("gridTemplateColumns").is_none());
    assert_eq!(
        r[2]["direction"],
        json!({"kind":"keyword","value":"column-reverse"})
    );
    assert_eq!(r[3]["textMask"], json!({"kind":"keyword","value":"\"*\""}));
    assert!(r[4].get("textMask").is_none());
    // a Material surface tint blends into the surface color, whatever the order
    let r = &replies[28..31];
    assert_eq!(r[0]["background"]["value"], "#ebebffff");
    assert_eq!(r[1]["background"]["value"], "#ebebffff");
    assert!(r[2].get("background").is_none());
    // an elevation names the light that casts its shadow, unless that light is unknown
    let r = &replies[31..34];
    assert_eq!(
        r[0]["elevationLight"],
        json!({"kind":"keyword","value":"overhead"})
    );
    assert_eq!(
        r[1]["elevationLight"],
        json!({"kind":"keyword","value":"window"})
    );
    assert!(r[2].get("elevationLight").is_none());
    // a circle takes the rounded corners of a square box only
    let r = &replies[34..36];
    assert_eq!(
        r[0]["borderTopLeftRadius"],
        json!({"kind":"length","value":50,"unit":"percent"})
    );
    assert!(r[1].get("borderTopLeftRadius").is_none());
}
