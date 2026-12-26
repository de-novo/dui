//! Probe SDK values even when a different spelling already earned coverage.
//! Each expected set is checked after removal and model type validation.
use super::{Case, fact};
use serde_json::{Value, json};

fn check(id: &str, value: Value, properties: &'static [&'static str]) -> Case {
    Case {
        id: id.into(),
        facts: vec![fact(id, json!({"value":value})).expect("desktop control")],
        at: 0,
        expected: Some(properties),
    }
}

fn attributes(out: &mut Vec<Case>) {
    for widget in ["CellRendererText", "Entry", "Inscription", "Label", "Text"] {
        let id = format!("GTK/{widget}.attributes");
        // PANGO_ATTR_INSERT_HYPHENS is 28. An explicit reset must survive
        // removal even though the initial value also happens to be auto.
        let list = |value| json!([{"type":28,"value":value}]);
        out.push(check(&id, list(1), &["hyphenationCharacter"]));
        out.push(check(&id, list(0), &[]));
        out.push(check(&id, list(2), &[]));
        out.push(check(&id, json!([]), &[]));
        let mut overridden = check(&id, list(1), &[]);
        overridden
            .facts
            .push(fact("GTK/TextTag.insert-hyphens", json!({"value":true})).expect("reset"));
        out.push(overridden);
    }
    out.push(check("GTK/TextTag.insert-hyphens", json!(false), &[]));
    for value in [json!("15px"), json!({"size":15360,"size_is_absolute":true})] {
        out.push(check("GTK/TextTag.font-desc", value, &["fontSize"]));
    }
    out.push(check(
        "GTK/Label.attributes",
        json!([{"type":20,"value":15360}]),
        &["fontSize"],
    ));
}

fn enums(out: &mut Vec<Case>) {
    for suffix in ["", "Property"] {
        let mut win = |key: &str, value: Value, props: &'static [&'static str]| {
            out.push(check(
                &format!("WinUI/UIElement.{key}{suffix}"),
                value,
                props,
            ));
        };
        win("Visibility", json!(1), &["display"]);
        win("Visibility", json!("Visibility.Collapsed"), &["display"]);
        win("Visibility", json!(0), &[]);
        win("CompositeMode", json!(1), &["blendMode"]);
        win(
            "CompositeMode",
            json!("ElementCompositeMode.MinBlend"),
            &["blendMode"],
        );
        win("CompositeMode", json!(0), &[]);
        win("HighContrastAdjustment", json!(0), &["systemColorOverride"]);
        win(
            "HighContrastAdjustment",
            json!(u32::MAX),
            &["systemColorOverride"],
        );
        win("HighContrastAdjustment", json!(0x8000_0000u32), &[]);
        win("UseLayoutRounding", json!(false), &["pixelSnapping"]);
        win("UseLayoutRounding", json!(true), &["pixelSnapping"]);
        win(
            "Clip",
            json!({"type":"RectangleGeometry","Rect":{"X":1,"Y":0,"Width":10,"Height":20}}),
            &["clipShape"],
        );
        win(
            "RenderTransformOrigin",
            json!({"X":0.25,"Y":1}),
            &["transformOriginX", "transformOriginY"],
        );
        win(
            "RenderTransform",
            json!({"type":"TransformGroup","Children":[{"type":"MatrixTransform",
            "Matrix":{"M11":1,"M12":2,"M21":3,"M22":4,"OffsetX":14,"OffsetY":2}}]}),
            &["transform"],
        );
    }
}

fn transforms(out: &mut Vec<Case>) {
    let mut qt = json!({});
    let mut win = json!({});
    for (i, n) in [1, 2, 0, 0, 3, 4, 0, 0, 0, 0, 1, 0, 14, 5, 0, 1]
        .into_iter()
        .enumerate()
    {
        let (row, column) = (1 + i / 4, 1 + i % 4);
        qt[format!("m{column}{row}")] = json!(n);
        win[format!("M{row}{column}")] = json!(n);
    }
    out.push(check(
        "Qt/Item.transformOrigin",
        json!("Item.BottomRight"),
        &["transformOriginX", "transformOriginY"],
    ));
    out.push(check(
        "Qt/Item.transform",
        json!([{"type":"Matrix4x4","matrix":qt}]),
        &["transform", "transformOriginX", "transformOriginY"],
    ));
    out.push(check(
        "WinUI/UIElement.TransformMatrix",
        win,
        &["transform"],
    ));
    for (key, xyz) in [
        ("Translation", [4, 8, 0]),
        ("Scale", [2, 3, 1]),
        ("CenterPoint", [5, 3, 0]),
        ("RotationAxis", [1, 0, 0]),
    ] {
        let [x, y, z] = xyz;
        let mut case = check(
            &format!("WinUI/UIElement.{key}"),
            json!({"X":x,"Y":y,"Z":z}),
            &["transform"],
        );
        if matches!(key, "CenterPoint" | "RotationAxis") {
            case.facts
                .push(fact("WinUI/UIElement.Rotation", json!({"value":30})).expect("angle"));
        }
        out.push(case);
    }
}

pub(super) fn controls() -> Vec<Case> {
    let mut out = Vec::new();
    attributes(&mut out);
    enums(&mut out);
    transforms(&mut out);
    out
}
