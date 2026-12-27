use super::*;
use crate::inputs::{INPUTS, declarations::Action};
use dui_core::source_model::StyleValue;
use serde_json::{Value, json};

fn expand(path: &str, value: Value, owner: &str) -> F {
    let raw = json!({"platform":"WinUI","path":path,"value":value,"owner":owner,"from":{"text":"source"},"on":"icon"});
    let rows = INPUTS
        .as_ref()
        .expect("inputs")
        .expand(&[serde_json::from_value(raw).expect("fact")]);
    assert_eq!(rows[0].string("on"), Some("icon"));
    assert_eq!(rows[0].at("from").string("text"), Some("source"));
    rows[0].clone()
}

fn written(key: &str, arg: &F) -> Value {
    let mut call = arg.clone();
    call.put("input", F::Text(format!("WinUI/UIElement.{key}")));
    call.put("index", F::numeric(0.));
    let reply = Action::Write.read(&call).expect("registered write");
    let value = reply.at("style").at("value").to_json();
    serde_json::from_value::<StyleValue>(value.clone()).expect("typed style");
    value
}

#[test]
fn transformed_group_retains_the_declared_order_and_zero_scale() {
    let v = json!({"type":"Microsoft.UI.Xaml.Media.TransformGroup","Children":[
        {"type":"Microsoft.UI.Xaml.Media.ScaleTransform","ScaleX":0,"ScaleY":2},
        {"type":"TranslateTransform","X":9,"Y":-5}]});
    let f = expand(
        "UIElement.RenderTransformProperty",
        v.clone(),
        "Microsoft.UI.Xaml.Controls.Grid",
    );
    let value = written(
        "RenderTransform",
        &F::object([("value", f.at("value").clone())]),
    );
    assert_eq!(value["operations"][0], json!({"scale":{"x":0,"y":2}}));
    assert_eq!(value["operations"][1]["translate"]["y"]["value"], -5);
    assert!(expand("UIElement.RenderTransform", v, "Other.Grid").has("problem"));
    for bad in [
        json!({"type":"ScaleTransform","ScaleX":null}),
        json!({"type":"Other.ScaleTransform","ScaleY":4}),
        json!({"type":"RotateTransform","ScaleX":1}),
    ] {
        assert!(expand("UIElement.RenderTransform", bad, "UIElement").has("problem"));
    }
    let reset = expand("UIElement.RenderTransform", Value::Null, "UIElement");
    assert_eq!(reset.at("value").to_json(), json!([]));
    let mut missing = F::object([]);
    assert!(prepare(&mut missing, "RenderTransform"));
    assert!(missing.has("problem"));
}

#[test]
fn moving_one_pivot_axis_keeps_positive_zero_on_the_other() {
    for (x, y, stationary) in [(3., 0., "y"), (-0., -2., "x")] {
        let f = expand(
            "UIElement.RenderTransform",
            json!({"type":"RotateTransform","Angle":45,"CenterX":x,"CenterY":y}),
            "UIElement",
        );
        let result = written(
            "RenderTransform",
            &F::object([("value", f.at("value").clone())]),
        );
        for i in [0, 2] {
            let n = result["operations"][i]["translate"][stationary]["value"]
                .as_f64()
                .expect("stationary axis");
            assert_eq!(n.to_bits(), 0_f64.to_bits());
        }
    }
}

#[test]
fn centered_depth_requires_a_supplied_positive_distance() {
    let ty = "Microsoft.UI.Xaml.Media.Media3D.PerspectiveTransform3D";
    for depth in [300, 640] {
        let f = expand(
            "UIElement.Transform3DProperty",
            json!({"type":ty,"Depth":depth,"OffsetX":0}),
            "UIElement",
        );
        assert_eq!(
            written("Transform3D", f.at("value").at("Depth")),
            json!({"kind":"length","value":depth,"unit":"dp"})
        );
    }
    for bad in [
        json!({"type":ty}),
        json!({"type":ty,"Depth":0}),
        json!({"type":ty,"Depth":10,"OffsetY":4}),
        json!({"type":ty,"Depth":{"value":10,"unit":"pt"}}),
    ] {
        assert!(expand("UIElement.Transform3D", bad, "UIElement").has("problem"));
    }
}
