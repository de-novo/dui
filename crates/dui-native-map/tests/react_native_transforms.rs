//! Exercise the SDK expansion and the same list reader used by the host.
use dui_native_map::{
    FactValue as F,
    inputs::{ElementInputs, INPUTS, shapes},
};
use serde_json::{Value, json};

fn expand(input: Value) -> Value {
    let fact: F = serde_json::from_value(input).expect("input");
    let output = INPUTS.as_ref().expect("tables").expand(&[fact]);
    assert_eq!(output.len(), 1);
    output[0].to_json()
}

fn fact(path: &str, value: Value) -> Value {
    json!({"platform":"ReactNative","path":path,"value":value,"from":{"text":"source"},"state":"pressed"})
}

#[test]
fn an_inherited_list_keeps_units_and_reverses_once() {
    let source = fact(
        "ImageStyle.transform",
        json!([
            {"perspective":500}, {"translate":[-12,"30%"]}, {"rotateZ":"-45deg"},
            {"skewX":"0.5rad"}, {"scale":2}
        ]),
    );
    let expanded = expand(source.clone());
    for key in ["path", "from", "state"] {
        assert_eq!(expanded[key], source[key]);
    }
    let value: F = serde_json::from_value(expanded["value"].clone()).expect("transform");
    let result = shapes::read(
        "transforms",
        &value,
        &Value::Null,
        &F::Null,
        &ElementInputs::default(),
    )
    .expect("list");
    assert_eq!(
        result["operations"],
        json!([
            {"scale":{"x":2,"y":2}},
            {"skew":{"x":28.64789,"y":0.0}},
            {"rotate":{"degrees":-45.0}},
            {"translate":{"x":{"value":-12,"unit":"dp"},"y":{"value":30,"unit":"percent"}}},
            {"perspective":{"distance":{"value":500,"unit":"dp"}}}
        ])
    );
}

#[test]
fn axis_forms_are_idempotent_and_preserve_the_sdk_defaults() {
    for (raw, expected) in [
        (json!("top"), json!([["percent", 50], ["dp", 0], ["dp", 0]])),
        (
            json!("bottom right -2.5px"),
            json!([["percent", 100], ["percent", 100], ["dp", -2.5]]),
        ),
        (
            json!("12px 30%"),
            json!([["dp", 12], ["percent", 30], ["dp", 0]]),
        ),
        (
            json!([-10, 3, 4]),
            json!([["dp", -10], ["dp", 3], ["dp", 4]]),
        ),
        (
            json!(["-25%", "50%", -7]),
            json!([["percent", -25], ["percent", 50], ["dp", -7]]),
        ),
    ] {
        let f = expand(fact("TextStyle.transformOrigin", raw));
        assert!(f.get("problem").is_none());
        for (i, key) in ["x", "y", "z"].iter().enumerate() {
            let member = &f["value"][*key];
            assert_eq!(json!([member["unit"], member["value"]]), expected[i]);
        }
        assert_eq!(expand(f.clone()), f);
    }
    let old = expand(fact("ViewStyle.transformOrigin", json!({"z":{"value":0}})));
    assert_eq!(old["value"], json!({"z":{"value":0,"unit":"dp"}}));
    let list = expand(fact(
        "ViewStyle.transform",
        json!([{"translateY":"-5%"},{"translateX":3},{"rotateX":"1rad"},{"rotateY":"1deg"}]),
    ));
    assert_eq!(
        list["value"],
        json!([
            {"translateY":{"value":-5,"unit":"percent"}},{"translateX":{"value":3,"unit":"dp"}},
            {"rotateX":{"value":1,"unit":"rad"}},{"rotateY":{"value":1,"unit":"deg"}}
        ])
    );
    assert_eq!(expand(list.clone()), list);
}

#[test]
fn invalid_or_unresolved_sources_never_yield_partial_axes() {
    for raw in [
        json!([1, 2]),
        json!([1, 2, "30%"]),
        json!([1, 2, 3, 4]),
        json!(["10px", 0, 0]),
        json!("top 5px"),
        json!("right left"),
        json!("left top 1%"),
        json!("1px 2px 3px 4px"),
        json!("0.5"),
        json!("NaNpx"),
        json!("center 5em"),
        json!(""),
    ] {
        let input = fact("ViewStyle.transformOrigin", raw);
        let out = expand(input.clone());
        assert!(out["problem"].is_string(), "{out}");
        assert_eq!(out["value"], input["value"]);
        assert_eq!(out["from"], input["from"]);
    }
    for op in [
        json!({"translateX":null}),
        json!({"translate":[0]}),
        json!({"translate":[0,1,"2%"]}),
        json!({"rotate":2}),
        json!({"rotate":"0.25turn"}),
        json!({"skewX":"3deg!"}),
        json!({"rotate":"1deg","scale":2}),
    ] {
        let input = fact("ViewStyle.transform", json!([{"translateX":1},op]));
        let out = expand(input.clone());
        assert!(out["problem"].is_string(), "{out}");
        assert_eq!(out["value"], input["value"]);
    }
    for (key, v) in [
        ("problem", "unresolved callback"),
        ("platform", "GTK"),
        ("unit", "dp"),
    ] {
        let mut input = fact("TextStyle.transformOrigin", json!([1, 2, 3]));
        input[key] = json!(v);
        assert_eq!(expand(input.clone()), input);
    }
}
