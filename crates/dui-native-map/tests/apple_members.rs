//! Each field of an Apple matrix or attributed text shadow must affect a
//! typed declaration. Check the SDK order independently of assignment order.
use dui_core::source_model::accepts_style_value;
use dui_native_map::{
    Converter, FactUnit, FactValue as F, NativeFact, converter,
    foundation::register::{GroupEntry, KindContext, Registered},
};
use serde_json::{Value, json};

fn fact(input: &str, value: Value) -> NativeFact {
    let (platform, path) = input.split_once('/').expect("SDK input");
    serde_json::from_value(json!({
        "platform":platform, "path":path, "value":value,
        "from":{"syntax":"inline","text":"style","location":{
            "file":"View.swift","line":1,"column":1,"start":0,"end":5
        }}
    }))
    .expect("Apple fact")
}

fn read(db: &Converter, facts: &[NativeFact]) -> Option<Value> {
    let entries: Vec<_> = facts
        .iter()
        .map(|fact| GroupEntry {
            fact,
            rule: db.rules.rule(&fact.input()).expect("direct SDK binding"),
        })
        .collect();
    let first = entries.first()?;
    let context = KindContext {
        platform: &first.fact.platform,
        rule: first.rule,
        unit: &first.fact.unit,
    };
    let Some(Registered::Group(reader)) = db.register.kind(first.rule.kind.as_deref()?) else {
        panic!("missing group")
    };
    let mut out = json!({});
    for write in (reader.combine)(&entries, &context)? {
        assert!(accepts_style_value(write.property, &write.value));
        let name = serde_json::to_value(write.property).expect("model property");
        out[name.as_str()?] = serde_json::to_value(write.value).expect("typed value");
    }
    Some(out)
}

fn check_members(db: &Converter, facts: &[NativeFact]) -> Value {
    let original = read(db, facts).expect("complete declaration");
    let mut reversed = facts.to_vec();
    reversed.reverse();
    assert_eq!(read(db, &reversed).as_ref(), Some(&original));
    for (i, fact) in facts.iter().enumerate() {
        let rejected = |items: &[NativeFact]| assert!(read(db, items).is_none(), "{}", fact.path);
        let mut partial = facts.to_vec();
        partial.remove(i);
        rejected(&partial);
        let mut items = facts.to_vec();
        items[i].value = Some(match fact.value.as_ref().and_then(F::number) {
            Some(n) => F::numeric(n + 0.25),
            None if fact.path.ends_with(".shadowColor") => {
                serde_json::from_value(json!([255, 0, 0, 255])).expect("ink")
            }
            None => serde_json::from_value(json!({"width":6,"height":-3})).expect("offset"),
        });
        let changed = read(db, &items).expect("changed declaration");
        assert_ne!(changed, original, "{}", fact.path);
        items[i].value = Some(F::Bool(false));
        rejected(&items);
        items[i] = fact.clone();
        items[i].unit = FactUnit::Unknown("invalid".into());
        rejected(&items);
        items[i] = fact.clone();
        items[i].from.location.file = "Other.swift".into();
        rejected(&items);
        items[i] = fact.clone();
        items[i].problem = Some("unresolved expression".into());
        rejected(&items);
        items[i] = fact.clone();
        items.push(fact.clone());
        rejected(&items);
    }
    original
}

#[test]
fn apple_matrices_use_all_coefficients_in_sdk_order() {
    let db = converter().expect("converter");
    for (name, rows, columns) in [
        ("QuartzCore.CATransform3D", "1234", 4),
        ("SwiftUICore.ProjectionTransform", "123", 3),
        ("SwiftUICore.ColorMatrix", "rgba", 5),
    ] {
        let mut facts = vec![];
        for row in rows.chars() {
            let prefix = if row.is_ascii_digit() { "m" } else { "" };
            for column in 1..=columns {
                facts.push(fact(
                    &format!("iOS/{name}.{prefix}{row}{column}"),
                    json!(facts.len() + 1),
                ));
            }
        }
        let out = check_members(&db, &facts);
        let (values, expected) = match columns {
            3 => {
                for key in ["transformOriginX", "transformOriginY"] {
                    assert_eq!(out[key]["unit"], "percent");
                    assert_eq!(out[key]["value"].as_f64(), Some(0.));
                }
                (
                    &out["transform"]["operations"][0]["matrix3d"],
                    vec![1, 2, 0, 3, 4, 5, 0, 6, 0, 0, 1, 0, 7, 8, 0, 9],
                )
            }
            4 => (
                &out["transform"]["operations"][0]["matrix3d"],
                (1..=16).collect(),
            ),
            5 => (
                &out["filter"]["operations"][0]["values"],
                (1..=20).collect(),
            ),
            _ => unreachable!(),
        };
        assert_eq!(
            values
                .as_array()
                .expect("coefficients")
                .iter()
                .map(|v| v.as_f64().expect("number"))
                .collect::<Vec<_>>(),
            expected.into_iter().map(f64::from).collect::<Vec<_>>()
        );
    }
}

#[test]
fn text_shadow_requires_one_toolkit_and_explicit_point_geometry() {
    let db = converter().expect("converter");
    for name in ["iOS/UIKit.NSShadow", "macOS/AppKit.NSShadow"] {
        let mut facts = [
            fact(&format!("{name}.shadowColor"), json!([32, 64, 128, 255])),
            fact(
                &format!("{name}.shadowOffset"),
                json!({"width":-2,"height":4}),
            ),
            fact(&format!("{name}.shadowBlurRadius"), json!(3)),
        ];
        for f in &mut facts[1..] {
            f.unit = FactUnit::Known(dui_native_map::Unit::Dp);
        }
        let out = check_members(&db, &facts);
        let layer = &out["textShadow"]["layers"][0];
        assert_eq!(layer["color"], "#204080ff");
        for (key, n) in [("x", -2.), ("y", 4.), ("blur", 3.)] {
            assert_eq!(layer[key]["unit"], "dp");
            assert_eq!(layer[key]["value"].as_f64(), Some(n));
        }
        facts[2].value = Some(F::numeric(-1.));
        assert!(read(&db, &facts).is_none());
        facts[2].value = Some(F::numeric(0.));
        assert!(read(&db, &facts).is_some());
        facts[2].unit = FactUnit::None;
        assert!(read(&db, &facts).is_none());
    }
}
