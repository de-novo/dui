//! Observe style and diagnostic source identity at the converter boundary.
use super::*;
fn source() -> V {
    json!({"syntax":"inline","text":"source","location":{"file":"test","line":2,"column":1,"start":1,"end":3}})
}
fn fact(platform: &str, path: &str, value: V) -> V {
    json!({"platform":platform,"path":path,"value":value,"from":source()})
}
fn styles(input: Vec<V>) -> V {
    json!(["observeStyle", [input]])
}
fn dp(value: i32) -> V {
    json!({"value":value,"unit":"dp"})
}
#[test]
fn sources_sides_and_group_rejections() {
    let mut alpha = fact("Android", "R.attr.alpha", json!(0.5));
    alpha["from"]["text"] = json!("second");
    let mut side = fact("Android", "R.attr.childIndicatorStart", json!(4));
    side["unit"] = json!("dp");
    let mut rtl = side.clone();
    rtl["direction"] = json!("rtl");
    let mut pivot = fact("Qt", "Item.transformOrigin", json!(null));
    pivot["problem"] = json!("unknown pivot");
    let path = "SwiftUI.Grid.init(alignment:horizontalSpacing:verticalSpacing:content:)";
    let grid = fact(
        "iOS",
        path,
        json!({"horizontalSpacing":{"value":null},"verticalSpacing":{"value":null}}),
    );
    let rows = run(vec![
        json!(["@styles.inputWrites", []]),
        styles(vec![
            fact("Android", "R.attr.transformPivotX", json!("missing")),
            alpha,
        ]),
        json!([
            "@styles.inputWrites",
            ["Android/R.attr.childIndicatorStart"]
        ]),
        styles(vec![side]),
        styles(vec![rtl]),
        styles(vec![pivot]),
        styles(vec![grid]),
        json!(["@styles.inputWrites", [format!("iOS/{path}")]]),
    ]);
    assert_eq!(rows[0], json!([]));
    let writes = &rows[1]["writes"];
    assert_eq!(rows[1]["origins"], json!([0, 0, 1]));
    assert_eq!(
        writes[0]["unresolvedStyle"]["reason"],
        writes[1]["style"]["value"]["reason"]
    );
    assert_eq!(writes[1]["placeholder"], true);
    assert_eq!(writes[2]["style"]["property"], "opacity");
    assert_eq!(writes[2]["style"]["value"]["value"], 0.5);
    assert_eq!(writes[2]["index"], 1);
    let properties: Vec<_> = rows[2]
        .as_array()
        .expect("writes")
        .iter()
        .map(|x| x["property"].clone())
        .collect();
    assert_eq!(json!(properties), json!(["position", "left", "right"]));
    assert!(
        rows[3]["writes"][0]["unresolvedStyle"]["reason"]
            .as_str()
            .expect("reason")
            .contains("direction")
    );
    assert_eq!(rows[4]["origins"], json!([0, 0]));
    for (i, key) in ["position", "right"].iter().enumerate() {
        assert_eq!(rows[4]["writes"][i]["style"]["property"], *key)
    }
    assert_eq!(rows[5]["origins"], json!([0, 0, 0]));
    assert_eq!(
        rows[5]["writes"][0]["unresolvedStyle"]["reason"],
        "unknown pivot"
    );
    for (i, key) in ["transformOriginX", "transformOriginY"].iter().enumerate() {
        let row = &rows[5]["writes"][i + 1];
        assert_eq!(row["style"]["property"], *key);
        assert_eq!(row["precedence"], 0);
        assert_eq!(row["placeholder"], true);
        assert_eq!(
            row["style"]["value"],
            json!({"kind":"unresolved","text":"source","reason":"unknown pivot"})
        )
    }
    let reason = "The value names the platform's own spacing, which the SDK does not state";
    assert_eq!(rows[6]["origins"], json!([0, 0, 0]));
    assert_eq!(
        rows[6]["writes"][2]["properties"],
        json!(["columnGap", "rowGap"])
    );
    assert_eq!(rows[6]["writes"][2]["unresolvedStyle"]["reason"], reason);
    for (i, key) in ["columnGap", "rowGap"].iter().enumerate() {
        let row = &rows[6]["writes"][i];
        assert_eq!(row["style"]["property"], *key);
        assert_eq!(row["style"]["value"]["reason"], reason);
        assert_eq!(row["placeholder"], true)
    }
    assert_eq!(
        rows[7][0],
        json!({"property":"display","precedence":0,"constant":{"kind":"keyword","value":"grid"}})
    );
}
fn declarations(target: &V) -> V {
    let mut result = json!({});
    for row in target["style"].as_array().expect("style") {
        result[row["property"].as_str().expect("property")] = row["value"].clone()
    }
    result
}
#[test]
fn dashed_alias_targets_and_percentage_shapes() {
    let drawable = |n: i32| json!({"drawable":"shape","stroke":{"width":dp(2),"color":[1,2,3,255],"dashWidth":dp(5),"dashGap":dp(n)}});
    let shape = |name: &str, border: bool| {
        let api = "androidx.compose.foundation.shape.RoundedCornerShapeKt.RoundedCornerShape";
        let mut value = json!({"color":{"value":[1,2,3,255]},"shape":{"value":{"api":api,"args":{"size":{"value":25,"unit":"percent"}}}}});
        if border {
            value["width"] = dp(2)
        }
        fact(
            "Compose",
            &format!("androidx.compose.foundation.{name}"),
            value,
        )
    };
    let rows = run([
        fact("Android", "R.attr.background", drawable(3)),
        fact("Android", "R.attr.backgroundSplit", drawable(3)),
        fact("Android", "R.attr.background", drawable(-1)),
        shape("BackgroundKt.background", false),
        shape("BorderKt.border", true),
    ]
    .into_iter()
    .map(|v| json!(["convertElement", [[v]]]))
    .collect());
    assert_eq!(rows[1]["style"], json!([]));
    assert_eq!(rows[1]["parts"][0]["on"], "splitBar");
    let direct = declarations(&rows[0]);
    assert_eq!(direct, declarations(&rows[1]["parts"][0]));
    assert_eq!(
        direct["borderStyle"],
        json!({"kind":"keyword","value":"dashed"})
    );
    assert_eq!(direct["borderColor"]["value"], "#010203ff");
    for (key, value) in [
        ("borderWidth", 2),
        ("borderDashLength", 5),
        ("borderDashGap", 3),
    ] {
        assert_eq!(
            direct[key],
            json!({"kind":"length","value":value,"unit":"dp"})
        )
    }
    assert!(
        !rows[2]["unresolvedStyle"]
            .as_array()
            .expect("gap")
            .is_empty()
    );
    assert!(declarations(&rows[2]).get("borderDashGap").is_none());
    for row in &rows[3..] {
        assert_eq!(row["unresolvedStyle"], json!([]));
        let values = declarations(row);
        for side in ["TopLeft", "TopRight", "BottomRight", "BottomLeft"] {
            assert_eq!(
                values[format!("border{side}Radius")],
                json!({"kind":"length","value":25,"unit":"percent"})
            )
        }
        assert_eq!(
            values["cornerRadiusBasis"],
            json!({"kind":"keyword","value":"short-side"})
        )
    }
    assert_eq!(declarations(&rows[3])["background"]["value"], "#010203ff");
    assert_eq!(
        declarations(&rows[4])["outlineOffset"],
        json!({"kind":"length","value":-2,"unit":"dp"})
    );
}
#[test]
fn first_bad_sdk_argument_decides_the_reason() {
    // The problem belongs to the live value, so both calls are in one batch.
    let request = |name: &str, args: V| {
        let value = json!({"api":"UIKit.UIColor.init(white:alpha:)","args":{"$object":args}});
        let facts = json!([{"platform":"iOS","value":value}]);
        let read = json!({"$ref":format!("{name}.0")});
        [
            json!(["$call", [name, {"$export":"@sdk.resolve"}, [facts]]]),
            json!(["$call", [null, {"$export":"@sdk.problem"}, [read]]]),
        ]
    };
    let bad = json!({"value":{"api":"notAColor"}});
    let rows = run([
        request("white", json!([["white", bad], ["alpha", null]])),
        request("alpha", json!([["alpha", null], ["white", bad]])),
    ]
    .concat());
    assert_eq!(rows[1]["value"], "Unknown SDK value notAColor");
    assert!(
        rows[3]["value"]
            .as_str()
            .expect("problem")
            .contains("Unreadable arguments")
    )
}

mod conversions;
