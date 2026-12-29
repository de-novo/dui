//! Build the looks from their recorded measurements. Altered copies in memory check that a wrong
//! measurement is named, without rewriting evidence.
use super::F;
use serde_json::{Value as V, json};
use std::collections::BTreeSet;

fn read(name: &str) -> V {
    let table = crate::read(&crate::look_file(name)).expect("table");
    serde_json::from_str(&table).expect("recorded look")
}
fn fact(value: &V) -> F {
    serde_json::from_value(value.clone()).expect("a fact")
}
fn build(name: &str, measured: &V, known: &V) -> Result<V, String> {
    let table = super::table(name, &fact(measured), &fact(known))?;
    Ok(serde_json::from_str(&crate::lines::json(&table)?).expect("a table"))
}

#[test]
fn framework_and_material_coverage() {
    for (look, key) in [
        ("android-views", "android"),
        ("android-material", "android-material"),
        ("android-material2", "android-material2"),
    ] {
        let known = read(look);
        let mut measured = read(&format!("measured/{key}"));
        let result = build(look, &measured, &known).expect("builder");
        assert!(result == known, "{look} differs from recorded table");
        let controls = &known["controls"];
        let kinds: BTreeSet<_> = measured["cases"]
            .as_object()
            .expect("measurements")
            .values()
            .map(|v| v["kind"].as_str().expect("view kind"))
            .collect();
        let failure = if look == "android-views" {
            for kind in kinds {
                if !matches!(
                    kind,
                    "clock" | "keyboard" | "navigation-bar" | "zoom-controls"
                ) {
                    assert_eq!(controls[kind]["source"], "measured", "{kind}")
                }
            }
            measured["cases"]["rating-bar"]["scenes"]["dark"]["measured"]["full"] =
                json!("#112233");
            "rating-bar shows #112233 at full in dark"
        } else {
            assert_eq!(known["extends"], "material3");
            let missing: Vec<_> = kinds
                .into_iter()
                .filter(|k| controls.get(*k).is_none())
                .collect();
            if look == "android-material" {
                assert_eq!(missing, ["card", "divider", "menu"]);
                measured["cases"]["button"]["parts"]["labels"][0]["font"]["size"] = json!(15);
                "labelLarge is 15sp in button"
            } else {
                assert!(missing.is_empty());
                measured["cases"]["button-hovered"]["scenes"]["dark"]["measured"]["fill"] =
                    json!("#112233");
                "button-hovered shows #112233 at fill in dark"
            }
        };
        let err = build(look, &measured, &known).expect_err("bad measurement");
        assert!(err.contains(failure), "{err}");
    }
}

/// Alters one value of the measurements at a time and expects each to be named.
fn refuses(look: &str, wrong: &[(&str, V, &str)]) {
    // The look of Compose starts from the entries of Material 3.
    let known = read(if look == "compose" { "material3" } else { look });
    let measured = read(&format!("measured/{look}"));
    for (place, value, reason) in wrong {
        let mut changed = measured.clone();
        let target = changed.pointer_mut(&format!("/cases/{place}"));
        *target.expect("a recorded value") = value.clone();
        let error = build(look, &changed, &known).expect_err(place);
        assert!(error.contains(reason), "{place}: {error}");
    }
}

#[test]
fn the_design_before_material_3_refuses_each_kind_of_wrong_measurement() {
    refuses(
        "android-material2",
        &[
            (
                "checkbox-checked/scenes/light/measured/row",
                json!([[0, 40, "#112233"]]),
                "checkbox-checked is not $secondary",
            ),
            (
                "checkbox-checked/scenes/light/measured/row",
                json!([]),
                "undefined is not iterable",
            ),
            // The track starts in the second run; a broken run behind it is refused as well.
            (
                "slider/scenes/light/measured/row/3",
                V::Null,
                "object null is not iterable",
            ),
            (
                "slider/scenes/light/measured/row",
                json!([[30, 4, "#112233"]]),
                "the start of the track is 30, not 14",
            ),
            (
                "tab-strip/geometry/frame/height",
                json!(100),
                "the mark is not below",
            ),
        ],
    );
}

#[test]
fn material_3_refuses_each_kind_of_wrong_measurement() {
    refuses(
        "android-material",
        &[
            (
                "slider/scenes/light/measured/row/0/0",
                json!(30),
                "the start of the track is 30, not 14",
            ),
            // The track starts in an earlier run; a broken run behind it is refused as well.
            (
                "slider/scenes/light/measured/row/3",
                V::Null,
                "object null is not iterable",
            ),
            (
                "progress-bar/scenes/light/measured/row/0/1",
                json!(3),
                "the end of the bar is 3, not 64",
            ),
            (
                "date-picker/parts/labels/20/text",
                V::Null,
                "date-picker has no text 11",
            ),
            ("date-picker", V::Null, "no measured case date-picker"),
        ],
    );
}

/// Each look is what its measurements give, byte for byte. A map of this test would give the
/// styles in another order, so the files are read as facts.
#[test]
fn every_look_is_built_from_its_measurements() {
    for look in [
        "android-views",
        "android-material",
        "android-material2",
        "compose",
    ] {
        let said = crate::run(&[look]);
        assert_eq!(said, Ok(format!("{look} look: same as generated")));
    }
    for args in [&["android"][..], &[], &["compose", "gtk"]] {
        assert!(crate::run(args).is_err(), "{args:?}")
    }
}

#[test]
fn compose_refuses_each_kind_of_wrong_measurement() {
    refuses(
        "compose",
        &[
            (
                "button-compose/scenes/dark/measured/style/background",
                json!("#112233"),
                "no token is #6750a4 in light and #112233 in dark",
            ),
            (
                "button-compose/scenes/light/measured/style/background",
                json!("#6750a480"),
                "#6750a480 and #d0bcff differ in alpha",
            ),
            (
                "button-compose/scenes/light/measured",
                V::Null,
                "no measured style of button-compose in light",
            ),
            (
                "segmented-control-compose/geometry/ownFrame/width",
                json!(1),
                "a check has ",
            ),
            (
                "time-picker-compose/parts/described",
                json!([]),
                "time-picker-compose has no RadioButton 0",
            ),
            (
                "floating-action-button-menu-compose-expanded/parts/frames/button",
                V::Null,
                "no measured frame button of floating-action-button-menu-compose-expanded",
            ),
        ],
    );
}

#[test]
fn the_record_of_the_compose_shapes_has_a_line_for_each() {
    let facts = json!({
        "centers": { "Arch": [0.5, 0.25] },
        "shapes": { "Arch": [[0, 1.5]], "a \"b\"": [] },
        "unused": { "Arch": 1 },
    });
    let written = super::shapes(&fact(&facts), "the host", &["shapes", "centers"]);
    let expected = r#"{
  "schemaVersion": 1,
  "source": "the host",
  "shapes": {
    "Arch": [[0,1.5]],
    "a \"b\"": []
  },
  "centers": {
    "Arch": [0.5,0.25]
  }
}
"#;
    assert_eq!(written, Ok(expected.to_owned()));
    for (file, parts) in crate::SHAPES {
        let recorded = crate::read(file).expect(file);
        let facts: F = serde_json::from_str(&recorded).expect(file);
        let source = facts.at("source").text().expect("a source");
        let written = super::shapes(&facts, source, parts);
        assert!(written.as_deref() == Ok(recorded.as_str()), "{file}");
    }
}

/// What the host writes is one file with the parts of both records.
#[test]
fn the_shapes_of_the_library_are_compared_with_both_records() {
    let mut facts = Vec::new();
    let mut source = String::new();
    for (file, _) in crate::SHAPES {
        let recorded = serde_json::from_str(&crate::read(file).expect(file)).expect(file);
        let F::Record(parts) = recorded else {
            panic!("{file} is no record")
        };
        source = F::Record(parts.clone())
            .at("source")
            .text()
            .expect("a source")
            .to_owned();
        facts.extend(parts);
    }
    let file = std::env::temp_dir().join(format!("dui-shapes-{}.json", std::process::id()));
    let path = file.to_str().expect("a path");
    let ask = |facts: &[(String, F)], source: &str| {
        let text = crate::lines::json(&F::Record(facts.to_vec())).expect("facts");
        std::fs::write(&file, text).expect("the facts of the host");
        crate::run(&["shapes", path, source])
    };
    let same = ask(&facts, &source);
    let other = ask(&facts, "another library");
    let polygons = facts.iter_mut().find(|(name, _)| name == "polygons");
    polygons.expect("polygons").1 = F::Record(Vec::new());
    let fewer = ask(&facts, &source);
    std::fs::remove_file(&file).expect("the facts of the host");
    let [shapes, polygons] = [("shapes", 0), ("polygons", 1)].map(|(name, place)| {
        read_record(crate::SHAPES[place].0)[name]
            .as_object()
            .expect(name)
            .len()
    });
    assert_eq!(same, Ok(format!("{shapes} shapes, {polygons} polygons")));
    for (said, place) in [(other, 0), (fewer, 1)] {
        let file = crate::SHAPES[place].0;
        assert_eq!(
            said,
            Err(format!("the library answers something else than {file}"))
        );
    }
    assert!(crate::run(&["shapes", path]).is_err());
}
fn read_record(file: &str) -> V {
    serde_json::from_str(&crate::read(file).expect(file)).expect(file)
}

#[test]
fn framework_buttons_round_toward_positive_infinity_and_span_paint_gaps() {
    let mut input = read("measured/android");
    let known = read("android-views");
    input["cases"]["button-disabled"]["scenes"]["light"]["measured"]["radius"] = json!(-1.5);
    let run = &mut input["cases"]["toggle-button"]["scenes"]["light"]["measured"];
    let line = run["line"].clone();
    run["column"] = json!([[21, 2, line], [23, 3, run["fill"]], [26, 7, line]]);
    let table = build("android-views", &input, &known).expect("measured buttons");
    let controls = &table["controls"];
    assert_eq!(
        controls["button"]["root"]["parts"][0]["style"]["borderRadius"],
        -1
    );
    let stripe = &controls["toggle-button"]["root"]["parts"][2]["style"];
    assert_eq!(stripe["height"], 12);
    assert_eq!(stripe["bottom"], 15);

    let column = "/cases/toggle-button/scenes/light/measured/column";
    *input.pointer_mut(column).expect("column") = json!([]);
    let error = build("android-views", &input, &known).expect_err("no paint");
    assert!(
        error.contains("toggle-button has no run of $control in column"),
        "{error}"
    );
    *input.pointer_mut(column).expect("column") = json!([[40, 2, line]]);
    input["cases"]["toolbar-button-focused"]["scenes"]["dark"]["measured"]["halo"] =
        json!("#112233");
    let error = build("android-views", &input, &known).expect_err("focus paint");
    assert!(
        error.contains("toolbar-button-focused shows #112233 at halo in dark, not $highlight"),
        "{error}"
    );
}
