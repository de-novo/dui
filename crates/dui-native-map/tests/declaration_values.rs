//! Read the same bound arguments through the typed register and the
//! declaration reader. Compound writes receive the arguments after binding.
use dui_native_map::{
    FactUnit, FactValue as F,
    foundation::{
        register::{Converted, KindContext, Register},
        rules::Rule,
    },
    inputs::declarations::{AREA, Action},
};
use serde_json::{Value, json};

fn read(kind: &str, input: Value) -> Option<Value> {
    let mut request: F = serde_json::from_value(input).expect("arguments");
    request.put("kind", F::Text(kind.into()));
    let rule = Rule {
        kind: Some(kind.into()),
        ..Default::default()
    };
    let unit: FactUnit = serde_json::from_value(request.at("unit").to_json()).expect("unit");
    let context = KindContext {
        rule: &rule,
        unit: &unit,
        platform: "",
    };
    let register = Register::new(&[&AREA], &[]).expect("declarations");
    let actual = match register.convert_value(kind, request.field("value"), &context) {
        Some(Converted::Value(v)) => Some(serde_json::to_value(v).expect("model value")),
        Some(Converted::Unconverted(_)) => None,
        None | Some(Converted::Nothing | Converted::Writes(_)) => {
            panic!("expected one registered reader for {kind}")
        }
    };
    assert_eq!(
        actual,
        Action::Value.read(&request).map(|v| v.to_json()),
        "{kind}: {request:?}"
    );
    actual
}

#[test]
fn absent_null_and_wrong_shapes_do_not_gain_defaults() {
    assert_eq!(AREA.kinds.len(), 8);
    for entry in AREA.kinds {
        for input in [
            json!({}),
            json!({"value":null}),
            json!({"value":false,"unit":"dp"}),
            json!({"value":{},"unit":"bad"}),
        ] {
            assert_eq!(read(entry.name, input), None, "{}", entry.name);
        }
    }
}

#[test]
fn shadow_units_color_presence_order_and_list_bounds() {
    let css = |value| read("cssShadows", json!({"value":value,"unit":"px"}));
    let shadow = json!({"x":-1,"y":2,"blur":0});
    let mut ink = shadow.clone();
    ink["color"] = json!([0, 1, 254, 255]);
    let stack = css(json!([shadow, ink])).expect("two shadows");
    assert_eq!(stack["layers"][0]["color"], "#0001feff");
    assert!(stack["layers"][1].get("color").is_none());
    assert_eq!(stack["layers"][1]["x"], json!({"value":-1,"unit":"px"}));
    assert_eq!(
        css(json!([])),
        Some(json!({"kind":"textShadows","layers":[]}))
    );
    assert!(css(Value::Array(vec![shadow.clone(); 32])).is_some());
    assert!(css(Value::Array(vec![shadow.clone(); 33])).is_none());
    for bad in [
        Value::Null,
        json!([0, 1, 254, 256]),
        json!([0, 0, 0.5, 255]),
    ] {
        ink["color"] = bad;
        assert!(css(json!([shadow, ink])).is_none());
    }
    let flutter = json!([{"offset":{"dx":1,"dy":-3},"blurSigma":2,"color":[1,2,3,255]}]);
    let apple = json!({"shadowOffset":{"width":1,"height":-3},"shadowBlurRadius":4,"shadowColor":[1,2,3,255]});
    for (kind, value) in [("flutterShadows", flutter), ("attributedShadow", apple)] {
        let out = read(kind, json!({"value":value,"unit":"dp"})).expect("text shadow");
        assert_eq!(out["layers"][0]["blur"], json!({"value":4,"unit":"dp"}));
        assert_eq!(out["layers"][0]["y"]["value"], -3);
        assert!(read(kind, json!({"value":value,"unit":"px"})).is_none());
        assert!(read(kind, json!({"value":value})).is_none());
    }
}

#[test]
fn offsets_and_alignment_keep_their_own_coordinate_systems() {
    let point = json!({"x":{"value":-1},"y":{"value":0}});
    let moved = json!({"x":{"value":-1,"unit":"dp"},"y":{"value":0,"unit":"dp"}});
    assert_eq!(
        read("translate", json!({"value":moved})),
        Some(json!({
            "kind":"transforms","operations":[{"translate":moved}]
        }))
    );
    assert_eq!(
        read("alignmentPosition", json!({"value":point})),
        Some(json!({
            "kind":"position","x":{"alignment":0},"y":{"alignment":0.5}
        }))
    );
    assert!(read("translate", json!({"value":point,"unit":"dp"})).is_none());
    assert!(read("alignmentPosition", json!({"value":moved})).is_none());
    for kind in ["alignmentPosition", "translate"] {
        assert!(read(kind, json!({"value":{"x":{"value":1}}})).is_none());
    }
}

#[test]
fn corner_coordinates_are_complete_and_blur_zero_stays_zero() {
    let mut corners = json!({});
    for corner in ["topLeft", "topRight", "bottomLeft", "bottomRight"] {
        for axis in ["X", "Y"] {
            corners[format!("{corner}{axis}")] = json!({"value":5,"unit":"dp"});
        }
    }
    let read_clip = |value| read("cornerClip", json!({"value":value}));
    let round = read("roundedClip", json!({"value":5,"unit":"dp"})).expect("clip");
    assert_eq!(read_clip(corners.clone()), Some(round));
    corners["bottomLeftY"]["value"] = json!(8);
    let clip = read_clip(corners.clone()).expect("elliptical");
    assert_eq!(
        clip["clips"][0]["shape"]["inset"]["round"]["bottomLeft"]["y"]["value"],
        8
    );
    corners["bottomLeftY"] = Value::Null;
    assert!(read_clip(corners).is_none());
    for kind in ["roundedClip", "flutterBlurRadius"] {
        for arg in [
            json!({"value":-1,"unit":"dp"}),
            json!({"value":2,"unit":"px"}),
            json!({"value":2}),
        ] {
            assert!(read(kind, arg).is_none());
        }
    }
    for (radius, expected) in [(0, 0.), (2, 3.3094)] {
        let blur = read("flutterBlurRadius", json!({"value":radius,"unit":"dp"})).expect("blur");
        assert_eq!(blur["value"].as_f64(), Some(expected));
    }
    assert!(read("flutterBlurRadius", json!({"value":f64::MAX,"unit":"dp"})).is_none());
}
