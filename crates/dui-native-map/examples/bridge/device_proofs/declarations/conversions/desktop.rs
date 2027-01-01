use super::*;
#[test]
fn pango_descriptions_and_attributes() {
    let replies = replay(&[
        // Pango descriptions keep original targets, fields, priority and desktop DPI
        (
            Resolved,
            "GTK",
            false,
            r##"[["TextTag.family","Noto Sans"],["TextTag.weight",600],["TextTag.size",12288],["TextTag.style","italic"],["TextTag.stretch","expanded"],["TextTag.variant","small-caps"]]"##,
        ),
        (
            Raw,
            "GTK",
            false,
            r##"[["CellRendererText.font","Noto Sans Semi-Bold Italic Expanded Small-Caps 12",null,{"on":"label","state":"hover"}]]"##,
        ),
        (
            Raw,
            "GTK",
            false,
            r##"[["CellRendererText.font-desc",{"family":"Noto Sans","weight":"PANGO_WEIGHT_SEMIBOLD","size":12288,"style":2,"stretch":6,"variant":1},null,{"on":"label","state":"hover"}]]"##,
        ),
        (
            Raw,
            "GTK",
            false,
            r##"[["TextTag.font","Noto Sans Semi-Bold Italic Expanded Small-Caps 12",null,{"on":"label","state":"hover"}]]"##,
        ),
        (
            Raw,
            "GTK",
            false,
            r##"[["TextTag.font-desc",{"family":"Noto Sans","weight":"PANGO_WEIGHT_SEMIBOLD","size":12288,"style":2,"stretch":6,"variant":1},null,{"on":"label","state":"hover"}]]"##,
        ),
        (
            Raw,
            "GTK",
            false,
            r##"[["Settings.gtk-font-name","Noto Sans Semi-Bold Italic Expanded Small-Caps 12",null,{"on":"label","state":"hover"}]]"##,
        ),
        (
            Raw,
            "GTK",
            false,
            r##"[["FontChooser.font","Noto Sans Semi-Bold Italic Expanded Small-Caps 12",null,{"on":"label","state":"hover"}]]"##,
        ),
        (
            Raw,
            "GTK",
            false,
            r##"[["FontChooser.font-desc",{"family":"Noto Sans","weight":"PANGO_WEIGHT_SEMIBOLD","size":12288,"style":2,"stretch":6,"variant":1},null,{"on":"label","state":"hover"}]]"##,
        ),
        (
            Raw,
            "GTK",
            false,
            r##"[["FontDialogButton.font-desc",{"family":"Noto Sans","weight":"PANGO_WEIGHT_SEMIBOLD","size":12288,"style":2,"stretch":6,"variant":1},null,{"on":"label","state":"hover"}]]"##,
        ),
        (
            Resolved,
            "GTK",
            false,
            r##"[["TextTag.font-desc",{"family":"Noto Sans","weight":"PANGO_WEIGHT_SEMIBOLD","size":12288,"style":2,"stretch":6,"variant":1,"set_fields":9}]]"##,
        ),
        (
            Resolved,
            "GTK",
            false,
            r##"[["TextTag.weight",500],["Settings.gtk-font-name","Sans Bold 12"]]"##,
        ),
        (
            Resolved,
            "GTK",
            false,
            r##"[["Settings.gtk-font-name","Sans Bold 12"],["TextTag.weight",500]]"##,
        ),
        (
            Resolved,
            "GTK",
            false,
            r##"[["TextTag.font","Sans 12"],["Settings.gtk-xft-dpi",122880]]"##,
        ),
        (
            Resolved,
            "GTK",
            false,
            r##"[["TextTag.font-desc",{"weight":{"value":700},"style":{"value":2}}]]"##,
        ),
        (
            Resolved,
            "GTK",
            false,
            r##"[["TextTag.font","Sans 15px"],["Settings.gtk-xft-dpi",122880]]"##,
        ),
        (
            Resolved,
            "GTK",
            false,
            r##"[["TextTag.font-desc",{"size":15360,"size_is_absolute":true}],["Settings.gtk-xft-dpi",122880]]"##,
        ),
        (
            Resolved,
            "GTK",
            false,
            r##"[["Label.attributes",[{"type":"absolute-size","value":15360}]],["Settings.gtk-xft-dpi",122880]]"##,
        ),
        (Open, "GTK", false, r##"[["TextTag.font-desc",""]]"##),
        (
            Open,
            "GTK",
            false,
            r##"[["TextTag.font-desc","Sans Bold Light 12"]]"##,
        ),
        (
            Open,
            "GTK",
            false,
            r##"[["TextTag.font-desc","Sans -12px"]]"##,
        ),
        (
            Open,
            "GTK",
            false,
            r##"[["TextTag.font-desc","Sans 12 @wght=400"]]"##,
        ),
        (
            Open,
            "GTK",
            false,
            r##"[["TextTag.font-desc","Sans East 12"]]"##,
        ),
        (
            Open,
            "GTK",
            false,
            r##"[["TextTag.font-desc",{"weight":1001}]]"##,
        ),
        (
            Open,
            "GTK",
            false,
            r##"[["TextTag.font-desc",{"set_fields":9,"family":"Sans"}]]"##,
        ),
        (
            Open,
            "GTK",
            false,
            r##"[["TextTag.font-desc",{"size":15360,"size_is_absolute":1}]]"##,
        ),
        (
            Open,
            "GTK",
            false,
            r##"[["TextTag.font-desc",{"unknown":1}]]"##,
        ),
        // only whole, unambiguous Pango attributes reach the element
        (
            Resolved,
            "GTK",
            false,
            r##"[["Entry.attributes",[{"type":"PANGO_ATTR_WEIGHT","value":600,"start_index":0,"end_index":4294967295},{"type":"Pango.AttrType.STYLE","value":2},{"type":17,"value":1024},{"type":"foreground","value":{"red":65535,"green":32768,"blue":0}},{"type":"allow-breaks","value":0},{"type":"underline","value":"PANGO_UNDERLINE_DOUBLE"}]]]"##,
        ),
        (Resolved, "GTK", false, r##"[["Entry.attributes",[]]]"##),
        (
            Resolved,
            "GTK",
            false,
            r##"[["Text.attributes",[{"type":"PANGO_ATTR_WEIGHT","value":600,"start_index":0,"end_index":4294967295},{"type":"Pango.AttrType.STYLE","value":2},{"type":17,"value":1024},{"type":"foreground","value":{"red":65535,"green":32768,"blue":0}},{"type":"allow-breaks","value":0},{"type":"underline","value":"PANGO_UNDERLINE_DOUBLE"}]]]"##,
        ),
        (Resolved, "GTK", false, r##"[["Text.attributes",[]]]"##),
        (
            Resolved,
            "GTK",
            false,
            r##"[["Inscription.attributes",[{"type":"PANGO_ATTR_WEIGHT","value":600,"start_index":0,"end_index":4294967295},{"type":"Pango.AttrType.STYLE","value":2},{"type":17,"value":1024},{"type":"foreground","value":{"red":65535,"green":32768,"blue":0}},{"type":"allow-breaks","value":0},{"type":"underline","value":"PANGO_UNDERLINE_DOUBLE"}]]]"##,
        ),
        (
            Resolved,
            "GTK",
            false,
            r##"[["Inscription.attributes",[]]]"##,
        ),
        (
            Resolved,
            "GTK",
            false,
            r##"[["Label.attributes",[{"type":"PANGO_ATTR_WEIGHT","value":600,"start_index":0,"end_index":4294967295},{"type":"Pango.AttrType.STYLE","value":2},{"type":17,"value":1024},{"type":"foreground","value":{"red":65535,"green":32768,"blue":0}},{"type":"allow-breaks","value":0},{"type":"underline","value":"PANGO_UNDERLINE_DOUBLE"}]]]"##,
        ),
        (Resolved, "GTK", false, r##"[["Label.attributes",[]]]"##),
        (
            Resolved,
            "GTK",
            false,
            r##"[["CellRendererText.attributes",[{"type":"PANGO_ATTR_WEIGHT","value":600,"start_index":0,"end_index":4294967295},{"type":"Pango.AttrType.STYLE","value":2},{"type":17,"value":1024},{"type":"foreground","value":{"red":65535,"green":32768,"blue":0}},{"type":"allow-breaks","value":0},{"type":"underline","value":"PANGO_UNDERLINE_DOUBLE"}]]]"##,
        ),
        (
            Resolved,
            "GTK",
            false,
            r##"[["CellRendererText.attributes",[]]]"##,
        ),
        (
            Open,
            "GTK",
            false,
            r##"[["Label.attributes",[{"type":"PANGO_ATTR_WEIGHT","value":600,"start_index":1,"end_index":4294967295}]]]"##,
        ),
        (
            Open,
            "GTK",
            false,
            r##"[["Label.attributes",[{"type":"PANGO_ATTR_WEIGHT","value":600,"start_index":0,"end_index":6}]]]"##,
        ),
        (
            Open,
            "GTK",
            false,
            r##"[["Label.attributes",[{"type":"PANGO_ATTR_WEIGHT","value":600,"start_index":0,"end_index":4294967295},{"type":4,"value":300}]]]"##,
        ),
        (
            Open,
            "GTK",
            false,
            r##"[["Label.attributes",[{"type":"PANGO_ATTR_WEIGHT","value":600,"start_index":0,"end_index":4294967295},{"type":99,"value":1}]]]"##,
        ),
        (
            Open,
            "GTK",
            false,
            r##"[["Label.attributes",[{"type":"PANGO_ATTR_WEIGHT"}]]]"##,
        ),
        (
            Open,
            "GTK",
            false,
            r##"[["Label.attributes",[{"type":"size","value":2048},{"type":"scale","value":2}]]]"##,
        ),
        (
            Open,
            "GTK",
            false,
            r##"[["Label.attributes",[{"type":"foreground","value":{"red":-1,"green":0,"blue":0}}]]]"##,
        ),
    ]);
    // Pango descriptions keep original targets, fields, priority and desktop DPI
    let r = &replies[0..26];
    assert_eq!(r[1]["style"], json!([]));
    assert_eq!(json!(items(&r[1]["parts"]).len()), 1);
    assert_eq!(r[1]["parts"][0]["on"], "label");
    assert_eq!(r[1]["parts"][0]["state"], "hover");
    assert_eq!(r[1]["parts"][0]["unresolvedStyle"], json!([]));
    assert_eq!(styles(&r[1]["parts"][0]), r[0]);
    for declaration in items(&r[1]["parts"][0]["style"]) {
        assert_eq!(declaration["from"], origin());
    }
    assert_eq!(r[2]["style"], json!([]));
    assert_eq!(json!(items(&r[2]["parts"]).len()), 1);
    assert_eq!(r[2]["parts"][0]["on"], "label");
    assert_eq!(r[2]["parts"][0]["state"], "hover");
    assert_eq!(r[2]["parts"][0]["unresolvedStyle"], json!([]));
    assert_eq!(styles(&r[2]["parts"][0]), r[0]);
    for declaration in items(&r[2]["parts"][0]["style"]) {
        assert_eq!(declaration["from"], origin());
    }
    assert_eq!(r[3]["style"], json!([]));
    assert_eq!(json!(items(&r[3]["parts"]).len()), 1);
    assert_eq!(r[3]["parts"][0]["on"], "label");
    assert_eq!(r[3]["parts"][0]["state"], "hover");
    assert_eq!(r[3]["parts"][0]["unresolvedStyle"], json!([]));
    assert_eq!(styles(&r[3]["parts"][0]), r[0]);
    for declaration in items(&r[3]["parts"][0]["style"]) {
        assert_eq!(declaration["from"], origin());
    }
    assert_eq!(r[4]["style"], json!([]));
    assert_eq!(json!(items(&r[4]["parts"]).len()), 1);
    assert_eq!(r[4]["parts"][0]["on"], "label");
    assert_eq!(r[4]["parts"][0]["state"], "hover");
    assert_eq!(r[4]["parts"][0]["unresolvedStyle"], json!([]));
    assert_eq!(styles(&r[4]["parts"][0]), r[0]);
    for declaration in items(&r[4]["parts"][0]["style"]) {
        assert_eq!(declaration["from"], origin());
    }
    assert_eq!(r[5]["style"], json!([]));
    assert_eq!(json!(items(&r[5]["parts"]).len()), 1);
    assert_eq!(r[5]["parts"][0]["on"], "label");
    assert_eq!(r[5]["parts"][0]["state"], "hover");
    assert_eq!(r[5]["parts"][0]["unresolvedStyle"], json!([]));
    assert_eq!(styles(&r[5]["parts"][0]), r[0]);
    for declaration in items(&r[5]["parts"][0]["style"]) {
        assert_eq!(declaration["from"], origin());
    }
    assert_eq!(r[6]["style"], json!([]));
    assert_eq!(json!(items(&r[6]["parts"]).len()), 1);
    assert_eq!(r[6]["parts"][0]["on"], "label/preview");
    assert_eq!(r[6]["parts"][0]["state"], "hover");
    assert_eq!(r[6]["parts"][0]["unresolvedStyle"], json!([]));
    assert_eq!(styles(&r[6]["parts"][0]), r[0]);
    for declaration in items(&r[6]["parts"][0]["style"]) {
        assert_eq!(declaration["from"], origin());
    }
    assert_eq!(r[7]["style"], json!([]));
    assert_eq!(json!(items(&r[7]["parts"]).len()), 1);
    assert_eq!(r[7]["parts"][0]["on"], "label/preview");
    assert_eq!(r[7]["parts"][0]["state"], "hover");
    assert_eq!(r[7]["parts"][0]["unresolvedStyle"], json!([]));
    assert_eq!(styles(&r[7]["parts"][0]), r[0]);
    for declaration in items(&r[7]["parts"][0]["style"]) {
        assert_eq!(declaration["from"], origin());
    }
    assert_eq!(r[8]["style"], json!([]));
    assert_eq!(json!(items(&r[8]["parts"]).len()), 1);
    assert_eq!(r[8]["parts"][0]["on"], "label/preview");
    assert_eq!(r[8]["parts"][0]["state"], "hover");
    assert_eq!(r[8]["parts"][0]["unresolvedStyle"], json!([]));
    assert_eq!(styles(&r[8]["parts"][0]), r[0]);
    for declaration in items(&r[8]["parts"][0]["style"]) {
        assert_eq!(declaration["from"], origin());
    }
    assert_eq!(
        r[9],
        json!({"fontFamily":{"kind":"keyword","value":"Noto Sans"},"fontWeight":{"kind":"number","value":600}})
    );
    assert_eq!(
        r[10],
        data(
            r##"{"fontFamily":{"kind":"keyword","value":"Sans"},"fontSize":{"kind":"length","value":16,"unit":"px"},"fontWeight":{"kind":"number","value":500}}"##
        )
    );
    assert_eq!(
        r[11],
        data(
            r##"{"fontFamily":{"kind":"keyword","value":"Sans"},"fontSize":{"kind":"length","value":16,"unit":"px"},"fontWeight":{"kind":"number","value":500}}"##
        )
    );
    assert_eq!(
        r[12]["fontSize"],
        json!({"kind":"length","value":20,"unit":"px"})
    );
    assert_eq!(
        r[13],
        json!({"fontWeight":{"kind":"number","value":700},"fontStyle":{"kind":"keyword","value":"italic"}})
    );
    assert_eq!(
        r[14]["fontSize"],
        json!({"kind":"length","value":15,"unit":"px"})
    );
    assert_eq!(
        r[15]["fontSize"],
        json!({"kind":"length","value":15,"unit":"px"})
    );
    assert_eq!(
        r[16]["fontSize"],
        json!({"kind":"length","value":15,"unit":"px"})
    );
    // only whole, unambiguous Pango attributes reach the element
    let r = &replies[26..43];
    assert_eq!(
        r[0],
        data(
            r##"{"fontWeight":{"kind":"number","value":600},"fontStyle":{"kind":"keyword","value":"italic"},"letterSpacing":{"kind":"length","value":1,"unit":"px"},"color":{"kind":"color","value":"#ff8000ff"},"whiteSpace":{"kind":"keyword","value":"pre"},"textDecorationLine":{"kind":"keyword","value":"underline"},"textDecorationStyle":{"kind":"keyword","value":"double"}}"##
        )
    );
    assert_eq!(r[1], json!({}));
    assert_eq!(
        r[2],
        data(
            r##"{"fontWeight":{"kind":"number","value":600},"fontStyle":{"kind":"keyword","value":"italic"},"letterSpacing":{"kind":"length","value":1,"unit":"px"},"color":{"kind":"color","value":"#ff8000ff"},"whiteSpace":{"kind":"keyword","value":"pre"},"textDecorationLine":{"kind":"keyword","value":"underline"},"textDecorationStyle":{"kind":"keyword","value":"double"}}"##
        )
    );
    assert_eq!(r[3], json!({}));
    assert_eq!(
        r[4],
        data(
            r##"{"fontWeight":{"kind":"number","value":600},"fontStyle":{"kind":"keyword","value":"italic"},"letterSpacing":{"kind":"length","value":1,"unit":"px"},"color":{"kind":"color","value":"#ff8000ff"},"whiteSpace":{"kind":"keyword","value":"pre"},"textDecorationLine":{"kind":"keyword","value":"underline"},"textDecorationStyle":{"kind":"keyword","value":"double"}}"##
        )
    );
    assert_eq!(r[5], json!({}));
    assert_eq!(
        r[6],
        data(
            r##"{"fontWeight":{"kind":"number","value":600},"fontStyle":{"kind":"keyword","value":"italic"},"letterSpacing":{"kind":"length","value":1,"unit":"px"},"color":{"kind":"color","value":"#ff8000ff"},"whiteSpace":{"kind":"keyword","value":"pre"},"textDecorationLine":{"kind":"keyword","value":"underline"},"textDecorationStyle":{"kind":"keyword","value":"double"}}"##
        )
    );
    assert_eq!(r[7], json!({}));
    assert_eq!(
        r[8],
        data(
            r##"{"fontWeight":{"kind":"number","value":600},"fontStyle":{"kind":"keyword","value":"italic"},"letterSpacing":{"kind":"length","value":1,"unit":"px"},"color":{"kind":"color","value":"#ff8000ff"},"whiteSpace":{"kind":"keyword","value":"pre"},"textDecorationLine":{"kind":"keyword","value":"underline"},"textDecorationStyle":{"kind":"keyword","value":"double"}}"##
        )
    );
    assert_eq!(r[9], json!({}));
    assert_eq!(r[10], json!({}));
    assert_eq!(r[11], json!({}));
    assert_eq!(r[12], json!({}));
    assert_eq!(r[13], json!({}));
    assert_eq!(r[14], json!({}));
    assert_eq!(r[15], json!({}));
    assert_eq!(r[16], json!({}));
}

#[test]
fn matrix_fields_and_vectors() {
    let replies = replay(&[
        // WinUI points, vectors, rectangles and XAML matrix objects preserve their coordinates
        (
            Resolved,
            "WinUI",
            false,
            r##"[["UIElement.RenderTransformOriginProperty",{"X":0.25,"Y":1}]]"##,
        ),
        (
            Resolved,
            "WinUI",
            false,
            r##"[["UIElement.ClipProperty",{"type":"RectangleGeometry","Rect":{"X":1,"Y":0,"Width":10,"Height":20}}]]"##,
        ),
        (
            Resolved,
            "WinUI",
            false,
            r##"[["UIElement.Clip",{"x":1,"y":0,"width":10,"height":20}]]"##,
        ),
        (
            Resolved,
            "WinUI",
            false,
            r##"[["UIElement.Translation",{"X":4,"Y":8,"Z":0}]]"##,
        ),
        (
            Resolved,
            "WinUI",
            false,
            r##"[["UIElement.Translation",{"x":4,"y":8,"z":0}]]"##,
        ),
        (
            Resolved,
            "WinUI",
            false,
            r##"[["UIElement.RenderTransform",{"type":"TransformGroup","Children":[{"type":"MatrixTransform","Matrix":{"M11":1,"M12":2,"M21":3,"M22":4,"OffsetX":14,"OffsetY":2}}]}]]"##,
        ),
        (
            Open,
            "WinUI",
            false,
            r##"[["UIElement.RenderTransform",{"type":"MatrixTransform","Matrix":{"M11":1,"M12":2,"M21":3,"M22":4,"OffsetX":14,"OffsetY":2},"M11":2}]]"##,
        ),
        (
            Open,
            "WinUI",
            false,
            r##"[["UIElement.RenderTransform",{"type":"MatrixTransform","Matrix":{"M11":1}}]]"##,
        ),
        (
            Open,
            "WinUI",
            false,
            r##"[["UIElement.Clip",{"type":"RectangleGeometry","Rect":{"X":1,"Y":0,"Width":10,"Height":20},"Transform":{"type":"MatrixTransform","Matrix":{"M11":1,"M12":2,"M21":3,"M22":4,"OffsetX":14,"OffsetY":2}}}]]"##,
        ),
        (
            Open,
            "WinUI",
            false,
            r##"[["UIElement.Translation",{"X":1,"Y":2}]]"##,
        ),
        // Qt and WinUI name matrix fields in different vector conventions
        (
            Resolved,
            "Qt",
            false,
            r##"[["Item.transform",[{"type":"Rotation","angle":90},{"type":"Matrix4x4","matrix":{"m11":1,"m21":2,"m31":0,"m41":0,"m12":3,"m22":4,"m32":0,"m42":0,"m13":0,"m23":0,"m33":1,"m43":0,"m14":14,"m24":5,"m34":0,"m44":1}}]]]"##,
        ),
        (
            Resolved,
            "WinUI",
            false,
            r##"[["UIElement.TransformMatrix",{"M11":1,"M12":2,"M13":0,"M14":0,"M21":3,"M22":4,"M23":0,"M24":0,"M31":0,"M32":0,"M33":1,"M34":0,"M41":14,"M42":5,"M43":0,"M44":1}]]"##,
        ),
        (
            Resolved,
            "Qt",
            false,
            r##"[["Item.transformOrigin","Item.BottomRight"]]"##,
        ),
        (
            Open,
            "Qt",
            false,
            r##"[["Item.transformOrigin","Other.BottomRight"]]"##,
        ),
        (
            Open,
            "Qt",
            false,
            r##"[["Item.transform",{"type":"Matrix4x4","matrix":{"m11":1,"m21":2,"m31":0,"m41":0,"m12":3,"m22":4,"m32":0,"m42":0,"m13":0,"m23":0,"m33":1,"m43":0,"m14":"14","m24":5,"m34":0,"m44":1}}]]"##,
        ),
        (
            Open,
            "Qt",
            false,
            r##"[["Item.transform",{"type":"Matrix4x4","matrix":{"m11":1,"m21":2,"m31":0,"m41":0,"m12":3,"m22":4,"m32":0,"m42":0,"m13":0,"m23":0,"m33":1,"m43":0,"m14":14,"m24":5,"m34":0,"m44":1},"extra":5}]]"##,
        ),
        (
            Open,
            "WinUI",
            false,
            r##"[["UIElement.TransformMatrix",{"m11":1,"m21":2,"m31":0,"m41":0,"m12":3,"m22":4,"m32":0,"m42":0,"m13":0,"m23":0,"m33":1,"m43":0,"m14":14,"m24":5,"m34":0,"m44":1}]]"##,
        ),
    ]);
    // WinUI points, vectors, rectangles and XAML matrix objects preserve their coordinates
    let r = &replies[0..10];
    assert_eq!(
        r[0],
        json!({"transformOriginX":{"kind":"length","value":25,"unit":"percent"},"transformOriginY":{"kind":"length","value":100,"unit":"percent"}})
    );
    assert_eq!(r[1], r[2]);
    assert_eq!(r[3], r[4]);
    assert_eq!(
        r[5]["transform"]["operations"],
        json!([{"matrix":{"a":1,"b":2,"c":3,"d":4,"e":14,"f":2}}])
    );
    // Qt and WinUI name matrix fields in different vector conventions
    let r = &replies[10..17];
    assert_eq!(
        r[0]["transform"]["operations"],
        json!([{"rotate":{"degrees":90}},{"matrix3d":[1,2,0,0,3,4,0,0,0,0,1,0,14,5,0,1]}])
    );
    assert_eq!(
        r[1]["transform"]["operations"],
        json!([{"matrix3d":[1,2,0,0,3,4,0,0,0,0,1,0,14,5,0,1]}])
    );
    assert_eq!(
        r[2],
        json!({"transformOriginX":{"kind":"length","value":100,"unit":"percent"},"transformOriginY":{"kind":"length","value":100,"unit":"percent"}})
    );
}

#[test]
fn winui_numeric_and_qualified_enums() {
    let mut requests = vec![];
    let mut expected = vec![];
    let mut add = |path: &str, value: V, style: Option<V>| {
        requests.push(request(
            "WinUI",
            &json!([[format!("UIElement.{path}"), value]]),
            false,
            false,
        ));
        expected.push(style);
    };
    for (name, ty, n, member, property, word) in [
        (
            "Visibility",
            "Visibility",
            1u32,
            "Collapsed",
            "display",
            "none",
        ),
        (
            "CompositeMode",
            "ElementCompositeMode",
            2,
            "MinBlend",
            "blendMode",
            "darken",
        ),
        (
            "HighContrastAdjustment",
            "ElementHighContrastAdjustment",
            0,
            "None",
            "systemColorOverride",
            "none",
        ),
        (
            "HighContrastAdjustment",
            "ElementHighContrastAdjustment",
            u32::MAX,
            "Auto",
            "systemColorOverride",
            "auto",
        ),
    ] {
        for suffix in ["", "Property"] {
            let path = format!("{name}{suffix}");
            for value in [json!(n), json!(format!("{ty}.{member}"))] {
                add(
                    &path,
                    value,
                    Some(json!({(property):{"kind":"keyword","value":word}})),
                );
            }
            for value in [json!(0.5), json!(42), json!(format!("Other.{member}"))] {
                add(&path, value, None);
            }
        }
    }
    for (name, n) in [
        ("Visibility", 0u32),
        ("CompositeMode", 0),
        ("HighContrastAdjustment", 0x80000000),
    ] {
        add(name, json!(n), Some(json!({})));
    }
    add(
        "UseLayoutRoundingProperty",
        json!(false),
        Some(json!({"pixelSnapping":{"kind":"keyword","value":"none"}})),
    );
    for (result, style) in run(requests).iter().zip(expected) {
        assert_eq!(
            items(&result["unresolvedStyle"]).is_empty(),
            style.is_some(),
            "{result}"
        );
        if let Some(style) = style {
            assert_eq!(styles(result), style);
        }
    }
}

// https://docs.gtk.org/Pango/func.attr_insert_hyphens_new.html
#[test]
fn explicit_hyphen_reset_absence_and_suppression() {
    let paths = [
        "CellRendererText.attributes",
        "Entry.attributes",
        "Inscription.attributes",
        "Label.attributes",
        "Text.attributes",
    ];
    let mut requests = vec![];
    for path in paths {
        let mut source = origin();
        source["text"] = json!(path);
        let attribute = |value: V| json!({"type":"PANGO_ATTR_INSERT_HYPHENS","value":value});
        let read = |list: V| {
            request(
                "GTK",
                &json!([[path,list,null,{"from":source}]]),
                false,
                false,
            )
        };
        for value in [json!(true), json!(1)] {
            requests.push(read(json!([attribute(value)])));
        }
        requests.push(read(json!([])));
        requests.push(request("GTK", &json!([]), false, false));
        for value in [json!(false), json!(0)] {
            requests.push(read(
                json!([attribute(value),{"type":"weight","value":600}]),
            ));
        }
        for bad in [json!(2), V::Null, json!("true")] {
            requests.push(request(
                "GTK",
                &json!([[path, [attribute(bad)]]]),
                false,
                false,
            ));
        }
    }
    for bad in [json!(false), json!("false")] {
        requests.push(request(
            "GTK",
            &json!([["TextTag.insert-hyphens", bad]]),
            false,
            false,
        ));
    }
    let results = run(requests);
    for (path, rows) in paths.into_iter().zip(results.as_chunks::<9>().0) {
        let mut source = origin();
        source["text"] = json!(path);
        for row in &rows[..2] {
            assert_eq!(
                row["style"],
                json!([{"property":"hyphenationCharacter","value":{"kind":"keyword","value":"auto"},"from":source}])
            );
            assert_eq!(row["unresolvedStyle"], json!([]));
        }
        assert_eq!(rows[2], rows[3]);
        for row in &rows[4..6] {
            assert_eq!(
                styles(row),
                json!({"fontWeight":{"kind":"number","value":600}})
            );
            let gaps = items(&row["unresolvedStyle"]);
            assert_eq!(gaps.len(), 1);
            assert_eq!(gaps[0]["text"], path);
            assert!(
                gaps[0]["reason"]
                    .as_str()
                    .expect("reason")
                    .contains("empty hyphenation character")
            );
        }
        for row in &rows[6..] {
            assert!(!items(&row["unresolvedStyle"]).is_empty());
            assert_eq!(styles(row), json!({}));
        }
    }
    for row in &results[paths.len() * 9..] {
        assert!(!items(&row["unresolvedStyle"]).is_empty());
        assert_eq!(styles(row), json!({}));
    }
}
