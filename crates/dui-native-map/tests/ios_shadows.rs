//! SDK contracts: QuartzCore/CALayer.h and UIKit/UIShadowProperties.h.
//! The two API families share units and color math but not geometry or defaults.
use dui_native_map::{
    FactUnit, FactValue, NativeFact, converter,
    foundation::register::{Converted, GroupEntry, KindContext, Registered},
    inputs::{ElementInputs, groups},
};
use serde_json::{Value, json};

fn part(path: &str, part: &str, mut fact: Value) -> Value {
    fact["platform"] = json!("iOS");
    fact["path"] = json!(path);
    json!({"rule":{"part":part},"fact":fact})
}

fn shadow(parts: &[Value], path: Option<Value>) -> Option<Value> {
    let entries: Vec<FactValue> = serde_json::from_value(json!(parts)).expect("facts");
    let mut ctx = ElementInputs::default();
    if let Some(fact) = path {
        ctx.siblings.insert("path".into(), fact);
    }
    let writes = groups::combine("layerShadow", &entries, &ctx)?;
    let mut result = json!({});
    for write in writes {
        let key = write["property"].as_str().expect("model property");
        assert!(result.get(key).is_none());
        result[key] = write["value"].clone();
    }
    Some(result)
}

fn opacity(ui: bool) -> Value {
    let path = if ui {
        "UIKit.UIShadowProperties.opacity"
    } else {
        "QuartzCore.CALayer.shadowOpacity"
    };
    part(path, "opacity", json!({"value":0.5}))
}

#[test]
fn each_api_uses_its_own_defaults_for_explicit_and_implicit_outlines() {
    let ui = opacity(true);
    let ca = opacity(false);
    let zero = json!({"value":0,"unit":"dp"});
    let offset = part(
        "UIKit.UIShadowProperties.offset",
        "offset",
        json!({"value":{"width":zero,"height":zero}}),
    );
    let radius = part("UIKit.UIShadowProperties.radius", "radius", zero);
    for path in [
        None,
        Some(json!({"value":null})),
        Some(json!({"value":{"data":"M0 0H24V8Z"}})),
    ] {
        let bounds = shadow(std::slice::from_ref(&ui), path.clone()).expect("UIKit");
        let explicit = shadow(&[radius.clone(), ui.clone(), offset.clone()], path.clone())
            .expect("explicit zeros");
        assert_eq!(bounds, explicit);
        for name in ["shadowX", "shadowY", "shadowBlur", "shadowSpread"] {
            assert_eq!(bounds[name]["value"].as_f64(), Some(0.), "{name}");
        }
        assert_eq!(bounds["shadowColor"]["value"], "#00000080");
        assert!(bounds.get("filter").is_none());
        let layer = shadow(std::slice::from_ref(&ca), path.clone()).expect("CALayer");
        if path.is_some_and(|v| !v["value"].is_null()) {
            assert_eq!(layer["shadowY"]["value"].as_f64(), Some(-3.));
            assert_eq!(layer["shadowBlur"]["value"].as_f64(), Some(6.));
        } else {
            let op = &layer["filter"]["operations"][0];
            assert_eq!(op["kind"], "dropShadow");
            assert_eq!(op["y"]["value"].as_f64(), Some(-3.));
            assert_eq!(op["blur"]["value"].as_f64(), Some(6.));
        }
    }
}

#[test]
fn a_bad_path_does_not_turn_into_a_different_shadow() {
    for f in [
        json!({}),
        json!({"value":false}),
        json!({"value":0}),
        json!({"value":""}),
        json!({"value":{"data":"not a path"}}),
        json!({"value":null,"unit":"px"}),
        json!({"value":null,"problem":"no path available"}),
    ] {
        for ui in [true, false] {
            assert!(shadow(&[opacity(ui)], Some(f.clone())).is_none(), "{f}");
        }
    }
}

#[test]
fn registered_readers_keep_the_source_api_and_distinguish_missing_from_null() {
    let db = converter().expect("native converters");
    let mut fact: NativeFact = serde_json::from_value(json!({
        "platform":"iOS","path":"UIKit.UIShadowProperties.opacity","value":0.5,
        "from":{"syntax":"inline","text":"opacity","location":{
            "file":"view.swift","line":1,"column":1,"start":0,"end":7
        }}
    }))
    .expect("UIKit opacity");
    let context = |input| KindContext {
        platform: "iOS",
        unit: &FactUnit::None,
        rule: db.rules.rule(input).expect("defining input"),
    };
    let opacity = context("iOS/QuartzCore.CALayer.shadowOpacity");
    let Some(Registered::Group(group)) = db.register.kind("layerShadow") else {
        panic!("missing shadow group");
    };
    let cast = |fact: &NativeFact| {
        (group.combine)(
            &[GroupEntry {
                fact,
                rule: opacity.rule,
            }],
            &opacity,
        )
    };
    let writes = cast(&fact).expect("bounds");
    assert_eq!(writes.len(), 5);
    fact.problem = Some("dynamic opacity".into());
    assert!(cast(&fact).is_none());
    let path = context("iOS/QuartzCore.CALayer.shadowPath");
    let outline =
        |value: Option<&FactValue>| db.register.convert_value("pathOutline", value, &path);
    assert!(matches!(outline(None), Some(Converted::Unconverted(_))));
    for input in [FactValue::Null, FactValue::Text("M0 0H10V10Z".into())] {
        assert!(matches!(outline(Some(&input)), Some(Converted::Value(_))));
    }
}
