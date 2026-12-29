//! WinUI transforms: order, pivots, resets and their original source.
use super::desktop::{convert, gap, length, styled};
use super::*;

const MEDIA: &str = "Microsoft.UI.Xaml.Media.";

fn win(path: &str, input: V, owner: &str) -> V {
    convert(
        "WinUI",
        json!([[format!("UIElement.{path}"),input,{"owner":owner}]]),
        json!([]),
    )
}
fn moved(x: i32, y: i32) -> V {
    json!({"translate":{"x":dp(x),"y":dp(y)}})
}

#[test]
fn winui_transforms_keep_order_pivots_zero_scale_namespace_and_an_explicit_reset() {
    let media = |kind: &str, more: V| with(&json!({"type":format!("{MEDIA}{kind}")}), more);
    let scale = media("ScaleTransform", json!({"ScaleX":0,"ScaleY":2,"CenterX":3}));
    let group = media(
        "TransformGroup",
        json!({"Children":[scale,media("TranslateTransform",json!({"Y":7}))]}),
    );
    let vertical = media("RotateTransform", json!({"Angle":45,"CenterY":-2}));
    let element = |path: &str, input: V| win(path, input, "UIElement");
    let depth = |more: V| media("Media3D.PerspectiveTransform3D", more);
    let mut steps = vec![
        win(
            "RenderTransformProperty",
            group.clone(),
            "Microsoft.UI.Xaml.Controls.Grid",
        ),
        element("RenderTransform", vertical),
        element("RenderTransform", json!(null)),
        element("RenderTransform", json!([])),
        convert("WinUI", json!([]), json!([])),
        element(
            "Transform3DProperty",
            depth(json!({"Depth":320,"OffsetX":0})),
        ),
        element(
            "Transform3DProperty",
            depth(json!({"Depth":640,"OffsetX":0})),
        ),
    ];
    let first = steps.len();
    steps.extend([
        win("RenderTransform", group, "Other.Grid"),
        element("RenderTransform", with(&scale, json!({"ScaleX":null}))),
        element(
            "RenderTransform",
            with(&scale, json!({"type":"Other.ScaleTransform"})),
        ),
        element(
            "RenderTransform",
            media("TranslateTransform", json!({"ScaleX":3})),
        ),
        element("Transform3D", depth(json!({}))),
        element("Transform3D", depth(json!({"Depth":0}))),
        element("Transform3D", depth(json!({"Depth":320,"OffsetY":1}))),
        element(
            "Transform3D",
            depth(json!({"Depth":{"value":20,"unit":"pt"}})),
        ),
    ]);
    let rows = run(steps);
    assert_eq!(
        styled(&rows[0], "transform", None),
        &json!({"kind":"transforms","operations":[
            moved(-3,0),{"scale":{"x":0,"y":2}},moved(3,0),moved(0,7)
        ]})
    );
    assert_eq!(
        styled(&rows[1], "transform", None),
        &json!({"kind":"transforms","operations":[
            moved(0,2),{"rotate":{"degrees":45}},moved(0,-2)
        ]})
    );
    let reset = value(&rows[2]);
    assert_eq!(reset, value(&rows[3]));
    assert_ne!(reset, value(&rows[4]));
    assert_eq!(styled(&rows[5], "perspectiveDistance", None), &length(320));
    assert_eq!(styled(&rows[6], "perspectiveDistance", None), &length(640));
    for row in &rows[first..] {
        gap(row);
    }
}

#[test]
fn a_desktop_fixture_reset_leaves_only_the_final_winui_transform_with_its_original_source() {
    let data: V = serde_json::from_str(include_str!(
        "../../../../../../../fixtures/native-styles/desktop.json"
    ))
    .expect("fixture");
    let sample = list(&data["cases"])
        .iter()
        .find(|case| {
            list(&case["facts"])
                .iter()
                .any(|fact| fact["input"] == "WinUI/UIElement.Visibility")
        })
        .expect("the WinUI case");
    let facts: Vec<_> = list(&sample["facts"])
        .iter()
        .enumerate()
        .map(|(index, fact)| {
            let input = fact["input"].as_str().expect("input");
            let mut parts = input.split('/');
            json!({
                "platform":parts.next(),"path":parts.next(),
                "value":fact.get("value").cloned().unwrap_or_else(undefined),
                "from":{"syntax":"inline","text":input,"location":{
                    "file":"view.xaml","line":index+1,"column":1,"start":index,"end":index+1}}
            })
        })
        .collect();
    let rows = run(vec![call(
        "offline-styles.convertElements",
        json!([[facts]]),
    )]);
    let row = &value(&rows[0])[0];
    assert_eq!(row["unresolvedStyle"], json!([]));
    let style = list(&row["style"]);
    let written: V = style
        .iter()
        .map(|item| json!({"property":item["property"],"value":item["value"]}))
        .collect();
    assert!(!style.is_empty());
    assert_eq!(written, sample["style"]);
    let last = &facts.last().expect("facts")["from"];
    for item in style {
        assert_eq!(&item["from"], last);
    }
}
