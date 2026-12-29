//! Run the Android view builders against installed measurements. Alter the
//! in-memory copies to check rejected measurements without rewriting evidence.
use super::*;
use std::{
    collections::BTreeSet,
    io::Write,
    process::{Command, Stdio},
};
fn root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn read(name: &str) -> V {
    let bytes =
        std::fs::read(root().join(format!("rules/controls/{name}.v1.json"))).expect("table");
    serde_json::from_slice(&bytes).expect("recorded look")
}
fn build(name: &str, measured: &V, known: &V) -> Result<V, String> {
    ask("androidTable", &json!([name, measured, known]))
}
fn ask(operation: &str, inputs: &V) -> Result<V, String> {
    let mut host = Command::new("node")
        .current_dir(root())
        .arg("adapters/native-map/widget-proofs.mts")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("builder host");
    let data = json!([[operation, inputs]]);
    host.stdin
        .take()
        .expect("stdin")
        .write_all(&serde_json::to_vec(&data).expect("building request"))
        .expect("write cases");
    let out = host.wait_with_output().expect("response");
    if out.status.success() {
        let [table]: [V; 1] = serde_json::from_slice(&out.stdout).expect("generated table");
        Ok(table)
    } else {
        Err(String::from_utf8_lossy(&out.stderr).into_owned())
    }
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

/// The host reads the files here. A text takes the first style that fits it, and a map of this
/// test would give the styles in another order.
#[test]
fn compose_is_built_from_its_measurements() {
    let out = Command::new("node")
        .current_dir(root())
        .args(["adapters/native-map/look-colors.mts", "compose"])
        .output()
        .expect("generator");
    let said = String::from_utf8_lossy(&out.stdout);
    assert_eq!(said, "compose look: same as generated\n");
    assert!(out.status.success());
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
    let written = ask(
        "composeShapes",
        &json!([facts, "the host", ["shapes", "centers"]]),
    );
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
    assert_eq!(written, Ok(json!(expected)));
    // Every line of the real record, whose order the map of this test does not keep.
    let sorted = |record: &str| {
        let mut lines: Vec<_> = record
            .lines()
            .map(|one| one.trim_end_matches(',').to_owned())
            .collect();
        lines.sort_unstable();
        lines
    };
    for (file, parts) in [
        (
            "rules/input/material-shapes.v1.json",
            json!(["shapes", "centers", "lists"]),
        ),
        ("fixtures/compose-polygons.json", json!(["polygons"])),
    ] {
        let recorded = std::fs::read_to_string(root().join(file)).expect(file);
        let facts: V = serde_json::from_str(&recorded).expect(file);
        let written = ask("composeShapes", &json!([facts, facts["source"], parts])).expect(file);
        let written = written.as_str().expect("text");
        assert!(sorted(written) == sorted(&recorded), "{file}");
    }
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

#[test]
fn omitted_variant_includes_all_chip_colors_but_null_is_a_filter() {
    let rows = run(vec![
        json!(["paletteItems", ["android-material", "chip"]]),
        json!(["paletteItems", ["android-material", "chip", null]]),
        json!(["paletteItems", ["android-material", "chip"]]),
    ]);
    assert_eq!(
        rows[0],
        json!([
            "outline",
            "onSurfaceVariant",
            "secondaryContainer",
            "onSecondaryContainer",
            "onSurface",
            "primary"
        ])
    );
    assert_eq!(
        rows[1],
        json!([
            "outline",
            "onSurfaceVariant",
            "onSurface",
            "primary",
            "onSecondaryContainer"
        ])
    );
    assert_eq!(rows[2], rows[0]);
}
