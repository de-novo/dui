//! React Native 0.89.1 Libraries/StyleSheet/StyleSheetTypes.js, _TransformStyle.js
//! and the public ViewStyle, TextStyle and ImageStyle declarations.
use dui_core::source_model::{StyleProperty, StyleValue, accepts_style_value};
use dui_native_map::{
    Converter, FactUnit, FactValue as F, Unit, converter,
    foundation::{
        register::{Converted, KindContext},
        rules::Rule,
    },
    inputs::INPUTS,
    resolution::Action,
};
use serde_json::{Value, json};

fn defining(path: &str) -> String {
    INPUTS
        .as_ref()
        .expect("input tables")
        .lookup(&format!("ReactNative/{path}"))
        .2
}

fn value(db: &Converter, rule: &Rule, input: Option<&F>, unit: &FactUnit) -> Option<StyleValue> {
    let context = KindContext {
        platform: "ReactNative",
        unit,
        rule,
    };
    let result = db
        .register
        .convert_value(rule.kind.as_deref().expect("reader"), input, &context);
    match result.expect("registered reader") {
        Converted::Value(value) => {
            let property: StyleProperty =
                serde_json::from_value(json!(rule.property)).expect("destination");
            assert!(accepts_style_value(property, &value));
            Some(value)
        }
        Converted::Unconverted(_) => None,
        Converted::Nothing | Converted::Writes(_) => panic!("expected a scalar"),
    }
}

#[test]
fn only_public_view_members_are_inherited() {
    let db = converter().expect("converter");
    for owner in ["TextStyle", "ImageStyle"] {
        for member in [
            "backgroundColor",
            "opacity",
            "marginInlineStart",
            "paddingBlockEnd",
            "borderTopColor",
            "transform",
            "shadowOffset",
            "aspectRatio",
        ] {
            let path = format!("{owner}.{member}");
            assert!(db.rules.rule(&format!("ReactNative/{path}")).is_none());
            assert_eq!(defining(&path), format!("ReactNative/ViewStyle.{member}"));
        }
        for part in ["Image", "Position", "Repeat", "Size"] {
            let path = format!("{owner}.experimental_background{part}");
            assert_eq!(
                defining(&path),
                format!("ReactNative/ViewStyle.background{part}")
            );
        }
        for field in [
            "borderBlockEndWidth",
            "borderBlockStartWidth",
            "borderBlockWidth",
            "borderInlineEndWidth",
            "borderInlineStartWidth",
            "borderInlineWidth",
            "borderInlineColor",
            "borderInlineStartColor",
            "borderInlineEndColor",
            "pointerEvents",
            "cursor",
            "unknown",
        ] {
            let path = format!("{owner}.{field}");
            assert!(db.rules.rule(&defining(&path)).is_none(), "{path}");
        }
    }
    assert_eq!(
        defining("ImageStyle.overflow"),
        "ReactNative/ImageStyle.overflow"
    );
    assert_eq!(
        defining("TextStyle.overflow"),
        "ReactNative/ViewStyle.overflow"
    );
    for path in [
        "TextStyle.resizeMode",
        "ImageStyle.fontSize",
        "TextStyle.userSelect",
        "ViewStyle.textAlign",
        "ImageStyle.textShadowColor",
    ] {
        assert!(db.rules.rule(&defining(path)).is_none(), "{path}");
    }
}

#[test]
fn ratio_forms_keep_the_previous_numeric_sample_and_reject_bad_dimensions() {
    let db = converter().expect("converter");
    for path in [
        "ViewStyle.aspectRatio",
        "ImageStyle.aspectRatio",
        "TextStyle.aspectRatio",
    ] {
        let rule = db.rules.rule(&defining(path)).expect("aspect ratio");
        let read = |v: Value| {
            value(
                &db,
                rule,
                Some(&serde_json::from_value(v).expect("input")),
                &FactUnit::None,
            )
        };
        for input in [json!(1.5), json!("1.5"), json!(" 3 / 2 ")] {
            assert_eq!(read(input), Some(StyleValue::Number { value: 1.5 }));
        }
        assert_eq!(
            read(json!("auto")),
            Some(StyleValue::Keyword {
                value: "auto".into()
            })
        );
        assert_eq!(value(&db, rule, None, &FactUnit::None), None);
        assert_eq!(
            value(
                &db,
                rule,
                Some(&F::numeric(1.5)),
                &FactUnit::Known(Unit::Dp)
            ),
            None
        );
        for input in [
            json!(0),
            json!(-1),
            json!(null),
            json!([1, 2]),
            json!("0/1"),
            json!("1/0"),
            json!("1 / 2 / 3"),
            json!("1px / 2"),
            json!("auto 3/2"),
            json!("1e309"),
            json!("1e300/1e-300"),
        ] {
            assert_eq!(read(input.clone()), None, "{input}");
        }
    }
}

#[test]
fn explicit_axes_are_sorted_and_invalid_lists_are_atomic() {
    let db = converter().expect("converter");
    let rule = db
        .rules
        .rule(&defining("TextStyle.fontVariationSettings"))
        .expect("font axes");
    let read = |v: Value| {
        value(
            &db,
            rule,
            Some(&serde_json::from_value(v).expect("input")),
            &FactUnit::None,
        )
    };
    let expected: StyleValue = serde_json::from_value(json!({"kind":"fontVariationAxes","axes":[
        {"tag":"GRAD","value":0,"origin":"explicit"},
        {"tag":"slnt","value":-3.5,"origin":"explicit"},
        {"tag":"wght","value":450,"origin":"explicit"}
    ]}))
    .expect("axes");
    assert_eq!(
        read(json!({"wght":450,"GRAD":0,"slnt":-3.5})).as_ref(),
        Some(&expected)
    );
    assert_eq!(
        read(json!(r#"'wght' 400, "slnt" -3.5, 'GRAD' 0, 'wght' 450"#)).as_ref(),
        Some(&expected)
    );
    assert_eq!(read(json!({"wght":450})), read(json!("'wght' 450")));
    assert_eq!(read(json!("'a, b' 0")), read(json!({"a, b":0})));
    assert_eq!(value(&db, rule, None, &FactUnit::None), None);
    assert_eq!(
        value(
            &db,
            rule,
            Some(&F::Text("'wght' 450".into())),
            &FactUnit::Known(Unit::Px)
        ),
        None
    );
    for bad in [
        json!(""),
        json!({}),
        json!({"wght":true}),
        json!({"bad":1}),
        json!({"wght":450,"wdth":null}),
        json!("wght 450"),
        json!("'wght' 400, 'bad' 1"),
        json!("'wght' 400,"),
        json!("'wght' 2px"),
        json!("'wght' NaN, 'wght' 400"),
        json!("'wght' 1e999"),
        json!(null),
    ] {
        assert_eq!(read(bad.clone()), None, "{bad}");
    }
}

#[test]
fn inherited_border_colors_resolve_by_sdk_rank_in_both_orders() {
    let db = converter().expect("converter");
    for owner in ["TextStyle", "ImageStyle"] {
        let mut rows = Vec::new();
        for (field, red) in [
            ("borderBlockColor", 1),
            ("borderTopColor", 2),
            ("borderBlockStartColor", 3),
        ] {
            let key = format!("{owner}.{field}");
            let input = db.rules.rule(&defining(&key)).expect("inherited property");
            let write = input
                .writes
                .as_ref()
                .expect("writes")
                .iter()
                .find(|w| w.string("property") == Some("borderTopColor"))
                .expect("top edge");
            let rule: Rule = serde_json::from_value(write.to_json()).expect("color rule");
            let color = serde_json::from_value(json!([red, 0, 0, 255])).expect("rgba");
            let ink = value(&db, &rule, Some(&color), &FactUnit::None).expect("color");
            assert!(value(&db, &rule, None, &FactUnit::None).is_none());
            assert!(value(&db, &rule, Some(&F::Text("red".into())), &FactUnit::None).is_none());
            rows.push(F::object([
                ("at", F::numeric(rows.len() as f64)),
                ("input", F::Text(key)),
                ("property", write.at("property").clone()),
                ("rank", write.at("precedence").clone()),
                ("value", F::Text(serde_json::to_string(&ink).expect("ink"))),
            ]));
        }
        for count in (1..=rows.len()).rev() {
            let mut remaining = rows[..count].to_vec();
            for _ in 0..2 {
                let plan = Action::Precedence
                    .read(&F::List(remaining.clone()))
                    .expect("ranked declarations");
                let winner = plan.items().last().expect("winner");
                assert!(!winner.has("reason"));
                assert_eq!(winner.at("at"), rows[count - 1].at("at"));
                remaining.reverse();
            }
        }
    }
}

#[test]
fn a_mixed_batch_keeps_receiver_platform_and_provenance() {
    let db = INPUTS.as_ref().expect("input tables");
    let raw = json!([
        {"platform":"ReactNative","path":"TextStyle.backgroundColor","value":[1,2,3,255],"from":{"line":1}},
        {"platform":"GTK","path":"TextStyle.backgroundColor","value":[7,8,9,255],"from":{"line":2}},
        {"platform":"ReactNative","path":"ImageStyle.overflow","value":"hidden","from":{"line":3}},
        {"platform":"Flutter","path":"TextStyle.opacity","value":0.5,"from":{"line":4}},
        {"platform":"ReactNative","path":"ViewStyle.opacity","value":0,"from":{"line":5}}
    ]);
    let facts: Vec<F> = serde_json::from_value(raw).expect("facts");
    let expanded = db.expand(&facts);
    assert_eq!(expanded, facts);
    for (fact, name) in expanded.iter().zip([
        "ReactNative/ViewStyle.backgroundColor",
        "GTK/TextStyle.backgroundColor",
        "ReactNative/ImageStyle.overflow",
        "Flutter/TextStyle.opacity",
        "ReactNative/ViewStyle.opacity",
    ]) {
        let input = format!(
            "{}/{}",
            fact.string("platform").expect("platform"),
            fact.string("path").expect("path")
        );
        assert_eq!(db.lookup(&input).2, name);
        if input == name {
            assert_eq!(db.candidates(&input), [name]);
        }
    }
}

#[test]
fn physical_and_logical_alignment_stay_distinct() {
    let db = converter().expect("converter");
    let rule = db
        .rules
        .rule(&defining("TextStyle.textAlign"))
        .expect("alignment");
    for name in ["left", "right", "start", "end", "justify", "center"] {
        let input = F::Text(name.into());
        assert_eq!(
            value(&db, rule, Some(&input), &FactUnit::None),
            Some(StyleValue::Keyword { value: name.into() })
        );
    }
    assert_eq!(value(&db, rule, None, &FactUnit::None), None);
    assert_eq!(
        value(&db, rule, Some(&F::Text("middle".into())), &FactUnit::None),
        None
    );
}
