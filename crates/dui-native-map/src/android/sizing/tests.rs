//! Check the same request and reply shapes as the Android proof tool.
use super::super::{Action, F, Kind};
use dui_core::source_model::{StyleProperty, StyleValue, accepts_style_value};
use serde_json::{Value, json};

fn invoke(action: Action, input: Value) -> Value {
    let facts: F = serde_json::from_value(input).expect("Android facts");
    let bytes = action.reply(&facts).expect("sizing output");
    serde_json::from_slice(&bytes).expect("plan")
}

fn mode(value: &str) -> Value {
    json!({"property":"textFit","value":{"kind":"keyword","value":value}})
}

fn dimension(property: &str, value: f64, unit: &str) -> Value {
    json!({"property":property,"value":{"kind":"length","unit":unit,"value":value}})
}

fn request() -> Value {
    json!({
        "tag":"TextView", "density":2,
        "attributes":{"autoSizeTextType":"uniform"},
        "style":[mode("grow-shrink")]
    })
}

fn typed(name: &Value, raw: &Value) {
    let property: StyleProperty = serde_json::from_value(name.clone()).expect("model property");
    let value: StyleValue = serde_json::from_value(raw.clone()).expect("model value");
    assert!(accepts_style_value(property, &value), "{name}: {raw}");
}

fn edits(input: &Value) -> Value {
    let out = invoke(Action::TextSizing, input.clone());
    for change in out["replace"].as_array().expect("replacements") {
        let index = change[0].as_u64().expect("source position") as usize;
        typed(&input["style"][index]["property"], &change[1]);
    }
    for change in out["append"].as_array().expect("additions") {
        typed(&change[1], &change[2]);
    }
    out
}

#[test]
fn last_uniform_mode_owns_both_derived_writes() {
    let mut input = request();
    input["style"] = json!([mode("none"), mode("grow-shrink")]);
    for density in [1., 2., 2.625] {
        input["density"] = json!(density);
        let out = edits(&input);
        assert_eq!(
            out["append"],
            json!([
                [1,"glyphPlacement",{"kind":"keyword","value":"pixel"}],
                [1,"textFitStep",{"kind":"length","unit":"px","value":1. / density}]
            ])
        );
        assert_eq!(out["unresolved"], json!([]));
    }
    input["style"][1] = mode("none");
    assert_eq!(edits(&input)["append"], json!([]));
    input["style"] = json!([]);
    assert_eq!(edits(&input)["append"], json!([]));
    input = request();
    input["attributes"]["autoSizeTextType"] = json!("?attr/unknown");
    assert_eq!(edits(&input)["append"], json!([]));
}

#[test]
fn device_units_are_limited_to_the_four_written_dimensions() {
    for (property, attr) in [
        ("fontSize", "textSize"),
        ("textFitMinimumSize", "autoSizeMinTextSize"),
        ("textFitMaximumSize", "autoSizeMaxTextSize"),
        ("textFitStep", "autoSizeStepGranularity"),
    ] {
        let mut input = request();
        input["tag"] = json!("android.widget.TextView");
        input["style"] = json!([
            dimension(property, 12., "sp"),
            dimension(property, 17.5, "px"),
            dimension("paddingStart", 17.5, "px")
        ]);
        input["attributes"][attr] = json!("17.5px");
        let out = edits(&input);
        assert_eq!(
            out["replace"],
            json!([[1,{"kind":"length","unit":"px","value":8.75}]])
        );
        assert_eq!(out["append"], json!([]));
        input["density"] = json!(1);
        assert_eq!(edits(&input)["replace"][0][1]["value"].as_f64(), Some(17.5));
        input["density"] = json!(2);
        for other in [
            "17sp",
            "17dp",
            "@dimen/size",
            "?attr/size",
            "1e2px",
            "1.px",
            ".5px",
            "-2px",
            " 17px",
            "17px ",
        ] {
            input["attributes"][attr] = json!(other);
            assert_eq!(edits(&input)["replace"], json!([]), "{other}");
        }
        input["attributes"] = json!({});
        assert_eq!(edits(&input)["replace"], json!([]));
    }
}

#[test]
fn invalid_density_and_overflow_cannot_supply_a_step_or_a_pixel_choice() {
    let mut input = request();
    input["attributes"]["textSize"] = json!("21px");
    input["style"] = json!([mode("grow-shrink"), dimension("fontSize", 21., "px")]);
    for bad in [
        Value::Null,
        json!(0),
        json!(-1),
        json!("2"),
        json!(f64::from_bits(1)),
    ] {
        input["density"] = bad;
        let out = edits(&input);
        assert_eq!(out["replace"], json!([]));
        assert_eq!(out["append"], json!([]));
        assert_eq!(out["unresolved"][0][0], 1);
        assert_eq!(out["unresolved"][1][0], 0);
    }
    input["density"] = json!(f64::MIN_POSITIVE);
    assert_eq!(edits(&input)["replace"], json!([]));
    input["tag"] = json!("EditText");
    assert_eq!(
        edits(&input),
        json!({"replace":[],"append":[],"unresolved":[]})
    );
}

#[test]
fn a_failed_or_explicit_stride_or_preset_is_never_an_omission() {
    for name in ["autoSizeStepGranularity", "autoSizePresetSizes"] {
        let mut input = request();
        input["attributes"][name] = json!("@missing/name");
        let plan = edits(&input);
        assert_eq!(
            plan["append"],
            json!([[0,"glyphPlacement",{"kind":"keyword","value":"pixel"}]])
        );
    }
    let mut input = request();
    for property in ["textFitSizes", "textFitStep"] {
        input["style"] = json!([
            mode("grow-shrink"),
            {"property":property,"value":{"kind":"keyword","value":"auto"}},
            {"property":"glyphPlacement","value":{"kind":"keyword","value":"free"}}
        ]);
        assert_eq!(edits(&input)["append"], json!([]));
    }
}

#[test]
fn resource_presets_keep_units_until_sorted_and_deduplicated() {
    let dimension = |raw: &str| invoke(Action::ResourceDimension, json!(raw))["output"].clone();
    let sizes = |values: Value| invoke(Action::Value(Kind::TextSizes), json!({"value":values}));
    let values = json!([
        dimension("30sp"),
        dimension("14sp"),
        dimension("11sp"),
        dimension("14sp")
    ]);
    let out = sizes(values.clone());
    typed(&json!("textFitSizes"), &out["output"]);
    assert_eq!(out["output"]["value"], "\"11 14 30\"");
    let mut changed = values;
    changed[0] = dimension("24dp");
    assert_eq!(sizes(changed)["output"]["value"], "\"11 14 24\"");
    assert_eq!(
        sizes(json!([dimension("14sp"), dimension("11sp")]))["output"]["value"],
        "\"11 14\""
    );
    for bad in [
        "0sp",
        "-1dp",
        "1e2px",
        "9pt",
        "@dimen/missing",
        "1.2.3px",
        "😀",
    ] {
        assert_eq!(
            sizes(json!([dimension("17px"), dimension(bad)]))["tag"],
            "unknown",
            "{bad}"
        );
    }
    assert_eq!(sizes(json!([]))["tag"], "unknown");
}

#[test]
fn rejected_ladders_point_to_the_wrong_member_without_supplying_defaults() {
    for (min, max, step, at) in [
        (0., 60., 7., 1),
        (10., 10., 7., 2),
        (10., 60., 0., 3),
        (10., 60., -2., 3),
    ] {
        let mut input = request();
        input["style"] = json!([
            mode("grow-shrink"),
            dimension("textFitMinimumSize", min, "sp"),
            dimension("textFitMaximumSize", max, "sp"),
            dimension("textFitStep", step, "sp")
        ]);
        let out = edits(&input);
        assert_eq!(out["unresolved"][0][0], at);
        assert_eq!(out["append"], json!([]));
    }
}

fn resolved(property: &str, name: &str, value: f64, unit: &str) -> Value {
    let mut row = dimension(property, value, unit);
    row["input"] = json!({"path": format!("R.attr.{name}"), "unit":unit, "value":value});
    row
}

#[test]
fn a_resolved_device_length_is_equivalent_to_its_literal_at_each_density() {
    for (property, name) in [
        ("fontSize", "textSize"),
        ("textFitMinimumSize", "autoSizeMinTextSize"),
        ("textFitMaximumSize", "autoSizeMaxTextSize"),
        ("textFitStep", "autoSizeStepGranularity"),
    ] {
        let mut input = request();
        input["style"] = json!([resolved(property, name, 42., "px")]);
        for density in [1., 2., 2.625] {
            input["density"] = json!(density);
            input["attributes"][name] = json!("42px");
            let literal = edits(&input);
            input["attributes"][name] = json!("@dimen/device");
            assert_eq!(edits(&input), literal);
            assert_eq!(
                literal["replace"][0][1]["value"].as_f64(),
                Some(42. / density)
            );
        }
        input["density"] = Value::Null;
        let missing = edits(&input);
        assert_eq!(missing["unresolved"][0][0], 0);
        assert_eq!(missing["replace"], json!([]));
        input["density"] = json!(2);
        for unit in ["dp", "sp"] {
            input["style"][0] = resolved(property, name, 42., unit);
            assert_eq!(edits(&input)["replace"], json!([]));
        }
        input["style"][0] = resolved(property, name, 36., "px");
        assert_eq!(edits(&input)["replace"][0][1]["value"].as_f64(), Some(18.));
        input["attributes"] = json!({});
        assert_eq!(edits(&input)["replace"], json!([]));
    }
}

#[test]
fn a_reference_cannot_scale_an_unrelated_or_already_converted_write() {
    let mut input = request();
    input["attributes"]["textSize"] = json!("@dimen/device");
    input["style"] = json!([dimension("fontSize", 42., "px")]);
    for other in [
        Value::Null,
        json!({"path":"R.attr.width","unit":"px","value":42}),
        json!({"path":"R.attr.textSize","unit":"sp","value":42}),
        json!({"path":"R.attr.textSize","unit":"px","value":84}),
        json!({"path":"R.attr.textSize","unit":"px"}),
    ] {
        input["style"][0]["input"] = other;
        assert_eq!(edits(&input)["replace"], json!([]));
    }
}

#[test]
fn resolved_bounds_compare_in_logical_units_only_after_measurement() {
    let mut input = request();
    input["attributes"]["autoSizeMaxTextSize"] = json!("@dimen/device");
    input["style"] = json!([
        mode("grow-shrink"),
        dimension("textFitMinimumSize", 21., "dp"),
        resolved("textFitMaximumSize", "autoSizeMaxTextSize", 42., "px")
    ]);
    let equal = edits(&input);
    assert_eq!(equal["unresolved"][0][0], 2);
    assert_eq!(equal["append"], json!([]));
    input["density"] = json!(1);
    assert_eq!(edits(&input)["unresolved"], json!([]));
    assert_eq!(edits(&input)["append"][1][1], "textFitStep");
    input["density"] = json!(2);
    input["style"][1] = dimension("textFitMinimumSize", 21., "sp");
    assert_eq!(edits(&input)["unresolved"], json!([]));
    input["style"][1] = dimension("textFitMinimumSize", 22., "dp");
    assert_eq!(edits(&input)["unresolved"][0][0], 2);
}
