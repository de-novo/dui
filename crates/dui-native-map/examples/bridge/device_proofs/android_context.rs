//! Verify measured Android attributes through the installed SDK converter.
use super::*;
use std::collections::{BTreeMap, BTreeSet};
fn request(mut facts: V, around: V) -> V {
    for row in facts.as_array_mut().expect("facts") {
        let path = row[0].as_str().expect("path");
        if !path.contains('.') {
            row[0] = json!(format!("R.attr.{path}"))
        }
    }
    json!(["convertCase",[{"platform":"Android","facts":facts,"around":around}]])
}
fn style<'a>(result: &'a V, on: &str, state: &str) -> &'a [V] {
    result
        .as_array()
        .expect("parts")
        .iter()
        .find(|r| {
            r["on"].as_str().unwrap_or_default() == on
                && r["state"].as_str().unwrap_or_default() == state
        })
        .and_then(|r| r["style"].as_array())
        .map(Vec::as_slice)
        .unwrap_or_default()
}
fn value(result: &V, on: &str, key: &str) -> V {
    style(result, on, "")
        .iter()
        .rfind(|row| row[0] == key)
        .map(|row| row[1]["value"].clone())
        .unwrap_or(V::Null)
}
fn reason(row: &V) -> &str {
    row.as_array()
        .expect("parts")
        .iter()
        .find_map(|r| r["open"][0].as_str())
        .expect("missing reason")
}
#[test]
fn table_and_grid_widths() {
    let table = |facts, width| {
        request(
            facts,
            json!([
                ["android.widget.TableLayout.columnWidths", [80, 60, 40]],
                ["android.view.View.width", width]
            ]),
        )
    };
    let children = json!([{"column":0,"row":0,"width":50,"height":30},{"column":1,"row":0,"width":80,"height":44}]);
    let rows = run(vec![
        table(json!([["stretchColumns", "1"]]), 300),
        table(json!([["shrinkColumns", "0,1"]]), 150),
        table(
            json!([["stretchColumns", "*"], ["shrinkColumns", "0"]]),
            150,
        ),
        table(
            json!([["collapseColumns", "1"], ["stretchColumns", "2"]]),
            300,
        ),
        table(json!([["stretchColumns", "0,7"]]), 300),
        request(
            json!([["layout_columnWeight",1,{"on":"child-1"}],["layout_columnWeight",3,{"on":"child-2"}]]),
            json!([
                ["android.widget.GridLayout.children", children],
                ["android.view.View.width", 330]
            ]),
        ),
    ]);
    for (row, expected) in rows.iter().zip([
        json!([80, 180, 40]),
        json!([65, 45, 40]),
        json!([50, 60, 40]),
        json!([80, null, 220]),
        json!([200, 60, 40]),
    ]) {
        assert_eq!(
            json!([1, 2, 3].map(|i| value(row, &format!("column-{i}"), "width"))),
            expected
        )
    }
    for (on, expected) in [("child-1", json!([0, 100])), ("child-2", json!([100, 230]))] {
        assert_eq!(
            json!(["left", "width"].map(|k| value(&rows[5], on, k))),
            expected
        )
    }
}
#[test]
fn display_fractions_cutouts_and_bar_contrast() {
    let display = json!(["android.util.DisplayMetrics.size",{"width":400,"height":800}]);
    let cut = |mode: &str, bar: i32| {
        request(
            json!([["windowLayoutInDisplayCutoutMode", mode]]),
            json!([["android.view.WindowInsets.displayCutout",{"top":32}],["android.view.WindowInsets.systemBars",{"top":bar}],display]),
        )
    };
    let bar = |color: [i32; 4], light: bool| {
        request(
            json!([
                ["enforceNavigationBarContrast", true],
                ["windowLightNavigationBar", light],
                ["navigationBarColor", color]
            ]),
            json!([["android.R.color.system_neutral2_900", [27, 27, 31, 255]]]),
        )
    };
    let rows = run(vec![
        request(
            json!([["windowMinWidthMinor",80,{"unit":"percent"}]]),
            json!([display]),
        ),
        request(
            json!([["windowMinWidthMajor",65,{"unit":"percent"}]]),
            json!([display]),
        ),
        cut("default", 24),
        cut("default", 40),
        cut("never", 40),
        cut("shortEdges", 24),
        cut("always", 24),
        bar([0; 4], true),
        bar([0; 4], false),
        bar([200, 30, 40, 255], false),
    ]);
    assert_eq!(value(&rows[0], "window", "minWidth"), 320);
    assert_eq!(rows[1], json!([]));
    for (row, expected) in rows[2..7]
        .iter()
        .zip([Some(32), None, Some(32), None, None])
    {
        let top = style(row, "behindWindow", "")
            .iter()
            .find(|r| r[0] == "paddingTop");
        assert_eq!(
            top.map(|r| &r[1]["value"]),
            expected.map(|v| json!(v)).as_ref()
        )
    }
    for (row, expected) in rows[7..]
        .iter()
        .zip(["#ffffffe6", "#1b1b1f80", "#c81e28ff"])
    {
        assert_eq!(value(row, "navigationBar", "background"), expected)
    }
}
#[test]
fn fonts_themes_and_elevations() {
    let family = |more: V| {
        let mut files = vec![];
        let mut around = vec![];
        for (i, (name, weight, slant)) in [
            ("a", 400, "normal"),
            ("b", 600, "normal"),
            ("c", 700, "italic"),
        ]
        .into_iter()
        .enumerate()
        {
            let on = format!("file-{}", i + 1);
            let file = format!("@font/{name}");
            files.extend([
                json!(["font",file,{"on":on}]),
                json!(["fontWeight",weight,{"on":on}]),
                json!(["fontStyle",slant,{"on":on}]),
            ]);
            around.push(json!(["font.familyName",name.to_uppercase(),{"on":file}]));
        }
        files.extend_from_slice(more.as_array().expect("more"));
        request(json!(files), json!(around))
    };
    let themed = json!([["popupTheme","@style/Dark"],["background",{"api":"R.attr.colorPrimary"},{"on":"popup"}]]);
    let mut bar = themed.clone();
    bar.as_array_mut()
        .expect("facts")
        .push(json!(["background",[1,2,3,255],{"on":"bar"}]));
    let rows = run(vec![
        family(json!([])),
        family(json!([["textStyle", "bold"]])),
        family(json!([["textStyle", "bold|italic"]])),
        family(json!([["textFontWeight", 500]])),
        request(
            bar,
            json!([["R.style.Dark",{"colorPrimary":[10,20,30,255]}]]),
        ),
        request(themed, json!([])),
        request(
            json!([["elevation",2,{"unit":"dp"}],["stateListAnimator",[{"state":"pressed","sets":{"translationZ":6}},{"sets":{"translationZ":0}}]]]),
            json!([]),
        ),
    ]);
    for (row, expected) in rows.iter().zip(["A", "B", "C", "A"]) {
        assert_eq!(value(row, "", "fontFamily"), expected)
    }
    assert_eq!(value(&rows[4], "popup", "background"), "#0a141eff");
    assert_eq!(value(&rows[4], "bar", "background"), "#010203ff");
    assert!(reason(&rows[5]).contains("R.style.Dark"));
    let elevation = style(&rows[6], "", "pressed")
        .iter()
        .rfind(|v| v[0] == "elevation")
        .expect("height");
    assert_eq!(elevation[1]["value"], 6);
}
#[test]
fn locale_extents_and_missing_metrics() {
    let strut = |locale: Option<(i32, i32)>, local: bool| {
        let mut around = vec![];
        if let Some((ascent, descent)) = locale {
            around.push(json!(["font.localeMetrics",{"ascent":ascent,"descent":descent}]))
        }
        if local {
            around.push(json!(["font.metrics",{"size":10,"ascent":9,"descent":3}]))
        }
        request(
            json!([["useLocalePreferredLineHeightForMinimum", true]]),
            json!(around),
        )
    };
    let rows = run(vec![
        strut(Some((12, 4)), true),
        strut(Some((8, 5)), true),
        strut(Some((8, 3)), true),
        strut(None, true),
        strut(Some((12, 4)), false),
    ]);
    for (row, expected) in rows
        .iter()
        .zip([json!([1.6, 0.75, 0]), json!([1.4, 0, 0]), json!([])])
    {
        let values: Vec<_> = style(row, "", "").iter().map(|r| &r[1]["value"]).collect();
        assert_eq!(json!(values), expected)
    }
    for (r, key) in rows[3..].iter().zip(["localeMetrics", "metrics"]) {
        assert!(reason(r).ends_with(&format!("do not include font.{key}")))
    }
}
#[test]
fn registered_android_parts_include_the_flutter_overlay_proofs() {
    let names = run(vec![json!(["androidPartNames", []])]);
    let mut operations: BTreeSet<_> = names[0]
        .as_array()
        .expect("operations")
        .iter()
        .map(|v| v.as_str().expect("name"))
        .collect();
    operations.extend([
        "barBackground",
        "barDivider",
        "behindWindow",
        "splitBar",
        "rightToLeft",
    ]);
    let rules: V = serde_json::from_str(include_str!(
        "../../../../../rules/input/native-surroundings.v1.json"
    ))
    .expect("registry");
    let mut seen = BTreeSet::new();
    let mut cases = vec![];
    let mut expected = vec![];
    for data in [
        include_str!("../../../../../fixtures/native-surroundings/android.json"),
        include_str!("../../../../../fixtures/native-surroundings/flutter.json"),
    ] {
        let file: V = serde_json::from_str(data).expect("recording");
        let platform = file["platform"].as_str().expect("platform");
        let mut by_input = BTreeMap::new();
        for rule in rules["platforms"][platform]["rules"]
            .as_array()
            .expect("rules")
        {
            let op = rule["by"].as_str().expect("operation");
            if operations.contains(op) {
                for path in rule["inputs"].as_array().expect("inputs") {
                    by_input.insert(path.as_str().expect("input"), op);
                }
            }
        }
        for entry in file["cases"].as_array().expect("cases") {
            let mut sdk = entry.clone();
            sdk["platform"] = json!(platform);
            let mut selected = false;
            for (place, input) in entry["proves"].as_object().expect("proofs") {
                if let Some(&op) = by_input.get(input.as_str().expect("path")) {
                    seen.insert(op);
                    selected = true;
                    cases.push(json!(["problemOf", [sdk, place]]));
                    expected.push(json!({"$undefined":true}));
                }
            }
            if selected {
                cases.push(json!(["convertCase", [sdk]]));
                expected.push(entry["gives"].clone())
            }
        }
    }
    assert_eq!(seen, operations);
    for (i, (actual, expected)) in run(cases).into_iter().zip(expected).enumerate() {
        assert_eq!(actual, expected, "replay query {i}")
    }
}

#[test]
fn repeated_invalid_positions_do_not_exhaust_the_wasm_stack() {
    let mut requests = vec![request(json!([["thumbPosition", "outside"]]), json!([])); 8192];
    requests.push(request(json!([["thumbPosition", "inside"]]), json!([])));
    let rows = run(requests);
    for row in &rows[..8192] {
        assert_eq!(
            row[0]["open"][0],
            "The place of the handle is not one of midpoint and inside"
        );
    }
    assert_eq!(rows[8192], json!([]));
}
