//! Flutter 3.50.4 dart:ui font features and axes, indexed by Dartdoc names. The
//! native converter receives evaluated arguments, not Dart expressions.
use super::*;

const SETTINGS: &str = "painting.TextStyle.fontFeatures";
const VARIATIONS: &str = "painting.TextStyle.fontVariations";
fn feature(name: &str, args: V) -> V {
    json!({"api":format!("dart:ui.FontFeature.FontFeature.{name}"),"args":args})
}
fn axis(name: &str, value: f64) -> V {
    json!({"api":format!("dart:ui.FontVariation.FontVariation.{name}"),"args":{"value":{"value":num(value)}}})
}
fn labelled(path: &str, value: V, text: &str) -> V {
    flutter_fact(path, value, text, "font.dart", 1)
}
fn fact(path: &str, value: V) -> V {
    labelled(path, value, path)
}
fn read(facts: Vec<V>) -> V {
    convert(vec![facts])
}
fn features() -> Vec<V> {
    vec![
        feature("tabularFigures", json!({})),
        feature("enable", json!({"feature":{"value":"liga"}})),
        feature("characterVariant", json!({"value":4})),
        feature("stylisticSet", json!({"value":20})),
        feature("disable", json!({"feature":"liga"})),
        json!({"feature":"tnum","value":2}),
    ]
}
fn axes() -> Vec<V> {
    vec![
        axis("weight", 600.0),
        axis("slant", -11.5),
        json!({"axis":"GRAD","value":-35}),
        axis("weight", 450.0),
        axis("italic", 0.5),
    ]
}
fn feature_settings(settings: &[(&str, i32)]) -> V {
    let settings: Vec<_> = settings
        .iter()
        .map(|(tag, value)| json!({"tag":tag,"value":value}))
        .collect();
    json!({"kind":"fontFeatures","settings":settings})
}
fn expected_features() -> V {
    feature_settings(&[("cv04", 1), ("liga", 0), ("ss20", 1), ("tnum", 2)])
}
fn expected_axes() -> V {
    json!({"kind":"fontVariationAxes","axes":[
        {"tag":"GRAD","value":-35,"origin":"explicit"},
        {"tag":"ital","value":0.5,"origin":"explicit"},
        {"tag":"slnt","value":-11.5,"origin":"explicit"},
        {"tag":"wght","value":450,"origin":"explicit"}
    ]})
}
fn declaration(property: &str, value: V, input: &V) -> V {
    json!({"property":property,"value":value,"from":input["from"]})
}
/// The first write of a property.
fn first<'a>(row: &'a V, property: &str) -> &'a V {
    items(row, "style")
        .iter()
        .find(|d| d["property"] == property)
        .unwrap_or_else(|| panic!("{property} in {row}"))
}

#[test]
fn a_list_keeps_the_last_assignment_to_each_tag_and_emits_sorted_settings() {
    let f = fact(SETTINGS, json!(features()));
    let v = fact(VARIATIONS, json!(axes()));
    let mut checks = Checks::default();
    for pair in [[&f, &v], [&v, &f]] {
        let wanted = [
            declaration("fontFeatures", expected_features(), &f),
            declaration("fontVariationAxes", expected_axes(), &v),
        ];
        checks.then(vec![read(pair.map(V::clone).into())], move |r| {
            let row = &r[0][0];
            assert_eq!(row["unresolvedStyle"], json!([]));
            assert_eq!(first(row, "fontFeatures"), &wanted[0]);
            assert_eq!(first(row, "fontVariationAxes"), &wanted[1]);
        });
    }
    let reversed: Vec<V> = features().into_iter().rev().collect();
    checks.then(vec![read(vec![fact(SETTINGS, json!(reversed))])], |r| {
        assert_eq!(
            r[0][0]["style"][0]["value"],
            feature_settings(&[("cv04", 1), ("liga", 1), ("ss20", 1), ("tnum", 1)])
        )
    });
    checks.finish();
}

#[test]
fn settings_stay_with_the_own_part_and_state_of_the_text_style() {
    let mut checks = Checks::default();
    for (path, on, state) in [
        ("widgets.Text.style", None, None),
        ("widgets.DefaultTextStyle.style", None, None),
        ("material.TextTheme.bodyLarge", Some("bodyLarge"), None),
        (
            "material.InputDecoration.errorStyle",
            Some("error"),
            Some("error"),
        ),
        (
            "material.TabBar.labelStyle",
            Some("label"),
            Some("selected"),
        ),
    ] {
        let input = fact(
            path,
            ordered! {
                "fontFeatures": plain(features()),
                "fontVariations": plain(axes()),
                "fontSize": dp(16),
            },
        );
        checks.then(vec![read(vec![input.clone()])], move |r| {
            let row = &r[0][0];
            assert_eq!(row["unresolvedStyle"], json!([]), "{path}");
            let target = if let Some(on) = on {
                assert_eq!(row["style"], json!([]));
                assert_eq!(items(row, "parts").len(), 1);
                let part = &row["parts"][0];
                assert_eq!(part["on"], on);
                match state {
                    Some(state) => assert_eq!(part["state"], state),
                    None => assert!(absent(part, "state")),
                }
                part
            } else {
                row
            };
            assert_eq!(target["unresolvedStyle"], json!([]), "{path}");
            assert_eq!(
                target["style"],
                json!([
                    declaration(
                        "fontSize",
                        json!({"kind":"length","value":16,"unit":"dp"}),
                        &input
                    ),
                    declaration("fontFeatures", expected_features(), &input),
                    declaration("fontVariationAxes", expected_axes(), &input),
                ]),
                "{path}"
            );
        });
    }
    checks.finish();
}

#[test]
fn text_decoration_keeps_its_write_when_earlier_font_settings_are_omitted_or_supplied() {
    let mut checks = Checks::default();
    for path in ["widgets.Text.style", "widgets.DefaultTextStyle.style"] {
        for with_fonts in [false, true] {
            let mut members = vec![("decoration", plain(json!(["lineThrough", "underline"])))];
            if with_fonts {
                members.push(("fontVariations", plain(axes())));
                members.push(("fontFeatures", plain(features())));
            }
            let input = fact(path, object(members));
            checks.then(vec![read(vec![input.clone()])], move |r| {
                let mut expected = Vec::new();
                if with_fonts {
                    expected.push(declaration("fontFeatures", expected_features(), &input));
                    expected.push(declaration("fontVariationAxes", expected_axes(), &input));
                }
                expected.push(declaration(
                    "textDecorationLine",
                    json!({"kind":"keyword","value":"underline line-through"}),
                    &input,
                ));
                assert_eq!(r[0][0]["unresolvedStyle"], json!([]), "{path}");
                assert_eq!(r[0][0]["style"], json!(expected), "{path}");
            });
        }
    }
    checks.finish();
}

#[test]
fn omission_leaves_other_fields_alone_while_an_empty_list_resets_the_setting() {
    let mut checks = Checks::default();
    let size = fact("widgets.Text.style", json!({ "fontSize": dp(14) }));
    checks.then(vec![read(vec![size])], |r| {
        let names: Vec<_> = items(&r[0][0], "style")
            .iter()
            .map(|d| d["property"].clone())
            .collect();
        assert_eq!(names, ["fontSize"]);
    });
    for path in [SETTINGS, VARIATIONS] {
        checks.then(vec![read(vec![fact(path, json!([]))])], |r| {
            assert_eq!(r[0][0]["unresolvedStyle"], json!([]));
            assert_eq!(
                r[0][0]["style"][0]["value"],
                json!({"kind":"keyword","value":"normal"})
            );
        });
    }
    checks.then(
        vec![read(vec![
            fact(SETTINGS, json!({"liga":false,"smcp":true})),
            fact(VARIATIONS, json!({"wght":500})),
        ])],
        |r| {
            assert_eq!(r[0][0]["unresolvedStyle"], json!([]));
            assert_eq!(
                first(&r[0][0], "fontFeatures")["value"],
                feature_settings(&[("liga", 0), ("smcp", 1)])
            );
        },
    );
    checks.finish();
}

#[test]
fn unknown_tags_constructors_arguments_and_units_cannot_silently_drop_a_member() {
    let and = |mut list: Vec<V>, last: V| {
        list.push(last);
        json!(list)
    };
    let text = "widgets.Text.style";
    let mut checks = Checks::default();
    for bad in [
        fact(SETTINGS, and(features(), feature("unknown", json!({})))),
        fact(
            SETTINGS,
            json!([feature("new", ordered! {"feature": "bad", "value": 2})]),
        ),
        fact(
            SETTINGS,
            json!([feature(
                "alternative",
                json!({"value":{"value":2,"unit":"px"}})
            )]),
        ),
        fact(
            SETTINGS,
            json!([feature("tabularFigures", json!({"enabled":false}))]),
        ),
        fact(
            SETTINGS,
            json!([feature("stylisticSet", json!({"value":21}))]),
        ),
        fact(VARIATIONS, and(axes(), axis("slant", 90.0))),
        fact(VARIATIONS, json!([{"axis":"wght"}])),
        fact(VARIATIONS, json!([feature("fractions", json!({}))])),
        fact(text, json!({ "fontFeatures": dp(features()) })),
        fact(
            text,
            json!({"fontVariations":{"value":[axis("width", -1.0)]}}),
        ),
        with(&fact(SETTINGS, json!(features())), "unit", "dp"),
    ] {
        checks.then(vec![read(vec![bad.clone()])], move |r| {
            let row = &r[0][0];
            assert!(!items(row, "unresolvedStyle").is_empty(), "{bad}");
            assert!(!items(row, "style").iter().any(|d| {
                d["value"]["kind"] == "fontFeatures" || d["value"]["kind"] == "fontVariationAxes"
            }));
        });
    }
    checks.finish();
}

#[test]
fn the_transport_replaces_duplicate_inputs_in_place_and_leaves_others_intact() {
    let fractions = || json!([feature("fractions", json!({}))]);
    let a = labelled(SETTINGS, fractions(), "first");
    let twin = labelled(SETTINGS, fractions(), "second");
    let unknown = labelled(SETTINGS, json!([feature("unknown", json!({}))]), "unknown");
    let last = labelled(SETTINGS, json!({"kern":false}), "unmodified");
    let names = |names: &[&str]| V::Array(names.iter().map(|name| reference(name)).collect());
    let mut checks = Checks::default();
    checks.then(
        vec![
            hold("a", a.clone()),
            hold("twin", twin.clone()),
            hold("other", fact(VARIATIONS, json!(axes()))),
            hold("unknown", unknown),
            hold("last", last),
        ],
        |_| (),
    );
    // A step sees the replacement map as the list of its entries.
    let (first_fact, second_fact) = (a.clone(), twin.clone());
    checks.then(
        vec![call_as(
            "result",
            "flutter.flutterRules.flutterOpenType",
            json!([{
                "rule":{"by":"flutterOpenType","field":"fontFeatures"},
                "facts":names(&["a", "other", "twin", "unknown", "last"]),
                "read":names(&["a", "twin", "unknown", "last"]),
                "environment":[]
            }]),
        )],
        move |r| {
            let entries = items(&r[0], "instead");
            assert_eq!(entries.len(), 4);
            let fraction = |f: &V| json!([with(f, "value", json!({"frac":1}))]);
            assert_eq!(entries[0][1], fraction(&first_fact));
            assert_eq!(entries[1][1], fraction(&second_fact));
            let problem = entries[2][1][0]["problem"].as_str().expect("problem");
            assert!(problem.contains("Invalid Flutter"), "{problem}");
        },
    );
    for (index, name) in ["a", "twin", "unknown", "last"].into_iter().enumerate() {
        let key = format!("result.instead.{index}.0");
        checks.then(
            vec![
                same(reference(&key), reference(name)),
                same(reference(&key), reference("other")),
            ],
            |r| assert_eq!(r, [true, false]),
        );
    }
    checks.then(
        vec![same(reference("result.instead.3.1.0"), reference("last"))],
        |r| assert_eq!(r[0], true),
    );
    let middle = labelled("painting.TextStyle.fontSize", json!(16), "middle");
    checks.then(
        vec![read(vec![a, with(&middle, "unit", "dp"), twin])],
        |r| {
            let texts: Vec<_> = items(&r[0][0], "style")
                .iter()
                .map(|d| d["from"]["text"].clone())
                .collect();
            assert_eq!(texts, ["first", "middle", "second"]);
        },
    );
    checks.finish();
}
