//! Check the same combined register used by the native converter and the
//! declaration bridge. An area's own tests can pass even if its hook is missing.
use dui_native_map::{
    AREAS, FactUnit, FactValue, Unit, android, converter,
    foundation::register::{Converted, KindContext, Register, Registered},
    inputs::declarations,
};
use serde_json::json;
use std::collections::BTreeSet;

#[test]
fn every_reviewed_reader_is_reachable_once_in_both_registers() {
    let native = converter().expect("unique areas and kinds covering the input tables");
    let bridge = Register::new(AREAS).expect("unique bridge readers");
    let names: BTreeSet<_> = native.rules.kinds().collect();
    for (area, values, groups) in [(&android::AREA, 76, 4), (&declarations::AREA, 8, 4)] {
        assert_eq!((area.kinds.len(), area.groups.len()), (values, groups));
        for register in [&native.register, &bridge] {
            for entry in area.kinds {
                assert!(names.contains(entry.name), "unused value {}", entry.name);
                assert!(
                    matches!(register.kind(entry.name), Some(Registered::Value(reader))
                        if std::ptr::eq(*reader, entry)),
                    "wrong value reader for {}",
                    entry.name
                );
            }
            for entry in area.groups {
                assert!(names.contains(entry.name), "unused group {}", entry.name);
                assert!(
                    matches!(register.kind(entry.name), Some(Registered::Group(reader))
                        if std::ptr::eq(*reader, entry)),
                    "wrong group reader for {}",
                    entry.name
                );
            }
        }
    }
    let readers: usize = AREAS
        .iter()
        .map(|a| a.kinds.len() + a.groups.len() + a.selectors.len())
        .sum();
    for register in [&native.register, &bridge] {
        assert_eq!(register.names().count(), readers);
        assert!(matches!(
            register.kind("owner"),
            Some(Registered::Selector(_))
        ));
        assert!(matches!(
            register.kind("reactNativeShadow"),
            Some(Registered::Group(_))
        ));
        for name in &names {
            assert!(
                matches!(
                    register.kind(name),
                    Some(Registered::Value(_) | Registered::Group(_) | Registered::Selector(_))
                ),
                "missing dispatch for {name}"
            );
        }
    }
}

#[test]
fn combined_dispatch_converts_present_values_and_rejects_missing_ones() {
    let native = converter().expect("native converter");
    for (input, value, unit, expected) in [
        (
            "Android/R.attr.pivotX",
            FactValue::numeric(12.),
            FactUnit::None,
            json!({"kind":"length","value":12,"unit":"px"}),
        ),
        (
            "GTK/Gtk.text-shadow",
            FactValue::List(vec![]),
            FactUnit::Known(Unit::Px),
            json!({"kind":"textShadows","layers":[]}),
        ),
    ] {
        let rule = native.rules.rule(input).expect("defining input");
        let kind = rule.kind.as_deref().expect("value kind");
        let context = KindContext {
            rule,
            platform: input.split_once('/').expect("platform").0,
            unit: &unit,
        };
        let read = |v| native.register.convert_value(kind, v, &context);
        let Some(Converted::Value(style)) = read(Some(&value)) else {
            panic!("no typed value for {input}");
        };
        assert_eq!(
            serde_json::to_value(style).expect("model"),
            expected,
            "{input}"
        );
        assert!(
            matches!(read(None), Some(Converted::Unconverted(_))),
            "{input}"
        );
    }
}

#[test]
fn react_native_values_have_one_owner_and_no_anonymous_fallback() {
    use dui_native_map::foundation::rules::Rule;

    let native = converter().expect("combined register");
    let area = AREAS
        .iter()
        .find(|area| area.name == "react-native")
        .expect("React Native area");
    assert!(area.groups.is_empty() && area.selectors.is_empty() && area.controls.is_empty());
    assert_eq!(area.kinds.len(), 2);
    for (input, kind, property) in [
        (
            "ReactNative/ViewStyle.aspectRatio",
            "reactNativeAspectRatio",
            "aspectRatio",
        ),
        (
            "ReactNative/TextStyle.fontVariationSettings",
            "reactNativeFontAxes",
            "fontVariationAxes",
        ),
    ] {
        let rule = native.rules.rule(input).expect("defining rule");
        assert_eq!(rule.kind.as_deref(), Some(kind));
        assert_eq!(rule.property.as_deref(), Some(property));
        let reader = area
            .kinds
            .iter()
            .find(|entry| entry.name == kind)
            .expect("value reader");
        assert!(
            matches!(native.register.kind(kind), Some(Registered::Value(entry)) if std::ptr::eq(*entry,reader))
        );
    }
    let given = FactValue::Text("auto".into());
    for kind in [None, Some(""), Some("unlisted"), Some("reactNativeShadow")] {
        let rule = Rule {
            kind: kind.map(str::to_owned),
            values: Some(FactValue::object([("auto", given.clone())])),
            ..Rule::default()
        };
        let context = KindContext {
            platform: "ReactNative",
            rule: &rule,
            unit: &FactUnit::None,
        };
        assert!(
            native
                .register
                .convert_declaration(Some(&given), None, &context)
                .is_none()
        );
        assert!(
            native
                .register
                .convert_value(kind.unwrap_or_default(), Some(&given), &context)
                .is_none()
        );
    }
}

#[test]
fn legacy_and_projected_shadow_parts_use_the_same_registered_declaration() {
    let color = "ReactNative/TextStyle.textShadowColor";
    let radius = "ReactNative/TextStyle.textShadowRadius";
    let offset = "ReactNative/TextStyle.textShadowOffset";
    let read = |members: serde_json::Value| {
        let mut request = json!({"kind":"reactNativeShadow","input":offset});
        for (key, value) in members.as_object().expect("members") {
            request[key] = value.clone();
        }
        declarations::Action::Group.read(&serde_json::from_value(request).expect("request"))
    };
    let old = read(json!({"entries":[
        {"part":"offset","value":{"width":-2,"height":1},"unit":"dp"},
        {"part":"color","value":[0,1,254,255]},
        {"part":"blur","value":0,"unit":"dp"}
    ]}))
    .expect("legacy declaration");
    let mut new = json!({"facts":[
        {"input":offset,"value":{"width":-2,"height":1},"unit":"dp"},
        {"input":color,"value":[0,1,254,255]},
        {"input":radius,"value":0,"unit":"dp"}
    ]});
    assert_eq!(old.at("source").number(), Some(0.));
    assert_eq!(old.at("style").string("property"), Some("textShadow"));
    assert_eq!(read(new.clone()), Some(old));
    new["facts"][1]["input"] = json!("iOS/UIKit.UILabel.shadowColor");
    assert!(read(new).is_none());
}
