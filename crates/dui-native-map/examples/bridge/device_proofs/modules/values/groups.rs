//! Style groups of one or more facts: shadows, transforms, axes and tints.
use super::*;

#[test]
fn uikit_nil_clears_ink_while_malformed_colors_stay_unresolved() {
    let label = |v: V| fact("iOS/UIKit.UILabel.shadowColor", v, None, 1);
    let base = "ReactNative/TextStyle.textShadow";
    let offset = fact(
        &format!("{base}Offset"),
        json!({"width":2,"height":-1}),
        Some("dp"),
        1,
    );
    let rest = [
        fact(&format!("{base}Color"), ink(), None, 1),
        fact(&format!("{base}Radius"), json!(0), Some("dp"), 1),
    ];
    let mut steps = Steps::default();
    let empty = steps.add(styles("row", json!([label(V::Null)])));
    let bad = [
        undefined(),
        number("NaN"),
        number("Infinity"),
        json!(false),
        json!([1, 2, 3, 256]),
    ]
    .map(|v| steps.add(styles("row", json!([label(v)]))));
    steps.add(hold("offset", offset));
    steps.add(hold("rest", json!(rest)));
    let parts = refs(&["offset", "rest.0", "rest.1"]);
    let whole = steps.add(styles("row", parts.clone()));
    steps.add(assign("offset.value", json!({"extra":undefined()})));
    let extra = steps.add(styles("row", parts));
    let rows = steps.run();
    assert_eq!(only(&rows[empty])["layers"], json!([]));
    for at in bad {
        assert!(unresolved(&value(&rows[at])[0]), "{}", rows[at]);
    }
    assert_eq!(only(&rows[whole])["layers"][0]["blur"]["value"], 0);
    assert!(all_unresolved(&rows[extra]));
}

#[test]
fn css_reverses_paint_order_flutter_doubles_sigma_and_others_keep_the_radius() {
    let css = |v: V| {
        styles(
            "row",
            json!([fact("GTK/Gtk.text-shadow", v, Some("px"), 1)]),
        )
    };
    let shadow = || reference("shadow");
    let flutter = fact(
        "Flutter/painting.TextStyle.shadows",
        json!([{"offset":{"dx":1,"dy":0},"color":ink(),"blurSigma":2}]),
        Some("dp"),
        1,
    );
    let compose = fact(
        "Compose/androidx.compose.ui.text.TextStyle.shadow",
        json!({"offset":{"x":1,"y":0},"color":ink(),"blurRadius":4}),
        Some("px"),
        1,
    );
    let ios = fact(
        "iOS/UIKit.NSAttributedString.Key.shadow",
        json!({"shadowOffset":{"width":1,"height":0},"shadowColor":ink(),"shadowBlurRadius":4}),
        Some("dp"),
        1,
    );
    let rows = run(vec![
        hold("shadow", json!({"x":1,"y":0,"blur":4})),
        spread("inked", "shadow", json!({"color":ink()})),
        css(json!([shadow(), reference("inked")])),
        spread("clear", "shadow", json!({"color":undefined()})),
        spread("odd", "shadow", json!({"unknown":undefined()})),
        css(json!([reference("clear")])),
        css(json!([reference("odd")])),
        css(json!(vec![shadow(); 33])),
        styles("row", json!([flutter])),
        styles("row", json!([compose])),
        styles("row", json!([ios])),
    ]);
    let layers = &only(&rows[2])["layers"];
    assert_eq!(layers[0]["color"], "#0001feff");
    assert!(layers[1].is_object() && layers[1].get("color").is_none());
    for row in &rows[5..8] {
        assert!(unresolved(&value(row)[0]), "{row}");
    }
    for row in &rows[8..] {
        assert_eq!(only(row)["layers"][0]["blur"]["value"], 4);
    }
}

#[test]
fn later_view_parts_replace_in_place_and_retain_the_last_source() {
    let mut steps = Steps::default();
    steps.add(hold("last", fact("Qt/Item.scale", json!(0), None, 3)));
    steps.add(close("last.from"));
    steps.add(hold(
        "facts",
        json!([
            fact("Qt/Item.scale", number("NaN"), None, 1),
            fact("Qt/Item.rotation", json!(12), None, 1),
            reference("last"),
        ]),
    ));
    let result = steps.add(styles("result", reference("facts")));
    steps.add(hold("opaque", json!({"apply":returns("apply",json!(2))})));
    steps.add(close("opaque"));
    steps.add(spread(
        "hidden",
        "facts.0",
        json!({"value":reference("opaque")}),
    ));
    let replaced = steps.add(styles("row", refs(&["hidden", "last"])));
    let from = steps.add(same(
        reference("result.0.style.from"),
        reference("last.from"),
    ));
    steps.add(hold("css", fact("GTK/Gtk.opacity", json!(0.5), None, 1)));
    steps.add(spread("later", "css", json!({"value":0.9})));
    let widget = fact("GTK/Widget.opacity", json!(0.2), None, 1);
    let product = steps.add(styles(
        "row",
        json!([reference("css"), widget, reference("later")]),
    ));
    let bad = [
        json!(-1),
        json!(2),
        number("Infinity"),
        number("NaN"),
        V::Null,
        json!("1"),
    ]
    .map(|v| {
        steps.add(spread("bad", "css", json!({ "value": v })));
        steps.add(styles("row", refs(&["bad"])))
    });
    let rows = steps.run();
    let operations = |at: usize| &value(&rows[at])[0]["style"]["value"]["operations"];
    assert_eq!(operations(replaced), &json!([{"scale":{"x":0,"y":0}}]));
    assert_eq!(rows[from], json!(true));
    assert_eq!(
        operations(result),
        &json!([{"scale":{"x":0,"y":0}},{"rotate":{"degrees":12}}])
    );
    assert_eq!(only(&rows[product])["value"], json!(0.9 * 0.2));
    for at in bad {
        assert!(unresolved(&value(&rows[at])[0]), "{}", rows[at]);
    }
}

#[test]
fn axes_merge_by_tag_in_original_order_with_explicit_origins() {
    let input = "Flutter/painting.TextStyle.fontVariations";
    let rows = run(vec![
        // The weight comes first, so its place shows the original order.
        hold("axes", raw(r#"{"wght":500,"wdth":100}"#)),
        hold("map", fact(input, reference("axes"), None, 1)),
        styles(
            "row",
            json!([
                reference("map"),
                fact("Flutter/widgets.Icon.fill", json!(0), None, 1),
                fact("Flutter/widgets.Icon.weight", json!(600), None, 1),
            ]),
        ),
        styles(
            "row",
            json!([fact("GTK/Gtk.font-stretch", json!("condensed"), None, 1)]),
        ),
        spread("bad", "map", json!({"value":{"bad":1}})),
        styles("row", refs(&["bad"])),
    ]);
    let axes: V = list(&only(&rows[2])["axes"])
        .iter()
        .map(|axis| json!([axis["tag"], axis["value"], axis["origin"]]))
        .collect();
    assert_eq!(
        axes,
        json!([
            ["wght", 600, "explicit"],
            ["wdth", 100, "explicit"],
            ["FILL", 0, "explicit"]
        ])
    );
    assert_eq!(only(&rows[3])["axes"][0]["value"], 75);
    assert!(unresolved(&value(&rows[5])[0]));
}

#[test]
fn registry_precedence_direction_and_the_last_assignment_are_preserved() {
    let input = "ReactNative/ViewStyle.paddingLeft";
    let mut steps = Steps::default();
    steps.add(hold("left", fact(input, json!(8), Some("dp"), 1)));
    let writes = steps.add(call("style-facts.inputWrites", json!([input])));
    steps.add(spread("open", "left", json!({"swapSides":false})));
    let open = steps.add(styles("row", refs(&["open"])));
    let sides = [false, true].map(|swap| {
        let more = json!({"direction":"rtl","swapSides":swap});
        steps.add(spread("side", "left", more));
        steps.add(styles("row", refs(&["side"])))
    });
    let background = fact("macOS/AppKit.NSTextField.backgroundColor", ink(), None, 1);
    let draws = fact(
        "macOS/AppKit.NSTextField.drawsBackground",
        json!(true),
        None,
        1,
    );
    steps.add(hold("background", background));
    steps.add(hold("draws", draws));
    steps.add(spread("off", "draws", json!({"value":false})));
    let clear = steps.add(styles("row", refs(&["background", "draws", "off"])));
    let alone = steps.add(styles("row", refs(&["background"])));
    let moved = ["iOS", "macOS"].map(|platform| {
        let offset = fact(
            &format!("{platform}/SwiftUICore.View.offset(x:y:)"),
            json!({"x":dp(-1),"y":dp(0)}),
            None,
            1,
        );
        steps.add(styles("row", json!([offset])))
    });
    let rows = steps.run();
    let reason = |at: usize| said(&value(&rows[at])[0]["unresolvedStyle"]["reason"]);
    assert_eq!(
        value(&rows[writes]),
        &json!([{"property":"paddingStart","precedence":3},
            {"property":"paddingEnd","precedence":3}])
    );
    assert!(reason(open).contains("text direction"));
    for (at, property) in sides.into_iter().zip(["paddingEnd", "paddingStart"]) {
        let row = &value(&rows[at])[0];
        assert_eq!(row["style"]["property"], property);
        assert_eq!(row["precedence"], 3);
    }
    let cleared = &value(&rows[clear])[0]["style"]["value"]["value"];
    assert_eq!(cleared, "#00000000");
    assert!(reason(alone).contains("drawsBackground"));
    for at in moved {
        let x = &only(&rows[at])["operations"][0]["translate"]["x"];
        assert_eq!(x["value"], -1);
    }
}

#[test]
fn declared_parts_retain_last_origins_opaque_scalars_and_stretch_keys() {
    let mut steps = Steps::default();
    steps.add(hold("opaque", json!({})));
    steps.add(close("opaque"));
    let css = fact("GTK/Gtk.opacity", reference("opaque"), None, 1);
    steps.add(hold("last", fact("GTK/Gtk.opacity", json!(0), None, 3)));
    let widget = fact("GTK/Widget.opacity", json!(0.6), None, 1);
    let row = steps.add(styles("row", json!([css, widget, reference("last")])));
    let from = steps.add(same(reference("row.0.style.from"), reference("last.from")));
    let name = returns("name", json!("extra-condensed"));
    let stretch = json!({"toString":name,"opaque":reference("opaque")});
    steps.add(hold("named", fact("GTK/TextTag.stretch", stretch, None, 1)));
    let named = steps.add(styles("row", refs(&["named"])));
    let bad = [undefined(), json!("unknown"), json!(false)].map(|v| {
        steps.add(spread("bad", "named", json!({ "value": v })));
        steps.add(styles("row", refs(&["bad"])))
    });
    let rows = steps.run();
    assert_eq!(rows[from], json!(true));
    assert_eq!(value(&rows[row])[0]["style"]["value"]["value"], 0);
    assert_eq!(
        only(&rows[named])["axes"],
        json!([{"tag":"wdth","value":62.5,"origin":"explicit"}])
    );
    for at in bad {
        assert!(unresolved(&value(&rows[at])[0]), "{}", rows[at]);
    }
}

#[test]
fn registered_values_and_declaration_writes_agree_on_real_sdk_inputs() {
    let mut corners = json!({});
    for (n, corner) in ["topLeft", "topRight", "bottomRight", "bottomLeft"]
        .iter()
        .enumerate()
    {
        corners[format!("{corner}X")] = dp(n);
        corners[format!("{corner}Y")] = dp(n + 1);
    }
    let (none, unit) = (undefined, |unit: &str| json!(unit));
    let cases = json!([
        ["alignmentPosition", "Flutter/widgets.Image.alignment", 0,
            {"x":{"value":-1},"y":{"value":1}}, none()],
        ["cornerClip", "Flutter/widgets.ClipRRect.borderRadius", 0, corners, none()],
        ["flutterBlurRadius", "Flutter/painting.BoxDecoration.boxShadow", 2, 3, unit("dp")],
        ["flutterShadows", "Flutter/painting.TextStyle.shadows", none(),
            [{"offset":{"dx":0,"dy":2},"color":ink(),"blurSigma":2}], unit("dp")],
        ["attributedShadow", "iOS/UIKit.NSAttributedString.Key.shadow", none(),
            {"shadowOffset":{"width":2,"height":1},"shadowColor":ink(),"shadowBlurRadius":3},
            unit("dp")],
        ["cssShadows", "GTK/Gtk.text-shadow", none(), [{"x":0,"y":0,"blur":3}], unit("px")],
        ["roundedClip", "macOS/SwiftUICore.View.cornerRadius(_:antialiased:)", 0, 3, unit("dp")],
        ["translate", "iOS/SwiftUICore.View.offset(x:y:)", 0, {"x":dp(0),"y":dp(-3)}, none()],
    ]);
    let mut steps = Steps::default();
    for case in list(&cases) {
        steps.add(call("rust.registeredValue", json!([case[0]])));
        for arg in [case[3].clone(), undefined(), V::Null, json!(false)] {
            steps.add(call("rust.rustValue", json!([case[0], arg, case[4]])));
            let write = json!({"input":case[1],"index":case[2],"value":arg,"unit":case[4]});
            let reader = json!({"op":"declaration","action":"write"});
            steps.add(call("rust.call", json!([{"reader":reader,"value":write}])));
        }
    }
    let rows = steps.run();
    assert_eq!(rows.len(), list(&cases).len() * 9);
    for (case, rows) in list(&cases).iter().zip(rows.chunks(9)) {
        assert_eq!(value(&rows[0]), &json!(true), "{case}");
        let style = &value(&rows[2])["style"];
        assert!(style.is_object(), "{case}");
        assert_eq!(value(&rows[1]), &style["value"], "{case}");
        for pair in rows[3..].chunks(2) {
            assert_eq!(value(&pair[0]), &undefined(), "{case}");
            assert_eq!(value(&pair[1]), &V::Null, "{case}");
        }
    }
}

#[test]
fn tint_mode_uses_only_the_owning_class_and_keeps_the_tint() {
    let mut steps = Steps::default();
    steps.add(hold("tint", fact("Android/R.attr.tint", ink(), None, 1)));
    steps.add(close("tint.from"));
    let registered = steps.add(call("rust.registeredValue", json!(["owner"])));
    let from = |steps: &mut Steps, i: usize| {
        let path = format!("rows.{i}.style.from");
        steps.add(same(reference(&path), reference("tint.from")))
    };
    let known = [("ImageButton", "source-atop"), ("vector", "source-in")].map(|(owner, mode)| {
        steps.add(spread("owned", "tint", json!({ "owner": owner })));
        let at = steps.add(styles("rows", refs(&["owned"])));
        (mode, at, [0, 1].map(|i| from(&mut steps, i)))
    });
    steps.add(hold(
        "opaque",
        json!({"toString":returns("name",json!("ImageView"))}),
    ));
    steps.add(close("opaque"));
    let unknown = [
        undefined(),
        V::Null,
        json!(false),
        reference("opaque"),
        json!("imageview"),
        json!("source-in"),
        json!("unknown"),
    ]
    .map(|owner| {
        steps.add(spread("owned", "tint", json!({ "owner": owner })));
        let at = steps.add(styles("rows", refs(&["owned"])));
        (at, from(&mut steps, 1))
    });
    steps.add(spread(
        "wrong",
        "tint",
        json!({"value":"vector","owner":"ImageView"}),
    ));
    let wrong = steps.add(styles("rows", refs(&["wrong"])));
    let rows = steps.run();
    assert_eq!(value(&rows[registered]), &json!(false));
    for (mode, at, origins) in known {
        let written: V = list(value(&rows[at]))
            .iter()
            .map(|row| json!([row["style"]["property"], row["style"]["value"]]))
            .collect();
        assert_eq!(
            written,
            json!([
                ["contentTintColor", {"kind":"color","value":"#0001feff"}],
                ["contentTintMode", {"kind":"keyword","value":mode}],
            ])
        );
        for origin in origins {
            assert_eq!(rows[origin], json!(true));
        }
    }
    for (at, origin) in unknown {
        let found = list(value(&rows[at]));
        assert_eq!(found.len(), 3);
        assert_eq!(found[0]["style"]["value"]["value"], "#0001feff");
        assert_eq!(found[1]["style"]["property"], "contentTintMode");
        assert_eq!(found[1]["style"]["value"]["kind"], "unresolved");
        assert_eq!(rows[origin], json!(true));
        assert_eq!(found[2]["properties"], json!(["contentTintMode"]));
        assert!(said(&found[2]["unresolvedStyle"]["reason"]).contains("owning view class"));
    }
    assert!(unresolved(&value(&rows[wrong])[0]));
}
