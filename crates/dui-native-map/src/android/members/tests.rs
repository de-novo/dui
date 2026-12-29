mod layout;

use super::{F, Value, json};
use crate::inputs::{ElementInputs, groups};
use dui_core::source_model::{StyleProperty, StyleValue, accepts_style_value};

fn entry(name: &str, fact: Value) -> F {
    serde_json::from_value(json!({"rule":{"part":name},"fact":fact})).expect("resolved fact")
}

fn read(kind: &str, fields: &[F]) -> Option<Vec<Value>> {
    let writes = groups::combine(kind, fields, &ElementInputs::default())?;
    for write in &writes {
        let property: StyleProperty =
            serde_json::from_value(write["property"].clone()).expect("model property");
        let value: StyleValue =
            serde_json::from_value(write["value"].clone()).expect("typed output");
        assert!(accepts_style_value(property, &value), "{write}");
    }
    Some(writes)
}

#[test]
fn indent_defaults_apply_only_to_absent_arguments() {
    let kind = "composeTextIndents";
    let mut fields = vec![entry("rest", json!({"value":3,"unit":"sp"}))];
    let hanging = read(kind, &fields).expect("hanging indent");
    assert_eq!(hanging[0]["value"]["value"].as_f64(), Some(-3.));
    assert_eq!(hanging[1]["property"], "paddingStart");
    fields.push(entry("first", json!({"value":9,"unit":"sp"})));
    let indented = read(kind, &fields).expect("both arguments");
    assert_eq!(indented[0]["value"]["value"].as_f64(), Some(6.));
    assert_eq!(indented[1], hanging[1]);
    for invalid in [
        json!({"value":9,"unit":"em"}),
        json!({"problem":"unknown"}),
        json!({"value":null,"unit":"sp"}),
    ] {
        fields[1] = entry("first", invalid);
        assert!(read(kind, &fields).is_none());
    }
}

#[test]
fn trim_requires_two_observed_flags() {
    let fields = [
        entry("first", json!({"value":false})),
        entry("last", json!({"value":true})),
    ];
    let kind = "composeTrimEdges";
    let writes = read(kind, &fields).expect("one edge");
    assert_eq!(writes[0]["value"]["value"], "end");
    assert_eq!(writes[1]["value"]["value"], "text text");
    assert!(read(kind, &fields[..1]).is_none());
    assert!(read(kind, &fields[1..]).is_none());
}

#[test]
fn shadow_needs_pixel_geometry_and_color() {
    let kind = "composeShadowFields";
    let mut fields = [
        entry("offset", json!({"value":{"x":-4,"y":3},"unit":"px"})),
        entry("color", json!({"value":[0,128,255,255]})),
        entry("blurRadius", json!({"value":5,"unit":"px"})),
    ];
    let writes = read(kind, &fields).expect("complete shadow");
    let layer = &writes[0]["value"]["layers"][0];
    assert_eq!(layer["x"]["value"].as_f64(), Some(-4.));
    assert_eq!(layer["blur"]["unit"], "px");
    assert!(read(kind, &fields[..2]).is_none());
    fields[2] = entry("blurRadius", json!({"value":5,"unit":"dp"}));
    assert!(read(kind, &fields).is_none());
}

#[test]
fn gradient_uses_resolved_stops_and_only_supported_geometry() {
    let kind = "androidGradientStops";
    let mut fields = vec![entry("startColor", json!({"value":[0,128,255,255]}))];
    assert!(read(kind, &fields).is_none());
    fields.push(entry("endColor", json!({"value":[255,128,0,255]})));
    let angle = |fields: &[F]| {
        let writes = read(kind, fields)?;
        writes[0]["value"]["layers"][0]["paint"]["angle"].as_f64()
    };
    assert_eq!(angle(&fields), Some(90.));
    fields.push(entry("angle", json!({"value":90})));
    assert_eq!(angle(&fields), Some(0.));
    fields[2] = entry("angle", json!({"value":45}));
    assert!(read(kind, &fields).is_none());
    fields[2] = entry("type", json!({"value":"radial"}));
    assert!(read(kind, &fields).is_none());
    fields.push(entry("gradientRadius", json!({"value":15,"unit":"dp"})));
    let radial = read(kind, &fields).expect("radial paint");
    assert_eq!(
        radial[0]["value"]["layers"][0]["paint"]["kind"],
        "radialGradient"
    );
}
