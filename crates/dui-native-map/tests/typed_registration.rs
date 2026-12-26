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
