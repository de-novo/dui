//! Replay named SDK values and the declaration that consumes each value.
use dui_core::source_model::StyleValue;
use dui_native_map::{FactValue as F, constructors, inputs::declarations::Action};
use serde_json::{Value, json};

const OWNER: &str = "SwiftUICore.GraphicsContext.addFilter(_:options:)";

fn fact(value: Value) -> F {
    serde_json::from_value(value).expect("resolved fact")
}

fn named(platform: &str, api: &str) -> Value {
    let request = fact(json!({"platform":platform,"api":api,"arguments":[]}));
    constructors::Action::Named
        .read(&request)
        .expect("lookup")
        .to_json()
}

fn write(request: Value) -> Option<Value> {
    let result = Action::Write.read(&fact(request))?.at("style").to_json();
    serde_json::from_value::<StyleValue>(result["value"].clone()).expect("model value");
    Some(result)
}

fn apply(platform: &str, path: &str, args: Value) -> Option<Value> {
    let api = format!("SwiftUICore.GraphicsContext.{path}");
    let entry = &named(platform, &api)["entry"];
    assert_eq!(entry["make"], "record", "{platform}/{api}");
    assert!(write(json!({"input":format!("{platform}/{api}"),"value":args})).is_none());
    let constructor = fact(json!({"make":entry["make"],"options":entry["options"],"args":args}));
    let recipe = constructors::Action::Make
        .read(&constructor)
        .expect("record");
    assert_eq!(recipe.at("record"), &F::Bool(true));
    let tag = recipe.at("kind").text().expect("constructor identity");
    let request = json!({"input":format!("{platform}/{OWNER}"),
        "element":{"sdkType":tag},"value":{"filter":{"value":args},"options":{"value":[]}}});
    let result = write(request)?;
    assert_eq!(result["property"], "filter");
    Some(result["value"]["operations"].clone())
}

#[test]
fn both_sdk_inventories_use_the_same_filter_math() {
    for (platform, prefix) in [("iOS", "Filter."), ("macOS", "")] {
        let run = |name: &str, args| apply(platform, &format!("{prefix}{name}"), args);
        let amount = |n: f64| json!({"amount":{"value":n}});
        for (name, kind, n) in [
            ("contrast(_:)", "contrast", 1.5),
            ("saturation(_:)", "saturate", 2.5),
            ("grayscale(_:)", "grayscale", 0.25),
            ("colorInvert(_:)", "invert", 0.5),
        ] {
            assert_eq!(
                run(name, amount(n)),
                Some(json!([{"kind":kind,"amount":n}]))
            );
            for bad in [
                json!({"amount":{"value":1,"unit":"dp"}}),
                amount(-0.1),
                json!({"amount":{"value":"1"}}),
                json!({"amount":{"value":1},"extra":{"value":1}}),
            ] {
                assert_eq!(run(name, bad), None);
            }
        }
        let invert = run("colorInvert(_:)", json!({})).expect("SDK default");
        assert_eq!(invert[0]["kind"], "invert");
        assert_eq!(invert[0]["amount"].as_f64(), Some(1.));
        assert_eq!(
            run("brightness(_:)", amount(-0.25)),
            Some(json!([
                {"kind":"brightness","amount":0.666667},{"kind":"contrast","amount":1.5}
            ]))
        );
        for name in ["grayscale(_:)", "colorInvert(_:)", "brightness(_:)"] {
            assert_eq!(run(name, amount(1.01)), None);
        }
        assert_eq!(
            run(
                "hueRotation(_:)",
                json!({"angle":{"value":{"degrees":{"value":-22.5}}}})
            ),
            Some(json!([{"kind":"hueRotate","degrees":-22.5}]))
        );
        assert_eq!(run("hueRotation(_:)", json!({"angle":{"value":45}})), None);
        let blur = "blur(radius:options:)";
        assert_eq!(
            run(blur, json!({"radius":{"value":2.5,"unit":"dp"}})),
            Some(json!([{"kind":"blur","radius":{"value":2.5,"unit":"dp"}}]))
        );
        for bad in [
            json!({}),
            json!({"radius":{"value":-1,"unit":"dp"}}),
            json!({"radius":{"value":1,"unit":"px"}}),
            json!({"radius":{"value":1,"unit":"dp"},"options":{"value":["opaque"]}}),
        ] {
            assert_eq!(run(blur, bad), None);
        }
    }
}

#[test]
fn alpha_threshold_keeps_the_closed_interval_and_declared_defaults() {
    for (platform, prefix) in [("iOS", "Filter."), ("macOS", "")] {
        let path = format!("{prefix}alphaThreshold(min:max:color:)");
        let run = |args| apply(platform, &path, args);
        assert_eq!(
            run(json!({"min":{"value":0.25}})),
            Some(json!([
                {"kind":"alphaThreshold","min":0.25,"max":1,"color":"#000000ff"}
            ]))
        );
        assert_eq!(
            run(json!({"min":{"value":0.5},"max":{"value":0.5},"color":{"value":[1,20,255,128]}})),
            Some(json!([{"kind":"alphaThreshold","min":0.5,"max":0.5,"color":"#0114ff80"}]))
        );
        for bad in [
            json!({}),
            json!({"min":{"value":-0.1}}),
            json!({"min":{"value":0.75},"max":{"value":0.5}}),
            json!({"min":{"value":0.2},"max":{"value":1.1}}),
            json!({"min":{"value":0,"unit":"dp"}}),
            json!({"min":{"value":0},"color":{"value":"black"}}),
        ] {
            assert_eq!(run(bad), None);
        }
    }
}

#[test]
fn shadow_requires_resolved_color_and_an_ordinary_composite() {
    let run = |args| {
        apply(
            "iOS",
            "Filter.shadow(color:radius:x:y:blendMode:options:)",
            args,
        )
    };
    let args = json!({"color":{"value":[20,30,40,128]},"radius":{"value":2.5,"unit":"dp"},
        "x":{"value":-3.5,"unit":"dp"},"blendMode":{"value":"normal"},"options":{"value":[]}});
    let result = run(args.clone()).expect("shadow");
    assert_eq!(result[0]["kind"], "dropShadow");
    assert_eq!(result[0]["color"], "#141e2880");
    for (key, n) in [("x", -3.5), ("y", 0.), ("blur", 5.)] {
        assert_eq!(result[0][key]["value"].as_f64(), Some(n));
        assert_eq!(result[0][key]["unit"], "dp");
    }
    for (key, value) in [
        ("color", json!([20, 30, 40, 256])),
        ("blendMode", json!("multiply")),
        ("options", json!(["shadowAbove"])),
        ("radius", json!(-1)),
    ] {
        let mut bad = args.clone();
        bad[key]["value"] = value;
        assert_eq!(run(bad), None);
    }
    assert_eq!(run(json!({"radius":{"value":3,"unit":"dp"}})), None);
}

#[test]
fn the_tag_and_owner_are_independently_required() {
    let owner = format!("iOS/{OWNER}");
    let request = json!({"input":owner,"element":{"sdkType":"contextContrast"},
        "value":{"filter":{"value":{"amount":{"value":0.5}}}}});
    assert!(write(request.clone()).is_some());
    for (pointer, value) in [
        ("/element", json!({})),
        ("/element/sdkType", json!("shadowStyle")),
        ("/value", json!({})),
        (
            "/input",
            json!("iOS/SwiftUICore.GraphicsContext.Filter.contrast(_:)"),
        ),
    ] {
        let mut invalid = request.clone();
        *invalid.pointer_mut(pointer).expect("test field") = value;
        assert_eq!(write(invalid), None);
    }
    for options in [
        json!({"value":["linearColor"]}),
        json!({"value":[],"unit":"dp"}),
        json!({"value":null}),
    ] {
        let mut invalid = request.clone();
        invalid["value"]["options"] = options;
        assert_eq!(write(invalid), None);
    }
}

fn appkit(owner: &str, property: &str, ty: &str, values: &[(&str, &str)]) {
    let input = format!("macOS/AppKit.NSGraphicsContext.{owner}");
    for (name, expected) in values {
        let api = format!("AppKit.{ty}.{name}");
        let value = &named("macOS", &api)["value"];
        assert_eq!(value, &json!(name));
        assert!(named("iOS", &api)["reason"].is_string());
        assert!(write(json!({"input":format!("macOS/{api}"),"value":value})).is_none());
        assert_eq!(
            write(json!({"input":input,"value":value})),
            Some(json!({"property":property,"value":{"kind":"keyword","value":expected}}))
        );
        assert!(write(json!({"input":input,"value":value,"unit":"dp"})).is_none());
    }
    for bad in [
        json!("unknown"),
        json!("normal"),
        json!(1),
        json!(false),
        Value::Null,
    ] {
        assert!(write(json!({"input":input,"value":bad})).is_none());
    }
    assert!(write(json!({"input":input})).is_none());
}

#[test]
fn appkit_operations_and_interpolation_have_separate_domains() {
    appkit(
        "compositingOperation",
        "blendMode",
        "NSCompositingOperation",
        &[
            ("clear", "clear"),
            ("copy", "source"),
            ("sourceOver", "normal"),
            ("sourceIn", "source-in"),
            ("sourceOut", "source-out"),
            ("sourceAtop", "source-atop"),
            ("destinationOver", "destination-over"),
            ("destinationIn", "destination-in"),
            ("destinationOut", "destination-out"),
            ("destinationAtop", "destination-atop"),
            ("xor", "xor"),
            ("plusDarker", "plus-darker"),
            ("plusLighter", "plus-lighter"),
            ("multiply", "multiply"),
            ("screen", "screen"),
            ("overlay", "overlay"),
            ("darken", "darken"),
            ("lighten", "lighten"),
            ("colorDodge", "color-dodge"),
            ("colorBurn", "color-burn"),
            ("softLight", "soft-light"),
            ("hardLight", "hard-light"),
            ("difference", "difference"),
            ("exclusion", "exclusion"),
            ("hue", "hue"),
            ("saturation", "saturation"),
            ("color", "color"),
            ("luminosity", "luminosity"),
        ],
    );
    appkit(
        "imageInterpolation",
        "imageSampling",
        "NSImageInterpolation",
        &[
            ("default", "auto"),
            ("none", "pixelated"),
            ("low", "smooth"),
            ("medium", "smooth"),
            ("high", "high-quality"),
        ],
    );
}
