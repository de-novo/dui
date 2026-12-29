use super::*;

fn registry() -> &'static V {
    read("rules/input/native.v1.json")
}

fn from() -> V {
    json!({"syntax": "inline", "text": "opacity: input", "location": {"file": "example.tsx", "line": 1, "column": 1, "start": 0, "end": 14}})
}
fn fact(input: impl Js, value: impl Js, unit: impl Js) -> V {
    let input = json!(input);
    let made = split(&input, "/");
    json!({"platform": made[0], "path": made[1], "value": value, "unit": unit, "from": from()})
}
fn color() -> V {
    json!([0, 1, 254, 255])
}
fn compose() -> V {
    json!({"offset": {"x": -2, "y": 1}, "color": color(), "blurRadius": 5})
}
fn flutter() -> V {
    json!({"offset": {"dx": -2, "dy": 1}, "color": color(), "blurSigma": 2.5})
}
fn gtk() -> V {
    json!({"x": -2, "y": 1, "color": color(), "blur": 5})
}
fn attributed() -> V {
    json!({"shadowOffset": {"width": -2, "height": 1}, "shadowColor": color(), "shadowBlurRadius": 5})
}
fn shadow_facts() -> V {
    json!({"composeShadow": [compose(), "px"], "flutterShadows": [[flutter()], "dp"], "cssShadows": [[gtk()], "px"], "attributedShadow": [attributed(), "dp"]})
}
fn shadow_groups() -> V {
    json!({"androidShadow": [fact("Android/R.attr.shadowRadius", 5, "px"), fact("Android/R.attr.shadowColor", color(), undef()), fact("Android/R.attr.shadowDx", -2, "px"), fact("Android/R.attr.shadowDy", 1, "px")], "reactNativeShadow": [fact("ReactNative/TextStyle.textShadowOffset", json!({"width": -2, "height": 1}), "dp"), fact("ReactNative/TextStyle.textShadowColor", color(), undef()), fact("ReactNative/TextStyle.textShadowRadius", 5, "dp")], "labelShadow": [fact("iOS/UIKit.UILabel.shadowOffset", json!({"width": -2, "height": 1}), "dp"), fact("iOS/UIKit.UILabel.shadowColor", color(), undef())]})
}
fn layer(unit: impl Js) -> V {
    json!({"x": {"value": -2, "unit": unit}, "y": {"value": 1, "unit": unit}, "blur": {"value": 5, "unit": unit}, "color": "#0001feff"})
}
#[test]
fn shadow_groups_combine_every_field_and_reject_a_lone_field() {
    for row2 in list(&pairs(&shadow_groups())) {
        let mut expected = layer(&row2[1][0]["unit"]);
        if row2[0] == "labelShadow" {
            expected["blur"]["value"] = json!(0);
        }
        same!(convert_element(&row2[1]), {"style": [{"property": "textShadow", "from": from(), "value": {"kind": "textShadows", "layers": [expected]}}], "unresolvedStyle": []});
        for field in list(&row2[1]) {
            same!(size(&convert_element(json!([field]))["unresolvedStyle"]), 1);
        }
    }
    for row3 in list(&pairs(&shadow_facts())) {
        let entry = find(&registry()["entries"], |e| equal(&e["kind"], &row3[0]));
        same!(convert_element(json!([fact(&entry["input"], &row3[1][0], &row3[1][1])]))["style"][0]["value"], {"kind": "textShadows", "layers": [layer(&row3[1][1])]});
    }
}

#[test]
fn shadow_inputs_keep_paint_order_current_ink_zero_blur_and_explicit() {
    let gtk_input = "GTK/Gtk.text-shadow";
    let flutter_input = "Flutter/painting.TextStyle.shadows";
    let made4 = convert_element(json!([
        fact(gtk_input, json!([gtk(), {"x": 0, "y": 0, "blur": 0}]), "px"),
        fact(
            flutter_input,
            json!([
                flutter(),
                with(flutter(), json!({"color": [255, 0, 0, 32]}))
            ]),
            "dp"
        ),
        fact(flutter_input, json!([]), "dp"),
        fact(gtk_input, json!([]), "px")
    ]));
    same!(made4["unresolvedStyle"], []);
    let zero = json!({"value": 0, "unit": "px"});
    same!(each_of(&made4["style"], |d| d["value"]["layers"].clone()), [[{"x": zero, "y": zero, "blur": zero}, layer("px")], [layer("dp"), with(layer("dp"), json!({"color": "#ff000020"}))], [], []]);
}

#[test]
fn a_malformed_shadow_layer_keeps_the_entire_fact_unresolved() {
    let flutter_input = "Flutter/painting.TextStyle.shadows";
    let gtk_input = "GTK/Gtk.text-shadow";
    let compose_input = "Compose/androidx.compose.ui.text.TextStyle.shadow";
    let attributed_input = "iOS/UIKit.NSAttributedString.Key.shadow";
    let facts = json!([
        fact(attributed_input, attributed(), "pt"),
        fact(
            attributed_input,
            with(attributed(), json!({"shadowColor": null})),
            "dp"
        ),
        fact(
            attributed_input,
            with(attributed(), json!({"shadowOffset": {"width": 0}})),
            "dp"
        ),
        fact(
            attributed_input,
            with(attributed(), json!({"shadowBlurRadius": -1})),
            "dp"
        ),
        fact(
            gtk_input,
            json!([gtk(), with(gtk(), json!({"spread": 2}))]),
            "px"
        ),
        fact(
            gtk_input,
            json!([gtk(), with(gtk(), json!({"blur": -1}))]),
            "px"
        ),
        fact(
            gtk_input,
            json!([gtk(), with(gtk(), json!({"x": {"$number": "NaN"}}))]),
            "px"
        ),
        fact(
            gtk_input,
            json!([gtk(), with(gtk(), json!({"color": null}))]),
            "px"
        ),
        fact(gtk_input, vec![gtk(); 33], "px"),
        fact(gtk_input, "1px 1px red", "px"),
        fact(compose_input, NULL, "px"),
        fact(
            compose_input,
            with(compose(), json!({"offset": {"x": 1}})),
            "px"
        ),
        fact(
            compose_input,
            with(compose(), json!({"blurRadius": {"$number": "infinity"}})),
            "px"
        ),
        fact(compose_input, compose(), "dp"),
        fact(flutter_input, json!([flutter()]), "px"),
        fact(
            flutter_input,
            json!([with(flutter(), json!({"blurSigma": "2"}))]),
            "dp"
        ),
        fact(
            flutter_input,
            json!([with(flutter(), json!({"blurSigma": f64::MAX}))]),
            "dp"
        ),
        fact(
            flutter_input,
            json!([with(flutter(), json!({"color": [1, 2, 3, 256]}))]),
            "dp"
        ),
        fact(
            flutter_input,
            json!([flutter(), with(flutter(), json!({"offset": null}))]),
            "dp"
        )
    ]);
    let made5 = convert_element(&facts);
    same!(made5["style"], []);
    same!(size(&made5["unresolvedStyle"]), size(&facts));
    for row6 in list(&made5["unresolvedStyle"]) {
        let origin = without(&row6, &["reason"]);
        assert!(truthy(&row6["reason"]));
        same!(origin, from());
    }
    same!(
        size(
            &convert_element(json!([fact(gtk_input, vec![gtk(); 32], "px")]))["style"][0]["value"]
                ["layers"]
        ),
        32
    );
}

#[test]
fn text_shadow_groups_preserve_order_and_do_not_mix_facts_from() {
    let other = with(
        from(),
        json!({"location": with(from()["location"].clone(), json!({"line": 2, "start": 20, "end": 34}))}),
    );
    let made7 = shadow_groups()["reactNativeShadow"].clone();
    let transparent = with(made7[1].clone(), json!({"value": [1, 2, 3, 0]}));
    let second = each_of(
        &json!([
            transparent,
            with(made7[2].clone(), json!({"value": 0})),
            made7[0]
        ]),
        |f| with(f.clone(), json!({"from": other})),
    );
    let made8 = convert_element(cat(&[
        json!([
            made7[2],
            made7[1],
            made7[0],
            fact("ReactNative/ViewStyle.opacity", 0.5, undef())
        ]),
        second.clone(),
    ]));
    same!(made8["unresolvedStyle"], []);
    same!(
        each_of(&made8["style"], |s| s["property"].clone()),
        ["textShadow", "opacity", "textShadow"]
    );
    same!(made8["style"][0]["from"], from());
    same!(made8["style"][2]["from"], other);
    same!(
        made8["style"][2]["value"]["layers"],
        [with(
            layer("dp"),
            json!({"blur": {"value": 0, "unit": "dp"}, "color": "#01020300"})
        )]
    );
    for facts in list(&json!([
        [
            made7[0],
            made7[1],
            with(made7[2].clone(), json!({"from": other}))
        ],
        [made7[0], made7[1], made7[1], made7[2]],
        [
            made7[0],
            made7[1],
            with(made7[2].clone(), json!({"value": -1}))
        ],
        [
            with(made7[0].clone(), json!({"value": {"height": 1}})),
            made7[1],
            made7[2]
        ],
        [
            with(
                made7[0].clone(),
                json!({"value": {"width": 1, "height": 2, "z": 0}})
            ),
            made7[1],
            made7[2]
        ],
        [
            made7[0],
            with(made7[1].clone(), json!({"unit": "dp"})),
            made7[2]
        ],
        [
            made7[0],
            made7[1],
            with(made7[2].clone(), json!({"unit": "px"}))
        ],
        cat(&[
            json!([made7[0], made7[1]]),
            slice(&shadow_groups()["androidShadow"], 0, Some(1))
        ])
    ])) {
        let result = convert_element(&facts);
        same!(result["style"], []);
        same!(
            each_of(&result["unresolvedStyle"], |row9| {
                let source = without(&row9, &["reason"]);
                {
                    says(&row9["reason"], &["native text shadow"]);
                    source
                }
            }),
            each_of(&facts, |f| f["from"].clone())
        );
    }
}

#[test]
fn a_nil_uilabel_shadow_color_clears_the_label_shadow_without() {
    let ink = fact("iOS/UIKit.UILabel.shadowColor", NULL, undef());
    same!(convert_element(json!([ink])), {"style": [{"property": "textShadow", "from": from(), "value": {"kind": "textShadows", "layers": []}}], "unresolvedStyle": []});
    same!(
        size(
            &convert_element(json!([with(ink.clone(), json!({"value": undef()}))]))["unresolvedStyle"]
        ),
        1
    );
}

/// The bytes of a file that a location names.
fn text_at<'a>(xml: &'a str, location: &V) -> &'a str {
    &xml[num(&location["start"]) as usize..num(&location["end"]) as usize]
}
/// Each child of a stack starts in the first cell. Its own opening tag supplies both spans.
fn frame_cell(xml: &str, index: usize, file: impl Js) -> V {
    let file = preset(file, "res/layout/main.xml");
    let text = "<TextView";
    let (start, _) = xml.match_indices(text).nth(index).expect("a text view");
    let prefix = &xml[..start];
    let column = prefix
        .rsplit('\n')
        .next()
        .expect("a line")
        .encode_utf16()
        .count()
        + 1;
    let location = json!({"file": file, "line": prefix.split('\n').count(), "column": column, "start": start, "end": start + text.len()});
    let cell = |property: &str| json!({"property": property, "value": {"kind": "number", "value": 1}, "from": {"syntax": "inline", "text": text, "location": location}});
    json!([cell("gridColumnStart"), cell("gridRowStart")])
}

#[test]
fn android_xml_leaves_unrelated_children_and_a_lone_unaligned_frame() {
    for row11 in list(&json!([
        ["LinearLayout", 2],
        ["com.example.Container", 2],
        ["FrameLayout", 1]
    ])) {
        let xml = format!(
            r#"<{} xmlns:a="http://schemas.android.com/apk/res/android">{}</{}>"#,
            say(&row11[0]),
            r#"<TextView a:alpha=".6"/>"#.repeat(num(&row11[1]) as usize),
            say(&row11[0])
        );
        let made12 = android_layout("layout.xml", &xml, undef());
        let children = slice(&made12, 1, None);
        same!(size(&children), row11[1]);
        assert!(
            !list(&made12[0]["style"])
                .iter()
                .any(|d| word(&d["property"]).starts_with("grid") || d["value"]["value"] == "grid")
        );
        for child in list(&children) {
            let mut expected = vec![json!(["opacity", 0.6])];
            if row11[0] == "LinearLayout" {
                expected.push(json!(["alignSelf", "baseline"]));
            }
            same!(
                each_of(&child["style"], |d| json!([
                    d["property"],
                    d["value"]["value"]
                ])),
                expected
            );
            same!(child["unresolvedStyle"], []);
        }
    }
}

#[test]
fn android_xml_combines_literal_shadow_attributes_per_element_with() {
    let attrs = r##"a:shadowDy="1"
    a:shadowColor="#ff0001fe" a:alpha=".6" a:shadowDx="-2" a:shadowRadius="5""##;
    let xml = format!(
        r##"<FrameLayout xmlns:a="http://schemas.android.com/apk/res/android">
  <TextView a:text="거리" {attrs}/>
  <TextView {}/>
  <TextView a:shadowDx="-2"/><TextView a:shadowColor="#000" a:shadowDy="1" a:shadowRadius="5"/>
</FrameLayout>"##,
        attrs.replacen(r#"Radius="5""#, r#"Radius="0""#, 1)
    );
    let made13 = android_layout("layout.xml", &xml, undef());
    same!(made13[1]["unresolvedStyle"], []);
    same!(
        each_of(&made13[1]["style"], |s| s["property"].clone()),
        ["opacity", "textShadow", "gridColumnStart", "gridRowStart"]
    );
    same!(
        slice(&made13[1]["style"], 2, None),
        frame_cell(&xml, 0, "layout.xml")
    );
    same!(
        slice(&made13[2]["style"], 2, None),
        frame_cell(&xml, 1, "layout.xml")
    );
    let shadow = made13[1]["style"][1].clone();
    same!(shadow["value"], {"kind": "textShadows", "layers": [layer("px")]});
    let made14 = shadow["from"].clone();
    same!(made14["text"], attrs);
    same!(made14["location"]["line"], 2);
    same!(
        made14["location"]["column"],
        xml.lines()
            .nth(1)
            .and_then(|line| line.split_once("a:shadowDy"))
            .map(|(before, _)| before.encode_utf16().count())
            .map(|at| at + 1)
    );
    same!(text_at(&xml, &made14["location"]), attrs);
    same!(made13[2]["style"][1]["value"], {"kind": "textShadows", "layers": []});
    same!(made13[3]["style"], frame_cell(&xml, 2, "layout.xml"));
    same!(made13[4]["style"], frame_cell(&xml, 3, "layout.xml"));
    same!(
        json!([
            size(&made13[3]["unresolvedStyle"]),
            size(&made13[4]["unresolvedStyle"])
        ]),
        [1, 3]
    );
    for broken in list(&json!(["-1", "5dp", "5px", "@dimen/blur", "#abc"])) {
        let made15 = android_layout(
            "layout.xml",
            xml.replacen(r#"Radius="5""#, &format!(r#"Radius="{}""#, word(broken)), 1),
            undef(),
        );
        same!(
            each_of(&made15[1]["style"], |s| s["property"].clone()),
            ["opacity", "gridColumnStart", "gridRowStart"]
        );
        same!(
            slice(&made15[1]["style"], 1, None),
            frame_cell(&xml, 0, "layout.xml")
        );
        same!(size(&made15[1]["unresolvedStyle"]), 4);
        same!(
            made15[1]["unresolvedStyle"][3]["text"],
            format!(r#"a:shadowRadius="{}""#, say(&broken))
        );
    }
}

#[test]
fn vector_paint_inputs_convert_platform_constants_switches_dashes_and() {
    let result = convert_element(json!([
        fact("Android/R.attr.fillType", "evenOdd", undef()),
        fact(
            "Compose/androidx.compose.ui.graphics.vector.VectorPath.pathFillType",
            "NonZero",
            undef()
        ),
        fact("iOS/SwiftUICore.FillStyle.isEOFilled", true, undef()),
        fact("Flutter/dart:ui.Paint.isAntiAlias", false, undef()),
        fact("Android/R.attr.strokeWidth", 1.5, undef()),
        fact("Flutter/dart:ui.Paint.strokeWidth", 2, "dp"),
        fact("Android/R.attr.trimPathStart", 0.25, undef()),
        fact("macOS/QuartzCore.CAShapeLayer.strokeEnd", 1, undef()),
        fact("Android/R.attr.trimPathOffset", -0.5, undef()),
        fact(
            "iOS/QuartzCore.CAShapeLayer.lineDashPattern",
            json!([4, 0]),
            "dp"
        ),
        fact("iOS/QuartzCore.CAShapeLayer.lineDashPattern", NULL, undef())
    ]));
    same!(result["unresolvedStyle"], []);
    same!(each_of(&result["style"], |row16| json!([row16["property"], or(&row16["value"]["dashes"], &row16["value"]["value"]).clone()])), [["fillRule", "evenodd"], ["fillRule", "nonzero"], ["fillRule", "evenodd"], ["edgeRendering", "crisp"], ["strokeWidth", 1.5], ["strokeWidth", 2], ["pathTrimStart", 0.25], ["pathTrimEnd", 1], ["pathTrimOffset", -0.5], ["strokeDashArray", [{"value": 4, "unit": "dp"}, {"value": 0, "unit": "dp"}]], ["strokeDashArray", "none"]]);
    same!(
        each_of(&slice(&result["style"], 4, Some(6)), |row17| row17["value"]
            ["unit"]
            .clone()),
        ["px", "dp"]
    );
    let bad = json!([
        fact("Android/R.attr.fillType", "toString", undef()),
        fact("Android/R.attr.fillType", "evenodd", undef()),
        fact("Android/R.attr.strokeWidth", 1.5, "dp"),
        fact("Flutter/dart:ui.Paint.strokeWidth", 0, "dp"),
        fact("Android/R.attr.trimPathEnd", 1.5, undef()),
        fact(
            "iOS/QuartzCore.CAShapeLayer.lineDashPattern",
            json!([0, 0]),
            "dp"
        ),
        fact("iOS/SwiftUICore.FillStyle.isEOFilled", 1, undef())
    ]);
    let unresolved = convert_element(&bad);
    same!(unresolved["style"], []);
    same!(size(&unresolved["unresolvedStyle"]), size(&bad));
}

#[test]
fn android_vector_drawables_read_fill_rules_switches_and_path_numbers() {
    let xml = r##"<vector xmlns:a="http://schemas.android.com/apk/res/android">
 <path a:fillType="evenOdd" a:strokeLineCap="round" a:strokeWidth="2" a:trimPathEnd="0.5"
   a:fillColor="#102030" a:strokeLineJoin="@string/join"/>
 <bitmap a:antialias="false"/>
</vector>"##;
    let made18 = android_layout("res/drawable/check.xml", xml, undef());
    same!(
        each_of(&made18[1]["style"], |row19| json!([
            row19["property"],
            row19["value"]["value"]
        ])),
        [
            ["fillRule", "evenodd"],
            ["strokeLineCap", "round"],
            ["strokeWidth", 2],
            ["pathTrimEnd", 0.5],
            ["fillPaint", "#102030ff"]
        ]
    );
    same!(
        made18[1]["unresolvedStyle"][0]["text"],
        r#"a:strokeLineJoin="@string/join""#
    );
    same!(made18[2]["style"][0]["value"], {"kind": "keyword", "value": "crisp"});
}

#[test]
fn unsupported_semantics_units_and_expressions_stay_unresolved_with() {
    let facts = json!([
        fact(
            "Compose/androidx.compose.ui.graphics.Color.alpha",
            0.3,
            undef()
        ),
        fact("Android/R.attr.alpha", 1.01, undef()),
        fact("Flutter/widgets.SizedBox.width", 4, undef()),
        fact("ReactNative/ViewStyle.paddingTop", -1, "dp"),
        fact("ReactNative/ViewStyle.width", 4, "px"),
        fact("Qt/Item.opacity", "user.value", undef()),
        fact(
            "ReactNative/TextStyle.color",
            json!([1, 2, 3, 256]),
            undef()
        ),
        fact("GPUI/Style.aspect_ratio", 0, undef()),
        fact("iOS/UIKit.UIView.alpha", json!({"$number": "NaN"}), undef())
    ]);
    let result = convert_element(&facts);
    same!(result["style"], []);
    same!(size(&result["unresolvedStyle"]), size(&facts));
    for row20 in list(&result["unresolvedStyle"]) {
        let origin = without(&row20, &["reason"]);
        assert!(truthy(&row20["reason"]));
        same!(origin, from());
    }
}

#[test]
fn input_order_signed_margins_explicit_units_and_zero_are_preserved() {
    let made21 = convert_element(json!([
        fact("Android/R.attr.layout_marginStart", -8, "px"),
        fact("Compose/androidx.compose.ui.draw.AlphaKt.alpha", 0, undef()),
        fact("iOS/UIKit.UIView.alpha", 1, undef())
    ]));
    same!(each_of(&keep(&made21["style"], |row22| row22["property"] != "clipShape"), |s| s["value"].clone()), [{"kind": "length", "value": -8, "unit": "px"}, {"kind": "number", "value": 0}, {"kind": "number", "value": 1}]);
}

#[test]
fn android_xml_preserves_namespaces_unicode_spans_resource_gaps_and() {
    let xml = r##"<FrameLayout xmlns:a="http://schemas.android.com/apk/res/android" xmlns:t="urn:tools" a:layout_width="48dp">
 <TextView a:text="한글 &amp; 📐" t:alpha="1" a:alpha="0.5"
   a:textSize="14sp" a:textColor="#80123456" a:background="@drawable/card"/>
</FrameLayout>"##;
    let made23 = android_layout("res/layout/main.xml", xml, undef());
    same!(made23[0]["parent"], null);
    same!(made23[0]["style"][0]["value"], {"kind": "length", "value": 48, "unit": "dp"});
    same!(made23[1]["parent"], 0);
    same!(made23[1]["attributes"]["urn:tools alpha"], "1");
    same!(each_of(&made23[1]["style"], |d| d["value"].clone()), [{"kind": "number", "value": 0.5}, {"kind": "length", "value": 14, "unit": "sp"}, {"kind": "color", "value": "#12345680"}]);
    same!(
        made23[1]["unresolvedStyle"][0]["text"],
        r#"a:background="@drawable/card""#
    );
    for row24 in list(&made23[1]["style"]) {
        same!(
            text_at(xml, &row24["from"]["location"]),
            row24["from"]["text"]
        );
        let place = &row24["from"]["location"];
        let line = xml
            .lines()
            .nth(num(&place["line"]) as usize - 1)
            .expect("a line");
        let after: String = line
            .chars()
            .skip(num(&place["column"]) as usize - 1)
            .collect();
        assert!(after.starts_with(word(&row24["from"]["text"])), "{after}");
    }
}

#[test]
fn only_a_framework_multiple_choice_indicator_selects_the_box_on() {
    let xml = r##"<FrameLayout xmlns:a="http://schemas.android.com/apk/res/android">
    <CheckedTextView a:checkMark="?android:attr/listChoiceIndicatorMultiple" a:checked="true" a:checkMarkTint="#80345678"/>
    <CheckedTextView a:checkMark="?attr/listChoiceIndicatorMultiple" a:checked="true"/>
    <CheckedTextView a:checkMark="@drawable/own" a:checked="true"/>
    <CheckedTextView a:checked="true" a:checkMarkTint="#abcdef"/>
  </FrameLayout>"##;
    let made25 = android_layout("res/layout/choices.xml", xml, undef());
    same!(made25[1]["control"]["variant"], "multiple-choice");
    same!(made25[1]["control"]["state"], ["checked"]);
    let made26 = made25[1]["control"]["parts"].clone();
    same!(made26[0]["part"], "mark");
    same!(made26[0]["style"][0]["property"], "contentTintColor");
    same!(made26[0]["style"][0]["value"]["value"], "#34567880");
    same!(
        made26[0]["style"][0]["from"]["text"],
        r##"a:checkMarkTint="#80345678""##
    );
    // Choosing the framework shape does not resolve the app's theme drawable.
    same!(
        made25[1]["parts"][0]["unresolvedStyle"][0]["text"],
        r#"a:checkMark="?android:attr/listChoiceIndicatorMultiple""#
    );
    for row in list(&json!([made25[2], made25[3], made25[4]])) {
        same!(row["control"]["variant"], "checked-text");
    }
}

#[test]
fn android_xml_rejects_dtds_and_malformed_markup() {
    for xml in list(&json!([
        r#"<!DOCTYPE node [<!ENTITY value "test">]><node/>"#,
        "<node>"
    ])) {
        let layout = json!({"$export": "scripts/platforms/android.mjs#androidLayout"});
        let called = call("$call", json!([null, layout, ["test.xml", xml]]));
        assert!(known(&called["error"]), "{xml}: {called}");
    }
}

#[test]
fn android_xml_ranks_shorthand_attributes_by_documented_precedence() {
    let xml = r#"<LinearLayout xmlns:a="http://schemas.android.com/apk/res/android"
  a:paddingTop="2dp" a:padding="8dp" a:paddingStart="4dp">
  <TextView a:layout_marginStart="1dp" a:layout_marginHorizontal="2dp" a:textStyle="bold"
    a:fontFamily="sans-serif-medium" a:rotation="15" a:scaleX="2" a:scaleY="2" a:translationX="4dp"/>
  <TextView a:padding="@dimen/gutter" a:paddingTop="3dp" a:rotation="15" a:scaleX="2"/>
</LinearLayout>"#;
    let made27 = android_layout("res/layout/main.xml", xml, undef());
    same!(made27[0]["unresolvedStyle"], []);
    fn winner(element: impl Js, property: impl Js) -> V {
        let element = json!(element);
        let property = json!(property);
        from_end(
            &keep(&element["style"], |d| equal(&d["property"], &property)),
            1,
        )["value"]
            .clone()
    }
    same!(winner(&made27[0], "paddingTop"), {"kind": "length", "value": 8, "unit": "dp"});
    same!(winner(&made27[0], "paddingStart"), {"kind": "length", "value": 4, "unit": "dp"});
    same!(winner(&made27[0], "paddingEnd"), {"kind": "length", "value": 8, "unit": "dp"});
    // marginStart and marginHorizontal have no documented order, so both stay unresolved.
    assert!(!known(&winner(&made27[1], "marginStart")));
    same!(winner(&made27[1], "marginEnd"), {"kind": "length", "value": 2, "unit": "dp"});
    same!(winner(&made27[1], "fontFamily"), {"kind": "keyword", "value": "sans-serif-medium"});
    same!(winner(&made27[1], "transform"), {"kind": "transforms", "operations": [{"scale": {"x": 2, "y": 2}}, {"rotate": {"degrees": 15}}, {"translate": {"x": {"value": 4, "unit": "dp"}, "y": {"value": 0, "unit": "px"}}}]});
    assert!(
        list(&made27[1]["unresolvedStyle"])
            .iter()
            .any(|u| u["text"] == r#"a:layout_marginStart="1dp""#)
    );
    // An unresolved `padding` outranks paddingTop. A view scales before it rotates, as
    // `RenderProperties` documents, so a non-uniform scale is exact too.
    assert!(!known(&winner(&made27[2], "paddingTop")));
    same!(winner(&made27[2], "transform")["operations"], [{"scale": {"x": 2, "y": 1}}, {"rotate": {"degrees": 15}}]);
    same!(size(&made27[2]["unresolvedStyle"]), 2);
}

fn winner_of(element: impl Js, property: impl Js) -> V {
    let element = json!(element);
    let property = json!(property);
    from_end(
        &keep(&element["style"], |d| equal(&d["property"], &property)),
        1,
    )["value"]
        .clone()
}
fn keyword(value: impl Js) -> V {
    json!({"kind": "keyword", "value": value})
}
#[test]
fn android_xml_sizes_include_padding_once_per_element_even_with_an() {
    // R.attr.padding: "A view's size will include its padding."
    let xml = r#"<LinearLayout xmlns:a="http://schemas.android.com/apk/res/android"
  a:layout_width="100dp" a:layout_height="40dp" a:padding="16dp">
  <TextView a:layout_width="@dimen/w" a:layout_height="wrap_content" a:padding="4dp"/>
</LinearLayout>"#;
    let made28 = android_layout("res/layout/main.xml", xml, undef());
    same!(made28[0]["unresolvedStyle"], []);
    same!(
        each_of(
            &keep(&made28[0]["style"], |d| d["property"] == "boxSizing"),
            |d| d["value"].clone()
        ),
        [keyword("border-box")]
    );
    same!(winner_of(&made28[1], "boxSizing"), keyword("border-box"));
    assert!(!known(&winner_of(&made28[1], "width")));
    same!(size(&made28[1]["unresolvedStyle"]), 1);
}

#[test]
fn android_xml_reports_assessed_gaps_and_accepts_inert_constants() {
    let xml = r#"<FrameLayout xmlns:a="http://schemas.android.com/apk/res/android">
  <TextView a:paddingLeft="16dp" a:visibility="visible"/>
  <TextView a:lineSpacingMultiplier="1.5" a:lineSpacingExtra="2dp"/>
</FrameLayout>"#;
    let made29 = android_layout("res/layout/main.xml", xml, undef());
    same!(made29[1]["style"], frame_cell(xml, 0, undef()));
    same!(
        each_of(&made29[1]["unresolvedStyle"], |u| json!([
            u["text"],
            u["reason"]
        ])),
        [[
            r#"a:paddingLeft="16dp""#,
            "It names a physical side, and the facts do not include the text direction"
        ]]
    );
    // Line pitch is extra + multiplier × font height.
    same!(made29[2]["unresolvedStyle"], []);
    same!(winner_of(&made29[2], "lineHeightMultiple"), {"kind": "number", "value": 1.5});
    same!(winner_of(&made29[2], "lineSpacing"), {"kind": "length", "value": 2, "unit": "dp"});
}

#[test]
fn android_xml_lineheight_overrides_linespacingextra() {
    let xml = r#"<FrameLayout xmlns:a="http://schemas.android.com/apk/res/android">
  <TextView a:lineSpacingExtra="8dp" a:lineHeight="24sp"/>
  <TextView a:lineSpacingExtra="8dp" a:lineHeight="@dimen/line"/>
</FrameLayout>"#;
    let made30 = android_layout("res/layout/main.xml", xml, undef());
    same!(made30[1]["unresolvedStyle"], []);
    same!(
        each_of(&made30[1]["style"], |d| json!([
            d["property"],
            d["value"]["value"]
        ])),
        [
            ["lineHeight", 24],
            ["lineHeightMode", "between"],
            ["gridColumnStart", 1],
            ["gridRowStart", 1]
        ]
    );
    same!(
        slice(&made30[1]["style"], 2, None),
        frame_cell(xml, 0, undef())
    );
    same!(made30[2]["style"], frame_cell(xml, 1, undef()));
    same!(
        sorted(&each_of(&made30[2]["unresolvedStyle"], |u| u["text"].clone())),
        [
            r#"a:lineHeight="@dimen/line""#,
            r#"a:lineSpacingExtra="8dp""#
        ]
    );
}

#[test]
fn android_xml_tint_mode_defaults_by_owner_src_atop_for_imageview_src() {
    let xml = r##"<FrameLayout xmlns:a="http://schemas.android.com/apk/res/android">
  <ImageView a:tint="#80ff0000"/>
  <ImageView a:tint="#80ff0000" a:tintMode="src_in"/>
  <com.example.Badge a:tint="#80ff0000"/>
</FrameLayout>"##;
    let made31 = android_layout("res/layout/main.xml", xml, undef());
    same!(
        winner_of(&made31[1], "contentTintMode"),
        keyword("source-atop")
    );
    same!(
        winner_of(&made31[2], "contentTintMode"),
        keyword("source-in")
    );
    same!(
        json!([made31[1]["unresolvedStyle"], made31[2]["unresolvedStyle"]]),
        [[], []]
    );
    // An owner the registry does not list keeps the colour and leaves the mode unresolved.
    same!(winner_of(&made31[3], "contentTintColor"), {"kind": "color", "value": "#ff000080"});
    same!(
        winner_of(&made31[3], "contentTintMode")["kind"],
        "unresolved"
    );
    same!(size(&made31[3]["unresolvedStyle"]), 1);
    let vector =
        r##"<vector xmlns:a="http://schemas.android.com/apk/res/android" a:tint="#80ff0000"/>"##;
    same!(
        winner_of(
            &android_layout("res/drawable/v.xml", vector, undef())[0],
            "contentTintMode"
        ),
        keyword("source-in")
    );
}

#[test]
fn android_xml_start_and_middle_ellipses_depend_on_the_line_limit() {
    let xml = r#"<FrameLayout xmlns:a="http://schemas.android.com/apk/res/android">
  <TextView a:ellipsize="middle" a:maxLines="2"/>
  <TextView a:ellipsize="middle" a:maxLines="@integer/lines"/>
  <TextView a:ellipsize="end" a:maxLines="2"/>
</FrameLayout>"#;
    let made32 = android_layout("res/layout/main.xml", xml, undef());
    same!(winner_of(&made32[1], "inlineTruncation"), keyword("clip"));
    assert!(!known(&winner_of(&made32[1], "truncationPosition")));
    assert!(!known(&winner_of(&made32[2], "inlineTruncation")));
    same!(size(&made32[2]["unresolvedStyle"]), 2);
    same!(winner_of(&made32[3], "truncationPosition"), keyword("end"));
}

#[test]
fn android_xml_ignores_a_negative_margin_shorthand_instead_of_letting() {
    // MarginLayoutParams applies layout_margin only when it is >= 0.
    let xml = r#"<FrameLayout xmlns:a="http://schemas.android.com/apk/res/android">
  <View a:layout_margin="-8dp" a:layout_marginTop="4dp"/>
</FrameLayout>"#;
    let made33 = android_layout("res/layout/main.xml", xml, undef());
    assert!(
        !list(&made33[1]["style"])
            .iter()
            .any(|d| equal(&d["value"]["value"], &json!(-8)))
    );
    assert!(!known(&winner_of(&made33[1], "marginTop")));
}

#[test]
fn android_xml_keeps_an_unresolved_pivot_as_unresolved_not_the_centre() {
    let xml = r#"<FrameLayout xmlns:a="http://schemas.android.com/apk/res/android">
  <View a:rotation="30" a:transformPivotX="@dimen/pivot" a:transformPivotY="4dp"/>
</FrameLayout>"#;
    let made34 = android_layout("res/layout/main.xml", xml, undef());
    same!(
        winner_of(&made34[1], "transformOriginX")["kind"],
        "unresolved"
    );
    same!(winner_of(&made34[1], "transformOriginY"), {"kind": "length", "value": 4, "unit": "dp"});
    same!(size(&made34[1]["unresolvedStyle"]), 1);
}
