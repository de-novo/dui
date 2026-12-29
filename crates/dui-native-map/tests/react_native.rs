//! React Native Text Style Props, https://reactnative.dev/docs/text-style-props
use dui_core::source_model::{StyleProperty, StyleValue, accepts_style_value};
use dui_native_map::{
    Converter, FactUnit, FactValue as F, NativeFact, Unit, converter,
    foundation::register::{Converted, GroupEntry, KindContext, Registered},
    resolution::Action,
};
use serde_json::{Value, json};

fn fact(name: &str, value: Value) -> NativeFact {
    serde_json::from_value(json!({
        "platform":"ReactNative", "path":format!("TextStyle.{name}"), "value":value,
        "from":{"syntax":"inline","text":"style","location":{
            "file":"label.tsx","line":1,"column":1,"start":0,"end":5
        }}
    }))
    .expect("text style")
}

fn group(db: &Converter, facts: &[NativeFact]) -> Option<Vec<StyleValue>> {
    let entries: Vec<_> = facts
        .iter()
        .map(|fact| GroupEntry {
            fact,
            rule: db
                .rules
                .rule(&fact.input())
                .expect("registered text property"),
        })
        .collect();
    let first = entries.first()?;
    let context = KindContext {
        platform: &first.fact.platform,
        rule: first.rule,
        unit: &first.fact.unit,
    };
    let Some(Registered::Group(reader)) = db.register.kind(first.rule.kind.as_deref()?) else {
        panic!("missing text group")
    };
    let writes = (reader.combine)(&entries, &context)?;
    for write in &writes {
        assert_eq!(
            serde_json::to_value(write.property).expect("property"),
            first.rule.property.as_deref().expect("property")
        );
        assert!(accepts_style_value(write.property, &write.value));
    }
    Some(writes.into_iter().map(|w| w.value).collect())
}

#[test]
fn shadow_is_one_declaration_with_signed_offsets_and_zero_blur() {
    let db = converter().expect("converter");
    // The adapter must keep the declaration reader, including sourceForGroup.
    assert!(
        !dui_native_map::inputs::AREA
            .groups
            .iter()
            .any(|g| g.name == "reactNativeShadow")
    );
    let mut parts = [
        fact("textShadowOffset", json!({"width":-2,"height":0})),
        fact("textShadowColor", json!([0, 1, 254, 255])),
        fact("textShadowRadius", json!(0)),
    ];
    parts[0].unit = FactUnit::Known(Unit::Dp);
    parts[2].unit = FactUnit::Known(Unit::Dp);
    let expected: Vec<StyleValue> = serde_json::from_value(json!([{
        "kind":"textShadows","layers":[{
            "x":{"value":-2,"unit":"dp"}, "y":{"value":0,"unit":"dp"},
            "color":"#0001feff", "blur":{"value":0,"unit":"dp"}
        }]
    }]))
    .expect("model shadow");
    assert_eq!(group(&db, &parts).as_ref(), Some(&expected));
    parts.reverse();
    assert_eq!(group(&db, &parts).as_ref(), Some(&expected));
    parts.reverse();
    for (i, part) in parts.iter().enumerate() {
        let mut incomplete = parts.to_vec();
        incomplete.remove(i);
        assert!(group(&db, &incomplete).is_none());
        let mut repeated = parts.to_vec();
        repeated.push(part.clone());
        assert!(group(&db, &repeated).is_none());
        let mut invalid = parts.clone();
        invalid[i].value = None;
        assert!(group(&db, &invalid).is_none());
        invalid[i].value = Some(F::Null);
        assert!(group(&db, &invalid).is_none());
        let mut other = parts.clone();
        other[i].from.location.file = "other.tsx".into();
        assert!(group(&db, &other).is_none());
        let mut wrong = parts.clone();
        wrong[i].unit = FactUnit::Known(Unit::Px);
        assert!(group(&db, &wrong).is_none());
    }
    for (index, value) in [
        (0, json!({"width":2})),
        (1, json!([0, 0, 256, 255])),
        (2, json!(-1)),
    ] {
        let mut bad = parts.clone();
        bad[index].value = Some(serde_json::from_value(value).expect("invalid value"));
        assert!(group(&db, &bad).is_none());
    }
    parts[2].problem = Some("dynamic radius".into());
    assert!(group(&db, &parts).is_none());
}

#[test]
fn variants_have_the_same_order_and_effect_in_both_sdk_forms() {
    let db = converter().expect("converter");
    let read = |value| group(&db, &[fact("fontVariant", value)]);
    let expected: Vec<StyleValue> = serde_json::from_value(json!([{
        "kind":"fontFeatures","settings":[{"tag":"clig","value":0},
            {"tag":"liga","value":0},{"tag":"smcp","value":1},{"tag":"tnum","value":1}]
    }]))
    .expect("font settings");
    assert_eq!(
        read(json!(
            "small-caps  common-ligatures no-common-ligatures tabular-nums"
        ))
        .as_ref(),
        Some(&expected)
    );
    assert_eq!(
        read(json!(["small-caps", "no-common-ligatures", "tabular-nums"])).as_ref(),
        Some(&expected)
    );
    assert_eq!(read(json!([])), Some(vec![]));
    let mut missing = fact("fontVariant", json!([]));
    missing.value = None;
    assert!(group(&db, &[missing]).is_none());
    for bad in [
        json!(" "),
        json!("small-caps invalid"),
        json!("small-caps,tabular-nums"),
        json!(["small-caps tabular-nums"]),
        json!(["small-caps", "invalid"]),
        json!([null]),
        json!(null),
    ] {
        assert!(read(bad.clone()).is_none(), "{bad}");
    }
}

#[test]
fn vertical_alignment_has_distinct_spellings_and_sdk_precedence() {
    let db = converter().expect("converter");
    let vertical = db
        .rules
        .rule("ReactNative/TextStyle.verticalAlign")
        .expect("verticalAlign");
    let legacy = db
        .rules
        .rule("ReactNative/TextStyle.textAlignVertical")
        .expect("textAlignVertical");
    for (rule, middle, invalid) in [(vertical, "middle", "center"), (legacy, "center", "middle")] {
        assert_eq!(rule.property.as_deref(), Some("alignContent"));
        let ctx = KindContext {
            platform: "ReactNative",
            unit: &FactUnit::None,
            rule,
        };
        let read = |v: Option<&F>| {
            db.register
                .convert_value(rule.kind.as_deref().expect("keyword"), v, &ctx)
        };
        for (name, expected) in [
            ("auto", "start"),
            ("top", "start"),
            (middle, "center"),
            ("bottom", "end"),
        ] {
            let Some(Converted::Value(value)) = read(Some(&F::Text(name.into()))) else {
                panic!("missing {name}")
            };
            assert!(accepts_style_value(StyleProperty::AlignContent, &value));
            assert_eq!(
                value,
                StyleValue::Keyword {
                    value: expected.into()
                }
            );
        }
        for bad in [
            None,
            Some(F::Null),
            Some(F::Text(invalid.into())),
            Some(F::Text("baseline".into())),
        ] {
            assert!(matches!(
                read(bad.as_ref()),
                Some(Converted::Unconverted(_))
            ));
        }
    }
    // Unordered SDK properties keep the stronger assignment last in either order.
    for (pair, winner) in [
        ([(vertical, "middle"), (legacy, "bottom")], 0.),
        ([(legacy, "bottom"), (vertical, "middle")], 1.),
    ] {
        let rows = pair
            .into_iter()
            .enumerate()
            .map(|(i, (rule, name))| {
                F::object([
                    ("at", F::numeric(i as f64)),
                    ("input", F::Text(rule.input.clone())),
                    (
                        "property",
                        F::Text(rule.property.clone().expect("property")),
                    ),
                    ("rank", F::numeric(rule.precedence.unwrap_or_default())),
                    (
                        "value",
                        rule.values.as_ref().expect("keywords").at(name).clone(),
                    ),
                ])
            })
            .collect();
        let plan = Action::Precedence
            .read(&F::List(rows))
            .expect("ranked declarations");
        let last = plan.items().last().expect("one final value");
        assert!(!last.has("reason"));
        assert_eq!(last.at("at").number(), Some(winner));
    }
}
