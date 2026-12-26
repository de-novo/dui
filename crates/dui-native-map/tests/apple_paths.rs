//! Replay resolved SDK arguments at the same declaration boundary as the host.
use dui_native_map::{FactValue as F, constructors, inputs::declarations::Action};
use serde_json::{Value, json};

const DASH: &str = "iOS/UIKit.UIBezierPath.setLineDash(_:count:phase:)";
const MAC_DASH: &str = "macOS/AppKit.NSBezierPath.setLineDash(_:count:phase:)";
const TRIM: &str = "iOS/SwiftUICore.Path.trimmedPath(from:to:)";

fn fact(v: Value) -> F {
    serde_json::from_value(v).expect("resolved fact")
}

fn write(name: &str, index: usize, value: &Value, axis: &str) -> Option<Value> {
    let request = fact(json!({"input":name,"index":index,"value":value,"yAxis":axis}));
    Some(Action::Write.read(&request)?.at("style").to_json())
}

fn pair(name: &str, value: &Value) -> [Option<Value>; 2] {
    [0, 1].map(|i| write(name, i, value, "down"))
}

fn dash(pattern: &[i32], count: usize, phase: i32) -> Value {
    json!({"pattern":{"value":pattern,"unit":"dp"},"count":{"value":count},"phase":{"value":phase,"unit":"dp"}})
}

#[test]
fn the_buffer_prefix_and_phase_are_one_call() {
    for name in [DASH, MAC_DASH] {
        for (pattern, count, offset) in [
            (vec![2, 5, 3], 3, -1),
            (vec![3, 4, 9], 2, 6),
            (vec![], 0, 0),
        ] {
            let [Some(array), Some(phase)] = pair(name, &dash(&pattern, count, offset)) else {
                panic!("{name}")
            };
            let expected = if count == 0 {
                json!({"kind":"keyword","value":"none"})
            } else {
                let lengths = pattern[..count]
                    .iter()
                    .map(|n| json!({"value":n,"unit":"dp"}))
                    .collect::<Vec<_>>();
                json!({"kind":"dashPattern","dashes":lengths})
            };
            assert_eq!(
                array,
                json!({"property":"strokeDashArray","value":expected})
            );
            assert_eq!(
                phase,
                json!({"property":"strokeDashOffset","value":{"kind":"length","value":offset,"unit":"dp"}})
            );
        }
    }
}

#[test]
fn incomplete_and_invalid_calls_set_neither_property() {
    for bad in [dash(&[1], 2, 0), dash(&[-1, 2], 2, 4), dash(&[0, 0], 2, 4)] {
        assert_eq!(pair(DASH, &bad), [None, None]);
    }
    for key in ["pattern", "count", "phase"] {
        let mut v = dash(&[2, 3], 2, -1);
        v[key]["unit"] = json!("px");
        assert_eq!(pair(MAC_DASH, &v), [None, None]);
        v.as_object_mut().expect("arguments").remove(key);
        assert_eq!(pair(DASH, &v), [None, None]);
    }
    for count in [json!(-1), json!(1.5), json!("1"), Value::Null] {
        let mut v = dash(&[2, 3], 2, -1);
        v["count"]["value"] = count;
        assert_eq!(pair(DASH, &v), [None, None]);
    }
}

#[test]
fn trim_uses_only_two_explicit_ordered_fractions() {
    for name in [TRIM, "macOS/SwiftUICore.Path.trimmedPath(from:to:)"] {
        for (start, end) in [(0.25, 0.75), (0., 1.)] {
            let args = json!({"from":{"value":start},"to":{"value":end}});
            let [Some(a), Some(b)] = pair(name, &args) else {
                panic!("interval")
            };
            assert_eq!(a["property"], "pathTrimStart");
            assert_eq!(b["property"], "pathTrimEnd");
            assert_eq!(a["value"]["value"].as_f64(), Some(start));
            assert_eq!(b["value"]["value"].as_f64(), Some(end));
        }
        for bad in [
            json!({}),
            json!({"from":{"value":0}}),
            json!({"to":{"value":1}}),
            json!({"from":{"value":0.8},"to":{"value":0.2}}),
            json!({"from":{"value":-0.1},"to":{"value":1}}),
            json!({"from":{"value":0},"to":{"value":1.1}}),
            json!({"from":{"value":0,"unit":"dp"},"to":{"value":1}}),
        ] {
            assert_eq!(pair(name, &bad), [None, None]);
        }
    }
}

#[test]
fn constructor_origin_direction_and_closing_edge_are_observable() {
    let rect = json!({"x":3,"y":4,"width":40,"height":32});
    for (name, oval) in [
        ("iOS/UIKit.UIBezierPath.init(rect:)", false),
        ("macOS/AppKit.NSBezierPath.init(rect:)", false),
        ("iOS/UIKit.UIBezierPath.init(ovalIn:)", true),
        ("iOS/SwiftUICore.Path.init(ellipseIn:)", true),
    ] {
        let style = write(name, 0, &rect, "down").expect("geometry");
        assert_eq!(style["property"], "pathData");
        let parts = style["value"]["clips"][0]["shape"]["path"]["segments"]
            .as_array()
            .expect("path");
        let (x, y, verb, count) = if oval {
            (43, 20, "cubic", 6)
        } else {
            (3, 4, "line", 5)
        };
        assert_eq!(parts.len(), count);
        assert_eq!(parts[0], json!({"kind":"move","x":x,"y":y}));
        assert_eq!(parts[1]["kind"], verb);
        assert_eq!(parts[count - 1]["kind"], "close");
        assert!(write(name, 0, &rect, "up").is_none());
        for invalid in [
            json!({"width":1,"height":2}),
            json!({"x":0,"y":0,"width":0,"height":2}),
            json!([3, 4, 40, 32]),
        ] {
            assert!(write(name, 0, &invalid, "down").is_none());
        }
    }
}

#[test]
fn concrete_paths_accept_only_absolute_cg_elements() {
    let start = json!({"op":"moveTo","x":3,"y":4});
    let path = json!({"segments":[start,{"op":"lineTo","x":43,"y":4},
        {"op":"quadTo","x1":43,"y1":9,"x":36,"y":18},
        {"op":"cubicTo","x1":36,"y1":20,"x2":8,"y2":18,"x":3,"y":12},{"op":"close"}]});
    for name in [
        "iOS/UIKit.UIBezierPath.cgPath",
        "iOS/UIKit.UIBezierPath.init(cgPath:)",
        "macOS/AppKit.NSBezierPath.cgPath",
        "macOS/AppKit.NSBezierPath.CGPath",
        "macOS/AppKit.NSBezierPath.init(cgPath:)",
        "macOS/SwiftUICore.Path.cgPath",
        "iOS/SwiftUICore.Path.cgPath",
    ] {
        let style = write(name, 0, &path, "down").expect("cgPath");
        let parts = &style["value"]["clips"][0]["shape"]["path"]["segments"];
        assert_eq!(
            parts[2],
            json!({"kind":"quadratic","x1":43,"y1":9,"x":36,"y":18})
        );
        assert_eq!(parts[3]["x2"], 8);
        assert!(write(name, 0, &path, "up").is_none());
        for bad in [
            Value::Null,
            json!({"segments":[]}),
            json!({"data":"M 1 2"}),
            json!({"segments":[{"op":"lineTo","x":0,"y":0}]}),
            json!({"segments":[start,{"op":"lineTo","x":0}]}),
            json!({"segments":[start,{"op":"lineTo","relative":true,"x":3,"y":4}]}),
        ] {
            assert!(write(name, 0, &bad, "down").is_none());
        }
    }
}

#[test]
fn appkit_names_preserve_the_sdk_case_and_select_the_model_value() {
    for (ty, field, choices) in [
        (
            "LineCapStyle",
            "lineCapStyle",
            &[("butt", "butt"), ("round", "round"), ("square", "square")][..],
        ),
        (
            "LineJoinStyle",
            "lineJoinStyle",
            &[("miter", "miter"), ("round", "round"), ("bevel", "bevel")],
        ),
        (
            "WindingRule",
            "windingRule",
            &[("evenOdd", "evenodd"), ("nonZero", "nonzero")],
        ),
    ] {
        let name = format!("macOS/AppKit.NSBezierPath.{field}");
        for &(case, expected) in choices {
            let api = format!("AppKit.NSBezierPath.{ty}.{case}");
            let value = constructors::Action::Named
                .read(&fact(json!({"platform":"macOS","api":api})))
                .expect("named constant");
            assert_eq!(value.string("value"), Some(case));
            let style = write(&name, 0, &value.at("value").to_json(), "down").expect("keyword");
            assert_eq!(style["value"]["value"], expected);
        }
        assert!(write(&name, 0, &json!("unknown"), "down").is_none());
    }
}
